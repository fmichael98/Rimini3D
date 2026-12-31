//! What is fixed to a front: the balconies at its two ends, on their
//! brackets and with their railings of wrought iron, and the downpipes.

use core::f32::consts::TAU;

use glam::Vec3;
use rimini_domain::front::{Downpipe, Hand};

use super::moulding::{BAND, Bed, scaled, sweep, wrapped};
use super::{CROWN, ENTABLATURE_REACH, IRON, PEDESTAL, Parts, STRIP, Site, boxed};
use crate::mesh::{MeshBuffer, Surface, Tint};
use crate::monuments::Frame;

/// A balcony at each end of the front: how long, how far out, how high its railing.
const BALCONY: (f32, f32, f32) = (7.0, 1.1, 1.0);
/// How thick the slab of a balcony is.
const SLAB: f32 = 0.3;
/// The bracket under a balcony, drawn in a square of side one: a scroll
/// that swells under the slab and curls back to the wall.
const BRACKET: [(f32, f32); 10] = [
    (0.0, 0.0),
    (0.2, 0.0),
    (0.3, 0.14),
    (0.28, 0.34),
    (0.5, 0.46),
    (0.62, 0.66),
    (0.9, 0.74),
    (1.0, 0.86),
    (1.0, 1.0),
    (0.0, 1.0),
];
/// How wide a bracket is, how far out it reaches, how high it is.
const CONSOLE: (f32, f32, f32) = (0.28, 0.85, 0.6);
/// The pieces a ring of a railing is bent in.
const BENDS: usize = 10;
/// The zinc of a downpipe, and how thick the pipe is.
const ZINC: Tint = [0.4, 0.41, 0.38, 1.0];
const PIPE: f32 = 0.055;

/// A balcony over the first and the last arch: a slab with a moulded
/// edge on scrolled brackets, and a railing. Where the portico goes round
/// the corner the balcony goes with it, as far on that side.
pub(super) fn balconies(site: &Site, parts: &mut Parts) {
    let (long, _, _) = BALCONY;
    if site.length < 3.0 * long || site.front.bays() < 3 {
        return;
    }
    let deck = site.top + 0.02 + SLAB;
    let (left, right) = ((0.0, long), (site.length - long, site.length));
    for (hand, x) in [(Hand::Left, left), (Hand::Right, right)] {
        match site.front.flank(hand) {
            Some((_, length)) => {
                around_the_corner(site, hand, long.min(length - 0.5), deck, parts);
            }
            None => straight(site, x, deck, parts),
        }
    }
}

/// The moulded edge of the slab of a balcony.
fn edge(deck: f32) -> Vec<(f32, f32)> {
    scaled(&BAND, 0.08, (deck - SLAB, SLAB))
}

/// The brackets under a stretch of balcony, four to a full one.
fn brackets(site: &Site, frame: &Frame, x: (f32, f32), deck: f32, stone: &mut MeshBuffer) {
    let (wide, reach, high) = CONSOLE;
    let scroll = scaled(&BRACKET, reach, (deck - SLAB - high, high));
    let level = Bed::level(frame, 0.0);
    for bracket in 0..4_u8 {
        let middle = x.0 + (f32::from(bracket) + 0.5) * (x.1 - x.0) / 4.0;
        let across = [(middle - wide * 0.5, 0.0), (middle + wide * 0.5, 0.0)];
        sweep(stone, &level, &across, &scroll, false, site.stone);
    }
}

/// A balcony along the front only.
fn straight(site: &Site, x: (f32, f32), deck: f32, parts: &mut Parts) {
    let (frame, (_, out, _)) = (&site.frame, BALCONY);
    let level = Bed::level(frame, 0.0);
    // The moulded edge closes the slab above and below: it needs no body.
    let proud = (0.0, out - 0.08);
    wrapped(&mut parts.stone, &level, x, proud, &edge(deck), site.stone);
    brackets(site, frame, x, deck, &mut parts.stone);
    railing(frame, x, (true, true), deck, &mut parts.iron);
}

/// A balcony that turns the corner at an end of the front, `long` metres on
/// each side of it.
fn around_the_corner(site: &Site, hand: Hand, long: f32, deck: f32, parts: &mut Parts) {
    let (front, out) = (site.front, BALCONY.1);
    let reach = out - 0.08;
    // Its outline, in the frame of the front: from the wall of the flank
    // around the corner to the wall of the front, and what is inside it.
    let (path, lids) = match hand {
        Hand::Left => (
            [
                (0.0, long),
                (-reach, long),
                (-reach, -reach),
                (long, -reach),
                (long, 0.0),
            ],
            [
                ((-reach, 0.0), (-reach, long)),
                ((0.0, long), (-reach, 0.0)),
            ],
        ),
        Hand::Right => {
            let end = site.length;
            (
                [
                    (end - long, 0.0),
                    (end - long, -reach),
                    (end + reach, -reach),
                    (end + reach, long),
                    (end, long),
                ],
                [
                    ((end, end + reach), (-reach, long)),
                    ((end - long, end), (-reach, 0.0)),
                ],
            )
        }
    };
    let level = Bed::level(&site.frame, 0.0);
    let stone = &mut parts.stone;
    sweep(stone, &level, &path, &edge(deck), false, site.stone);
    for (x, z) in lids {
        for (height, toward) in [(deck - SLAB, -Vec3::Y), (deck, Vec3::Y)] {
            let at = |x: f32, z: f32| site.frame.at(x, height, z);
            let lid = [at(x.0, z.0), at(x.1, z.0), at(x.1, z.1), at(x.0, z.1)];
            Frame::panel(stone, lid, toward, site.frame.x, site.stone);
        }
    }
    // On the front, and on the flank in a frame of its own whose left end
    // or right end is the corner.
    let side = match hand {
        Hand::Left => Frame::new(front.from(), front.towards()),
        Hand::Right => Frame::new(front.to(), -front.towards()),
    };
    let (here, there) = match hand {
        Hand::Left => ((0.0, long), (-long, 0.0)),
        Hand::Right => ((site.length - long, site.length), (0.0, long)),
    };
    brackets(site, &site.frame, here, deck, stone);
    brackets(site, &side, there, deck, stone);
    // The two railings meet over the corner of the slab.
    let past = out - 0.06;
    let iron = &mut parts.iron;
    if hand == Hand::Left {
        railing(&site.frame, (-past, long), (false, true), deck, iron);
        railing(&side, (-long, past), (true, false), deck, iron);
    } else {
        railing(
            &site.frame,
            (here.0, here.1 + past),
            (true, false),
            deck,
            iron,
        );
        railing(&side, (-past, long), (false, true), deck, iron);
    }
}

/// A flat ring of iron standing in the plane of a railing, seen from both sides.
fn ring(iron: &mut MeshBuffer, frame: &Frame, (x, y, z): (f32, f32, f32), radius: f32) {
    let bar = 0.022;
    let point = |bend: usize, reach: f32| {
        let (sin, cos) = (bend as f32 * TAU / BENDS as f32).sin_cos();
        frame.at(x + reach * cos, y + reach * sin, z)
    };
    for bend in 0..BENDS {
        let piece = [
            point(bend, radius - bar),
            point(bend + 1, radius - bar),
            point(bend + 1, radius),
            point(bend, radius),
        ];
        Frame::panel(iron, piece, frame.z, frame.x, IRON);
        Frame::panel(iron, piece, -frame.z, frame.x, IRON);
    }
}

/// The railing of a balcony: standards, two rails, and between them
/// panels of scrolls — large rings in a row, small ones above and below
/// where two of them meet. At the ends that are asked (`back`) it goes back
/// to the wall.
fn railing(
    frame: &Frame,
    (from, to): (f32, f32),
    back: (bool, bool),
    deck: f32,
    iron: &mut MeshBuffer,
) {
    let (_, out, rail) = BALCONY;
    let (top, face) = (deck + rail, -out + 0.06);
    let panels = (((to - from) / 1.75).round() as u16).max(1);
    let wide = (to - from - 0.05) / f32::from(panels);
    for standard in 0..=panels {
        let x = from + f32::from(standard) * wide;
        let post = [
            (x, x + 0.05),
            (deck, top + 0.07),
            (face - 0.025, face + 0.025),
        ];
        boxed(iron, frame, post, false, IRON);
    }
    for (low, high) in [(deck + 0.07, deck + 0.1), (top - 0.04, top)] {
        let along = [(from, to), (low, high), (face - 0.02, face + 0.02)];
        boxed(iron, frame, along, true, IRON);
        for (end, _) in [(from, back.0), (to - 0.04, back.1)]
            .into_iter()
            .filter(|(_, asked)| *asked)
        {
            let rail = [(end, end + 0.04), (low, high), (face, 0.0)];
            boxed(iron, frame, rail, true, IRON);
        }
    }
    // Between two standards: as many large rings as fit, touching.
    let (low, high) = (deck + 0.1, top - 0.04);
    let middle = f32::midpoint(low, high);
    let count = ((wide - 0.05) / 0.5).floor().max(1.0);
    let large = (wide - 0.05) / count * 0.5;
    let small = ((high - low) * 0.5 - large).clamp(0.05, large) * 0.5;
    for panel in 0..panels {
        let start = from + f32::from(panel) * wide + 0.05;
        for at in 0..count as u16 {
            let x = start + (f32::from(at) * 2.0 + 1.0) * large;
            ring(
                iron,
                frame,
                (x, middle, face),
                large.min((high - low) * 0.5),
            );
            if at > 0 {
                for y in [low + small, high - small] {
                    ring(iron, frame, (x - large, y, face), small);
                }
            }
        }
    }
    // The two ends: plain bars back to the wall.
    for (end, _) in [(from, back.0), (to - 0.03, back.1)]
        .into_iter()
        .filter(|(_, asked)| *asked)
    {
        for bar in 1..=6_u8 {
            let z = face * f32::from(bar) / 7.0;
            let upright = [(end, end + 0.03), (deck, top), (z - 0.012, z + 0.012)];
            boxed(iron, frame, upright, false, IRON);
        }
    }
}

/// A round pipe from one point to another.
fn tube(iron: &mut MeshBuffer, from: Vec3, to: Vec3) {
    const SIDES: usize = 6;
    let Some(along) = (to - from).try_normalize() else {
        return;
    };
    // Two directions square to the pipe.
    let aside = along.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let other = along.cross(aside);
    let tile = Surface::Metal.tile_metres();
    let rim: Vec<(u32, u32)> = (0..=SIDES)
        .map(|side| {
            let (sin, cos) = (side as f32 * TAU / SIDES as f32).sin_cos();
            let out = aside * cos + other * sin;
            let u = side as f32 / SIDES as f32;
            let uv = |v: f32| glam::Vec2::new(u * TAU * PIPE, v) / tile;
            (
                iron.vertex(from + out * PIPE, out, uv(0.0), ZINC),
                iron.vertex(to + out * PIPE, out, uv(from.distance(to)), ZINC),
            )
        })
        .collect();
    for pair in rim.windows(2) {
        let ((low, high), (next_low, next_high)) = (pair[0], pair[1]);
        iron.face(low, next_high, high);
        iron.face(low, next_low, next_high);
    }
}

/// A downpipe straight down the wall, from the eaves to the cornice of the
/// portico, `at` metres along it.
pub(super) fn down_the_wall(site: &Site, at: f32, iron: &mut MeshBuffer) {
    let eaves = site
        .front
        .eaves()
        .map_or(site.eaves - 0.38, |eaves| site.floor + eaves.foot);
    let point = |height: f32| site.frame.at(at, height, -PIPE - 0.03);
    tube(iron, point(eaves), point(site.top));
}

/// The downpipes: straight down the wall from the eaves to the cornice of
/// the portico; one that goes on steps aside and forward around the
/// entablature, then runs down its pier to the ground.
pub(super) fn downpipes(site: &Site, iron: &mut MeshBuffer) {
    let (front, frame) = (site.front, &site.frame);
    let eaves = front
        .eaves()
        .map_or(site.eaves - 0.38, |eaves| site.floor + eaves.foot);
    let on_the_wall = -PIPE - 0.03;
    for &Downpipe { at, foot } in front.downpipes() {
        let Some(foot) = foot else {
            down_the_wall(site, at, iron);
            continue;
        };
        // On a pilaster it stands further out than on the bare pier.
        let on_a_pilaster = site
            .piers()
            .iter()
            .any(|middle| (foot - middle).abs() < STRIP.0 * 0.5);
        let on_the_pier = on_the_wall - if on_a_pilaster { STRIP.1 } else { 0.0 };
        let clear = -ENTABLATURE_REACH - PIPE - 0.04;
        let under = site.top - CROWN.1 - CROWN.0;
        let ground = site.under(frame, (foot, foot), (-PEDESTAL.3, -PEDESTAL.3));
        let way = [
            frame.at(at, eaves, on_the_wall),
            frame.at(at, site.top + 0.45, on_the_wall),
            frame.at(foot, site.top + 0.08, clear),
            frame.at(foot, site.top - CROWN.1, clear),
            frame.at(foot, under - 0.3, on_the_pier),
            frame.at(foot, site.floor + PEDESTAL.1 + 0.3, on_the_pier),
            frame.at(foot, site.floor + PEDESTAL.1, -PEDESTAL.3 - PIPE - 0.03),
            frame.at(foot, ground, -PEDESTAL.3 - PIPE - 0.03),
        ];
        for pair in way.windows(2) {
            tube(iron, pair[0], pair[1]);
        }
    }
}
