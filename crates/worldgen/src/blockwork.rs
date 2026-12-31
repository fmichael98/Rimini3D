//! An arch that lost the wall around it (`rimini_domain::blockwork`): its
//! blocks one by one, each a worn stone with round edges and a shade of its
//! own, and the mortar between them, a hand behind their faces.
//!
//! Each face is built in a frame of its own, seen from in front: `x` to the
//! right, `y` up, and the wall at `z = -depth / 2` looking towards `-z`.
//! The blocks of a face go in as far as the middle of the wall, where they
//! meet those of the other.

mod slabs;

use glam::{Vec2, Vec3};
use rimini_domain::blockwork::{Block, Blockwork, Guard};
use rimini_domain::city::Arch;
use rimini_domain::rng::DetRng;

use crate::mesh::{Chunk, MeshBuffer, Surface, Tint};
use crate::monuments::{Frame, facing};
use crate::plan::{Region, grown, intersection, triangles, union};

/// The sandstone of the hills behind Rimini in the weather, for a block of
/// average shade: read on photographs of the gate under a grey sky and
/// tuned on pictures of the model until the two agree.
const SAND: Tint = [0.62, 0.5, 0.335, 1.0];
/// The mortar of the last rebuilding, coloured like the stone, a little
/// warmer and never crusted.
const MORTAR: Tint = [0.5, 0.39, 0.25, 1.0];
/// The inside of the arch and the jambs, against the average block: no rain
/// washes them, no crust darkens them.
const SHELTERED: f32 = 0.92;

/// Where the points of a worn face are, from one edge to the other: close
/// to the edges, where it is round.
const NODES: [f32; 5] = [0.0, 0.13, 0.5, 0.87, 1.0];
/// How far the rim of a block is behind its face, and how far inside its
/// outline.
const RIM: (f32, f32) = (0.04, 0.024);
/// How much the weather took away from a face, at most.
const WORN: f32 = 0.028;
/// The same for a block with a crust: closer together, for its frayed edge
/// to be seen.
const FINE: [f32; 9] = [0.0, 0.1, 0.22, 0.36, 0.5, 0.64, 0.78, 0.9, 1.0];
/// A block has a black crust where its shade is lower than this, and what
/// is left of the light there.
const CRUST: (f32, f32) = (0.6, 0.4);
/// How light the stone beside a crust is, at least.
const BESIDE_IT: f32 = 0.66;
/// How frayed the edge of a crust is: how much, in shades, the dice move it.
const FRAYED: f32 = 0.55;
/// How far a block under the crust strays from the shade somebody read.
const WAVERS: f32 = 0.05;
/// How far behind the faces and inside the edges the mortar is.
const JOINT: f32 = 0.045;
/// Half as wide as the widest gap between two blocks that is full of
/// mortar: a wider one is a place where a stone is missing.
const GAP: f32 = 0.1;
/// How far behind the backs of the blocks their mortar is, in metres.
const BEHIND: f32 = 0.006;
/// Farther from the middle of a gate than any of its stones.
const FAR: f32 = 60.0;
/// How far beyond an edge one looks for the next block.
const NEXT: f32 = 0.09;
/// Under this height a corner is one that stands on the ground.
const ON_THE_GROUND: f32 = 0.03;
/// How long the stones are through the wall, about.
const THROUGH: f32 = 0.55;

/// How one side of a block ends.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Edge {
    /// Against another block, or on the ground.
    Joined,
    /// In the open air.
    Open,
    /// On the opening of the arch.
    Sheltered,
}

/// A block about to be drawn: its outline seen from in front, where its
/// face is and how far it goes in.
struct Stone<'a> {
    frame: &'a Frame,
    block: Block,
    edges: [Edge; 4],
    /// The face, along the frame's `z`, and how thick the block is.
    front: f32,
    deep: f32,
    /// Where its piece of the texture begins.
    offset: Vec2,
}

/// A colour a number of times as light, and as warm.
fn toned(tint: Tint, tone: f32, warm: f32) -> Tint {
    let (red, blue) = (warm.sqrt(), 1.0 / warm.sqrt());
    [
        (tint[0] * tone * red).min(1.0),
        (tint[1] * tone).min(1.0),
        (tint[2] * tone * blue).min(1.0),
        tint[3],
    ]
}

/// A grid of points with their colours, as one smooth face: seen from the
/// side `out` points to, its texture running along the first direction of
/// the grid.
fn sheet<const N: usize>(
    mesh: &mut MeshBuffer,
    points: &[[(Vec3, Tint); N]],
    out: Vec3,
    offset: Vec2,
) {
    let tile = Surface::Sandstone.tile_metres();
    let (rows, last) = (points.len(), points.len().saturating_sub(1));
    let Some((first, end)) = points.first().zip(points.last()) else {
        return;
    };
    let far = N - 1;
    let along = (first[far].0 - first[0].0).normalize_or(Vec3::X);
    let down = -(end[0].0 - first[0].0);
    let down = (down - along * down.dot(along)).normalize_or(-Vec3::Y);
    let origin = first[0].0;
    let mut indices = Vec::with_capacity(rows * N);
    for (row, line) in points.iter().enumerate() {
        for (column, &(point, tint)) in line.iter().enumerate() {
            let across = line[(column + 1).min(far)].0 - line[column.saturating_sub(1)].0;
            let up =
                points[(row + 1).min(last)][column].0 - points[row.saturating_sub(1)][column].0;
            let mut normal = across.cross(up).normalize_or(out);
            if normal.dot(out) < 0.0 {
                normal = -normal;
            }
            let from = point - origin;
            let uv = Vec2::new(from.dot(along), from.dot(down)) / tile + offset;
            indices.push(mesh.vertex_along(point, (normal, along), uv, tint));
        }
    }
    let forward = {
        let (a, b, c) = (first[0].0, first[far].0, end[far].0);
        (b - a).cross(c - a).dot(out) >= 0.0
    };
    for row in 0..last {
        for column in 0..far {
            let at = |r: usize, c: usize| indices[r * N + c];
            let [a, b, c, d] = [
                at(row, column),
                at(row, column + 1),
                at(row + 1, column + 1),
                at(row + 1, column),
            ];
            if forward {
                mesh.face(a, b, c);
                mesh.face(a, c, d);
            } else {
                mesh.face(a, c, b);
                mesh.face(a, d, c);
            }
        }
    }
}

impl Stone<'_> {
    fn at(&self, plan: Vec2, depth: f32) -> Vec3 {
        self.frame.at(plan.x, plan.y, self.front + depth)
    }

    /// A corner drawn in towards the middle: where the round edges meet.
    fn inset(&self, corner: usize) -> Vec2 {
        let corner = self.block.corners[corner % 4];
        let worn = corner + (self.block.middle() - corner).normalize_or_zero() * (RIM.1 * 1.4);
        // The rim that stands on the ground is not worn away from it: lifted
        // by that hair, the first course would hang over the paving.
        if corner.y < ON_THE_GROUND {
            Vec2::new(worn.x, 0.0)
        } else {
            worn
        }
    }

    /// The point of the rim between two corners.
    fn rim(&self, edge: usize, along: f32) -> Vec2 {
        self.inset(edge).lerp(self.inset(edge + 1), along)
    }

    /// The face, finer where a crust has an edge to show.
    fn face(&self, rng: &mut DetRng, mesh: &mut MeshBuffer) {
        if self
            .block
            .tones
            .iter()
            .any(|tone| *tone < CRUST.0 + FRAYED * 0.3)
        {
            self.faced(&FINE, rng, mesh);
        } else {
            self.faced(&NODES, rng, mesh);
        }
    }

    /// The face: flat in the middle, round at its rim, worn here and there.
    fn faced<const N: usize>(&self, nodes: &[f32; N], rng: &mut DetRng, mesh: &mut MeshBuffer) {
        let Block { tones, warm, .. } = self.block;
        let mix =
            |p: Vec2, q: Vec2, r: Vec2, s: Vec2, x: f32, y: f32| p.lerp(q, x).lerp(s.lerp(r, x), y);
        let [ia, ib, ic, id] = [0, 1, 2, 3].map(|corner| self.inset(corner));
        // A crust has a shape of its own on every block.
        let shape: [[f32; 4]; 4] = [(); 4].map(|()| [(); 4].map(|()| rng.unit()));
        let frayed = |x: f32, y: f32| {
            let (x, y) = (x.clamp(0.0, 0.999) * 3.0, y.clamp(0.0, 0.999) * 3.0);
            let (column, row) = (x as usize, y as usize);
            let (across, up) = (x.fract(), y.fract());
            let low = shape[row][column] + (shape[row][column + 1] - shape[row][column]) * across;
            let high = shape[row + 1][column]
                + (shape[row + 1][column + 1] - shape[row + 1][column]) * across;
            low + (high - low) * up
        };
        let rows: Vec<[(Vec3, Tint); N]> = nodes
            .iter()
            .map(|&y| {
                nodes.map(|x| {
                    let border = x <= 0.0 || x >= 1.0 || y <= 0.0 || y >= 1.0;
                    // Always within the rim: measured from the corners of
                    // the block, on a small one the first point of the face
                    // would lie beyond it, and the edge fold over.
                    let plan = mix(ia, ib, ic, id, x, y);
                    let depth = if border {
                        RIM.0
                    } else {
                        // Less beside the rim, which goes down by itself.
                        let near = x.min(1.0 - x).min(y).min(1.0 - y);
                        rng.unit() * WORN * (near * 4.0).min(1.0)
                    };
                    let low = tones[0] + (tones[1] - tones[0]) * x;
                    let high = tones[3] + (tones[2] - tones[3]) * x;
                    let tone = low + (high - low) * y;
                    // Dark for its black crust, which has an edge: the
                    // stone beside it is as clean as that of the others.
                    let edge = CRUST.0 + (frayed(x, y) - 0.5) * FRAYED;
                    let black = ((edge - tone) / 0.16 + 0.5).clamp(0.0, 1.0);
                    let clean = tone.max(BESIDE_IT) * rng.range(1.0 - WAVERS, 1.0 + WAVERS);
                    let tone = clean + (CRUST.1.min(tone) - clean) * black;
                    let warm = warm + (1.0 - warm) * black;
                    (self.at(plan, depth), toned(SAND, tone, warm))
                })
            })
            .collect();
        sheet(mesh, &rows, -self.frame.z, self.offset);
    }

    /// The side of a block in the open, as deep as the block goes, stone
    /// after stone.
    fn side(&self, edge: usize, rng: &mut DetRng, mesh: &mut MeshBuffer) {
        let (from, to) = (self.block.corners[edge], self.block.corners[(edge + 1) % 4]);
        let ahead = to - from;
        let out = Vec2::new(ahead.y, -ahead.x).normalize_or_zero();
        let outwards = self.frame.x * out.x + Vec3::Y * out.y;
        let tones = &self.block.tones;
        let tone = |along: f32| match self.edges[edge] {
            Edge::Sheltered => SHELTERED,
            Edge::Open | Edge::Joined => {
                tones[edge] + (tones[(edge + 1) % 4] - tones[edge]) * along
            }
        };
        let pieces = ((self.deep / THROUGH).round() as u8).max(1);
        let mut begins = RIM.0;
        for piece in 1..=pieces {
            let share = f32::from(piece) / f32::from(pieces);
            let ends = if piece == pieces {
                self.deep
            } else {
                self.deep * share + rng.range(-0.08, 0.08)
            };
            // No two stones in a row of the same shade.
            let light = if piece == 1 {
                1.0
            } else {
                rng.range(0.86, 1.1)
            };
            let round = (ends - begins) * 0.14;
            let depths = [begins, begins + round, ends - round, ends];
            let rows: Vec<[(Vec3, Tint); 5]> = depths
                .iter()
                .enumerate()
                .map(|(row, &depth)| {
                    NODES.map(|along| {
                        let end = along <= 0.0 || along >= 1.0;
                        let plan = if row == 0 || row == 3 || end {
                            self.rim(edge, along)
                        } else {
                            self.rim(edge, along) + out * (RIM.1 - rng.unit() * WORN * 0.7)
                        };
                        let tint = toned(SAND, tone(along) * light, self.block.warm);
                        (self.at(plan, depth), tint)
                    })
                })
                .collect();
            let offset = self.offset + Vec2::new(rng.unit(), rng.unit());
            sheet(mesh, &rows, outwards, offset);
            begins = ends;
        }
    }

    /// The side of a block against another: nobody sees it but through a
    /// gap.
    fn hidden(&self, edge: usize, mesh: &mut MeshBuffer) {
        let (from, to) = (self.rim(edge, 0.0), self.rim(edge, 1.0));
        let ahead = to - from;
        let outwards = self.frame.x * ahead.y - Vec3::Y * ahead.x;
        let corners = [
            self.at(from, RIM.0),
            self.at(to, RIM.0),
            self.at(to, self.deep),
            self.at(from, self.deep),
        ];
        let tint = toned(SAND, 0.7, self.block.warm);
        self.flat(corners, outwards, tint, mesh);
    }

    fn flat(&self, corners: [Vec3; 4], out: Vec3, tint: Tint, mesh: &mut MeshBuffer) {
        let along = (corners[1] - corners[0]).normalize_or(self.frame.x);
        let tile = Surface::Sandstone.tile_metres();
        for third in [[0, 1, 2], [0, 2, 3]] {
            facing(mesh, third.map(|at| corners[at]), out, along, tile, tint);
        }
    }

    /// The whole stone.
    fn draw(&self, rng: &mut DetRng, mesh: &mut MeshBuffer) {
        self.face(rng, mesh);
        for (edge, end) in self.edges.iter().enumerate() {
            match end {
                Edge::Joined => self.hidden(edge, mesh),
                Edge::Open | Edge::Sheltered => self.side(edge, rng, mesh),
            }
        }
        if self.edges.iter().any(|edge| *edge != Edge::Joined) {
            // Where the block of the other face is smaller, or the arch of
            // the other face higher, its back shows.
            let back = [0, 1, 2, 3].map(|corner| self.at(self.inset(corner), self.deep));
            let tint = toned(SAND, 0.8, self.block.warm);
            self.flat(back, self.frame.z, tint, mesh);
        }
    }
}

/// The heart of the wall behind one face: the blocks and every gap between
/// them, however wide the weather made it, a hand behind the face and a hand
/// inside the edges of the arch. Without it one would see the sky between
/// two stones.
fn heart(frame: &Frame, face: &[Block], deep: f32, mesh: &mut MeshBuffer) {
    // What stands on the ground goes on under it: there the mortar does not
    // stop a hand short.
    let sunk = |corner: Vec2| {
        if corner.y < ON_THE_GROUND {
            [corner.x, -1.0]
        } else {
            corner.to_array()
        }
    };
    let blocks: Vec<Region> = face
        .iter()
        .map(|block| vec![block.corners.map(sunk).to_vec()])
        .collect();
    let closed = grown(&grown(&union(&blocks), GAP), -GAP - JOINT);
    let ground = vec![vec![[-FAR, 0.0], [FAR, 0.0], [FAR, FAR], [-FAR, FAR]]];
    let heart = intersection(&closed, &[ground]);
    let tile = Surface::Sandstone.tile_metres();
    let front = JOINT - deep;
    let (points, indices) = triangles(&heart);
    for corners in indices.as_chunks::<3>().0 {
        let [Some(a), Some(b), Some(c)] = corners.map(|at| points.get(at as usize).copied()) else {
            continue;
        };
        let corners = [a, b, c].map(|at| frame.at(at.x, at.y, front));
        facing(mesh, corners, -frame.z, frame.x, tile, MORTAR);
        // And where the two halves meet: the arch of one face is higher
        // than the other's here and there, and one sees into this half.
        let corners = [a, b, c].map(|at| frame.at(at.x, at.y, -BEHIND));
        facing(mesh, corners, frame.z, frame.x, tile, MORTAR);
    }
    // Its edges, seen between two stones from the side: the outside of a
    // region is on the right of whoever walks along its rings.
    for ring in heart.iter().flatten() {
        for (at, from) in ring.iter().enumerate() {
            let (from, to) = (Vec2::from(*from), Vec2::from(ring[(at + 1) % ring.len()]));
            if from.y < ON_THE_GROUND && to.y < ON_THE_GROUND {
                continue;
            }
            let ahead = (to - from).normalize_or_zero();
            let out = frame.x * ahead.y - Vec3::Y * ahead.x;
            let along = frame.x * ahead.x + Vec3::Y * ahead.y;
            let side = [(from, front), (to, front), (to, 0.0), (from, 0.0)]
                .map(|(plan, z)| frame.at(plan.x, plan.y, z));
            for third in [[0, 1, 2], [0, 2, 3]] {
                facing(mesh, third.map(|at| side[at]), out, along, tile, MORTAR);
            }
        }
    }
}

/// How the sides of each block of a face end: whether the next block is
/// there, the ground, the opening or the open air.
fn edges_of(face: &[Block], at: usize, blocks: &Blockwork) -> [Edge; 4] {
    let block = &face[at];
    [0, 1, 2, 3].map(|side| {
        let (from, to) = (block.corners[side], block.corners[(side + 1) % 4]);
        if from.y < ON_THE_GROUND && to.y < ON_THE_GROUND {
            return Edge::Joined;
        }
        if blocks.faces_the_opening((from, to)) {
            return Edge::Sheltered;
        }
        let ahead = (to - from).normalize_or_zero();
        let out = Vec2::new(ahead.y, -ahead.x) * NEXT;
        let alone = [0.2, 0.5, 0.8]
            .into_iter()
            .filter(|&along| {
                let beyond = from.lerp(to, along) + out;
                !face.iter().any(|other| other.covers(beyond))
            })
            .count();
        if alone >= 2 { Edge::Open } else { Edge::Joined }
    })
}

/// The same block seen from the other side of the wall.
fn mirrored(block: &Block) -> Block {
    let [a, b, c, d] = block.corners.map(|corner| Vec2::new(-corner.x, corner.y));
    let [ta, tb, tc, td] = block.tones;
    Block {
        corners: [b, a, d, c],
        tones: [tb, ta, td, tc],
        warm: block.warm,
    }
}

/// A rough stone on the ground at the foot of a pier.
fn guard(frame: &Frame, guard: &Guard, rng: &mut DetRng, mesh: &mut MeshBuffer) {
    let ((left, right), high) = (guard.across, guard.height);
    let lean = (right - left) * 0.12;
    let stone = Stone {
        frame,
        block: Block {
            corners: [
                Vec2::new(left, 0.0),
                Vec2::new(right, 0.0),
                Vec2::new(right - lean, high * 0.94),
                Vec2::new(left + lean, high),
            ],
            tones: [0.8, 0.75, 0.7, 0.85],
            warm: 0.95,
        },
        edges: [Edge::Joined, Edge::Open, Edge::Open, Edge::Open],
        front: -guard.out.1,
        deep: guard.out.1 - guard.out.0,
        offset: Vec2::new(rng.unit(), rng.unit()),
    };
    stone.draw(rng, mesh);
}

/// Builds an arch block by block, on level ground around the middle of its
/// opening.
pub(crate) fn gate(arch: &Arch, blocks: &Blockwork, chunk: &mut Chunk) {
    let outside = Frame::new(arch.centre(), arch.across());
    let inside = Frame::new(arch.centre(), -arch.across());
    let deep = arch.depth() * 0.5;
    let inner: Vec<Block> = blocks.inner().iter().map(mirrored).collect();
    let mut rng = DetRng::new(arch.id().0);
    let mesh = chunk.surface(Surface::Sandstone);
    for (frame, face) in [(&outside, blocks.outer()), (&inside, &inner)] {
        for (at, block) in face.iter().enumerate() {
            let stone = Stone {
                frame,
                block: *block,
                edges: edges_of(face, at, blocks),
                front: -deep,
                deep,
                offset: Vec2::new(rng.unit(), rng.unit()),
            };
            stone.draw(&mut rng, mesh);
        }
        heart(frame, face, deep, mesh);
    }
    for stone in blocks.guards() {
        guard(&outside, stone, &mut rng, mesh);
    }
}

/// The slabs of the street that goes through the gate, each on the ground
/// under its middle.
pub(crate) fn street(
    arch: &Arch,
    blocks: &Blockwork,
    ground: &dyn Fn(Vec2) -> f32,
    chunk: &mut Chunk,
) {
    let outside = Frame::new(arch.centre(), arch.across());
    let level = |at: Vec2| ground(Blockwork::place(arch, at));
    slabs::street(&outside, blocks.slabs(), &level, arch.id().0, chunk);
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::ElementId;
    use rimini_domain::fixtures;

    use super::*;

    fn gate_at(centre: Vec2) -> Arch {
        Arch::new(
            ElementId(7),
            None,
            centre,
            Vec2::X,
            8.4,
            2.15,
            5.7,
            3.45,
            4.7,
        )
        .and_then(|arch| arch.of_blocks(&fixtures::bare_gate()))
        .expect("a gate that fits")
    }

    fn built(centre: Vec2) -> MeshBuffer {
        let arch = gate_at(centre);
        let mut chunk = Chunk::default();
        gate(&arch, arch.blocks().expect("blocks"), &mut chunk);
        let mut surfaces = chunk.surfaces();
        let (surface, mesh) = surfaces.next().expect("something");
        assert_eq!(
            (surface, surfaces.next().is_none()),
            (Surface::Sandstone, true)
        );
        mesh.clone()
    }

    #[test]
    fn a_bare_arch_is_its_blocks_and_one_walks_through_it() {
        let mesh = built(Vec2::ZERO);
        let point = |at: u32| Vec3::from_array(mesh.positions[at as usize]);
        for triangle in mesh.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|at| point(triangle[at]));
            let normal = (b - a).cross(c - a);
            // The surface is smooth: a sliver at a chipped edge leans away
            // from one of its corners, never from the three together.
            let stored: Vec3 = triangle
                .iter()
                .map(|at| Vec3::from_array(mesh.normals[*at as usize]))
                .sum();
            assert!(normal.length() < 1e-6 || normal.normalize().dot(stored) > 0.0);
        }
        // Nothing hangs in the opening, no higher than the arch.
        let blocks = || mesh.positions.iter().map(|p| Vec3::from_array(*p));
        let in_the_way = blocks().any(|p| {
            let up = (p.y - 2.975).max(0.0);
            Vec2::new(p.x, up).length() < 1.45 && p.y > 0.01
        });
        assert!(!in_the_way);
        // It is as wide, as thick and as high as it was told, and no part
        // of it is a plain wall: above the shoulders there is only the arch.
        let reach = |pick: fn(Vec3) -> f32| blocks().map(pick).fold(0.0, f32::max);
        assert!((reach(|p| p.x) - 4.2).abs() < 0.03, "{}", reach(|p| p.x));
        assert!((reach(|p| -p.x) - 3.5).abs() < 0.03);
        assert!((reach(|p| p.z.abs()) - 1.075).abs() < 0.03);
        assert!(!blocks().any(|p| p.x.abs() > 3.2 && p.y > 3.0));
        assert!(blocks().all(|p| p.y > -1e-3));
    }

    #[test]
    fn no_sky_is_seen_between_two_blocks_the_weather_drew_apart() {
        let mut spec = fixtures::bare_gate();
        let whole = spec.outer.clone();
        for block in spec.outer.iter_mut().chain(&mut spec.inner) {
            let middle = block.middle();
            for corner in &mut block.corners {
                if corner.y > ON_THE_GROUND {
                    *corner = middle + (*corner - middle) * 0.86;
                }
            }
        }
        let arch = gate_at(Vec2::ZERO).of_blocks(&spec).expect("a worn gate");
        let mut chunk = Chunk::default();
        gate(&arch, arch.blocks().expect("blocks"), &mut chunk);
        let (_, mesh) = chunk.surfaces().next().expect("something");
        // Through a point of the wall, straight from one face to the other.
        let shut = |at: Vec2| {
            mesh.indices.as_chunks::<3>().0.iter().any(|triangle| {
                let [a, b, c] = triangle.map(|index| {
                    let [x, y, _] = mesh.positions[index as usize];
                    Vec2::new(x, y)
                });
                let sides = [(a, b), (b, c), (c, a)].map(|(p, q)| (q - p).perp_dot(at - p));
                let turns = (b - a).perp_dot(c - a).abs() > 1e-6;
                turns
                    && (sides.iter().all(|side| *side >= 0.0)
                        || sides.iter().all(|side| *side <= 0.0))
            })
        };
        let mut gaps = 0;
        for (block, worn) in whole.iter().zip(&spec.outer) {
            for (from, to) in block.sides() {
                // Only between two blocks, away from the edges of the arch.
                let middle = from.midpoint(to);
                let out = (middle - block.middle()).normalize_or_zero() * 0.12;
                let between = [0.25, 0.5, 0.75].into_iter().all(|share| {
                    let beyond = from.lerp(to, share) + out;
                    whole.iter().any(|other| other.covers(beyond))
                });
                if between && middle.y > 0.1 && !worn.covers(middle) {
                    gaps += 1;
                    assert!(shut(middle), "the sky at {middle}");
                }
            }
        }
        assert!(gaps > 20, "{gaps}");
    }

    #[test]
    fn it_costs_less_than_a_palace_and_is_always_the_same() {
        let mesh = built(Vec2::new(30.0, 10.0));
        assert!(mesh.triangle_count() < 24_000, "{}", mesh.triangle_count());
        assert_eq!(mesh, built(Vec2::new(30.0, 10.0)));
    }

    #[test]
    fn the_stone_is_a_warm_sand_and_every_block_has_its_own_shade() {
        let mesh = built(Vec2::ZERO);
        // Yellow sandstone, never a grey and never a brick: clearly more
        // red than blue, and more green than halfway between them.
        for [red, green, blue, _] in &mesh.colours {
            assert!(red > green && green > blue && *red < 4.0 * blue);
            assert!(*green > (red + blue) * 0.5, "{red} {green} {blue}");
        }
        let light = |c: &Tint| c[1];
        let (low, high) = mesh
            .colours
            .iter()
            .fold((1.0_f32, 0.0_f32), |(low, high), c| {
                (low.min(light(c)), high.max(light(c)))
            });
        assert!(high > low * 1.6, "crusts and clean stone: {low} {high}");
        // A wall told from outside reads the other way round from inside.
        let block = fixtures::bare_gate().outer[2];
        let seen = mirrored(&block);
        assert!((seen.middle().x + block.middle().x).abs() < 1e-5);
        assert_eq!(mirrored(&seen).corners, block.corners);
    }
}
