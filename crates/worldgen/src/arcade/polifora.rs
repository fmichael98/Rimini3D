//! A window of several lights: little round arches on colonnettes, dark
//! glass behind, a sill of stone under them and, when it has one, the band
//! of the blind arch that spans the whole window.

use rimini_domain::front::Polifora;

use super::wall::Hole;
use super::{Parts, Site, boxed, rect};
use crate::mesh::{Tint, shade, tint};
use crate::monuments::{Frame, curve};

/// How far behind the face of the wall the glass of a polifora is.
const GLASS: f32 = 0.28;
/// The dark of a room seen through old glass.
const DARK: Tint = [0.16, 0.19, 0.23, 1.0];
/// The band of a blind arch: how wide, how far out of the wall.
const BLIND: (f32, f32) = (0.32, 0.05);

/// The openings of a polifora in the wall: one per light, each ending in
/// its little half circle.
pub(super) fn holes(site: &Site, window: &Polifora) -> Vec<Hole> {
    let radius = window.radius();
    window
        .lights()
        .map(|light| Hole {
            x: (light - radius, light + radius),
            y: (site.floor + window.sill, site.floor + window.head),
            round: true,
        })
        .collect()
}

/// Builds what stands in and around the openings of a polifora.
pub(super) fn build(site: &Site, window: &Polifora, parts: &mut Parts) {
    let frame = &site.frame;
    let (from, to) = window.span();
    let (sill, springing, head) = (
        site.floor + window.sill,
        site.floor + window.springing,
        site.floor + window.head,
    );
    let (radius, mullion) = (window.radius(), window.mullion());
    let glass = rect((from, to), (sill, head));
    frame.upright(&mut parts.glass, -1.0, GLASS, &glass, DARK);
    let stone = &mut parts.stone;
    let jambs = shade(site.stone, 0.9);
    for light in window.lights() {
        // The two sides of each light, through the wall as far as the glass.
        for (jamb, inwards) in [(light - radius, frame.x), (light + radius, -frame.x)] {
            let side = [
                frame.at(jamb, sill, 0.0),
                frame.at(jamb, sill, GLASS),
                frame.at(jamb, springing, GLASS),
                frame.at(jamb, springing, 0.0),
            ];
            Frame::panel(stone, side, inwards, frame.z, jambs);
        }
    }
    // A colonnette with its capital on the stone between two lights.
    let between: Vec<f32> = window.lights().collect();
    for pair in between.windows(2) {
        let middle = f32::midpoint(pair[0], pair[1]);
        let shaft = (mullion * 0.5).min(0.09);
        let column = [
            (middle - shaft, middle + shaft),
            (sill, springing - 0.16),
            (-0.04, 0.0),
        ];
        boxed(stone, frame, column, false, site.stone);
        let half = mullion * 0.5 + 0.03;
        let capital = [
            (middle - half, middle + half),
            (springing - 0.16, springing),
            (-0.07, 0.0),
        ];
        boxed(stone, frame, capital, true, site.stone);
    }
    let ledge = [(from - 0.12, to + 0.12), (sill - 0.14, sill), (-0.14, 0.0)];
    boxed(stone, frame, ledge, true, site.stone);
    if window.blind.is_some() {
        // The great arch over all the lights, springing with the little ones:
        // of the brick of the arches below, when somebody saw they are.
        let (band, colour) = match site.front.gothic().brick_bands {
            Some(brick) => (&mut parts.wall, tint(brick)),
            None => (stone, site.stone),
        };
        let half = window.width() * 0.5;
        let inner = curve(window.axis, half, springing, half);
        let outer = curve(window.axis, half + BLIND.0, springing, half + BLIND.0);
        if inner.len() == outer.len() {
            for (near, far) in inner.windows(2).zip(outer.windows(2)) {
                let piece = [near[0], near[1], far[1], far[0]];
                frame.upright(band, -1.0, -BLIND.1, &piece, colour);
            }
        }
    }
}
