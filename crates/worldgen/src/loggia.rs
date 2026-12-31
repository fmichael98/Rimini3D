//! A market hall built as it was measured (`rimini_domain::loggia`): the
//! front like a triumphal arch with its attic and scrolls, the two rows of
//! piers, the rear with its gable, the open roof on its trusses, and what
//! stands inside.
//!
//! Heights are above the level the hall stands at, the ground at the foot
//! of its front; the ground itself goes up and down, and walls go down to it.

mod front;
mod furniture;
mod paving;
mod rear;
mod roof;
mod sides;
mod weeds;

use glam::{Vec2, Vec3};
use rimini_domain::city::Building;
use rimini_domain::loggia::{Loggia, LoggiaSpec};
use rimini_domain::matter::Matter;

use crate::arcade::moulding::{Bed, sweep};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, tint};
use crate::monuments::Frame;
use crate::playhouse::Span;

/// Iron: ties, gutters, downpipes.
const IRON: Tint = [0.05, 0.045, 0.04, 1.0];
/// Istrian stone in the open air: the tablet, the posts at the rear.
const ISTRIAN: Tint = [0.72, 0.7, 0.65, 1.0];
/// The old dark timber of the roof.
const TIMBER: Tint = [0.13, 0.08, 0.05, 1.0];
/// How far the feet of the walls go below the lowest ground.
const DUG: f32 = 0.3;
/// How far a plinth stands out, and how high it is.
const PLINTH: (f32, f32) = (0.07, 0.64);

/// What the hall is made of, each for its material.
#[derive(Default)]
struct Parts {
    brick: MeshBuffer,
    stone: MeshBuffer,
    plaster: MeshBuffer,
    tiles: MeshBuffer,
    timber: MeshBuffer,
    iron: MeshBuffer,
    /// The slabs of the floor.
    slabs: MeshBuffer,
    /// The water that falls.
    jet: MeshBuffer,
    /// What grows on the cornices.
    weeds: MeshBuffer,
    water: MeshBuffer,
}

/// The hall, where it stands, and its colours.
#[derive(Clone, Copy)]
struct Site<'a> {
    hall: &'a Loggia,
    measures: &'a LoggiaSpec,
    land: &'a crate::arcade::Land<'a>,
    /// Along the front, up, into the building.
    front: Frame,
    /// Across the room, up, along it.
    room: Frame,
    /// What its small differences are drawn from.
    seed: u64,
    /// Where the walls start: below the lowest ground around.
    low: f32,
    brick: Tint,
    stone: Tint,
    tiles: Tint,
}

impl Site<'_> {
    /// The height of the ground at a point of a frame.
    fn ground(&self, frame: &Frame, x: f32, z: f32) -> f32 {
        let point = frame.at(x, 0.0, z);
        (self.land)(Vec2::new(point.x, -point.z))
    }

    /// How far across the room its inner walls are from the axis.
    fn inside(&self) -> f32 {
        self.measures.hall.half - self.measures.hall.wall
    }
}

/// Builds the hall into its chunk; `brick` is the colour of its walls.
pub(crate) fn build(
    building: &Building,
    hall: &Loggia,
    brick: Tint,
    land: &crate::arcade::Land,
    chunk: &mut Chunk,
) {
    let measures = hall.measures();
    let lowest = hall
        .outline()
        .into_iter()
        .chain([hall.at(0.0, measures.length * 0.5)])
        .map(land)
        .fold(0.0_f32, f32::min);
    let site = Site {
        hall,
        measures,
        land,
        front: Frame::new(measures.foot, hall.along()),
        room: Frame::new(measures.foot, hall.across()),
        seed: building.look_id().0,
        low: lowest - DUG,
        brick,
        stone: tint(measures.stone),
        tiles: crate::roof::tile_tint(building),
    };
    let mut parts = Parts::default();
    front::build(&site, &mut parts);
    // Behind the front the bricks may be of another colour.
    let hall_site = Site {
        brick: measures.bricks.map_or(brick, tint),
        ..site
    };
    sides::build(&hall_site, &mut parts);
    rear::build(&hall_site, &mut parts);
    roof::build(&hall_site, &mut parts);
    paving::build(&hall_site, &mut parts);
    furniture::build(&hall_site, &mut parts);
    weeds::build(&site, &mut parts);
    for (surface, matter, mesh) in [
        (Surface::PaleBrick, Matter::Brick, parts.brick),
        (Surface::Marble, Matter::Stone, parts.stone),
        (Surface::Plaster, Matter::Plaster, parts.plaster),
        (Surface::RoofTiles, Matter::Terracotta, parts.tiles),
        (Surface::Wood, Matter::Wood, parts.timber),
        (Surface::Metal, Matter::Iron, parts.iron),
        (Surface::Marble, Matter::Paving, parts.slabs),
        (Surface::Marble, Matter::Water, parts.jet),
        (Surface::Grass, Matter::Foliage, parts.weeds),
        (Surface::Water, Matter::Water, parts.water),
    ] {
        if mesh.triangle_count() > 0 {
            chunk.made_of(surface, matter).append(&mesh);
        }
    }
}

/// A moulding of brick: run like one of stone, laid in bricks of their size.
fn moulded(
    mesh: &mut MeshBuffer,
    bed: &Bed,
    path: &[Span],
    profile: &[Span],
    closed: bool,
    colour: Tint,
) {
    let mut run = MeshBuffer::default();
    sweep(&mut run, bed, path, profile, closed, colour);
    let laid = Surface::Stone.tile_metres() / Surface::PaleBrick.tile_metres();
    for uv in &mut run.uvs {
        *uv = uv.map(|along| along * laid);
    }
    mesh.append(&run);
}

/// The same path on the other side of the axis, still with the outside on
/// the right of who walks it.
fn mirrored(path: &[Span]) -> Vec<Span> {
    path.iter().rev().map(|&(x, z)| (-x, z)).collect()
}

/// A closed path that turns with its outside on the right.
fn around(mut ring: Vec<Span>) -> Vec<Span> {
    let doubled: f32 = (0..ring.len())
        .map(|at| {
            let ((x0, y0), (x1, y1)) = (ring[at], ring[(at + 1) % ring.len()]);
            x0 * y1 - x1 * y0
        })
        .sum();
    if doubled < 0.0 {
        ring.reverse();
    }
    ring
}

/// The foot of a pier: a plinth from the ground up, its edge cut back.
fn plinth(low: f32) -> [Span; 4] {
    let (out, top) = PLINTH;
    [(0.0, top), (out * 0.4, top), (out, top - 0.09), (out, low)]
}

/// A beam between two points, `wide` and `high`.
fn beam(mesh: &mut MeshBuffer, (a, b): (Vec3, Vec3), (wide, high): Span, colour: Tint) {
    let along = b - a;
    let base = a.midpoint(b) - Vec3::Y * (high * 0.5);
    let size = Vec3::new(along.length(), high, wide);
    mesh.slab(base, along, size, Surface::Wood.tile_metres(), colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rimini_domain::city::{BuildingKind, BuildingSpec, ElementId};
    use rimini_domain::fixtures::small_hall;

    fn hall() -> Building {
        let square = [Vec2::ZERO, Vec2::X * 9.0, Vec2::splat(9.0), Vec2::Y * 9.0];
        let mut spec = BuildingSpec::new(ElementId(7), square.to_vec(), BuildingKind::Civic);
        spec.loggia = Some(small_hall());
        Building::new(spec).expect("a building")
    }

    fn built(land: &crate::arcade::Land) -> (Building, Chunk) {
        let (building, mut chunk) = (hall(), Chunk::default());
        let hall = building.loggia().expect("a hall");
        build(&building, hall, [0.6, 0.4, 0.3, 1.0], land, &mut chunk);
        (building, chunk)
    }

    /// Every triangle, in metres: across, up, along (the front looks south).
    fn triangles(chunk: &Chunk) -> Vec<[Vec3; 3]> {
        let corners = |mesh: &MeshBuffer| -> Vec<[Vec3; 3]> {
            let at = |index: u32| Vec3::from_array(mesh.positions[index as usize]);
            let of = |t: &[u32]| [at(t[0]), at(t[1]), at(t[2])];
            mesh.indices.chunks(3).map(of).collect()
        };
        chunk
            .pieces()
            .flat_map(|(.., mesh)| corners(mesh))
            .collect()
    }

    /// Whether a line of sight from one point to another meets a triangle.
    fn seen(all: &[[Vec3; 3]], from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        !all.iter().any(|[a, b, c]| {
            let (u, v) = (*b - *a, *c - *a);
            let across = way.cross(v);
            let volume = u.dot(across);
            if volume.abs() < 1e-7 {
                return false;
            }
            let off = from - *a;
            let (s, over) = (off.dot(across) / volume, off.cross(u));
            let (r, t) = (way.dot(over) / volume, v.dot(over) / volume);
            s >= 0.0 && r >= 0.0 && s + r <= 1.0 && (0.0..=1.0).contains(&t)
        })
    }

    #[test]
    fn it_goes_from_the_ground_to_the_gable_of_its_front_and_costs_little() {
        let (_, chunk) = built(&|_| 0.0);
        assert_eq!(chunk, built(&|_| 0.0).1);
        let heights: Vec<f32> = triangles(&chunk).iter().flatten().map(|c| c.y).collect();
        let top = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!((top - 12.05).abs() < 0.02, "{top}");
        let low = heights.iter().copied().fold(f32::INFINITY, f32::min);
        assert!((low + DUG).abs() < 1e-3, "{low}");
        let count = chunk.triangle_count();
        assert!((6_000..30_000).contains(&count), "{count} triangles");
    }

    #[test]
    fn one_sees_through_it_from_the_square_to_the_lane_and_from_side_to_side() {
        let (building, chunk) = built(&|_| 0.0);
        let hall = building.loggia().expect("a hall");
        let all = triangles(&chunk);
        let eye = |point: Vec2| Vec3::new(point.x, 1.7, -point.y);
        assert!(seen(&all, eye(hall.at(0.0, -4.0)), eye(hall.at(0.0, 26.0))));
        for (from, to) in hall.openings() {
            let s = f32::midpoint(from, to);
            assert!(seen(&all, eye(hall.at(-5.0, s)), eye(hall.at(5.0, s))));
        }
        for (from, to) in hall.piers() {
            let s = f32::midpoint(from, to);
            assert!(!seen(&all, eye(hall.at(-5.0, s)), eye(hall.at(5.0, s))));
        }
        // The lanes beside it pass under the arches at the sides.
        for x in [-4.91, 4.91] {
            let (out, within) = (hall.on_the_front(x, -3.0), hall.on_the_front(x, 5.0));
            assert!(seen(&all, eye(out), eye(within)));
        }
        // From the aisle one looks up at the timber, not at the sky.
        let above = eye(hall.at(0.4, 9.0)) + Vec3::Y * 12.0;
        assert!(!seen(&all, eye(hall.at(0.4, 9.0)), above));
    }

    #[test]
    fn its_floor_and_its_feet_follow_the_ground() {
        // It rises two in a hundred towards the rear, and lies lower on one side.
        let land = |point: Vec2| point.y * 0.02 - point.x * 0.01;
        let (_, chunk) = built(&land);
        let (.., floor) = chunk
            .pieces()
            .find(|(surface, matter, _)| (*surface, *matter) == (Surface::Marble, Matter::Paving))
            .expect("a floor");
        for [x, y, z] in &floor.positions {
            let over = y - land(Vec2::new(*x, -z));
            assert!((0.0..0.03).contains(&over), "{over}");
        }
        let (.., brick) = chunk
            .pieces()
            .find(|(surface, ..)| *surface == Surface::PaleBrick)
            .expect("bricks");
        let low = brick
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        assert!(low < -0.3, "{low}");
    }
}
