//! A stone of a face as it is today: its outline no longer straight, its
//! corners knocked off, its edges round, its colour its own; or a break
//! where it lost its face. One by one, over the dark mortar behind them.

use glam::{Vec2, Vec3};
use rimini_domain::rng::DetRng;
use rimini_domain::ruin::{Make, Piece, Shade};

use super::walls::{from_the_edge, region};
use crate::arcade::moulding::ears;
use crate::mesh::{MeshBuffer, Tint};
use crate::monuments::Frame;
use crate::patina::noise::noise;
use crate::plan::fine_triangles;

/// How far inside its outline the flat of a stone begins, and how far
/// behind it its rim is: the round of a worn edge.
const ROUND: (f32, f32) = (0.026, 0.022);
/// The points along an edge are this far apart, at most: of a sound stone,
/// of one that broke.
const APART: (f32, f32) = (0.5, 0.2);
/// How far an edge wavers, inwards, and how much of a corner is gone at
/// most.
const WAVERS: f32 = 0.014;
/// See [`WAVERS`].
const KNOCKED: f32 = 0.075;
/// From the deepest to the highest of a break, in metres, and how much
/// warmer the inside of a stone is than its washed face.
const BREAK: f32 = 0.17;
/// See [`BREAK`].
const BROKEN_WARM: f32 = 1.12;
/// The corners of a break are this far apart, in metres, and so are the
/// planes it broke in.
const LUMPS_APART: f32 = 0.115;
/// See [`LUMPS_APART`].
const PLANES_APART: f32 = 0.3;
/// A stone thinner than this shows no sides: another stands beside it.
const THIN: f32 = 0.07;
/// A face larger than this, in square metres, is stained inside too, and how
/// far apart its corners are then.
const LARGE: f32 = 0.2;
/// See [`LARGE`].
const STAINS_APART: f32 = 0.34;
/// Under this height a corner is one that stands on the ground.
const ON_THE_GROUND: f32 = 0.03;

/// A face to lay stones on: a frame, how far behind it the face is, and the
/// size and the colour of what is laid.
pub(super) struct Side<'a> {
    pub(super) frame: &'a Frame,
    pub(super) deep: f32,
}

impl Side<'_> {
    /// A point of the face, so far out of it.
    pub(super) fn at(&self, plan: Vec2, out: f32) -> Vec3 {
        self.frame.at(plan.x, plan.y, -self.deep - out)
    }

    pub(super) fn out(&self) -> Vec3 {
        -self.frame.z
    }

    /// A direction on the face.
    pub(super) fn way(&self, way: Vec2) -> Vec3 {
        self.frame.x * way.x + Vec3::Y * way.y
    }
}

/// The seed of the stains that run from stone to stone.
const RAIN: u64 = 0x5241_494E;

/// What the weather did at a place. The rain stains the wall, not the stone:
/// from one to the next. Cream where the rust of the stone came out, grey
/// where it washed off.
fn weather(place: Vec3, tone: f32) -> Shade {
    let stain = noise(RAIN, place, 0.7) * 0.6 + noise(RAIN ^ 1, place, 0.25) * 0.4;
    let rust = noise(RAIN ^ 2, place, 0.9) * 0.6 + noise(RAIN ^ 3, place, 0.4) * 0.4;
    Shade {
        tone: tone * (0.76 + 0.42 * stain),
        warm: 0.86 + 0.28 * rust,
    }
}

/// How a stone is coloured: the average of its kind and the size of its
/// texture.
#[derive(Clone, Copy)]
pub(super) struct Skin {
    pub(super) tint: Tint,
    pub(super) tile: f32,
    /// How light the tint may become ([`Surface::lightest`]).
    pub(super) most: f32,
}

impl Skin {
    /// Its colour so many times as light and as warm. Where that is more
    /// than the surface takes, all of it is lowered: cut channel by channel
    /// a light red would turn green.
    pub(super) fn toned(&self, shade: Shade) -> Tint {
        let warm = shade.warm.sqrt();
        let [red, green, blue, alpha] = self.tint;
        let made = [red * warm, green, blue / warm].map(|part| part * shade.tone);
        let over = (made.into_iter().fold(0.0, f32::max) / self.most).max(1.0);
        let [red, green, blue] = made.map(|part| part / over);
        [red, green, blue, alpha]
    }
}

/// Two shades one over the other.
pub(super) fn over(one: Shade, other: Shade) -> Shade {
    Shade {
        tone: one.tone * other.tone,
        warm: one.warm * other.warm,
    }
}

/// Twice the area of an outline, positive when it turns counter-clockwise.
fn turning(outline: &[Vec2]) -> f32 {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum()
}

/// The outline as the weather left it.
fn worn(outline: &[Vec2], (much, apart): (f32, f32), rng: &mut DetRng) -> Vec<Vec2> {
    let count = outline.len();
    let mut line = Vec::with_capacity(count * 3);
    for at in 0..count {
        let (before, here, after) = (
            outline[(at + count - 1) % count],
            outline[at],
            outline[(at + 1) % count],
        );
        let (back, ahead) = (before - here, after - here);
        let (short, long) = (back.length().min(ahead.length()), ahead.length());
        let gone = rng.unit();
        let gone = (gone * gone * gone * KNOCKED * much).min(short * 0.28);
        if gone > 0.012 && here.y > ON_THE_GROUND {
            line.push(here + back.normalize_or_zero() * gone);
            line.push(here + ahead.normalize_or_zero() * gone * rng.range(0.5, 1.0));
        } else {
            line.push(here);
        }
        let inwards = Vec2::new(-ahead.y, ahead.x).normalize_or_zero();
        let pieces = (long / apart).ceil().max(1.0) as u16;
        for piece in 1..pieces {
            let share = (f32::from(piece) + rng.range(-0.2, 0.2)) / f32::from(pieces);
            let point = here + ahead * share;
            let by = if point.y > ON_THE_GROUND {
                rng.unit() * WAVERS * much
            } else {
                0.0
            };
            line.push(point + inwards * by);
        }
    }
    line
}

/// The outline drawn in by a hand's breadth or less, corner by corner.
fn inset(line: &[Vec2], by: f32) -> Vec<Vec2> {
    let count = line.len();
    let drawn = |by: f32| -> Vec<Vec2> {
        (0..count)
            .map(|at| {
                let (before, here, after) = (
                    line[(at + count - 1) % count],
                    line[at],
                    line[(at + 1) % count],
                );
                let normal = |way: Vec2| Vec2::new(-way.y, way.x).normalize_or_zero();
                let (a, b) = (normal(here - before), normal(after - here));
                let fold = (1.0 + a.dot(b)).max(0.5);
                here + (a + b) / fold * by
            })
            .collect()
    };
    // A stone too small for a round so wide has a narrower one.
    let whole = turning(line);
    let around: f32 = (0..count)
        .map(|at| line[at].distance(line[(at + 1) % count]))
        .sum();
    let mut by = by.min(whole / around.max(1e-3) * 0.35);
    for _ in 0..3 {
        let mut ring = drawn(by);
        // An edge shorter than the round has no room inside: its two ends
        // meet, or its bevel would turn over.
        for at in (0..count).chain(0..count) {
            let next = (at + 1) % count;
            if (ring[next] - ring[at]).dot(line[next] - line[at]) <= 0.0 {
                let meet = ring[at].midpoint(ring[next]);
                (ring[at], ring[next]) = (meet, meet);
            }
        }
        if turning(&ring) > whole * 0.3 {
            return ring;
        }
        by *= 0.5;
    }
    line.to_vec()
}

/// A plane a stone broke in, at a place of it.
pub(super) struct Cleft {
    /// How far out it is there, from 0 (deep) to 1.
    pub(super) high: f32,
    /// How fast that changes along the face, by the metre.
    slope: Vec2,
    /// A number of its own, between 0 and 1.
    pub(super) own: f32,
}

/// Where a stone broke at a place. Of all the planes around, each with its
/// own height and its own slope, the highest is what one sees: they meet in
/// sharp edges, and nowhere is there a step. `size` is that of a plane.
pub(super) fn cleft(seed: u64, place: Vec2, size: f32) -> Cleft {
    /// How much a plane bulges: what makes the nearest the highest.
    const BULGE: f32 = 0.42;
    let scaled = place / size;
    let low = scaled.floor();
    let mut seen = Cleft {
        high: f32::NEG_INFINITY,
        slope: Vec2::ZERO,
        own: 0.5,
    };
    for (x, y) in (-2..=2_i16).flat_map(|x| (-2..=2_i16).map(move |y| (x, y))) {
        let cell = low + Vec2::new(f32::from(x), f32::from(y));
        let [column, row] = cell
            .to_array()
            .map(|n| u64::from((n as i32).cast_unsigned()));
        let mixed = column.wrapping_mul(0x9E37_79B9) ^ row.wrapping_mul(0x0085_EBCA_6B01);
        let mut rng = DetRng::new(seed ^ mixed);
        let from = scaled - cell - Vec2::new(rng.unit(), rng.unit());
        let slope = Vec2::new(rng.range(-0.5, 0.5), rng.range(-0.7, 0.7));
        let high = rng.range(0.3, 0.75) + slope.dot(from) - BULGE * from.length_squared();
        if high > seen.high {
            seen = Cleft {
                high,
                slope: (slope - from * BULGE) / size,
                own: rng.unit(),
            };
        }
    }
    seen.high = seen.high.clamp(0.0, 1.0);
    seen
}

/// Lays the stones of a face, one after the other.
pub(super) struct Mason<'a> {
    pub(super) mesh: &'a mut MeshBuffer,
    pub(super) rng: DetRng,
}

impl Mason<'_> {
    /// A stone with its own piece of the texture.
    pub(super) fn lay(&mut self, side: &Side, piece: &Piece, skin: Skin) {
        let broken = piece.make == Make::Broken;
        let much = if broken {
            (1.8, APART.1)
        } else {
            (1.0, APART.0)
        };
        let rim = worn(&piece.outline, much, &mut self.rng);
        let skin = Skin {
            tint: skin.toned(piece.shade),
            ..skin
        };
        let offset = Vec2::new(self.rng.unit(), self.rng.unit());
        let (front, back) = piece.depth;
        if broken {
            self.break_of(side, &rim, front, (skin, offset));
        } else {
            self.face_of(side, &rim, front, (skin, offset));
        }
        if front - back > THIN {
            self.sides_of(side, &rim, (front - ROUND.1, back), (skin, offset));
        }
    }

    /// The face: flat, round at its edges.
    fn face_of(&mut self, side: &Side, rim: &[Vec2], front: f32, (skin, offset): (Skin, Vec2)) {
        let flat = inset(rim, ROUND.0);
        let count = rim.len();
        let out = side.out();
        let along = side.frame.x;
        let mut ring = |line: &[Vec2], depth: f32, lean: f32, tone: f32| -> Vec<u32> {
            (0..count)
                .map(|at| {
                    let ahead = line[(at + 1) % count] - line[(at + count - 1) % count];
                    let away = side.way(Vec2::new(ahead.y, -ahead.x).normalize_or_zero());
                    let shade = weather(side.at(line[at], 0.0), tone);
                    let uv = Vec2::new(line[at].x, -line[at].y) / skin.tile + offset;
                    self.mesh.vertex_along(
                        side.at(line[at], depth),
                        (out + away * lean, along),
                        uv,
                        skin.toned(shade),
                    )
                })
                .collect()
        };
        let edge = ring(rim, front - ROUND.1, 1.3, 0.86);
        let face = ring(&flat, front, 0.0, 1.0);
        for at in 0..count {
            let next = (at + 1) % count;
            self.mesh.face(edge[at], edge[next], face[next]);
            self.mesh.face(edge[at], face[next], face[at]);
        }
        // A large face has corners inside too: stains and rust are not seen
        // to run from one corner of the stone straight to another.
        if turning(&flat) * 0.5 > LARGE {
            let (points, indices) = fine_triangles(&[region(&flat)], STAINS_APART);
            let inside: Vec<u32> = points
                .iter()
                .map(|&point| {
                    self.mesh.vertex_along(
                        side.at(point, front),
                        (out, along),
                        Vec2::new(point.x, -point.y) / skin.tile + offset,
                        skin.toned(weather(side.at(point, 0.0), 1.0)),
                    )
                })
                .collect();
            for third in indices.as_chunks::<3>().0 {
                let [a, b, c] = third.map(|at| inside[at as usize]);
                self.mesh.face(a, b, c);
            }
            return;
        }
        let outline: Vec<(f32, f32)> = flat.iter().map(|point| (point.x, point.y)).collect();
        for [a, b, c] in ears(&outline) {
            self.mesh.face(face[a], face[b], face[c]);
        }
    }

    /// A break: planes at every angle, as a stone splits, with sharp edges
    /// between them; it starts from its rim, and is duller where it is deep.
    fn break_of(&mut self, side: &Side, rim: &[Vec2], front: f32, (skin, offset): (Skin, Vec2)) {
        let seed = u64::from(self.rng.next_u32());
        let deep = |plan: Vec2| {
            let near = (from_the_edge(rim, plan) / 0.07).min(1.0);
            let high = cleft(seed, plan, PLANES_APART).high;
            -ROUND.1 * (1.0 - near) + (high - 0.5) * BREAK * near
        };
        let (points, indices) = fine_triangles(&[region(rim)], LUMPS_APART);
        for third in indices.as_chunks::<3>().0 {
            let plans = third.map(|at| points[at as usize]);
            let plane = cleft(seed, (plans[0] + plans[1] + plans[2]) / 3.0, PLANES_APART);
            let shade = Shade {
                tone: 0.78 + 0.24 * plane.high + 0.14 * plane.own,
                warm: 1.0 + (BROKEN_WARM - 1.0) * 2.0 * plane.own,
            };
            // All of a plane looks one way, whatever triangles it is made of.
            let slope = plane.slope * BREAK;
            let look = side.out() - side.way(slope);
            let made = plans.map(|plan| {
                self.mesh.vertex_along(
                    side.at(plan, front + deep(plan)),
                    (look, side.frame.x),
                    Vec2::new(plan.x, -plan.y) / skin.tile + offset,
                    skin.toned(shade),
                )
            });
            self.mesh.face(made[0], made[1], made[2]);
        }
    }

    /// The sides of a stone that stands out, or that ends in the open air.
    fn sides_of(
        &mut self,
        side: &Side,
        rim: &[Vec2],
        (from, to): (f32, f32),
        (skin, offset): (Skin, Vec2),
    ) {
        let count = rim.len();
        let mut run = 0.0;
        for at in 0..count {
            let (a, b) = (rim[at], rim[(at + 1) % count]);
            let long = a.distance(b);
            // What looks at the ground on the ground is seen by nobody.
            if long < 1e-3 || a.y.max(b.y) < ON_THE_GROUND {
                continue;
            }
            let shade = Shade {
                tone: self.rng.range(0.82, 0.95),
                warm: 1.0,
            };
            let corners = [
                side.at(b, from),
                side.at(a, from),
                side.at(a, to),
                side.at(b, to),
            ];
            let uv = |along: f32, out: f32| Vec2::new(run + along, from - out) / skin.tile + offset;
            let uvs = [uv(long, from), uv(0.0, from), uv(0.0, to), uv(long, to)];
            self.mesh.quad(corners, uvs, skin.toned(shade));
            run += long;
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures;

    use super::*;

    fn stone(make: Make, depth: (f32, f32)) -> (Piece, MeshBuffer) {
        let corners = [(0.0, 1.0), (1.1, 1.0), (1.1, 1.6), (0.0, 1.62)];
        let piece = Piece {
            make,
            outline: corners.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
            depth,
            shade: Shade::PLAIN,
        };
        let frame = Frame::new(Vec2::ZERO, Vec2::X);
        let side = Side {
            frame: &frame,
            deep: 2.0,
        };
        let mut mesh = MeshBuffer::default();
        let mut mason = Mason {
            mesh: &mut mesh,
            rng: DetRng::new(3),
        };
        let skin = Skin {
            tint: [0.8, 0.7, 0.6, 1.0],
            tile: 2.4,
            most: 1.0,
        };
        mason.lay(&side, &piece, skin);
        (piece, mesh)
    }

    #[test]
    fn a_stone_stays_in_its_outline_and_looks_out() {
        for make in [Make::Stone, Make::Broken] {
            let (_, mesh) = stone(make, (0.0, -0.5));
            // The face of the wall is at z = 2, looking south (+z).
            for [x, y, z] in &mesh.positions {
                assert!((-1e-3..=1.101).contains(x) && (0.999..=1.621).contains(y));
                assert!((1.5 - 1e-3..=2.0 + BREAK * 0.5 + 1e-3).contains(z), "{z}");
            }
            let point = |at: u32| Vec3::from_array(mesh.positions[at as usize]);
            let mut covered = 0.0;
            for triangle in mesh.indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|at| point(triangle[at]));
                let normal = (b - a).cross(c - a);
                let stored = Vec3::from_array(mesh.normals[triangle[0] as usize]);
                assert!(normal.length() < 1e-7 || normal.dot(stored) > 0.0);
                covered += (normal.z * 0.5).max(0.0);
            }
            // The face covers the stone, but for what was knocked off.
            assert!((0.62..=0.68).contains(&covered), "{covered}");
        }
    }

    #[test]
    fn no_two_stones_are_the_same_but_the_same_stone_always_is() {
        let (_, one) = stone(Make::Stone, (0.0, -0.5));
        let (_, again) = stone(Make::Stone, (0.0, -0.5));
        assert_eq!(one, again);
        // A stone among others has no sides and costs less.
        let (_, among) = stone(Make::Stone, (0.0, -0.05));
        assert!(among.triangle_count() < one.triangle_count());
        assert!(among.triangle_count() < 60, "{}", among.triangle_count());
        assert!(fixtures::ruined_gate().masses.len() > 1);
    }
}
