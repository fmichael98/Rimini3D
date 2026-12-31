//! A cornice of little round arches on corbels, as medieval builders put
//! under a parapet: a band on top, and under it a corbel at every step
//! with a little arch from one to the next. It is of the brick of the
//! wall, a little darker where the weather stays.

use glam::Vec3;
use rimini_domain::front::Archetti;
use rimini_domain::math::sin_cos;

use super::{Parts, Site, boxed};
use crate::mesh::shade;
use crate::monuments::Frame;

/// How far the cornice stands out of the wall.
const OUT: f32 = 0.12;
/// How many straight pieces a little arch is drawn with.
const PIECES: u8 = 2;

/// Builds the cornice along the whole wall `site` is laid along: as many
/// arches as fit its length at the pitch nearest to the one measured.
pub(super) fn build(site: &Site, arches: &Archetti, parts: &mut Parts) {
    let frame = &site.frame;
    let (from, to) = (site.floor + arches.from, site.floor + arches.to);
    let count = (site.length / arches.pitch).round().clamp(1.0, 400.0);
    let pitch = site.length / count;
    // A band on top, corbels a third of the height, the arches between.
    let (band, corbel) = ((to - from) * 0.25, ((to - from) * 0.3, pitch * 0.3));
    let springing = from + corbel.0;
    let radius = (pitch - corbel.1) * 0.5;
    let rise = radius.min(to - band - springing - 0.02).max(0.02);
    let wall = &mut parts.wall;
    let (brick, under) = (shade(site.brick, 0.93), shade(site.brick, 0.7));
    // At a corner that sticks out it meets the one of the next wall.
    let past = site.past_the_corners(OUT + 0.04);
    let fillet = [
        (-past.0, site.length + past.1),
        (to - band, to),
        (-OUT - 0.04, 0.0),
    ];
    boxed(wall, frame, fillet, true, brick);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole number from 1 to 400, clamped just above"
    )]
    let cells = count as u16;
    for cell in 0..=cells {
        let at = f32::from(cell) * pitch;
        // The corbel on the line between two arches; half a one at each end.
        let across = (
            (at - corbel.1 * 0.5).max(0.0),
            (at + corbel.1 * 0.5).min(site.length),
        );
        boxed(
            wall,
            frame,
            [across, (from, springing), (-OUT, 0.0)],
            true,
            brick,
        );
        if cell == cells {
            break;
        }
        let middle = at + pitch * 0.5;
        let arc: Vec<(f32, f32)> = (0..=PIECES)
            .map(|piece| {
                let angle = std::f32::consts::PI * (1.0 - f32::from(piece) / f32::from(PIECES));
                let (sin, cos) = sin_cos(angle);
                (middle + radius * cos, springing + rise * sin)
            })
            .collect();
        for pair in arc.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            // The face over the arch, up to the band, and its underside.
            let face = [(x0, y0), (x1, y1), (x1, to - band), (x0, to - band)];
            frame.upright(wall, -1.0, -OUT, &face, brick);
            let soffit = [
                frame.at(x0, y0, -OUT),
                frame.at(x1, y1, -OUT),
                frame.at(x1, y1, 0.0),
                frame.at(x0, y0, 0.0),
            ];
            Frame::panel(wall, soffit, -Vec3::Y, frame.x, under);
        }
        // Over each corbel, between the foot of an arch and the next.
        for (x0, x1) in [(at, middle - radius), (middle + radius, at + pitch)] {
            let face = [
                (x0, springing),
                (x1, springing),
                (x1, to - band),
                (x0, to - band),
            ];
            frame.upright(wall, -1.0, -OUT, &face, brick);
        }
    }
}
