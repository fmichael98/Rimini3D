//! Walls built from a measured elevation: every opening where somebody
//! measured it, round-headed windows in their moulded bands, doors under
//! their hoods, banded pilasters, a plinth, an entablature under the eaves,
//! a parapet with its piers and, on the main front, the clock.
//!
//! One wall at a time, as the building hands them over: a stretch of wall
//! between two corners, from the ground or from the roof of what stands
//! against it. What goes round the building (plinth, entablature, parapet)
//! is built on every stretch, so that it turns every corner.

use core::f32::consts::PI;

use glam::{Vec2, Vec3};
use rimini_domain::city::Building;
use rimini_domain::elevation::{Bay, BayKind, Clock, Elevation, Face, Parapet};
use rimini_domain::math::to_plan;
use rimini_domain::matter::Matter;

use crate::building::{Style, WallPlane};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};

/// Straight pieces in a half circle.
const SEGMENTS: usize = 12;
/// How deep the glazing sits in the wall.
const DEPTH: f32 = 0.28;
/// How wide the moulded band around a round opening is, and the frame of a square one.
const BAND: f32 = 0.26;
/// How far bands and frames stand out of the wall.
const PROUD: f32 = 0.05;
/// How far a pilaster stands out of the wall, and its grooves behind its face.
const PILASTER: (f32, f32) = (0.1, 0.04);
/// How high a course of a banded pilaster is, groove included, and the groove alone.
const COURSE: (f32, f32) = (0.46, 0.05);
/// How wide a pier of the parapet is, and how thick the parapet.
const PIER: (f32, f32) = (0.5, 0.3);
/// The distance between the piers of an attic nobody measured a parapet on.
const PIERS: f32 = 3.0;
/// The widest doorway closed by two leaves of wood, and how high they are.
const LEAVES: (f32, f32) = (2.0, 2.25);
/// The wood of those leaves.
const DOORS: Tint = [0.42, 0.3, 0.24, 1.0];
/// The glass of the large windows, and the iron of their bars.
const GLASS: Tint = [0.72, 0.78, 0.8, 1.0];
const BARS: Tint = [0.17, 0.14, 0.12, 1.0];
/// Where the hands of a clock nobody can read stand, in turns from twelve: ten past ten.
const HANDS: [(f32, f32); 2] = [(10.0 / 12.0 + 1.0 / 72.0, 0.5), (1.0 / 6.0, 0.8)];

/// The meshes of a wall, each for its material.
#[derive(Default)]
struct Parts {
    wall: MeshBuffer,
    stone: MeshBuffer,
    glass: MeshBuffer,
    bars: MeshBuffer,
    doors: MeshBuffer,
    windows: MeshBuffer,
}

/// A hole in a wall: from where to where along it, and between which heights.
type Hole = ((f32, f32), (f32, f32));

/// One stretch of wall and the heights of what is built on it.
struct Site<'a> {
    plane: &'a WallPlane,
    along: Vec3,
    normal: Vec3,
    /// From where to where along the plane the stretch runs.
    run: (f32, f32),
    /// The foot of the building.
    foot: f32,
    /// Where this stretch begins to show: the foot, or the top of a neighbour.
    bottom: f32,
    /// The top of the plinth.
    plinth: f32,
    /// The bottom of the entablature.
    frieze: f32,
    /// The top of the cornice.
    cornice: f32,
    /// The eaves: where the roof is.
    eaves: f32,
    wall: Tint,
    stone: Tint,
    base: Tint,
    tile: f32,
}

impl Site<'_> {
    /// A box on the wall: between two distances along it, two heights and
    /// two distances out of it (negative: into it).
    fn boxed(
        &self,
        mesh: &mut MeshBuffer,
        s: (f32, f32),
        y: (f32, f32),
        out: (f32, f32),
        tint: Tint,
    ) {
        if s.1 - s.0 < 2e-3 || y.1 - y.0 < 2e-3 || out.1 - out.0 < 2e-3 {
            return;
        }
        let base = self
            .plane
            .at(f32::midpoint(s.0, s.1), y.0, f32::midpoint(out.0, out.1));
        let size = Vec3::new(s.1 - s.0, y.1 - y.0, out.1 - out.0);
        mesh.slab(base, self.along, size, 1.0, tint);
    }

    /// A face parallel to the wall with any outline, counter-clockwise for who looks at it.
    fn fan(&self, mesh: &mut MeshBuffer, points: &[(f32, f32)], out: f32, tile: f32, tint: Tint) {
        let Some(&(s0, y0)) = points.first() else {
            return;
        };
        for pair in points[1..].windows(2) {
            let corners = [
                self.plane.at(s0, y0, out),
                self.plane.at(pair[0].0, pair[0].1, out),
                self.plane.at(pair[1].0, pair[1].1, out),
            ];
            mesh.triangle_mapped(corners, self.along, -Vec3::Y, tile, tint);
        }
    }

    /// A strip that faces along the wall or up and down: the side of
    /// something that stands out, between `(s, y)` pairs at two depths.
    fn side(
        &self,
        mesh: &mut MeshBuffer,
        a: (f32, f32),
        b: (f32, f32),
        out: (f32, f32),
        tint: Tint,
    ) {
        let corners = [
            self.plane.at(a.0, a.1, out.0),
            self.plane.at(b.0, b.1, out.0),
            self.plane.at(b.0, b.1, out.1),
            self.plane.at(a.0, a.1, out.1),
        ];
        let run = (corners[1] - corners[0]).normalize_or(self.along);
        mesh.quad_mapped(corners, run, -self.normal, 1.0, tint);
    }
}

/// The half circle over an opening, from its left foot to its right.
fn half_circle(axis: f32, radius: f32, springing: f32) -> Vec<(f32, f32)> {
    (0..=SEGMENTS)
        .map(|step| {
            let (sin, cos) = (PI - step as f32 * PI / SEGMENTS as f32).sin_cos();
            (axis + radius * cos, springing + radius * sin)
        })
        .collect()
}

/// A wall with rectangular holes: cut into columns at every side of a
/// hole, each column walled wherever no hole covers it.
fn pierced(
    site: &Site,
    mesh: &mut MeshBuffer,
    y: (f32, f32),
    (out, tint, tile): (f32, Tint, f32),
    holes: &[Hole],
) {
    let (from, to) = site.run;
    let mut cuts: Vec<f32> = holes
        .iter()
        .flat_map(|hole| [hole.0.0, hole.0.1])
        .filter(|cut| *cut > from && *cut < to)
        .chain([from, to])
        .collect();
    cuts.sort_by(f32::total_cmp);
    for column in cuts.windows(2) {
        let middle = f32::midpoint(column[0], column[1]);
        let mut across: Vec<(f32, f32)> = holes
            .iter()
            .filter(|hole| hole.0.0 < middle && hole.0.1 > middle)
            .map(|hole| hole.1)
            .collect();
        across.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut low = y.0;
        for (sill, head) in across {
            site.plane.rect(
                mesh,
                tile,
                (column[0], column[1]),
                (low, sill.min(y.1)),
                out,
                tint,
            );
            low = low.max(head);
        }
        site.plane
            .rect(mesh, tile, (column[0], column[1]), (low, y.1), out, tint);
    }
}

/// The wall between the half circle of a round opening and the corners of
/// the square hole it was cut as.
fn spandrels(site: &Site, mesh: &mut MeshBuffer, axis: f32, bay: &Bay) {
    let (radius, springing, head) = (
        bay.width * 0.5,
        site.foot + bay.springing(),
        site.foot + bay.head,
    );
    let arc = half_circle(axis, radius, springing);
    let middle = arc.len() / 2;
    // Left of the crown, then right of it: each a fan from its corner.
    let mut left = vec![(axis - radius, head)];
    left.extend(arc[..=middle].iter().copied());
    let mut right = vec![(axis + radius, head)];
    right.extend(arc[middle..].iter().copied());
    site.fan(mesh, &left, 0.0, site.tile, site.wall);
    site.fan(mesh, &right, 0.0, site.tile, site.wall);
}

/// The glass of a large window and its iron bars: uprights a pane apart,
/// a transom where the arch springs, rays in the fanlight. A doorway no
/// wider than a door has its two leaves of wood under the glass.
fn glazing(site: &Site, parts: &mut Parts, axis: f32, bay: &Bay) {
    let (half, mut sill, springing) = (
        bay.width * 0.5,
        site.foot + bay.sill,
        site.foot + bay.springing(),
    );
    let (glass, bars) = (-DEPTH, -DEPTH + 0.03);
    let tile = Surface::Glass.tile_metres();
    if bay.kind == BayKind::Portal && bay.width <= LEAVES.0 && springing - sill > LEAVES.1 + 0.4 {
        let top = sill + LEAVES.1;
        let (left, right) = ((axis - half, axis), (axis, axis + half));
        site.plane
            .panel(&mut parts.doors, left, (sill, top), glass, DOORS, false);
        site.plane
            .panel(&mut parts.doors, right, (sill, top), glass, DOORS, true);
        sill = top;
    }
    site.plane.rect(
        &mut parts.glass,
        tile,
        (axis - half, axis + half),
        (sill, springing),
        glass,
        GLASS,
    );
    let mut light = vec![(axis, springing)];
    light.extend(half_circle(axis, half, springing).into_iter().rev());
    site.fan(&mut parts.glass, &light, glass, tile, GLASS);
    // Bars 6 cm wide; the transom twice that.
    let bar = 0.03;
    let panes = (bay.width / 0.95).round().max(1.0) as usize;
    let mut upright = |at: f32| {
        site.plane.rect(
            &mut parts.bars,
            1.0,
            (at - bar, at + bar),
            (sill, springing),
            bars,
            BARS,
        );
    };
    for pane in 0..=panes {
        upright(axis - half + bar + (bay.width - 2.0 * bar) * pane as f32 / panes as f32);
    }
    let rows = ((springing - sill) / 1.1).round().max(1.0) as usize;
    for row in 0..=rows {
        let at = sill + bar + (springing - sill - bar) * row as f32 / rows as f32;
        let thick = if row == rows { 2.0 * bar } else { bar };
        site.plane.rect(
            &mut parts.bars,
            1.0,
            (axis - half, axis + half),
            (at - thick, at + thick),
            bars + 0.005,
            BARS,
        );
    }
    for ray in 1..4 {
        let (sin, cos) = (ray as f32 * PI / 4.0).sin_cos();
        let (tip, across) = (
            (axis + half * cos, springing + half * sin),
            (-sin * bar, cos * bar),
        );
        let ray = [
            (axis - across.0, springing - across.1),
            (tip.0 - across.0, tip.1 - across.1),
            (tip.0 + across.0, tip.1 + across.1),
            (axis + across.0, springing + across.1),
        ];
        site.fan(&mut parts.bars, &ray, bars, 1.0, BARS);
    }
}

/// What lines a round opening and stands around it: jambs and soffit, the
/// moulded band with its keystone and imposts, the sill of a window.
fn round_surround(site: &Site, parts: &mut Parts, axis: f32, bay: &Bay) {
    let (half, sill, springing) = (
        bay.width * 0.5,
        site.foot + bay.sill,
        site.foot + bay.springing(),
    );
    let stone = &mut parts.stone;
    let inner = half_circle(axis, half, springing);
    let outer = half_circle(axis, half + BAND, springing);
    // The band is as proud on the jambs as round the head; a doorway stands on the plinth.
    let foot = if bay.kind == BayKind::Portal {
        sill.max(site.plinth)
    } else {
        sill
    };
    for (a, b) in [
        (axis - half - BAND, axis - half),
        (axis + half, axis + half + BAND),
    ] {
        site.boxed(stone, (a, b), (foot, springing), (0.0, PROUD), site.stone);
    }
    for (step, pair) in inner.windows(2).enumerate() {
        let (a, b, c, d) = (outer[step], outer[step + 1], pair[1], pair[0]);
        // The face of the band, its outer edge, and the soffit behind it.
        site.fan(stone, &[d, c, b, a], PROUD, 1.0, site.stone);
        site.side(stone, a, b, (PROUD, 0.0), site.stone);
        site.side(stone, c, d, (PROUD, -DEPTH), shade(site.stone, 0.9));
    }
    for at in [axis - half, axis + half] {
        let (a, b) = if at < axis {
            ((at, springing), (at, sill))
        } else {
            ((at, sill), (at, springing))
        };
        site.side(stone, a, b, (PROUD, -DEPTH), shade(site.stone, 0.9));
    }
    // Imposts where the arch springs, a keystone at its crown.
    for (a, b) in [
        (axis - half - BAND - 0.04, axis - half),
        (axis + half, axis + half + BAND + 0.04),
    ] {
        site.boxed(
            stone,
            (a, b),
            (springing - 0.16, springing),
            (0.0, PROUD + 0.05),
            site.stone,
        );
    }
    let crown = springing + half;
    site.boxed(
        stone,
        (axis - 0.17, axis + 0.17),
        (crown - 0.08, crown + BAND + 0.12),
        (0.0, PROUD + 0.07),
        site.stone,
    );
    if bay.kind == BayKind::Arch {
        site.boxed(
            stone,
            (axis - half - BAND, axis + half + BAND),
            (sill - 0.14, sill),
            (-DEPTH, PROUD + 0.06),
            site.stone,
        );
    }
}

/// A door or a window with a square head: what closes it, its stone frame,
/// and the hood over a door.
fn square(site: &Site, parts: &mut Parts, axis: f32, bay: &Bay, frame: Tint) {
    let (half, sill, head) = (bay.width * 0.5, site.foot + bay.sill, site.foot + bay.head);
    let s = (axis - half, axis + half);
    if bay.kind == BayKind::Door {
        site.plane.panel(
            &mut parts.doors,
            (s.0, axis),
            (sill, head),
            -DEPTH,
            frame,
            false,
        );
        site.plane.panel(
            &mut parts.doors,
            (axis, s.1),
            (sill, head),
            -DEPTH,
            frame,
            true,
        );
    } else {
        site.plane
            .panel(&mut parts.windows, s, (sill, head), -DEPTH, frame, false);
    }
    let stone = &mut parts.stone;
    let foot = if bay.kind == BayKind::Door {
        sill.max(site.plinth)
    } else {
        sill
    };
    // Jambs and lintel stand out of the wall and line the opening.
    site.boxed(
        stone,
        (s.0 - BAND * 0.7, s.0),
        (foot, head),
        (-DEPTH, PROUD),
        site.stone,
    );
    site.boxed(
        stone,
        (s.1, s.1 + BAND * 0.7),
        (foot, head),
        (-DEPTH, PROUD),
        site.stone,
    );
    site.boxed(
        stone,
        (s.0 - BAND * 0.7, s.1 + BAND * 0.7),
        (head, head + BAND * 0.7),
        (-DEPTH, PROUD),
        site.stone,
    );
    if bay.kind == BayKind::Door {
        // A hood on its frieze: a shelf, and a low curved gable over it.
        let (shelf, reach) = (head + BAND * 0.7 + 0.3, half + BAND + 0.12);
        site.boxed(
            stone,
            (axis - reach, axis + reach),
            (shelf, shelf + 0.14),
            (0.0, 0.3),
            site.stone,
        );
        let gable: Vec<(f32, f32)> = half_circle(axis, reach, shelf + 0.14)
            .into_iter()
            .map(|(s, y)| (s, shelf + 0.14 + (y - shelf - 0.14) * 0.3))
            .collect();
        site.fan(
            stone,
            &gable.iter().rev().copied().collect::<Vec<_>>(),
            0.18,
            1.0,
            site.stone,
        );
        for pair in gable.windows(2) {
            site.side(stone, pair[0], pair[1], (0.18, 0.0), site.stone);
        }
    } else {
        site.boxed(
            stone,
            (s.0 - BAND, s.1 + BAND),
            (sill - 0.12, sill),
            (-DEPTH, PROUD + 0.06),
            site.stone,
        );
    }
}

/// A banded pilaster: courses of stone with a groove between one and the next.
fn pilaster(site: &Site, stone: &mut MeshBuffer, s: (f32, f32), y: (f32, f32)) {
    let (from, to) = (s.0.max(site.run.0), s.1.min(site.run.1));
    if to - from < 0.1 || y.1 - y.0 < COURSE.0 {
        return;
    }
    let (face, groove) = (PILASTER.0, PILASTER.0 - PILASTER.1);
    let courses = ((y.1 - y.0) / COURSE.0).round().max(1.0);
    let course = (y.1 - y.0) / courses;
    for index in 0..courses as usize {
        let low = y.0 + index as f32 * course;
        site.plane.rect(
            stone,
            1.0,
            (from, to),
            (low, low + COURSE.1),
            groove,
            shade(site.stone, 0.72),
        );
        site.plane.rect(
            stone,
            1.0,
            (from, to),
            (low + COURSE.1, low + course),
            face,
            site.stone,
        );
    }
    site.side(stone, (from, y.0), (from, y.1), (face, 0.0), site.stone);
    site.side(stone, (to, y.1), (to, y.0), (face, 0.0), site.stone);
}

/// The entablature: a flat band and, above it, a cornice that steps out
/// twice. It reaches past both ends of the stretch as far
/// as it stands out, so that at a corner it meets the one of the next wall.
fn entablature(site: &Site, stone: &mut MeshBuffer) {
    let high = site.cornice - site.frieze;
    let (from, to) = site.run;
    let cornice = site.cornice - high * 0.38;
    let reach = (high * 0.3).clamp(0.12, 0.6);
    site.boxed(
        stone,
        (from - 0.04, to + 0.04),
        (site.frieze, cornice),
        (-0.02, 0.04),
        site.stone,
    );
    let middle = f32::midpoint(cornice, site.cornice);
    let step = reach * 0.5;
    site.boxed(
        stone,
        (from - step, to + step),
        (cornice, middle),
        (-0.02, step),
        site.stone,
    );
    site.boxed(
        stone,
        (from - reach, to + reach),
        (middle, site.cornice),
        (-0.02, reach),
        site.stone,
    );
}

/// What stands on the cornice: the wall of the attic up to the roof and the
/// parapet above it, as thick as it shows from the roof, with piers of
/// stone at its two ends and every so often between them, and a coping.
fn parapet(site: &Site, parts: &mut Parts, parapet: Parapet) {
    let (from, to) = site.run;
    let (low, high) = (site.cornice, site.eaves + parapet.height);
    if high - low < 0.15 {
        return;
    }
    site.boxed(
        &mut parts.wall,
        (from, to),
        (low, high - 0.1),
        (-PIER.1, 0.0),
        site.wall,
    );
    site.boxed(
        &mut parts.stone,
        (from - 0.05, to + 0.05),
        (high - 0.1, high),
        (-PIER.1 - 0.04, 0.05),
        site.stone,
    );
    let length = to - from;
    if length < PIER.0 * 2.0 {
        return;
    }
    let gaps = ((length - PIER.0) / parapet.pitch).round().max(1.0);
    let pitch = (length - PIER.0) / gaps;
    for index in 0..=gaps as usize {
        let at = from + index as f32 * pitch;
        site.boxed(
            &mut parts.stone,
            (at, at + PIER.0),
            (low, high + 0.08),
            (-PIER.1 - 0.03, 0.04),
            site.stone,
        );
    }
}

/// A disc on the wall, facing out.
fn disc(site: &Site, mesh: &mut MeshBuffer, (s, y): (f32, f32), radius: f32, out: f32, tint: Tint) {
    let rim: Vec<(f32, f32)> = (0..=SEGMENTS * 2)
        .map(|step| {
            let (sin, cos) = (step as f32 * PI / SEGMENTS as f32).sin_cos();
            (s + radius * cos, y + radius * sin)
        })
        .collect();
    let mut points = vec![(s, y)];
    points.extend(rim);
    site.fan(mesh, &points, out, 1.0, tint);
}

/// The clock over the main front: its housing of stone with a curved top,
/// the dial and two hands. No numbers: nobody reads the time on it.
fn clock(site: &Site, parts: &mut Parts, axis: f32, clock: Clock) {
    let (half, low) = (clock.width * 0.5, site.cornice);
    let body = low + clock.height * 0.82;
    let stone = &mut parts.stone;
    site.boxed(
        stone,
        (axis - half, axis + half),
        (low, body),
        (-0.5, 0.08),
        site.stone,
    );
    site.boxed(
        stone,
        (axis - half - 0.1, axis + half + 0.1),
        (body, body + 0.12),
        (-0.56, 0.16),
        site.stone,
    );
    // A low curved gable ends it.
    let rise = low + clock.height - body - 0.12;
    let gable: Vec<(f32, f32)> = half_circle(axis, half, 0.0)
        .into_iter()
        .map(|(s, y)| (s, body + 0.12 + y / half * rise))
        .collect();
    site.fan(
        stone,
        &gable.iter().rev().copied().collect::<Vec<_>>(),
        0.08,
        1.0,
        site.stone,
    );
    for pair in gable.windows(2) {
        site.side(stone, pair[0], pair[1], (0.08, -0.5), site.stone);
    }
    let middle = (axis, low + (body - low) * 0.52);
    let radius = clock.dial * 0.5;
    disc(
        site,
        stone,
        middle,
        radius + 0.09,
        0.1,
        shade(site.stone, 0.8),
    );
    disc(site, stone, middle, radius, 0.12, [0.97, 0.96, 0.92, 1.0]);
    for (turn, reach) in HANDS {
        let (sin, cos) = (turn * 2.0 * PI).sin_cos();
        let (tip, across) = (radius * reach, 0.035);
        let hand = [
            (middle.0 - cos * across, middle.1 + sin * across),
            (middle.0 + cos * across, middle.1 - sin * across),
            (
                middle.0 + sin * tip + cos * across,
                middle.1 + cos * tip - sin * across,
            ),
            (
                middle.0 + sin * tip - cos * across,
                middle.1 + cos * tip + sin * across,
            ),
        ];
        site.fan(&mut parts.bars, &hand, 0.14, 1.0, BARS);
    }
}

/// The openings of a face that lie on a stretch of wall, each with its
/// middle as a distance along the plane of the wall.
fn bays_on<'a>(
    site: &Site,
    elevation: &'a Elevation,
    face: Face,
    at: &impl Fn(f32) -> f32,
) -> Vec<(f32, &'a Bay)> {
    elevation
        .bays(face)
        .iter()
        .map(|bay| (at(bay.axis), bay))
        .filter(|(axis, bay)| {
            axis - bay.width * 0.5 > site.run.0
                && axis + bay.width * 0.5 < site.run.1
                // Above the roof of a neighbour only what opens above it.
                && site.foot + bay.sill >= site.bottom - 1e-3
        })
        .collect()
}

/// The pilasters of a stretch of wall: those measured along the fronts,
/// and the one at each end of the wall of its edge of the outline.
fn pilasters(
    site: &Site,
    building: &Building,
    elevation: &Elevation,
    face: Face,
    at: &impl Fn(f32) -> f32,
    stone: &mut MeshBuffer,
) {
    let y = (site.bottom.max(site.plinth), site.frieze);
    if face != Face::Flank {
        for found in elevation.pilasters() {
            let axis = at(found.axis);
            pilaster(
                site,
                stone,
                (axis - found.width * 0.5, axis + found.width * 0.5),
                y,
            );
        }
    }
    let Some(width) = elevation.quoins() else {
        return;
    };
    // The stretch is part of one edge of the outline: only where it ends
    // with the edge is there a corner of the building.
    let start = to_plan(site.plane.at(0.0, 0.0, 0.0));
    let yards = building
        .courtyards()
        .iter()
        .flat_map(|yard| yard.edges().map(|(a, b)| (b, a)));
    let edge = building
        .outline()
        .edges()
        .chain(yards)
        .find(|(from, _)| from.distance(start) < 0.02)
        .map(|(from, to)| from.distance(to));
    if site.run.0 < 0.02 {
        pilaster(site, stone, (site.run.0, site.run.0 + width), y);
    }
    if edge.is_some_and(|length| (site.run.1 - length).abs() < 0.02) {
        pilaster(site, stone, (site.run.1 - width, site.run.1), y);
    }
}

/// Builds a stretch of wall of a building with a measured elevation:
/// `run` along `plane`, above `neighbour` where something stands against it.
pub(crate) fn wall(
    building: &Building,
    elevation: &Elevation,
    style: &Style,
    plane: &WallPlane,
    run: (f32, f32),
    neighbour: Option<f32>,
    chunk: &mut Chunk,
) {
    let (foot, eaves) = (building.base(), building.eaves());
    let bottom = neighbour.map_or(foot, |top| top.max(foot));
    // Against something as high, nothing shows: not even the parapet.
    if bottom > eaves - 0.2 || run.1 - run.0 < 0.05 {
        return;
    }
    let (origin, along) = (plane.at(0.0, 0.0, 0.0), plane.at(1.0, 0.0, 0.0));
    let normal = plane.at(0.0, 0.0, 1.0) - origin;
    let site = Site {
        plane,
        along: along - origin,
        normal,
        run,
        foot,
        bottom,
        // What begins over a passage has no plinth.
        plinth: if foot > 0.5 {
            foot
        } else {
            foot + elevation.plinth()
        },
        frieze: eaves - elevation.attic() - elevation.entablature(),
        cornice: eaves - elevation.attic(),
        eaves,
        wall: style.wall_tint,
        stone: tint(elevation.stone()),
        base: tint(elevation.base()),
        tile: style.wall.tile_metres(),
    };
    let face = elevation.face(Vec2::new(normal.x, -normal.z));
    // Where a distance along the front falls along the plane of this wall.
    let start = elevation.abscissa(to_plan(origin));
    let step = elevation.abscissa(to_plan(along)) - start;
    let at = |axis: f32| {
        if step.abs() > 0.5 {
            (axis - start) / step
        } else {
            f32::NAN
        }
    };
    let bays = bays_on(&site, elevation, face, &at);
    let holes: Vec<Hole> = bays
        .iter()
        .map(|(axis, bay)| {
            let half = bay.width * 0.5;
            (
                (axis - half, axis + half),
                (foot + bay.sill, foot + bay.head),
            )
        })
        .collect();
    let mut parts = Parts::default();
    if bottom < site.plinth {
        let look = (0.05, site.base, 1.0);
        pierced(&site, &mut parts.stone, (bottom, site.plinth), look, &holes);
        site.side(
            &mut parts.stone,
            (run.0, site.plinth),
            (run.1, site.plinth),
            (0.05, 0.0),
            site.base,
        );
    }
    let field = (bottom.max(site.plinth), site.frieze);
    pierced(
        &site,
        &mut parts.wall,
        field,
        (0.0, site.wall, site.tile),
        &holes,
    );
    for (axis, bay) in &bays {
        if bay.kind.is_round() {
            spandrels(&site, &mut parts.wall, *axis, bay);
            glazing(&site, &mut parts, *axis, bay);
            round_surround(&site, &mut parts, *axis, bay);
        } else {
            square(&site, &mut parts, *axis, bay, style.frame_tint);
        }
    }
    pilasters(&site, building, elevation, face, &at, &mut parts.stone);
    entablature(&site, &mut parts.stone);
    // An attic without a parapet still has its piers, as far apart as usual.
    let above = elevation.parapet().unwrap_or(Parapet {
        height: 0.0,
        pitch: PIERS,
    });
    parapet(&site, &mut parts, above);
    if let Some(found) = elevation.clock().filter(|_| face == Face::Front) {
        let axis = at(found.axis);
        if axis - found.width * 0.5 >= run.0 && axis + found.width * 0.5 <= run.1 {
            clock(&site, &mut parts, axis, found);
        }
    }
    chunk.surface(style.wall).append(&parts.wall);
    // Dressed stone under its coat of paint.
    chunk
        .made_of(Surface::Plaster, Matter::Stone)
        .append(&parts.stone);
    chunk.surface(Surface::Glass).append(&parts.glass);
    chunk.surface(Surface::Metal).append(&parts.bars);
    chunk.surface(Surface::Door).append(&parts.doors);
    chunk.surface(Surface::Window).append(&parts.windows);
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{
        BuildingKind, BuildingSpec, City, CityParts, Colour, ElementId, RoofShape, WallFinish,
    };
    use rimini_domain::elevation::{ElevationSpec, Pilaster};
    use rimini_domain::fixtures;

    use super::*;

    const EAVES: f32 = 10.0;

    fn bay(kind: BayKind, axis: f32, sill: f32, head: f32, width: f32) -> Bay {
        Bay {
            kind,
            axis,
            sill,
            head,
            width,
        }
    }

    fn measured() -> ElevationSpec {
        ElevationSpec {
            origin: Vec2::ZERO,
            towards: Vec2::new(0.0, -1.0),
            front: vec![
                bay(BayKind::Portal, 10.0, 0.0, 6.0, 3.0),
                bay(BayKind::Door, 3.0, 0.0, 3.0, 1.4),
                bay(BayKind::Window, 3.0, 5.0, 6.5, 1.2),
            ],
            back: vec![bay(BayKind::Arch, 10.0, 1.0, 4.0, 2.0)],
            pilasters: vec![Pilaster {
                axis: 6.0,
                width: 0.9,
            }],
            quoins: Some(0.8),
            plinth: 1.0,
            entablature: 1.5,
            attic: 0.0,
            parapet: Some(Parapet {
                height: 1.2,
                pitch: 3.0,
            }),
            clock: Some(Clock {
                axis: 10.0,
                width: 3.0,
                height: 2.5,
                dial: 1.4,
            }),
            stone: Colour([240, 236, 224]),
            base: Colour([120, 80, 70]),
        }
    }

    /// A hall of pale brick, 20 m by 8, whose front looks south.
    fn hall() -> Building {
        let outline = [(0.0, 0.0), (20.0, 0.0), (20.0, 8.0), (0.0, 8.0)];
        let outline = outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
        Building::new(BuildingSpec {
            height: Some(EAVES),
            roof: Some(RoofShape::Flat),
            finish: Some(WallFinish::Brick),
            wall_colour: Some(Colour([200, 190, 170])),
            elevation: Some(measured()),
            ..BuildingSpec::new(ElementId(77), outline, BuildingKind::Civic)
        })
        .expect("a hall")
    }

    /// One wall of the hall: the one that starts at corner `index` of its outline.
    fn built(index: usize, neighbour: Option<f32>) -> Chunk {
        let hall = hall();
        let corners = hall.outline().points();
        let (from, to) = (corners[index], corners[(index + 1) % 4]);
        let plane = WallPlane::new(from, (to - from).normalize(), 0.0);
        let mut chunk = Chunk::default();
        let (elevation, style) = (hall.elevation().expect("measured"), Style::of(&hall));
        wall(
            &hall,
            elevation,
            &style,
            &plane,
            (0.0, from.distance(to)),
            neighbour,
            &mut chunk,
        );
        chunk
    }

    fn points(chunk: &Chunk, surface: Surface) -> Vec<Vec3> {
        chunk
            .surfaces()
            .filter(|(found, _)| *found == surface)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|point| Vec3::from_array(*point)))
            .collect()
    }

    /// Whether the brick of the front (the wall that looks south, at `z = 0`) covers a point of it.
    fn walled(chunk: &Chunk, x: f32, y: f32) -> bool {
        let Some((_, mesh)) = chunk
            .surfaces()
            .find(|(found, _)| *found == Surface::PaleBrick)
        else {
            return false;
        };
        mesh.indices.as_chunks::<3>().0.iter().any(|corners| {
            let [a, b, c] = corners.map(|index| Vec3::from_array(mesh.positions[index as usize]));
            let flat = |p: Vec3| Vec2::new(p.x, p.y);
            let side = |p: Vec2, q: Vec2| (q - p).perp_dot(Vec2::new(x, y) - p);
            let (a2, b2, c2) = (flat(a), flat(b), flat(c));
            let signs = [side(a2, b2), side(b2, c2), side(c2, a2)];
            [a.z, b.z, c.z].iter().all(|z| z.abs() < 1e-4)
                && (signs.iter().all(|sign| *sign >= 0.0) || signs.iter().all(|sign| *sign <= 0.0))
        })
    }

    #[test]
    fn a_measured_wall_opens_where_its_openings_are() {
        let front = built(0, None);
        // Wall between the openings, none in them; round the head of the doorway it follows the arch.
        assert!(walled(&front, 7.5, 5.0) && walled(&front, 13.0, 2.0));
        assert!(!walled(&front, 10.0, 3.0) && !walled(&front, 10.0, 5.8));
        assert!(walled(&front, 8.6, 5.9) && walled(&front, 11.4, 5.9));
        assert!(!walled(&front, 3.0, 1.5) && !walled(&front, 3.0, 5.7));
        assert!(walled(&front, 3.0, 4.0));
        // Under the plinth line and in the entablature the brick gives way to stone.
        assert!(!walled(&front, 15.0, 0.5) && !walled(&front, 15.0, 9.0));
        // Glass behind the face of the wall, as wide and as high as the doorway.
        let glass = points(&front, Surface::Glass);
        assert_ne!(glass.len(), 0);
        assert!(glass.iter().all(|point| (point.z + DEPTH).abs() < 1e-4));
        let reach = |pick: fn(&Vec3) -> f32| {
            let values = glass.iter().map(pick);
            (
                values.clone().fold(f32::INFINITY, f32::min),
                values.fold(f32::NEG_INFINITY, f32::max),
            )
        };
        let (wide, high) = (reach(|point| point.x), reach(|point| point.y));
        assert!((wide.0 - 8.5).abs() < 1e-3 && (wide.1 - 11.5).abs() < 1e-3);
        assert!(high.0.abs() < 1e-3 && (high.1 - 6.0).abs() < 1e-3);
        // A door with its leaves, a window in one piece.
        assert_eq!(points(&front, Surface::Door).len(), 8);
        assert_eq!(points(&front, Surface::Window).len(), 4);
        assert!(
            front.triangle_count() < 1_200,
            "{} triangles",
            front.triangle_count()
        );
    }

    #[test]
    fn plinth_entablature_and_parapet_go_round_every_wall() {
        for index in 0..4 {
            let side = built(index, None);
            let stone = points(&side, Surface::Plaster);
            let top = stone
                .iter()
                .map(|point| point.y)
                .fold(f32::NEG_INFINITY, f32::max);
            let foot = stone
                .iter()
                .map(|point| point.y)
                .fold(f32::INFINITY, f32::min);
            // The piers of the parapet end a little above it; on the front the clock ends higher.
            let crown = if index == 0 {
                EAVES + 2.5
            } else {
                EAVES + 1.2 + 0.08
            };
            assert!((top - crown).abs() < 1e-3, "wall {index}: {top}");
            assert!(foot.abs() < 1e-4, "wall {index}: {foot}");
            // The cornice stands out of every wall, half a metre under the eaves or less.
            let hall = hall();
            let out = |point: &Vec3| -hall.outline().distance_to_edge(to_plan(*point));
            let proud = stone
                .iter()
                .filter(|point| !hall.outline().contains(to_plan(**point)))
                .filter(|point| point.y > EAVES - 0.6 && point.y <= EAVES + 1e-3)
                .map(out)
                .fold(0.0, f32::min);
            assert!(proud < -0.3, "wall {index}: {proud}");
            // Only the fronts have openings.
            assert_eq!(points(&side, Surface::Glass).is_empty(), index % 2 == 1);
        }
        // The hands of the clock are on the main front alone.
        assert!(
            points(&built(0, None), Surface::Metal)
                .iter()
                .any(|point| point.y > EAVES)
        );
        assert!(
            points(&built(2, None), Surface::Metal)
                .iter()
                .all(|point| point.y < EAVES)
        );
    }

    #[test]
    fn against_a_neighbour_only_what_rises_above_it_shows() {
        // As high as the hall: nothing, not even the parapet.
        assert_eq!(built(0, Some(EAVES)).triangle_count(), 0);
        assert_eq!(built(0, Some(EAVES + 3.0)).triangle_count(), 0);
        // Lower: the wall from its roof up, the window that opens above it, not the doors below.
        let above = built(0, Some(4.5));
        assert!(above.triangle_count() > 0);
        for (_, mesh) in above.surfaces() {
            assert!(mesh.positions.iter().all(|point| point[1] > 4.5 - 1e-3));
        }
        assert!(
            points(&above, Surface::Glass).is_empty() && points(&above, Surface::Door).is_empty()
        );
        assert_eq!(points(&above, Surface::Window).len(), 4);
    }

    #[test]
    fn a_roof_on_posts_hides_nothing_of_the_wall_it_leans_on() {
        let canopy = [(0.0, 8.0), (20.0, 8.0), (20.0, 12.0), (0.0, 12.0)];
        let canopy = Building::new(BuildingSpec {
            height: Some(6.0),
            ..BuildingSpec::new(
                ElementId(78),
                canopy.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
                BuildingKind::Canopy,
            )
        })
        .expect("a canopy");
        let city = City::new(CityParts {
            buildings: vec![hall(), canopy],
            streets: Vec::new(),
            areas: Vec::new(),
            barriers: Vec::new(),
            shrubs: Vec::new(),
            props: Vec::new(),
            places: Vec::new(),
            monuments: Vec::new(),
            marks: Vec::new(),
            inlays: Vec::new(),
            beds: Vec::new(),
            banks: Vec::new(),
            covers: Vec::new(),
            lights: Vec::new(),
            cables: Vec::new(),
            signs: Vec::new(),
            ..fixtures::district_parts()
        })
        .expect("a city");
        let hall = &city.buildings()[0];
        let mut chunk = Chunk::default();
        crate::building::walls(&city, hall, &Style::of(hall), &mut chunk);
        // The window of the back wall is there, under the canopy, with the wall around it.
        let glass = points(&chunk, Surface::Glass);
        assert!(
            glass
                .iter()
                .any(|point| (point.z + 8.0 - DEPTH).abs() < 1e-3)
        );
        // And the walls are those somebody measured: no shutters, no shop.
        assert_eq!(points(&chunk, Surface::Shutter).len(), 0);
        let mut top = Chunk::default();
        let fronts = crate::building::Fronts {
            longest_free: None,
            built_against: 0.0,
        };
        crate::roof::roof(hall, fronts, &Style::of(hall), &mut top);
        // The roof leaves the parapet to the elevation: nothing of it rises above the eaves.
        for (_, mesh) in top.surfaces() {
            assert!(mesh.positions.iter().all(|point| point[1] <= EAVES + 1e-3));
        }
    }
}
