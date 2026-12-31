//! One outline, several bodies.
//!
//! In an old town the map often draws a whole block as a single building.
//! From the air it is not one: a tall house on the corner, lower ones along
//! the lane, sheds and yards behind. Where heights measured cell by cell are
//! at hand (see [`crate::heights`]) a footprint is cut into the bodies it is
//! made of:
//!
//! 1. the heights are read on a grid laid along the footprint; the cells near
//!    its edge are not trusted, because a coarse survey smears a wall over
//!    the street below;
//! 2. the grid is cut in two, again and again, wherever two halves are told
//!    better by two sloping planes than by one: so a step between two houses
//!    is found, and a pitched roof is not taken for a flight of steps;
//! 3. pieces as high as their neighbours are joined again, and crumbs are
//!    given to whoever stands next to them;
//! 4. what is left is cut out of the footprint: the fronts on the street stay
//!    exactly those of the map, the walls between two bodies run straight
//!    along the grid.
//!
//! A body lower than a person is a yard: nothing is built there.

use std::collections::VecDeque;

use glam::Vec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use rimini_domain::shape::Polygon;

use crate::heights::Sample;

/// Side of a cell of the grid, in metres. The sums below take it for one:
/// slopes are per cell and per metre alike.
const STEP: f32 = 1.0;
/// Empty cells kept around the footprint, so that the grid covers all of it.
const MARGIN: usize = 2;
/// A footprint with more cells than this is left as it is.
const MOST_CELLS: usize = 220_000;
/// A footprint with fewer trusted cells than this is left as it is.
const FEWEST_CELLS: usize = 90;
/// Steeper than this (metres up per metre along) it is a wall, not a roof.
const STEEPEST: f64 = 0.85;
/// Lower than this, in metres, it is a yard and not a body.
const YARD: f32 = 2.4;
/// The most pieces a small footprint is cut into before joining, and how
/// many cells it must have for each one more.
const MOST_PIECES: usize = 64;
const CELLS_PER_PIECE: usize = 40;
/// A coarse survey rounds the ridges off: this much is given back, in metres.
const ROUNDED_OFF: f32 = 0.4;
/// On a terrace four cells in five are within this of one another, in
/// metres: the slopes of a house six metres wide already rise more.
const FLAT_WITHIN: f32 = 0.35;
/// The smallest body worth building, in m²: smaller bits are slivers.
const SLIVER: f32 = 4.0;

/// How a survey is looked through: what a fine one tells apart, a coarse one
/// has smeared together.
#[derive(Debug, Clone, Copy)]
struct Lens {
    /// Cells closer than this to the edge of the footprint are not trusted,
    /// in metres: there the survey sees half roof and half street.
    edge: f32,
    /// No body is narrower than this many cells.
    narrowest: usize,
    /// No body is smaller than this many cells.
    smallest: usize,
    /// A cut must explain at least this much of how the heights scatter (the
    /// sum of the squares it spares, m²).
    worth: f64,
    /// Pieces whose tops are this close, in metres, are the same body.
    same_level: f32,
    /// However many pieces are joined, the lowest and the highest of them
    /// are no further apart than this, in metres.
    widest: f32,
}

/// Through a coarse survey: a floor more over a small room is a body.
const COARSE: Lens = Lens {
    edge: 2.0,
    narrowest: 4,
    smallest: 24,
    worth: 70.0,
    same_level: 1.3,
    widest: 2.2,
};
/// Through a fine survey, a cell a metre: a shed in a yard and half a floor
/// between two houses are there to be seen. Found by cutting the town many
/// ways and comparing it, cell by cell, with the laser of 2008: finer than
/// this there are more houses and hardly fewer cells off.
const FINE: Lens = Lens {
    edge: 1.0,
    narrowest: 3,
    smallest: 16,
    worth: 25.0,
    same_level: 0.9,
    widest: 1.6,
};

type Ring = Vec<[f32; 2]>;
type Region = Vec<Ring>;

/// Whether nearly all of some cells (four in five) come from a fine survey.
fn mostly(fine: usize, cells: usize) -> bool {
    fine * 5 >= cells * 4
}

/// One of the bodies a footprint is made of.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Body {
    /// Its outline.
    pub ring: Vec<Vec2>,
    /// The yards inside it.
    pub holes: Vec<Vec<Vec2>>,
    /// Height of its top above the ground, in metres.
    pub height: f32,
    /// Whether a fine survey found it level on top: a terrace.
    pub level: bool,
}

/// The heights over a footprint, on a grid laid along it.
struct Grid {
    columns: usize,
    rows: usize,
    corner: Vec2,
    along: Vec2,
    across: Vec2,
    /// Whether the middle of each cell is inside the footprint.
    inside: Vec<bool>,
    /// The height of each trusted cell; `None` elsewhere.
    heights: Vec<Option<Sample>>,
    /// How the survey that measured it is looked through.
    lens: Lens,
}

impl Grid {
    /// Lays the grid along the footprint and reads the heights. Nothing if
    /// the footprint is too large, or too little of it was measured.
    fn laid(
        outline: &Polygon,
        yards: &[Polygon],
        measured: &dyn Fn(Vec2) -> Option<Sample>,
    ) -> Option<Self> {
        let frame = outline.oriented_box();
        let (along, across) = (frame.axis, frame.across());
        let columns = (frame.half_length * 2.0 / STEP).ceil() as usize + 2 * MARGIN;
        let rows = (frame.half_width * 2.0 / STEP).ceil() as usize + 2 * MARGIN;
        if columns * rows > MOST_CELLS {
            return None;
        }
        let corner = frame.centre
            - along * (frame.half_length + MARGIN as f32 * STEP)
            - across * (frame.half_width + MARGIN as f32 * STEP);
        let mut grid = Self {
            columns,
            rows,
            corner,
            along,
            across,
            inside: vec![false; columns * rows],
            heights: vec![None; columns * rows],
            lens: COARSE,
        };
        // How far inside the footprint each measured cell is.
        let mut depths = vec![0.0_f32; columns * rows];
        let (mut within, mut seen, mut fine) = (0, 0, 0);
        for cell in 0..columns * rows {
            let point = grid.middle(cell % columns, cell / columns);
            if !outline.contains(point) || yards.iter().any(|yard| yard.contains(point)) {
                continue;
            }
            grid.inside[cell] = true;
            within += 1;
            let Some(sample) = measured(point) else {
                continue;
            };
            seen += 1;
            fine += usize::from(sample.fine);
            grid.heights[cell] = Some(sample);
            depths[cell] = yards
                .iter()
                .map(|yard| yard.distance_to_edge(point))
                .fold(outline.distance_to_edge(point), f32::min);
        }
        if seen < FEWEST_CELLS || seen * 10 < within * 7 {
            return None;
        }
        if mostly(fine, seen) {
            grid.lens = FINE;
        }
        let edge = grid.lens.edge;
        let deep = depths.iter().filter(|depth| **depth >= edge).count();
        // A footprint too narrow to have a middle is taken edge and all.
        if deep >= FEWEST_CELLS && deep * 4 >= within {
            for (height, depth) in grid.heights.iter_mut().zip(&depths) {
                if *depth < edge {
                    *height = None;
                }
            }
        }
        Some(grid)
    }

    /// The middle of a cell, on the plan.
    fn middle(&self, i: usize, j: usize) -> Vec2 {
        self.corner
            + self.along * ((i as f32 + 0.5) * STEP)
            + self.across * ((j as f32 + 0.5) * STEP)
    }

    /// The ground of a body on the plan: its cells made one on the grid,
    /// where their corners are whole numbers, and only then turned to lie
    /// along the footprint. Turned one by one, the rows of a body miss each
    /// other by a hair wherever they are not equally long, and what is one
    /// house comes out as a bundle of strips a couple of metres wide.
    fn ground_of(&self, labels: &[Option<usize>], body: usize) -> Vec<Region> {
        let mut rows: Vec<Region> = Vec::new();
        for (j, row) in labels.chunks_exact(self.columns).enumerate() {
            let mut from = 0;
            for run in row.chunk_by(|a, b| a == b) {
                let to = from + run.len();
                if run.first() == Some(&Some(body)) {
                    rows.push(vec![
                        [(from, j), (to, j), (to, j + 1), (from, j + 1)]
                            .map(|(i, j)| [i as f32, j as f32])
                            .to_vec(),
                    ]);
                }
                from = to;
            }
        }
        let nothing: Vec<Region> = Vec::new();
        let mut ground = rows.overlay(&nothing, OverlayRule::Subject, FillRule::NonZero);
        for corner in ground.iter_mut().flatten().flatten() {
            let [i, j] = *corner;
            let point = self.corner + self.along * (i * STEP) + self.across * (j * STEP);
            *corner = point.to_array();
        }
        ground
    }

    /// The cells next to a cell: left, right, below, above.
    fn around(&self, cell: usize) -> impl Iterator<Item = usize> + use<> {
        let (i, j) = (cell % self.columns, cell / self.columns);
        let (columns, rows) = (self.columns, self.rows);
        [
            (i > 0).then(|| cell - 1),
            (i + 1 < columns).then(|| cell + 1),
            (j > 0).then(|| cell - columns),
            (j + 1 < rows).then(|| cell + columns),
        ]
        .into_iter()
        .flatten()
    }
}

/// A rectangle of cells: columns `i0..i1`, rows `j0..j1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rect {
    i0: usize,
    i1: usize,
    j0: usize,
    j1: usize,
}

/// What is summed over the trusted cells of a rectangle: how many, their
/// places, their heights and the products a plane through them needs.
type Moments = [f64; 10];

/// Running sums over the grid, to know those of any rectangle at once.
struct Sums {
    columns: usize,
    totals: Vec<Moments>,
}

impl Sums {
    fn of_grid(grid: &Grid) -> Self {
        let wide = grid.columns + 1;
        let mut totals = vec![[0.0; 10]; wide * (grid.rows + 1)];
        for j in 0..grid.rows {
            let mut row = [0.0; 10];
            for i in 0..grid.columns {
                if let Some(sample) = grid.heights[j * grid.columns + i] {
                    let (x, y, h) = (i as f64, j as f64, f64::from(sample.height));
                    let cell = [1.0, x, y, h, x * x, y * y, x * y, x * h, y * h, h * h];
                    for (sum, value) in row.iter_mut().zip(cell) {
                        *sum += value;
                    }
                }
                let above = totals[j * wide + i + 1];
                let here = &mut totals[(j + 1) * wide + i + 1];
                for ((total, above), row) in here.iter_mut().zip(above).zip(row) {
                    *total = above + row;
                }
            }
        }
        Self {
            columns: wide,
            totals,
        }
    }

    fn over(&self, rect: Rect) -> Moments {
        let at = |i: usize, j: usize| self.totals[j * self.columns + i];
        let (far, near, left, below) = (
            at(rect.i1, rect.j1),
            at(rect.i0, rect.j0),
            at(rect.i0, rect.j1),
            at(rect.i1, rect.j0),
        );
        std::array::from_fn(|index| far[index] + near[index] - left[index] - below[index])
    }
}

/// How much the heights of some cells scatter around the plane that fits
/// them best (the sum of the squares of what is left over). A plane steeper
/// than any roof is not allowed: around a step, a level is all that fits.
fn scatter(moments: &Moments) -> f64 {
    let [n, sx, sy, sh, sxx, syy, sxy, sxh, syh, shh] = *moments;
    if n < 1.0 {
        return 0.0;
    }
    let (cxx, cyy, cxy) = (sxx - sx * sx / n, syy - sy * sy / n, sxy - sx * sy / n);
    let (cxh, cyh) = (sxh - sx * sh / n, syh - sy * sh / n);
    let around_a_level = (shh - sh * sh / n).max(0.0);
    let spread = cxx * cyy - cxy * cxy;
    if n < 6.0 || spread <= 1e-9 * (cxx * cyy).max(1e-9) {
        return around_a_level;
    }
    let slope = (
        (cxh * cyy - cyh * cxy) / spread,
        (cyh * cxx - cxh * cxy) / spread,
    );
    if slope.0.hypot(slope.1) > STEEPEST {
        return around_a_level;
    }
    (around_a_level - slope.0 * cxh - slope.1 * cyh).max(0.0)
}

/// The best way to cut a rectangle in two, if any is worth it, and how much
/// it is worth.
fn cut(sums: &Sums, lens: Lens, rect: Rect) -> Option<(f64, Rect, Rect)> {
    let whole = scatter(&sums.over(rect));
    let mut best: Option<(f64, Rect, Rect)> = None;
    let mut consider = |one: Rect, other: Rect| {
        let (first, second) = (sums.over(one), sums.over(other));
        if first[0] < lens.smallest as f64 || second[0] < lens.smallest as f64 {
            return;
        }
        let gain = whole - scatter(&first) - scatter(&second);
        if gain >= lens.worth && best.as_ref().is_none_or(|(most, ..)| gain > *most) {
            best = Some((gain, one, other));
        }
    };
    for at in rect.i0 + lens.narrowest..=rect.i1.saturating_sub(lens.narrowest) {
        consider(Rect { i1: at, ..rect }, Rect { i0: at, ..rect });
    }
    for at in rect.j0 + lens.narrowest..=rect.j1.saturating_sub(lens.narrowest) {
        consider(Rect { j1: at, ..rect }, Rect { j0: at, ..rect });
    }
    best
}

/// Cuts a grid into rectangles, the most telling cut first: where a block is
/// so large that there are more cuts to make than pieces to make them into,
/// the ones left out are the least of all, and not those of whichever corner
/// came last.
fn pieces(grid: &Grid) -> Vec<Rect> {
    let sums = Sums::of_grid(grid);
    let whole = Rect {
        i0: 0,
        i1: grid.columns,
        j0: 0,
        j1: grid.rows,
    };
    let measured = grid.heights.iter().flatten().count();
    let most = MOST_PIECES + measured / CELLS_PER_PIECE;
    let mut pieces = vec![(whole, cut(&sums, grid.lens, whole))];
    while pieces.len() < most {
        let worth = |cut: &Option<(f64, Rect, Rect)>| cut.map_or(0.0, |(gain, ..)| gain);
        let next =
            (0..pieces.len()).max_by(|a, b| worth(&pieces[*a].1).total_cmp(&worth(&pieces[*b].1)));
        let Some((index, (_, one, other))) = next.and_then(|index| Some((index, pieces[index].1?)))
        else {
            break;
        };
        pieces[index] = (one, cut(&sums, grid.lens, one));
        pieces.push((other, cut(&sums, grid.lens, other)));
    }
    // Always in the same order, whatever the order of the cutting.
    let mut pieces: Vec<Rect> = pieces.into_iter().map(|(rect, _)| rect).collect();
    pieces.sort_by_key(|rect| (rect.j0, rect.i0));
    pieces
}

/// The height below which a share of some heights lies. They are sorted here.
fn share_below(heights: &mut [f32], share: f32) -> Option<f32> {
    heights.sort_by(f32::total_cmp);
    let last = heights.len().checked_sub(1)?;
    heights
        .get(((last as f32) * share).round() as usize)
        .copied()
}

/// To which group each of some things belongs, joining them two by two.
struct Groups(Vec<usize>);

impl Groups {
    fn of(&mut self, mut index: usize) -> usize {
        while self.0[index] != index {
            self.0[index] = self.0[self.0[index]];
            index = self.0[index];
        }
        index
    }
}

/// Cuts the grid into pieces and joins again those of the same level:
/// for each trusted cell, the body it belongs to.
fn labelled(grid: &Grid) -> Vec<Option<usize>> {
    let pieces = pieces(grid);

    // The level of each piece: near the top of what stands on it.
    let levels: Vec<Option<f32>> = pieces
        .iter()
        .map(|rect| {
            let mut heights: Vec<f32> = (rect.j0..rect.j1)
                .flat_map(|j| (rect.i0..rect.i1).map(move |i| j * grid.columns + i))
                .filter_map(|cell| grid.heights[cell].map(|sample| sample.height))
                .collect();
            share_below(&mut heights, 0.85)
        })
        .collect();

    // Neighbours of the same level are one body; the closest ones first.
    let mut pairs = Vec::new();
    for (first, one) in pieces.iter().enumerate() {
        for (second, other) in pieces.iter().enumerate().skip(first + 1) {
            let shared = |a0: usize, a1: usize, b0: usize, b1: usize| a1.min(b1) > a0.max(b0) + 1;
            let side_by_side = (one.i1 == other.i0 || other.i1 == one.i0)
                && shared(one.j0, one.j1, other.j0, other.j1);
            let one_above = (one.j1 == other.j0 || other.j1 == one.j0)
                && shared(one.i0, one.i1, other.i0, other.i1);
            if let (true, Some(a), Some(b)) =
                (side_by_side || one_above, levels[first], levels[second])
                && (a - b).abs() <= grid.lens.same_level
                && (a < YARD) == (b < YARD)
            {
                pairs.push(((a - b).abs(), first, second));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut groups = Groups((0..pieces.len()).collect());
    let mut spans: Vec<(f32, f32)> = levels
        .iter()
        .map(|level| level.map_or((0.0, 0.0), |level| (level, level)))
        .collect();
    for (_, first, second) in pairs {
        let (one, other) = (groups.of(first), groups.of(second));
        if one == other {
            continue;
        }
        let span = (
            spans[one].0.min(spans[other].0),
            spans[one].1.max(spans[other].1),
        );
        if span.1 - span.0 <= grid.lens.widest {
            groups.0[other] = one;
            spans[one] = span;
        }
    }

    let mut labels = vec![None; grid.columns * grid.rows];
    for (index, rect) in pieces.iter().enumerate() {
        let body = groups.of(index);
        for j in rect.j0..rect.j1 {
            for i in rect.i0..rect.i1 {
                let cell = j * grid.columns + i;
                if grid.heights[cell].is_some() {
                    labels[cell] = Some(body);
                }
            }
        }
    }
    labels
}

/// Gives the crumbs (stretches of a body smaller than a room, cut off from
/// the rest of it) to the neighbour they touch most.
fn without_crumbs(grid: &Grid, labels: &mut [Option<usize>]) {
    for _ in 0..3 {
        let mut visited = vec![false; labels.len()];
        let mut changed = false;
        for start in 0..labels.len() {
            let Some(body) = labels[start] else { continue };
            if visited[start] {
                continue;
            }
            // The stretch of this body around the cell, and who touches it.
            let mut stretch = vec![start];
            let mut touching: Vec<(usize, usize)> = Vec::new();
            visited[start] = true;
            let mut next = 0;
            while let Some(&cell) = stretch.get(next) {
                next += 1;
                for other in grid.around(cell) {
                    match labels[other] {
                        Some(same) if same == body => {
                            if !visited[other] {
                                visited[other] = true;
                                stretch.push(other);
                            }
                        }
                        Some(different) => {
                            match touching.iter_mut().find(|(who, _)| *who == different) {
                                Some((_, times)) => *times += 1,
                                None => touching.push((different, 1)),
                            }
                        }
                        None => {}
                    }
                }
            }
            if stretch.len() >= grid.lens.smallest {
                continue;
            }
            // The neighbour that touches most; the lower number if two do alike.
            touching.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            if let Some((neighbour, _)) = touching.first() {
                for cell in stretch {
                    labels[cell] = Some(*neighbour);
                }
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// Gives every cell that has no body (near the edge, outside, not measured)
/// that of the nearest cell that has one.
fn spread(grid: &Grid, labels: &mut [Option<usize>]) {
    let mut waiting: VecDeque<usize> = (0..labels.len())
        .filter(|cell| labels[*cell].is_some())
        .collect();
    while let Some(cell) = waiting.pop_front() {
        let body = labels[cell];
        for other in grid.around(cell) {
            if labels[other].is_none() {
                labels[other] = body;
                waiting.push_back(other);
            }
        }
    }
}

/// A ring without the points that add nothing: twice the same, or in the
/// middle of a straight side.
pub(crate) fn tidy(ring: &[[f32; 2]]) -> Vec<Vec2> {
    let mut points: Vec<Vec2> = Vec::with_capacity(ring.len());
    for point in ring.iter().copied().map(Vec2::from_array) {
        if points.last().is_none_or(|last| last.distance(point) > 0.01) {
            points.push(point);
        }
    }
    while points.len() > 1 && points[0].distance(points[points.len() - 1]) <= 0.01 {
        points.pop();
    }
    let mut kept = Vec::with_capacity(points.len());
    for (index, point) in points.iter().enumerate() {
        let before = points[(index + points.len() - 1) % points.len()];
        let after = points[(index + 1) % points.len()];
        let (arriving, leaving) = (*point - before, after - *point);
        let bend = arriving.perp_dot(leaving).abs();
        let straight =
            bend <= 0.002 * arriving.length() * leaving.length() && arriving.dot(leaving) > 0.0;
        if !straight {
            kept.push(*point);
        }
    }
    kept
}

/// Narrower than this, in metres, a needle or a notch in an outline is where
/// two lines that should be one missed each other.
const NEEDLE: f32 = 0.05;

/// A ring that can be the outline of a building: as it is if it can, else
/// without its needles (a side that runs back over the one before) and
/// without the points a hand from the next, which is what makes a ring cut
/// out of a footprint cross itself.
fn mended(ring: Vec<Vec2>) -> Vec<Vec2> {
    if Polygon::new(ring.iter().copied()).is_ok() {
        return ring;
    }
    let mut points = ring.clone();
    loop {
        let count = points.len();
        if count < 4 {
            return ring;
        }
        let spare = (0..count).find(|index| {
            let (before, here, after) = (
                points[(index + count - 1) % count],
                points[*index],
                points[(index + 1) % count],
            );
            let (arriving, leaving) = (here - before, after - here);
            // How far the shorter side is from the line of the longer one.
            let apart = arriving.perp_dot(leaving).abs()
                / arriving.length().max(leaving.length()).max(NEEDLE);
            arriving.length() < NEEDLE || (apart < NEEDLE && arriving.dot(leaving) < 0.0)
        });
        match spare {
            Some(index) => points.remove(index),
            None => return points,
        };
    }
}

/// Area inside a ring, whichever way it turns.
pub(crate) fn area(ring: &[Vec2]) -> f32 {
    let mut doubled = 0.0;
    for (index, point) in ring.iter().enumerate() {
        doubled += point.perp_dot(ring[(index + 1) % ring.len()]);
    }
    doubled.abs() * 0.5
}

/// What stands on a footprint taken as one body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Top {
    /// Height of its top above the ground, in metres.
    pub height: f32,
    /// Whether a fine survey found it level on top: a terrace.
    pub level: bool,
}

/// The fewest cells that say how high a footprint is.
const FEWEST_ON_TOP: usize = 6;

/// How high what stands on a footprint is, taken as one body: a house
/// somebody told from its block, whatever the heights around it do. The
/// cells near its edge are trusted only if there are too few others.
/// Nothing where too little was measured.
pub(crate) fn top(
    outline: &Polygon,
    yards: &[Polygon],
    measured: &dyn Fn(Vec2) -> Option<Sample>,
) -> Option<Top> {
    let bounds = outline.bounds();
    let (columns, rows) = (
        (bounds.size().x / STEP).ceil() as usize,
        (bounds.size().y / STEP).ceil() as usize,
    );
    if columns * rows > MOST_CELLS {
        return None;
    }
    let (mut deep, mut all): (Vec<Sample>, Vec<Sample>) = (Vec::new(), Vec::new());
    for cell in 0..columns * rows {
        let point = bounds.min
            + Vec2::new(
                ((cell % columns) as f32 + 0.5) * STEP,
                ((cell / columns) as f32 + 0.5) * STEP,
            );
        if !outline.contains(point) || yards.iter().any(|yard| yard.contains(point)) {
            continue;
        }
        let Some(sample) = measured(point) else {
            continue;
        };
        all.push(sample);
        let depth = yards
            .iter()
            .map(|yard| yard.distance_to_edge(point))
            .fold(outline.distance_to_edge(point), f32::min);
        let edge = if sample.fine { FINE.edge } else { COARSE.edge };
        if depth >= edge {
            deep.push(sample);
        }
    }
    let trusted = if deep.len() >= 2 * FEWEST_ON_TOP {
        deep
    } else {
        all
    };
    if trusted.len() < FEWEST_ON_TOP {
        return None;
    }
    let mostly_fine = mostly(
        trusted.iter().filter(|sample| sample.fine).count(),
        trusted.len(),
    );
    let mut heights: Vec<f32> = trusted.iter().map(|sample| sample.height).collect();
    let (top, low) = (
        share_below(&mut heights, 0.9)?,
        share_below(&mut heights, 0.1)?,
    );
    Some(Top {
        height: top + if mostly_fine { 0.0 } else { ROUNDED_OFF },
        level: mostly_fine && low >= YARD && top - low < FLAT_WITHIN,
    })
}

/// How high a piece of a body is, by the cells of the body that fall in
/// it: its top and its low parts. Nothing if they are too few to tell.
fn over(cells: &[(Vec2, f32)], ring: &[Vec2]) -> Option<(f32, f32)> {
    let inside = |point: Vec2| {
        let mut within = false;
        for (index, a) in ring.iter().enumerate() {
            let b = ring[(index + 1) % ring.len()];
            if (a.y > point.y) != (b.y > point.y)
                && point.x < a.x + (point.y - a.y) * (b.x - a.x) / (b.y - a.y)
            {
                within = !within;
            }
        }
        within
    };
    let mut heights: Vec<f32> = cells
        .iter()
        .filter(|(place, _)| inside(*place))
        .map(|(_, height)| *height)
        .collect();
    if heights.len() < FEWEST_ON_TOP {
        return None;
    }
    Some((
        share_below(&mut heights, 0.9)?,
        share_below(&mut heights, 0.1)?,
    ))
}

/// The bodies a footprint is made of, by the heights measured over it.
///
/// Nothing if there is nothing to tell apart (one body, no yard), if too
/// little was measured, or if the pieces do not add up to the footprint: the
/// building then stays as the map draws it.
pub(crate) fn bodies(
    outline: &Polygon,
    yards: &[Polygon],
    measured: &dyn Fn(Vec2) -> Option<Sample>,
) -> Option<Vec<Body>> {
    let grid = Grid::laid(outline, yards, measured)?;
    let mut labels = labelled(&grid);
    without_crumbs(&grid, &mut labels);

    // What stands on each body, from its trusted cells.
    let count = labels.iter().flatten().max().map_or(0, |last| last + 1);
    let mut heights: Vec<Vec<f32>> = vec![Vec::new(); count];
    let mut places: Vec<Vec<(Vec2, f32)>> = vec![Vec::new(); count];
    let mut fine = vec![0_usize; count];
    for (cell, label) in labels.iter().enumerate() {
        if let (Some(body), Some(sample)) = (label, grid.heights[cell]) {
            heights[*body].push(sample.height);
            places[*body].push((
                grid.middle(cell % grid.columns, cell / grid.columns),
                sample.height,
            ));
            fine[*body] += usize::from(sample.fine);
        }
    }
    spread(&grid, &mut labels);

    let footprint: Region = std::iter::once(outline.points().to_vec())
        .chain(yards.iter().map(|yard| {
            let mut ring = yard.points().to_vec();
            ring.reverse();
            ring
        }))
        .map(|ring| ring.iter().map(Vec2::to_array).collect())
        .collect();
    let footprint = vec![footprint];
    let whole: f32 = outline.area() - yards.iter().map(Polygon::area).sum::<f32>();

    let mut found = Vec::new();
    let (mut built, mut open) = (0.0_f32, 0.0_f32);
    for (body, of_body) in heights.iter_mut().enumerate() {
        let cells = of_body.len();
        let (Some(top), Some(low)) = (share_below(of_body, 0.9), share_below(of_body, 0.1)) else {
            continue;
        };
        let ground = grid.ground_of(&labels, body);
        let shapes = ground.overlay(&footprint, OverlayRule::Intersect, FillRule::NonZero);
        let mostly_fine = mostly(fine[body], cells);
        let pieces = shapes.len();
        for shape in shapes {
            let mut rings = shape.iter().map(|ring| tidy(ring));
            let Some(ring) = rings.next().map(mended) else {
                continue;
            };
            let holes: Vec<Vec<Vec2>> = rings.filter(|hole| hole.len() >= 3).collect();
            let size = area(&ring) - holes.iter().map(|hole| area(hole)).sum::<f32>();
            // Where the footprint leaves a body in several pieces, each is
            // as high as what was measured over itself: one height for all
            // would raise the low wing of a block to the top of the high one.
            let (top, low) = (pieces > 1)
                .then(|| over(&places[body], &ring))
                .flatten()
                .unwrap_or((top, low));
            let is_yard = top < YARD;
            if is_yard {
                open += size;
                continue;
            }
            built += size;
            if ring.len() < 3 || size < SLIVER {
                continue;
            }
            found.push(Body {
                ring,
                holes,
                height: top + if mostly_fine { 0.0 } else { ROUNDED_OFF },
                level: mostly_fine && low >= YARD && top - low < FLAT_WITHIN,
            });
        }
    }
    // The pieces must make the footprint again, give or take the slivers.
    let adds_up = (built + open - whole).abs() <= 0.03 * whole + 2.0;
    let something_to_tell =
        found.len() > 1 || (open >= grid.lens.smallest as f32 && !found.is_empty());
    (adds_up && something_to_tell).then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polygon(points: &[(f32, f32)]) -> Polygon {
        Polygon::new(points.iter().map(|(x, y)| Vec2::new(*x, *y))).expect("an outline")
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "answers as a survey does: with a height or with nothing"
    )]
    fn coarse(height: f32) -> Option<Sample> {
        Some(Sample {
            height,
            fine: false,
        })
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "answers as a survey does: with a height or with nothing"
    )]
    fn fine(height: f32) -> Option<Sample> {
        Some(Sample { height, fine: true })
    }

    fn areas(bodies: &[Body]) -> f32 {
        bodies
            .iter()
            .map(|body| area(&body.ring) - body.holes.iter().map(|hole| area(hole)).sum::<f32>())
            .sum()
    }

    /// A block 40 m by 20 m.
    fn block() -> Polygon {
        polygon(&[(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (0.0, 20.0)])
    }

    #[test]
    fn a_block_of_one_height_stays_whole() {
        assert_eq!(bodies(&block(), &[], &|_| coarse(10.0)), None);
    }

    #[test]
    fn a_tall_house_next_to_a_low_one_makes_two_bodies() {
        let found = bodies(&block(), &[], &|at| {
            coarse(if at.x < 15.0 { 16.0 } else { 9.0 })
        })
        .expect("two bodies");
        assert_eq!(found.len(), 2, "{found:?}");
        let tall = found
            .iter()
            .find(|body| body.height > 14.0)
            .expect("the tall one");
        let low = found
            .iter()
            .find(|body| body.height < 11.0)
            .expect("the low one");
        // The wall between them is where the heights change, to a metre.
        let reach = |body: &Body| {
            body.ring
                .iter()
                .fold((f32::MAX, f32::MIN), |(low, high), point| {
                    (low.min(point.x), high.max(point.x))
                })
        };
        assert!((reach(tall).1 - 15.0).abs() <= 1.0, "{:?}", reach(tall));
        assert!((reach(low).0 - 15.0).abs() <= 1.0, "{:?}", reach(low));
        // Together they are the block, and the fronts are still its fronts.
        assert!((areas(&found) - 800.0).abs() < 1.0);
        assert!((reach(tall).0).abs() < 0.01 && (reach(low).1 - 40.0).abs() < 0.01);
        // A coarse survey rounds the tops off: a little is given back.
        assert!((tall.height - 16.4).abs() < 0.05 && (low.height - 9.4).abs() < 0.05);
    }

    #[test]
    fn an_outline_with_a_needle_loses_the_needle_and_nothing_else() {
        // Cut out of a block near piazza Cavour: one side ran 6 m past the
        // corner and back, and the whole block was built as a single box.
        let needle = [
            (58.411, 66.012),
            (51.961, 61.410),
            (61.229, 49.531),
            (74.772, 59.808),
            (69.854, 56.076),
            (58.472, 71.077),
            (56.189, 69.297),
        ]
        .map(|(x, y)| Vec2::new(x, y));
        assert!(Polygon::new(needle).is_err());
        let outline = Polygon::new(mended(needle.to_vec())).expect("an outline");
        assert_eq!(outline.points().len(), 6);
        assert!((outline.area() - area(&needle)).abs() < 0.5);
        // A sound outline is left as it is, down to its shortest side.
        let sound = [(0.0, 0.0), (9.0, 0.0), (9.0, 7.0), (0.02, 7.0), (0.0, 6.97)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        assert_eq!(mended(sound.clone()), sound);
    }

    #[test]
    fn a_house_that_bends_on_a_block_that_lies_askew_is_one_body() {
        // A tall house along two sides of the block, a low one in the corner
        // between: its rows of cells are not all as long. The block lies at
        // some angle to the axes, as blocks do.
        for degrees in [0.0_f32, 17.0, 33.0, 52.0, 71.0] {
            let turn = Vec2::from_angle(degrees.to_radians());
            let place = Vec2::new(-133.7, 212.3);
            let corners = [(0.0, 0.0), (40.0, 0.0), (40.0, 24.0), (0.0, 24.0)]
                .map(|(x, y)| Vec2::new(x, y).rotate(turn) + place);
            let askew = Polygon::new(corners).expect("a block");
            let found = bodies(&askew, &[], &|at| {
                let here = (at - place).rotate(Vec2::new(turn.x, -turn.y));
                coarse(if here.x > 16.0 && here.y > 11.0 {
                    7.0
                } else {
                    15.0
                })
            })
            .expect("two bodies");
            assert_eq!(found.len(), 2, "at {degrees} degrees: {found:?}");
            assert!((areas(&found) - 960.0).abs() < 1.0);
        }
    }

    #[test]
    fn the_two_wings_of_a_body_are_each_as_high_as_what_stands_on_them() {
        // Two wings 12 m wide on a low base; over them the heights come down
        // from west to east as one slope would: the cut finds one body, and
        // the footprint leaves it in two pieces.
        let wings = polygon(&[
            (0.0, 0.0),
            (40.0, 0.0),
            (40.0, 30.0),
            (28.0, 30.0),
            (28.0, 8.0),
            (12.0, 8.0),
            (12.0, 30.0),
            (0.0, 30.0),
        ]);
        let found = bodies(&wings, &[], &|at| {
            coarse(if at.y < 8.0 { 0.3 } else { 20.0 - 0.3 * at.x })
        })
        .expect("two wings");
        let wing = |x: f32| {
            found
                .iter()
                .find(|body| {
                    Polygon::new(body.ring.iter().copied())
                        .is_ok_and(|ring| ring.contains(Vec2::new(x, 20.0)))
                })
                .unwrap_or_else(|| panic!("no wing at {x}: {found:?}"))
        };
        // West about 19 m, east about 10: not both as high as the west one.
        assert!(wing(6.0).height > 18.0, "{:?}", wing(6.0));
        assert!(wing(34.0).height < 12.5, "{:?}", wing(34.0));
    }

    #[test]
    fn a_pitched_roof_is_one_body_not_a_flight_of_steps() {
        // A ridge along the middle, two metres above the eaves.
        let roof = |at: Vec2| coarse(9.0 + 2.0 * (1.0 - (at.y - 10.0).abs() / 10.0));
        assert_eq!(bodies(&block(), &[], &roof), None);
        // The same roof on a house next to a taller one: still two bodies.
        let two = |at: Vec2| {
            let pitched = 2.0 * (1.0 - (at.y - 10.0).abs() / 10.0);
            coarse(if at.x < 18.0 { 15.0 } else { 8.0 } + pitched)
        };
        assert_eq!(bodies(&block(), &[], &two).expect("two bodies").len(), 2);
    }

    #[test]
    fn a_yard_in_the_middle_is_left_open() {
        // Ten metres by ten of nothing, away from the fronts.
        let yard = |at: Vec2| {
            coarse(
                if (15.0..25.0).contains(&at.x) && (5.0..15.0).contains(&at.y) {
                    0.3
                } else {
                    11.0
                },
            )
        };
        let found = bodies(&block(), &[], &yard).expect("a block around a yard");
        assert!(found.iter().all(|body| body.height > 10.0), "{found:?}");
        let built = areas(&found);
        assert!((built - 700.0).abs() < 45.0, "built {built}");
        // Nothing is built in the middle of the yard.
        let middle = Vec2::new(20.0, 10.0);
        for body in &found {
            let ring = Polygon::new(body.ring.iter().copied()).expect("a ring");
            let in_a_hole = body.holes.iter().any(|hole| {
                Polygon::new(hole.iter().copied()).is_ok_and(|hole| hole.contains(middle))
            });
            assert!(!ring.contains(middle) || in_a_hole, "{body:?}");
        }
    }

    #[test]
    fn a_terrace_seen_by_a_fine_survey_is_level() {
        let found = bodies(&block(), &[], &|at| {
            fine(if at.x < 20.0 { 12.0 } else { 6.0 })
        })
        .expect("two bodies");
        assert!(found.iter().all(|body| body.level), "{found:?}");
        // A fine survey is taken at its word: nothing is given back.
        assert!(found.iter().any(|body| (body.height - 12.0).abs() < 0.05));
        let pitched = bodies(&block(), &[], &|at| {
            fine(if at.x < 20.0 { 12.0 } else { 6.0 } + (at.y - 10.0).abs() * 0.3)
        })
        .expect("two bodies");
        assert!(pitched.iter().all(|body| !body.level), "{pitched:?}");
    }

    #[test]
    fn a_fine_survey_tells_apart_what_a_coarse_one_smears_together() {
        // Two houses a metre and a half one lower than the other, and a shed
        // six metres by six in the corner of the lower.
        let heights = |at: Vec2| match (at.x, at.y) {
            (x, _) if x < 22.0 => 10.0,
            (x, y) if x > 34.0 && y > 14.0 => 4.0,
            _ => 8.5,
        };
        let found = bodies(&block(), &[], &|at| fine(heights(at))).expect("three bodies");
        assert_eq!(found.len(), 3, "{found:?}");
        for height in [10.0, 8.5, 4.0] {
            assert!(
                found.iter().any(|body| (body.height - height).abs() < 0.05),
                "{height}: {found:?}"
            );
        }
        // As fine as it is, the smear of a coarse survey is not a body.
        let smeared = bodies(&block(), &[], &|at| coarse(heights(at)));
        assert!(smeared.is_none_or(|found| found.len() < 3));
    }

    #[test]
    fn the_slopes_of_a_narrow_house_are_no_terrace() {
        // Six metres wide: from the walls to the ridge it rises 1.1 m.
        let house = polygon(&[(0.0, 0.0), (6.0, 0.0), (6.0, 14.0), (0.0, 14.0)]);
        let pitched = |at: Vec2| fine(9.0 - 0.38 * (at.x - 3.0).abs());
        assert!(!top(&house, &[], &pitched).expect("measured").level);
        assert!(top(&house, &[], &|_| fine(9.0)).expect("measured").level);
    }

    #[test]
    fn the_cut_follows_the_footprint_however_it_is_turned() {
        // The same block, turned by thirty degrees: the heights change along it.
        let (sin, cos) = (0.5_f32, 0.866_025_4_f32);
        let turned = |x: f32, y: f32| Vec2::new(x * cos - y * sin, x * sin + y * cos);
        let outline = Polygon::new([
            turned(0.0, 0.0),
            turned(40.0, 0.0),
            turned(40.0, 20.0),
            turned(0.0, 20.0),
        ])
        .expect("an outline");
        let along = |at: Vec2| at.x * cos + at.y * sin;
        let found = bodies(&outline, &[], &|at| {
            coarse(if along(at) < 22.0 { 7.0 } else { 13.0 })
        })
        .expect("two bodies");
        assert_eq!(found.len(), 2);
        assert!((areas(&found) - 800.0).abs() < 1.5);
        for body in &found {
            // Four corners each: the wall between them is straight.
            assert_eq!(body.ring.len(), 4, "{body:?}");
        }
    }

    #[test]
    fn a_courtyard_of_the_map_stays_a_courtyard() {
        let yard = polygon(&[(16.0, 6.0), (24.0, 6.0), (24.0, 14.0), (16.0, 14.0)]);
        let found = bodies(&block(), std::slice::from_ref(&yard), &|at| {
            coarse(if at.x < 12.0 { 15.0 } else { 9.0 })
        })
        .expect("two bodies");
        assert!(
            (areas(&found) - (800.0 - 64.0)).abs() < 1.5,
            "{}",
            areas(&found)
        );
        assert!(found.iter().any(|body| !body.holes.is_empty()), "{found:?}");
    }

    #[test]
    fn too_little_measured_leaves_the_building_alone() {
        // Half of the block has no height at all.
        let half = |at: Vec2| {
            (at.x < 20.0).then_some(Sample {
                height: 9.0,
                fine: false,
            })
        };
        assert_eq!(bodies(&block(), &[], &half), None);
        let tiny = polygon(&[(0.0, 0.0), (6.0, 0.0), (6.0, 5.0), (0.0, 5.0)]);
        assert_eq!(
            bodies(&tiny, &[], &|at| coarse(if at.x < 3.0 {
                12.0
            } else {
                6.0
            })),
            None
        );
    }

    #[test]
    fn a_footprint_taken_as_one_body_is_as_high_as_its_roof() {
        // A house 8 m wide in a block: a ridge at 12 m along its middle,
        // eaves at 9 m, and the street (nothing built) just outside.
        let house = polygon(&[(0.0, 0.0), (8.0, 0.0), (8.0, 12.0), (0.0, 12.0)]);
        let roof = |at: Vec2| coarse(12.0 - (at.x - 4.0).abs() * 0.75);
        let pitched = top(&house, &[], &roof).expect("measured");
        // Nine tenths of the roof are below 11.6 m; a coarse survey rounds
        // the ridge off.
        assert!((pitched.height - 12.0).abs() < 0.6, "{pitched:?}");
        assert!(!pitched.level);
        // A terrace seen by a fine survey is level.
        let terrace = top(&house, &[], &|_| fine(9.0)).expect("measured");
        assert!(
            (terrace.height - 9.0).abs() < 1e-4 && terrace.level,
            "{terrace:?}"
        );
        // Where nothing was measured, nothing is said.
        assert_eq!(top(&house, &[], &|_| None), None);
    }

    #[test]
    fn the_same_heights_give_the_same_bodies() {
        let heights = |at: Vec2| {
            let ripple = ((at.x * 0.37).fract() + (at.y * 0.53).fract()) * 0.2;
            coarse(6.0 + ripple + if at.x > 25.0 { 6.0 } else { 0.0 })
        };
        assert_eq!(
            bodies(&block(), &[], &heights),
            bodies(&block(), &[], &heights)
        );
    }
}
