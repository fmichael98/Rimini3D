//! The plinth all around the marble: courses of blocks, a rope of red
//! marble, a frieze of wreaths, roses and leaves, and the moulding that
//! closes it. The real frieze has arms and initials in its wreaths: here
//! the shields are empty.

use glam::{Vec2, Vec3};
use rimini_domain::city::Colour;
use rimini_domain::math::{PI, TAU, sin_cos};
use rimini_materials::Carving;

use super::kit::{edge, endless, flat, marble, oblong, upright};
use super::stones::Mason;
use super::{Parts, Site, Span};
use crate::arcade::moulding::{Bed, sweep};
use crate::mesh::{MeshBuffer, Surface, Tint, shade, tint};
use crate::monuments::Frame;

/// The levels of its courses, the rope, the frieze.
const COURSES: [f32; 5] = [0.0, 0.42, 0.86, 1.22, 1.5];
const ROPE: Span = (1.5, 1.68);
const FRIEZE: Span = (1.68, 2.33);
/// How far down it goes where the street falls.
const ROOT: f32 = -1.2;
/// From one wreath of the frieze to the next, as on the sheet.
const TURN: f32 = 1.22;
/// The red marble of Verona the rope is made of.
const VERONA: Colour = Colour([214, 182, 164]);

/// A side of the plinth: a frame that looks out of it with its face at
/// `z = 0`, how long it is, and whether one sees it from close by.
struct Reach {
    frame: Frame,
    long: f32,
    near: bool,
    seed: u64,
}

impl Site<'_> {
    /// The sides of the plinth, each with its left end at `x = 0`.
    fn reaches(&self) -> Vec<Reach> {
        let shell = &self.measures.shell;
        let side = shell.half + shell.ledge;
        let out = shell.plinth;
        let frame = &self.frame;
        let front = |x: f32| Frame {
            origin: frame.at(x, 0.0, out),
            ..*frame
        };
        let towards = |x: f32, z: f32, hand: f32| Frame {
            origin: frame.at(x, 0.0, z),
            x: frame.z * -hand,
            z: frame.x * hand,
        };
        vec![
            Reach {
                frame: front(-side),
                long: side - shell.way_in,
                near: true,
                seed: 1,
            },
            Reach {
                frame: front(shell.way_in),
                long: side - shell.way_in,
                near: true,
                seed: 2,
            },
            // Into the way in, on its right and on its left.
            Reach {
                frame: towards(-shell.way_in, out, 1.0),
                long: out,
                near: true,
                seed: 3,
            },
            Reach {
                frame: towards(shell.way_in, 0.0, -1.0),
                long: out,
                near: true,
                seed: 4,
            },
            // Along the flanks.
            Reach {
                frame: towards(side, out, 1.0),
                long: out + shell.deep,
                near: false,
                seed: 5,
            },
            Reach {
                frame: towards(-side, -shell.deep, -1.0),
                long: out + shell.deep,
                near: false,
                seed: 6,
            },
        ]
    }

    /// The whole plinth.
    pub(super) fn plinth(&self, parts: &mut Parts) {
        for reach in self.reaches() {
            let mesh = &mut parts.marble;
            let mut mason = Mason {
                frame: &reach.frame,
                z: 0.0,
                stone: shade(self.stone, 0.97),
                rng: self.chance(0x5E11 ^ reach.seed),
            };
            let mut levels = COURSES.to_vec();
            if !reach.near {
                levels.insert(0, ROOT);
                levels.insert(1, -0.6);
            }
            mason.courses(mesh, (0.0, reach.long), &levels, (0.75, 1.7), &[]);
            self.rope(mesh, &reach);
            self.frieze(&mut parts.carving, &reach);
        }
        self.crown(&mut parts.marble);
        self.ends(&mut parts.marble);
    }

    /// The moulding on top of it, along its front, into the way in and down
    /// the flanks, and the ledge from there to the wall.
    fn crown(&self, mesh: &mut MeshBuffer) {
        let shell = &self.measures.shell;
        let top = self.measures.heights.plinth;
        let (side, out) = (shell.half + shell.ledge, shell.plinth);
        let paths = [
            vec![
                (side, -shell.deep),
                (side, out),
                (shell.way_in, out),
                (shell.way_in, 0.0),
            ],
            vec![
                (-shell.way_in, 0.0),
                (-shell.way_in, out),
                (-side, out),
                (-side, -shell.deep),
            ],
        ];
        let low = FRIEZE.1 - top;
        let profile = [
            (0.0, low),
            (0.02, low + 0.02),
            (0.02, low + 0.07),
            (0.05, low + 0.1),
            (0.08, low + 0.14),
            (0.08, -0.01),
            (0.0, 0.0),
        ];
        for path in &paths {
            sweep(
                mesh,
                &Bed::level(&self.frame, top),
                path,
                &profile,
                false,
                shade(self.stone, 0.94),
            );
        }
        // Rain and soot lie on the ledge.
        let grey = shade(self.stone, 0.6);
        for hand in [-1.0, 1.0] {
            let (near, far) = (shell.way_in * hand, side * hand);
            let ledge = [(near, 0.0), (far, 0.0), (far, out), (near, out)];
            let corners = ledge.map(|(x, z)| self.frame.at(x, top, z));
            flat(mesh, &corners, (Vec3::Y, self.frame.x), marble(), grey);
        }
    }

    /// The two ends of the plinth of the flanks, against the old church.
    fn ends(&self, mesh: &mut MeshBuffer) {
        let shell = &self.measures.shell;
        let top = self.measures.heights.plinth;
        for hand in [-1.0_f32, 1.0] {
            let (a, b) = (
                self.measures.old.half * hand,
                (shell.half + shell.ledge) * hand,
            );
            let outline = [
                self.frame.at(a, ROOT, -shell.deep),
                self.frame.at(b, ROOT, -shell.deep),
                self.frame.at(b, top, -shell.deep),
                self.frame.at(a, top, -shell.deep),
            ];
            flat(
                mesh,
                &outline,
                (-self.frame.z, self.frame.x),
                marble(),
                shade(self.stone, 0.88),
            );
        }
    }

    /// The rope: strands that lean across a round moulding.
    fn rope(&self, mesh: &mut MeshBuffer, reach: &Reach) {
        let red = tint(VERONA);
        let half = (ROPE.1 - ROPE.0) * 0.5;
        let y = f32::midpoint(ROPE.0, ROPE.1);
        let count = (reach.long / if reach.near { 0.105 } else { 0.2 })
            .round()
            .max(1.0);
        let step = reach.long / count;
        let mut rng = self.chance(0x40BE ^ reach.seed);
        // Round the front of it, from its foot to its top.
        let turns: &[f32] = if reach.near {
            &[-0.5, -0.17, 0.17, 0.5]
        } else {
            &[-0.5, 0.0, 0.5]
        };
        let mut at = 0.0;
        while at < count {
            let tone = shade(red, rng.range(0.88, 1.07));
            let x = at * step;
            at += 1.0;
            let point = |along: f32, turn: f32, swell: f32| {
                let (sin, cos) = sin_cos(turn * PI);
                let lean = turn * step * 1.1;
                let along = (x + along * step + lean).clamp(0.0, reach.long);
                reach
                    .frame
                    .at(along, y + half * sin, half * swell * cos * 0.8)
            };
            for pair in turns.windows(2) {
                let up = [
                    point(0.0, pair[0], 0.72),
                    point(0.5, pair[0], 1.05),
                    point(0.5, pair[1], 1.05),
                    point(0.0, pair[1], 0.72),
                ];
                let down = [
                    point(0.5, pair[0], 1.05),
                    point(1.0, pair[0], 0.72),
                    point(1.0, pair[1], 0.72),
                    point(0.5, pair[1], 1.05),
                ];
                let turn = f32::midpoint(pair[0], pair[1]) * PI;
                let (sin, cos) = sin_cos(turn);
                let toward = Vec3::Y * sin + reach.frame.z * cos;
                flat(mesh, &up, (toward, reach.frame.x), marble(), tone);
                flat(
                    mesh,
                    &down,
                    (toward, reach.frame.x),
                    marble(),
                    shade(tone, 0.84),
                );
            }
        }
    }

    /// The slabs of the frieze, each with its stretch of the carving, a hair
    /// apart; on the front the rings of the wreaths stand out for real.
    fn frieze(&self, mesh: &mut MeshBuffer, reach: &Reach) {
        let mut rng = self.chance(0xF21E ^ reach.seed);
        // Every side starts at another turn of the sheet.
        let start = f32::from(reach.seed as u8) * TURN + 0.61 - 0.31;
        let turn = |x: f32| (x + start) / Surface::Carving.tile_metres();
        let mut x = 0.0;
        while x < reach.long - 0.01 {
            let next = x + rng.range(1.2, 2.5);
            let end = if reach.long - next < 0.8 {
                reach.long
            } else {
                next
            };
            let stone = shade(self.stone, rng.range(0.93, 1.06));
            let (left, right) = (x + 0.003, end - 0.003);
            let corners = [
                reach.frame.at(left, FRIEZE.0, 0.002),
                reach.frame.at(right, FRIEZE.0, 0.002),
                reach.frame.at(right, FRIEZE.1, 0.002),
                reach.frame.at(left, FRIEZE.1, 0.002),
            ];
            endless(
                mesh,
                corners,
                Carving::Frieze,
                (turn(left), turn(right)),
                stone,
            );
            x = end;
        }
        // What one sees between two slabs.
        let gap = oblong((0.0, reach.long), FRIEZE);
        upright(
            mesh,
            &reach.frame,
            &gap,
            -0.012,
            400.0,
            shade(self.stone, 0.12),
        );
        if reach.near {
            // The wreaths are at 0.31 m of every turn of the sheet.
            let mut at = (0.31 - start).rem_euclid(TURN);
            while at < reach.long {
                if at > 0.3 && at < reach.long - 0.3 {
                    raised(mesh, &reach.frame, at, turn(at), shade(self.stone, 1.0));
                }
                at += TURN;
            }
        }
    }

    /// Something for the jambs of the way in to end on: the face of the wall
    /// under the pier of the great arch.
    pub(super) fn jamb(&self, mesh: &mut MeshBuffer, x: f32, hand: f32) {
        let line = if hand < 0.0 {
            ((x, 0.0), (x, 0.7))
        } else {
            ((x, 0.7), (x, 0.0))
        };
        let deep = -self.measures.shell.recess;
        edge(
            mesh,
            &self.frame,
            line,
            (deep, 0.0),
            1.0,
            (marble(), shade(self.stone, 0.85)),
        );
    }
}

/// The ring of a wreath, standing out of its slab, with the same piece of
/// the picture on it as the slab has behind it.
fn raised(mesh: &mut MeshBuffer, frame: &Frame, x: f32, turn: f32, stone: Tint) {
    const STEPS: u8 = 20;
    // How far from the middle, how far out, which way it looks.
    const SECTION: [(f32, f32, Span); 4] = [
        (0.166, 0.003, (-1.0, 0.3)),
        (0.194, 0.034, (-0.45, 0.9)),
        (0.236, 0.034, (0.45, 0.9)),
        (0.264, 0.003, (1.0, 0.3)),
    ];
    let middle = f32::midpoint(FRIEZE.0, FRIEZE.1);
    let mut last: Option<Vec<u32>> = None;
    for step in 0..=STEPS {
        let (sin, cos) = sin_cos(TAU * f32::from(step) / f32::from(STEPS));
        let away = frame.x * cos + Vec3::Y * sin;
        let row: Vec<u32> = SECTION
            .iter()
            .map(|&(reach, out, look)| {
                let (across, up) = (reach * cos, reach * sin);
                let uv = Carving::Frieze.at(
                    turn + across / Surface::Carving.tile_metres(),
                    0.5 - up / (FRIEZE.1 - FRIEZE.0),
                );
                mesh.vertex_along(
                    frame.at(x + across, middle + up, out),
                    (away * look.0 + frame.z * look.1, frame.x),
                    Vec2::from_array(uv),
                    stone,
                )
            })
            .collect();
        if let Some(before) = last {
            for at in 1..row.len() {
                mesh.face(before[at - 1], before[at], row[at]);
                mesh.face(before[at - 1], row[at], row[at - 1]);
            }
        }
        last = Some(row);
    }
}
