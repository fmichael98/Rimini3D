//! What stands over the cornice of the front since the work stopped: two
//! slopes of wall with a round slab each, the stumps of the upper order with
//! their tops of bare brick, and between them, further back, the gable of
//! the brick church with its window and its cross.

use glam::Vec3;
use rimini_domain::math::{PI, sin_cos};

use super::kit::{boxed, bricks, edge, flat, marble, oblong, old_bricks, plate, upright};
use super::stones::Mason;
use super::{IRON, NIGHT, Parts, Site, Span, TILES};
use crate::arcade::moulding::{Bed, sweep};
use crate::mesh::{Surface, shade};
use crate::turned::bar;

/// The courses over the cornice, as they are on both sides.
const LEVELS: [f32; 17] = [
    14.65, 14.95, 15.42, 15.9, 16.34, 16.82, 17.3, 17.74, 18.22, 18.74, 19.32, 19.82, 20.32, 20.7,
    21.25, 21.77, 22.12,
];
/// Where the blocks of each course of the slopes meet, from the second one
/// up: on the left, on the right.
const LEFT: [&[f32]; 10] = [
    &[
        -14.5, -13.85, -13.35, -12.1, -11.1, -9.95, -8.75, -7.85, -6.6,
    ],
    &[-14.15, -11.8, -9.7, -7.4],
    &[-12.2, -10.6, -9.25, -8.25, -7.4],
    &[-12.4, -11.35, -10.25, -9.6, -7.2],
    &[-11.0, -10.0, -7.8],
    &[-10.15, -8.8, -7.5, -7.0],
    &[-8.9, -8.6, -7.15],
    &[],
    &[-7.2],
    &[],
];
const RIGHT: [&[f32]; 10] = [
    &[6.5, 7.85, 11.0, 12.6, 13.45, 14.7],
    &[5.7, 7.6, 9.7, 11.4, 13.75],
    &[6.75, 8.2, 9.3, 10.45, 11.2, 12.15],
    &[6.05, 8.2, 9.25, 11.75],
    &[5.7, 7.55, 9.8, 10.7],
    &[5.95, 7.35, 8.4, 9.85],
    &[7.25, 7.85],
    &[5.7, 7.55],
    &[5.7],
    &[6.35],
];
/// The pilasters of the upper order: half how wide, how far out.
pub(super) const PILASTER: Span = (0.43, 0.48);
/// From the axis to the inner edge of a stump, and how deep it turns back
/// there before the narrow strip beside the old gable.
const INNER: (f32, f32, f32) = (3.5, 1.41, 0.38);
/// How far back the stumps go in all.
const DEPTH: f32 = 2.7;
/// How far under the top of a stump its brick shows.
const BARE: f32 = 0.42;

impl Site<'_> {
    /// Everything over the cornice of the front.
    pub(super) fn unfinished(&self, parts: &mut Parts) {
        let over = &self.measures.unfinished;
        self.slope(parts, -1.0);
        self.slope(parts, 1.0);
        for (hand, top) in [(-1.0, over.stumps.0), (1.0, over.stumps.1)] {
            self.stump(parts, hand, top);
            self.pilaster(parts, hand, top);
        }
        self.gable(parts);
    }

    /// One of the two slopes, block by block, with its coping of tiles and
    /// its back.
    fn slope(&self, parts: &mut Parts, hand: f32) {
        let over = &self.measures.unfinished;
        let half = self.measures.shell.half;
        let foot = self.measures.heights.entablature[3];
        let (inner, high) = over.high;
        let fall = (high - over.low) / (half - inner);
        // How far from the axis the slope is at a height.
        let edge_at = |y: f32| (half - (y - over.low).max(0.0) / fall).min(half);
        let column = self.measures.front.columns[if hand < 0.0 { 1 } else { 2 }].abs();
        let mut mason = Mason {
            frame: &self.frame,
            z: 0.0,
            stone: self.stone,
            rng: self.chance(if hand < 0.0 { 0x51 } else { 0x52 }),
        };
        let mesh = &mut parts.marble;
        let mut levels = vec![foot];
        levels.extend(LEVELS.iter().filter(|level| **level < high - 0.05));
        levels.push(high);
        for (at, up) in levels.windows(2).enumerate() {
            // The joints read on the photographs begin at the third level.
            let written = if hand < 0.0 { &LEFT } else { &RIGHT };
            let joints: &[f32] = at
                .checked_sub(2)
                .and_then(|at| written.get(at))
                .copied()
                .unwrap_or(&[]);
            let (near, far) = (column * hand, |y: f32| edge_at(y) * hand);
            let mut cuts: Vec<f32> = vec![near];
            let limit = edge_at(up[1]).min(edge_at(up[0]));
            let mut between: Vec<f32> = joints
                .iter()
                .copied()
                .filter(|x| x.abs() > column + 0.1 && x.abs() < limit - 0.15)
                .collect();
            if at < 2 {
                between = [7.4_f32, 9.6, 11.3, 13.2]
                    .iter()
                    .map(|x| (x + 0.35 * at as f32) * hand)
                    .collect();
            }
            between.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
            cuts.extend(between);
            for pair in cuts.windows(2) {
                let (a, b) = (pair[0].min(pair[1]), pair[0].max(pair[1]));
                mason.slab(mesh, (a, b), (up[0], up[1]));
            }
            let last = cuts[cuts.len() - 1];
            let end = [
                (last, up[0]),
                (far(up[0]), up[0]),
                (far(up[1]), up[1]),
                (last, up[1]),
            ];
            let mut outline: Vec<(f32, f32, bool)> =
                end.iter().map(|&(x, y)| (x, y, false)).collect();
            if hand < 0.0 {
                outline.reverse();
            }
            let tone = mason.tone();
            mason.block(mesh, &outline, tone);
        }
        self.beside_the_pilaster(parts, hand, (inner, column, high));
        self.end_of_the_front(parts, hand);
        self.coping(parts, hand, (inner, high), (half, over.low));
    }

    /// The wall between a slope and its stump, beside the pilaster.
    fn beside_the_pilaster(
        &self,
        parts: &mut Parts,
        hand: f32,
        (inner, column, high): (f32, f32, f32),
    ) {
        let over = &self.measures.unfinished;
        let mesh = &mut parts.marble;
        let mut mason = Mason {
            frame: &self.frame,
            z: 0.0,
            stone: self.stone,
            rng: self.chance(if hand < 0.0 { 0x53 } else { 0x54 }),
        };
        let top = if hand < 0.0 {
            over.stumps.0 - 0.75
        } else {
            over.stumps.1 - BARE
        };
        let across = if hand < 0.0 {
            (-inner, -column)
        } else {
            (column, inner)
        };
        let mut y = high;
        while y < top - 0.05 {
            let next = LEVELS
                .iter()
                .copied()
                .find(|level| *level > y + 0.15)
                .unwrap_or(top)
                .min(top);
            mason.slab(mesh, across, (y, next));
            y = next;
        }
        let side = if hand < 0.0 {
            ((-inner, top), (-inner, high))
        } else {
            ((inner, high), (inner, top))
        };
        edge(
            mesh,
            &self.frame,
            side,
            (-DEPTH, 0.0),
            1.0,
            (marble(), shade(self.stone, 0.92)),
        );
    }

    /// The end of the wall, over the corner of the front.
    fn end_of_the_front(&self, parts: &mut Parts, hand: f32) {
        let half = self.measures.shell.half;
        let foot = self.measures.heights.entablature[3];
        let over = &self.measures.unfinished;
        let mesh = &mut parts.marble;
        let end = if hand < 0.0 {
            ((-half, over.low), (-half, foot))
        } else {
            ((half, foot), (half, over.low))
        };
        edge(
            mesh,
            &self.frame,
            end,
            (-0.6, 0.0),
            1.0,
            (marble(), shade(self.stone, 0.9)),
        );
    }

    /// The row of tiles on a slope, and the back of the wall under it.
    fn coping(&self, parts: &mut Parts, hand: f32, high: Span, low: Span) {
        let tile = Surface::RoofTiles.tile_metres();
        let count = 26_u8;
        let at = |part: f32| {
            (
                high.0 + (low.0 - high.0) * part,
                high.1 + (low.1 - high.1) * part,
            )
        };
        for piece in 0..count {
            let (a, b) = (
                at(f32::from(piece) / f32::from(count)),
                at(f32::from(piece + 1) / f32::from(count)),
            );
            // Each tile lies on the next one down: a small step at its end.
            let corners = [
                self.frame.at(a.0 * hand, a.1 + 0.03, 0.07),
                self.frame.at(b.0 * hand, b.1 + 0.09, 0.07),
                self.frame.at(b.0 * hand, b.1 + 0.09, -0.62),
                self.frame.at(a.0 * hand, a.1 + 0.03, -0.62),
            ];
            let tone = shade(TILES, [0.7, 0.82, 0.62, 0.76][usize::from(piece % 4)]);
            flat(
                &mut parts.tiles,
                &corners,
                (Vec3::Y, self.frame.z),
                tile,
                tone,
            );
            let mut face = vec![
                (a.0 * hand, a.1 - 0.03),
                (b.0 * hand, b.1 - 0.03),
                (b.0 * hand, b.1 + 0.09),
                (a.0 * hand, a.1 + 0.03),
            ];
            if hand < 0.0 {
                face.reverse();
            }
            upright(
                &mut parts.tiles,
                &self.frame,
                &face,
                0.07,
                tile,
                shade(tone, 0.8),
            );
        }
        let foot = self.measures.heights.entablature[3];
        let back = [
            self.frame.at(high.0 * hand, foot, -0.6),
            self.frame.at(low.0 * hand, foot, -0.6),
            self.frame.at(low.0 * hand, low.1, -0.6),
            self.frame.at(high.0 * hand, high.1, -0.6),
        ];
        flat(
            &mut parts.brick,
            &back,
            (-self.frame.z, self.frame.x),
            bricks(),
            shade(self.brick, 0.9),
        );
    }

    /// A stump: its face between the pilaster and its inner edge, the side
    /// that turns back there, the strip beside the gable, its bare top.
    fn stump(&self, parts: &mut Parts, hand: f32, top: f32) {
        let foot = self.measures.heights.entablature[3];
        let (inner, back, strip) = INNER;
        let column = self.measures.front.columns[if hand < 0.0 { 1 } else { 2 }].abs();
        let mut mason = Mason {
            frame: &self.frame,
            z: 0.0,
            stone: self.stone,
            rng: self.chance(if hand < 0.0 { 0x61 } else { 0x62 }),
        };
        let mesh = &mut parts.marble;
        let stone_top = top - BARE;
        let across = if hand < 0.0 {
            (-column, -inner)
        } else {
            (inner, column)
        };
        let mut levels = vec![foot];
        levels.extend(LEVELS.iter().filter(|level| **level < stone_top - 0.15));
        levels.push(stone_top);
        for up in levels.windows(2) {
            mason.slab(mesh, across, (up[0], up[1]));
        }
        // The side of the stump that looks at the axis, with a long panel.
        let side = super::Frame {
            origin: self.frame.at(inner * hand, 0.0, 0.0),
            x: self.frame.z * hand,
            z: self.frame.x * -hand,
        };
        let run = |a: f32, b: f32| (a.min(b), a.max(b));
        let deep = run(0.0, -back * hand);
        mason.frame = &side;
        for up in levels.windows(2) {
            mason.slab(mesh, deep, (up[0], up[1]));
        }
        let panel = (deep.0 + 0.22, deep.1 - 0.22);
        for step in 0..9_u8 {
            // Cups and leaves one over the other, as candlesticks are carved.
            let y = foot + 1.2 + f32::from(step) * 0.52;
            if y > stone_top - 1.6 {
                break;
            }
            let middle = f32::midpoint(panel.0, panel.1);
            let wide = if step % 2 == 0 { 0.2 } else { 0.11 };
            let cup = [
                (middle - wide * 0.4, y),
                (middle + wide * 0.4, y),
                (middle + wide, y + 0.36),
                (middle - wide, y + 0.36),
            ];
            plate(
                mesh,
                &side,
                &cup,
                (0.0, 0.03),
                marble(),
                shade(self.stone, 0.95),
            );
        }
        // The strip beside the gable, lower and further back.
        let gable = self.measures.unfinished.gable.0;
        let low = if hand < 0.0 { top - 0.05 } else { top - 1.75 };
        let x = run(inner * hand, (inner - strip) * hand);
        boxed(
            mesh,
            &self.frame,
            (x, (foot, low), (-gable - 0.05, -back)),
            marble(),
            shade(self.stone, 0.95),
        );
        self.cap(parts, x, low, (-gable - 0.05, -back + 0.02));
        if hand > 0.0 {
            // The capital of the inner pilaster, that goes round the corner.
            let y = top - 1.42;
            let path = [(4.05, -0.05), (4.05, 0.0), (inner, 0.0), (inner, -back)];
            let profile = [
                (0.0, 0.0),
                (0.05, 0.04),
                (0.1, 0.14),
                (0.24, 0.24),
                (0.26, 0.42),
                (0.0, 0.44),
            ];
            sweep(
                &mut parts.marble,
                &Bed::level(&self.frame, y),
                &path,
                &profile,
                false,
                shade(self.stone, 0.97),
            );
            let over = (
                (inner - 0.02, inner + 0.55),
                (y + 0.44, y + 1.0),
                (-back, 0.05),
            );
            boxed(
                &mut parts.marble,
                &self.frame,
                over,
                marble(),
                shade(self.stone, 0.9),
            );
        }
        self.bare(parts, hand, top);
    }

    /// The brick on top of a stump and behind it.
    fn bare(&self, parts: &mut Parts, hand: f32, top: f32) {
        let foot = self.measures.heights.entablature[3];
        let over = &self.measures.unfinished;
        let inner = INNER.0;
        // On the left the brick is only over the inner half.
        let outer = if hand < 0.0 {
            self.measures.front.columns[1].abs()
        } else {
            over.high.0 - 0.38
        };
        let x = ((inner + 0.03) * hand, outer * hand);
        let x = (x.0.min(x.1), x.0.max(x.1));
        let red = [
            self.brick[0] * 0.98,
            self.brick[1] * 0.72,
            self.brick[2] * 0.6,
            1.0,
        ];
        let low = top - BARE;
        boxed(
            &mut parts.brick,
            &self.frame,
            (x, (low, top), (-DEPTH, -0.02)),
            bricks(),
            red,
        );
        self.cap(parts, (x.0 - 0.03, x.1 + 0.03), top, (-DEPTH, 0.0));
        let wide = (inner * hand, over.high.0 * hand);
        let wide = (wide.0.min(wide.1), wide.0.max(wide.1));
        let tall = if hand < 0.0 {
            over.stumps.0 - 0.75
        } else {
            low
        };
        self.cap(parts, wide, tall.min(low), (-DEPTH, 0.0));
        // Its back and the side behind the return, of the same brick.
        let back = [(wide.0, foot), (wide.1, foot), (wide.1, low), (wide.0, low)]
            .map(|(x, y)| self.frame.at(x, y, -DEPTH));
        flat(
            &mut parts.brick,
            &back,
            (-self.frame.z, self.frame.x),
            bricks(),
            red,
        );
        let behind = [
            (-INNER.1, foot),
            (-DEPTH, foot),
            (-DEPTH, top),
            (-INNER.1, top),
        ]
        .map(|(z, y)| self.frame.at(inner * hand, y, z));
        flat(
            &mut parts.brick,
            &behind,
            (self.frame.x * -hand, self.frame.z),
            bricks(),
            red,
        );
    }

    /// A pilaster of the upper order: its block, its base black with moss,
    /// its fluted shaft in pieces.
    fn pilaster(&self, parts: &mut Parts, hand: f32, top: f32) {
        let axis = self.measures.front.columns[if hand < 0.0 { 1 } else { 2 }];
        let foot = self.measures.heights.entablature[3];
        let (half, out) = PILASTER;
        let frame = &self.frame;
        let mesh = &mut parts.marble;
        let block = (axis - half - 0.16, axis + half + 0.16);
        // Its block is of three stones, and of two older ones behind them.
        let split = axis + 0.3 * half * hand;
        for (x, y, z, light) in [
            ((block.0 - 0.16, block.1 + 0.16), (0.0, 0.72), 0.06, 0.74),
            (block, (0.0, 0.33), out + 0.13, 0.72),
            ((block.0, split - 0.004), (0.336, 1.02), out + 0.12, 0.95),
            ((split + 0.004, block.1), (0.336, 1.02), out + 0.11, 0.88),
        ] {
            let piece = (x, (foot + y.0, foot + y.1), (0.0, z));
            boxed(mesh, frame, piece, marble(), shade(self.stone, light));
        }
        // Moss gone dry on the mouldings where the rain stands.
        let mossy = [0.17, 0.142, 0.09, 1.0];
        let path = [
            (block.1 - 0.06, 0.0),
            (block.1 - 0.06, out + 0.06),
            (block.0 + 0.06, out + 0.06),
            (block.0 + 0.06, 0.0),
        ];
        let base = [
            (0.0, 0.0),
            (0.12, 0.0),
            (0.12, 0.09),
            (0.05, 0.13),
            (0.03, 0.2),
            (0.09, 0.24),
            (0.09, 0.31),
            (-0.06, 0.36),
        ];
        sweep(
            mesh,
            &Bed::level(frame, foot + 1.02),
            &path,
            &base,
            false,
            mossy,
        );
        let start = foot + 1.38;
        let joints: &[f32] = if hand < 0.0 {
            &[start, 16.4, 18.05, 18.45, 19.2]
        } else {
            &[start, 17.4, 17.62, 18.15, 19.8, 20.2, 22.05]
        };
        let mut rng = self.chance(if hand < 0.0 { 0x71 } else { 0x72 });
        let mut cuts = joints.to_vec();
        cuts.push(top);
        for pair in cuts.windows(2) {
            let tone = shade(self.stone, rng.range(0.88, 1.0));
            let shift = rng.range(-0.012, 0.012);
            fluted(mesh, frame, axis + shift, (pair[0], pair[1]), tone);
        }
        self.cap(
            parts,
            (axis - half - 0.01, axis + half + 0.01),
            top,
            (-0.4, out + 0.01),
        );
    }

    /// The gable of the brick church, its window, its tiles and its cross.
    fn gable(&self, parts: &mut Parts) {
        let (back, top, fall) = self.measures.unfinished.gable;
        let foot = self.measures.heights.entablature[3];
        let reach = INNER.0 - INNER.2 + 0.06;
        let brick = self.brick_as([1.18, 1.24, 1.18]);
        let window = ((-0.77, 0.9), (15.35, 18.11));
        let roof = |x: f32| top - fall * x.abs();
        let frame = &self.frame;
        let (left, right) = window.0;
        let (sill, head) = window.1;
        for piece in [
            vec![
                (-reach, foot),
                (left, foot),
                (left, roof(left)),
                (-reach, roof(reach)),
            ],
            vec![
                (right, foot),
                (reach, foot),
                (reach, roof(reach)),
                (right, roof(right)),
            ],
            vec![(left, foot), (right, foot), (right, sill), (left, sill)],
            vec![
                (left, head),
                (right, head),
                (right, roof(right)),
                (0.0, top),
                (left, roof(left)),
            ],
        ] {
            upright(&mut parts.old, frame, &piece, -back, old_bricks(), brick);
        }
        let hole = oblong(window.0, window.1);
        super::kit::edges(
            &mut parts.old,
            frame,
            &hole,
            (-back - 0.35, -back),
            -1.0,
            (old_bricks(), shade(brick, 0.7)),
        );
        upright(&mut parts.glass, frame, &hole, -back - 0.3, marble(), NIGHT);
        self.on_end(
            parts,
            (left - 0.16, right + 0.1),
            (head, head + 0.29),
            -back,
        );
        window_bars(parts, frame, (window.0, window.1), -back - 0.1);
        let tile = Surface::RoofTiles.tile_metres();
        for hand in [-1.0_f32, 1.0] {
            let edge_ = [(0.0, top + 0.02), (reach * hand, roof(reach) + 0.02)];
            let [a, b] = edge_;
            let over = [
                frame.at(a.0, a.1 + 0.07, -back + 0.1),
                frame.at(b.0, b.1 + 0.07, -back + 0.1),
                frame.at(b.0, b.1 + 0.07, -back - 0.6),
                frame.at(a.0, a.1 + 0.07, -back - 0.6),
            ];
            flat(
                &mut parts.tiles,
                &over,
                (Vec3::Y, frame.z),
                tile,
                shade(TILES, 0.7),
            );
            let front = [
                frame.at(a.0, a.1 - 0.02, -back + 0.1),
                frame.at(b.0, b.1 - 0.02, -back + 0.1),
                over[1],
                over[0],
            ];
            flat(
                &mut parts.tiles,
                &front,
                (frame.z, frame.x),
                tile,
                shade(TILES, 0.5),
            );
        }
        self.cross(parts, (0.0, top, -back - 0.3));
        // A last course of stone over the cornice, and the lead behind it.
        let course = LEVELS[0];
        let mut mason = Mason {
            frame,
            z: 0.0,
            stone: self.stone,
            rng: self.chance(0x7A57),
        };
        let across = (-INNER.0, INNER.0);
        mason.courses(&mut parts.marble, across, &[foot, course], (0.8, 1.9), &[]);
        self.cap(parts, across, course, (-back, 0.025));
    }

    /// A flat arch over a window: a row of bricks on end, each with its
    /// shade, that lean away from the middle a little.
    fn on_end(&self, parts: &mut Parts, x: Span, (low, high): Span, z: f32) {
        let mut rng = self.chance(0x1147);
        let middle = f32::midpoint(x.0, x.1);
        let mut at = x.0;
        while at < x.1 - 0.02 {
            let next = (at + rng.range(0.06, 0.07)).min(x.1);
            let lean = |x: f32| x + (x - middle) * 0.09;
            let top = high + rng.range(-0.012, 0.012);
            let brick = [
                (at + 0.004, low),
                (next - 0.004, low),
                (lean(next) - 0.004, top),
                (lean(at) + 0.004, top),
            ];
            let tone = shade(self.brick, rng.range(0.78, 1.06));
            plate(
                &mut parts.brick,
                &self.frame,
                &brick,
                (z, z + 0.012),
                bricks(),
                tone,
            );
            at = next;
        }
    }

    /// A stone knob and an iron cross on the tip of a gable.
    fn cross(&self, parts: &mut Parts, (x, y, z): (f32, f32, f32)) {
        let foot = self.frame.at(x, y, z);
        let up = |by: f32| foot + Vec3::Y * by;
        for (from, to, radii) in [
            (0.0, 0.2, (0.3, 0.26)),
            (0.2, 0.34, (0.2, 0.2)),
            (0.34, 0.5, (0.17, 0.04)),
        ] {
            bar(
                &mut parts.marble,
                up(from),
                up(to),
                radii,
                8,
                shade(self.stone, 0.72),
            );
        }
        bar(&mut parts.iron, up(0.45), up(1.95), (0.022, 0.018), 5, IRON);
        let arm = self.frame.x * 0.36;
        bar(
            &mut parts.iron,
            up(1.4) - arm,
            up(1.4) + arm,
            (0.018, 0.018),
            5,
            IRON,
        );
        for tip in [up(1.4) - arm, up(1.4) + arm, up(1.95)] {
            bar(
                &mut parts.iron,
                tip - Vec3::Y * 0.03,
                tip + Vec3::Y * 0.03,
                (0.035, 0.035),
                5,
                IRON,
            );
        }
    }
}

/// A flat pilaster between two levels: seven grooves with a flat edge
/// between one and the next.
fn fluted(
    mesh: &mut crate::mesh::MeshBuffer,
    frame: &super::Frame,
    axis: f32,
    up: Span,
    tint: crate::mesh::Tint,
) {
    const GROOVES: u8 = 7;
    let (half, out) = PILASTER;
    let step = half * 2.0 / f32::from(GROOVES);
    let mut line: Vec<Span> = vec![(axis - half, 0.0), (axis - half, out)];
    for groove in 0..GROOVES {
        let start = axis - half + step * f32::from(groove);
        for turn in 0..=4_u8 {
            let (sin, _) = sin_cos(PI * f32::from(turn) / 4.0);
            let across = 0.14 + 0.72 * f32::from(turn) / 4.0;
            line.push((start + step * across, out - sin * step * 0.36));
        }
    }
    line.extend([(axis + half, out), (axis + half, 0.0)]);
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let corners = [
            frame.at(a.0, up.0, a.1),
            frame.at(b.0, up.0, b.1),
            frame.at(b.0, up.1, b.1),
            frame.at(a.0, up.1, a.1),
        ];
        let toward = frame.x * (a.1 - b.1) + frame.z * (b.0 - a.0);
        let deep = out - f32::midpoint(a.1, b.1);
        let light = if deep > 0.01 && deep < 0.1 { 0.84 } else { 1.0 };
        flat(
            mesh,
            &corners,
            (toward, frame.x),
            marble(),
            shade(tint, light),
        );
    }
}

/// The iron of the window of the gable: five uprights that catch the light,
/// and the leads of its panes behind them.
fn window_bars(parts: &mut Parts, frame: &crate::monuments::Frame, (x, y): (Span, Span), z: f32) {
    let pale = [0.16, 0.155, 0.145, 1.0];
    for at in 1..6_u8 {
        let x = x.0 + (x.1 - x.0) * f32::from(at) / 6.0;
        let ends = (frame.at(x, y.0, z), frame.at(x, y.1, z));
        bar(&mut parts.iron, ends.0, ends.1, (0.013, 0.013), 4, pale);
    }
    for at in 1..9_u8 {
        let y = y.0 + (y.1 - y.0) * f32::from(at) / 9.0;
        let ends = (frame.at(x.0, y, z - 0.06), frame.at(x.1, y, z - 0.06));
        bar(&mut parts.iron, ends.0, ends.1, (0.012, 0.012), 4, IRON);
    }
}
