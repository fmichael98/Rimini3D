//! The piers at the two ends of a front: rusticated in courses, with a
//! banded column against each face, on its pedestal, and the cushion the
//! last arch springs from.

use glam::Vec3;
use rimini_domain::front::{CornerColumn, Hand};

use super::moulding::{BASE, Bed, CAPITAL, scaled, sweep, wrapped};
use super::{CROWN, CUSHION, PEDESTAL, Parts, Site, boxed};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::Frame;

/// How far a course of rustication stands out, and the joint between two.
const COURSE: (f32, f32) = (0.05, 0.03);
/// How much of a column stands clear of the wall, as a share of its
/// diameter; how much wider than the shaft its pedestal is on each side.
/// Shared with who walks around it.
const CLEAR: f32 = rimini_domain::floor::portico::COLUMN_CLEAR;
const MARGIN: f32 = rimini_domain::floor::portico::PEDESTAL_MARGIN;
/// How far a band of a column stands out of its shaft.
const BAND: f32 = 0.06;
/// The faces of a round shaft.
const SIDES: u32 = 12;
/// The course of a column nobody gave the rustication of.
const DRUM: f32 = 0.31;

/// Where the entablature steps forward over the columns of the front:
/// from where to where, and how far out.
pub(super) fn forward(site: &Site) -> Vec<(f32, f32, f32)> {
    let Some(column) = site.front.column() else {
        return Vec::new();
    };
    let (half, (west, east)) = (column.diameter * 0.5 + 0.1, site.front.corners());
    let out = column.diameter * CLEAR + 0.1;
    [west * 0.5, site.length - east * 0.5]
        .map(|middle| (middle - half, middle + half, out))
        .to_vec()
}

/// Builds what the piers at the two ends have of their own.
pub(super) fn piers(site: &Site, parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let ((first, last), thick, length) = (front.corners(), front.thick(), site.length);
    let (left, right) = front.square_ends();
    // Around each pier with its outside on the right: the side wall (where
    // the building turns square), the face, the inside of the last arch.
    let mut west = vec![(0.0, 0.0), (first, 0.0), (first, thick)];
    let mut east = vec![(length - last, thick), (length - last, 0.0), (length, 0.0)];
    // Where the portico goes round, the pier ends at the first arch there.
    let jamb = |hand: Hand| {
        let (flank, _) = front.flank(hand)?;
        flank.arches.first().map(|arch| arch.span().0)
    };
    if left {
        west.insert(0, (0.0, jamb(Hand::Left).unwrap_or(thick)));
        west.splice(0..0, jamb(Hand::Left).map(|jamb| (thick, jamb)));
    }
    if right {
        east.push((length, jamb(Hand::Right).unwrap_or(thick)));
        east.extend(jamb(Hand::Right).map(|jamb| (length - thick, jamb)));
    }
    if let Some(course) = front.rustic() {
        for path in [&west, &east] {
            rustication(site, path, course, &mut parts.stone);
        }
    }
    // The cushion of the last arch turns a little onto the face and onto the back.
    let springing = site.floor + front.springing();
    let cushion = scaled(&CAPITAL, CUSHION.1, (springing - CUSHION.0, CUSHION.0));
    let level = Bed::level(frame, 0.0);
    for path in [
        [
            (first - 0.25, 0.0),
            (first, 0.0),
            (first, thick),
            (first - 0.6, thick),
        ],
        [
            (length - last + 0.6, thick),
            (length - last, thick),
            (length - last, 0.0),
            (length - last + 0.25, 0.0),
        ],
    ] {
        sweep(&mut parts.stone, &level, &path, &cushion, false, site.stone);
    }
    let Some(column) = front.column() else {
        return;
    };
    let course = front.rustic().unwrap_or(DRUM);
    for middle in [first * 0.5, length - last * 0.5] {
        self::column(site, frame, middle, (column, course), &mut parts.stone);
    }
    // Around the corner the side wall has its own, the same distance from the edge.
    let towards = front.towards();
    if left {
        let side = Frame::new(front.from(), towards);
        self::column(
            site,
            &side,
            -first * 0.5,
            (column, course),
            &mut parts.stone,
        );
    }
    if right {
        let side = Frame::new(front.to(), -towards);
        self::column(site, &side, last * 0.5, (column, course), &mut parts.stone);
    }
}

/// Courses of stone in relief, one above the other with a joint between,
/// from the floor to the entablature, along `path`.
fn rustication(site: &Site, path: &[(f32, f32)], course: f32, stone: &mut MeshBuffer) {
    let level = Bed::level(&site.frame, 0.0);
    let (out, joint) = COURSE;
    let until = site.top - CROWN.1;
    let mut low = site.floor;
    while low + course <= until + 0.01 {
        let high = low + course;
        let profile = [
            (0.0, low + joint),
            (out - 0.02, low + joint),
            (out, low + joint + 0.02),
            (out, high - 0.02),
            (out - 0.02, high),
            (0.0, high),
        ];
        sweep(stone, &level, path, &profile, false, site.stone);
        low = high;
    }
}

/// A ring of a round shaft between two heights, wider or narrower at its two ends.
fn drum(stone: &mut MeshBuffer, foot: Vec3, radii: (f32, f32), height: f32, tint: Tint) {
    let tile = Surface::Stone.tile_metres();
    stone.post(foot, radii, height, SIDES, tile, tint);
}

/// A column against the wall of `frame` at `middle`: a pedestal from the
/// ground, a shaft of plain drums and bands in turn, a capital under the
/// entablature.
fn column(
    site: &Site,
    frame: &Frame,
    middle: f32,
    (column, course): (CornerColumn, f32),
    stone: &mut MeshBuffer,
) {
    let radius = column.diameter * 0.5;
    // The axis of the shaft, in front of the wall.
    let out = column.diameter * CLEAR - radius;
    let (foot, head) = (site.floor + column.foot, site.floor + column.head);
    let level = Bed::level(frame, 0.0);
    // The pedestal: a die with base and cap, and the round foot of the shaft on it.
    let half = radius + MARGIN;
    let x = (middle - half, middle + half);
    let proud = out + half;
    let die = foot - 0.24;
    // A plinth level with those of the other piers, down to the ground.
    let low = site.floor + PEDESTAL.0;
    let (wider, deep) = ((x.0 - 0.05, x.1 + 0.05), (-proud - 0.05, 0.0));
    let plinth = [wider, (site.under(frame, wider, deep), low), deep];
    boxed(stone, frame, plinth, false, site.stone);
    // The cap closes the die from above.
    let body = [x, (low, die - 0.2), (-proud, 0.0)];
    boxed(stone, frame, body, false, site.stone);
    let base = scaled(&BASE, 0.05, (low, 0.16));
    wrapped(stone, &level, x, (0.0, proud), &base, site.stone);
    let cap = scaled(&CAPITAL, 0.07, (die - 0.2, 0.2));
    wrapped(stone, &level, x, (0.0, proud), &cap, site.stone);
    let axis = |height: f32| frame.at(middle, height, -out);
    drum(
        stone,
        axis(die),
        (radius + 0.1, radius + 0.1),
        0.12,
        site.stone,
    );
    drum(
        stone,
        axis(die + 0.12),
        (radius + 0.1, radius),
        0.12,
        site.stone,
    );
    // The shaft: a plain drum, then a band that stands out, and so on.
    let (mut low, mut banded) = (foot, false);
    while low < head - 0.01 {
        let high = (low + course).min(head);
        if banded {
            let (edge, wide) = (0.05_f32.min((high - low) * 0.3), radius + BAND);
            let tint = shade(site.stone, 0.96);
            drum(stone, axis(low), (radius, wide), edge, tint);
            drum(
                stone,
                axis(low + edge),
                (wide, wide),
                high - low - 2.0 * edge,
                tint,
            );
            drum(stone, axis(high - edge), (wide, radius), edge, tint);
        } else {
            drum(stone, axis(low), (radius, radius), high - low, site.stone);
        }
        (low, banded) = (high, !banded);
    }
    // The capital: a round that widens, and a square slab under the entablature.
    let under = site.top - CROWN.1;
    let room = under - head;
    if room > 0.05 {
        drum(
            stone,
            axis(head),
            (radius, radius + 0.1),
            room * 0.5,
            site.stone,
        );
        let slab = [
            (middle - radius - 0.12, middle + radius + 0.12),
            (head + room * 0.5, under),
            (-out - radius - 0.12, 0.0),
        ];
        boxed(stone, frame, slab, true, site.stone);
    }
}
