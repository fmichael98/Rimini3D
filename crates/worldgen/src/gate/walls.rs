//! What is flat and wide in what is left of a gate: walls of brick whose
//! colour flows from one place read on the photographs to the next, their
//! broken edges, course by course; the core of a wall that lost its bricks;
//! the rings of blind arches; holes.

use glam::{Vec2, Vec3};
use rimini_domain::rng::DetRng;
use rimini_domain::ruin::{Make, Piece, Sample, Shade};
use rimini_domain::shape::distance_to_segment;

use super::stones::{Mason, Side, Skin, over};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::patina::noise::noise;
use crate::plan::{Region, difference, fine_triangles};

/// The corners of a wall of brick are this far apart at most, in metres: as
/// fine as its colour changes. Those of a core of rubble, as fine as its
/// lumps.
const BRICKS_APART: f32 = 1.1;
/// See [`BRICKS_APART`].
const LUMPS_APART: f32 = 0.27;
/// A course of bricks with its joint, in metres.
const COURSE: f32 = 0.071;
/// How far the bricks of a broken edge stick out one beyond the other.
const TOOTHED: f32 = 0.035;
/// How far in and out the lumps of a core go.
const LUMPS: f32 = 0.21;
/// How far from its end the core of a wall begins to turn round, and by how
/// much it falls back there.
const ROUND: (f32, f32) = (0.4, 0.26);
/// How near the place of a colour one has to be for it to count whole.
const NEAR: f32 = 0.9;
/// A front this much before the back has sides one sees.
const THIN: f32 = 0.06;
/// Under this height what looks down is on the ground.
const ON_THE_GROUND: f32 = 0.03;

/// The colours of a wall between the places where somebody read them.
pub(super) struct Colours<'a> {
    pub(super) samples: &'a [Sample],
    pub(super) seed: u64,
}

impl Colours<'_> {
    /// The colour at a place, as told from outside the town.
    pub(super) fn at(&self, place: Vec2) -> Shade {
        let mut all = Shade {
            tone: 1e-4,
            warm: 1e-4,
        };
        let mut weight = 1e-4;
        for sample in self.samples {
            let far = sample.at.distance_squared(place) / (NEAR * NEAR);
            let counts = 1.0 / (0.15 + far * far);
            all.tone += sample.shade.tone * counts;
            all.warm += sample.shade.warm * counts;
            weight += counts;
        }
        let uneven = noise(self.seed, Vec3::new(place.x, place.y, 0.0), 0.7) - 0.5;
        Shade {
            tone: all.tone / weight * (1.0 + 0.14 * uneven),
            warm: all.warm / weight,
        }
    }
}

/// A wall seen from one side: where it is, what is cut out of it.
pub(super) struct Facing<'a> {
    pub(super) side: &'a Side<'a>,
    /// Whether it is the side that looks into town: the pieces are told from
    /// outside, and here they read the other way round.
    pub(super) mirrored: bool,
    pub(super) holes: &'a [Region],
    pub(super) colours: &'a Colours<'a>,
}

/// A piece as a region.
pub(super) fn region(outline: &[Vec2]) -> Region {
    vec![outline.iter().map(Vec2::to_array).collect()]
}

/// An outline told from outside as it is seen from the other side.
pub(super) fn seen(outline: &[Vec2], mirrored: bool) -> Vec<Vec2> {
    if mirrored {
        let turned = outline.iter().rev();
        turned.map(|point| Vec2::new(-point.x, point.y)).collect()
    } else {
        outline.to_vec()
    }
}

/// The outline of a wall of brick that broke: its steep edges go in and out
/// with the courses, its tops waver.
pub(super) fn toothed(outline: &[Vec2], rng: &mut DetRng) -> Vec<Vec2> {
    let count = outline.len();
    let mut line = Vec::with_capacity(count * 6);
    for at in 0..count {
        let (here, after) = (outline[at], outline[(at + 1) % count]);
        let ahead = after - here;
        line.push(here);
        if here.y.max(after.y) < ON_THE_GROUND {
            continue;
        }
        let steep = ahead.y.abs() > ahead.x.abs();
        let inwards = Vec2::new(-ahead.y, ahead.x).normalize_or_zero();
        let pieces = if steep {
            (ahead.y.abs() / (COURSE * 3.0)).round()
        } else {
            (ahead.length() / 0.38).round()
        };
        for piece in 1..pieces.clamp(1.0, 200.0) as u16 {
            let share = f32::from(piece) / pieces;
            let by = if steep {
                // One course out, the next one in.
                let step = if piece % 2 == 0 { 1.0 } else { 0.25 };
                TOOTHED * step * rng.range(0.4, 1.2)
            } else {
                TOOTHED * rng.unit() * 0.8
            };
            line.push(here + ahead * share + inwards * by);
        }
    }
    line
}

/// How far the core of a wall comes out at a place.
fn lumps(seed: u64, place: Vec2) -> f32 {
    let at = Vec3::new(place.x, place.y, 3.0);
    let (large, small) = (noise(seed, at, 0.85), noise(seed ^ 0x51, at, 0.33));
    (large * 0.6 + small * 0.4 - 0.5) * LUMPS * 2.0
}

/// How far behind its front the core of a wall is at a place: a great lump,
/// round where it ends.
fn rounded(outline: &[Vec2], place: Vec2) -> f32 {
    let left = (1.0 - from_the_edge(outline, place) / ROUND.0).clamp(0.0, 1.0);
    left * left * ROUND.1
}

/// How far a place is from an outline.
pub(super) fn from_the_edge(outline: &[Vec2], place: Vec2) -> f32 {
    let next = outline.iter().cycle().skip(1);
    outline
        .iter()
        .zip(next)
        .map(|(a, b)| distance_to_segment(place, *a, *b))
        .fold(f32::INFINITY, f32::min)
}

/// A sheet over some regions at a depth that may change from place to place.
fn sheet(
    mesh: &mut MeshBuffer,
    facing: &Facing,
    regions: &[Region],
    apart: f32,
    (depth, tint): (&dyn Fn(Vec2) -> f32, &dyn Fn(Vec2) -> Tint),
    tile: f32,
) {
    let side = facing.side;
    let (points, indices) = fine_triangles(regions, apart);
    let hill = |point: Vec2| {
        let step = 0.08;
        let slope =
            |way: Vec2| (depth(point + way * step) - depth(point - way * step)) / step * 0.5;
        side.out() - side.way(Vec2::X) * slope(Vec2::X) - Vec3::Y * slope(Vec2::Y)
    };
    let made: Vec<u32> = points
        .iter()
        .map(|&point| {
            mesh.vertex_along(
                side.at(point, depth(point)),
                (hill(point), side.frame.x),
                Vec2::new(point.x, -point.y) / tile,
                tint(point),
            )
        })
        .collect();
    for third in indices.as_chunks::<3>().0 {
        let [a, b, c] = third.map(|at| made[at as usize]);
        mesh.face(a, b, c);
    }
}

/// The edges of a wall from its front to its back.
fn edges(
    mesh: &mut MeshBuffer,
    side: &Side,
    line: &[Vec2],
    (front, back): (&dyn Fn(Vec2) -> f32, &dyn Fn(Vec2) -> f32),
    skin: (&dyn Fn(Vec2) -> Tint, f32),
) {
    let count = line.len();
    let (tint, tile) = skin;
    for at in 0..count {
        let (a, b) = (line[at], line[(at + 1) % count]);
        let long = a.distance(b);
        if long < 1e-3 || a.y.max(b.y) < ON_THE_GROUND {
            continue;
        }
        let (fa, fb, ba, bb) = (front(a), front(b), back(a), back(b));
        let corners = [
            side.at(b, fb),
            side.at(a, fa),
            side.at(a, ba),
            side.at(b, bb),
        ];
        // On a steep edge the courses lie level; on a top, along it.
        let steep = (b.y - a.y).abs() > (b.x - a.x).abs();
        let uv = |point: Vec2, out: f32| {
            if steep {
                Vec2::new(out, -point.y) / tile
            } else {
                Vec2::new(point.x, out) / tile
            }
        };
        let uvs = [uv(b, fb), uv(a, fa), uv(a, ba), uv(b, bb)];
        mesh.quad(corners, uvs, tint(a.midpoint(b)));
    }
}

/// The colour of a piece of brick at a place told from the side one sees it.
fn bricks_at(facing: &Facing, piece: Shade, skin: Skin, point: Vec2) -> Tint {
    let told = Vec2::new(if facing.mirrored { -point.x } else { point.x }, point.y);
    skin.toned(over(facing.colours.at(told), piece))
}

/// A flat piece of a face: brick, or the mortar behind the stones.
pub(super) fn patch(mesh: &mut MeshBuffer, facing: &Facing, piece: &Piece, skin: Skin, seed: u64) {
    let mut rng = DetRng::new(seed);
    let (front, back) = piece.depth;
    let outline = seen(&piece.outline, facing.mirrored);
    let stands_out = front - back > THIN && matches!(piece.make, Make::Brick | Make::Core);
    let line = if stands_out {
        toothed(&outline, &mut rng)
    } else {
        outline
    };
    let regions = difference(&[region(&line)], facing.holes);
    let depth = |_: Vec2| front;
    if piece.make == Make::Mortar {
        let tint = |_: Vec2| skin.toned(piece.shade);
        sheet(mesh, facing, &regions, 40.0, (&depth, &tint), skin.tile);
        return;
    }
    let tint = |point: Vec2| bricks_at(facing, piece.shade, skin, point);
    sheet(
        mesh,
        facing,
        &regions,
        BRICKS_APART,
        (&depth, &tint),
        skin.tile,
    );
    if stands_out {
        let behind = |_: Vec2| back;
        let darker = |point: Vec2| {
            let [red, green, blue, all] = tint(point);
            [red * 0.88, green * 0.88, blue * 0.88, all]
        };
        edges(
            mesh,
            facing.side,
            &line,
            (&depth, &behind),
            (&darker, skin.tile),
        );
    }
}

/// A piece of a ring of bricks set on edge around an arch: of its four sides
/// the first and the third run around the arch, the others are joints.
pub(super) fn ring(mesh: &mut MeshBuffer, facing: &Facing, piece: &Piece, skin: Skin) {
    let [a, b, c, d] = seen(&piece.outline, facing.mirrored)[..] else {
        return;
    };
    let wide = f32::midpoint(a.distance(b), c.distance(d));
    let high = f32::midpoint(b.distance(c), a.distance(d));
    // The courses of the texture stand on the arch, whole ones: a joint of the
    // ring falls in a joint of theirs. Every piece begins at a course of its own.
    let run = (a.x * 1.7 / COURSE).round() * COURSE;
    let whole = (wide / COURSE).round().max(1.0) * COURSE;
    let uv = |along: f32, up: f32| Vec2::new(up + run, run + along / wide * whole) / skin.tile;
    let uvs = [uv(0.0, 0.0), uv(wide, 0.0), uv(wide, high), uv(0.0, high)];
    let tint = bricks_at(facing, piece.shade, skin, (a + b + c + d) / 4.0);
    let corners = [a, b, c, d].map(|point| facing.side.at(point, piece.depth.0));
    mesh.quad(corners, uvs, tint);
}

/// The inside of a hole: its sides and what one sees at its end.
pub(super) fn hole(mesh: &mut MeshBuffer, facing: &Facing, piece: &Piece, skin: Skin) {
    let line = seen(&piece.outline, facing.mirrored);
    let count = line.len();
    let (front, back) = piece.depth;
    let side = facing.side;
    let within = skin.toned(piece.shade);
    for at in 0..count {
        let (a, b) = (line[at], line[(at + 1) % count]);
        let corners = [
            side.at(a, front),
            side.at(b, front),
            side.at(b, back),
            side.at(a, back),
        ];
        let uv = |along: f32, out: f32| Vec2::new(along, out) / skin.tile;
        let long = a.distance(b);
        let uvs = [
            uv(0.0, front),
            uv(long, front),
            uv(long, back),
            uv(0.0, back),
        ];
        mesh.quad(corners, uvs, within);
    }
    let outline: Vec<(f32, f32)> = line.iter().map(|point| (point.x, point.y)).collect();
    let dark = shade(within, 0.6);
    for ear in crate::arcade::moulding::ears(&outline) {
        let corners = ear.map(|at| side.at(line[at], back));
        let uvs = ear.map(|at| Vec2::new(line[at].x, -line[at].y) / skin.tile);
        mesh.triangle(corners, uvs, dark);
    }
}

/// The skins of what stands beside a gate.
#[derive(Clone, Copy)]
pub(super) struct Skins {
    pub(super) stone: Skin,
    pub(super) brick: Skin,
    pub(super) rubble: Skin,
    pub(super) sandstone: Skin,
    pub(super) earth: Skin,
}

/// The meshes of a ruin, each of one surface.
#[derive(Default)]
pub(super) struct Heap {
    pub(super) stone: MeshBuffer,
    pub(super) brick: MeshBuffer,
    pub(super) core: MeshBuffer,
    pub(super) earth: MeshBuffer,
    pub(super) sandstone: MeshBuffer,
    pub(super) grass: MeshBuffer,
}

/// Something that stands by itself, seen from both sides: `out` is the side
/// that looks out of town, `inn` the other.
pub(super) fn mass(
    heap: &mut Heap,
    (out, inn): (&Facing, &Facing),
    deep: f32,
    piece: &Piece,
    (skins, seed): (&Skins, u64),
) {
    let mut rng = DetRng::new(seed);
    // What is behind the outer face by so much is before the inner one.
    let (front, back) = (piece.depth.0, -piece.depth.1 - deep * 2.0);
    match piece.make {
        Make::Brick | Make::Core | Make::Ring | Make::Hole | Make::Mortar => {
            let line = toothed(&piece.outline, &mut rng);
            let skin = skins.brick;
            let mesh = if piece.make == Make::Core {
                &mut heap.core
            } else {
                &mut heap.brick
            };
            for (facing, depth) in [(out, front), (inn, back)] {
                let whole = region(&seen(&line, facing.mirrored));
                let regions = difference(&[whole], facing.holes);
                let tint = |point: Vec2| bricks_at(facing, piece.shade, skin, point);
                let flat = |_: Vec2| depth;
                sheet(
                    mesh,
                    facing,
                    &regions,
                    BRICKS_APART,
                    (&flat, &tint),
                    skin.tile,
                );
            }
            let tint = |point: Vec2| {
                let [red, green, blue, all] = bricks_at(out, piece.shade, skin, point);
                [red * 0.86, green * 0.86, blue * 0.86, all]
            };
            let ends = (|_: Vec2| front, |_: Vec2| piece.depth.1);
            edges(
                mesh,
                out.side,
                &line,
                (&ends.0, &ends.1),
                (&tint, skin.tile),
            );
        }
        Make::Rubble => {
            let mut line = toothed(&piece.outline, &mut rng);
            for point in line.iter_mut().filter(|point| point.y > ON_THE_GROUND) {
                *point += Vec2::new(rng.range(-0.05, 0.05), rng.range(-0.05, 0.05));
            }
            let skin = skins.rubble;
            let tint = |point: Vec2| {
                let place = Vec3::new(point.x, point.y, 7.0);
                let shade = Shade {
                    tone: 0.72 + 0.56 * noise(seed, place, 0.45),
                    warm: 0.9 + 0.25 * noise(seed ^ 0x77, place, 0.6),
                };
                skin.toned(over(piece.shade, shade))
            };
            // The same lumps on the face and on the edge that meets it.
            for (facing, depth, salt) in [(out, front, 1), (inn, back, 2)] {
                let whole = region(&seen(&line, facing.mirrored));
                let told = |point: Vec2| {
                    Vec2::new(if facing.mirrored { -point.x } else { point.x }, point.y)
                };
                let height = |point: Vec2| {
                    let told = told(point);
                    depth + lumps(seed ^ salt, told) - rounded(&line, told)
                };
                let colour = |point: Vec2| tint(told(point));
                sheet(
                    &mut heap.core,
                    facing,
                    &[whole],
                    LUMPS_APART,
                    (&height, &colour),
                    skin.tile,
                );
            }
            let near = |point: Vec2| front + lumps(seed ^ 1, point) - rounded(&line, point);
            let far = |point: Vec2| piece.depth.1 - lumps(seed ^ 2, point) + rounded(&line, point);
            edges(
                &mut heap.core,
                out.side,
                &line,
                (&near, &far),
                (&tint, skin.tile),
            );
        }
        Make::Turf => turf(heap, out.side, piece, skins.earth, &mut rng),
        Make::Stone | Make::Broken | Make::Sandstone => {
            let (mesh, skin) = if piece.make == Make::Sandstone {
                (&mut heap.sandstone, skins.sandstone)
            } else {
                (&mut heap.stone, skins.stone)
            };
            let mut mason = Mason { mesh, rng };
            mason.lay(out.side, piece, skin);
            // Its back, a hand short of its sides: nobody walks around it
            // without seeing one.
            let behind = Piece {
                make: Make::Stone,
                outline: seen(&piece.outline, true),
                depth: (back, back - 0.02),
                shade: piece.shade,
            };
            mason.lay(inn.side, &behind, skin);
        }
    }
}

/// Earth with grass on it, held up in front by whatever is there: its top
/// is a lawn that slopes down a little towards who looks at it.
fn turf(heap: &mut Heap, side: &Side, piece: &Piece, skin: Skin, rng: &mut DetRng) {
    let (front, back) = piece.depth;
    let line = &piece.outline;
    let count = line.len();
    let lawn = Surface::Grass.tile_metres();
    // Where it ends in front it is lower, by so much.
    let falls = 0.12;
    for at in 0..count {
        let (a, b) = (line[at], line[(at + 1) % count]);
        if a.y.max(b.y) < ON_THE_GROUND {
            continue;
        }
        let low = Vec2::new(0.0, falls);
        let corners = [
            side.at(b - low, front),
            side.at(a - low, front),
            side.at(a, back),
            side.at(b, back),
        ];
        let uv = |point: Vec2, out: f32, tile: f32| Vec2::new(point.x, out) / tile;
        let top = (b.x - a.x).abs() > (b.y - a.y).abs();
        let (mesh, tile, tint) = if top {
            let light = rng.range(0.92, 1.0);
            (&mut heap.grass, lawn, [light, light, light * 0.94, 1.0])
        } else {
            (&mut heap.earth, skin.tile, skin.tint)
        };
        let uvs = [
            uv(b, front, tile),
            uv(a, front, tile),
            uv(a, back, tile),
            uv(b, back, tile),
        ];
        mesh.quad(corners, uvs, tint);
        // What holds it up, from its edge to the ground.
        if top {
            let foot = |point: Vec2| side.at(Vec2::new(point.x, -0.3), front);
            let (left, right) = if a.x < b.x { (a, b) } else { (b, a) };
            let corners = [
                foot(left),
                foot(right),
                side.at(right - low, front),
                side.at(left - low, front),
            ];
            let uvs = [
                Vec2::new(left.x, 0.3),
                Vec2::new(right.x, 0.3),
                Vec2::new(right.x, -right.y),
                Vec2::new(left.x, -left.y),
            ];
            let uvs = uvs.map(|uv| uv / skin.tile);
            heap.earth.quad(corners, uvs, skin.tint);
        }
    }
}

/// The size of the texture of each surface a ruin is made of.
pub(super) fn tile(surface: Surface) -> f32 {
    surface.tile_metres()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monuments::Frame;

    #[test]
    fn a_colour_flows_from_one_place_to_the_next() {
        let samples = [(0.0, 0.6), (6.0, 1.2)].map(|(x, tone)| Sample {
            at: Vec2::new(x, 2.0),
            shade: Shade { tone, warm: 1.0 },
        });
        let colours = Colours {
            samples: &samples,
            seed: 5,
        };
        let tone = |x: f32| colours.at(Vec2::new(x, 2.0)).tone;
        assert!((tone(0.0) - 0.6).abs() < 0.08 && (tone(6.0) - 1.2).abs() < 0.12);
        assert!(tone(0.0) < tone(3.0) && tone(3.0) < tone(6.0));
        // Where nobody read anything a wall is as it is painted.
        let none = Colours {
            samples: &[],
            seed: 5,
        };
        assert!((none.at(Vec2::ONE).tone - 1.0).abs() < 0.08);
    }

    #[test]
    fn a_broken_edge_goes_in_and_out_with_the_courses_and_never_beyond() {
        let outline =
            [(0.0, 0.0), (2.0, 0.0), (2.0, 3.0), (0.0, 3.0)].map(|(x, y)| Vec2::new(x, y));
        let line = toothed(&outline, &mut DetRng::new(4));
        assert!(line.len() > 30, "{}", line.len());
        assert!(
            line.iter()
                .all(|p| (0.0..=2.0).contains(&p.x) && (0.0..=3.0).contains(&p.y))
        );
        let right: Vec<f32> = line
            .iter()
            .filter(|p| p.x > 1.5 && (0.1..2.9).contains(&p.y))
            .map(|p| p.x)
            .collect();
        let turns = right
            .windows(3)
            .filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0);
        assert!(turns.count() > 5);
        // The ground is drawn with a ruler: nothing hangs over it.
        assert_eq!(line[1], outline[1]);
    }

    #[test]
    fn a_ring_stands_on_its_arch_from_both_sides() {
        let frame = Frame::new(Vec2::ZERO, Vec2::X);
        let side = Side {
            frame: &frame,
            deep: 1.0,
        };
        let colours = Colours {
            samples: &[],
            seed: 1,
        };
        let corners = [(1.0, 2.0), (1.2, 1.9), (1.4, 2.2), (1.1, 2.3)];
        let piece = Piece {
            make: Make::Ring,
            outline: corners.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
            depth: (0.05, 0.0),
            shade: Shade::PLAIN,
        };
        let skin = Skin {
            tint: [0.8; 4],
            tile: 3.0,
            most: 1.0,
        };
        for mirrored in [false, true] {
            let facing = Facing {
                side: &side,
                mirrored,
                holes: &[],
                colours: &colours,
            };
            let mut mesh = MeshBuffer::default();
            ring(&mut mesh, &facing, &piece, skin);
            assert_eq!(mesh.triangle_count(), 2);
            let out = Vec3::from_array(mesh.normals[0]);
            assert!(out.distance(side.out()) < 1e-4, "{out}");
        }
    }
}
