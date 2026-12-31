//! The four half columns of the front: pedestal, base, a fluted shaft in
//! drums, and a capital with two scrolls over a row of leaves. The figure
//! that looks out of each of the real ones is here a rose.

use glam::{Vec2, Vec3};
use rimini_domain::math::{PI, TAU, sin_cos};
use rimini_materials::Carving;

use super::kit::{boxed, carved, edges, flat, half_turned, marble, oblong, oval, plate, wrapped};
use super::{Parts, Site, Span};
use crate::arcade::moulding::{Bed, sweep};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::Frame;

/// A pedestal: half its width, how far it comes out, how high it is.
const PEDESTAL: (f32, f32, f32) = (0.72, 0.72, 0.68);
/// The base over it, against the radius of its column: how far out, how
/// high over the pedestal.
const BASE: [Span; 11] = [
    (1.34, 0.0),
    (1.36, 0.03),
    (1.38, 0.09),
    (1.32, 0.15),
    (1.18, 0.17),
    (1.12, 0.22),
    (1.16, 0.26),
    (1.21, 0.28),
    (1.24, 0.31),
    (1.2, 0.35),
    (1.08, 0.41),
];
/// How many flutes half a shaft has, how deep they are and how much thinner
/// the shaft is at its top.
const FLUTES: u8 = 12;
const DEEP: f32 = 0.085;
const THINNER: f32 = 0.9;
/// Where the drums of the shafts meet, read on the photographs.
const DRUMS: [f32; 6] = [3.95, 5.35, 7.25, 8.55, 9.4, 10.75];
/// How high a capital is with the collar under it.
const CAPITAL: f32 = 0.98;

/// How many straight pieces the band of a scroll winds in.
const WINDS: u8 = 18;

impl Site<'_> {
    /// The half columns of the front, from the plinth to the entablature.
    pub(super) fn order(&self, parts: &mut Parts) {
        let heights = &self.measures.heights;
        let radius = self.measures.front.column;
        let mut rng = self.chance(0x0C01);
        for (at, &x) in self.measures.front.columns.iter().enumerate() {
            let foot = heights.plinth + PEDESTAL.2;
            let top = heights.entablature[0] - CAPITAL;
            self.pedestal(parts, x);
            let mesh = &mut parts.marble;
            let base = BASE.map(|(out, up)| (out * radius, foot + up));
            half_turned(
                mesh,
                &self.frame,
                (x, 0.0),
                &base,
                14,
                shade(self.stone, 0.95),
            );
            let mut levels = vec![foot + 0.41];
            levels.extend(DRUMS.map(|level| level + rng.range(-0.22, 0.22)));
            levels.push(top);
            for pair in levels.windows(2) {
                let part = |level: f32| (level - levels[0]) / (top - levels[0]);
                let reach = |level: f32| radius * (1.0 - (1.0 - THINNER) * part(level).powi(2));
                let tint = shade(self.stone, rng.range(0.9, 1.0));
                let ends = [(reach(pair[0]), pair[0]), (reach(pair[1]), pair[1])];
                self.drum(mesh, x, ends, tint);
            }
            // The last column is broken at its foot: a corner of the first
            // drum is gone there.
            if at == 3 {
                let gone = [
                    (x - 0.1, foot + 0.42),
                    (x + 0.28, foot + 0.42),
                    (x + 0.22, foot + 0.62),
                    (x + 0.02, foot + 0.7),
                ];
                plate(
                    mesh,
                    &self.frame,
                    &gone,
                    (radius * 0.9, radius * 0.99),
                    marble(),
                    shade(self.stone, 0.5),
                );
            }
            self.capital(parts, x, (top, heights.entablature[0]), radius * THINNER);
        }
    }

    /// The block a column stands on: a moulded foot and cap, and on its face
    /// a sunk panel with a scroll of leaves.
    fn pedestal(&self, parts: &mut Parts, x: f32) {
        let (mesh, carving) = (&mut parts.marble, &mut parts.carving);
        let (half, out, high) = PEDESTAL;
        let low = self.measures.heights.plinth;
        let frame = &self.frame;
        let across = (x - half + 0.05, x + half - 0.05);
        boxed(
            mesh,
            frame,
            (across, (low, low + high), (0.0, out - 0.05)),
            marble(),
            self.stone,
        );
        let path = [
            (across.1, 0.0),
            (across.1, out - 0.05),
            (across.0, out - 0.05),
            (across.0, 0.0),
        ];
        let cap = [
            (0.0, -0.12),
            (0.03, -0.1),
            (0.05, -0.05),
            (0.05, 0.0),
            (0.0, 0.0),
        ];
        sweep(
            mesh,
            &Bed::level(frame, low + high),
            &path,
            &cap,
            false,
            shade(self.stone, 0.97),
        );
        let foot = [(0.0, 0.0), (0.05, 0.0), (0.05, 0.06), (0.0, 0.1)];
        sweep(
            mesh,
            &Bed::level(frame, low),
            &path,
            &foot,
            false,
            shade(self.stone, 0.93),
        );
        let panel = (
            (across.0 + 0.03, across.1 - 0.03),
            (low + 0.13, low + high - 0.15),
            out - 0.044,
        );
        let piece = Carving::Scroll(x.abs() > 10.0);
        carved(carving, frame, piece, panel, self.stone);
    }

    /// A drum of a shaft between two levels, each with its radius: flutes
    /// with a flat edge between one and the next.
    fn drum(&self, mesh: &mut MeshBuffer, x: f32, ends: [Span; 2], tint: Tint) {
        // Around one flute: how far through it, how deep.
        const FLUTE: [Span; 6] = [
            (0.0, 0.0),
            (0.13, 0.0),
            (0.3, 0.75),
            (0.5, 1.0),
            (0.7, 0.75),
            (0.87, 0.0),
        ];
        let mut turns: Vec<(f32, f32, f32)> = Vec::new();
        for flute in 0..FLUTES {
            for (at, &(through, deep)) in FLUTE.iter().enumerate() {
                if at == 0 && flute > 0 {
                    continue;
                }
                let turn = PI * (f32::from(flute) + through) / f32::from(FLUTES);
                turns.push((turn, 1.0 - deep * DEEP, 1.0 - deep * 0.3));
            }
        }
        turns.push((PI, 1.0, 1.0));
        let point = |(turn, part, _): (f32, f32, f32), (reach, height): Span| {
            let (sin, cos) = sin_cos(turn);
            self.frame
                .at(x + reach * part * cos, height, reach * part * sin)
        };
        for pair in turns.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let corners = [
                point(a, ends[0]),
                point(b, ends[0]),
                point(b, ends[1]),
                point(a, ends[1]),
            ];
            let (sin, cos) = sin_cos(f32::midpoint(a.0, b.0));
            let toward = self.frame.x * cos + self.frame.z * sin;
            // Less light reaches the bottom of a flute.
            let light = f32::midpoint(a.2, b.2);
            flat(
                mesh,
                &corners,
                (toward, toward.cross(Vec3::Y)),
                marble(),
                shade(tint, light),
            );
        }
    }

    /// The capital over a shaft of a radius: a ring of leaves on end, a ring
    /// of eggs, two scrolls under a hollow slab, a rose in its middle.
    fn capital(&self, parts: &mut Parts, x: f32, (low, top): Span, radius: f32) {
        let (mesh, carving) = (&mut parts.marble, &mut parts.carving);
        let frame = &self.frame;
        let stone = self.stone;
        let high = top - low;
        let level = |part: f32| low + high * part;
        // The plain mouldings between one ring and the next.
        let bell = [
            (radius * (1.0 - DEEP), low),
            (radius * 1.07, low + 0.005),
            (radius * 1.09, level(0.025)),
            (radius * 1.07, level(0.045)),
            (radius * 0.98, level(0.05)),
            (radius * 0.98, level(0.36)),
            (radius * 1.12, level(0.37)),
            (radius * 1.14, level(0.385)),
            (radius * 1.12, level(0.4)),
            (radius * 1.0, level(0.41)),
            (radius * 1.2, level(0.56)),
            (radius * 1.38, level(0.565)),
            (radius * 1.38, level(0.6)),
            (radius * 1.08, level(0.62)),
            (radius * 1.12, level(0.87)),
        ];
        half_turned(mesh, frame, (x, 0.0), &bell, 16, shade(stone, 0.92));
        // Where the pictures start is this column's own.
        let start = (x * 0.37).rem_euclid(1.0);
        for (piece, count, of, from, to) in [
            (
                Carving::Leaves,
                9.0,
                32.0,
                (radius * 1.03, level(0.05)),
                (radius * 1.12, level(0.365)),
            ),
            (
                Carving::Eggs,
                7.0,
                20.0,
                (radius * 1.1, level(0.405)),
                (radius * 1.37, level(0.565)),
            ),
        ] {
            let first = (start * of).floor() / of;
            let turns = (first, first + count / of);
            wrapped(
                carving,
                frame,
                (x, 0.0),
                (from, to),
                (piece, turns, 16),
                stone,
            );
        }
        for side in [-1.0_f32, 1.0] {
            let at = (x + side * radius * 1.12, level(0.735));
            self.volute(mesh, at, side, high * 0.165);
        }
        self.abacus(parts, x, (low, top), radius);
    }

    /// The slab on a capital, and the rose in the middle of it.
    fn abacus(&self, parts: &mut Parts, x: f32, (low, top): Span, radius: f32) {
        let (mesh, carving) = (&mut parts.marble, &mut parts.carving);
        let frame = &self.frame;
        let stone = self.stone;
        let level = |part: f32| low + (top - low) * part;
        let start = (x * 0.37).rem_euclid(1.0);
        // The hollow slab: its edge bends in between the scrolls.
        let slab = |out: f32| -> [Span; 7] {
            [
                (1.46, 0.0),
                (1.46, 0.72),
                (0.72, 0.98),
                (0.0, 1.08),
                (-0.72, 0.98),
                (-1.46, 0.72),
                (-1.46, 0.0),
            ]
            .map(|(a, b)| (x + a * (radius + out), b * (radius + out)))
        };
        for (y, out) in [
            ((level(0.87), level(0.93)), 0.0),
            ((level(0.93), top), 0.03),
        ] {
            let line = slab(out);
            for pair in line.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let corners = [
                    frame.at(a.0, y.0, a.1),
                    frame.at(b.0, y.0, b.1),
                    frame.at(b.0, y.1, b.1),
                    frame.at(a.0, y.1, a.1),
                ];
                let away = frame.x * (a.1 - b.1) * -1.0 + frame.z * (a.0 - b.0);
                flat(mesh, &corners, (away, frame.x), marble(), stone);
            }
            let under: Vec<Vec3> = line.iter().map(|&(a, b)| frame.at(a, y.0, b)).collect();
            let dim = shade(stone, 0.7);
            flat(mesh, &under, (-Vec3::Y, frame.x), marble(), dim);
        }
        // Where the real one has a face, one of the roses of the frieze.
        let half = 0.115;
        let y = level(0.79);
        let turn = f32::from((start * 4.0) as u8);
        let on_sheet = |across: f32, up: f32| {
            let along = (turn * 1.22 + 0.92 + across) / Surface::Carving.tile_metres();
            Vec2::from_array(Carving::Frieze.at(along, (0.325 - 0.165 - up) / 0.65))
        };
        let around = [(-half, -half), (half, -half), (half, half), (-half, half)];
        let out = radius * 1.17;
        carving.quad(
            around.map(|(a, b)| frame.at(x + a, y + b, out)),
            around.map(|(a, b)| on_sheet(a, b)),
            stone,
        );
        let block = oblong((x - half, x + half), (y - half, y + half));
        edges(
            mesh,
            frame,
            &block,
            (radius * 0.8, out),
            1.0,
            (marble(), shade(stone, 0.8)),
        );
    }

    /// A scroll at a corner of a capital: a band that winds twice round an
    /// eye, on a disc that looks out and a little to its side.
    fn volute(&self, mesh: &mut MeshBuffer, (x, y): Span, side: f32, reach: f32) {
        let radius = self.measures.front.column * THINNER;
        let turned = (self.frame.z + self.frame.x * side * 0.45).normalize_or(self.frame.z);
        let face = Frame {
            origin: self.frame.at(x, y, radius * 0.74),
            x: Vec3::Y.cross(turned),
            z: turned,
        };
        let round = oval((0.0, 0.0), (reach, reach), 14);
        plate(
            mesh,
            &face,
            &round,
            (-radius * 0.8, 0.05),
            marble(),
            shade(self.stone, 0.88),
        );
        let winding = |step: u8| {
            let part = f32::from(step) / f32::from(WINDS);
            let (sin, cos) = sin_cos(PI * 0.5 - side * TAU * 1.6 * part);
            let out = reach * (1.04 - 0.78 * part);
            ((out * cos, out * sin), (out * 0.76 * cos, out * 0.76 * sin))
        };
        for step in 0..WINDS {
            let ((a, b), (c, d)) = (winding(step), winding(step + 1));
            let high = 0.085;
            let top = [a, c, d, b].map(|(across, up)| face.at(across, up, high));
            flat(mesh, &top, (face.z, face.x), marble(), self.stone);
            let edge = [
                face.at(b.0, b.1, 0.05),
                face.at(d.0, d.1, 0.05),
                top[2],
                top[3],
            ];
            let inwards = face.at(0.0, 0.0, 0.0) - (edge[0] + edge[1]) * 0.5;
            flat(
                mesh,
                &edge,
                (inwards, face.x),
                marble(),
                shade(self.stone, 0.75),
            );
            let rim = [
                face.at(a.0, a.1, 0.05),
                face.at(c.0, c.1, 0.05),
                top[1],
                top[0],
            ];
            flat(
                mesh,
                &rim,
                (-inwards, face.x),
                marble(),
                shade(self.stone, 0.9),
            );
        }
        let eye = oval((0.0, 0.0), (reach * 0.2, reach * 0.2), 6);
        plate(mesh, &face, &eye, (0.05, 0.1), marble(), self.stone);
    }
}
