//! The eaves of the buildings nobody measured, so that the town seen from
//! the air is the one the aeroplane saw.
//!
//! The coarse survey (see [`crate::heights`]) is the town seen through
//! frosted glass: every height is spread around it as a bell two metres
//! wide. Read straight, it makes a low house beside a tall one too tall, and
//! a narrow one along a street too low. So it is not read straight: the
//! buildings are looked at through the same glass, and the eaves of each are
//! moved until what is seen over it is what was measured over it.
//!
//! What somebody measured by hand does not move: it stands in the picture as
//! it is, and the houses around it settle against it.

use glam::Vec2;
use rimini_domain::city::{Building, BuildingKind, BuildingSpec, ROOF_PITCH, RoofShape};
use rimini_domain::geo::Projection;
use rimini_domain::lot::Feature;
use rimini_domain::roof::{RoofForm, Run};
use rimini_domain::shape::Polygon;

use crate::heights::Heights;

/// A building on its way to the city.
#[derive(Debug, Clone)]
pub(crate) struct Standing {
    /// What is known of it.
    pub spec: BuildingSpec,
    /// Who says how high it is.
    pub height: Said,
}

/// Who says how high a building is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Said {
    /// Somebody: on the map, in the corrections, by counting its floors; or
    /// nobody, and it is a guess.
    ByHand,
    /// Only what was measured from the air, over a building of the map or
    /// over a house somebody told from its block.
    ByTheAir,
    /// Only what was measured from the air, and so is where it stands: a
    /// body a block was cut into by the heights over it.
    CutByTheAir,
}

impl Standing {
    /// Whether its eaves may move: nobody measured anything of how high it
    /// is, and it is not a tower or a wall, which are narrower than what the
    /// survey can see.
    fn moves(&self) -> bool {
        let spec = &self.spec;
        self.height != Said::ByHand
            && spec.eaves.is_none()
            && spec.front.is_none()
            && spec.elevation.is_none()
            && spec.playhouse.is_none()
            && spec.loggia.is_none()
            && spec.basilica.is_none()
            && spec.seen.is_none()
            && spec.base == 0.0
            && matches!(
                spec.kind,
                BuildingKind::House
                    | BuildingKind::Civic
                    | BuildingKind::Church
                    | BuildingKind::Utility
            )
    }

    /// Whether the picture from the air shows tiles on it: who shows none
    /// was given a terrace (see [`crate::photo`]).
    fn shows_tiles(&self) -> bool {
        self.spec.roof_colour.is_some() && self.spec.roof != Some(RoofShape::Flat)
    }
}

/// What became of the buildings nobody measured by hand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Settled {
    /// Those whose eaves were put where the aeroplane saw them.
    pub seen: usize,
    /// Those the survey has nothing over and the picture shows tiled: built
    /// after the survey. They are as high as the lowest house they lean on.
    pub as_their_neighbours: usize,
    /// Pieces of a block with nothing on them: yards, left open.
    pub yards: usize,
}

/// The glass the coarse survey sees through: a bell two metres wide, on
/// cells of a metre (half of it: the other half is the same).
const GLASS: [f32; 7] = [
    0.199_68, 0.176_21, 0.121_11, 0.064_83, 0.027_02, 0.008_77, 0.002_22,
];
/// How many times the eaves are moved and the town is looked at again.
const LOOKS: usize = 6;
/// How much of what is missing the eaves move each time: a narrow house
/// fills only a part of what is seen over it.
const EAGER: f32 = 1.4;
/// The lowest eaves of a building, in metres: under them the edge of a tiled
/// roof is still over the head of who walks by.
const LOWEST: f32 = 2.6;
/// Where the top of a piece of a block would be lower than this, in metres,
/// nothing stands: cars, a bush, a low wall.
const NOTHING: f32 = 1.5;
/// A cell this far from every wall counts in full, in metres.
const DEEP: f32 = 3.0;
/// Fewer cells than this tell nothing of a building.
const FEWEST: usize = 6;
/// Where less than this share of what is seen is a building, what stands
/// there (a tree, a shed nobody drew) is as high as it was measured.
const NO_BUILDING: f32 = 0.03;
/// What is seen over a building and what was measured are compared in
/// decimetres, up to this many either way.
const REACH: usize = 400;

/// The town on the grid of the survey.
struct Sheet {
    columns: usize,
    rows: usize,
    /// The north-west corner on the plan, and the step of a cell east and
    /// north (which is negative).
    corner: Vec2,
    step: Vec2,
    /// Whose roof is over each cell: one more than its place, zero for none.
    owner: Vec<u32>,
    /// How much the roof is above the eaves over each cell.
    lift: Vec<f32>,
}

/// One cell of a building: which, and how much it counts.
type Cell = (usize, f32);

impl Sheet {
    fn new(heights: &Heights, projection: &Projection) -> Self {
        let (columns, rows) = heights.size();
        let (north_west, south_east) = heights.corners();
        let (corner, far) = (
            projection.to_plan(north_west),
            projection.to_plan(south_east),
        );
        Self {
            columns,
            rows,
            corner,
            step: (far - corner) / Vec2::new(columns as f32, rows as f32),
            owner: vec![0; columns * rows],
            lift: vec![0.0; columns * rows],
        }
    }

    /// The cell a point of the plan is in.
    fn cell(&self, point: Vec2) -> Option<usize> {
        let at = ((point - self.corner) / self.step).floor();
        (at.x >= 0.0 && at.y >= 0.0 && at.x < self.columns as f32 && at.y < self.rows as f32)
            .then(|| at.y as usize * self.columns + at.x as usize)
    }

    /// The cells whose middle is inside an outline and outside its yards.
    fn inside(&self, building: &Building) -> Vec<(usize, Vec2)> {
        let bounds = building.outline().bounds();
        let one = (bounds.min - self.corner) / self.step;
        let other = (bounds.max - self.corner) / self.step;
        let (low, high) = (one.min(other).floor(), one.max(other).ceil());
        let span = |low: f32, high: f32, most: usize| {
            low.max(0.0) as usize..(high.max(0.0) as usize).min(most)
        };
        let mut found = Vec::new();
        for row in span(low.y, high.y, self.rows) {
            for column in span(low.x, high.x, self.columns) {
                let point =
                    self.corner + self.step * Vec2::new(column as f32 + 0.5, row as f32 + 0.5);
                if building.covers(point) {
                    found.push((row * self.columns + column, point));
                }
            }
        }
        found
    }

    /// Whether another building stands just outside a wall.
    fn is_party(&self, point: Vec2, own: u32) -> bool {
        self.cell(point)
            .is_some_and(|cell| self.owner[cell] != 0 && self.owner[cell] != own)
    }
}

/// How far a point is from the nearest wall of a building.
fn depth(building: &Building, point: Vec2) -> f32 {
    building
        .courtyards()
        .iter()
        .map(|yard| yard.distance_to_edge(point))
        .fold(building.outline().distance_to_edge(point), f32::min)
}

/// How a roof rises over its eaves: the same roofs the world builds.
enum Rise {
    Level,
    /// From both sides to a ridge, or from one side to the other.
    Ridge(Run),
    /// From every side, at a pitch, up to a height.
    Sides(f32, f32),
}

impl Rise {
    fn at(&self, building: &Building, point: Vec2) -> f32 {
        match self {
            Self::Level => 0.0,
            Self::Ridge(run) => run.above_eaves(point).max(0.0),
            Self::Sides(pitch, most) => (pitch * depth(building, point)).min(*most),
        }
    }
}

/// The way the longest wall nobody leans on runs, and the share of the
/// walls somebody does.
fn free_side(outline: &Polygon, sheet: &Sheet, own: u32) -> (Option<Vec2>, f32) {
    let (mut free, mut party, mut whole) = (None, 0.0, 0.0);
    let mut longest = 0.0;
    for (a, b) in outline.edges() {
        let length = a.distance(b);
        let Some(along) = (b - a).try_normalize() else {
            continue;
        };
        let outward = Vec2::new(along.y, -along.x);
        let probes = (length.round() as usize).max(1);
        let share = (0..probes)
            .filter(|probe| {
                let at = a.lerp(b, (*probe as f32 + 0.5) / probes as f32);
                sheet.is_party(at + outward, own)
            })
            .count() as f32
            / probes as f32;
        whole += length;
        party += length * share;
        if length * (1.0 - share) > longest {
            (free, longest) = (Some(along), length * (1.0 - share));
        }
    }
    (free, party / whole.max(1.0))
}

/// The roof the world will build on a building, as far as it can be told
/// before the city is there.
fn rise_of(building: &Building, sheet: &Sheet, own: u32) -> Rise {
    let outline = building.outline();
    let around = outline.oriented_box();
    let (free, party) = free_side(outline, sheet, own);
    let filled = outline.area() / (4.0 * around.half_length * around.half_width).max(1.0);
    let in_a_row = building.courtyards().is_empty() && party > 0.2 && filled > 0.8;
    let shape = building.roof().unwrap_or(if in_a_row && free.is_some() {
        RoofShape::Gabled
    } else {
        RoofShape::Hipped
    });
    match shape {
        RoofShape::Flat => Rise::Level,
        RoofShape::Gabled | RoofShape::Lean => {
            let said = building.lot().and_then(|lot| match lot.look().gable {
                Feature::Present => Some(lot.inwards()),
                Feature::Absent => Some(lot.along()),
                Feature::Unknown => None,
            });
            let mut run = building
                .roof_survey()
                .and_then(|survey| survey.run_over(outline))
                .unwrap_or_else(|| {
                    let ridge = said.or(free).unwrap_or(around.axis);
                    if shape == RoofShape::Lean {
                        Run::over(outline, ridge, 1.0, ROOF_PITCH * 0.5)
                    } else {
                        Run::over(outline, ridge, 0.0, ROOF_PITCH)
                    }
                });
            if let Some(rise) = building.roof_height() {
                run.pitch = rise / run.longer.max(0.1);
            }
            Rise::Ridge(run)
        }
        RoofShape::Hipped | RoofShape::Pyramidal => {
            let pitch = match building.roof_survey().map(|survey| survey.form()) {
                Some(RoofForm::Hipped { pitch }) => pitch,
                _ => ROOF_PITCH,
            };
            Rise::Sides(pitch, building.roof_height().unwrap_or(f32::INFINITY))
        }
    }
}

/// Looks at a sheet of heights through the glass of the coarse survey.
fn through_the_glass(sheet: &[f32], columns: usize, rows: usize) -> Vec<f32> {
    let half = GLASS.len() - 1;
    let mut wide = vec![0.0; (columns + 2 * half) * rows];
    let padded = columns + 2 * half;
    for (from, to) in sheet
        .chunks_exact(columns)
        .zip(wide.chunks_exact_mut(padded))
    {
        to[half..half + columns].copy_from_slice(from);
    }
    // Along the rows, then along the columns.
    let mut across = vec![0.0; columns * rows];
    for (from, to) in wide
        .chunks_exact(padded)
        .zip(across.chunks_exact_mut(columns))
    {
        for (away, weight) in GLASS.iter().enumerate() {
            let (left, right) = (
                &from[half - away..half - away + columns],
                &from[half + away..half + away + columns],
            );
            let weight = if away == 0 { weight * 0.5 } else { *weight };
            for ((sum, one), other) in to.iter_mut().zip(left).zip(right) {
                *sum += weight * (one + other);
            }
        }
    }
    let mut seen = vec![0.0; columns * rows];
    for (row, to) in seen.chunks_exact_mut(columns).enumerate() {
        for other in row.saturating_sub(half)..(row + half + 1).min(rows) {
            let weight = GLASS[row.abs_diff(other)];
            for (sum, value) in to.iter_mut().zip(&across[other * columns..]) {
                *sum += weight * value;
            }
        }
    }
    seen
}

/// The middle of some differences, each counting for its weight: what is
/// off over a part of a roof (a chimney, a dormer, a tree) does not move it.
#[derive(Default)]
struct Middle {
    /// Weights by decimetre, from `-REACH` to `REACH`.
    bins: Vec<f32>,
    whole: f32,
}

impl Middle {
    fn clear(&mut self) {
        self.bins.clear();
        self.bins.resize(2 * REACH + 1, 0.0);
        self.whole = 0.0;
    }

    fn add(&mut self, difference: f32, weight: f32) {
        let most = REACH as f32;
        let bin = ((difference * 10.0).round().clamp(-most, most) + most) as usize;
        self.bins[bin] += weight;
        self.whole += weight;
    }

    fn find(&self) -> f32 {
        let mut below = 0.0;
        for (bin, weight) in self.bins.iter().enumerate() {
            below += weight;
            if below * 2.0 >= self.whole {
                return (bin as f32 - REACH as f32) * 0.1;
            }
        }
        0.0
    }
}

/// The buildings of a town laid on the grid of the survey.
struct Town {
    sheet: Sheet,
    buildings: Vec<Option<Building>>,
    /// Height of the eaves of each building; the first is nobody's.
    eaves: Vec<f32>,
    /// Those whose eaves move, with the cells to look at.
    watched: Vec<(usize, Vec<Cell>)>,
}

impl Town {
    fn laid(standing: &[Standing], heights: &Heights, projection: &Projection) -> Self {
        let mut sheet = Sheet::new(heights, projection);
        let buildings: Vec<Option<Building>> = standing
            .iter()
            .map(|one| Building::new(one.spec.clone()).ok())
            .collect();
        let mut covered: Vec<Vec<(usize, Vec2)>> = Vec::with_capacity(buildings.len());
        for (place, building) in buildings.iter().enumerate() {
            let cells = building
                .as_ref()
                .map(|building| sheet.inside(building))
                .unwrap_or_default();
            for (cell, _) in &cells {
                sheet.owner[*cell] = place as u32 + 1;
            }
            covered.push(cells);
        }
        let mut eaves = vec![0.0_f32; standing.len() + 1];
        let mut watched = Vec::new();
        for (place, (building, mut cells)) in buildings.iter().zip(covered).enumerate() {
            let Some(building) = building else { continue };
            let own = place as u32 + 1;
            eaves[place + 1] = building.eaves();
            let rise = rise_of(building, &sheet, own);
            cells.retain(|(cell, _)| sheet.owner[*cell] == own);
            for (cell, point) in &cells {
                sheet.lift[*cell] = rise.at(building, *point);
            }
            cells.retain(|(cell, _)| heights.cell(*cell).is_some());
            if standing[place].moves() && cells.len() >= FEWEST {
                let counting = |(cell, point): (usize, Vec2)| {
                    let deep = (depth(building, point) / DEEP).clamp(0.05, 1.0);
                    (cell, deep * deep)
                };
                watched.push((place, cells.into_iter().map(counting).collect()));
            }
        }
        Self {
            sheet,
            buildings,
            eaves,
            watched,
        }
    }

    /// Moves the eaves until the town, seen from the air, is as it was measured.
    fn settle(&mut self, heights: &Heights) {
        let mut around = around(&self.sheet, heights);
        let mut middle = Middle::default();
        for _ in 0..LOOKS {
            let town: Vec<f32> = self
                .sheet
                .owner
                .iter()
                .zip(&self.sheet.lift)
                .zip(&around)
                .map(|((owner, lift), around)| match owner {
                    0 => *around,
                    owner => self.eaves[*owner as usize] + lift,
                })
                .collect();
            let seen = through_the_glass(&town, self.sheet.columns, self.sheet.rows);
            for (place, cells) in &self.watched {
                middle.clear();
                for (cell, weight) in cells {
                    if let Some(sample) = heights.cell(*cell) {
                        let here = if sample.fine {
                            town[*cell]
                        } else {
                            seen[*cell]
                        };
                        middle.add(sample.height - here, *weight);
                    }
                }
                self.eaves[place + 1] += EAGER * middle.find();
            }
            // What is not a building may be there all the same: trees, sheds.
            for (cell, around) in around.iter_mut().enumerate() {
                if self.sheet.owner[cell] == 0
                    && let Some(sample) = heights.cell(cell)
                {
                    *around = if sample.fine {
                        sample.height
                    } else {
                        (*around + sample.height - seen[cell]).max(0.0)
                    };
                }
            }
        }
    }

    /// How high the roof of a building is over its middle cells.
    fn top(&self, place: usize, cells: &[Cell]) -> f32 {
        let (sum, whole) = cells
            .iter()
            .fold((0.0, 0.0), |(sum, whole), (cell, weight)| {
                (sum + weight * self.sheet.lift[*cell], whole + weight)
            });
        self.eaves[place + 1] + sum / whole.max(1e-6)
    }

    /// The eaves of the lowest house a building leans on: enough for a roof
    /// nobody measured, and never a splinter over its block. Nothing if it
    /// stands alone.
    fn beside(&self, place: usize) -> Option<f32> {
        let outline = self.buildings[place].as_ref()?.outline();
        let mut lowest: Option<f32> = None;
        for (a, b) in outline.edges() {
            let Some(along) = (b - a).try_normalize() else {
                continue;
            };
            let outward = Vec2::new(along.y, -along.x);
            let probes = (a.distance(b).round() as usize).max(1);
            for probe in 0..probes {
                let at = a.lerp(b, (probe as f32 + 0.5) / probes as f32) + outward;
                let owner = self.sheet.cell(at).map_or(0, |cell| self.sheet.owner[cell]);
                let eaves = self.eaves[owner as usize];
                if owner != 0 && owner as usize != place + 1 && eaves >= LOWEST {
                    lowest = Some(lowest.map_or(eaves, |known| known.min(eaves)));
                }
            }
        }
        lowest
    }
}

/// Moves the eaves of the buildings only an aeroplane measured until, seen
/// from the air, the town is as it was measured. A piece of a block with
/// nothing on it is a yard, and goes.
pub(crate) fn settle(
    standing: &mut Vec<Standing>,
    heights: &Heights,
    projection: &Projection,
) -> Settled {
    let mut town = Town::laid(standing, heights, projection);
    town.settle(heights);
    let mut told = Settled::default();
    let mut open = vec![false; standing.len()];
    for (place, cells) in &town.watched {
        let one = &mut standing[*place];
        let eaves = town.eaves[place + 1];
        if town.top(*place, cells) >= NOTHING && eaves >= NOTHING {
            told.seen += 1;
            // To the centimetre: the survey does not know more.
            one.spec.eaves = Some((eaves.max(LOWEST) * 100.0).round() * 0.01);
        } else if one.shows_tiles() {
            // There is a roof today: the survey is older than the house.
            if let Some(beside) = town.beside(*place) {
                told.as_their_neighbours += 1;
                one.spec.eaves = Some((beside * 100.0).round() * 0.01);
            }
        } else if one.height == Said::CutByTheAir {
            told.yards += 1;
            open[*place] = true;
        }
    }
    let mut open = open.into_iter();
    standing.retain(|_| !open.next().unwrap_or(false));
    told
}

/// What stands where no building does: nothing near a wall, where the
/// survey sees the wall itself; what was measured further out.
fn around(sheet: &Sheet, heights: &Heights) -> Vec<f32> {
    let built: Vec<f32> = sheet
        .owner
        .iter()
        .map(|owner| if *owner == 0 { 0.0 } else { 1.0 })
        .collect();
    through_the_glass(&built, sheet.columns, sheet.rows)
        .into_iter()
        .enumerate()
        .map(|(cell, near)| {
            if near < NO_BUILDING {
                heights.cell(cell).map_or(0.0, |sample| sample.height)
            } else {
                0.0
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{Colour, ElementId};
    use rimini_domain::geo::LatLon;

    use super::*;

    const COLUMNS: usize = 90;
    const ROWS: usize = 70;

    /// The survey an aeroplane would have made of a town with those heights:
    /// seen through the glass, in decimetres, on cells of a metre.
    fn seen_from_the_air(town: impl Fn(Vec2) -> f32) -> (Heights, Projection) {
        let origin = LatLon::new(44.06, 12.567).expect("Rimini");
        let projection = Projection::around(origin);
        let half = Vec2::new(COLUMNS as f32, ROWS as f32) * 0.5;
        let (north_west, south_east) = (
            projection.to_geo(Vec2::new(-half.x, half.y)),
            projection.to_geo(Vec2::new(half.x, -half.y)),
        );
        let sheet: Vec<f32> = (0..COLUMNS * ROWS)
            .map(|cell| {
                let (column, row) = (cell % COLUMNS, cell / COLUMNS);
                town(Vec2::new(
                    column as f32 + 0.5 - half.x,
                    half.y - row as f32 - 0.5,
                ))
            })
            .collect();
        let decimetres: Vec<String> = through_the_glass(&sheet, COLUMNS, ROWS)
            .iter()
            .map(|height| format!("{:.0}", height * 10.0))
            .collect();
        let file = format!(
            r#"{{"ovest": {}, "nord": {}, "est": {}, "sud": {}, "colonne": {COLUMNS}, "righe": {ROWS},
                "modelli": [{{"cella_m": 2.0}}], "altezze_dm": [{}]}}"#,
            north_west.lon(),
            north_west.lat(),
            south_east.lon(),
            south_east.lat(),
            decimetres.join(",")
        );
        (
            Heights::parse(file.as_bytes()).expect("a survey"),
            projection,
        )
    }

    /// A house on a rectangle of the plan, as high as somebody first thought.
    fn house(id: u64, (west, east): (f32, f32), thought: f32, height: Said) -> Standing {
        let ring = [(west, -10.0), (east, -10.0), (east, 10.0), (west, 10.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        let mut spec = BuildingSpec::new(ElementId(id), ring, BuildingKind::House);
        spec.height = Some(thought);
        spec.roof = Some(RoofShape::Flat);
        Standing { spec, height }
    }

    fn eaves(one: &Standing) -> f32 {
        Building::new(one.spec.clone()).expect("a house").eaves()
    }

    /// Two tall houses with a narrow low one between them.
    fn row(at: Vec2) -> f32 {
        match at.x {
            _ if at.y.abs() > 10.0 => 0.0,
            x if (-24.0..-4.0).contains(&x) => 16.0,
            x if (-4.0..4.0).contains(&x) => 6.0,
            x if (4.0..24.0).contains(&x) => 14.0,
            _ => 0.0,
        }
    }

    #[test]
    fn a_low_house_between_tall_ones_is_not_as_tall_as_the_survey_smears_it() {
        let (heights, projection) = seen_from_the_air(row);
        // In the middle of the low house the survey reads well over its roof.
        let middle = heights.at(projection.to_geo(Vec2::ZERO)).expect("measured");
        assert!(middle.height > 6.3, "{}", middle.height);
        let mut town = vec![
            house(1, (-24.0, -4.0), 15.0, Said::CutByTheAir),
            house(2, (-4.0, 4.0), 9.5, Said::CutByTheAir),
            house(3, (4.0, 24.0), 13.0, Said::ByTheAir),
        ];
        let told = settle(&mut town, &heights, &projection);
        assert_eq!((told.seen, told.yards), (3, 0));
        for (house, truth) in town.iter().zip([16.0, 6.0, 14.0]) {
            assert!(
                (eaves(house) - truth).abs() < 0.35,
                "{} for {truth}",
                eaves(house)
            );
        }
    }

    #[test]
    fn what_somebody_measured_by_hand_does_not_move() {
        let (heights, projection) = seen_from_the_air(row);
        // Whatever the survey says: written heights, eaves seen on a house
        // whose top came from the air, floors that make a height.
        let mut written = house(1, (-24.0, -4.0), 11.3, Said::ByHand);
        written.spec.levels = Some(3);
        let mut gutter = house(2, (-4.0, 4.0), 9.5, Said::ByTheAir);
        gutter.spec.eaves = Some(8.25);
        let mut town = vec![
            written,
            gutter,
            house(3, (4.0, 24.0), 5.0, Said::CutByTheAir),
        ];
        let before: Vec<BuildingSpec> = town.iter().map(|one| one.spec.clone()).collect();
        let told = settle(&mut town, &heights, &projection);
        assert_eq!(told.seen, 1);
        assert_eq!((&town[0].spec, &town[1].spec), (&before[0], &before[1]));
        // Their neighbour settles where it was measured, all the same.
        assert!((eaves(&town[2]) - 14.0).abs() < 0.5, "{}", eaves(&town[2]));
        // Towers are narrower than what the survey can see: they stay.
        let mut tower = house(4, (-4.0, 4.0), 30.0, Said::ByTheAir);
        tower.spec.kind = BuildingKind::Tower;
        assert!(!tower.moves());
    }

    #[test]
    fn a_pitched_roof_puts_the_eaves_lower_than_what_is_seen_over_it() {
        // Eaves at 9 m along the street, a ridge in the middle.
        let ridged = |at: Vec2| {
            if at.x.abs() < 20.0 && at.y.abs() < 10.0 {
                9.0 + ROOF_PITCH * (10.0 - at.y.abs())
            } else {
                0.0
            }
        };
        let (heights, projection) = seen_from_the_air(ridged);
        let mut pitched = house(1, (-20.0, 20.0), 15.0, Said::ByTheAir);
        pitched.spec.roof = Some(RoofShape::Gabled);
        let mut town = vec![pitched];
        settle(&mut town, &heights, &projection);
        assert!((eaves(&town[0]) - 9.0).abs() < 0.35, "{}", eaves(&town[0]));
    }

    #[test]
    fn a_piece_of_a_block_with_nothing_on_it_is_a_yard_unless_a_roof_is_seen() {
        let open = |at: Vec2| {
            if (-4.0..4.0).contains(&at.x) {
                0.2
            } else {
                row(at)
            }
        };
        let (heights, projection) = seen_from_the_air(open);
        let town = |height: Said, tiled: bool| {
            let mut middle = house(2, (-4.0, 4.0), 7.0, height);
            middle.spec.roof_colour = Some(Colour([150, 110, 90]));
            if tiled {
                middle.spec.roof = None;
            }
            vec![
                house(1, (-24.0, -4.0), 15.0, Said::CutByTheAir),
                middle,
                house(3, (4.0, 24.0), 13.0, Said::CutByTheAir),
            ]
        };
        // Paved in grey: a yard, and the block is open there.
        let mut yard = town(Said::CutByTheAir, false);
        assert_eq!(settle(&mut yard, &heights, &projection).yards, 1);
        assert_eq!(yard.len(), 2);
        // Tiled today: a house newer than the survey, as high as those it
        // leans on (one of them, not something between).
        let mut newer = town(Said::CutByTheAir, true);
        let told = settle(&mut newer, &heights, &projection);
        assert_eq!((told.yards, told.as_their_neighbours), (0, 1));
        assert!(eaves(&newer[1]) > 13.0, "{}", eaves(&newer[1]));
        // A building the map draws by itself is never taken away.
        let mut drawn = town(Said::ByTheAir, false);
        assert_eq!(settle(&mut drawn, &heights, &projection).yards, 0);
        assert_eq!((drawn.len(), eaves(&drawn[1])), (3, 7.0));
    }
}
