//! Algae adrift on still water: threads and shreds a hand long, gathered by
//! the wind in thin rafts, with clear water between one raft and the next.
//!
//! They lie on the water and hardly come out of it: a finger or two, no
//! more. Seen from the bank they are brown scratches on the reflections of
//! the houses, and here and there a green tuft. (By eye, on photographs of
//! the basin before the bridge of Tiberius.)
//!
//! Every shred on its own would be thousands of triangles: a raft is a few
//! of the sprays of the trees ([`Spray::Conifer`], [`Spray::Cypress`]), whose
//! needles are cut out, drawn long and thin and laid flat on the water one
//! over the other.

use core::f32::consts::TAU;

use glam::{Vec2, Vec3};
use rimini_domain::city::Colour;
use rimini_domain::math::{sin_cos, to_world};
use rimini_domain::rng::DetRng;
use rimini_domain::shrubs::Shrubs;
use rimini_materials::Spray;

use crate::mesh::World;
use crate::plan::region_of;
use crate::shrubs::{Leaves, Sprig, scattered};

/// Algae nobody saw the colour of, and the tufts that are still alive.
const BROWN: Colour = Colour([90, 82, 66]);
const GREEN: Colour = Colour([92, 108, 38]);
/// From the middle of a raft to that of the next, in metres, and how many
/// of the places have none.
const APART: f32 = 2.6;
const CLEAR: f32 = 0.4;
/// How far the shreds of a raft are from its middle along the wind, in
/// metres, for the smallest and the widest, and across it beside that.
const RAFT: (f32, f32) = (0.12, 1.5);
const NARROW: f32 = 0.42;
/// How many sprays the smallest raft has, and how many more for each metre
/// it is long.
const SPRAYS: (f32, f32) = (3.0, 17.0);
/// Half the length of a spray, in metres, and how wide it is beside that.
const LONG: (f32, f32) = (0.08, 0.26);
const SLIM: (f32, f32) = (0.2, 0.42);
/// One raft in so many has some green in it, and how much of it is green.
const ALIVE: (f32, f32) = (0.18, 0.3);
/// How high the lowest spray is above the water, in metres, and how much it
/// leans: brown shreds lie flat, a green tuft raises its tips.
const FLAT: f32 = 0.008;
const LEANS: (f32, f32) = (0.04, 0.12);

/// Draws the algae of an outline, where there is water: `level` is how high
/// it is at a place.
pub(crate) fn adrift(algae: &Shrubs, level: &dyn Fn(Vec2) -> Option<f32>, world: &mut World) {
    let mut rng = DetRng::new(algae.id().0 ^ 0x41_4C_47_41);
    let water = vec![region_of(algae.outline(), &[])];
    let brown = algae.colour().unwrap_or(BROWN);
    let kinds = [Spray::Conifer, Spray::Cypress].map(|spray| {
        let dead = Leaves::new(spray, brown, &mut rng);
        (dead, Leaves::new(spray, GREEN, &mut rng))
    });
    let wind = rng.range(0.0, TAU);
    for middle in scattered(&water, APART, 0.3, &mut rng) {
        // The lot first: what falls on dry land changes nothing of the rest.
        let clear = rng.unit() < CLEAR;
        let long = RAFT.0 + (RAFT.1 - RAFT.0) * rng.unit() * rng.unit();
        let turn = wind + rng.range(-0.35, 0.35);
        let alive = rng.unit() < ALIVE.0;
        let mut own = rng.fork();
        let Some(height) = level(middle).filter(|_| !clear) else {
            continue;
        };
        let (sin, cos) = sin_cos(turn);
        let along = Vec2::new(cos, sin);
        let count = (SPRAYS.0 + SPRAYS.1 * long) as u32;
        for _ in 0..count {
            // Thick in the middle of the raft, thin at its ends.
            let off = |rng: &mut DetRng| rng.unit() + rng.unit() - 1.0;
            let at =
                middle + (along * off(&mut own) + along.perp() * off(&mut own) * NARROW) * long;
            let green = alive && own.unit() < ALIVE.1;
            let leans = if green { LEANS.1 } else { LEANS.0 } * own.unit();
            let half = own.range(LONG.0, LONG.1);
            let slim = own.range(SLIM.0, SLIM.1);
            let (sin, cos) = sin_cos(turn + off(&mut own) * 1.1);
            let ahead = to_world(Vec2::new(cos, sin), 0.0);
            let up = (ahead + Vec3::Y * leans).normalize_or(ahead) * half;
            let foot = height + FLAT * own.range(1.0, 2.0);
            let sprig = Sprig {
                middle: to_world(at, foot + up.y),
                up,
                face: Vec3::Y,
                mass: Vec3::Y,
                light: (0.75, 1.05),
            };
            let (dead, live) = &kinds[usize::from(own.unit() < 0.5)];
            let shreds = if green { live } else { dead };
            shreds.lay_slim(&sprig, slim, &mut own, world.chunk_at(at));
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::ElementId;
    use rimini_domain::shrubs::{ShrubHabit, ShrubsSpec};

    use super::*;
    use crate::mesh::Surface;

    #[test]
    fn algae_lie_on_the_water_in_rafts_and_nowhere_else() {
        let corners = [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)];
        let bed = Shrubs::new(ShrubsSpec {
            id: ElementId(7),
            outline: corners.map(|(x, y)| Vec2::new(x, y)).to_vec(),
            habit: ShrubHabit::Algae,
            height: None,
            colour: None,
        });
        let bed = bed.expect("a bed");
        let water = |at: Vec2| (at.x < 20.0).then_some(-0.2);
        let mut world = World::default();
        adrift(&bed, &water, &mut world);
        let (mut sprays, mut covered) = (0, 0.0);
        for (_, chunk) in world.chunks() {
            for (surface, mesh) in chunk.surfaces() {
                assert_eq!(surface, Surface::Fronds);
                // Out of the water, and by two or three fingers at most.
                for p in &mesh.positions {
                    assert!((-0.193..-0.12).contains(&p[1]), "{}", p[1] + 0.2);
                    assert!(p[0] < 22.0, "on dry land");
                }
                assert!(mesh.normals.iter().all(|normal| normal[1] > 0.5));
                for corners in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] = corners.map(|index| {
                        let [x, _, z] = mesh.positions[index as usize];
                        Vec2::new(x, -z)
                    });
                    let area = (b - a).perp_dot(c - a) * 0.5;
                    assert!(area > 0.0, "looks down");
                    sprays += 1;
                    covered += area;
                }
            }
        }
        // Four hundred square metres of water: a few dozen rafts, that
        // together take less than a twentieth of it, holes and all.
        assert!((200..1600).contains(&sprays), "{sprays} triangles");
        assert!((1.5..12.0).contains(&covered), "{covered} m²");
        // Always the same.
        let mut again = World::default();
        adrift(&bed, &water, &mut again);
        assert_eq!(world, again);
    }
}
