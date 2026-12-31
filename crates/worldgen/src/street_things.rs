//! The small things of a lived-in street: pots before the doors, cables from
//! house to house, the lanterns somebody saw by day on their wrought arms.

use glam::{Vec2, Vec3};
use rimini_domain::cable::Cable;
use rimini_domain::city::City;
use rimini_domain::light::{Light, LightKind};
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::planter::{Planter, PotShape};

use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, World, shade, tint};
use crate::shrubs;
use crate::tube::tube;

/// Wrought iron painted nearly black.
const IRON: Tint = [0.055, 0.06, 0.065, 1.0];
/// The panes of a lantern by day: milky.
const PANE: Tint = [0.62, 0.66, 0.62, 1.0];
/// Wires in their dark sheath.
const WIRE: Tint = [0.03, 0.03, 0.032, 1.0];
/// In how many pieces a cable hangs.
const PIECES: u8 = 8;

/// A pot and what grows in it, on the ground at `level`.
pub(crate) fn planter(at: Vec2, pot: Planter, seed: u64, level: f32, world: &mut World) {
    let foot = to_world(at, level);
    let (half, high) = (pot.width() * 0.5, pot.height());
    let (surface, colour) = (Surface::Plaster, tint(pot.colour()));
    let tile = surface.tile_metres();
    let chunk = world.chunk_at(at);
    let mesh = chunk.made_of(surface, Matter::Terracotta);
    let rim = 0.07_f32.min(high * 0.25);
    match pot.shape() {
        PotShape::Round => {
            mesh.post(
                foot,
                (half * 0.74, half * 0.95),
                high - rim,
                10,
                tile,
                colour,
            );
            mesh.post(
                foot + Vec3::Y * (high - rim),
                (half, half),
                rim,
                10,
                tile,
                colour,
            );
        }
        PotShape::Box => {
            let body = Vec3::new(half * 1.86, high - rim, half * 1.86);
            mesh.block(foot, Vec3::X, body, tile, colour);
            let lip = Vec3::new(half * 2.0, rim, half * 2.0);
            mesh.slab(foot + Vec3::Y * (high - rim), Vec3::X, lip, tile, colour);
        }
    }
    // The earth in it, a finger under the rim.
    let earth = foot + Vec3::Y * (high - 0.02);
    let ring = |turn: u32| {
        let (sin, cos) = (turn as f32 / 8.0 * core::f32::consts::TAU).sin_cos();
        earth + Vec3::new(cos, 0.0, sin) * half * 0.94
    };
    let soil = chunk.surface(Surface::Gravel);
    for turn in 0..8 {
        let dark = [0.16, 0.12, 0.09, 1.0];
        soil.triangle_mapped(
            [earth, ring(turn + 1), ring(turn)],
            Vec3::X,
            Vec3::Z,
            Surface::Gravel.tile_metres(),
            dark,
        );
    }
    shrubs::in_a_pot(pot, foot + Vec3::Y * high, seed, world);
}

/// A cable, each end as high above the ground there as it was measured.
fn cable(hung: &Cable, ground: &dyn Fn(Vec2) -> f32, world: &mut World) {
    let [(from, low), (to, high)] = hung.ends();
    let ends = [
        to_world(from, ground(from) + low),
        to_world(to, ground(to) + high),
    ];
    let line: Vec<Vec3> = (0..=PIECES)
        .map(|piece| {
            let part = f32::from(piece) / f32::from(PIECES);
            let hangs = hung.sag() * 4.0 * part * (1.0 - part);
            ends[0].lerp(ends[1], part) - Vec3::Y * hangs
        })
        .collect();
    let mesh = world.chunk_at(from.midpoint(to)).surface(Surface::Metal);
    tube(mesh, &line, hung.thick() * 0.5, 3, Surface::Metal, WIRE);
}

/// Four panes that open upwards, with a bar at each corner.
fn glass(foot: Vec3, (low, high): (f32, f32), tall: f32, along: Vec3, chunk: &mut Chunk) {
    let across = Vec3::Y.cross(along);
    let corner = |turn: usize, half: f32, up: f32| {
        let (x, z) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][turn % 4];
        foot + (along * x + across * z) * half + Vec3::Y * up
    };
    let outwards = |mut face: [Vec3; 4]| {
        let middle = (face[0] + face[2]) * 0.5;
        let axis = Vec3::new(foot.x, middle.y, foot.z);
        if (face[1] - face[0])
            .cross(face[2] - face[0])
            .dot(middle - axis)
            < 0.0
        {
            face.reverse();
        }
        face
    };
    for turn in 0..4 {
        let face = outwards([
            corner(turn, low, 0.0),
            corner(turn + 1, low, 0.0),
            corner(turn + 1, high, tall),
            corner(turn, high, tall),
        ]);
        chunk
            .surface(Surface::Glass)
            .quad_mapped(face, along, Vec3::Y, 1.0, PANE);
    }
    let iron: &mut MeshBuffer = chunk.surface(Surface::Metal);
    for turn in 0..4 {
        let bar = [corner(turn, low, 0.0), corner(turn, high, tall)];
        tube(iron, &bar, 0.011, 3, Surface::Metal, IRON);
        // The roof of the lantern: four slopes up to its knob.
        let top = foot + Vec3::Y * (tall + 0.16);
        let mut slope = [
            corner(turn, high * 1.12, tall),
            corner(turn + 1, high * 1.12, tall),
            top,
        ];
        if (slope[1] - slope[0]).cross(slope[2] - slope[0]).y < 0.0 {
            slope.swap(0, 1);
        }
        iron.triangle_mapped(slope, along, Vec3::Y, 1.0, shade(IRON, 1.3));
    }
    iron.post(
        foot + Vec3::Y * (tall + 0.13),
        (0.035, 0.012),
        0.12,
        6,
        1.0,
        IRON,
    );
}

/// A lantern on its arm: `at` is where its glass is, on the plan.
fn lantern(light: &Light, out: Vec2, arm: f32, level: f32, world: &mut World) {
    let at = light.at();
    let middle = to_world(at, level + light.height());
    let way = to_world(out, 0.0);
    let (tall, foot) = (0.42, middle - Vec3::Y * 0.21);
    let elbow = foot - Vec3::Y * 0.16;
    let wall = elbow - way * arm;
    let chunk = world.chunk_at(at);
    let iron = chunk.surface(Surface::Metal);
    let mut bar = |line: &[Vec3], thick: f32| tube(iron, line, thick, 5, Surface::Metal, IRON);
    // Out from the wall, and up under the lantern.
    bar(&[wall + Vec3::Y * 0.05, elbow, foot], 0.016);
    // The scroll that holds it: a curve from low on the wall to the arm.
    let scroll: Vec<Vec3> = (0..=7_u8)
        .map(|step| {
            let turn = f32::from(step) / 7.0 * core::f32::consts::FRAC_PI_2;
            let (sin, cos) = turn.sin_cos();
            wall - Vec3::Y * (0.3 * cos - 0.03) + way * (arm * 0.72 * sin)
        })
        .collect();
    bar(&scroll, 0.011);
    bar(&[wall - Vec3::Y * 0.36, wall + Vec3::Y * 0.16], 0.018);
    glass(foot, (0.1, 0.17), tall, way, chunk);
}

/// Hangs the cables and the lanterns of a city.
pub(crate) fn overhead(city: &City, world: &mut World) {
    let ground = |point: Vec2| city.ground(point);
    for hung in city.cables() {
        cable(hung, &ground, world);
    }
    for light in city.lights() {
        if let LightKind::Wall {
            out,
            arm: Some(arm),
        } = light.kind()
        {
            lantern(light, out, arm, city.ground(light.at()), world);
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::Colour;
    use rimini_domain::light::{Known, LAMPLIGHT, LightSpec};
    use rimini_domain::planter::Growth;

    use super::*;

    /// The box around what is in a world: lowest and highest corner.
    fn bounds(world: &World) -> (Vec3, Vec3) {
        let mut found = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for (_, chunk) in world.chunks() {
            for (_, mesh) in chunk.surfaces() {
                for point in mesh.positions.iter().copied().map(Vec3::from) {
                    found = (found.0.min(point), found.1.max(point));
                }
            }
        }
        found
    }

    #[test]
    fn a_pot_stands_on_the_ground_and_is_as_high_as_it_was_measured() {
        for (growth, over) in [
            (Growth::Bush, 0.5),
            (Growth::Standard, 2.0),
            (Growth::Climber, 1.6),
        ] {
            for shape in [PotShape::Round, PotShape::Box] {
                let clay = (shape, Colour([170, 100, 70]));
                let pot = Planter::new(clay, (0.6, 0.45), (growth, over), None).expect("a pot");
                let mut world = World::default();
                planter(Vec2::new(3.0, 4.0), pot, 7, 2.0, &mut world);
                let (low, high) = bounds(&world);
                assert!((low.y - 2.0).abs() < 0.01, "{growth:?}: {low}");
                let top = 2.0 + 0.45 + over;
                assert!(
                    high.y < top + 0.15 && high.y > top - 0.45,
                    "{growth:?}: {high}"
                );
                assert!(world.triangle_count() < 160, "{}", world.triangle_count());
            }
        }
    }

    #[test]
    fn a_cable_goes_from_end_to_end_and_hangs_in_the_middle() {
        let ends = [(Vec2::ZERO, 5.0), (Vec2::new(4.0, 0.0), 5.4)];
        let made = Cable::new(ends, 0.2, 0.02).expect("a cable");
        let mut world = World::default();
        cable(&made, &|_| 1.0, &mut world);
        let (low, high) = bounds(&world);
        assert!((high.y - 6.4).abs() < 0.05 && low.x > -0.05 && high.x < 4.05);
        assert!(low.y > 5.9 && low.y < 6.0, "{low}");
    }

    #[test]
    fn a_lantern_hangs_where_its_light_is_with_its_arm_to_the_wall() {
        let light = Light::new(LightSpec {
            kind: LightKind::Wall {
                out: Vec2::X,
                arm: Some(0.7),
            },
            at: Vec2::new(10.0, 5.0),
            height: 4.8,
            colour: LAMPLIGHT,
            reach: 20.0,
            known: Known::Seen,
        })
        .expect("a light");
        let mut world = World::default();
        lantern(&light, Vec2::X, 0.7, 1.0, &mut world);
        let (low, high) = bounds(&world);
        // From the wall, seventy centimetres back, to the far pane.
        assert!(
            (low.x - 9.3).abs() < 0.03 && high.x > 10.15 && high.x < 10.25,
            "{low} {high}"
        );
        assert!(low.y > 5.0 && high.y < 6.5, "{low} {high}");
    }
}
