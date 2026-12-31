//! Grates of iron over glass that close the arches of a portico: the low
//! wall they stand on, the dark glass behind, the bars. Who looks at the
//! front sees the arches as they are; nobody walks under them.

use rimini_domain::front::{Grate, Rosette};
use rimini_domain::math::{TAU, sin_cos};

use super::{Parts, Site, boxed, gothic, rect};
use crate::mesh::{MeshBuffer, Tint, shade};
use crate::monuments::Frame;

/// The dark of a hall seen through glass and bars.
const DARK: Tint = [0.12, 0.14, 0.17, 1.0];
/// Wrought iron.
const IRON: Tint = [0.1, 0.1, 0.11, 1.0];
/// The bars: how far apart (read on the photographs), how wide each is drawn.
const BARS: (f32, f32) = (0.2, 0.026);

/// How high the arch is open at `x`, on the line of its inside.
fn height_at(arch: &[(f32, f32)], x: f32) -> Option<f32> {
    arch.windows(2).find_map(|pair| {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let (low, high) = (x0.min(x1), x0.max(x1));
        (x >= low && x <= high && high - low > 1e-6).then(|| y0 + (y1 - y0) * (x - x0) / (x1 - x0))
    })
}

/// The band of iron across the springing of an arch, and the posts of a
/// gate: how high the band is, how wide a post.
const FRAME: (f32, f32) = (0.11, 0.07);
/// The second band of a gate, under the first: the gap between the two, and
/// how high it is.
const LINTEL: (f32, f32) = (0.02, 0.24);
/// The slab of stone on the low wall under a grate: how high, how proud.
const SLAB: (f32, f32) = (0.05, 0.03);
/// The flat bar the ornament hangs from: how far over its middle, how high.
const HANGER: (f32, f32) = (0.1, 0.045);

/// Closes every arch of the front: glass at two thirds of the thickness of
/// the wall, bars in front of it, both on a low wall of brick; a gate goes
/// down to the floor.
pub(super) fn build(site: &Site, grate: Grate, parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let (half, thick) = (front.radius(), front.thick());
    let springing = site.floor + front.springing();
    let (glass, bars) = (thick * 0.66, thick * 0.5);
    for (axis, arch) in front.axes().zip(0_u8..) {
        let (left, right) = (axis - half, axis + half);
        let low = grate.sill_of(arch);
        let sill = site.floor + low;
        if low > 0.01 {
            let wall = [(left, right), (site.floor, sill), (bars - 0.1, glass)];
            boxed(&mut parts.wall, frame, wall, false, shade(site.brick, 0.9));
            let (high, proud) = SLAB;
            let slab = [
                (left, right),
                (sill - high, sill),
                (bars - 0.1 - proud, bars),
            ];
            boxed(&mut parts.stone, frame, slab, true, site.stone);
        }
        let line = gothic::line(front.arch(), axis, half, springing, 0.0);
        // The glass: the whole opening above the low wall.
        let mut outline = vec![(left, sill), (right, sill)];
        outline.extend(line.iter().rev().copied());
        frame.upright(&mut parts.glass, -1.0, glass, &outline, DARK);
        let opening = ((left, right), (sill, springing));
        grid(site, &line, opening, (grate.rosette, bars), parts);
        if let Some(rosette) = grate.rosette {
            ornament(site, &line, (axis, rosette), bars, parts);
        }
        // The band across the springing, and the posts of a gate under it.
        let iron = &mut parts.iron;
        let band = [
            (left, right),
            (springing - FRAME.0, springing),
            (bars - 0.03, bars),
        ];
        boxed(iron, frame, band, true, IRON);
        if grate.gate == Some(arch) {
            let under = springing - FRAME.0 - LINTEL.0;
            let lintel = [
                (left, right),
                (under - LINTEL.1, under),
                (bars - 0.05, bars),
            ];
            boxed(iron, frame, lintel, true, IRON);
            for at in [left + half * 0.46, axis, right - half * 0.46] {
                let post = [
                    (at - FRAME.1 * 0.5, at + FRAME.1 * 0.5),
                    (sill, under - LINTEL.1),
                    (bars - 0.03, bars),
                ];
                boxed(iron, frame, post, false, IRON);
            }
        }
    }
}

/// What of a bar is left beside the square of the ornament: `at` is where
/// the bar is, `along` from where to where it goes, `hole` the square, first
/// the way the bar is placed and then the way it runs.
fn beside(at: f32, along: (f32, f32), hole: Option<Square>) -> Vec<(f32, f32)> {
    match hole {
        Some((across, run)) if (across.0..across.1).contains(&at) => {
            let pieces = [(along.0, run.0.min(along.1)), (run.1.max(along.0), along.1)];
            pieces.into_iter().filter(|(a, b)| b - a > 0.02).collect()
        }
        _ => vec![along],
    }
}

/// A square of a grate: from where to where one way and the other.
type Square = ((f32, f32), (f32, f32));

/// The bars of a grate `z` behind the face: upright ones from its sill up
/// to the line of the arch, level ones from side to side of it; none where
/// the ornament is. They are laid out from the axis, so that the ornament
/// takes the place of whole meshes.
fn grid(
    site: &Site,
    line: &[(f32, f32)],
    ((left, right), (sill, springing)): Square,
    (rosette, z): (Option<Rosette>, f32),
    parts: &mut Parts,
) {
    let (frame, iron, half) = (&site.frame, &mut parts.iron, BARS.1 * 0.5);
    let middle = f32::midpoint(left, right);
    let hole = rosette.map(|rosette| {
        let (up, out) = (site.floor + rosette.at, rosette.side * 0.5 - 0.01);
        ((middle - out, middle + out), (up - out, up + out))
    });
    let top = line.iter().fold(springing, |high, point| high.max(point.1));
    let steps = ((right - left) * 0.5 / BARS.0).ceil().max(0.0) as i16;
    for step in -steps..=steps {
        let x = middle + f32::from(step) * BARS.0;
        if x < left + 0.05 || x > right - 0.05 {
            continue;
        }
        let Some(high) = height_at(line, x) else {
            continue;
        };
        for up in beside(x, (sill, high), hole) {
            let bar = rect((x - half, x + half), up);
            frame.upright(iron, -1.0, z, &bar, IRON);
        }
    }
    // The level ones in step with the middle of the ornament, if any.
    let start = hole.map_or(sill, |(_, (low, high))| f32::midpoint(low, high));
    let below = ((start - sill) / BARS.0).floor();
    let mut y = start - below * BARS.0;
    if y < sill + 0.04 {
        y += BARS.0;
    }
    while y < top - 0.05 {
        // Above the springing a bar is as long as the arch is wide there.
        let (from, to) = if y <= springing {
            (left, right)
        } else {
            width_at(line, y, middle)
        };
        if to - from > 0.1 {
            for across in beside(y, (from, to), hole.map(|(x, up)| (up, x))) {
                let bar = rect(across, (y - half, y + half));
                frame.upright(iron, -1.0, z, &bar, IRON);
            }
        }
        y += BARS.0;
    }
}

/// From where to where an arch is open at a height over its springing.
fn width_at(line: &[(f32, f32)], y: f32, middle: f32) -> (f32, f32) {
    line.iter()
        .filter(|point| point.1 >= y)
        .fold((middle, middle), |(low, high), point| {
            (low.min(point.0), high.max(point.0))
        })
}

/// Half of the leaf that points up, and of one of the two scrolls of the
/// flower in a corner of the square: points as parts of half its side, from
/// the middle of the square. Read on the photographs.
const LEAF: [(f32, f32); 7] = [
    (0.0, 0.97),
    (0.12, 0.84),
    (0.25, 0.66),
    (0.3, 0.46),
    (0.24, 0.3),
    (0.12, 0.2),
    (0.0, 0.17),
];
/// See [`LEAF`]: the scroll beside the stem, over it.
const SCROLL: [(f32, f32); 6] = [
    (0.44, 0.5),
    (0.44, 0.7),
    (0.5, 0.86),
    (0.63, 0.9),
    (0.72, 0.82),
    (0.68, 0.72),
];
/// The stem from near the middle to the corner, thicker at its root.
const STEM: [(f32, f32); 3] = [(0.12, 0.12), (0.45, 0.45), (0.95, 0.95)];
/// How wide the strips of iron are, as parts of half the side.
const STRIP: (f32, f32) = (0.075, 0.13);

/// The ornament of a grate: four leaves up, down and aside, a flower of
/// three points in each corner, a ring in the middle, on a flat bar from
/// side to side of the arch.
fn ornament(
    site: &Site,
    line: &[(f32, f32)],
    (axis, rosette): (f32, Rosette),
    z: f32,
    parts: &mut Parts,
) {
    let (up, half) = (site.floor + rosette.at, rosette.side * 0.5);
    let (over, high) = HANGER;
    let (from, to) = width_at(line, up + over, axis);
    let hanger = [(from, to), (up + over, up + over + high), (z - 0.02, z)];
    boxed(&mut parts.iron, &site.frame, hanger, true, IRON);
    let mut strip = |points: &[(f32, f32)], wide: f32| {
        let placed: Vec<(f32, f32)> = points
            .iter()
            .map(|&(x, y)| (axis + x * half, up + y * half))
            .collect();
        ribbon(
            &mut parts.iron,
            &site.frame,
            &placed,
            wide * half,
            z - 0.015,
        );
    };
    for quarter in 0..4_u8 {
        let (sin, cos) = sin_cos(TAU * 0.25 * f32::from(quarter));
        let turned = |points: &[(f32, f32)], mirror: f32| -> Vec<(f32, f32)> {
            points
                .iter()
                .map(|&(x, y)| (x * mirror * cos - y * sin, x * mirror * sin + y * cos))
                .collect()
        };
        for mirror in [-1.0, 1.0] {
            strip(&turned(&LEAF, mirror), STRIP.0);
        }
        strip(&turned(&STEM, 1.0), STRIP.1);
        strip(&turned(&SCROLL, 1.0), STRIP.0);
        let other: Vec<(f32, f32)> = SCROLL.iter().map(|&(x, y)| (y, x)).collect();
        strip(&turned(&other, 1.0), STRIP.0);
    }
    let ring: Vec<(f32, f32)> = (0..=12_u8)
        .map(|step| {
            let (sin, cos) = sin_cos(TAU * f32::from(step) / 12.0);
            (0.3 * cos, 0.3 * sin)
        })
        .collect();
    strip(&ring, STRIP.0);
}

/// A strip of iron along some points of an upright plane, seen from outside.
fn ribbon(mesh: &mut MeshBuffer, frame: &Frame, points: &[(f32, f32)], wide: f32, z: f32) {
    let way = |from: (f32, f32), to: (f32, f32)| {
        let (x, y) = (to.0 - from.0, to.1 - from.1);
        let long = x.hypot(y).max(1e-6);
        (x / long, y / long)
    };
    // At every point, square to the way the strip goes there.
    let sides: Vec<((f32, f32), (f32, f32))> = (0..points.len())
        .map(|index| {
            let (before, after) = (index.saturating_sub(1), (index + 1).min(points.len() - 1));
            let (x, y) = way(points[before], points[after]);
            let (at, half) = (points[index], wide * 0.5);
            (
                (at.0 - y * half, at.1 + x * half),
                (at.0 + y * half, at.1 - x * half),
            )
        })
        .collect();
    for pair in sides.windows(2) {
        let piece = [pair[0].0, pair[0].1, pair[1].1, pair[1].0];
        frame.upright(mesh, -1.0, z, &piece, IRON);
    }
}
