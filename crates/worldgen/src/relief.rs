//! Laying flat things on ground that is not flat.
//!
//! The ground of a city is a lattice of triangles
//! ([`Terrain`](rimini_domain::terrain::Terrain)): inside each of them it is
//! a plane. So whatever is cut along the lines of the lattice lies on the
//! ground exactly, piece by piece, and two pieces that touch on the plan
//! still touch once each corner is lifted to the height of the ground under
//! it: no cracks, whoever cut them and in what order.

use std::collections::BTreeMap;

use glam::Vec2;
use rimini_domain::terrain::Terrain;

/// Pieces smaller than this, in m², are left out: dust of the cutting.
const DUST: f32 = 1e-5;
/// A triangle of the lattice with less than this, in m², left uncovered is
/// covered: the rounding of the numbers leaves that much.
const ALL_BUT: f32 = 2e-3;
/// Two convex parts whose outline together holds less than this, in m², of
/// ground that is neither of them are one convex part.
const JOINED: f32 = 4e-4;

/// The lines of a lattice, counted in cells from its south-west corner.
#[derive(Debug, Clone, Copy)]
struct Lattice {
    origin: Vec2,
    step: f32,
    /// Cells from west to east and from south to north.
    cells: (i32, i32),
}

impl Lattice {
    fn of(terrain: &Terrain) -> Self {
        let cells = |corners: usize| i32::try_from(corners.saturating_sub(1)).unwrap_or(i32::MAX);
        Self {
            origin: terrain.origin(),
            step: terrain.step(),
            cells: (cells(terrain.columns()), cells(terrain.rows())),
        }
    }

    /// The line number `index` going east (a meridian of the lattice).
    fn east(&self, index: i32) -> f32 {
        self.origin.x + index as f32 * self.step
    }

    /// The line number `index` going north.
    fn north(&self, index: i32) -> f32 {
        self.origin.y + index as f32 * self.step
    }

    /// The strips (or rows) a stretch from `low` to `high` reaches into:
    /// `-1` is everything before the lattice, `cells` everything after it.
    fn reach(&self, low: f32, high: f32, origin: f32, cells: i32) -> (i32, i32) {
        let cell = |value: f32| (((value - origin) / self.step).floor() as i32).clamp(-1, cells);
        (cell(low), cell(high))
    }
}

/// What is left of a convex outline on the side of a line where `side` is
/// not negative. `fix` puts a new corner exactly on the line.
fn kept(
    outline: &[Vec2],
    side: impl Fn(Vec2) -> f32,
    fix: impl Fn(Vec2) -> Vec2,
    into: &mut Vec<Vec2>,
) {
    into.clear();
    for (index, &from) in outline.iter().enumerate() {
        let to = outline[(index + 1) % outline.len()];
        let (before, after) = (side(from), side(to));
        if before >= 0.0 {
            into.push(from);
        }
        if (before > 0.0 && after < 0.0) || (before < 0.0 && after > 0.0) {
            // The same crossing whichever side asks: a sign changes nothing.
            let part = before.abs() / (before.abs() + after.abs());
            into.push(fix(from + (to - from) * part));
        }
    }
}

/// A convex outline as a fan of triangles.
fn fanned(outline: &[Vec2], into: &mut Vec<[Vec2; 3]>) {
    let Some((&first, rest)) = outline.split_first() else {
        return;
    };
    for pair in rest.windows(2) {
        if (pair[0] - first).perp_dot(pair[1] - first) * 0.5 > DUST {
            into.push([first, pair[0], pair[1]]);
        }
    }
}

/// The smallest convex outline around some points, counter-clockwise, with
/// no point left on a straight side.
fn hull(points: &mut Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    let mut outline: Vec<Vec2> = Vec::with_capacity(points.len() + 1);
    // Keeps the outline turning left: a point that would make it turn right
    // (or go straight) takes the place of those before it.
    let add = |outline: &mut Vec<Vec2>, point: Vec2, fixed: usize| {
        while outline.len() > fixed + 1 {
            let (before, last) = (outline[outline.len() - 2], outline[outline.len() - 1]);
            if (last - before).perp_dot(point - last) > 0.0 {
                break;
            }
            outline.pop();
        }
        outline.push(point);
    };
    // Along the bottom from west to east, then back along the top.
    for &point in points.iter() {
        add(&mut outline, point, 0);
    }
    let bottom = outline.len().saturating_sub(1);
    for &point in points.iter().rev().skip(1) {
        add(&mut outline, point, bottom);
    }
    // The way back ends where the way out began.
    outline.pop();
    outline
}

/// The ground a convex outline covers, in m².
fn covered_by(outline: &[Vec2]) -> f32 {
    let Some((&first, rest)) = outline.split_first() else {
        return 0.0;
    };
    rest.windows(2)
        .map(|pair| (pair[0] - first).perp_dot(pair[1] - first) * 0.5)
        .sum()
}

/// What has been cut so far inside one triangle of the lattice: convex
/// parts, none over another, each with the ground it covers.
#[derive(Default)]
struct Facet {
    covered: f32,
    parts: Vec<(Vec<Vec2>, f32)>,
}

impl Facet {
    /// One more convex part. Slivers of one straight band, more often than
    /// not: where two parts make one convex part together, they become it,
    /// and say the same with fewer corners.
    fn add(&mut self, part: &[Vec2]) {
        let area = covered_by(part);
        if area <= DUST {
            return;
        }
        self.covered += area;
        self.parts.push((part.to_vec(), area));
        // The newcomer may join one part, and the two together a third.
        let mut newest = self.parts.len() - 1;
        'joining: loop {
            for other in 0..self.parts.len() {
                if other == newest {
                    continue;
                }
                let mut corners = [
                    self.parts[other].0.as_slice(),
                    self.parts[newest].0.as_slice(),
                ]
                .concat();
                let around = hull(&mut corners);
                let together = self.parts[other].1 + self.parts[newest].1;
                if covered_by(&around) - together < JOINED {
                    self.parts[other] = (around, together);
                    self.parts.swap_remove(newest);
                    // What was last may have moved into the place of the newcomer.
                    newest = if other == self.parts.len() {
                        newest
                    } else {
                        other
                    };
                    continue 'joining;
                }
            }
            return;
        }
    }
}

/// What is left of a convex outline between two lines across an axis of
/// the plan (0: from west to east, 1: from south to north). A line that is
/// not given is no limit. `spare` is room to work in.
fn between(
    outline: &mut Vec<Vec2>,
    axis: usize,
    low: Option<f32>,
    high: Option<f32>,
    spare: &mut Vec<Vec2>,
) {
    for (line, sign) in [(low, 1.0), (high, -1.0)] {
        let Some(line) = line else {
            continue;
        };
        let on_the_line = |mut point: Vec2| {
            point[axis] = line;
            point
        };
        kept(
            outline,
            |point| sign * (point[axis] - line),
            on_the_line,
            spare,
        );
        std::mem::swap(outline, spare);
    }
}

/// From where to where an outline reaches along an axis of the plan.
fn extent(outline: &[Vec2], axis: usize) -> (f32, f32) {
    outline
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), point| {
            (low.min(point[axis]), high.max(point[axis]))
        })
}

/// Cuts triangles of the plan (counter-clockwise, none over another) along
/// the lines of the lattice of a terrain: every piece that comes back lies
/// inside one triangle of the lattice, where the ground is a plane. Where
/// the pieces fill a triangle of the lattice, that triangle comes back
/// whole instead of them: most of a town is the middle of something.
pub(crate) fn on_the_lattice(terrain: &Terrain, triangles: &[[Vec2; 3]]) -> Vec<[Vec2; 3]> {
    let lattice = Lattice::of(terrain);
    let (columns, rows) = lattice.cells;
    // A line of the lattice, if the lattice has it: beyond its first and
    // its last there is nothing to cut along.
    let line = |index: i32, cells: i32, at: &dyn Fn(i32) -> f32| {
        (0..=cells).contains(&index).then(|| at(index))
    };
    // In the order of the lattice: the same triangles, the same pieces.
    let mut facets: BTreeMap<(i32, i32, bool), Facet> = BTreeMap::new();
    let mut pieces = Vec::with_capacity(triangles.len() * 2);
    let (mut strip, mut cell, mut half, mut spare) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for triangle in triangles {
        let (west, east) = extent(triangle, 0);
        let (first, last) = lattice.reach(west, east, lattice.origin.x, columns);
        for column in first..=last {
            // The strip between two meridians of the lattice.
            strip.clear();
            strip.extend_from_slice(triangle);
            let meridian = |index: i32| line(index, columns, &|index| lattice.east(index));
            between(
                &mut strip,
                0,
                meridian(column),
                meridian(column + 1),
                &mut spare,
            );
            if strip.len() < 3 {
                continue;
            }
            let (south, north) = extent(&strip, 1);
            let (first, last) = lattice.reach(south, north, lattice.origin.y, rows);
            for row in first..=last {
                cell.clear();
                cell.extend_from_slice(&strip);
                let parallel = |index: i32| line(index, rows, &|index| lattice.north(index));
                between(&mut cell, 1, parallel(row), parallel(row + 1), &mut spare);
                if cell.len() < 3 {
                    continue;
                }
                if !((0..columns).contains(&column) && (0..rows).contains(&row)) {
                    // Beyond the lattice the ground goes on as its edge
                    // left it: a plane from one line to the next.
                    fanned(&cell, &mut pieces);
                    continue;
                }
                // The diagonal of the cell, from south-east to north-west.
                let diagonal = lattice.east(column) + lattice.north(row) + lattice.step;
                for north_east in [false, true] {
                    let sign = if north_east { -1.0 } else { 1.0 };
                    let side = |point: Vec2| sign * (diagonal - (point.x + point.y));
                    kept(&cell, side, |point| point, &mut half);
                    if half.len() >= 3 {
                        facets
                            .entry((column, row, north_east))
                            .or_default()
                            .add(&half);
                    }
                }
            }
        }
    }
    let whole = lattice.step * lattice.step * 0.5;
    for ((column, row, north_east), facet) in facets {
        if facet.covered < whole - ALL_BUT {
            for (part, _) in &facet.parts {
                fanned(part, &mut pieces);
            }
            continue;
        }
        let (west, south) = (lattice.east(column), lattice.north(row));
        let (east, north) = (lattice.east(column + 1), lattice.north(row + 1));
        let (south_east, north_west) = (Vec2::new(east, south), Vec2::new(west, north));
        pieces.push(if north_east {
            [south_east, Vec2::new(east, north), north_west]
        } else {
            [Vec2::new(west, south), south_east, north_west]
        });
    }
    pieces
}

/// A stretch from one point to another, cut where it crosses the lines of
/// the lattice of a terrain: the points in order, both ends included. On
/// flat ground, the two ends alone.
pub(crate) fn along(terrain: &Terrain, from: Vec2, to: Vec2) -> Vec<Vec2> {
    terrain.along(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cells of ten metres from the origin, 4 by 3 of them, on a ground
    /// that is no plane: every corner has a height of its own.
    fn hills() -> Terrain {
        let heights = (0..20)
            .map(|index: u16| {
                let (column, row) = (f32::from(index % 5), f32::from(index / 5));
                (column * 1.7 + row * row * 0.9 + column * row * 0.4) % 5.0
            })
            .collect();
        Terrain::new(Vec2::ZERO, 10.0, 5, heights).expect("a terrain")
    }

    fn area(triangle: &[Vec2; 3]) -> f32 {
        (triangle[1] - triangle[0]).perp_dot(triangle[2] - triangle[0]) * 0.5
    }

    #[test]
    fn pieces_cover_the_same_ground_and_each_lies_in_one_triangle_of_the_lattice() {
        let terrain = hills();
        // One triangle across the whole lattice and beyond it on every side.
        let wide = [
            Vec2::new(-13.0, -7.0),
            Vec2::new(57.0, 4.0),
            Vec2::new(21.0, 44.0),
        ];
        let pieces = on_the_lattice(&terrain, &[wide]);
        assert!(pieces.len() > 20, "{} pieces", pieces.len());
        let covered: f32 = pieces.iter().map(area).sum();
        assert!((covered - area(&wide)).abs() < 0.05, "{covered}");
        for piece in &pieces {
            assert!(
                area(piece) > 0.0,
                "counter-clockwise, like the triangle cut"
            );
            // The ground is a plane under the piece: half way along each
            // side, and in the middle, it is where the corners say.
            let [a, b, c] = piece.map(|point| terrain.height_at(point));
            let checks = [
                ((piece[0] + piece[1]) * 0.5, f32::midpoint(a, b)),
                ((piece[1] + piece[2]) * 0.5, f32::midpoint(b, c)),
                ((piece[2] + piece[0]) * 0.5, f32::midpoint(c, a)),
                ((piece[0] + piece[1] + piece[2]) / 3.0, (a + b + c) / 3.0),
            ];
            for (at, expected) in checks {
                assert!(
                    (terrain.height_at(at) - expected).abs() < 2e-3,
                    "{piece:?} at {at}"
                );
            }
        }
    }

    #[test]
    fn where_the_pieces_fill_a_triangle_of_the_lattice_it_comes_back_whole() {
        let terrain = hills();
        // A square of 26 metres cut in four slivers, as a triangulation
        // would: it covers two cells whole, and parts of those around.
        let corner = |x: f32, y: f32| Vec2::new(7.0 + x, 2.0 + y);
        let slivers = [
            [corner(0.0, 0.0), corner(26.0, 0.0), corner(13.0, 13.0)],
            [corner(26.0, 0.0), corner(26.0, 26.0), corner(13.0, 13.0)],
            [corner(26.0, 26.0), corner(0.0, 26.0), corner(13.0, 13.0)],
            [corner(0.0, 26.0), corner(0.0, 0.0), corner(13.0, 13.0)],
        ];
        let pieces = on_the_lattice(&terrain, &slivers);
        let covered: f32 = pieces.iter().map(area).sum();
        assert!((covered - 26.0 * 26.0).abs() < 0.05, "{covered}");
        // The two cells in the middle (from 10 to 30 east, 10 to 20 north)
        // are whole: four triangles of the lattice, of fifty square metres.
        let whole = pieces
            .iter()
            .filter(|piece| (area(piece) - 50.0).abs() < 1e-3)
            .count();
        assert_eq!(whole, 4, "{pieces:?}");
        // Cut one by one, the slivers alone would be many more.
        assert!(pieces.len() < 60, "{} pieces", pieces.len());
    }

    #[test]
    fn slivers_that_make_a_convex_piece_together_come_back_as_that_piece() {
        let terrain = hills();
        // A band three metres wide across a triangle of the lattice, cut in
        // six slivers from a point on its edge, as a round end would be.
        let hub = Vec2::new(11.0, 12.0);
        let rim: Vec<Vec2> = (0..=6)
            .map(|step| Vec2::new(11.0 + step as f32 * 0.5, 15.0))
            .collect();
        let slivers: Vec<[Vec2; 3]> = rim.windows(2).map(|pair| [hub, pair[1], pair[0]]).collect();
        let pieces = on_the_lattice(&terrain, &slivers);
        // One triangle: the hub and the two ends of the rim.
        assert_eq!(pieces.len(), 1, "{pieces:?}");
        assert!((area(&pieces[0]) - 4.5).abs() < 1e-3);
        // An L is not convex: its two arms stay as they were cut.
        let arms = [
            [
                Vec2::new(11.0, 11.0),
                Vec2::new(14.0, 11.0),
                Vec2::new(11.0, 12.0),
            ],
            [
                Vec2::new(11.0, 12.0),
                Vec2::new(12.0, 12.0),
                Vec2::new(11.0, 16.0),
            ],
        ];
        assert_eq!(on_the_lattice(&terrain, &arms), arms.to_vec());
    }

    #[test]
    fn a_triangle_inside_one_triangle_of_the_lattice_is_left_alone() {
        let terrain = hills();
        let small = [
            Vec2::new(11.0, 11.0),
            Vec2::new(14.0, 11.5),
            Vec2::new(12.0, 14.0),
        ];
        assert_eq!(on_the_lattice(&terrain, &[small]), vec![small]);
    }

    #[test]
    fn a_stretch_is_cut_at_every_line_it_crosses() {
        let terrain = hills();
        // From the first cell to the third, a little north: two meridians
        // and two diagonals on the way.
        let (from, to) = (Vec2::new(4.0, 3.0), Vec2::new(26.0, 3.0));
        let points = along(&terrain, from, to);
        let easts: Vec<f32> = points.iter().map(|point| point.x).collect();
        assert_eq!(easts.len(), 6, "{easts:?}");
        for (found, expected) in easts.iter().zip([4.0, 7.0, 10.0, 17.0, 20.0, 26.0]) {
            assert!((found - expected).abs() < 1e-3, "{easts:?}");
        }
        // Between two cuts the ground is straight.
        for pair in points.windows(2) {
            let middle = (pair[0] + pair[1]) * 0.5;
            let straight = f32::midpoint(terrain.height_at(pair[0]), terrain.height_at(pair[1]));
            assert!((terrain.height_at(middle) - straight).abs() < 2e-3);
        }
        // On flat ground there is nothing to cut.
        assert_eq!(along(&Terrain::flat(), from, to), vec![from, to]);
    }
}
