//! What ends a medieval front at the top: a parapet with its merlons on a
//! cornice of dentils, and the rows of stones that stand out of the wall
//! under it.

use glam::Vec3;
use rimini_domain::front::{Battlements, Merlon, MerlonPlace, StoneRow, gable_at};
use rimini_domain::math::sin_cos;

use super::{Parts, Site, archetti, boxed, rect};
use crate::mesh::{MeshBuffer, Tint, shade, tint};
use crate::monuments::Frame;

/// A dentil and the gap after it: how wide each is, and how far a dentil stands out.
const DENTIL: (f32, f32, f32) = (0.14, 0.14, 0.09);

/// How many straight pieces each half of a swallowtail is drawn with.
const PIECES: u8 = 3;
/// A putlog hole: half as wide as this, which is how high it is.
const HOLE: f32 = 0.16;
/// The dark of a hole in a wall.
const DARK: Tint = [0.16, 0.13, 0.11, 1.0];

/// Builds the rows of stones of a front and, when it ends in them, its merlons.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let front = site.front;
    let places = front.merlon_places();
    crowned(site, front.stones(), front.battlements(), &places, parts);
}

/// The same along any wall of the building: `site` is laid along that
/// wall, and the stones and the merlons are those that fit its length.
pub(super) fn along(
    site: &Site,
    stones: &[StoneRow],
    battlements: Option<Battlements>,
    parts: &mut Parts,
) {
    let places = battlements.map_or_else(Vec::new, |merlons| merlons.places(site.length, None));
    crowned(site, stones, battlements, &places, parts);
}

/// Stones, merlons at their `places`, dentils and little arches along the
/// wall `site` is laid along.
fn crowned(
    site: &Site,
    stones: &[StoneRow],
    battlements: Option<Battlements>,
    places: &[MerlonPlace],
    parts: &mut Parts,
) {
    let frame = &site.frame;
    for row in stones {
        let foot = site.floor + row.foot;
        for middle in row.middles() {
            let across = (middle - row.width * 0.5, middle + row.width * 0.5);
            let stone = [across, (foot, foot + row.height), (-row.reach, 0.0)];
            boxed(&mut parts.stone, frame, stone, true, site.stone);
        }
    }
    if let Some(arches) = site.front.gothic().archetti {
        archetti::build(site, &arches, parts);
    }
    if let Some(battlements) = battlements {
        merlons(site, &battlements, places, parts);
        let sill = site.floor + battlements.sill;
        let run = ((0.0, sill), (site.length, sill));
        parapet(site, run, battlements.thick, parts);
        if let Some((from, to)) = battlements.dentils {
            dentils(site, (site.floor + from, site.floor + to), parts);
        }
    }
}

/// What ends a gabled wall: the wall between the parapet of the front and
/// the one that climbs over it, and the merlons that climb with it. The
/// stretch `site` is laid along starts `start` from the beginning of the
/// whole wall, `whole` metres long; the parapet climbs by `rise` to its middle.
pub(super) fn gabled(
    site: &Site,
    battlements: &Battlements,
    (start, whole, rise): (f32, f32, f32),
    parts: &mut Parts,
) {
    let (frame, thick) = (&site.frame, battlements.thick);
    let sill = site.floor + battlements.sill;
    let top = |x: f32| sill + gable_at(whole, rise, start + x);
    // The slopes that show on this stretch: one, or two that meet at the ridge.
    let ridge = whole * 0.5 - start;
    let mut ends = vec![0.0];
    if ridge > 0.05 && ridge < site.length - 0.05 {
        ends.push(ridge);
    }
    ends.push(site.length);
    for pair in ends.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let face = [(from, sill), (to, sill), (to, top(to)), (from, top(from))];
        frame.upright(&mut parts.wall, -1.0, 0.0, &face, site.brick);
        parapet(site, ((from, top(from)), (to, top(to))), thick, parts);
    }
    // The merlons of the whole wall, those whose middle is on this stretch:
    // one across the cut between two stretches is whole on one of them.
    let places: Vec<MerlonPlace> = battlements
        .climbing(whole, rise)
        .into_iter()
        .filter(|place| {
            let middle = f32::midpoint(place.from, place.to);
            (start..start + site.length).contains(&middle)
        })
        .map(|place| MerlonPlace {
            from: place.from - start,
            to: place.to - start,
            ..place
        })
        .collect();
    merlons(site, battlements, &places, parts);
}

/// The top of a merlon as a line from its left end to its right one, cut
/// where it steps: a square one is one stretch, a swallowtail two horns
/// that come down round to the notch between them, the high merlon in the
/// middle six of them that climb in two steps.
fn tops(battlements: &Battlements, place: &MerlonPlace, floor: f32) -> Vec<Vec<(f32, f32)>> {
    let (x0, x1, top) = (place.from, place.to, floor + place.top);
    let middle = f32::midpoint(x0, x1);
    let Merlon::Swallowtail { notch } = battlements.shape else {
        return vec![vec![(x0, top), (x1, top)]];
    };
    // A horn: from its tip, level, round and down to the notch.
    let horn = |tip: f32, foot: f32, top: f32| -> Vec<(f32, f32)> {
        let line = (0..=PIECES).map(|piece| {
            let turn = f32::from(piece) / f32::from(PIECES) * core::f32::consts::FRAC_PI_2;
            let (sin, cos) = sin_cos(turn);
            (tip + (foot - tip) * sin, top - notch * (1.0 - cos))
        });
        if tip < foot {
            line.collect()
        } else {
            line.rev().collect()
        }
    };
    if !place.high {
        return vec![horn(x0, middle, top), horn(x1, middle, top)];
    }
    // Shoulders as high as the other merlons, a step half way up, the top.
    let low = floor + battlements.top;
    let (step, sixth) = (f32::midpoint(low, top), (x1 - x0) / 6.0);
    let at = |sixths: f32| x0 + sixth * sixths;
    vec![
        horn(x0, at(1.0), low),
        horn(at(1.0), at(2.0), step),
        horn(at(2.0), middle, top),
        horn(at(4.0), middle, top),
        horn(at(5.0), at(4.0), step),
        horn(x1, at(5.0), low),
    ]
}

/// The merlons at their places.
fn merlons(site: &Site, battlements: &Battlements, places: &[MerlonPlace], parts: &mut Parts) {
    let (frame, thick) = (&site.frame, battlements.thick);
    let at = |x: f32, y: f32, z: f32| frame.at(x, y, z);
    let caps = site.front.gothic().caps.map_or(site.stone, tint);
    for place in places {
        let tops = tops(battlements, place, site.floor);
        // The parapet it stands on, level or climbing.
        let slope = (place.sill.1 - place.sill.0) / (place.to - place.from).max(0.01);
        let sill = |x: f32| site.floor + place.sill.0 + slope * (x - place.from);
        // The upright edges: the two ends from the parapet, and every step
        // between two stretches of the top, facing the lower one.
        let mut edges = Vec::new();
        if let (Some(first), Some(last)) = (
            tops.first().and_then(|line| line.first()),
            tops.last().and_then(|line| line.last()),
        ) {
            edges.push((first.0, sill(first.0), first.1, -1.0_f32));
            edges.push((last.0, sill(last.0), last.1, 1.0));
        }
        for pair in tops.windows(2) {
            if let (Some(left), Some(right)) = (pair[0].last(), pair[1].first())
                && (left.1 - right.1).abs() > 1e-3
            {
                let outwards = if left.1 < right.1 { -1.0 } else { 1.0 };
                edges.push((left.0, left.1.min(right.1), left.1.max(right.1), outwards));
            }
        }
        for (from, to) in tops
            .iter()
            .flat_map(|line| line.windows(2).map(|pair| (pair[0], pair[1])))
        {
            for (side, z, light) in [(-1.0, 0.0, 1.0), (1.0, thick, 0.85)] {
                let face = [(from.0, sill(from.0)), (to.0, sill(to.0)), to, from];
                frame.upright(&mut parts.wall, side, z, &face, shade(site.brick, light));
            }
            // The top is capped with stone.
            let cap = [
                at(from.0, from.1, 0.0),
                at(to.0, to.1, 0.0),
                at(to.0, to.1, thick),
                at(from.0, from.1, thick),
            ];
            Frame::panel(&mut parts.stone, cap, Vec3::Y, frame.x, caps);
        }
        for (x, low, high, outwards) in edges {
            let flank = [
                at(x, low, 0.0),
                at(x, low, thick),
                at(x, high, thick),
                at(x, high, 0.0),
            ];
            let colour = shade(site.brick, 0.9);
            Frame::panel(&mut parts.wall, flank, frame.x * outwards, frame.z, colour);
        }
    }
}

/// The top and the back of a stretch of parapet, from `run.0` to `run.1`
/// along the wall and up.
fn parapet(site: &Site, (from, to): ((f32, f32), (f32, f32)), thick: f32, parts: &mut Parts) {
    let frame = &site.frame;
    let walk = [
        frame.at(from.0, from.1, 0.0),
        frame.at(to.0, to.1, 0.0),
        frame.at(to.0, to.1, thick),
        frame.at(from.0, from.1, thick),
    ];
    let caps = site.front.gothic().caps.map_or(site.stone, tint);
    let stone = shade(caps, 0.9);
    Frame::panel(&mut parts.stone, walk, Vec3::Y, frame.x, stone);
    let behind = [
        (from.0, from.1 - 1.1),
        (to.0, to.1 - 1.1),
        (to.0, to.1),
        (from.0, from.1),
    ];
    let brick = shade(site.brick, 0.85);
    frame.upright(&mut parts.wall, 1.0, thick, &behind, brick);
}

/// A place on a wall that something takes: along it, and up.
pub(super) type Taken = ((f32, f32), (f32, f32));

/// The holes the scaffolding of the builders left in a wall, those that
/// show above `bottom` and keep clear of what opens there.
pub(super) fn putlogs(site: &Site, bottom: f32, taken: &[Taken], mesh: &mut MeshBuffer) {
    let Some(holes) = &site.front.gothic().putlogs else {
        return;
    };
    let half = HOLE * 0.5;
    for row in &holes.rows {
        let y = (site.floor + row - half, site.floor + row + half);
        for middle in holes.middles(site.length) {
            let x = (middle - half, middle + half);
            let clear = taken.iter().all(|(along, up)| {
                x.1 + 0.2 <= along.0 || along.1 + 0.2 <= x.0 || y.1 + 0.2 <= up.0 || up.1 <= y.0
            });
            if clear && y.0 >= bottom + 0.2 {
                site.frame.upright(mesh, -1.0, -0.008, &rect(x, y), DARK);
            }
        }
    }
}

/// A cornice of dentils along the whole front: a fillet over a row of teeth.
fn dentils(site: &Site, (from, to): (f32, f32), parts: &mut Parts) {
    let frame = &site.frame;
    let (wide, gap, out) = DENTIL;
    let teeth = from + (to - from) * 0.6;
    // At a corner that sticks out it meets the one of the next wall.
    let past = site.past_the_corners(out + 0.03);
    let fillet = [
        (-past.0, site.length + past.1),
        (teeth, to),
        (-out - 0.03, 0.0),
    ];
    boxed(&mut parts.stone, frame, fillet, true, site.stone);
    let mut x = 0.0;
    while x + wide <= site.length {
        let tooth = [(x, x + wide), (from, teeth), (-out, 0.0)];
        boxed(&mut parts.stone, frame, tooth, true, site.stone);
        x += wide + gap;
    }
}
