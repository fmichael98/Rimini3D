//! Large slabs of limestone cut to a drawing, one by one: whatever their
//! outline, each has its own place on the picture of the stone, its own
//! shade, and an edge all round with its half of the joint
//! ([`rimini_materials::limestone`]).

use glam::Vec2;
use rimini_domain::rng::DetRng;
use rimini_materials::limestone::{EDGE, ROUGH, SIDE, WORN};

use super::slabs::cut_up;
use super::{MOTTLING, Skin, mottle};
use crate::mesh::{Surface, Tint, shade};
use crate::plan::{Region, area, intersection, union};

/// The cream of the limestone of piazza Tre Martiri, tinted until it came
/// out in the sun as on the photograph of it (200, 194, 183 of 255).
pub(super) const CREAM: Tint = [0.88, 0.86, 0.79, 1.0];
/// How much darker or lighter than the next a slab can be, and how much
/// warmer or colder (shares of 1).
const LOTS: (f32, f32) = (0.09, 0.022);
/// Every slab goes this far over its neighbours, in metres, or specks of
/// nothing would show between two sides that only touch.
const OVER: f32 = 0.001;
/// The first line of the picture is its darkest: half a point of it down,
/// in metres, or it would be mixed with the last.
const FIRST_LINE: f32 = 0.002;
/// Less ground than this, in square metres, is not ground somebody took.
const HARDLY: f32 = 0.01;
/// Two corners nearer than this, in metres, are one.
const SAME: f32 = 0.002;

/// A slab to lay.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Block {
    /// Its outline, counter-clockwise, from joint to joint.
    pub outline: Vec<Vec2>,
    /// Unit direction of its bed: it lies along it or across.
    pub grain: Vec2,
    /// Whether feet have polished it.
    pub worn: bool,
}

impl Block {
    /// What it covers.
    pub(super) fn region(&self) -> Region {
        vec![self.outline.iter().map(Vec2::to_array).collect()]
    }

    /// Its outline moved inwards by a distance, corner by corner.
    fn inset(&self, by: f32) -> Vec<Vec2> {
        let count = self.outline.len();
        let side = |from: usize, to: usize| {
            (self.outline[to % count] - self.outline[from % count]).normalize_or_zero()
        };
        (0..count)
            .map(|at| {
                // Inwards is to the left of both sides that meet here.
                let (before, after) = (side(at + count - 1, at).perp(), side(at, at + 1).perp());
                let meet = (before + after) / (1.0 + before.dot(after)).max(0.2);
                self.outline[at] + meet * by
            })
            .collect()
    }
}

/// Lays some slabs that touch each other, cut where the ground is taken.
pub(super) fn lay(blocks: &[Block], (seed, tint): (u64, Tint), skin: &mut Skin) {
    let whole = union(&blocks.iter().map(Block::region).collect::<Vec<_>>());
    let free = skin.take(&whole);
    let taken = area(&whole) - area(&free) > HARDLY;
    for (index, block) in blocks.iter().enumerate() {
        let mut rng = DetRng::new(seed ^ ((index as u64 + 1) << 24) ^ 0x50_49_45_54);
        put(
            block,
            &mut rng,
            tint,
            taken.then_some(free.as_slice()),
            skin,
        );
    }
}

/// Puts one slab down: its edge side by side, then its face.
fn put(block: &Block, rng: &mut DetRng, tint: Tint, free: Option<&[Region]>, skin: &mut Skin) {
    let block = &Block {
        outline: distinct(&block.outline),
        ..*block
    };
    let (outer, inner) = (block.inset(-OVER), block.inset(EDGE));
    let own = 1.0 + LOTS.0 * (rng.unit() + rng.unit() - 1.0);
    let warm = LOTS.1 * (2.0 * rng.unit() - 1.0);
    let [red, green, blue, opacity] = tint;
    let own = [
        red * own * (1.0 + warm),
        green * own,
        blue * own * (1.0 - 1.5 * warm),
        opacity,
    ];
    let tint =
        |at: Vec2| shade(own, 1.0 - 0.6 * MOTTLING * mottle(at)).map(|channel| channel.min(1.0));
    let cut = |pieces: Vec<[Vec2; 3]>| match free {
        None => pieces,
        Some(free) => pieces
            .into_iter()
            .flat_map(|corners| {
                let piece: Region = vec![corners.map(|corner| corner.to_array()).to_vec()];
                cut_up(&intersection(&[piece], free))
            })
            .collect(),
    };
    let count = block.outline.len();
    for index in 0..count {
        let next = (index + 1) % count;
        let from = block.outline[index];
        let along = (block.outline[next] - from).normalize_or_zero();
        let start = rng.unit() * SIDE;
        // On the picture the face is below the joint: right of the way back.
        let uv = |at: Vec2| {
            let off = at - from;
            Vec2::new(
                start - off.dot(along),
                (off.dot(along.perp())).max(0.0) + FIRST_LINE,
            ) / SIDE
        };
        let side = vec![
            [outer[index], outer[next], inner[next]],
            [outer[index], inner[next], inner[index]],
        ];
        skin.put_small(&cut(side), Surface::Limestone, &uv, &tint);
    }
    let place = Place::by_lot(block, rng);
    let face: Region = vec![inner.iter().map(Vec2::to_array).collect()];
    skin.put(
        &cut(cut_up(&union(&[face]))),
        Surface::Limestone,
        &|at| place.uv(at),
        &tint,
    );
}

/// An outline without the corners that are where the one before is.
fn distinct(outline: &[Vec2]) -> Vec<Vec2> {
    let mut kept: Vec<Vec2> = Vec::with_capacity(outline.len());
    for corner in outline {
        if kept.last().is_none_or(|last| last.distance(*corner) > SAME) {
            kept.push(*corner);
        }
    }
    while kept.len() > 3 && kept[0].distance(kept[kept.len() - 1]) <= SAME {
        kept.pop();
    }
    kept
}

/// Where on the picture a slab is cut out: a place of the plan and where it
/// is there, and which way the picture runs.
#[derive(Debug, Clone, Copy)]
struct Place {
    along: Vec2,
    start: Vec2,
}

impl Place {
    /// Any place where the whole slab fits, along its bed or across it,
    /// either way round.
    fn by_lot(block: &Block, rng: &mut DetRng) -> Self {
        let (from, to) = if block.worn { WORN } else { ROUGH };
        let mut along = block.grain;
        for _ in 0..rng.below(4) {
            along = along.perp();
        }
        // How far down the picture it reaches, lying this way.
        let span = |along: Vec2| {
            block.outline.iter().fold((f32::MAX, f32::MIN), |span, at| {
                let down = -at.dot(along.perp());
                (span.0.min(down), span.1.max(down))
            })
        };
        let (mut low, mut high) = span(along);
        if high - low > to - from {
            along = along.perp();
            (low, high) = span(along);
        }
        let spare = (to - from - (high - low)).max(0.0);
        Self {
            along,
            start: Vec2::new(rng.unit() * SIDE, from - low + rng.unit() * spare),
        }
    }

    fn uv(&self, at: Vec2) -> Vec2 {
        (self.start + Vec2::new(at.dot(self.along), -at.dot(self.along.perp()))) / SIDE
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::terrain::Terrain;

    use super::super::Taken;
    use super::*;
    use crate::mesh::World;

    fn slab(worn: bool) -> Block {
        Block {
            outline: [(1.0, 1.0), (2.2, 1.1), (2.0, 1.9), (1.4, 2.2), (0.9, 1.8)]
                .map(|(x, y)| Vec2::new(x, y))
                .to_vec(),
            grain: Vec2::new(0.6, 0.8),
            worn,
        }
    }

    /// The triangles some slabs become: the corners on the plan and on the
    /// picture, in metres.
    fn laid(blocks: &[Block], before: &[Region]) -> Vec<[(Vec2, Vec2); 3]> {
        let terrain = Terrain::flat();
        let mut world = World::default();
        let mut skin = Skin {
            taken: Taken::default(),
            world: &mut world,
            terrain: &terrain,
        };
        skin.take(before);
        lay(blocks, (3, CREAM), &mut skin);
        world
            .chunks()
            .flat_map(|(_, chunk)| chunk.surfaces())
            .flat_map(|(_, mesh)| {
                mesh.indices.as_chunks::<3>().0.iter().map(|corners| {
                    corners.map(|index| {
                        let [x, _, z] = mesh.positions[index as usize];
                        let picture = Vec2::from_array(mesh.uvs[index as usize]) * SIDE;
                        (Vec2::new(x, -z), picture)
                    })
                })
            })
            .collect()
    }

    fn covered(pieces: &[[(Vec2, Vec2); 3]]) -> f32 {
        pieces
            .iter()
            .map(|[a, b, c]| (b.0 - a.0).perp_dot(c.0 - a.0) * 0.5)
            .sum()
    }

    #[test]
    fn a_slab_has_its_joint_all_round_and_a_face_that_is_not_stretched() {
        for worn in [true, false] {
            let block = slab(worn);
            let pieces = laid(std::slice::from_ref(&block), &[]);
            let whole = area(&[block.region()]);
            assert!((covered(&pieces) - whole).abs() < 0.01, "{whole}");
            let (from, to) = if worn { WORN } else { ROUGH };
            for piece in &pieces {
                let [a, b, c] = *piece;
                for (one, other) in [(a, b), (b, c), (c, a)] {
                    let (ground, picture) = (one.0.distance(other.0), one.1.distance(other.1));
                    assert!((ground - picture).abs() < 0.004, "{ground} and {picture}");
                }
                // Seen from above, not from below.
                assert!((b.1 - a.1).perp_dot(c.1 - a.1) < 1e-6);
                let edge = piece.iter().all(|(_, on)| on.y < EDGE + 0.01);
                let face = piece.iter().all(|(_, on)| on.y > from && on.y < to);
                assert!(edge || face, "{piece:?}");
            }
            // The joint is where the outline is.
            let on_the_joint = pieces.iter().flatten().filter(|(_, on)| on.y < 0.004);
            for (at, _) in on_the_joint {
                let near = (0..block.outline.len()).any(|index| {
                    let (from, to) = (block.outline[index], block.outline[(index + 1) % 5]);
                    let along = (to - from).normalize();
                    (at - from).perp_dot(along).abs() < 0.003
                });
                assert!(near, "{at}");
            }
        }
    }

    #[test]
    fn a_slab_stops_where_the_ground_is_taken() {
        let block = slab(false);
        let square = vec![vec![[1.2, 1.3], [1.6, 1.3], [1.6, 1.7], [1.2, 1.7]]];
        let pieces = laid(std::slice::from_ref(&block), std::slice::from_ref(&square));
        let left = area(&[block.region()]) - area(&[square]);
        assert!((covered(&pieces) - left).abs() < 0.01, "{left}");
    }
}
