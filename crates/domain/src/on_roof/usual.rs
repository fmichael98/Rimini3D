//! What usually stands on the roofs nobody could look at.
//!
//! The rule is the town itself: on the roofs of tiles of its five squares,
//! looked at one by one on the picture from the air, there is a chimney for
//! so many square metres of roof and a pipe for so many, anywhere on the
//! slopes, as wide and as high as these; elsewhere it is supposed to be the
//! same (`docs/adr/0017-cio-che-sta-sui-tetti.md`). Where each of them is
//! nobody knows: the seed of the building says, always the same.

use glam::Vec2;

use super::{Cap, Known, OnRoofKind, OnRoofSpec};
use crate::city::{Building, BuildingKind, Colour, RoofShape};
use crate::rng::DetRng;
use crate::shape::Polygon;

/// Square metres of roof, on the plan, for each chimney and for each pipe:
/// counted on the pitched roofs of the five squares.
pub const ROOF_EACH: (f32, f32) = (380.0, 320.0);
/// The most chimneys, and the most pipes, on one building.
const MOST: usize = 12;
/// How far from its walls each of them is, at least, in metres.
const FROM_THE_WALL: f32 = 0.7;
/// How many places are tried for each before it is given up.
const TRIES: usize = 24;
/// The colours chimneys were seen in, each with how often.
const COLOURS: [(Colour, u32); 5] = [
    (Colour([221, 215, 212]), 50),
    (Colour([206, 198, 195]), 30),
    (Colour([192, 182, 178]), 28),
    (Colour([170, 152, 149]), 16),
    (Colour([137, 124, 126]), 10),
];
/// The caps they have: pale ones, as nearly all those seen from above, and
/// one of tiles in five, which from above looks like the roof around it.
const CAPS: [Cap; 5] = [Cap::Slab, Cap::Open, Cap::Slab, Cap::Tiles, Cap::Slab];

/// The chimneys and the pipes a building usually has: on roofs of tiles over
/// homes and palaces, as many as so much roof has elsewhere in the town.
/// Always the same for the same building; nothing on a terrace, a church, a
/// tower or a shed.
pub fn usual_stacks(building: &Building) -> Vec<OnRoofSpec> {
    let lived_in = matches!(building.kind(), BuildingKind::House | BuildingKind::Civic);
    let level = matches!(
        building.roof(),
        Some(RoofShape::Flat | RoofShape::Pyramidal)
    );
    if !lived_in || level {
        return Vec::new();
    }
    let yards: f32 = building.courtyards().iter().map(Polygon::area).sum();
    let roof = (building.outline().area() - yards).max(0.0);
    let mut rng = DetRng::new(building.id().0 ^ 0x43_41_4D_49_4E_49);
    let mut count = |each: f32| ((roof / each + rng.unit()).floor() as usize).min(MOST);
    let (chimneys, pipes) = (count(ROOF_EACH.0), count(ROOF_EACH.1));
    let mut found: Vec<OnRoofSpec> = Vec::with_capacity(chimneys + pipes);
    for index in 0..chimneys + pipes {
        // Each has numbers of its own, however many places are tried.
        let mut rng = rng.fork();
        let Some(at) = somewhere(building, &mut rng) else {
            continue;
        };
        found.push(if index < chimneys {
            chimney(building, at, &mut rng)
        } else {
            pipe(building, at, &mut rng)
        });
    }
    found
}

/// A place on the slopes of a building, away from its walls and its yards.
fn somewhere(building: &Building, rng: &mut DetRng) -> Option<Vec2> {
    let around = building.outline().oriented_box();
    (0..TRIES)
        .map(|_| {
            around.centre
                + around.axis * (around.half_length * rng.range(-1.0, 1.0))
                + around.across() * (around.half_width * rng.range(-1.0, 1.0))
        })
        .find(|at| {
            building.covers(*at)
                && core::iter::once(building.outline())
                    .chain(building.courtyards())
                    .all(|ring| ring.distance_to_edge(*at) >= FROM_THE_WALL)
        })
}

fn chimney(building: &Building, at: Vec2, rng: &mut DetRng) -> OnRoofSpec {
    let axis = building.outline().oriented_box().axis;
    let total: u32 = COLOURS.iter().map(|(_, parts)| parts).sum();
    let mut roll = rng.below(total);
    let mut colour = COLOURS[0].0;
    for (seen, parts) in COLOURS {
        if roll < parts {
            colour = seen;
            break;
        }
        roll -= parts;
    }
    // Half of those seen rise less than a metre, one in ten more than 1.6.
    let tall = rng.unit();
    OnRoofSpec {
        kind: OnRoofKind::Chimney {
            rises: 0.6 + 1.1 * tall * tall.sqrt(),
            cap: CAPS[rng.below(CAPS.len() as u32) as usize],
        },
        at,
        towards: if rng.unit() < 0.5 { axis } else { axis.perp() },
        wide: rng.range(0.6, 1.0),
        deep: rng.range(0.5, 0.7),
        colour: Some(colour),
        known: Known::Estimated,
    }
}

fn pipe(building: &Building, at: Vec2, rng: &mut DetRng) -> OnRoofSpec {
    let across = rng.range(0.25, 0.4);
    OnRoofSpec {
        kind: OnRoofKind::Flue {
            rises: rng.range(0.5, 1.4),
        },
        at,
        towards: building.outline().oriented_box().axis,
        wide: across,
        deep: across,
        colour: None,
        known: Known::Estimated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{BuildingSpec, ElementId};

    fn house(
        number: u64,
        size: (f32, f32),
        kind: BuildingKind,
        roof: Option<RoofShape>,
    ) -> Building {
        let ring = |west: f32, south: f32, east: f32, north: f32| {
            [(west, south), (east, south), (east, north), (west, north)]
                .map(|(x, y)| Vec2::new(x, y))
                .to_vec()
        };
        let mut spec = BuildingSpec::new(ElementId(number), ring(0.0, 0.0, size.0, size.1), kind);
        spec.roof = roof;
        if size.0 > 30.0 {
            spec.courtyards = vec![ring(10.0, 6.0, 20.0, 14.0)];
        }
        Building::new(spec).expect("a building")
    }

    #[test]
    fn a_town_gets_as_many_as_were_counted_for_so_much_roof() {
        let (mut chimneys, mut pipes) = (0, 0);
        for number in 0..400 {
            for spec in usual_stacks(&house(number, (12.0, 10.0), BuildingKind::House, None)) {
                match spec.kind {
                    OnRoofKind::Chimney { .. } => chimneys += 1,
                    _ => pipes += 1,
                }
                assert_eq!(spec.known, Known::Estimated);
            }
        }
        // 48,000 square metres of roof.
        let expected = (48_000.0 / ROOF_EACH.0, 48_000.0 / ROOF_EACH.1);
        assert!((chimneys as f32 - expected.0).abs() < 30.0, "{chimneys}");
        assert!((pipes as f32 - expected.1).abs() < 30.0, "{pipes}");
    }

    #[test]
    fn they_stand_on_the_slopes_away_from_walls_and_yards() {
        for number in 0..60 {
            let mut palace = house(number, (40.0, 20.0), BuildingKind::Civic, None);
            let usual = usual_stacks(&palace);
            assert!(usual.len() >= 3, "{}", usual.len());
            for spec in &usual {
                assert!(palace.covers(spec.at));
                assert!(palace.outline().distance_to_edge(spec.at) >= FROM_THE_WALL);
                assert!(palace.courtyards()[0].distance_to_edge(spec.at) >= FROM_THE_WALL);
            }
            let standing = usual
                .iter()
                .filter(|spec| palace.put_on_roof(**spec).is_ok())
                .count();
            // Two in the same place, now and then: one stands.
            assert!(standing + 1 >= usual.len(), "{standing} of {}", usual.len());
            assert_eq!(usual, usual_stacks(&palace));
        }
    }

    #[test]
    fn nothing_is_supposed_on_terraces_churches_and_sheds() {
        for (kind, roof) in [
            (BuildingKind::House, Some(RoofShape::Flat)),
            (BuildingKind::Church, Some(RoofShape::Gabled)),
            (BuildingKind::Tower, None),
            (BuildingKind::Utility, None),
        ] {
            for number in 0..20 {
                assert_eq!(usual_stacks(&house(number, (40.0, 20.0), kind, roof)), []);
            }
        }
    }
}
