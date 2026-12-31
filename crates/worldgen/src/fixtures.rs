//! The lamps of the lights somebody saw: a lantern on its arm, a floodlight
//! on its bracket. By day too they hang on the walls of the town; what is
//! only guessed ([`Known::Estimated`]) has none, and what is sunk in the
//! ground shows nothing worth a triangle.

use glam::{Vec2, Vec3};
use rimini_domain::city::City;
use rimini_domain::light::{Housing, Known, Light, LightKind};
use rimini_domain::math::{sin_cos, to_world};

use crate::mesh::{Chunk, Surface, Tint, World, tint};
use crate::props::{IRON, ZINC};
use crate::turned::bar;

/// Lower than this, in metres, a floodlight is sunk in the paving.
const SUNK: f32 = 1.0;
/// How far behind it the wall can be that carries a light, in metres.
const TO_THE_WALL: f32 = 2.2;
/// Glass so warm is that of a lamp: whoever draws the night lights it.
const WARM: Tint = [1.0, 0.82, 0.55, 1.0];
/// That of a floodlight is clear, and by day there is only dark behind it.
const CLEAR: Tint = [0.45, 0.34, 0.14, 1.0];

/// How far behind a light its wall is, looking `back`: nothing if it hangs
/// under a ceiling or on a pole.
fn wall_behind(city: &City, at: Vec2, back: Vec2) -> Option<f32> {
    if city.building_at(at).is_some() {
        return None;
    }
    (1..=(TO_THE_WALL / 0.05) as u32)
        .map(|step| step as f32 * 0.05)
        .find(|far| city.building_at(at + back * *far).is_some())
}

/// A lantern: a box of glass under a little roof, on the arm that comes out
/// of the wall behind it, or on the rod it hangs from.
fn lantern(light: &Light, out: Vec2, wall: Option<f32>, chunk: &mut Chunk) {
    let glass = to_world(light.at(), light.height());
    let along = to_world(out, 0.0);
    chunk.surface(Surface::Glass).slab(
        glass - Vec3::Y * 0.2,
        along,
        Vec3::new(0.24, 0.38, 0.24),
        1.0,
        WARM,
    );
    let mesh = chunk.surface(Surface::Metal);
    let tile = Surface::Metal.tile_metres();
    let roof = glass + Vec3::Y * 0.2;
    mesh.slab(roof, along, Vec3::new(0.34, 0.05, 0.34), tile, IRON);
    let above = roof + Vec3::Y * 0.22;
    bar(mesh, roof, above, (0.02, 0.02), 6, IRON);
    match wall {
        Some(far) => {
            let on_it = above - along * far;
            bar(mesh, above, on_it, (0.018, 0.022), 6, IRON);
            // The strut under the arm.
            let foot = on_it - Vec3::Y * 0.35;
            bar(
                mesh,
                foot,
                above - along * far * 0.4,
                (0.012, 0.012),
                5,
                IRON,
            );
        }
        None => bar(mesh, above, above + Vec3::Y * 0.5, (0.012, 0.012), 5, IRON),
    }
}

/// A floodlight: a drum that looks where its light goes, and the bracket
/// that holds it to the wall or to the pole behind.
fn floodlight(light: &Light, (towards, rise): (Vec2, f32), wall: Option<f32>, chunk: &mut Chunk) {
    let (up, level) = sin_cos(rise.to_radians());
    let aim = to_world(towards, 0.0) * level + Vec3::Y * up;
    let middle = to_world(light.at(), light.height());
    let (back, front) = (middle - aim * 0.16, middle + aim * 0.12);
    let mesh = chunk.surface(Surface::Metal);
    bar(mesh, back - aim * 0.02, back, (0.0, 0.13), 8, ZINC);
    bar(mesh, back, front, (0.13, 0.19), 8, ZINC);
    let foot = middle - to_world(towards, 0.0) * wall.unwrap_or(0.1);
    bar(mesh, middle, foot, (0.03, 0.03), 5, ZINC);
    let glass = chunk.surface(Surface::Glass);
    bar(
        glass,
        front + aim * 0.01,
        front - aim * 0.01,
        (0.0, 0.18),
        8,
        CLEAR,
    );
}

/// A small floodlight as somebody saw it by day: a tube that looks where its
/// light goes on a bracket flat on the wall behind it, or a block on the
/// ground.
fn housed(light: &Light, (towards, rise): (Vec2, f32), housing: Housing, chunk: &mut Chunk) {
    /// Half as wide as a tube, how long it is, how far its bracket is.
    const TUBE: (f32, f32, f32) = (0.055, 0.26, 0.16);
    const BLOCK: f32 = 0.2;
    let out = to_world(towards, 0.0);
    let at = to_world(light.at(), light.height());
    let tile = Surface::Metal.tile_metres();
    match housing {
        Housing::Tube(colour) => {
            let colour = tint(colour);
            let (up, level) = sin_cos(rise.to_radians());
            let aim = out * level + Vec3::Y * up;
            let (back, front) = (at - aim * TUBE.1 * 0.4, at + aim * TUBE.1 * 0.6);
            let mesh = chunk.surface(Surface::Metal);
            bar(mesh, back - aim * 0.01, back, (0.0, TUBE.0), 8, colour);
            bar(mesh, back, front, (TUBE.0, TUBE.0), 8, colour);
            let foot = at - out * TUBE.2;
            bar(mesh, at, foot, (0.018, 0.018), 5, colour);
            let plate = Vec3::new(0.02, 0.3, 0.08);
            mesh.slab(foot - Vec3::Y * 0.17, out, plate, tile, colour);
            let glass = chunk.surface(Surface::Glass);
            let (near, far) = (front - aim * 0.012, front - aim * 0.02);
            bar(glass, near, far, (0.0, TUBE.0 * 0.92), 8, CLEAR);
        }
        Housing::Block(colour) => {
            let size = Vec3::new(BLOCK, light.height() + 0.02, BLOCK);
            let foot = to_world(light.at(), -0.02);
            let mesh = chunk.surface(Surface::Metal);
            mesh.slab(foot, out, size, tile, tint(colour));
            let glass = chunk.surface(Surface::Glass);
            let face = foot + out * (BLOCK * 0.5 + 0.004) + Vec3::Y * light.height() * 0.45;
            let pane = Vec3::new(0.004, light.height() * 0.4, BLOCK * 0.7);
            glass.slab(face, out, pane, 1.0, CLEAR);
        }
    }
}

/// Hangs what somebody saw.
pub(crate) fn hang(city: &City, world: &mut World) {
    for light in city.lights() {
        let sunk = light.height() < SUNK && light.housing().is_none();
        if light.known() == Known::Estimated || sunk {
            continue;
        }
        let level = city.ground(light.at());
        let chunk = world.chunk_at(light.at());
        let mark = chunk.mark();
        match light.kind() {
            // A post is a prop; a lantern whose arm somebody saw by day is
            // hung by `street_things`.
            LightKind::Post | LightKind::Wall { arm: Some(_), .. } => {}
            LightKind::Wall { out, arm: None } => {
                lantern(light, out, wall_behind(city, light.at(), -out), chunk);
            }
            LightKind::Flood { towards, rise, .. } => {
                if let Some(housing) = light.housing() {
                    housed(light, (towards, rise), housing, chunk);
                    chunk.lift_since(&mark, &|_| level);
                    continue;
                }
                let wall = wall_behind(city, light.at(), -towards);
                floodlight(light, (towards, rise), wall, chunk);
            }
        }
        chunk.lift_since(&mark, &|_| level);
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures;
    use rimini_domain::light::{LAMPLIGHT, LightSpec, of_the_town};

    use super::*;

    /// The district with these lights written down.
    fn lit(lights: Vec<Light>) -> City {
        let mut parts = fixtures::district_parts();
        parts.lights = lights;
        City::new(parts).expect("a city")
    }

    fn triangles(city: &City) -> usize {
        let mut world = World::default();
        hang(city, &mut world);
        world
            .chunks()
            .map(|(_, chunk)| chunk.triangle_count())
            .sum()
    }

    #[test]
    fn a_lamp_somebody_saw_hangs_there_by_day_and_a_guessed_one_does_not() {
        let bare = lit(Vec::new());
        // Where a lantern would be guessed there is a wall behind it.
        let guessed = of_the_town(&bare)
            .into_iter()
            .find(|light| {
                matches!(light.kind(), LightKind::Wall { .. })
                    && bare.building_at(light.at()).is_none()
            })
            .expect("a lantern");
        let LightKind::Wall { out, .. } = guessed.kind() else {
            panic!("{guessed:?}");
        };
        let far = wall_behind(&bare, guessed.at(), -out).expect("a wall");
        assert!((0.5..1.3).contains(&far), "{far}");
        let light = |kind: LightKind, height: f32, known: Known| {
            Light::new(LightSpec {
                kind,
                at: guessed.at(),
                height,
                colour: LAMPLIGHT,
                reach: 20.0,
                known,
            })
            .expect("a light")
        };
        let flood = LightKind::Flood {
            towards: out,
            rise: -40.0,
            spread: 60.0,
        };
        assert_eq!(triangles(&bare), 0);
        assert_eq!(triangles(&lit(vec![guessed])), 0);
        assert_eq!(triangles(&lit(vec![light(flood, 0.1, Known::Seen)])), 0);
        // One that somebody saw by day is drawn as it is, even at the foot.
        let tube = light(flood, 2.0, Known::Seen).housed(Housing::Tube(LAMPLIGHT));
        let block = light(flood, 0.3, Known::Seen).housed(Housing::Block(LAMPLIGHT));
        for seen in [tube, block] {
            let count = triangles(&lit(vec![seen]));
            assert!((12..120).contains(&count), "{seen:?}: {count}");
        }
        for kind in [guessed.kind(), flood] {
            let count = triangles(&lit(vec![light(kind, 5.0, Known::Seen)]));
            assert!((20..200).contains(&count), "{kind:?}: {count}");
        }
    }
}
