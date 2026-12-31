//! Courses of bricks: the face of a wall brick by brick over the mortar
//! behind them, the holes in it, and the edges where the wall ends or broke.

use glam::{Vec2, Vec3};
use rimini_domain::math::to_world;
use rimini_domain::old_wall::{Dressing, Mass, OldWall, Shade, Side, Span, Stone, across, without};
use rimini_domain::rng::DetRng;
use rimini_materials::MIXED;

use super::{AGAINST, COURSE, Face, Heap, Pit, Run, body_at, broken, toned};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::patina::noise::noise;
use crate::plan::triangles;

/// The joints: between two courses, between two bricks.
const JOINTS: (f32, f32) = (0.013, 0.011);
/// How far behind the bricks the mortar is.
const BEHIND: f32 = 0.014;
/// How long a brick laid along the wall is, and one laid across it.
const LONG: (f32, f32) = (0.25, 0.3);
/// See [`LONG`].
const SHORT: (f32, f32) = (0.115, 0.15);
/// How far a brick stands out more than another, and how far its corners are
/// from where they should be.
const UNEVEN: (f32, f32) = (0.015, 0.0055);
/// How far the light of a brick turns towards its ends and towards its top
/// and its foot: its edges are gone, and one sees it round.
const ROUND: (f32, f32, f32) = (0.16, 0.2, 0.38);
/// A brick that stands out this much over the mortar shows its underside.
const PROUD: f32 = 0.0105;
/// The colours of the bricks of Porta Galliana with how many there are of
/// each, read on a photograph of the author: overfired, dark, common, light,
/// bleached. As light, against the surface they are drawn on.
const BRICKS: [(f32, Tint); 5] = [
    (0.07, [0.26, 0.122, 0.092, 1.0]),
    (0.2, [0.36, 0.16, 0.112, 1.0]),
    (0.4, [0.49, 0.244, 0.174, 1.0]),
    (0.25, [0.59, 0.342, 0.258, 1.0]),
    (0.08, [0.71, 0.51, 0.4, 1.0]),
];
/// The mean of all those bricks.
const MEAN: Tint = [0.491, 0.265, 0.195, 1.0];
/// Lime: the mortar, and what is left on the bricks of the coats of plaster
/// a wall had. On the photograph the plinth has this colour, for bricks of
/// the mean one beside it.
const LIME: Tint = [0.66, 0.54, 0.43, 1.0];
/// How much less the kinds of brick differ from each other than they would
/// clean: the same dust is on all of them.
const DUSTY: f32 = 0.72;
/// How often a brick lost its face or fell out, and how far back the place is.
const LOST: (f32, f32) = (0.04, 0.04);
/// The core seen on the edges of a wall of pebbles.
const CORE: Tint = [0.6, 0.5, 0.39, 1.0];
/// How far the pieces of an edge are sunk, at most, and how far from their
/// place the corners of a broken one are.
const SUNK: f32 = 0.014;
/// See [`SUNK`].
const BROKEN: f32 = 0.022;
/// How much darker is what looks down, and the end of a hole.
const UNDER: f32 = 0.55;
/// See [`UNDER`].
const DARK: f32 = 0.09;
/// How often the colour of the mortar can change along a course.
const PATCH: f32 = 0.6;
/// How many courses one sheet of mortar is behind, at most, and how far from
/// each other their ends can be.
const SHEET: (i32, f32) = (7, 0.012);
/// Mortar narrower than this is what is left behind the inner edge of a stone.
const UNDER_A_STONE: f32 = 0.075;
/// How near a stone an edge is a leftover of its outline, not an edge.
const LEFTOVER: f32 = 0.06;

/// How light a colour is to the eye.
fn lightness([red, green, blue, _]: Tint) -> f32 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// How much of a place is under lime, from how warm it is against the mean of
/// the red bricks: a wall gets pale because lime is left on it, not because
/// its red turns to grey.
fn limed(warm: f32) -> f32 {
    let of = |tint: Tint| {
        let light = lightness(tint);
        (tint[0] / light, tint[2] / light)
    };
    let ((red, blue), (pale_red, pale_blue)) = (of(MEAN), of(LIME));
    let wanted = warm * red / blue;
    let share = (red - wanted * blue) / ((red - pale_red) - wanted * (blue - pale_blue));
    share.clamp(0.0, 1.0)
}

/// Two colours, so much of the second.
fn mixed(one: Tint, other: Tint, share: f32) -> Tint {
    std::array::from_fn(|at| one[at] + (other[at] - one[at]) * share)
}

/// A brick for a place whose bricks are so light and so warm.
fn fired(rng: &mut DetRng, seen: Shade) -> Tint {
    let mut draw = rng.unit();
    let mut chosen = BRICKS[4].1;
    for (share, tint) in BRICKS {
        if draw < share {
            chosen = tint;
            break;
        }
        draw -= share;
    }
    let all = limed(seen.warm);
    // Lime is left more on one brick than on the next.
    let own = (all * rng.range(0.7, 1.25)).clamp(0.0, 1.0) * 0.92;
    let kind = (lightness(chosen) / lightness(MEAN)).powf(DUSTY * (1.0 - 0.45 * own));
    let clean = shade(chosen, 1.0 / lightness(chosen));
    let lime = shade(LIME, 1.0 / lightness(LIME));
    let left = Shade {
        light: seen.light * lightness(MEAN) * kind * rng.range(0.92, 1.08) * 0.94,
        warm: rng.range(0.95, 1.05) * seen.warm.max(1.0).powf(0.6),
    };
    toned(mixed(clean, lime, own), left)
}

/// Bricks along a stretch: from where to where each.
fn laid((from, to): Span, rng: &mut DetRng) -> Vec<Span> {
    let mut bricks = Vec::new();
    let mut start = from;
    while to - start > 0.02 {
        let long = if rng.unit() < 0.62 {
            rng.range(LONG.0, LONG.1)
        } else {
            rng.range(SHORT.0, SHORT.1)
        };
        // No sliver at the end: the last one takes what is left.
        let end = if to - start - long < 0.07 {
            to
        } else {
            start + long
        };
        bricks.push((start, end - if end < to { JOINTS.1 } else { 0.0 }));
        start = end;
    }
    bricks
}

/// The first and the last course of an outline.
fn courses(outline: &[Vec2]) -> std::ops::RangeInclusive<i32> {
    let up = outline.iter().map(|point| point.y);
    let low = up.clone().fold(f32::INFINITY, f32::min);
    let high = up.fold(f32::NEG_INFINITY, f32::max);
    (low / COURSE).floor() as i32..=(high / COURSE).ceil() as i32
}

/// Where the middle of a course is.
fn middle(course: i32) -> f32 {
    (course as f32 + 0.5) * COURSE
}

/// A face of bricks.
pub(super) fn face(face: &Face, rng: &mut DetRng, heap: &mut Heap) {
    let covers = face.covers();
    let pits = face.holes();
    let runs = |y: f32, mortar: bool| face.runs(y, (&covers, mortar), &pits);
    let mut beds = Beds::default();
    for course in courses(&face.mass.outline) {
        let y = middle(course);
        // Of a jamb only a hair is left between its stones and the arch.
        let wide = |run: &Run| run.span.1 - run.span.0 > UNDER_A_STONE;
        let mortar = runs(y, true).into_iter().filter(wide).collect();
        beds.course(face, course, mortar, &mut heap.mortar);
        for run in runs(y, false) {
            for span in laid(run.span, rng) {
                brick(face, y, (span, run.by), rng, &mut heap.brick);
            }
            steps(face, y, run, &mut heap.mortar);
            for up in [1.0, -1.0] {
                ledges(
                    face,
                    (y, up),
                    run,
                    &runs(y + up * COURSE, true),
                    &mut heap.mortar,
                );
            }
        }
    }
    beds.done(face, &mut heap.mortar);
    for pit in &pits {
        hole(face, pit, rng, &mut heap.brick);
    }
}

/// The mortar at a place: where there is lime on the bricks it is as light as
/// they are, and their joints all but vanish; elsewhere it is in the shade of
/// its joint, here washed out and there not.
fn mortar(face: &Face, x: f32, y: f32) -> Tint {
    let seen = face.shade(x, y);
    let lime = limed(seen.warm);
    let washed = noise(face.seed ^ 0x4C, Vec3::new(x, y, 2.0), 0.4);
    let light = seen.light * lightness(MEAN) / lightness(LIME);
    let light = light * (0.62 + 0.55 * washed + 0.3 * lime);
    let warm = 1.0 + 0.35 * (1.0 - lime);
    toned(LIME, Shade { light, warm })
}

/// The mortar behind some courses that begin and end at the same places: one
/// sheet, not one for each.
#[derive(Default)]
struct Beds {
    first: i32,
    count: i32,
    runs: Vec<Run>,
}

impl Beds {
    /// One course more: it goes with those before it, or they are drawn.
    fn course(&mut self, face: &Face, course: i32, runs: Vec<Run>, mesh: &mut MeshBuffer) {
        let like = |one: &Run, other: &Run| {
            (one.by - other.by).abs() < 1e-3
                && (one.span.0 - other.span.0).abs() < SHEET.1
                && (one.span.1 - other.span.1).abs() < SHEET.1
        };
        let goes_on = self.count < SHEET.0
            && self.count > 0
            && self.runs.len() == runs.len()
            && self
                .runs
                .iter()
                .zip(&runs)
                .all(|(one, other)| like(one, other));
        if goes_on {
            self.count += 1;
        } else {
            self.done(face, mesh);
            *self = Self {
                first: course,
                count: 1,
                runs,
            };
        }
    }

    /// Draws them.
    fn done(&mut self, face: &Face, mesh: &mut MeshBuffer) {
        let low = self.first as f32 * COURSE;
        let high = (self.first + self.count) as f32 * COURSE;
        for run in core::mem::take(&mut self.runs) {
            bed(face, (low, high), run, mesh);
        }
        self.count = 0;
    }
}

/// The mortar behind a stretch of some courses.
fn bed(face: &Face, (low, high): Span, run: Run, mesh: &mut MeshBuffer) {
    // As far back as the place of a brick that fell.
    let ((from, to), out) = (run.span, run.by - BEHIND);
    let tile = Surface::Worn.tile_metres();
    // Piece by piece: the lime comes and goes along a course.
    let pieces = ((to - from) / PATCH).ceil().max(1.0) as u16;
    let place = |piece: u16| from + (to - from) * f32::from(piece) / f32::from(pieces);
    // Read a little inside the stretch: at its end another may begin.
    let tint = |x: f32, y: f32| {
        let x = x.clamp(from + 0.01, (to - 0.01).max(from + 0.01));
        mortar(face, x, y.clamp(low + 0.01, high - 0.01))
    };
    for piece in 0..pieces {
        let (a, b) = (place(piece), place(piece + 1));
        let corners = [(a, low), (b, low), (b, high), (a, high)];
        let points = corners.map(|(x, y)| face.at(x, y, out));
        let uvs = corners.map(|(x, y)| Vec2::new(x, -y) / tile);
        let tints = corners.map(|(x, y)| tint(x, y));
        for third in [[0, 1, 2], [0, 2, 3]] {
            let third = face.wound(third);
            mesh.triangle_tinted(
                third.map(|at: usize| points[at]),
                third.map(|at| uvs[at]),
                third.map(|at| tints[at]),
            );
        }
    }
}

/// A long face of bricks that is not the monument: a picture of old ones, in
/// their colour.
pub(super) fn far(face: &Face, mesh: &mut MeshBuffer) {
    let outline = face.mass.outline.iter().map(Vec2::to_array).collect();
    let (points, indices) = triangles(&[vec![outline]]);
    let tile = Surface::OldBrick.tile_metres();
    let tint = |at: Vec2| {
        let seen = face.shade(at.x, at.y);
        let lime = limed(seen.warm);
        // The picture is as grey as it is mixed: its colour is divided by that.
        let light = seen.light * lightness(MEAN) / MIXED;
        let clean = shade(MEAN, light / lightness(MEAN));
        mixed(clean, shade(LIME, light / lightness(LIME)), lime)
    };
    for third in indices.as_chunks::<3>().0 {
        let third = face.wound(third.map(|at| at as usize)).map(|at| points[at]);
        mesh.triangle_tinted(
            third.map(|at| face.at(at.x, at.y, 0.0)),
            third.map(|at| Vec2::new(at.x * face.sign(), -at.y) / tile),
            third.map(tint),
        );
    }
}

/// The ends of a stretch that stands further out than the one beside it.
fn steps(face: &Face, y: f32, run: Run, mesh: &mut MeshBuffer) {
    let (low, high) = (y - COURSE * 0.5, y + COURSE * 0.5);
    for (x, beside, right) in [
        (run.span.0, run.span.0 - 0.01, false),
        (run.span.1, run.span.1 + 0.01, true),
    ] {
        let other = face.relief(beside, y);
        if other >= run.by - 1e-3 {
            continue;
        }
        let (near, far) = (run.by, other - BEHIND);
        let (a, b) = if right { (near, far) } else { (far, near) };
        let corners = [
            face.at(x, low, a),
            face.at(x, low, b),
            face.at(x, high, b),
            face.at(x, high, a),
        ];
        let tint = shade(mortar(face, x, y), 0.8);
        let tile = Surface::Worn.tile_metres();
        face.quad(mesh, corners, (tile, Vec2::new(x, y)), tint);
    }
}

/// What one sees of a course from above (or from below) where the one over it
/// (or under it) lies further back.
fn ledges(face: &Face, (y, up): (f32, f32), run: Run, beside: &[Run], mesh: &mut MeshBuffer) {
    let level = y + up * COURSE * 0.5;
    for other in beside.iter().filter(|other| other.by < run.by - 1e-3) {
        let from = run.span.0.max(other.span.0);
        let to = run.span.1.min(other.span.1);
        if to - from < 1e-3 {
            continue;
        }
        let (near, far) = (run.by, other.by - BEHIND);
        let (first, last) = if up > 0.0 { (near, far) } else { (far, near) };
        let corners = [(from, first), (to, first), (to, last), (from, last)];
        let corners = corners.map(|(x, out)| face.at(x, level, out));
        let light = if up > 0.0 { 1.0 } else { UNDER };
        let tint = shade(mortar(face, from.midpoint(to), level), light);
        let tile = Surface::Worn.tile_metres();
        face.quad(mesh, corners, (tile, Vec2::new(from, y)), tint);
    }
}

/// A brick: its face, a little turned to one side or the other and round at
/// its edges, and the shadow side of one that stands proud of the others.
fn brick(
    face: &Face,
    y: f32,
    ((from, to), by): (Span, f32),
    rng: &mut DetRng,
    mesh: &mut MeshBuffer,
) {
    let half = (COURSE - JOINTS.0) * 0.5;
    let lost = if rng.unit() < LOST.0 { LOST.1 } else { 0.0 };
    let stands = rng.range(-0.4, 1.0) * UNEVEN.0;
    // Never as far back as the mortar.
    let out = by + stands.max(0.004 - BEHIND) - lost * 0.2;
    let mut corner = |x: f32, y: f32| {
        let (dx, dy) = (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
        Vec2::new(x + dx * UNEVEN.1, y + dy * UNEVEN.1)
    };
    let plan = [
        corner(from, y - half),
        corner(to, y - half),
        corner(to, y + half),
        corner(from, y + half),
    ];
    let seen = face.shade(from.midpoint(to), y);
    let tint = shade(fired(rng, seen), if lost > 0.0 { 0.72 } else { 1.0 });
    let place = Vec2::new(rng.unit(), rng.unit());
    let tile = Surface::Worn.tile_metres();
    let front = plan.map(|point| face.at(point.x, point.y, out));
    // Its light: no two lie quite in the same plane, and none is flat.
    let lean = face.right() * rng.range(-0.09, 0.09) + Vec3::Y * rng.range(-0.07, 0.09);
    let along = face.right() * face.sign();
    let uvs = plan.map(|point| Vec2::new(point.x - from, y - point.y) / tile + place);
    let made: [u32; 4] = std::array::from_fn(|at| {
        let aside = if at == 1 || at == 2 {
            ROUND.0
        } else {
            -ROUND.0
        };
        let (above, light) = if at < 2 {
            (-ROUND.2, 0.86)
        } else {
            (ROUND.1, 1.0)
        };
        let normal = face.normal() + lean + along * aside + Vec3::Y * above;
        let tint = shade(tint, light * rng.range(0.94, 1.06));
        mesh.vertex_along(front[at], (normal, face.right()), uvs[at], tint)
    });
    for third in [[0, 1, 2], [0, 2, 3]] {
        let [a, b, c] = face.wound(third).map(|at: usize| made[at]);
        mesh.face(a, b, c);
    }
    if stands > PROUD {
        let [a, b] = [plan[1], plan[0]];
        let deep = by - BEHIND - 0.002;
        let corners = [
            face.at(a.x, a.y, out),
            face.at(b.x, b.y, out),
            face.at(b.x, b.y, deep),
            face.at(a.x, a.y, deep),
        ];
        face.quad(mesh, corners, (tile, place), shade(tint, UNDER));
    }
}

/// A brick with its own outline: around an arch, on edge in a band. Its two
/// faces and its sides.
pub(super) fn on_its_own(wall: &OldWall, stone: &Stone, rng: &mut DetRng, mesh: &mut MeshBuffer) {
    let count = stone.outline.len();
    let middle = stone.outline.iter().sum::<Vec2>() / count as f32;
    let (front, back) = stone.depth;
    let along = to_world(wall.along(), 0.0);
    let out = to_world(wall.towards(), 0.0);
    let at = |place: Vec2, deep: f32| to_world(wall.place(place.x, deep), place.y);
    let tint = fired(rng, stone.shade);
    let tile = Surface::Worn.tile_metres();
    let from = Vec2::new(rng.unit(), rng.unit());
    let corners: Vec<Vec2> = stone
        .outline
        .iter()
        .map(|corner| {
            let moved = Vec2::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
            *corner + moved * UNEVEN.1
        })
        .collect();
    for (depth, sign) in [(front, 1.0), (back, -1.0_f32)] {
        let rim: Vec<u32> = corners
            .iter()
            .map(|&corner| {
                let away = (corner - middle).normalize_or_zero() * ROUND.1;
                let normal = out * sign + along * away.x + Vec3::Y * away.y;
                let tint = shade(tint, rng.range(0.9, 1.05));
                let uv = corner / tile + from;
                mesh.vertex_along(at(corner, depth), (normal, along), uv, tint)
            })
            .collect();
        for corner in 1..count - 1 {
            let (second, third) = if sign > 0.0 {
                (corner, corner + 1)
            } else {
                (corner + 1, corner)
            };
            mesh.face(rim[0], rim[second], rim[third]);
        }
    }
    for index in 0..count {
        let (a, b) = (corners[index], corners[(index + 1) % count]);
        // The outline turns to the left: what runs to the right looks down.
        let light = if b.x > a.x { UNDER } else { 0.85 };
        let sides = [at(b, front), at(a, front), at(a, back), at(b, back)];
        let (long, deep) = (a.distance(b) / tile, (front - back) / tile);
        let uvs = [(0.0, 0.0), (long, 0.0), (long, deep), (0.0, deep)];
        let uvs = uvs.map(|(u, v)| Vec2::new(u, v) + from);
        mesh.quad(sides, uvs, shade(tint, light));
    }
}

/// The inside of a hole: four sides and, if it ends, what is dark at its end.
fn hole(face: &Face, pit: &Pit, rng: &mut DetRng, mesh: &mut MeshBuffer) {
    let ((left, right), (low, high)) = (pit.across, pit.up);
    let through = || {
        let bodies = face.wall.masses().iter();
        let (x, y) = pit.middle();
        let there = bodies.filter(|body| {
            let spans = across(&body.outline, y);
            spans.iter().any(|(from, to)| (*from..*to).contains(&x))
        });
        let back = there.map(|body| body.depth.1).fold(face.plane, f32::min);
        (face.plane - back).max(0.05)
    };
    // One that goes through is drawn once, from the front.
    if pit.deep.is_none() && face.side == Side::Back {
        return;
    }
    let deep = -pit.deep.unwrap_or_else(through);
    let corners = [(left, low), (right, low), (right, high), (left, high)];
    let seen = face.shade(left.midpoint(right), low.midpoint(high));
    let tile = Surface::Worn.tile_metres();
    let by = face.relief(left.midpoint(right), low.midpoint(high));
    for at in 0..4 {
        let ((ax, ay), (bx, by_)) = (corners[(at + 1) % 4], corners[at]);
        let sides = [
            face.at(ax, ay, by),
            face.at(ax, ay, deep),
            face.at(bx, by_, deep),
            face.at(bx, by_, by),
        ];
        let tint = shade(fired(rng, seen), 0.42);
        face.quad(mesh, sides, (tile, Vec2::splat(rng.unit())), tint);
    }
    if pit.deep.is_some() {
        let end = corners.map(|(x, y)| face.at(x, y, deep));
        let tint = [0.3 * DARK, 0.24 * DARK, 0.2 * DARK, 1.0];
        face.quad(mesh, end, (tile, Vec2::ZERO), tint);
    }
}

/// Where a body ends: its two ends, its top and what looks down, course by
/// course, as thick as it is.
pub(super) fn edges(wall: &OldWall, mass: &Mass, rng: &mut DetRng, heap: &mut Heap) {
    let whole = |course: i32| body_at(wall, mass, middle(course));
    let (front, back) = mass.depth;
    let lined = |y: f32| -> Vec<Span> {
        let stones = wall.stones().iter();
        stones
            .filter(|stone| stone.depth.0.min(front) - stone.depth.1.max(back) > AGAINST)
            .flat_map(|stone| across(&stone.outline, y))
            .collect()
    };
    let beside = beside_of(wall, mass);
    if broken(mass) || mass.edges == Dressing::Hidden {
        // No course to end: a broken core, drawn with its faces.
        return;
    }
    let mut slab = Slab {
        wall,
        mass,
        rng,
        heap,
    };
    for course in courses(&mass.outline) {
        let here = whole(course);
        let (low, high) = (course as f32 * COURSE, (course + 1) as f32 * COURSE);
        let stones: Vec<Span> = lined(middle(course))
            .into_iter()
            .map(|(from, to)| (from - LEFTOVER, to + LEFTOVER))
            .collect();
        for &(from, to) in &here {
            for (x, right) in [(from, false), (to, true)] {
                let faced = stones.iter().any(|(a, b)| (*a..*b).contains(&x));
                let outwards = if right { x + 0.02 } else { x - 0.02 };
                if !faced {
                    slab.end((x, right), (low, high), &beside(outwards, middle(course)));
                }
            }
        }
        for (up, other) in [(true, whole(course + 1)), (false, whole(course - 1))] {
            let spans = without(&without(&here, &other), &stones);
            for span in spans.into_iter().filter(|(a, b)| b - a > 0.02) {
                slab.level(span, if up { high } else { low }, up);
            }
        }
    }
}

/// What of the thickness of a body is against another one, just beside a
/// place: there nothing is seen.
fn beside_of<'a>(wall: &'a OldWall, mass: &'a Mass) -> impl Fn(f32, f32) -> Vec<Span> + 'a {
    move |x, y| {
        let others = wall
            .masses()
            .iter()
            // One that broke ends a little before its outline.
            .filter(|body| !std::ptr::eq(*body, mass) && !broken(body));
        others
            .filter(|body| {
                let spans = body_at(wall, body, y);
                spans.iter().any(|(from, to)| (*from..*to).contains(&x))
            })
            .map(|body| (body.depth.1, body.depth.0))
            .collect()
    }
}

/// A body whose edges are being laid.
struct Slab<'a> {
    wall: &'a OldWall,
    mass: &'a Mass,
    rng: &'a mut DetRng,
    heap: &'a mut Heap,
}

impl Slab<'_> {
    fn at(&self, x: f32, y: f32, out: f32) -> Vec3 {
        to_world(self.wall.place(x, out), y)
    }

    /// What a piece of an edge is made of there: its mesh and its colour.
    fn dressed(&mut self, x: f32, y: f32, out: f32) -> (&mut MeshBuffer, Tint, f32) {
        let (front, back) = self.mass.depth;
        // From the colour of one face to that of the other.
        let share = ((front - out) / (front - back)).clamp(0.0, 1.0);
        let [one, other] = [Side::Front, Side::Back]
            .map(|side| Face::new(self.wall, self.mass, side, self.wall.id().0).shade(x, y));
        let between = |a: f32, b: f32| a + (b - a) * share;
        let shade = Shade {
            light: between(one.light, other.light),
            warm: between(one.warm, other.warm),
        };
        match self.mass.edges {
            Dressing::Bricks | Dressing::Far | Dressing::Hidden => (
                &mut self.heap.brick,
                fired(self.rng, shade),
                Surface::Worn.tile_metres(),
            ),
            // Among the lumps of mortar the bricks that broke with them.
            Dressing::Pebbles | Dressing::Rough | Dressing::Coursed if self.rng.unit() < 0.42 => (
                &mut self.heap.brick,
                fired(self.rng, shade),
                Surface::Worn.tile_metres(),
            ),
            Dressing::Pebbles | Dressing::Rough | Dressing::Coursed => {
                let light = self.rng.range(0.82, 1.14) * self.mass.shade.light.min(1.4);
                let tint = toned(CORE, Shade { light, warm: 1.0 });
                (&mut self.heap.mortar, tint, Surface::Worn.tile_metres())
            }
            Dressing::Plaster => (
                &mut self.heap.plaster,
                toned(super::rubble::PLASTER, self.mass.shade),
                Surface::Plaster.tile_metres(),
            ),
        }
    }

    /// The end of a course, seen from the side: brick after brick through the
    /// thickness, but where another body is against it.
    fn end(&mut self, (x, right): (f32, bool), (low, high): Span, hidden: &[Span]) {
        let (front, back) = self.mass.depth;
        let away = if right { 1.0 } else { -1.0 };
        let sheet = |x: f32, (from, to): Span| {
            let corners = if right {
                [(from, low), (from, high), (to, high), (to, low)]
            } else {
                [(from, low), (to, low), (to, high), (from, high)]
            };
            corners.map(|(out, y)| (x, y, out))
        };
        for free in without(&[(back, front)], hidden) {
            if self.mass.edges == Dressing::Plaster {
                self.piece(sheet(x, free), 0.95);
                continue;
            }
            self.backing(sheet(x - away * SUNK, free));
            for span in laid(free, self.rng) {
                let x = x + self.rng.range(-0.8, 0.3) * SUNK * away;
                self.piece(sheet(x, span), 0.95);
            }
        }
    }

    /// What is seen of a course from above or from below.
    fn level(&mut self, (from, to): Span, y: f32, up: bool) {
        let (front, back) = self.mass.depth;
        let sheet = |y: f32, (left, right): Span, (far, near): Span| {
            let corners = if up {
                [(left, near), (right, near), (right, far), (left, far)]
            } else {
                [(left, far), (right, far), (right, near), (left, near)]
            };
            corners.map(|(x, out)| (x, y, out))
        };
        let sunk = if up { -SUNK } else { SUNK };
        if self.mass.edges == Dressing::Plaster {
            self.piece(
                sheet(y, (from, to), (back, front)),
                if up { 1.0 } else { UNDER },
            );
            return;
        }
        self.backing(sheet(y + sunk, (from, to), (back, front)));
        for across in laid((from, to), self.rng) {
            for deep in laid((back, front), self.rng) {
                let y = y + sunk * self.rng.unit() * 0.8;
                self.piece(sheet(y, across, deep), if up { 1.0 } else { UNDER });
            }
        }
    }

    /// The mortar under the pieces of an edge.
    fn backing(&mut self, corners: [(f32, f32, f32); 4]) {
        let world = corners.map(|(x, y, out)| self.at(x, y, out));
        let tile = Surface::Worn.tile_metres();
        let (long, high) = (
            world[0].distance(world[1]) / tile,
            world[1].distance(world[2]) / tile,
        );
        let uvs = [(0.0, 0.0), (long, 0.0), (long, -high), (0.0, -high)];
        let uvs = uvs.map(|(u, v)| Vec2::new(u, v));
        self.heap.mortar.quad(world, uvs, shade(CORE, 0.55));
    }

    /// One piece of an edge: a brick, or a lump of what the wall is made of.
    fn piece(&mut self, mut corners: [(f32, f32, f32); 4], light: f32) {
        let middle = corners.iter().fold((0.0, 0.0, 0.0), |sum, corner| {
            (
                sum.0 + corner.0 * 0.25,
                sum.1 + corner.1 * 0.25,
                sum.2 + corner.2 * 0.25,
            )
        });
        if matches!(self.mass.edges, Dressing::Pebbles | Dressing::Rough) {
            // Broken: no two corners where a brick would have them.
            for corner in &mut corners {
                corner.0 += self.rng.range(-1.0, 1.0) * BROKEN;
                corner.1 += self.rng.range(-1.0, 0.6) * BROKEN;
                corner.2 += self.rng.range(-1.0, 1.0) * BROKEN;
            }
        }
        let world = corners.map(|(x, y, out)| self.at(x, y, out));
        let from = Vec2::new(self.rng.unit(), self.rng.unit());
        let (mesh, [red, green, blue, all], tile) = self.dressed(middle.0, middle.1, middle.2);
        let (long, high) = (
            world[0].distance(world[1]) / tile,
            world[1].distance(world[2]) / tile,
        );
        let uvs = [(0.0, 0.0), (long, 0.0), (long, -high), (0.0, -high)];
        let uvs = uvs.map(|(u, v)| Vec2::new(u, v) + from);
        let tint = [red * light, green * light, blue * light, all];
        // Two thirds that may bend along their middle, each with its light.
        let [a, b, c, d] = world;
        let [ua, ub, uc, ud] = uvs;
        mesh.triangle([a, b, c], [ua, ub, uc], tint);
        mesh.triangle([a, c, d], [ua, uc, ud], tint);
    }
}
