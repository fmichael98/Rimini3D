//! New brickwork by the water: what twenty years of rain, salt and damp did
//! to the stair and the walls of piazza sull'Acqua.
//!
//! Read on photographs of the stair: the tops of its parapets are nearly
//! black, and so is the first hand of wall under them; near the water the
//! bricks stay damp and are of a dark red, up to an edge that wanders; just
//! above it the salt comes out and bleaches them. The colour changes over
//! hands, not over bricks: it is on the corners of a wall cut into pieces
//! ([`side`]), over the picture of the bricks ([`Surface::JointedBrick`]).

use glam::Vec2;
use rimini_domain::city::Colour;

use crate::building::WallPlane;
use crate::ground::wave;
use crate::mesh::{MeshBuffer, Surface, Tint, tint};

/// The middle colour of the bricks as they are painted, joints and all, in
/// light (a test paints them and compares).
const AS_PAINTED: [f32; 3] = [0.524, 0.241, 0.138];
/// How much lighter than that a colour may be, to be given to them.
const MOST: f32 = 1.25;
/// The top of a parapet, against its side.
pub(crate) const SOOT: [f32; 3] = [0.3, 0.26, 0.26];
/// How far down a side the black of its top comes, in metres: little here,
/// more there.
const DRIPS: (f32, f32) = (0.1, 0.55);
/// How high above the sea the damp reaches, and how much more or less.
const DAMP: (f32, f32) = (1.3, 0.8);
/// What it makes of the bricks, and what the salt makes of those above it.
const WET: [f32; 3] = [0.66, 0.5, 0.48];
const SALT: [f32; 3] = [1.12, 1.4, 1.65];
/// How high the band of salt is, in metres.
const BLEACHED: f32 = 0.55;
/// How far apart the corners of the pieces of a wall are, along it and up.
const PIECE: (f32, f32) = (0.4, 0.24);

/// The tint that gives the bricks a colour somebody saw.
pub(crate) fn tone(seen: Colour) -> Tint {
    let light = tint(seen);
    let part = |channel: usize| (light[channel] / AS_PAINTED[channel]).min(MOST);
    [part(0), part(1), part(2), 1.0]
}

/// What bricks of a colour somebody saw are drawn with: red ones as they are
/// painted, joints and all; those too pale for that in the pale bricks, which
/// take any colour.
pub(crate) fn laid(seen: Colour) -> (Surface, Tint) {
    let light = tint(seen);
    let fits = |channel: usize| light[channel] <= AS_PAINTED[channel] * MOST;
    if (0..3).all(fits) {
        (Surface::JointedBrick, tone(seen))
    } else {
        (Surface::PaleBrick, light)
    }
}

fn times(tint: Tint, by: [f32; 3], share: f32) -> Tint {
    let part = |channel: usize| tint[channel] * (1.0 + (by[channel] - 1.0) * share);
    [part(0), part(1), part(2), tint[3]]
}

/// The same bricks under the black of a parapet.
pub(crate) fn sooty(bricks: Tint) -> Tint {
    times(bricks, SOOT, 1.0)
}

fn ramp(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// What the years made of the bricks of a wall at a place of it: `along`
/// metres from its beginning, `level` over the sea, under a top at `top` that
/// is black if it is `bare` to the rain.
fn aged(bricks: Tint, at: Vec2, level: f32, (top, bare): (f32, bool)) -> Tint {
    // Where on the wall, on a plan of its own: two walls of one corner go on
    // with each other.
    let place = Vec2::new(at.x - at.y, level * 1.6);
    let slow = wave(place, 1.7, 71);
    let mut seen = times(bricks, [0.84, 0.82, 0.82], wave(place, 2.9, 72));
    if bare {
        // Drops run down: narrow and long.
        let runs = wave(Vec2::new(place.x, 0.0), 0.33, 73);
        let deep = DRIPS.0 + DRIPS.1 * runs * runs;
        seen = times(seen, SOOT, 0.8 * (1.0 - ramp(0.0, deep, top - level)));
    }
    let edge = DAMP.0 + DAMP.1 * (slow - 0.5);
    let wet = 1.0 - ramp(edge - 0.14, edge + 0.1, level);
    let salt = ramp(edge - 0.05, edge + 0.16, level)
        * (1.0 - ramp(edge + BLEACHED * 0.5, edge + BLEACHED * 1.6, level))
        * (0.35 + 0.65 * wave(place, 0.8, 74));
    times(times(seen, WET, wet), SALT, 0.75 * salt)
}

/// A side of brickwork, facing out: along the wall from `s.0` to `s.1`, from
/// a foot (one level at each end) up to `top`.
pub(crate) fn side(
    wall: &WallPlane,
    mesh: &mut MeshBuffer,
    s: (f32, f32),
    foot: (f32, f32),
    (top, bare): (f32, bool),
    bricks: Tint,
) {
    let tile = Surface::JointedBrick.tile_metres();
    let long = s.1 - s.0;
    let columns = (long / PIECE.0).ceil().max(1.0) as usize;
    let deepest = foot.0.min(foot.1);
    let rows = ((top - deepest) / PIECE.1).ceil().max(1.0) as usize;
    let corner = |column: usize, row: usize| {
        let share = column as f32 / columns as f32;
        let ground = foot.0 + (foot.1 - foot.0) * share;
        let level = top - (top - deepest) * row as f32 / rows as f32;
        let along = s.0 + long * share;
        let (level, place) = (level.max(ground), wall.at(along, 0.0, 0.0));
        let plan = Vec2::new(place.x, -place.z);
        (
            wall.at(along, level, 0.0),
            wall.picture(along, level, tile),
            aged(bricks, plan, level, (top, bare)),
        )
    };
    for column in 0..columns {
        for row in 0..rows {
            let (a, b) = (corner(column, row + 1), corner(column + 1, row + 1));
            let (c, d) = (corner(column + 1, row), corner(column, row));
            if (c.0.y - b.0.y).max(d.0.y - a.0.y) < 1e-3 {
                continue;
            }
            for [a, b, c] in [[a, b, c], [a, c, d]] {
                mesh.triangle_tinted([a.0, b.0, c.0], [a.1, b.1, c.1], [a.2, b.2, c.2]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_comes_out_as_it_was_seen() {
        let texture = rimini_materials::paint(Surface::JointedBrick, 256);
        let points = texture.albedo.len() as f32 / 4.0;
        for (channel, written) in AS_PAINTED.into_iter().enumerate() {
            let light = |byte: &u8| (f32::from(*byte) / 255.0).powf(2.2);
            let bytes = texture.albedo.iter().skip(channel).step_by(4);
            let mean = bytes.map(light).sum::<f32>() / points;
            assert!((mean - written).abs() < 0.02, "{channel}: {mean}");
        }
    }

    #[test]
    fn a_wall_is_black_on_top_pale_over_the_damp_and_red_by_the_water() {
        let mut mesh = MeshBuffer::default();
        let wall = WallPlane::new(Vec2::ZERO, Vec2::X, 0.0);
        let bricks = [1.0, 1.0, 1.0, 1.0];
        side(
            &wall,
            &mut mesh,
            (0.0, 6.0),
            (0.0, 0.3),
            (3.0, true),
            bricks,
        );
        let mean = |low: f32, high: f32| {
            let there = mesh.positions.iter().zip(&mesh.colours);
            let there = there.filter(|(at, _)| (low..high).contains(&at[1]));
            let green: Vec<f32> = there.map(|(_, tint)| tint[1]).collect();
            green.iter().sum::<f32>() / green.len() as f32
        };
        assert!(mean(2.95, 3.1) < 0.5, "{}", mean(2.95, 3.1));
        assert!(mean(1.3, 1.8) > mean(2.2, 2.6), "salt");
        assert!(mean(0.0, 0.7) < 0.6 * mean(2.2, 2.6), "damp");
        // It covers the wall, and all of it looks out.
        let area: f32 = (mesh.indices.as_chunks::<3>().0.iter())
            .map(|corners| {
                let [a, b, c] = corners.map(|at| glam::Vec3::from(mesh.positions[at as usize]));
                let across = (b - a).cross(c - a);
                assert!(across.z > -1e-6, "{across}");
                across.length() * 0.5
            })
            .sum();
        assert!((area - 6.0 * 2.85).abs() < 0.05, "{area}");
    }
}
