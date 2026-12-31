//! The Roman street under a gate that stands alone: a few great slabs, each
//! a stone of its own, with its outline, its slope and its shade, round
//! edges, a surface hollowed by the feet, and grass between one and the
//! next. No picture of a paving is cut to their shape: every slab has its
//! own piece of stone, turned its own way.

use glam::{Vec2, Vec3};
use rimini_domain::blockwork::Slab;
use rimini_domain::math::{TAU, sin_cos};
use rimini_domain::rng::DetRng;

use super::toned;
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint};
use crate::monuments::Frame;
use crate::plan::fine_triangles;
use crate::shrubs;

/// The grey stone of the slabs, for one of average shade.
const STONE: Tint = [0.5, 0.47, 0.41, 1.0];
/// How far the edge of a slab is round, inwards and down, in metres.
const ROUND: (f32, f32) = (0.045, 0.022);
/// How far it goes under the ground.
const UNDER: f32 = 0.12;
/// Its edge is broken every so many metres, by as much as this: always
/// outwards, for it carries whoever walks as far as its corners say.
const BROKEN: (f32, f32) = (0.16, 0.012);
/// How far apart the points of its top are, and how much it is hollowed.
const TOP: (f32, f32) = (0.16, 0.01);
/// How far from the edge the hollows are whole.
const FROM_THE_EDGE: f32 = 0.18;
/// How much darker the stone is down its sides, and at its edge.
const SIDE: f32 = 0.62;
const EDGE: f32 = 0.86;
/// Grass grows every so many metres of a joint, about; how tall it is.
const GRASS: (f32, f32, f32) = (0.22, 0.05, 0.13);
/// Two slabs nearer than this have a joint between them.
const JOINT: f32 = 0.14;

/// The way out of a ring, counter-clockwise, at each of its points.
fn outwards(ring: &[Vec2]) -> Vec<Vec2> {
    (0..ring.len())
        .map(|at| {
            let before = ring[(at + ring.len() - 1) % ring.len()];
            let after = ring[(at + 1) % ring.len()];
            let ahead = (after - before).normalize_or(Vec2::X);
            Vec2::new(ahead.y, -ahead.x)
        })
        .collect()
}

/// A place of a slab in the frame of the gate, whose `z` goes into town:
/// seen from above, what turns counter-clockwise there looks up.
fn laid_down(at: Vec2) -> Vec2 {
    Vec2::new(at.x, -at.y)
}

/// The outline of a slab in the frame of the gate, counter-clockwise, broken
/// in short pieces none of which is quite straight.
fn broken(slab: &Slab, rng: &mut DetRng) -> Vec<Vec2> {
    let mut corners: Vec<Vec2> = slab.outline.iter().copied().map(laid_down).collect();
    let turning: f32 = (0..corners.len())
        .map(|at| corners[at].perp_dot(corners[(at + 1) % corners.len()]))
        .sum();
    if turning < 0.0 {
        corners.reverse();
    }
    let mut ring = Vec::new();
    for (at, from) in corners.iter().enumerate() {
        let to = corners[(at + 1) % corners.len()];
        let aside = (to - *from).perp().normalize_or_zero();
        let pieces = (from.distance(to) / BROKEN.0).round().max(1.0) as u16;
        ring.push(*from);
        for piece in 1..pieces {
            let share = f32::from(piece) / f32::from(pieces);
            ring.push(from.lerp(to, share) - aside * rng.range(0.0, BROKEN.1));
        }
    }
    ring
}

/// The top of a slab: how high it is at each place.
struct Top<'a> {
    slab: &'a Slab,
    /// How high the ground is under its middle.
    level: f32,
    ring: Vec<Vec2>,
    middle: Vec2,
    size: f32,
    hollows: [[f32; 5]; 5],
}

impl Top<'_> {
    fn within(&self, at: Vec2) -> f32 {
        let sides = (0..self.ring.len())
            .map(|side| (self.ring[side], self.ring[(side + 1) % self.ring.len()]));
        sides
            .map(|(a, b)| {
                let along = b - a;
                let share = (at - a).dot(along) / along.length_squared().max(1e-9);
                at.distance(a + along * share.clamp(0.0, 1.0))
            })
            .fold(f32::INFINITY, f32::min)
    }

    /// What the feet took, from nothing at the edge to a finger.
    fn hollow(&self, at: Vec2) -> f32 {
        let place = (at - self.middle) / self.size * 4.0 + 2.0;
        let (x, y) = (place.x.clamp(0.0, 3.999), place.y.clamp(0.0, 3.999));
        let (column, row) = (x as usize, y as usize);
        let mix = |row: usize| {
            let [a, b] = [self.hollows[row][column], self.hollows[row][column + 1]];
            a + (b - a) * x.fract()
        };
        let deep = mix(row) + (mix(row + 1) - mix(row)) * y.fract();
        deep * TOP.1 * (self.within(at) / FROM_THE_EDGE).min(1.0)
    }

    fn height(&self, at: Vec2) -> f32 {
        self.level + self.slab.height + self.slab.tilt.dot(laid_down(at) - self.slab.middle())
            - self.hollow(at)
    }

    /// The way the stone looks there.
    fn normal(&self, frame: &Frame, at: Vec2) -> Vec3 {
        let near = 0.04;
        let slope = |way: Vec2| {
            (self.height(at + way * near) - self.height(at - way * near)) / (2.0 * near)
        };
        (Vec3::Y - frame.x * slope(Vec2::X) - frame.z * slope(Vec2::Y)).normalize_or(Vec3::Y)
    }
}

/// One slab: its top, its round edge, its sides down into the ground.
fn lay(
    frame: &Frame,
    (slab, level): (&Slab, f32),
    rng: &mut DetRng,
    mesh: &mut MeshBuffer,
) -> Vec<Vec2> {
    let outer = broken(slab, rng);
    let out = outwards(&outer);
    let inner: Vec<Vec2> = outer
        .iter()
        .zip(&out)
        .map(|(at, out)| *at - *out * ROUND.0)
        .collect();
    let middle = inner.iter().sum::<Vec2>() / inner.len() as f32;
    let far = inner
        .iter()
        .map(|at| at.distance(middle))
        .fold(0.1, f32::max);
    let top = Top {
        slab,
        level,
        ring: inner.clone(),
        middle,
        size: far * 2.0,
        hollows: [(); 5].map(|()| [(); 5].map(|()| rng.unit())),
    };
    let tile = Surface::Sandstone.tile_metres();
    let (sin, cos) = sin_cos(rng.range(0.0, TAU));
    let offset = Vec2::new(rng.unit(), rng.unit());
    // Every stone has its own piece of the picture, turned its own way.
    let uv = |at: Vec2| Vec2::new(at.x * cos - at.y * sin, at.x * sin + at.y * cos) / tile + offset;
    let place = |at: Vec2, up: f32| frame.at(at.x, up, at.y);
    let stone = |tone: f32| toned(STONE, slab.tone * tone, slab.warm);

    let ring: Vec<[f32; 2]> = inner.iter().map(Vec2::to_array).collect();
    let (points, indices) = fine_triangles(&[vec![ring]], TOP.0);
    let made: Vec<u32> = points
        .iter()
        .map(|&at| {
            let share = (top.within(at) / FROM_THE_EDGE).min(1.0);
            let tone = (EDGE + (1.0 - EDGE) * share) * rng.range(0.96, 1.04);
            mesh.vertex(
                place(at, top.height(at)),
                top.normal(frame, at),
                uv(at),
                stone(tone),
            )
        })
        .collect();
    for [a, b, c] in indices.as_chunks::<3>().0 {
        let corner = |at: &u32| made.get(*at as usize).copied();
        if let (Some(a), Some(b), Some(c)) = (corner(a), corner(b), corner(c)) {
            mesh.face(a, b, c);
        }
    }
    // Round the edge and down the side: three rings of points.
    let levels: Vec<[u32; 4]> = (0..outer.len())
        .map(|at| {
            let (rim, edge, way) = (inner[at], outer[at], out[at]);
            let side = frame.x * way.x + frame.z * way.y;
            let high = top.height(rim);
            let (turned, down) = ((Vec3::Y + side).normalize_or(Vec3::Y), high - ROUND.1);
            let deep = Vec2::new(0.0, (high - level + UNDER) / tile);
            [
                mesh.vertex(
                    place(rim, high),
                    top.normal(frame, rim),
                    uv(rim),
                    stone(EDGE),
                ),
                mesh.vertex(place(edge, down), turned, uv(edge), stone(EDGE * 0.92)),
                mesh.vertex(place(edge, down), side, uv(edge), stone(SIDE)),
                mesh.vertex(
                    place(edge, level - UNDER),
                    side,
                    uv(edge) + deep,
                    stone(SIDE * 0.8),
                ),
            ]
        })
        .collect();
    for (at, here) in levels.iter().enumerate() {
        let next = &levels[(at + 1) % levels.len()];
        for (up, down) in [(0, 1), (2, 3)] {
            mesh.face(here[down], next[down], next[up]);
            mesh.face(here[down], next[up], here[up]);
        }
    }
    outer
}

/// Builds the slabs of the street, and the grass between them.
pub(super) fn street(
    frame: &Frame,
    slabs: &[Slab],
    ground: &dyn Fn(Vec2) -> f32,
    seed: u64,
    chunk: &mut Chunk,
) {
    let mut rng = DetRng::new(seed ^ 0x42_41_53_4F_4C_49);
    let mut rings = Vec::with_capacity(slabs.len());
    for slab in slabs {
        let mesh = chunk.surface(Surface::Sandstone);
        rings.push(lay(frame, (slab, ground(slab.middle())), &mut rng, mesh));
    }
    for (at, ring) in rings.iter().enumerate() {
        for (side, from) in ring.iter().enumerate() {
            let to = ring[(side + 1) % ring.len()];
            let middle = from.midpoint(to);
            // Only where the next slab is near: there is a joint, and its
            // earth. Each joint is walked once from each side.
            let shut = rings.iter().enumerate().any(|(other, ring)| {
                other != at && ring.iter().any(|corner| corner.distance(middle) < JOINT)
            });
            if shut && rng.unit() < from.distance(to) / GRASS.0 * 0.5 {
                let up = ground(laid_down(middle)) + slabs[at].height * 0.4;
                let foot = frame.at(middle.x, up, middle.y);
                let seed = seed ^ u64::from(rng.next_u32());
                shrubs::in_a_joint(foot, rng.range(GRASS.1, GRASS.2), seed, chunk);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures;

    use super::*;

    fn laid(slabs: &[Slab]) -> Chunk {
        let mut chunk = Chunk::default();
        street(
            &Frame::new(Vec2::ZERO, Vec2::X),
            slabs,
            &|_| 2.0,
            7,
            &mut chunk,
        );
        chunk
    }

    /// The stone of a street, corner by corner of its triangles.
    fn stone(chunk: &Chunk) -> Vec<[Vec3; 3]> {
        let stones = chunk
            .surfaces()
            .filter(|(surface, _)| *surface == Surface::Sandstone);
        stones
            .flat_map(|(_, mesh)| {
                let faces = mesh.indices.as_chunks::<3>().0.iter();
                faces.map(|face| face.map(|index| Vec3::from(mesh.positions[index as usize])))
            })
            .collect()
    }

    #[test]
    fn a_slab_is_one_stone_as_high_as_it_was_read_and_all_its_faces_look_out() {
        let slab = fixtures::bare_gate().slabs.remove(0);
        let faces = stone(&laid(std::slice::from_ref(&slab)));
        let middle = Vec3::new(0.05, 2.0, 0.05);
        let mut top = 0.0;
        for [a, b, c] in &faces {
            let across = (*b - *a).cross(*c - *a);
            // Three points in a line look nowhere.
            if across.length() < 1e-4 {
                continue;
            }
            let seen = (*a + *b + *c) / 3.0;
            let level = across.normalize_or_zero().y > 0.9;
            assert!(level || across.dot(seen - middle) > 0.0, "{seen}");
            for corner in [a, b, c].into_iter().filter(|_| level) {
                // Within a finger of where it carries whoever walks on it.
                assert!((corner.y - 2.0 - slab.height).abs() < 0.045, "{corner}");
            }
            top += if level { across.y * 0.5 } else { 0.0 };
        }
        // The top is the outline but for its round edge.
        let whole = 1.79 * 1.7;
        assert!(top > whole * 0.75 && top < whole, "{top}");
    }

    #[test]
    fn grass_grows_between_two_slabs_and_not_around_one_alone() {
        let one = fixtures::bare_gate().slabs.remove(0);
        let grass = |slabs: &[Slab]| {
            let chunk = laid(slabs);
            let fronds = chunk.surfaces();
            fronds
                .filter(|(surface, _)| *surface == Surface::Fronds)
                .map(|(_, mesh)| mesh.positions.len())
                .sum::<usize>()
        };
        assert_eq!(grass(std::slice::from_ref(&one)), 0);
        let mut other = one.clone();
        for corner in &mut other.outline {
            corner.y += 1.75;
        }
        assert!(grass(&[one, other]) > 8);
    }
}
