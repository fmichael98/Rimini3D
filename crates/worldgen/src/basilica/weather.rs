//! What five centuries left on the marble, where the photographs show it:
//! black crusts under the moulding of the plinth, streaks on the cornice,
//! soot under it, brown where the rain does not reach, moss on the ledges;
//! and what has broken off.
//!
//! The dirt is the sheet of films of the rest of the town (ADR 0021), laid by
//! hand: a photograph says where it is and how strong, never the single
//! streak. The front is told stretch by stretch, the flanks as they are on
//! average.

use glam::Vec2;
use rimini_domain::math::{PI, TAU, sin_cos};
use rimini_domain::rng::DetRng;
use rimini_materials::Stain;

use super::kit::{flat, marble};
use super::{Parts, Site, Span};
use crate::arcade::moulding::ears;
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::{Frame, facing};

/// Soot and gypsum; the brown of what has never been washed; moss; the
/// yellow lichen of the ledges.
const SOOT: [f32; 3] = [0.052, 0.042, 0.034];
const BROWN: [f32; 3] = [0.19, 0.138, 0.088];
const MOSS: [f32; 3] = [0.075, 0.082, 0.028];
const LICHEN: [f32; 3] = [0.3, 0.23, 0.08];
/// What runs down from the iron and the tiles.
const RUST: [f32; 3] = [0.2, 0.09, 0.04];

/// A film: which one, from where to where along the wall and up it, how far
/// out of it, its colour and how strong it is.
pub(super) type Film = (Stain, Span, Span, f32, [f32; 3], f32);

/// Those of the front that a photograph shows in one place and not in
/// another. Of the plinth: black under its moulding from the first arch to
/// the second column, less elsewhere.
const FRONT: [Film; 27] = [
    (Stain::Crust, (-11.5, -6.6), (1.9, 2.47), 0.79, SOOT, 0.92),
    (Stain::Runs, (-11.2, -6.9), (1.5, 2.44), 0.79, SOOT, 0.95),
    (Stain::Runs, (-13.3, -11.1), (1.62, 2.44), 0.79, SOOT, 0.45),
    (Stain::Runs, (-6.9, -3.44), (1.6, 2.44), 0.79, SOOT, 0.5),
    (Stain::Runs, (3.44, 6.9), (1.7, 2.44), 0.79, SOOT, 0.42),
    (Stain::Crust, (5.9, 11.2), (2.05, 2.47), 0.79, SOOT, 0.72),
    (Stain::Runs, (6.8, 8.2), (1.5, 2.44), 0.79, SOOT, 0.85),
    (Stain::Runs, (9.4, 11.0), (1.6, 2.44), 0.79, SOOT, 0.7),
    (Stain::Runs, (12.7, 14.3), (1.65, 2.44), 0.79, SOOT, 0.55),
    // Under the rope, and brown stains on the blocks below.
    (Stain::Runs, (-12.4, -5.2), (0.7, 1.5), 0.79, SOOT, 0.3),
    (Stain::Runs, (5.0, 13.2), (0.8, 1.5), 0.79, SOOT, 0.22),
    (
        Stain::Blotches,
        (-14.9, -3.5),
        (0.1, 1.45),
        0.788,
        BROWN,
        0.2,
    ),
    (
        Stain::Blotches,
        (3.5, 15.0),
        (0.15, 1.4),
        0.788,
        BROWN,
        0.18,
    ),
    (Stain::Damp, (-15.2, -3.45), (0.0, 0.5), 0.789, SOOT, 0.35),
    (Stain::Damp, (3.45, 15.2), (0.0, 0.45), 0.789, SOOT, 0.32),
    // On the slabs of the two blind arches.
    (
        Stain::Blotches,
        (-11.1, -7.5),
        (2.9, 6.2),
        -0.292,
        BROWN,
        0.2,
    ),
    (Stain::Blotches, (7.4, 11.1), (2.9, 7.0), -0.292, SOOT, 0.16),
    // On the wall between the columns and the arches.
    (
        Stain::Blotches,
        (-15.1, -11.9),
        (2.6, 6.8),
        0.006,
        BROWN,
        0.2,
    ),
    (
        Stain::Blotches,
        (-6.8, -3.6),
        (2.6, 7.0),
        0.006,
        BROWN,
        0.22,
    ),
    (Stain::Blotches, (3.5, 6.8), (2.6, 7.0), 0.006, SOOT, 0.16),
    (Stain::Blotches, (11.8, 15.1), (2.6, 7.2), 0.006, SOOT, 0.17),
    // Down the slopes from their tiles, and beside the stumps.
    (Stain::Runs, (-14.4, -9.6), (14.7, 15.9), 0.006, SOOT, 0.14),
    (Stain::Runs, (-6.8, -5.6), (15.2, 19.3), 0.006, SOOT, 0.2),
    (Stain::Runs, (5.6, 9.4), (15.6, 18.0), 0.006, SOOT, 0.16),
    (Stain::Runs, (3.6, 4.7), (17.0, 21.9), 0.006, SOOT, 0.22),
    (Stain::Runs, (-4.7, -3.6), (15.4, 19.6), 0.006, SOOT, 0.15),
    // Where the columns stand on the ledge of the plinth.
    (Stain::Blotches, (-3.4, 3.3), (0.2, 2.2), -1.262, SOOT, 0.2),
];
/// Chips in the slabs of the blind arches: where, and how large.
const CHIPS: [(Span, f32); 9] = [
    ((-9.39, 5.8), 0.075),
    ((-8.42, 4.66), 0.085),
    ((-9.16, 3.9), 0.045),
    ((-10.4, 6.9), 0.05),
    ((-8.05, 7.6), 0.06),
    ((7.8, 3.78), 0.05),
    ((9.7, 7.35), 0.075),
    ((8.4, 8.5), 0.05),
    ((10.2, 5.62), 0.04),
];
/// Where a piece of the inner edge of the great arch is gone: from which
/// angle to which, from the right, and how far across the band.
const GONE: [(f32, f32, f32); 7] = [
    (0.09, 0.115, 0.15),
    (0.165, 0.18, 0.34),
    (0.235, 0.265, 0.12),
    (0.311, 0.3195, 0.42),
    (0.62, 0.635, 0.3),
    (0.725, 0.75, 0.16),
    (0.79, 0.803, 0.38),
];

/// Lays a film on a wall, as wide as it is and fading at its two ends.
pub(super) fn film(mesh: &mut MeshBuffer, frame: &Frame, shift: f32, told: &Film) {
    let &(stain, x, y, z, colour, strong) = told;
    let (top, foot) = stain.frame();
    let side = Surface::Stains.tile_metres();
    let fade = ((x.1 - x.0) * 0.18).min(0.5);
    let ends = [
        (x.0, 0.0),
        (x.0 + fade, strong),
        (x.1 - fade, strong),
        (x.1, 0.0),
    ];
    for pair in ends.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let corner = |(x, strong): Span, y: f32, v: f32| {
            let [r, g, b] = colour;
            let uv = Vec2::new((x + shift) / side, v);
            (frame.at(x, y, z), uv, [r, g, b, strong])
        };
        let all = [
            corner(a, y.0, foot),
            corner(b, y.0, foot),
            corner(b, y.1, top),
            corner(a, y.1, top),
        ];
        let tints = all.map(|corner| corner.2);
        mesh.fan(
            &all.map(|corner| corner.0),
            &all.map(|corner| corner.1),
            &tints,
        );
    }
}

/// An irregular spot where the skin of the stone is gone.
fn chip(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (at, reach): (Span, f32),
    z: f32,
    tint: Tint,
    rng: &mut DetRng,
) {
    let outline: Vec<Span> = (0..9_u8)
        .map(|step| {
            let (sin, cos) = sin_cos(TAU * f32::from(step) / 9.0);
            let wild = reach * rng.range(0.45, 1.1);
            (at.0 + wild * cos, at.1 + wild * sin * 0.85)
        })
        .collect();
    for [a, b, c] in ears(&outline) {
        let corners = [a, b, c].map(|i| frame.at(outline[i].0, outline[i].1, z));
        facing(mesh, corners, frame.z, frame.x, marble(), tint);
    }
}

impl Site<'_> {
    /// All the dirt, and what is broken.
    pub(super) fn weather(&self, parts: &mut Parts) {
        let films = &mut parts.films;
        let mut rng = self.chance(0xD1B7);
        for told in &FRONT {
            film(films, &self.frame, rng.range(0.0, 6.0), told);
        }
        self.under_the_cornice(films, &mut rng);
        for hand in [-1.0_f32, 1.0] {
            self.flank_films(films, hand, &mut rng);
        }
        self.broken(&mut parts.marble, &mut rng);
    }

    /// Streaks on the face of the cornice where the water comes over its
    /// edge, soot on the mouldings under it where none comes, and thin
    /// streaks down the architrave and the wall: along the front and, around
    /// the corner, along the flanks.
    fn under_the_cornice(&self, films: &mut MeshBuffer, rng: &mut DetRng) {
        let [low, frieze, bed, top] = self.measures.heights.entablature;
        let (half, deep) = (self.measures.shell.half, self.measures.shell.deep);
        let reach = super::entablature::REACH;
        // Every moulding ends at the corner as far out as it stands out of
        // the wall, and the film with it.
        let front = (self.frame, (-half, half), (1.0, 1.0), 1.0);
        let flank = |hand: f32| {
            let last = self.stops(hand, low);
            if hand > 0.0 {
                (self.flank(hand, half), (0.0, last), (1.0, 0.0), 0.8)
            } else {
                (self.flank(hand, half), (-deep, 0.0), (0.0, 1.0), 0.8)
            }
        };
        for (frame, x, corner, part) in [front, flank(1.0), flank(-1.0)] {
            let out = |by: f32| (x.0 - by * corner.0, x.1 + by * corner.1);
            for told in [
                (
                    Stain::Runs,
                    out(reach),
                    (bed + 0.38, top),
                    reach + 0.02,
                    SOOT,
                    0.6 * part,
                ),
                (
                    Stain::Crust,
                    out(reach * 0.42),
                    (bed - 0.02, bed + 0.42),
                    reach * 0.42 + 0.01,
                    BROWN,
                    0.55,
                ),
                (Stain::Blotches, x, (frieze, bed), 0.03, BROWN, 0.22 * part),
                (Stain::Runs, x, (low, frieze), 0.168, SOOT, 0.2 * part),
                (Stain::Runs, x, (low - 1.1, low), 0.006, SOOT, 0.13 * part),
            ] {
                film(films, &frame, rng.range(0.0, 6.0), &told);
            }
        }
        // Rust and earth that come down over the edge with the water, here
        // and there; moss on the blocks of the two high pilasters.
        let mut x = -half + rng.range(0.2, 1.0);
        while x < half - 0.8 {
            let wide = rng.range(0.25, 0.7);
            let told = (
                Stain::Runs,
                (x, x + wide),
                (bed + 0.4, top),
                reach + 0.026,
                RUST,
                0.55,
            );
            film(films, &self.frame, rng.range(0.0, 6.0), &told);
            x += wide + rng.range(0.7, 2.6);
        }
        let (wide, out) = super::unfinished::PILASTER;
        for axis in [
            self.measures.front.columns[1],
            self.measures.front.columns[2],
        ] {
            let x = (axis - wide - 0.15, axis + wide + 0.15);
            for (stain, up, colour, strong) in [
                (Stain::Damp, (0.0, 0.6), LICHEN, 0.4),
                (Stain::Blotches, (0.1, 1.0), SOOT, 0.4),
            ] {
                let told = (
                    stain,
                    x,
                    (top + up.0, top + up.1),
                    out + 0.135,
                    colour,
                    strong,
                );
                film(films, &self.frame, rng.range(0.0, 6.0), &told);
            }
        }
        // The same over each column, where all of it comes forward.
        for &axis in &self.measures.front.columns {
            let x = (axis - 0.43, axis + 0.43);
            let wide = (x.0 - reach, x.1 + reach);
            for told in [
                (
                    Stain::Runs,
                    wide,
                    (bed + 0.38, top),
                    0.55 + reach + 0.02,
                    SOOT,
                    0.7,
                ),
                (Stain::Runs, x, (low, frieze), 0.55 + 0.168, SOOT, 0.3),
                // And down the shaft, a little.
                (Stain::Runs, x, (7.5, 11.4), 0.5, SOOT, 0.12),
            ] {
                film(films, &self.frame, rng.range(0.0, 6.0), &told);
            }
        }
    }

    /// The flanks: the left one, that never sees the sun, is black under the
    /// moulding of its plinth and has moss at its foot; the right one is
    /// browner, and has lichen.
    fn flank_films(&self, films: &mut MeshBuffer, hand: f32, rng: &mut DetRng) {
        let shell = &self.measures.shell;
        let wall = self.flank(hand, shell.half);
        let along = |a: f32, b: f32| ((a * hand).min(b * hand), (a * hand).max(b * hand));
        let whole = along(-shell.plinth, shell.deep);
        let out = shell.ledge + 0.012;
        let (crust, runs, foot) = if hand < 0.0 {
            (0.75, 0.6, (MOSS, 0.55))
        } else {
            (0.4, 0.34, (BROWN, 0.4))
        };
        for told in [
            (Stain::Crust, whole, (2.02, 2.47), out, SOOT, crust),
            (Stain::Runs, whole, (1.55, 2.45), out, SOOT, runs),
            (Stain::Runs, whole, (0.6, 1.5), out, SOOT, runs * 0.55),
            (Stain::Damp, whole, (-0.5, 0.7), out, foot.0, foot.1),
            (Stain::Blotches, whole, (0.0, 1.5), out, LICHEN, 0.2),
            (Stain::Blotches, whole, (8.1, 12.3), 0.006, BROWN, 0.2),
        ] {
            film(films, &wall, rng.range(0.0, 6.0), &told);
        }
        let mut start = 0.0;
        for (from, to) in self.church.openings().chain([(shell.deep, shell.deep)]) {
            let pier = along(start, from);
            // Water runs down from the two lower corners of the slab let into
            // it, and from the irons beside it.
            let middle = f32::midpoint(start, from);
            let half = if from - start > 2.5 { 1.15 } else { 0.58 };
            for corner in [middle - half, middle + half] {
                let x = along(corner - 0.13, corner + 0.13);
                let strong = 0.6 * rng.range(0.4, 1.0);
                let told = (Stain::Runs, x, (2.6, 4.72), 0.007, SOOT, strong);
                film(films, &wall, rng.range(0.0, 6.0), &told);
            }
            for told in [
                (
                    Stain::Runs,
                    pier,
                    (6.2, 7.3),
                    0.006,
                    SOOT,
                    0.4 * rng.range(0.6, 1.2),
                ),
                (
                    Stain::Damp,
                    pier,
                    (2.5, 3.5),
                    0.006,
                    BROWN,
                    0.5 * rng.range(0.5, 1.2),
                ),
            ] {
                film(films, &wall, rng.range(0.0, 6.0), &told);
            }
            start = to;
        }
    }

    /// Chips in the slabs, pieces gone from the edge of the great arch, and
    /// the right side of the frame of the doorway, eaten along its edge.
    fn broken(&self, mesh: &mut MeshBuffer, rng: &mut DetRng) {
        let dark = shade(self.stone, 0.46);
        for &told in &CHIPS {
            chip(mesh, &self.frame, told, -0.294, dark, rng);
        }
        let arch = &self.measures.front.arches[1];
        for (from, to, deep) in GONE {
            let on = |part: f32, out: f32| {
                let (sin, cos) = sin_cos(PI * part);
                let reach = arch.radius + arch.band * out;
                (arch.axis + reach * cos, arch.springing + reach * sin)
            };
            let middle = f32::midpoint(from, to);
            let outline = [
                on(from, -0.02),
                on(from - 0.003, deep * 0.55),
                on(middle, deep),
                on(to + 0.002, deep * 0.4),
                on(to, -0.02),
            ];
            let corners = outline.map(|(x, y)| self.frame.at(x, y, 0.046 + 0.05 * deep));
            flat(mesh, &corners, (self.frame.z, self.frame.x), marble(), dark);
        }
        let recess = self.measures.shell.recess;
        let edge = [
            (4.66, 0.02),
            (4.45, 0.05),
            (4.2, 0.04),
            (3.95, 0.1),
            (3.7, 0.17),
            (3.45, 0.13),
            (3.2, 0.09),
            (3.05, 0.12),
            (2.8, 0.05),
            (2.5, 0.07),
            (2.2, 0.03),
            (1.9, 0.0),
        ];
        let rough = [
            self.stone[0] * 0.55,
            self.stone[1] * 0.5,
            self.stone[2] * 0.43,
            1.0,
        ];
        let inner = arch.axis + super::portal::DOOR.0;
        for pair in edge.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let tone = shade(rough, rng.range(0.8, 1.15));
            let piece = [
                (inner - 0.002, b.0),
                (inner + b.1, b.0),
                (inner + a.1, a.0),
                (inner - 0.002, a.0),
            ];
            let corners = piece.map(|(x, y)| self.frame.at(x, y, 0.104 - recess));
            flat(mesh, &corners, (self.frame.z, self.frame.x), marble(), tone);
        }
    }
}
