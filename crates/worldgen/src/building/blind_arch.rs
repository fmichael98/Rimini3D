//! A great blind arch on a wall: a band of stone that stands out of the
//! bricks, up the two sides and round at the top, and within it the wall of
//! the same stone, cut around its openings.
//!
//! Where somebody measured how far its band stands out and how far back the
//! wall within it is ([`BlindArch::deep`]), the wall is open there and the
//! stone within stands in it, with whatever is in that stone: a portal in a
//! recess throws its own shade.

use glam::Vec2;
use rimini_domain::hung::BlindArch;
use rimini_domain::math::sin_cos;
use rimini_domain::seen::Head;

use super::WallPlane;
use super::seen::Placed;
use crate::building::{Painter, Style};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};
use crate::plan::{Region, difference, triangles};

/// How far out of the bricks the stone within the arch stands, and how far
/// its band and the ring around a round window do, in metres.
const OUT: (f32, f32) = (0.012, 0.13);
/// How much lower than half its width a round head may be, in metres.
const LUNETTE: f32 = 0.05;
/// In how many pieces half a circle is.
const PIECES: u8 = 28;
/// How much darker the stone within the arch is: it is in the shade of its
/// band.
const WITHIN: f32 = 0.93;

/// Half a circle, or a whole one, from its right end over its top.
fn round(middle: Vec2, radius: f32, halves: f32) -> Vec<Vec2> {
    let last = PIECES * if halves > 1.0 { 2 } else { 1 };
    let turn = core::f32::consts::PI * halves / f32::from(last);
    (0..=last)
        .map(|piece| {
            let (sin, cos) = sin_cos(turn * f32::from(piece));
            middle + Vec2::new(cos, sin) * radius
        })
        .collect()
}

/// The line of an arch: up its right side, round, down its left side.
fn line(middle: Vec2, radius: f32, foot: f32) -> Vec<Vec2> {
    let mut points = vec![Vec2::new(middle.x + radius, foot)];
    points.extend(round(middle, radius, 1.0));
    points.push(Vec2::new(middle.x - radius, foot));
    points
}

fn ring_of(points: &[Vec2]) -> Region {
    vec![points.iter().map(Vec2::to_array).collect()]
}

/// What an opening takes from the stone around it.
fn hole(opening: &Placed) -> Region {
    let (x, y) = (opening.x, opening.y);
    let half = (x.1 - x.0) * 0.5;
    let middle = f32::midpoint(x.0, x.1);
    match opening.seen.map(|seen| seen.head) {
        Some(Head::Circle) => {
            let centre = Vec2::new(middle, f32::midpoint(y.0, y.1));
            let mut points = round(centre, half, 2.0);
            points.pop();
            ring_of(&points)
        }
        // A lunette is all head: its arch springs at its sill.
        Some(Head::Round) if y.1 - y.0 > half - LUNETTE => {
            ring_of(&line(Vec2::new(middle, (y.1 - half).max(y.0)), half, y.0))
        }
        _ => ring_of(&[(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)].map(Vec2::from)),
    }
}

/// Whoever lays stone on a wall.
struct Mason<'a> {
    plane: &'a WallPlane,
    mesh: &'a mut MeshBuffer,
    tile: f32,
    tint: Tint,
    /// From how far out of the plane its inner edge starts to how far its
    /// face stands.
    out: (f32, f32),
}

impl Mason<'_> {
    /// A strip of stone between two lines, the inner and the outer one, that
    /// stands out of the wall, with the two edges one sees from the side.
    fn strip(&mut self, inner: &[Vec2], outer: &[Vec2]) {
        let (within, out) = self.out;
        let plane = self.plane;
        let at = |place: Vec2, out: f32| plane.at(place.x, place.y, out);
        let mut gone = 0.0;
        for (a, b) in inner.windows(2).zip(outer.windows(2)) {
            let face = [at(a[0], out), at(b[0], out), at(b[1], out), at(a[1], out)];
            // The stones follow the arch: the picture turns with it.
            let next = gone + b[0].distance(b[1]) / self.tile;
            let wide = a[0].distance(b[0]) / self.tile;
            let uv = [(0.0, gone), (wide, gone), (wide, next), (0.0, next)].map(Vec2::from);
            gone = next;
            self.mesh.quad(face, uv, self.tint);
            let deep = (out - within) / self.tile;
            let edge =
                |v: (f32, f32)| [(0.0, v.0), (deep, v.0), (deep, v.1), (0.0, v.1)].map(Vec2::from);
            let v = (uv[0].y, uv[2].y);
            let sides = shade(self.tint, 0.9);
            let from_within = [
                at(a[1], within),
                at(a[0], within),
                at(a[0], out),
                at(a[1], out),
            ];
            let from_outside = [at(b[0], 0.0), at(b[1], 0.0), at(b[1], out), at(b[0], out)];
            self.mesh.quad(from_within, edge(v), sides);
            self.mesh.quad(from_outside, edge(v), sides);
        }
    }

    /// Flat stone within the arch, around the openings.
    fn field(&mut self, regions: &[Region]) {
        let (points, indices) = triangles(regions);
        let colour = shade(self.tint, WITHIN);
        for corners in indices.as_chunks::<3>().0 {
            let [Some(a), Some(b), Some(c)] =
                corners.map(|index| points.get(index as usize).copied())
            else {
                continue;
            };
            self.mesh.triangle(
                [a, b, c].map(|at| self.plane.at(at.x, at.y, OUT.0)),
                [a, b, c].map(|at| Vec2::new(at.x, -at.y) / self.tile),
                colour,
            );
        }
    }
}

/// Builds the arch: `x` is where it starts and ends along the plane.
pub(super) fn blind_arch(
    plane: &WallPlane,
    x: (f32, f32),
    base: f32,
    seen: &BlindArch,
    openings: &[Placed],
    chunk: &mut Chunk,
) {
    let (outer, middle) = ((x.1 - x.0) * 0.5, f32::midpoint(x.0, x.1));
    let inner = outer - seen.band;
    let (foot, top) = (base + seen.heights.0, base + seen.heights.1);
    let centre = Vec2::new(middle, top - outer);
    if inner <= 0.0 || centre.y <= foot {
        return;
    }
    let surface = Surface::Marble;
    let mut mason = Mason {
        plane,
        mesh: chunk.surface(surface),
        tile: surface.tile_metres(),
        tint: tint(seen.colour),
        out: OUT,
    };
    let within = line(centre, inner, foot);
    let holes: Vec<Region> = openings.iter().map(hole).collect();
    mason.field(&difference(&[ring_of(&within)], &holes));
    mason.strip(&within, &line(centre, outer, foot));
    mason.rings(x, seen.ring, openings);
}

impl Mason<'_> {
    /// The rings around the round windows of the arch.
    fn rings(&mut self, x: (f32, f32), wide: f32, openings: &[Placed]) {
        if wide <= 0.0 {
            return;
        }
        for opening in openings {
            let round_window = opening
                .seen
                .is_some_and(|seen| seen.head == Head::Circle && (x.0..x.1).contains(&opening.x.0));
            if round_window {
                let at = Vec2::new(
                    f32::midpoint(opening.x.0, opening.x.1),
                    f32::midpoint(opening.y.0, opening.y.1),
                );
                let half = (opening.x.1 - opening.x.0) * 0.5;
                self.strip(&round(at, half, 2.0), &round(at, half + wide, 2.0));
            }
        }
    }
}

/// Where a deep arch opens the wall, on its plane: the whole of what is
/// within its band, square at the top.
pub(super) fn hollow(x: (f32, f32), base: f32, seen: &BlindArch) -> ((f32, f32), (f32, f32)) {
    (
        (x.0 + seen.band, x.1 - seen.band),
        (base + seen.heights.0, base + seen.heights.1 - seen.band),
    )
}

/// Builds a deep arch: the wall in the corners over its round top, its band,
/// and the stone at the back of the recess with the openings in it.
pub(super) fn deep_arch(
    painter: &mut Painter,
    plane: &WallPlane,
    x: (f32, f32),
    base: f32,
    seen: &BlindArch,
    openings: &[Placed],
) {
    let Some((out, within)) = seen.deep else {
        return;
    };
    let (outer, middle) = ((x.1 - x.0) * 0.5, f32::midpoint(x.0, x.1));
    let inner = outer - seen.band;
    let (foot, top) = (base + seen.heights.0, base + seen.heights.1);
    let centre = Vec2::new(middle, top - outer);
    if inner <= 0.0 || centre.y <= foot {
        return;
    }
    let (across, upright) = hollow(x, base, seen);
    let (wall, colour) = (painter.style.wall, painter.style.wall_tint);
    super::dressing::round_head(
        plane,
        painter.chunk.surface(wall),
        across,
        upright.1,
        wall.tile_metres(),
        colour,
    );
    let surface = Surface::Travertine;
    let stone = tint(seen.colour);
    let mut mason = Mason {
        plane,
        mesh: painter.chunk.surface(surface),
        tile: surface.tile_metres(),
        tint: stone,
        out: (-within, out),
    };
    mason.strip(&line(centre, inner, foot), &line(centre, outer, foot));
    // The wall at the back is a wall like any other, of stone.
    let behind = plane.moved(-within);
    let style = Style {
        wall: surface,
        wall_tint: shade(stone, WITHIN),
        plinth: false,
        ..painter.style.clone()
    };
    let mut at_the_back = Painter {
        style: &style,
        chunk: &mut *painter.chunk,
        rng: painter.rng.clone(),
        plinth_top: None,
    };
    super::seen::stone_wall(&mut at_the_back, behind, (across, upright), openings);
    let mut mason = Mason {
        plane: &behind,
        mesh: painter.chunk.surface(surface),
        tile: surface.tile_metres(),
        tint: stone,
        out: (0.0, OUT.1),
    };
    mason.rings(across, seen.ring, openings);
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use rimini_domain::city::Colour;
    use rimini_domain::seen::{OpeningKind, OpeningSpec};

    use super::*;

    /// The corners of every triangle of an arch four metres wide on a wall
    /// that looks south, with a round window in it.
    fn built(ring: f32) -> Vec<[Vec3; 3]> {
        let plane = WallPlane::new(Vec2::ZERO, Vec2::X, 0.0);
        let mut window = OpeningSpec::plain(OpeningKind::Window, 3.0, (3.0, 4.0), 1.0);
        window.head = Head::Circle;
        let placed = Placed {
            x: (2.5, 3.5),
            y: (3.0, 4.0),
            seen: Some(&window),
        };
        let seen = BlindArch {
            axis: 3.0,
            heights: (0.0, 5.0),
            width: 4.0,
            band: 0.5,
            ring,
            deep: None,
            colour: Colour([220, 214, 202]),
        };
        let mut chunk = Chunk::default();
        blind_arch(&plane, (1.0, 5.0), 0.0, &seen, &[placed], &mut chunk);
        chunk
            .surfaces()
            .flat_map(|(surface, mesh)| {
                assert_eq!(surface, Surface::Marble);
                let faces = mesh.indices.as_chunks::<3>().0.iter();
                faces.map(|face| face.map(|index| Vec3::from(mesh.positions[index as usize])))
            })
            .collect()
    }

    /// How much wall is covered by what stands `out` of it and looks at
    /// whoever stands in front.
    fn area(faces: &[[Vec3; 3]], out: f32) -> f32 {
        faces
            .iter()
            .filter(|face| face.iter().all(|corner| (corner.z - out).abs() < 1e-4))
            .map(|[a, b, c]| (*b - *a).cross(*c - *a).z * 0.5)
            .sum()
    }

    #[test]
    fn a_blind_arch_is_a_band_around_a_wall_of_stone_with_its_window_free() {
        let faces = built(0.0);
        let half = |radius: f32| core::f32::consts::PI * radius * radius * 0.5;
        let within = half(1.5) + 3.0 * 3.0 - core::f32::consts::PI * 0.25;
        assert!((area(&faces, OUT.0) - within).abs() < 0.05);
        let band = half(2.0) - half(1.5) + 2.0 * 0.5 * 3.0;
        assert!((area(&faces, OUT.1) - band).abs() < 0.05);
        for corner in faces.iter().flatten() {
            assert!((0.99..=5.01).contains(&corner.x) && (-1e-3..=5.01).contains(&corner.y));
            let from_the_window = Vec2::new(corner.x - 3.0, corner.y - 3.5).length();
            assert!(from_the_window > 0.495, "{corner} is in the window");
        }
    }

    #[test]
    fn a_lunette_is_cut_round_out_of_the_stone() {
        let mut lunette = OpeningSpec::plain(OpeningKind::Window, 3.0, (2.0, 3.0), 2.0);
        lunette.head = Head::Round;
        let placed = Placed {
            x: (2.0, 4.0),
            y: (2.0, 3.0),
            seen: Some(&lunette),
        };
        let cut = crate::plan::area(&[hole(&placed)]);
        let half = core::f32::consts::PI * 0.5;
        assert!((cut - half).abs() < 0.02, "{cut} for {half}");
    }

    #[test]
    fn a_ring_of_stone_goes_all_around_its_round_window() {
        let ring = area(&built(0.4), OUT.1) - area(&built(0.0), OUT.1);
        let whole = core::f32::consts::PI * (0.9 * 0.9 - 0.25);
        assert!((ring - whole).abs() < 0.05, "{ring} for {whole}");
    }

    #[test]
    fn its_edges_look_out_of_the_stone() {
        // The inner edge of the band looks at the middle of the arch, the
        // outer one away from it.
        let (mut inner, mut outer) = (0, 0);
        for [a, b, c] in built(0.0) {
            let normal = (b - a).cross(c - a).normalize_or_zero();
            let middle = (a + b + c) / 3.0;
            if normal.z.abs() > 0.5 || middle.y < 3.0 {
                continue;
            }
            let from_the_middle = Vec2::new(middle.x - 3.0, middle.y - 3.0);
            let away = Vec2::new(normal.x, normal.y).dot(from_the_middle.normalize());
            if from_the_middle.length() < 1.75 {
                assert!(away < -0.9, "{middle}");
                inner += 1;
            } else {
                assert!(away > 0.9, "{middle}");
                outer += 1;
            }
        }
        assert!(inner > 20 && outer > 20);
    }
}
