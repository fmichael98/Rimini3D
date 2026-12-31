//! A wall of dressed stone, block by block: courses as high as they were
//! read on the photographs, each block of its own length, its own shade and
//! its own piece of the marble, with a fine joint cut around it. Arches are
//! cut out of the courses: the blocks beside them end on the curve.

use glam::{Vec2, Vec3};
use rimini_domain::basilica::Round;
use rimini_domain::math::{PI, sin_cos};
use rimini_domain::rng::DetRng;

use super::Span;
use super::kit::{flat, marble};
use crate::arcade::moulding::ears;
use crate::mesh::{MeshBuffer, Tint, shade};
use crate::monuments::{Frame, facing};

/// How far an edge of a block is cut back, across it and into the wall.
const JOINT: Span = (0.0045, 0.009);
/// The shade of a joint against that of its stone, from one that has lost
/// its mortar to one that still has it.
const DARK: Span = (0.6, 1.02);
/// How many straight pieces the end of a block on a curve has.
const TURNS: u8 = 4;
/// How near to the edge of an arch a joint may be.
const NEAR: f32 = 0.18;

/// Who lays the blocks of a wall.
pub(super) struct Mason<'a> {
    pub(super) frame: &'a Frame,
    /// How far out of the frame the face of the wall is.
    pub(super) z: f32,
    pub(super) stone: Tint,
    pub(super) rng: DetRng,
}

/// A corner of the outline of a block, and whether what goes from it to the
/// next one is hidden under the band of an arch.
type Corner = (f32, f32, bool);

/// The end of a block: straight, or on the curve of an arch.
#[derive(Clone, Copy)]
enum End<'a> {
    At(f32),
    On(&'a Round),
}

impl Mason<'_> {
    /// The shade of a block: most are alike, some whiter, some greyer, a few
    /// a warm cream.
    pub(super) fn tone(&mut self) -> Tint {
        let light = match self.rng.unit() {
            chance if chance < 0.09 => self.rng.range(0.8, 0.87),
            chance if chance > 0.93 => self.rng.range(1.03, 1.07),
            _ => self.rng.range(0.89, 1.02),
        };
        // Some lean to rose, some to cream, a few are white and cold.
        let (green, blue) = match self.rng.unit() {
            chance if chance < 0.16 => (0.955, 0.93),
            chance if chance < 0.4 => (0.985, 0.9),
            chance if chance > 0.88 => (1.01, 1.04),
            _ => (0.995, self.rng.range(0.94, 1.0)),
        };
        let [r, g, b, a] = shade(self.stone, light);
        [r, g * green, b * blue, a]
    }

    /// A block with an outline of any shape, counter-clockwise for who looks
    /// at it.
    pub(super) fn block(&mut self, mesh: &mut MeshBuffer, outline: &[Corner], tint: Tint) {
        let count = outline.len();
        if count < 3 {
            return;
        }
        let first = mesh.uvs.len();
        let point = |at: usize| Vec2::new(outline[at % count].0, outline[at % count].1);
        let inner: Vec<Span> = (0..count)
            .map(|at| {
                let (before, here, after) = (point(at + count - 1), point(at), point(at + 1));
                let inwards = |way: Vec2| way.normalize_or(Vec2::X).perp();
                let (a, b) = (inwards(here - before), inwards(after - here));
                let moved = here + (a + b) / (1.0 + a.dot(b)).max(0.3) * JOINT.0;
                (moved.x, moved.y)
            })
            .collect();
        let (frame, face) = (self.frame, self.z);
        let on = |(x, y): Span, z: f32| frame.at(x, y, z);
        for [a, b, c] in ears(&inner) {
            let corners = [a, b, c].map(|at| on(inner[at], face));
            facing(mesh, corners, frame.z, frame.x, marble(), tint);
        }
        let open = self.rng.unit();
        let joint = shade(tint, DARK.0 + (DARK.1 - DARK.0) * open.sqrt());
        for at in 0..count {
            let next = (at + 1) % count;
            if outline[at].2 {
                continue;
            }
            let (a, b) = (point(at), point(next));
            let rim = |p: Vec2| on((p.x, p.y), face - JOINT.1);
            let corners = [rim(a), rim(b), on(inner[next], face), on(inner[at], face)];
            let way = b - a;
            let out = frame.x * way.y - Vec3::Y * way.x;
            let toward = frame.z + out.normalize_or(Vec3::ZERO);
            flat(mesh, &corners, (toward, frame.x), marble(), joint);
        }
        // A piece of the marble that is this block's only.
        let shift = [self.rng.unit(), self.rng.unit()];
        for uv in &mut mesh.uvs[first..] {
            uv[0] += shift[0];
            uv[1] += shift[1];
        }
    }

    /// A rectangular block of the usual shade.
    pub(super) fn slab(&mut self, mesh: &mut MeshBuffer, x: Span, y: Span) {
        let tint = self.tone();
        self.block(mesh, &straight(x, y), tint);
    }

    /// Joints along a course: blocks from `least` to `most` metres long.
    fn joints(&mut self, across: Span, (least, most): Span) -> Vec<f32> {
        let mut joints = Vec::new();
        let mut x = across.0 + self.rng.range(least * 0.5, most);
        while x < across.1 - least * 0.6 {
            joints.push(x);
            x += self.rng.range(least, most);
        }
        joints
    }

    /// Courses from level to level, with joints where they come.
    pub(super) fn courses(
        &mut self,
        mesh: &mut MeshBuffer,
        across: Span,
        levels: &[f32],
        lengths: Span,
        holes: &[Round],
    ) {
        for up in levels.windows(2) {
            let joints = self.joints(across, lengths);
            self.course(mesh, across, (up[0], up[1]), &joints, holes);
        }
    }

    /// One course between two levels, with these joints, cut by the arches
    /// it meets.
    pub(super) fn course(
        &mut self,
        mesh: &mut MeshBuffer,
        across: Span,
        up: Span,
        joints: &[f32],
        holes: &[Round],
    ) {
        let open = |hole: &&Round| {
            let half = hole.half_at(up.0, 0.0);
            half > 0.02 && hole.axis - half < across.1 && hole.axis + half > across.0
        };
        let holes: Vec<&Round> = holes.iter().filter(open).collect();
        // An arch that is still open at the top of the course parts it; one
        // that closes in it is cut out of the block over its crown.
        let mut from = End::At(across.0);
        let mut runs = Vec::new();
        for &hole in &holes {
            if hole.half_at(up.1, 0.0) > 0.02 {
                runs.push((from, End::On(hole)));
                from = End::On(hole);
            }
        }
        runs.push((from, End::At(across.1)));
        let clear = |x: f32| {
            holes
                .iter()
                .all(|hole| (x - hole.axis).abs() > hole.half_at(up.0, 0.0) + NEAR)
        };
        for (left, right) in runs {
            let start = match left {
                End::At(x) => x,
                End::On(hole) => hole.axis + hole.half_at(up.0, 0.0),
            };
            let stop = match right {
                End::At(x) => x,
                End::On(hole) => hole.axis - hole.half_at(up.0, 0.0),
            };
            let mut near = left;
            let between = joints
                .iter()
                .filter(|&&x| x > start + NEAR && x < stop - NEAR && clear(x));
            for &x in between {
                self.piece(mesh, (near, End::At(x)), up, &holes);
                near = End::At(x);
            }
            self.piece(mesh, (near, right), up, &holes);
        }
    }

    /// A block between two ends, with the crowns it goes over cut out of it.
    fn piece(
        &mut self,
        mesh: &mut MeshBuffer,
        (left, right): (End, End),
        up: Span,
        holes: &[&Round],
    ) {
        let mut outline: Vec<Corner> = Vec::new();
        let start = match left {
            End::At(x) => x,
            End::On(hole) => hole.axis + hole.half_at(up.0, 0.0),
        };
        let stop = match right {
            End::At(x) => x,
            End::On(hole) => hole.axis - hole.half_at(up.0, 0.0),
        };
        outline.push((start, up.0, false));
        for hole in holes {
            let half = hole.half_at(up.0, 0.0);
            let closes = hole.half_at(up.1, 0.0) <= 0.02;
            if closes && hole.axis - half > start && hole.axis + half < stop {
                outline.extend(crown(hole, up.0));
            }
        }
        let climb = |hole: &Round, side: f32| -> Vec<Span> {
            (0..=TURNS)
                .map(|turn| {
                    let y = up.0 + (up.1 - up.0) * f32::from(turn) / f32::from(TURNS);
                    (hole.axis + side * hole.half_at(y, 0.0), y)
                })
                .collect()
        };
        match right {
            End::At(x) => outline.extend([(x, up.0, false), (x, up.1, false)]),
            End::On(hole) => {
                let side = climb(hole, -1.0);
                let last = side.len() - 1;
                outline.extend(side.iter().enumerate().map(|(at, p)| (p.0, p.1, at < last)));
            }
        }
        match left {
            End::At(x) => outline.push((x, up.1, false)),
            End::On(hole) => {
                let side = climb(hole, 1.0);
                // Down the curve, back to where the outline starts.
                outline.extend(side.iter().skip(1).rev().map(|p| (p.0, p.1, true)));
            }
        }
        let tint = self.tone();
        self.block(mesh, &outline, tint);
    }
}

/// The outline of a rectangular block.
pub(super) fn straight(x: Span, y: Span) -> [Corner; 4] {
    [
        (x.0, y.0, false),
        (x.1, y.0, false),
        (x.1, y.1, false),
        (x.0, y.1, false),
    ]
}

/// The curve of an arch over a level, from left to right: the last of its
/// points is where the straight foot of the block goes on.
fn crown(hole: &Round, level: f32) -> Vec<Corner> {
    const STEPS: u8 = 8;
    let over = ((level - hole.springing) / hole.radius).clamp(0.0, 1.0);
    let start = rimini_domain::math::asin(over);
    (0..=STEPS)
        .map(|step| {
            let turn = PI - start - (PI - 2.0 * start) * f32::from(step) / f32::from(STEPS);
            let (sin, cos) = sin_cos(turn);
            let height = (hole.springing + hole.radius * sin).max(level);
            (hole.axis + hole.radius * cos, height, step < STEPS)
        })
        .collect()
}

/// What an arch leaves of a rectangle: what is inside of it between two
/// joints and two levels, counter-clockwise; nothing where it does not reach.
pub(super) fn inside(arch: &Round, across: Span, up: Span) -> Vec<Corner> {
    const STEPS: u8 = 36;
    let mut outline: Vec<Span> = vec![(arch.axis + arch.radius, up.0 - 1.0)];
    outline.extend((0..=STEPS).map(|step| {
        let (sin, cos) = sin_cos(PI * f32::from(step) / f32::from(STEPS));
        (
            arch.axis + arch.radius * cos,
            arch.springing + arch.radius * sin,
        )
    }));
    outline.push((arch.axis - arch.radius, up.0 - 1.0));
    for keep in [
        &(|p: Span| p.0 - across.0) as &dyn Fn(Span) -> f32,
        &|p: Span| across.1 - p.0,
        &|p: Span| p.1 - up.0,
        &|p: Span| up.1 - p.1,
    ] {
        outline = cut(&outline, keep);
    }
    outline.dedup_by(|next, last| (next.0 - last.0).abs() + (next.1 - last.1).abs() < 1e-3);
    // Points in the middle of a straight side add nothing.
    let count = outline.len();
    (0..count)
        .filter(|&at| {
            let p = |i: usize| Vec2::new(outline[i % count].0, outline[i % count].1);
            let (a, b, c) = (p(at + count - 1), p(at), p(at + 1));
            (b - a).perp_dot(c - b).abs() > 1e-6
        })
        .map(|at| (outline[at].0, outline[at].1, false))
        .collect()
}

/// What of a convex outline is on the good side of a line: where `keep` is
/// not negative.
pub(super) fn cut(points: &[Span], keep: &dyn Fn(Span) -> f32) -> Vec<Span> {
    let mut left = Vec::with_capacity(points.len() + 2);
    for at in 0..points.len() {
        let (a, b) = (points[at], points[(at + 1) % points.len()]);
        let (from, to) = (keep(a), keep(b));
        if from >= 0.0 {
            left.push(a);
        }
        if (from > 0.0 && to < 0.0) || (from < 0.0 && to > 0.0) {
            let part = from / (from - to);
            left.push((a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part));
        }
    }
    left
}
