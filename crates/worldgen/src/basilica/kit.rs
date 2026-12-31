//! What every part of the church is made with: flat faces, boxes, skins
//! between sections, bodies turned half way round an axis.

use glam::{Vec2, Vec3};
use rimini_domain::math::{PI, sin_cos};
use rimini_domain::rng::DetRng;
use rimini_materials::Carving;

use super::Span;
use super::stones::cut;
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::{Frame, facing};

/// The piece of wall the pictures of the marble and of the brick cover.
pub(super) fn marble() -> f32 {
    Surface::Marble.tile_metres()
}

/// See [`marble`].
pub(super) fn bricks() -> f32 {
    Surface::PaleBrick.tile_metres()
}

/// See [`marble`]: the sheet of the old bricks.
pub(super) fn old_bricks() -> f32 {
    Surface::PatchedBrick.tile_metres()
}

/// A flat convex face seen from where `toward` points.
pub(super) fn flat(
    mesh: &mut MeshBuffer,
    corners: &[Vec3],
    (toward, along): (Vec3, Vec3),
    tile: f32,
    tint: Tint,
) {
    let Some((&first, rest)) = corners.split_first() else {
        return;
    };
    for pair in rest.windows(2) {
        facing(mesh, [first, pair[0], pair[1]], toward, along, tile, tint);
    }
}

/// An upright convex face at depth `z` of a frame, seen from before it.
pub(super) fn upright(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    outline: &[Span],
    z: f32,
    tile: f32,
    tint: Tint,
) {
    let corners: Vec<Vec3> = outline.iter().map(|&(x, y)| frame.at(x, y, z)).collect();
    flat(mesh, &corners, (frame.z, frame.x), tile, tint);
}

/// The four corners of an upright rectangle.
pub(super) fn oblong(x: Span, y: Span) -> [Span; 4] {
    [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)]
}

/// A plate that stands out of a wall: its face at `z.1` and its edges back
/// to `z.0`. The outline is convex and counter-clockwise for who looks at it.
pub(super) fn plate(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    outline: &[Span],
    z: Span,
    tile: f32,
    tint: Tint,
) {
    upright(mesh, frame, outline, z.1, tile, tint);
    edges(mesh, frame, outline, z, 1.0, (tile, shade(tint, 0.86)));
}

/// The faces along the outline of something flat, from one depth to
/// another, looking out of it (`way` = 1) or into it (-1).
pub(super) fn edges(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    outline: &[Span],
    z: Span,
    way: f32,
    (tile, tint): (f32, Tint),
) {
    for at in 0..outline.len() {
        let (a, b) = (outline[at], outline[(at + 1) % outline.len()]);
        edge(mesh, frame, (a, b), z, way, (tile, tint));
    }
}

/// One of them: along the line from `a` to `b`, looking to its right.
pub(super) fn edge(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (a, b): (Span, Span),
    z: Span,
    way: f32,
    (tile, tint): (f32, Tint),
) {
    let out = frame.x * (b.1 - a.1) - Vec3::Y * (b.0 - a.0);
    let corners = [
        frame.at(a.0, a.1, z.0),
        frame.at(b.0, b.1, z.0),
        frame.at(b.0, b.1, z.1),
        frame.at(a.0, a.1, z.1),
    ];
    flat(mesh, &corners, (out * way, frame.z), tile, tint);
}

/// A box between two distances along a frame, two heights and two depths:
/// all of it but its back.
pub(super) fn boxed(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (x, y, z): (Span, Span, Span),
    tile: f32,
    tint: Tint,
) {
    plate(mesh, frame, &oblong(x, y), z, tile, tint);
}

/// The points of a round arch from its left foot over its crown to its
/// right foot; `foot` is lower than where it starts to turn.
pub(super) fn arch(axis: f32, reach: f32, springing: f32, foot: f32, steps: u8) -> Vec<Span> {
    let mut points = Vec::with_capacity(usize::from(steps) + 3);
    if foot < springing - 1e-3 {
        points.push((axis - reach, foot));
    }
    points.extend((0..=steps).map(|step| {
        let (sin, cos) = sin_cos(PI * f32::from(step) / f32::from(steps));
        (axis - reach * cos, springing + reach * sin)
    }));
    if foot < springing - 1e-3 {
        points.push((axis + reach, foot));
    }
    points
}

/// The band around an arch: a profile told as (out of its edge, out of the
/// wall), from the inner edge to the outer one, run from foot to foot. Each
/// stone of it has its own shade, given by `tone`.
pub(super) fn band(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (axis, radius, springing, foot): (f32, f32, f32, f32),
    profile: &[Span],
    steps: u8,
    tone: &mut dyn FnMut(usize) -> Tint,
) {
    let lines: Vec<Vec<Span>> = profile
        .iter()
        .map(|&(out, _)| arch(axis, radius + out, springing, foot, steps))
        .collect();
    let count = lines.first().map_or(0, Vec::len);
    let middle = frame.at(axis, springing, 0.0);
    for at in 1..count {
        let tint = tone(at - 1);
        for step in 1..profile.len() {
            let (from, to) = (profile[step - 1], profile[step]);
            let point = |line: usize, at: usize, z: f32| {
                let (x, y) = lines[line][at];
                frame.at(x, y, z)
            };
            let corners = [
                point(step - 1, at - 1, from.1),
                point(step - 1, at, from.1),
                point(step, at, to.1),
                point(step, at - 1, to.1),
            ];
            let mut away = (corners[0] + corners[1]) * 0.5 - middle;
            away -= frame.z * away.dot(frame.z);
            if lines[0][at].1 <= springing && lines[0][at - 1].1 <= springing {
                away.y = 0.0;
            }
            let toward = frame.z * (to.0 - from.0) - away.normalize_or(Vec3::Y) * (to.1 - from.1);
            let along = (corners[1] - corners[0]).normalize_or(frame.x);
            let light = if to.0 - from.0 > (to.1 - from.1).abs() {
                1.0
            } else {
                0.9
            };
            flat(
                mesh,
                &corners,
                (toward, along),
                marble(),
                shade(tint, light),
            );
        }
    }
}

/// A body turned half way round an upright axis that stands in a wall: what
/// one sees of a round thing against it. The profile (how far from the
/// axis, how high) goes up with the body on its left.
pub(super) fn half_turned(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (x, z): Span,
    profile: &[Span],
    sides: u8,
    tint: Tint,
) {
    let point = |side: u8, (reach, height): Span| {
        let (sin, cos) = sin_cos(PI * f32::from(side) / f32::from(sides));
        frame.at(x + reach * cos, height, z + reach * sin)
    };
    let way = |side: u8| {
        let (sin, cos) = sin_cos(PI * (f32::from(side) + 0.5) / f32::from(sides));
        frame.x * cos + frame.z * sin
    };
    for pair in profile.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        for side in 0..sides {
            let corners = [
                point(side, from),
                point(side + 1, from),
                point(side + 1, to),
                point(side, to),
            ];
            let toward = way(side) * (to.1 - from.1) - Vec3::Y * (to.0 - from.0);
            let along = way(side).cross(Vec3::Y);
            flat(mesh, &corners, (toward, along), marble(), tint);
        }
    }
}

/// A round disc on a wall.
pub(super) fn disc(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (x, y): Span,
    (across, up): Span,
    z: f32,
    sides: u8,
    tint: Tint,
) {
    let outline = oval((x, y), (across, up), sides);
    upright(mesh, frame, &outline, z, marble(), tint);
}

/// An oval outline, counter-clockwise for who looks at it.
pub(super) fn oval((x, y): Span, (across, up): Span, sides: u8) -> Vec<Span> {
    (0..sides)
        .map(|side| {
            let (sin, cos) = sin_cos(2.0 * PI * f32::from(side) / f32::from(sides));
            (x + across * cos, y + up * sin)
        })
        .collect()
}

/// A ring between two outlines with as many corners, each at its depth.
pub(super) fn ring(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (outer, inner): (&[Span], &[Span]),
    (z_outer, z_inner): Span,
    tint: Tint,
) {
    let count = outer.len().min(inner.len());
    for at in 0..count {
        let next = (at + 1) % count;
        let corners = [
            frame.at(outer[at].0, outer[at].1, z_outer),
            frame.at(outer[next].0, outer[next].1, z_outer),
            frame.at(inner[next].0, inner[next].1, z_inner),
            frame.at(inner[at].0, inner[at].1, z_inner),
        ];
        // Out of the wall, and into the hollow as much as it is deep.
        let inwards = (corners[3] + corners[2] - corners[0] - corners[1]) * 0.5;
        let flatness = inwards - frame.z * inwards.dot(frame.z);
        let deep = z_outer - z_inner;
        let toward =
            frame.z * flatness.length().max(1e-4) + flatness.normalize_or(Vec3::ZERO) * deep;
        flat(mesh, &corners, (toward, frame.x), marble(), tint);
    }
}

/// A piece of the sheet of carvings on a flat rectangle, seen from before
/// the frame.
pub(super) fn carved(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    piece: Carving,
    (x, y, z): (Span, Span, f32),
    tint: Tint,
) {
    let corners = oblong(x, y).map(|(x, y)| frame.at(x, y, z));
    let uvs = [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)]
        .map(|(across, down)| Vec2::from_array(piece.at(across, down)));
    mesh.quad(corners, uvs, tint);
}

/// A strip of the sheet that has no end on a flat four-sided face: its two
/// ends told as parts of the strip. The corners go around from the lower
/// left one, for who looks at the face.
pub(super) fn endless(
    mesh: &mut MeshBuffer,
    corners: [Vec3; 4],
    piece: Carving,
    (from, to): Span,
    tint: Tint,
) {
    let uvs = [(from, 1.0), (to, 1.0), (to, 0.0), (from, 0.0)]
        .map(|(across, down)| Vec2::from_array(piece.at(across, down)));
    mesh.quad(corners, uvs, tint);
}

/// The same strip around half a round body whose axis stands in the wall,
/// smooth: from one radius and height to another.
pub(super) fn wrapped(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (x, z): Span,
    (low, high): (Span, Span),
    (piece, turns, sides): (Carving, Span, u8),
    tint: Tint,
) {
    let mut last: Option<[u32; 2]> = None;
    let lean = (low.0 - high.0) / (high.1 - low.1).max(1e-3);
    for side in 0..=sides {
        let part = f32::from(side) / f32::from(sides);
        // From the left of who looks at it to his right.
        let (sin, cos) = sin_cos(PI * (1.0 - part));
        let out = frame.x * cos + frame.z * sin;
        let along = frame.x * sin - frame.z * cos;
        let pair = [(low, 1.0), (high, 0.0)].map(|((reach, y), down)| {
            let at = frame.at(x + reach * cos, y, z + reach * sin);
            let across = turns.0 + (turns.1 - turns.0) * part;
            let uv = Vec2::from_array(piece.at(across, down));
            mesh.vertex_along(at, (out + Vec3::Y * lean, along), uv, tint)
        });
        if let Some(before) = last {
            mesh.face(before[0], pair[0], pair[1]);
            mesh.face(before[0], pair[1], before[1]);
        }
        last = Some(pair);
    }
}

/// A slab of coloured stone of any convex shape: cut in two or three where
/// it is larger than the pieces one finds, each from another place of the
/// sheet.
pub(super) fn inlaid(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    outline: &[Span],
    (z, stone): (f32, Carving),
    rng: &mut DetRng,
    tint: Tint,
) {
    /// The largest piece there is on the sheet, across and up.
    const LARGEST: Span = (2.3, 0.56);
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for &(_, y) in outline {
        (low, high) = (low.min(y), high.max(y));
    }
    let tall = high - low;
    let pieces = (tall / (LARGEST.1 * 1.4)).ceil().max(1.0);
    let step = tall / pieces;
    let scale = (LARGEST.1 / step.max(1e-3)).min(1.0);
    let mut at = 0.0;
    while at < pieces {
        let (from, to) = (low + step * at, low + step * (at + 1.0));
        at += 1.0;
        let piece = between(outline, (from, to));
        let left = piece.iter().map(|p| p.0).fold(f32::MAX, f32::min);
        let right = piece.iter().map(|p| p.0).fold(f32::MIN, f32::max);
        let [x, y, wide, tall] = stone.place();
        let free = (
            (wide - (right - left) * scale - 0.02).max(0.0),
            (tall - step * scale - 0.02).max(0.0),
        );
        let origin = (
            x + 0.01 + free.0 * rng.unit(),
            y + 0.01 + free.1 * rng.unit(),
        );
        let side = Surface::Carving.tile_metres();
        let uvs: Vec<Vec2> = piece
            .iter()
            .map(|&(px, py)| {
                Vec2::new(origin.0 + (px - left) * scale, origin.1 + (to - py) * scale) / side
            })
            .collect();
        let corners: Vec<Vec3> = piece.iter().map(|&(x, y)| frame.at(x, y, z)).collect();
        let tone = shade(tint, rng.range(0.86, 1.08));
        mesh.fan(&corners, &uvs, &vec![tone; corners.len()]);
    }
}

/// What of a convex outline lies between two levels.
fn between(outline: &[Span], (low, high): Span) -> Vec<Span> {
    let over = cut(outline, &|p| p.1 - low);
    cut(&over, &|p| high - p.1)
}
