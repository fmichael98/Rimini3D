//! Where a long front is a row of houses: which stretch is whose.
//!
//! A building with no passage through it is cut run by run, as its own dice
//! say. The pieces a passage leaves of a building are cut as the whole was:
//! the houses are told apart once, on the wall of the whole, and each run
//! of a piece takes the houses it is part of. So the wall behind an arcade
//! and the floors over it are the same houses, of the same colours.

use glam::Vec2;
use rimini_domain::city::Building;
use rimini_domain::rng::DetRng;
use rimini_domain::whole::WallOfWhole;

use super::{LONGEST_HOUSE, LOT_WIDTHS, Run};

/// A strip of a house narrower than this, in metres, at the end of a run
/// goes with the house next to it.
const SLIVER: f32 = 0.6;

/// One house of a row, as far as a run of wall shows it.
#[derive(Debug, Clone, Copy)]
pub(super) struct RowHouse {
    /// The number its look is drawn from: the same for every piece of it.
    pub look: u64,
    /// The number its windows are drawn from.
    pub windows: u64,
    /// The stretch of the run it has.
    pub run: Run,
}

/// Cuts a stretch of front into the houses of a row, each of its own width:
/// where each one starts and ends.
fn cut((start, end): (f32, f32), rng: &mut DetRng) -> Vec<(f32, f32)> {
    let mut lots = Vec::new();
    let mut from = start;
    while end - from > LOT_WIDTHS.1 + LOT_WIDTHS.0 {
        let to = from + rng.range(LOT_WIDTHS.0, LOT_WIDTHS.1);
        lots.push((from, to));
        from = to;
    }
    // What is left is one house if it is narrow, two if it is wide.
    if end - from > LOT_WIDTHS.1 {
        let middle = f32::midpoint(from, end);
        lots.push((from, middle));
        from = middle;
    }
    lots.push((from, end));
    lots
}

/// The two ends of a run on the plan.
fn ends(run: &Run) -> (Vec2, Vec2) {
    let plan = |at: f32| {
        let point = run.plane.origin + run.plane.along * at;
        Vec2::new(point.x, -point.z)
    };
    (plan(run.from), plan(run.to))
}

/// The wall of the whole building a run of one of its pieces is part of;
/// none for a building nothing was cut out of.
fn wall_of_the_whole(run: &Run, building: &Building) -> Option<WallOfWhole> {
    let (a, b) = ends(run);
    building.part_of()?.wall_of(a, b)
}

/// Whether a free front on a street is a row of houses: longer than any
/// house is, or part of a wall that was.
pub(super) fn is_row(run: &Run, building: &Building) -> bool {
    run.length() > LONGEST_HOUSE
        || wall_of_the_whole(run, building).is_some_and(|wall| wall.length > LONGEST_HOUSE)
}

/// The houses of the row a run of wall is part of.
pub(super) fn houses(run: &Run, building: &Building, rng: &mut DetRng) -> Vec<RowHouse> {
    if let Some(wall) = wall_of_the_whole(run, building).filter(|wall| wall.length > LONGEST_HOUSE)
    {
        return houses_of_the_whole(run, building, &wall);
    }
    cut((run.from, run.to), rng)
        .into_iter()
        .enumerate()
        .map(|(index, (from, to))| RowHouse {
            look: (run.plane.offset + from).to_bits().into(),
            windows: (index as u64 + 1).wrapping_mul(0x51_7CC1_B727_2220),
            run: Run { from, to, ..*run },
        })
        .collect()
}

/// The houses of a wall of the whole building that a run of one of its
/// pieces has a part of.
fn houses_of_the_whole(run: &Run, building: &Building, wall: &WallOfWhole) -> Vec<RowHouse> {
    let seed = (wall.index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut rng = DetRng::new(building.look_id().0 ^ seed);
    let start = wall.reach(ends(run).0);
    // From a place along the wall of the whole to one along the run.
    let on_run = |reach: f32| run.from + (reach - start);
    let mut row: Vec<RowHouse> = Vec::new();
    for (index, (from, to)) in cut((0.0, wall.length), &mut rng).into_iter().enumerate() {
        let (from, to) = (on_run(from).max(run.from), on_run(to).min(run.to));
        if to - from < SLIVER {
            continue;
        }
        let number = seed ^ (index as u64 + 1);
        row.push(RowHouse {
            look: number,
            windows: number.wrapping_mul(0x51_7CC1_B727_2220),
            run: Run { from, to, ..*run },
        });
    }
    // What was too narrow to be a house of its own goes to its neighbours.
    for index in 1..row.len() {
        row[index].run.from = row[index - 1].run.to;
    }
    if let Some(first) = row.first_mut() {
        first.run.from = run.from;
    }
    if let Some(last) = row.last_mut() {
        last.run.to = run.to;
    }
    if row.is_empty() {
        row.push(RowHouse {
            look: seed,
            windows: seed,
            run: *run,
        });
    }
    row
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{
        BuildingKind, BuildingSpec, City, Colour, ElementId, Street, StreetKind, WallFinish,
    };
    use rimini_domain::fixtures;
    use rimini_domain::shape::Polygon;
    use rimini_domain::whole::Whole;

    use super::super::{Style, walls};
    use super::*;
    use crate::mesh::{Chunk, Surface};

    /// How deep the arcade of the block is.
    const ARCADE: f32 = 3.2;

    fn rectangle((x0, y0): (f32, f32), (x1, y1): (f32, f32)) -> Vec<Vec2> {
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec()
    }

    /// A block 34 m long with an arcade all along its front on a street: a
    /// piece on the ground behind the arcade, and one over it.
    fn block_on_an_arcade(whole: Option<&Whole>) -> City {
        let piece = |id: u64, outline: Vec<Vec2>, base: f32| {
            let mut spec = BuildingSpec::new(ElementId(id), outline, BuildingKind::House);
            spec.height = Some(11.0);
            spec.roof_height = Some(1.5);
            spec.base = base;
            spec.finish = Some(WallFinish::Plaster);
            spec.wall_colour = Some(Colour([231, 207, 157]));
            spec.part_of = whole.cloned();
            Building::new(spec).expect("a piece")
        };
        let street = Street::new(
            ElementId(78),
            vec![Vec2::new(-20.0, -5.0), Vec2::new(54.0, -5.0)],
            StreetKind::Pedestrian,
            Some(6.0),
            None,
            Some("Corso".to_owned()),
            false,
        )
        .expect("a street");
        let mut parts = fixtures::district_parts();
        parts.buildings = vec![
            piece(101, rectangle((0.0, ARCADE), (34.0, 12.0)), 0.0),
            piece(102, rectangle((0.0, 0.0), (34.0, ARCADE)), 3.0),
        ];
        parts.streets = vec![street];
        parts.areas.clear();
        parts.barriers.clear();
        parts.props.clear();
        parts.places.clear();
        parts.monuments.clear();
        parts.marks.clear();
        parts.inlays.clear();
        City::new(parts).expect("a city")
    }

    /// What the wall of a building that looks onto the street is made of
    /// and its colour, metre by metre, `up` metres from the ground.
    fn along_the_street(city: &City, index: usize, up: f32) -> Vec<Option<(Surface, [u32; 4])>> {
        let house = &city.buildings()[index];
        let mut chunk = Chunk::default();
        walls(city, house, &Style::of(house), &mut chunk);
        let wall = -house.outline().bounds().min.y;
        let mut seen = vec![None; 34];
        for (surface, mesh) in chunk.surfaces() {
            if !matches!(surface, Surface::Plaster | Surface::Brick) {
                continue;
            }
            for face in mesh.indices.chunks(3) {
                let corners = [face[0], face[1], face[2]]
                    .map(|corner| Vec2::from_slice(&mesh.positions[corner as usize][..2]));
                let on_the_wall = face.iter().all(|corner| {
                    (mesh.positions[*corner as usize][2] - wall).abs() < 0.01
                        && mesh.normals[*corner as usize][2] > 0.9
                });
                if !on_the_wall {
                    continue;
                }
                for (metre, seen) in seen.iter_mut().enumerate() {
                    let point = Vec2::new(metre as f32 + 0.5, up);
                    let side = |a: Vec2, b: Vec2| (b - a).perp_dot(point - a);
                    let sides = [
                        side(corners[0], corners[1]),
                        side(corners[1], corners[2]),
                        side(corners[2], corners[0]),
                    ];
                    if sides.iter().all(|side| *side >= 0.0) {
                        let tint = mesh.colours[face[0] as usize].map(f32::to_bits);
                        *seen = Some((surface, tint));
                    }
                }
            }
        }
        seen
    }

    /// Over how many metres the wall behind the arcade and the one over it
    /// are both plain wall, and over how many of those they are alike.
    fn alike(city: &City) -> (usize, usize) {
        // Just under the first floor, where no window reaches.
        let behind = along_the_street(city, 0, 2.95);
        let over = along_the_street(city, 1, 3.3);
        let both: Vec<_> = behind
            .iter()
            .zip(&over)
            .filter_map(|(behind, over)| Some((behind.as_ref()?, over.as_ref()?)))
            .collect();
        let same = both.iter().filter(|(behind, over)| behind == over).count();
        (both.len(), same)
    }

    #[test]
    fn the_wall_behind_an_arcade_is_of_the_same_houses_as_the_floors_over_it() {
        // Two buildings one over the other that nobody says are one: two
        // rows of houses that have nothing to do with each other.
        let (seen, same) = alike(&block_on_an_arcade(None));
        assert!(seen > 20 && same * 2 < seen, "{same} of {seen}");
        // The two pieces of one building: the same houses all along.
        let outline = Polygon::new(rectangle((0.0, 0.0), (34.0, 12.0))).expect("a block");
        let whole = Whole::new(ElementId(77), outline);
        let (seen, same) = alike(&block_on_an_arcade(Some(&whole)));
        assert!(seen > 20, "{seen}");
        assert_eq!(same, seen);
    }

    #[test]
    fn a_row_is_cut_from_end_to_end() {
        let mut rng = DetRng::new(5);
        for length in [15.5, 22.0, 34.0, 71.0] {
            let lots = cut((2.0, 2.0 + length), &mut rng);
            assert!(lots.len() > 1);
            assert!((lots[0].0 - 2.0).abs() < 1e-6);
            assert!((lots[lots.len() - 1].1 - (2.0 + length)).abs() < 1e-4);
            for pair in lots.windows(2) {
                assert!((pair[0].1 - pair[1].0).abs() < 1e-6);
            }
        }
    }
}
