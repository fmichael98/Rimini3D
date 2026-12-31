//! Lawns, and the strips of them that people walk bare.
//!
//! Seen from a path a lawn is not one green: it has patches a few steps
//! across, some of them of straw, and beside a quay, a stair, a bench, it
//! thins out to earth long before the stone begins. The patches are painted
//! at the corners of the ground, so a lawn is cut finer than the rest; the
//! strips are paths of the map (`surface=ground`), painted the same way:
//! bare in their middle, a lawn again at their edges, with no edge to see.

use glam::{Vec2, Vec3};
use rimini_domain::city::{AreaKind, City, Paving};
use rimini_domain::math::to_world;
use rimini_domain::shape::Polyline;
use rimini_domain::terrain::Terrain;

use super::run::Run;
use super::waves::wave;
use super::{SPLINTER, Skin, lawn, refined, squares};
use crate::mesh::{Surface, Tint, World};
use crate::plan::{Region, band, region_of, triangles, union};
use crate::relief;

/// No side of a piece of lawn is longer than this, in metres: enough for
/// patches a dozen steps across.
const PATCHES: f32 = 5.1;
/// Nor of a strip walked bare, which changes from its middle to its edge.
const STRIP: f32 = 0.6;
/// Nor of a whole field gone dry, which does so within this many metres.
const FIELD: (f32, f32) = (1.7, 3.5);
/// Grass that dried up: the picture of it is of dry grass, and this is
/// nearly that. By eye, on a photograph of the lawns by the bridge of
/// Tiberius, and on the picture of them from the air.
const STRAW: [f32; 3] = [0.84, 0.94, 0.85];
/// How far towards it a tended lawn goes in the driest of its patches.
const STRAW_MOST: f32 = 0.4;
/// Earth with some of that straw on it, as there.
const EARTH: [f32; 3] = [1.0, 0.97, 1.0];

/// A colour part of the way to another.
fn towards(from: Tint, to: [f32; 3], part: f32) -> Tint {
    let part = part.clamp(0.0, 1.0);
    let [red, green, blue] = [0, 1, 2].map(|at| from[at] + (to[at] - from[at]) * part);
    [red, green, blue, from[3]]
}

/// The tint of a lawn at a place, with its patches of straw.
fn patched(at: Vec2) -> Tint {
    let dry = 0.55 * wave(at, 9.0, 11) + 0.45 * wave(at, 19.0, 12);
    towards(lawn(at), STRAW, (dry - 0.52) / 0.3 * STRAW_MOST)
}

/// The tint of a strip walked bare, at a part of the way from its middle
/// (0) to its edge (1).
fn trodden(at: Vec2, aside: f32) -> Tint {
    let within = (1.0 - aside).clamp(0.0, 1.0);
    // Uneven, but at its edge a lawn like the one beside it.
    let uneven = 0.9 * (wave(at, 1.7, 13) - 0.5) * (within * 3.0).min(1.0);
    let bare = 1.35 * within + uneven;
    // The straw comes first, and the earth where that is gone too.
    let dry = towards(patched(at), STRAW, bare * 1.6);
    towards(dry, EARTH, bare * 1.4 - 0.4)
}

/// The strips of a city that people walk bare: where each runs, and half its
/// width. Whatever is grass there, on a lawn or on a terrace, is worn alike.
pub(super) struct Worn<'a>(Vec<(&'a Polyline, f32)>);

impl<'a> Worn<'a> {
    /// The strips of a city.
    pub(super) fn of(city: &'a City) -> Self {
        let bare = city.streets().iter();
        let bare = bare.filter(|street| street.paving() == Paving::Earth);
        Self(
            bare.map(|street| (street.line(), street.width() * 0.5))
                .collect(),
        )
    }

    /// The tint of the grass at a place: of the strip that wore it most, or
    /// of a lawn.
    pub(super) fn grass(&self, at: Vec2) -> Tint {
        let near = self
            .0
            .iter()
            .filter(|(line, half)| line.bounds().grown(*half).contains(at));
        let aside = near
            .map(|(line, half)| line.distance_to(at) / half)
            .fold(1.0, f32::min);
        if aside < 1.0 {
            trodden(at, aside)
        } else {
            patched(at)
        }
    }
}

/// Which way a lawn faces at a place: as the ground slopes around it, so
/// that the light does not break along a line where two pieces of it meet.
/// Where the ground falls at a wall only the side that goes on counts.
fn facing(terrain: &Terrain, at: Vec2) -> Vec3 {
    const AROUND: f32 = 1.5;
    const STEEPEST: f32 = 0.9;
    let here = terrain.height_at(at);
    let slope = |way: Vec2| {
        let before = (here - terrain.height_at(at - way * AROUND)) / AROUND;
        let after = (terrain.height_at(at + way * AROUND) - here) / AROUND;
        match (before.abs() < STEEPEST, after.abs() < STEEPEST) {
            (true, true) => f32::midpoint(before, after),
            (true, false) => before,
            (false, true) => after,
            (false, false) => 0.0,
        }
    };
    let (east, north) = (slope(Vec2::X), slope(Vec2::Y));
    Vec3::new(-east, 1.0, north).normalize()
}

/// Draws a piece of lawn, each corner at its height and facing as the
/// ground does there.
pub(super) fn piece(
    corners: [(Vec2, f32); 3],
    terrain: &Terrain,
    run: &Run,
    tint: &dyn Fn(Vec2) -> Tint,
    world: &mut World,
) {
    let [from, one, two] = corners.map(|(at, _)| at);
    // Three corners in a line are no ground.
    if (one - from).perp_dot(two - from) <= SPLINTER {
        return;
    }
    let middle = (from + one + two) / 3.0;
    let mesh = world.chunk_at(middle).surface(Surface::Grass);
    let [a, b, c] = corners.map(|(at, height)| {
        mesh.vertex(
            to_world(at, height),
            facing(terrain, at),
            run.uv(at, Surface::Grass.tile_metres()),
            tint(at),
        )
    });
    mesh.face(a, b, c);
}

/// Lays grass on some free ground, no piece longer than `finest`.
fn spread(free: &[Region], finest: f32, skin: &mut Skin, tint: &dyn Fn(Vec2) -> Tint) {
    let run = Run::by_the_compass(Vec2::X);
    let (points, indices) = triangles(free);
    let mut pieces: Vec<[Vec2; 3]> = Vec::with_capacity(indices.len() / 3);
    for corner in indices.as_chunks::<3>().0 {
        let corners = [0, 1, 2].map(|index| points.get(corner[index] as usize).copied());
        if let [Some(a), Some(b), Some(c)] = corners {
            pieces.push([a, b, c]);
        }
    }
    if !skin.terrain.is_flat() {
        pieces = relief::on_the_lattice(skin.terrain, &pieces);
    }
    for [a, b, c] in refined(pieces, finest) {
        let corners = [a, b, c].map(|point| (point, skin.terrain.lattice_at(point)));
        piece(corners, skin.terrain, &run, tint, skin.world);
    }
}

/// Lays the strips walked bare and then the lawns around them, where nobody
/// has laid anything else.
pub(super) fn lay(city: &City, skin: &mut Skin) {
    let worn = Worn::of(city);
    for (line, half) in &worn.0 {
        let free = skin.taken.left(&band(line.points(), half * 2.0));
        spread(&free, STRIP, skin, &|at| worn.grass(at));
        skin.taken.take(&free);
    }
    for (field, region) in squares(city, Paving::Earth) {
        let free = skin.taken.left(&region);
        // Dry well within its outline, a lawn again where it ends.
        let aside = |at: Vec2| {
            let within = field.outline().distance_to_edge(at);
            1.0 - 0.75 * (within / FIELD.1).min(1.0)
        };
        spread(&free, FIELD.0, skin, &|at| trodden(at, aside(at)));
        skin.taken.take(&free);
    }
    let lawns: Vec<Region> = city
        .areas()
        .iter()
        .filter(|area| area.kind() == AreaKind::Green)
        .map(|area| region_of(area.outline(), area.holes()))
        .collect();
    let free = skin.taken.left(&union(&lawns));
    spread(&free, PATCHES, skin, &patched);
    skin.taken.take(&free);
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{ElementId, Street, StreetKind};
    use rimini_domain::fixtures;

    use super::*;

    #[test]
    fn a_strip_walked_bare_is_earth_in_its_middle_and_a_lawn_at_its_edges() {
        let mut parts = fixtures::hilly_district_parts();
        let lawn = parts
            .areas
            .iter()
            .find(|area| area.kind() == AreaKind::Green)
            .map(|area| area.outline().interior_point())
            .expect("a lawn");
        let path = Street::new(
            ElementId(77_001),
            vec![lawn - Vec2::X * 4.0, lawn + Vec2::X * 4.0],
            StreetKind::Footpath,
            Some(2.0),
            Some(Paving::Earth),
            None,
            false,
        );
        parts.streets.push(path.expect("a path"));
        let city = City::new(parts).expect("a district");
        let mut world = World::default();
        super::super::ground(&city, &mut world);
        // How red the corners are beside their green: grass is not.
        let mut found = [(0.0_f32, 0_u32); 2];
        for (_, chunk) in world.chunks() {
            for (_, mesh) in chunk.surfaces().filter(|(s, _)| *s == Surface::Grass) {
                for (corner, colour) in mesh.positions.iter().zip(&mesh.colours) {
                    let off = Vec2::new(corner[0], -corner[2]) - lawn;
                    let place = match off.y.abs() {
                        _ if off.x.abs() > 3.0 => continue,
                        ..0.2 => 0,
                        0.9..1.1 => 1,
                        _ => continue,
                    };
                    found[place].0 += colour[0] / colour[1];
                    found[place].1 += 1;
                }
            }
        }
        let [middle, edge] = found.map(|(sum, count)| sum / count as f32);
        assert!(found.iter().all(|(_, count)| *count > 5), "{found:?}");
        assert!(middle > 0.95 && edge < middle - 0.05, "{middle} {edge}");
    }

    #[test]
    fn the_light_does_not_break_across_a_lawn_and_a_wall_does_not_tilt_it() {
        use rimini_domain::quay::fixtures::quayside_parts;

        let city = City::new(quayside_parts()).expect("a quayside");
        let terrain = city.terrain();
        // Down the slope of grass, from the street to the quay: never a
        // jump, though the ground bends twice.
        let mut last = facing(terrain, Vec2::new(30.0, -16.0));
        let mut steepest = 1.0_f32;
        for step in 1..=120 {
            let next = facing(terrain, Vec2::new(30.0, -16.0 + step as f32 * 0.1));
            assert!(next.dot(last) > 0.995, "{next} after {last}");
            steepest = steepest.min(next.y);
            last = next;
        }
        assert!(steepest < 0.9, "{steepest}");
        // At the foot of the wall and on its top the ground is level.
        for north in [-5.8, -6.4] {
            assert!(facing(terrain, Vec2::new(0.0, north)).y > 0.99, "{north}");
        }
    }

    #[test]
    fn a_lawn_has_green_and_straw_a_few_steps_from_each_other() {
        let red: Vec<f32> = (0..600)
            .map(|step| patched(Vec2::new(step as f32, step as f32 * 0.31)))
            .map(|tint| tint[0] / tint[1])
            .collect();
        let straw = red.iter().filter(|red| **red > 0.85).count();
        assert!((20..300).contains(&straw), "{straw} of 600");
        assert!(red.iter().filter(|red| **red < 0.75).count() > 100);
    }
}
