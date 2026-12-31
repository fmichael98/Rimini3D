//! Where the marble of the right flank stops, measured on a photograph taken
//! from the street behind: the brick laid later over its unfinished courses,
//! the old wall broken open on the end of it with the ends of the blocks
//! still sticking out, a tablet, a drain pipe; and around the corner the
//! wall of new brick with its side door, a tall window and a round one.

use glam::Vec3;
use rimini_domain::basilica::SIDE_STEPS;
use rimini_materials::Carving;

use super::flank::{Opening, pointed};
use super::kit::{boxed, bricks, edges, endless, flat, marble, oblong, oval, plate, ring, upright};
use super::{NIGHT, Parts, Site, Span};
use crate::mesh::{Surface, Tint, shade};
use crate::monuments::Frame;
use crate::turned::bar;

/// How far down the walls go where the street falls.
const ROOT: f32 = -1.4;
/// Up to where the old wall is bare and broken: smooth brick over it.
const BROKEN: f32 = 7.6;
/// The levels of the blocks that end on the corner, and how far each of them
/// still reaches over the end of the wall.
const TEETH: [(Span, f32); 17] = [
    ((-0.9, 0.36), 0.34),
    ((0.36, 0.95), 0.76),
    ((0.95, 1.2), 0.3),
    ((1.2, 1.62), 0.95),
    ((1.62, 2.1), 0.26),
    ((2.1, 2.5), 0.34),
    ((2.5, 2.98), 0.3),
    ((2.98, 3.46), 0.46),
    ((3.46, 4.0), 1.02),
    ((4.0, 4.5), 0.28),
    ((4.5, 5.0), 0.22),
    ((5.0, 5.36), 0.36),
    ((5.36, 5.78), 0.74),
    ((5.78, 6.06), 0.34),
    ((6.06, 6.52), 0.96),
    ((6.52, 7.1), 0.4),
    ((7.1, 7.6), 0.72),
];
/// The tablet: from where to where from the axis of the church, and up.
const TABLET: (Span, Span) = ((13.14, 14.31), (2.52, 3.43));
/// The drain pipe: how far from the axis, and how thick.
const PIPE: Span = (14.7, 0.062);
/// Copper gone grey, and the iron it runs into over the street.
const COPPER: Tint = [0.12, 0.125, 0.115, 1.0];
const RUST: Tint = [0.115, 0.066, 0.062, 1.0];
/// The brick over the unfinished courses, dusty and pale, against that of
/// the church.
const SMOOTH: [f32; 3] = [1.22, 1.62, 1.98];
/// The wood of the side door.
const OAK: Tint = [0.3, 0.178, 0.108, 1.0];
/// The side door, from the end of the marble: its two sides, the sill and
/// the head; how wide its frame is.
const DOOR: (Span, Span) = ((0.11, 1.7), (0.19, 3.16));
const FRAME: f32 = 0.3;
/// The tall window: its axis, half its width, its sill, where its head
/// starts to turn.
const WINDOW: (f32, f32, Span) = (4.03, 0.875, (4.7, 8.48));
/// The round one: its middle and its radius, and that of the glass.
const EYE: (Span, Span) = ((7.55, 10.45), (1.0, 0.8));

impl Site<'_> {
    /// The end of the marble of the right flank.
    pub(super) fn unfinished_end(&self, parts: &mut Parts) {
        self.laid_over(parts);
        let shell = &self.measures.shell;
        // The end of the wall, looked at from behind the church: `x` is how
        // far from the axis, the other way round.
        let end = Frame {
            origin: self.frame.at(0.0, 0.0, -shell.deep),
            x: -self.frame.x,
            z: -self.frame.z,
        };
        let (out, inner) = (shell.half, self.measures.old.half);
        let top = self.measures.heights.roof.0 - 0.02;
        let smooth = oblong((-out, -inner), (BROKEN - 0.05, top));
        let brick = self.brick_as(SMOOTH);
        upright(&mut parts.brick, &end, &smooth, 0.0, bricks(), brick);
        self.rubble(parts, &end, (-out, -inner), (ROOT, BROKEN));
        self.teeth(parts, &end, -out);
        self.tablet(parts, &end);
        self.pipe(parts, &end);
        self.under_the_eaves(parts);
        self.landing(parts);
    }

    /// The brick over the courses that were never laid.
    fn laid_over(&self, parts: &mut Parts) {
        let shell = &self.measures.shell;
        let wall = self.flank(1.0, shell.half);
        let top = self.measures.heights.roof.0 - 0.02;
        let brick = self.brick_as(SMOOTH);
        let mut low = BROKEN;
        while low < top - 0.01 {
            let high = (low + 0.46).min(top);
            // Behind the marble as far as the longest course of these.
            let from = self.stops(1.0, high) - 0.4;
            let from = if low < 10.7 {
                from.max(shell.deep - 3.6)
            } else {
                from
            };
            let piece = oblong((from, shell.deep), (low, high));
            upright(&mut parts.brick, &wall, &piece, -0.01, bricks(), brick);
            low = high;
        }
    }

    /// The ends of the blocks of the flank, rough where the next one was to
    /// be laid.
    fn teeth(&self, parts: &mut Parts, end: &Frame, corner: f32) {
        let mut rng = self.chance(0x7EE7);
        for ((low, high), reach) in TEETH {
            let out = rng.range(0.03, 0.14);
            let tone = shade(self.stone, rng.range(0.74, 0.96));
            // The face of the break is not even: three slants of it.
            let cut = [0.0, rng.range(0.3, 0.45), rng.range(0.6, 0.75), 1.0];
            let depth = [out, out + rng.range(-0.03, 0.05), out * 0.6, 0.02];
            for step in 0..3 {
                let x = (corner + reach * cut[step], corner + reach * cut[step + 1]);
                let (a, b) = (depth[step], depth[step + 1]);
                let gap = 0.006;
                let face = [
                    end.at(x.0, low + gap, a),
                    end.at(x.1, low + gap, b),
                    end.at(x.1, high - gap, b),
                    end.at(x.0, high - gap, a),
                ];
                let light = rng.range(0.86, 1.06);
                flat(
                    &mut parts.rough,
                    &face,
                    (end.z, end.x),
                    Surface::Sandstone.tile_metres(),
                    shade(tone, light),
                );
                for (level, way, dim) in [(high - gap, 1.0, 0.9), (low + gap, -1.0, 0.5)] {
                    let ledge = [
                        end.at(x.0, level, -0.07),
                        end.at(x.1, level, -0.07),
                        end.at(x.1, level, b),
                        end.at(x.0, level, a),
                    ];
                    let toward = (Vec3::Y * way, end.x);
                    flat(
                        &mut parts.marble,
                        &ledge,
                        toward,
                        marble(),
                        shade(tone, dim),
                    );
                }
            }
            let side = [
                end.at(corner + reach, low, -0.07),
                end.at(corner + reach, low, depth[3]),
                end.at(corner + reach, high, depth[3]),
                end.at(corner + reach, high, -0.07),
            ];
            flat(
                &mut parts.marble,
                &side,
                (end.x, end.z),
                marble(),
                shade(tone, 0.7),
            );
            // Its side on the street goes on from the flank.
            let street = [
                end.at(corner, low, 0.0),
                end.at(corner, low, out),
                end.at(corner, high, out),
                end.at(corner, high, 0.0),
            ];
            flat(&mut parts.marble, &street, (-end.x, end.z), marble(), tone);
        }
    }

    /// The marble tablet on the old wall: strokes for its letters.
    fn tablet(&self, parts: &mut Parts, end: &Frame) {
        let ((near, far), y) = TABLET;
        let x = (-far, -near);
        let white = shade(self.stone, 1.06);
        plate(
            &mut parts.marble,
            end,
            &oblong(x, y),
            (0.0, 0.14),
            marble(),
            white,
        );
        let inner = ((x.0 + 0.05, x.1 - 0.05), (y.0 + 0.05, y.1 - 0.05));
        let rim = oblong(x, y);
        let field = oblong(inner.0, inner.1);
        ring(
            &mut parts.marble,
            end,
            (&rim, &field),
            (0.16, 0.146),
            shade(white, 0.92),
        );
        for line in 0..6_u8 {
            let high = 0.075;
            let top = inner.1.1 - 0.17 - f32::from(line) * 0.095;
            let narrow = if line % 3 == 2 { 0.2 } else { 0.06 };
            let x = (inner.0.0 + narrow, inner.0.1 - narrow);
            let corners = oblong(x, (top - high, top)).map(|(x, y)| end.at(x, y, 0.148));
            let from = f32::from(line) * 0.13;
            let turns = (from, from + (x.1 - x.0) / high * 0.06);
            let piece = Carving::Strokes(line % 3);
            endless(&mut parts.carving, corners, piece, turns, white);
        }
    }

    /// The drain from the gutter down to the street, with its bends and the
    /// rings that hold it.
    fn pipe(&self, parts: &mut Parts, end: &Frame) {
        let (x, thick) = (-PIPE.0, PIPE.1);
        let eaves = self.measures.heights.roof.0;
        let out = 0.2;
        let knots = [
            end.at(-self.measures.shell.half - 0.32, eaves + 0.02, out - 0.02),
            end.at(-self.measures.shell.half - 0.3, eaves - 0.28, out - 0.02),
            end.at(x, eaves - 0.62, out),
            end.at(x, 1.52, out),
            end.at(x, -0.95, out),
        ];
        for (at, pair) in knots.windows(2).enumerate() {
            let (wide, tint) = if at == 3 {
                (thick * 1.14, RUST)
            } else {
                (thick, COPPER)
            };
            bar(&mut parts.iron, pair[0], pair[1], (wide, wide), 8, tint);
        }
        for step in 0..6_u8 {
            let y = eaves - 1.7 - f32::from(step) * 2.25;
            let (low, high) = (end.at(x, y, out), end.at(x, y + 0.05, out));
            bar(
                &mut parts.iron,
                low,
                high,
                (thick * 1.3, thick * 1.3),
                8,
                COPPER,
            );
        }
    }

    /// The underside of the roof where no cornice carries it.
    fn under_the_eaves(&self, parts: &mut Parts) {
        let shell = &self.measures.shell;
        let y = self.measures.heights.roof.0 - 0.03;
        let out = shell.half + super::entablature::REACH + 0.08;
        let from = self.stops(1.0, y) - 0.1;
        let (near, far) = (-from, -shell.deep - 0.12);
        let under = [
            (shell.half, near),
            (out, near),
            (out, far),
            (shell.half, far),
        ]
        .map(|(x, z)| self.frame.at(x, y, z));
        let dark = [0.07, 0.05, 0.036, 1.0];
        flat(&mut parts.wood, &under, (-Vec3::Y, self.frame.z), 1.2, dark);
    }

    /// The right side of the church behind the marble, up to `top`: its wall
    /// of new brick with what opens in it.
    pub(super) fn right_side(&self, parts: &mut Parts, top: f32) {
        let old = &self.measures.old;
        let deep = self.measures.shell.deep;
        let wall = self.flank(1.0, old.half);
        let brick = self.new_brick();
        let at = |x: f32| deep + x;
        let ((left, right), (sill, head)) = DOOR;
        let (axis, half, (foot, springing)) = WINDOW;
        let around = (at(axis - half - 0.4), at(axis + half + 0.4));
        let over = springing + half + 0.35;
        let ((eye, high), (rim, glass)) = EYE;
        let square = (
            (at(eye - rim - 0.3), at(eye + rim + 0.3)),
            (high - rim - 0.3, high + rim + 0.3),
        );
        for (x, y) in [
            ((deep, at(left)), (ROOT, top)),
            ((at(left), at(right)), (ROOT, sill)),
            ((at(left), at(right)), (head, top)),
            ((at(right), around.0), (ROOT, top)),
            (around, (ROOT, foot)),
            (around, (over, top)),
            ((around.1, square.0.0), (ROOT, top)),
            (square.0, (ROOT, square.1.0)),
            (square.0, (square.1.1, top)),
            ((square.0.1, old.high), (ROOT, top)),
        ] {
            upright(&mut parts.brick, &wall, &oblong(x, y), 0.0, bricks(), brick);
        }
        let tall = Opening {
            axis: at(axis),
            half,
            sill: foot,
            springing,
            tip: springing + half,
            around,
            top: over,
            old: false,
        };
        pointed(parts, &wall, &tall, brick);
        self.eye(parts, &wall, ((at(eye), high), square), (rim, glass));
        self.side_door(parts, &wall, (at(left), at(right)));
    }

    /// The round window in the square of wall left for it: bricks on end
    /// around it, the reveal that narrows to the glass, its bars.
    fn eye(
        &self,
        parts: &mut Parts,
        wall: &Frame,
        (middle, (x, y)): (Span, (Span, Span)),
        (rim, glass): Span,
    ) {
        const STEPS: u8 = 32;
        let brick = self.new_brick();
        let round = oval(middle, (rim, rim), STEPS);
        // The same points, pushed out to the sides of the square.
        let outer: Vec<Span> = round
            .iter()
            .map(|&(a, b)| {
                let (dx, dy) = (a - middle.0, b - middle.1);
                let grow = (((x.1 - x.0) * 0.5) / dx.abs().max(1e-4))
                    .min(((y.1 - y.0) * 0.5) / dy.abs().max(1e-4));
                (middle.0 + dx * grow, middle.1 + dy * grow)
            })
            .collect();
        for at in 0..round.len() {
            let next = (at + 1) % round.len();
            let piece = [round[at], outer[at], outer[next], round[next]];
            // A corner of the square between two points is filled apart.
            let mut piece = piece.to_vec();
            let (a, b) = (outer[at], outer[next]);
            if (a.0 - b.0).abs() > 1e-3 && (a.1 - b.1).abs() > 1e-3 {
                let side =
                    |v: f32, (low, high): Span| (v - low).abs() < 1e-2 || (v - high).abs() < 1e-2;
                let corner = if side(a.0, x) { (a.0, b.1) } else { (b.0, a.1) };
                piece.insert(2, corner);
            }
            upright(&mut parts.brick, wall, &piece, 0.0, bricks(), brick);
        }
        let around = oval(middle, (rim + 0.13, rim + 0.13), STEPS);
        for at in 0..round.len() {
            let next = (at + 1) % round.len();
            let tone = shade(brick, if at % 2 == 0 { 1.1 } else { 0.92 });
            let piece = [round[at], around[at], around[next], round[next]];
            upright(&mut parts.brick, wall, &piece, 0.006, bricks(), tone);
        }
        let inner = oval(middle, (glass, glass), STEPS);
        ring(&mut parts.brick, wall, (&round, &inner), (0.0, -0.3), brick);
        upright(&mut parts.glass, wall, &inner, -0.3, marble(), NIGHT);
        for step in 1..6_u8 {
            let off = glass * (f32::from(step) / 3.0 - 1.0);
            let half = (glass * glass - off * off).max(0.0).sqrt();
            let bars = [
                (
                    (middle.0 + off, middle.1 - half),
                    (middle.0 + off, middle.1 + half),
                ),
                (
                    (middle.0 - half, middle.1 + off),
                    (middle.0 + half, middle.1 + off),
                ),
            ];
            for (a, b) in bars {
                let (a, b) = (wall.at(a.0, a.1, -0.27), wall.at(b.0, b.1, -0.27));
                bar(
                    &mut parts.iron,
                    a,
                    b,
                    (0.012, 0.012),
                    4,
                    [0.2, 0.2, 0.2, 1.0],
                );
            }
        }
    }

    /// The side door: a frame of white marble in three steps, two leaves of
    /// panels, two small ones over them.
    fn side_door(&self, parts: &mut Parts, wall: &Frame, (left, right): Span) {
        let (sill, head) = DOOR.1;
        let white = [
            self.stone[0] * 0.95,
            self.stone[1] * 0.91,
            self.stone[2] * 0.82,
            1.0,
        ];
        for (from, to, out, light) in [
            (0.0, 0.34, 0.05, 0.93),
            (0.34, 0.72, 0.085, 1.0),
            (0.72, 1.0, 0.13, 0.96),
        ] {
            let (a, b) = (FRAME * from, FRAME * to);
            let tone = shade(white, light);
            let mesh = &mut parts.marble;
            // On the left it dies against the end of the marble.
            let (near, far) = (left - a.min(0.1), left - b.min(0.1));
            if near - far > 0.005 {
                boxed(
                    mesh,
                    wall,
                    ((far, near), (SIDE_STEPS[4].1, head + b), (0.0, out)),
                    marble(),
                    tone,
                );
            }
            boxed(
                mesh,
                wall,
                (
                    (right + a, right + b),
                    (SIDE_STEPS[4].1, head + b),
                    (0.0, out),
                ),
                marble(),
                tone,
            );
            boxed(
                mesh,
                wall,
                ((far.min(near), right + b), (head + a, head + b), (0.0, out)),
                marble(),
                tone,
            );
        }
        let hole = oblong((left, right), (sill, head));
        let deep = -0.3;
        edges(
            &mut parts.marble,
            wall,
            &hole,
            (deep, 0.05),
            -1.0,
            (marble(), shade(white, 0.72)),
        );
        leaves(parts, wall, ((left, right), (sill, head)), deep);
    }
}

/// Two leaves, what is dark between them; on each a plain board at the foot,
/// a tall panel, and one over the crossbar.
fn leaves(parts: &mut Parts, wall: &Frame, ((left, right), (sill, head)): (Span, Span), deep: f32) {
    let hole = oblong((left, right), (sill, head));
    let middle = f32::midpoint(left, right);
    let dark = shade(OAK, 0.06);
    upright(&mut parts.wood, wall, &hole, deep - 0.02, 1.2, dark);
    let knob = oblong((middle + 0.05, middle + 0.075), (sill + 1.05, sill + 1.2));
    plate(
        &mut parts.iron,
        wall,
        &knob,
        (deep, deep + 0.05),
        1.0,
        [0.2, 0.13, 0.05, 1.0],
    );
    for (from, to) in [(left, middle - 0.004), (middle + 0.004, right)] {
        let leaf = oblong((from, to), (sill, head));
        upright(&mut parts.wood, wall, &leaf, deep, 1.2, OAK);
        let foot = oblong((from + 0.04, to - 0.04), (sill + 0.03, sill + 0.52));
        let board = (deep, deep + 0.018);
        plate(&mut parts.wood, wall, &foot, board, 1.2, shade(OAK, 0.82));
        for (low, high) in [(0.62, 2.04), (2.32, 2.86)] {
            let panel = oblong((from + 0.1, to - 0.1), (sill + low, sill + high));
            plate(
                &mut parts.wood,
                wall,
                &panel,
                (deep, deep + 0.022),
                1.2,
                shade(OAK, 0.9),
            );
            let field = oblong(
                (from + 0.16, to - 0.16),
                (sill + low + 0.06, sill + high - 0.06),
            );
            let light = shade(OAK, 1.1);
            plate(
                &mut parts.wood,
                wall,
                &field,
                (deep + 0.022, deep + 0.034),
                1.2,
                light,
            );
        }
        let bar_ = oblong((from, to), (sill + 2.12, sill + 2.24));
        plate(
            &mut parts.wood,
            wall,
            &bar_,
            (deep, deep + 0.05),
            1.2,
            shade(OAK, 0.95),
        );
    }
}
