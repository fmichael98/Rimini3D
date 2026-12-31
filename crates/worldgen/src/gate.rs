//! A Roman gate as it was measured (`rimini_domain::gate`) and as it
//! stands today: two faces of dressed stone and brick with what is carved
//! on them, the passage, the podium, the wall of brick on top with its
//! merlons, and the stumps of the town walls at its ends.
//!
//! Each face is built in a frame of its own, seen from in front: `x` to the
//! right, `y` up, and the wall at `z = -depth / 2` looking towards `-z`.
//! The inner face is the outer one built from the other side.

mod bust;
mod carved;
pub(crate) mod ruin;
mod stones;
mod walls;

use core::f32::consts::PI;

use glam::Vec3;
use rimini_domain::city::Arch;
use rimini_domain::gate::{ArchSurvey, Face, Order, Slab, Stump};
use rimini_domain::math::sin_cos;

use crate::arcade::moulding::{Bed, ears, sweep};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade};
use crate::monuments::{Frame, curve, facing, intrados};

/// Istrian stone two thousand years in the weather: a warm cream in the
/// sun, not a grey (read on two photographs of the arch as it stands today).
const ISTRIAN: Tint = [0.95, 0.8, 0.56, 1.0];
/// The brick of the attic and of the merlons, bleached by the sun: laid in
/// the pale brick that takes a colour.
const BRICK: Tint = [0.84, 0.56, 0.32, 1.0];
/// The brick of the stumps of the town walls beside the arch: redder and
/// darker than the attic above, in both photographs.
const WALL: Tint = [0.74, 0.39, 0.17, 1.0];
/// The rubble of a wall that lost its face: a brown conglomerate.
const RUBBLE: Tint = [0.72, 0.6, 0.46, 1.0];
/// How far the band around the arch, the slabs and the blind arches stand
/// out of their wall.
const PROUD: f32 = 0.07;
/// How deep a flute is cut, as a part of the radius of its shaft, and how
/// much thinner a shaft is at its top.
const FLUTE: (f32, f32) = (0.09, 0.86);
/// The sides a half column is drawn with, base and capital.
const AROUND: u8 = 12;
/// How deep the raking cornice of the pediment is, across its slope.
const RAKING: f32 = 0.32;
/// From one modillion under the cornice to the next, and how wide one is.
const MODILLION: (f32, f32) = (0.47, 0.17);
/// How far a moulding of the impost runs into the passage from each face.
const IMPOST_RETURN: f32 = 0.6;
/// The side of the texture of the stone and of the brick, in metres.
const STONE_TILE: f32 = 2.4;
const BRICK_TILE: f32 = 1.56;

/// A moulding seen from its end: how far out of the wall, how high.
type Profile = Vec<(f32, f32)>;

/// The meshes of a gate, each of one material.
#[derive(Default)]
struct Parts {
    stone: MeshBuffer,
    brick: MeshBuffer,
    rubble: MeshBuffer,
}

/// The measures every part needs.
struct Site<'a> {
    survey: &'a ArchSurvey,
    /// Half the width at the foot, half the depth, the top of the wall.
    half: f32,
    deep: f32,
    top: f32,
    /// Half the opening, and where its arch springs.
    radius: f32,
    springing: f32,
}

impl<'a> Site<'a> {
    fn of(arch: &Arch, survey: &'a ArchSurvey) -> Self {
        let radius = arch.opening_width() * 0.5;
        Self {
            survey,
            half: arch.width() * 0.5,
            deep: arch.depth() * 0.5,
            top: arch.height(),
            radius,
            springing: arch.opening_height() - radius,
        }
    }

    /// Half the width of the gate at a height: its sides lean in above a
    /// level.
    fn half_at(&self, height: f32) -> f32 {
        let crown = self.survey.crown();
        let share = ((height - crown.lean_from) / (self.top - crown.lean_from)).clamp(0.0, 1.0);
        self.half + (crown.top_width * 0.5 - self.half) * share
    }

    /// The line of the opening on a face: up the left jamb, over the arch,
    /// down the right one.
    fn opening(&self) -> Vec<(f32, f32)> {
        let mut line = vec![(-self.radius, 0.0)];
        line.extend(curve(0.0, self.radius, self.springing, self.radius));
        line.push((self.radius, 0.0));
        line
    }
}

/// A flat piece with four corners seen from where `toward` points, laid
/// with a texture of a given size.
fn quad(mesh: &mut MeshBuffer, corners: [Vec3; 4], toward: Vec3, tile: f32, tint: Tint) {
    let edge = (corners[1] - corners[0]).try_normalize().unwrap_or(Vec3::X);
    let along = Vec3::new(edge.x, 0.0, edge.z)
        .try_normalize()
        .unwrap_or(edge);
    for third in [[0, 1, 2], [0, 2, 3]] {
        facing(mesh, third.map(|at| corners[at]), toward, along, tile, tint);
    }
}

/// A box between two corners of a frame: its six faces.
fn block(mesh: &mut MeshBuffer, frame: &Frame, [x, y, z]: [(f32, f32); 3], tile: f32, tint: Tint) {
    let faces = [
        (
            [
                (x.0, y.0, z.0),
                (x.1, y.0, z.0),
                (x.1, y.1, z.0),
                (x.0, y.1, z.0),
            ],
            -frame.z,
        ),
        (
            [
                (x.0, y.0, z.1),
                (x.1, y.0, z.1),
                (x.1, y.1, z.1),
                (x.0, y.1, z.1),
            ],
            frame.z,
        ),
        (
            [
                (x.0, y.0, z.0),
                (x.0, y.0, z.1),
                (x.0, y.1, z.1),
                (x.0, y.1, z.0),
            ],
            -frame.x,
        ),
        (
            [
                (x.1, y.0, z.0),
                (x.1, y.0, z.1),
                (x.1, y.1, z.1),
                (x.1, y.1, z.0),
            ],
            frame.x,
        ),
        (
            [
                (x.0, y.1, z.0),
                (x.1, y.1, z.0),
                (x.1, y.1, z.1),
                (x.0, y.1, z.1),
            ],
            Vec3::Y,
        ),
        (
            [
                (x.0, y.0, z.0),
                (x.1, y.0, z.0),
                (x.1, y.0, z.1),
                (x.0, y.0, z.1),
            ],
            -Vec3::Y,
        ),
    ];
    for (corners, toward) in faces {
        let corners = corners.map(|(a, b, c)| frame.at(a, b, c));
        quad(mesh, corners, toward, tile, tint);
    }
}

/// An upright outline of any shape on a face, `depth` behind the frame at
/// each height: cut into triangles and laid with a texture.
fn upright(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    outline: &[(f32, f32)],
    depth: &dyn Fn(f32) -> f32,
    (tile, tint): (f32, Tint),
) {
    for ear in ears(outline) {
        let corners = ear.map(|at| {
            let (x, y) = outline[at];
            frame.at(x, y, depth(y))
        });
        facing(mesh, corners, -frame.z, frame.x, tile, tint);
    }
}

/// How far from the axis the entablature of a face without columns runs:
/// to the inner side of where they stood.
fn block_half(site: &Site) -> f32 {
    let columns = site.survey.columns();
    columns.axis - columns.diameter * 0.75
}

/// Where the stone of a face ends and its brick begins, from left to
/// right: the stone is below this line.
fn stone_line(site: &Site, face: &Face) -> Vec<(f32, f32)> {
    let entablature = site.survey.entablature();
    let stone = face.stone;
    if stone >= entablature.apex {
        return vec![(-site.half_at(stone), stone), (site.half_at(stone), stone)];
    }
    // The stone that still carries the entablature and the pediment rises
    // in the middle, above the stone of the piers.
    let stone = stone.min(entablature.top - 0.05);
    let block = block_half(site);
    let foot = entablature.pediment.min(block);
    vec![
        (-site.half_at(stone), stone),
        (-block, stone),
        (-block, entablature.top),
        (-foot, entablature.top),
        (0.0, entablature.apex),
        (foot, entablature.top),
        (block, entablature.top),
        (block, stone),
        (site.half_at(stone), stone),
    ]
}

/// How far behind its stone the brick of a face stands at a height: the
/// outer face by a ledge, the inner one more and more as it leans in.
fn brick_back(site: &Site, face: &Face, outer: bool) -> impl Fn(f32) -> f32 + use<> {
    let crown = site.survey.crown();
    let (foot, top) = (face.stone.min(site.top - 0.1), site.top);
    move |height: f32| {
        if outer {
            crown.outer_back
        } else {
            crown.inner_back * ((height - foot) / (top - foot)).clamp(0.0, 1.0)
        }
    }
}

/// The wall of a face: stone below, brick above, the step between the two
/// where the brick stands back, and the slabs set in the brick.
fn wall(site: &Site, frame: &Frame, face: &Face, outer: bool, parts: &mut Parts) {
    let crown = site.survey.crown();
    let line = stone_line(site, face);
    let back = brick_back(site, face, outer);
    let leans_above = line.first().is_some_and(|first| first.1 < crown.lean_from);
    // Stone: around the opening, up the right side, back along the line.
    let mut stone = vec![(-site.half, 0.0)];
    stone.extend(site.opening());
    stone.push((site.half, 0.0));
    if !leans_above {
        stone.push((site.half, crown.lean_from));
    }
    stone.extend(line.iter().rev());
    if !leans_above {
        stone.push((-site.half, crown.lean_from));
    }
    let flat = |_: f32| -site.deep;
    upright(
        &mut parts.stone,
        frame,
        &stone,
        &flat,
        (STONE_TILE, ISTRIAN),
    );
    // Brick: along the line, up to the sill of the merlons.
    let mut brick = line.clone();
    if leans_above {
        brick.push((site.half, crown.lean_from));
    }
    let top = crown.top_width * 0.5;
    brick.extend([(top, site.top), (-top, site.top)]);
    if leans_above {
        brick.push((-site.half, crown.lean_from));
    }
    let behind = |height: f32| -site.deep + back(height);
    upright(
        &mut parts.brick,
        frame,
        &brick,
        &behind,
        (BRICK_TILE, BRICK),
    );
    // The step from the stone back to the brick, all along the line: the
    // stone is on the right of who walks it, the step looks to the left.
    for pair in line.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let corners = [
            frame.at(x0, y0, -site.deep),
            frame.at(x1, y1, -site.deep),
            frame.at(x1, y1, behind(y1)),
            frame.at(x0, y0, behind(y0)),
        ];
        let out = frame.x * (y0 - y1) + Vec3::Y * (x1 - x0);
        quad(
            &mut parts.stone,
            corners,
            out,
            STONE_TILE,
            shade(ISTRIAN, 0.92),
        );
    }
    for slab in &face.slabs {
        let (x, y) = (slab.across, slab.up);
        let z = behind(f32::midpoint(y.0, y.1));
        let plate = [x, y, (z - PROUD * 0.5, z + 0.02)];
        block(&mut parts.stone, frame, plate, STONE_TILE, ISTRIAN);
    }
}

/// The band around the arch, the block carved on its keystone, and the
/// mouldings it springs from.
fn surround(site: &Site, frame: &Frame, stone: &mut MeshBuffer) {
    let surround = site.survey.surround();
    let wide = site.radius + surround.archivolt;
    let inner = curve(0.0, site.radius, site.springing, site.radius);
    let outer = curve(0.0, wide, site.springing, wide);
    let (wall, face) = (-site.deep, -site.deep - PROUD);
    let middle = frame.at(0.0, site.springing, wall);
    for (near, far) in inner.windows(2).zip(outer.windows(2)) {
        let ring = [near[0], near[1], far[1], far[0]].map(|(x, y)| frame.at(x, y, face));
        quad(stone, ring, -frame.z, STONE_TILE, ISTRIAN);
        // Its outer edge, and the inner one that meets the vault.
        for (edge, away) in [(far, 1.0), (near, -1.0)] {
            let rim = [
                frame.at(edge[0].0, edge[0].1, face),
                frame.at(edge[1].0, edge[1].1, face),
                frame.at(edge[1].0, edge[1].1, wall),
                frame.at(edge[0].0, edge[0].1, wall),
            ];
            let out = (frame.at(edge[0].0, edge[0].1, wall) - middle) * away;
            quad(stone, rim, out, STONE_TILE, shade(ISTRIAN, 0.9));
        }
    }
    let crown = site.springing + site.radius;
    let (wide, high) = surround.keystone;
    let key = [
        (-wide * 0.5, wide * 0.5),
        (crown + 0.02, crown + high),
        (face - 0.15, wall),
    ];
    block(stone, frame, key, STONE_TILE, ISTRIAN);
    // What is carved on it is nobody's head: a boss.
    stone.blob(
        frame.at(0.0, crown + high * 0.55, face - 0.15),
        Vec3::new(wide * 0.32, high * 0.3, wide * 0.32),
        STONE_TILE,
        shade(ISTRIAN, 0.97),
        0.85,
    );
    imposts(site, frame, stone, ISTRIAN);
}

/// The mouldings the arch springs from, one at each side of the opening.
fn imposts(site: &Site, frame: &Frame, stone: &mut MeshBuffer, tint: Tint) {
    let wall = -site.deep;
    let (top, thick) = site.survey.surround().impost;
    for side in [-1.0, 1.0] {
        let jamb = side * site.radius;
        let inside = jamb - side * 0.12;
        let x = (jamb.min(inside), jamb.max(inside));
        let z = (wall - 0.1, wall + IMPOST_RETURN);
        block(stone, frame, [x, (top - thick, top), z], STONE_TILE, tint);
    }
}

/// A point of a half column: `turn` runs from its right side around its
/// front to its left side, `reach` is how far from its axis.
fn around(frame: &Frame, site: &Site, axis: f32, turn: f32, (reach, height): (f32, f32)) -> Vec3 {
    let (sin, cos) = sin_cos(turn);
    frame.at(axis + reach * cos, height, -site.deep - reach * sin)
}

/// A band of a half column between two levels, each with its reach.
fn drum(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    site: &Site,
    axis: f32,
    (low, high): ((f32, f32), (f32, f32)),
) {
    let centre = frame.at(axis, 0.0, -site.deep);
    for side in 0..AROUND {
        let (from, to) = (
            PI * f32::from(side) / f32::from(AROUND),
            PI * f32::from(side + 1) / f32::from(AROUND),
        );
        let corners = [
            around(frame, site, axis, from, low),
            around(frame, site, axis, to, low),
            around(frame, site, axis, to, high),
            around(frame, site, axis, from, high),
        ];
        let middle = f32::midpoint(from, to);
        let out =
            around(frame, site, axis, middle, (1.0, 0.0)) - centre + Vec3::Y * (low.0 - high.0);
        quad(mesh, corners, out, STONE_TILE, ISTRIAN);
    }
}

/// The fluted shaft of a half column, from its base to `top`; a shaft that
/// is broken ends in a flat break.
fn shaft(frame: &Frame, site: &Site, axis: f32, top: f32, stone: &mut MeshBuffer) {
    let (survey, columns) = (site.survey, site.survey.columns());
    let (foot, whole) = (survey.shaft_foot(), survey.capital_foot());
    let radius = columns.diameter * 0.5;
    // Thinner towards the top it had, wherever it ends today.
    let thin = |height: f32| {
        radius * (1.0 + (FLUTE.1 - 1.0) * ((height - foot) / (whole - foot)).clamp(0.0, 1.0))
    };
    let flutes = f32::from(columns.flutes);
    let centre = frame.at(axis, 0.0, -site.deep);
    for flute in 0..columns.flutes {
        let turn = |part: f32| PI * (f32::from(flute) + part) / flutes;
        // An arris, the hollow, the next arris.
        let ring = [(0.0, 1.0), (0.5, 1.0 - FLUTE.0), (1.0, 1.0)];
        for pair in ring.windows(2) {
            let ((from, in0), (to, in1)) = (pair[0], pair[1]);
            let corners = [
                around(frame, site, axis, turn(from), (thin(foot) * in0, foot)),
                around(frame, site, axis, turn(to), (thin(foot) * in1, foot)),
                around(frame, site, axis, turn(to), (thin(top) * in1, top)),
                around(frame, site, axis, turn(from), (thin(top) * in0, top)),
            ];
            // Each half of a flute looks towards its hollow.
            let lean = 0.5 + (f32::midpoint(from, to) - 0.5) * -1.4;
            let out = around(frame, site, axis, turn(lean), (1.0, 0.0)) - centre;
            quad(stone, corners, out, STONE_TILE, ISTRIAN);
        }
    }
    if top < whole - 1e-3 {
        let middle = frame.at(axis, top, -site.deep);
        let rim: Vec<Vec3> = (0..=AROUND)
            .map(|side| {
                let turn = PI * f32::from(side) / f32::from(AROUND);
                around(frame, site, axis, turn, (thin(top), top))
            })
            .collect();
        for pair in rim.windows(2) {
            let piece = [middle, pair[0], pair[1]];
            facing(
                stone,
                piece,
                Vec3::Y,
                frame.x,
                STONE_TILE,
                shade(ISTRIAN, 0.9),
            );
        }
    }
}

/// The two half columns of a face: base, shaft, and the capital of those
/// that are whole (leaves in two rows under an abacus: nobody's carving).
fn columns(site: &Site, frame: &Frame, face: &Face, stone: &mut MeshBuffer) {
    /// The base, in parts of the radius and of its height: two rounds and
    /// a hollow between them.
    const BASE: [(f32, f32); 8] = [
        (1.36, 0.0),
        (1.36, 0.28),
        (1.22, 0.36),
        (1.1, 0.5),
        (1.1, 0.58),
        (1.2, 0.66),
        (1.2, 0.84),
        (1.0, 1.0),
    ];
    /// The bell of the capital: a necking, two rows of leaves that curl
    /// out, the horns under the abacus.
    const BELL: [(f32, f32); 10] = [
        (0.86, 0.0),
        (0.93, 0.05),
        (0.88, 0.1),
        (1.02, 0.36),
        (1.24, 0.42),
        (1.0, 0.46),
        (1.1, 0.66),
        (1.36, 0.72),
        (1.08, 0.76),
        (1.3, 0.86),
    ];
    let (survey, columns) = (site.survey, site.survey.columns());
    let radius = columns.diameter * 0.5;
    let podium = survey.podium().height;
    for side in [-1.0, 1.0] {
        let axis = side * columns.axis;
        for pair in BASE.windows(2) {
            let level = |(reach, up): (f32, f32)| (radius * reach, podium + columns.base * up);
            drum(stone, frame, site, axis, (level(pair[0]), level(pair[1])));
        }
        let top = match face.order {
            Order::Whole => survey.capital_foot(),
            Order::Broken(at) => at,
        };
        shaft(frame, site, axis, top, stone);
        if face.order != Order::Whole {
            continue;
        }
        let foot = survey.capital_foot();
        for pair in BELL.windows(2) {
            let level = |(reach, up): (f32, f32)| (radius * reach, foot + columns.capital * up);
            drum(stone, frame, site, axis, (level(pair[0]), level(pair[1])));
        }
        let abacus = radius * 1.42;
        let slab = [
            (axis - abacus, axis + abacus),
            (foot + columns.capital * 0.86, foot + columns.capital),
            (-site.deep - abacus, -site.deep),
        ];
        block(stone, frame, slab, STONE_TILE, ISTRIAN);
    }
}

/// The architrave with the frieze, and the cornice: how far out of the
/// wall, how high.
fn entablature_profiles(site: &Site) -> (Profile, Profile) {
    let e = site.survey.entablature();
    let architrave = e.architrave - e.foot;
    let lower = vec![
        (0.0, e.foot),
        (0.1, e.foot),
        (0.1, e.foot + architrave * 0.42),
        (0.14, e.foot + architrave * 0.42),
        (0.14, e.architrave - architrave * 0.18),
        (0.2, e.architrave),
        (0.1, e.architrave),
        (0.1, e.frieze),
        (0.0, e.frieze),
    ];
    let high = e.top - e.frieze;
    let cornice = vec![
        (0.0, e.frieze),
        (0.16, e.frieze),
        (0.2, e.frieze + high * 0.3),
        (e.reach * 0.86, e.frieze + high * 0.38),
        (e.reach * 0.86, e.frieze + high * 0.74),
        (e.reach, e.frieze + high * 0.84),
        (e.reach, e.top),
        (0.0, e.top),
    ];
    (lower, cornice)
}

/// The entablature of a face. Over whole columns it comes forward with
/// them at its two ends; where the columns are broken only the stretch
/// over the opening is left.
fn entablature(site: &Site, frame: &Frame, face: &Face, stone: &mut MeshBuffer) {
    let (e, columns) = (site.survey.entablature(), site.survey.columns());
    let (lower, cornice) = entablature_profiles(site);
    let level = Bed::level(frame, 0.0);
    let wall = -site.deep;
    let whole = face.order == Order::Whole;
    let (out, turn) = (
        wall - columns.diameter * 0.5,
        columns.axis - columns.diameter * 0.8,
    );
    let path = |half: f32| -> Vec<(f32, f32)> {
        if !whole {
            return vec![
                (-half, wall + 0.3),
                (-half, wall),
                (half, wall),
                (half, wall + 0.3),
            ];
        }
        vec![
            (-half, wall + 0.3),
            (-half, out),
            (-turn, out),
            (-turn, wall),
            (turn, wall),
            (turn, out),
            (half, out),
            (half, wall + 0.3),
        ]
    };
    let long = if whole {
        (columns.axis + columns.diameter * 0.8).min(site.half_at(e.foot) - 0.02)
    } else {
        block_half(site)
    };
    let short = if whole { long } else { e.pediment + 0.05 };
    sweep(stone, &level, &path(long), &lower, false, ISTRIAN);
    sweep(stone, &level, &path(short), &cornice, false, ISTRIAN);
    if whole {
        // What comes forward over a column is a block: its underside shows.
        for side in [-1.0, 1.0] {
            let under = [
                frame.at(turn * side, e.foot, out),
                frame.at(long * side, e.foot, out),
                frame.at(long * side, e.foot, wall),
                frame.at(turn * side, e.foot, wall),
            ];
            quad(stone, under, -Vec3::Y, STONE_TILE, shade(ISTRIAN, 0.8));
        }
    }
    // The modillions under the cornice, over the opening.
    let high = e.top - e.frieze;
    let span = if whole { turn } else { short } - 0.2;
    let count = (span * 2.0 / MODILLION.0).floor().max(1.0);
    let pitch = span * 2.0 / count;
    let mut x = -span + pitch * 0.5;
    while x < span {
        let modillion = [
            (x - MODILLION.1 * 0.5, x + MODILLION.1 * 0.5),
            (e.frieze + high * 0.2, e.frieze + high * 0.38),
            (wall - e.reach * 0.8, wall - 0.16),
        ];
        block(stone, frame, modillion, STONE_TILE, shade(ISTRIAN, 0.95));
        x += pitch;
    }
}

/// The pediment: its raking cornice. The wall is its tympanum.
fn pediment(site: &Site, frame: &Frame, stone: &mut MeshBuffer) {
    let e = site.survey.entablature();
    let slope = (e.apex - e.top) / e.pediment;
    let deep = RAKING * (1.0 + slope * slope).sqrt();
    // Walked from right to left, the sky is on the right of the path.
    let rake = [
        (e.pediment, e.top - deep * 0.2),
        (0.0, e.apex - deep),
        (-e.pediment, e.top - deep * 0.2),
    ];
    let profile = [
        (0.0, 0.0),
        (0.0, e.reach * 0.78),
        (RAKING * 0.7, e.reach * 0.84),
        (RAKING, e.reach),
        (RAKING, 0.0),
    ];
    let bed = Bed::upright(frame, -site.deep);
    sweep(stone, &bed, &rake, &profile, false, ISTRIAN);
}

/// The shields in the spandrels: a rim around a sunk disc, and a boss.
fn shields(site: &Site, frame: &Frame, stone: &mut MeshBuffer, tint: Tint) {
    /// The rim, from the wall inwards: how far from the middle (in parts
    /// of the radius), how far out of the wall.
    const RIM: [(f32, f32); 9] = [
        (1.0, 0.0),
        (1.02, 0.08),
        (0.99, 0.15),
        (0.92, 0.2),
        (0.84, 0.21),
        (0.77, 0.18),
        (0.72, 0.1),
        (0.7, 0.0),
        (0.0, -0.02),
    ];
    const SIDES: u8 = 44;
    let Some(shields) = site.survey.shields() else {
        return;
    };
    for side in [-1.0, 1.0] {
        let middle = |out: f32| frame.at(side * shields.axis, shields.height, -site.deep - out);
        let point = |turn: f32, (reach, out): (f32, f32)| {
            let (sin, cos) = sin_cos(turn);
            middle(out) + (frame.x * cos + Vec3::Y * sin) * (shields.radius * reach)
        };
        for step in 0..SIDES {
            let (from, to) = (
                2.0 * PI * f32::from(step) / f32::from(SIDES),
                2.0 * PI * f32::from(step + 1) / f32::from(SIDES),
            );
            let (sin, cos) = sin_cos(f32::midpoint(from, to));
            let radial = frame.x * cos + Vec3::Y * sin;
            for pair in RIM.windows(2) {
                let corners = [
                    point(from, pair[0]),
                    point(to, pair[0]),
                    point(to, pair[1]),
                    point(from, pair[1]),
                ];
                // A face of the rim looks out of the wall, or away from the
                // middle, or towards it: whichever way it slopes.
                let out = radial * (pair[1].1 - pair[0].1) - frame.z * (pair[0].0 - pair[1].0);
                quad(stone, corners, out, STONE_TILE, tint);
            }
        }
        // On the left of who looks at it a man with a beard, on the right one
        // without: whose heads they are is nobody's business here.
        let shield = (middle(-0.02), shields.radius);
        bust::head(stone, frame, shield, side < 0.0, (STONE_TILE, tint));
    }
}

/// The podium around the foot of each pier: a plinth under a cap.
fn podium(site: &Site, frame: &Frame, stone: &mut MeshBuffer) {
    let podium = site.survey.podium();
    let (reach, top) = (podium.reach, podium.height);
    let cap = top - podium.cap;
    let profile = [
        (0.0, 0.0),
        (reach, 0.0),
        (reach, cap),
        (reach + 0.1, cap + podium.cap * 0.3),
        (reach + 0.1, top - podium.cap * 0.3),
        (0.0, top),
    ];
    let level = Bed::level(frame, 0.0);
    let (near, far, deep) = (site.radius, site.half, site.deep);
    // Each pier is walked with the open ground on the right.
    let right = [(near, deep), (near, -deep), (far, -deep), (far, deep)];
    let left = [(-near, -deep), (-near, deep), (-far, deep), (-far, -deep)];
    for pier in [right, left] {
        sweep(stone, &level, &pier, &profile, true, ISTRIAN);
    }
}

/// The two ends of the gate and the top of its wall; returns where the
/// brick of the top begins and ends across the gate.
fn ends(site: &Site, frame: &Frame, parts: &mut Parts) -> (f32, f32) {
    let (survey, crown) = (site.survey, site.survey.crown());
    let (outer, inner) = (survey.outer(), survey.inner());
    let outer_back = brick_back(site, outer, true);
    let inner_back = brick_back(site, inner, false);
    // Below the ledge of the outer face the end is as deep as the stone.
    let front = |height: f32, above: bool| {
        if height > outer.stone + 1e-3 || (above && height >= outer.stone - 1e-3) {
            -site.deep + outer_back(height)
        } else {
            -site.deep
        }
    };
    let rear = |height: f32| site.deep - inner_back(height);
    let mut levels = vec![0.0, crown.lean_from, inner.stone, outer.stone, site.top];
    levels.retain(|level| (0.0..=site.top).contains(level));
    levels.sort_by(f32::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    for side in [-1.0, 1.0] {
        for pair in levels.windows(2) {
            let (low, high) = (pair[0], pair[1]);
            let (x0, x1) = (site.half_at(low) * side, site.half_at(high) * side);
            let corners = [
                frame.at(x0, low, front(low, true)),
                frame.at(x0, low, rear(low)),
                frame.at(x1, high, rear(high)),
                frame.at(x1, high, front(high, false)),
            ];
            // Stone as high as the poorer face has it, brick above.
            let (mesh, tile, tint) = if high <= inner.stone.min(outer.stone) + 1e-3 {
                (&mut parts.stone, STONE_TILE, ISTRIAN)
            } else {
                (&mut parts.brick, BRICK_TILE, BRICK)
            };
            quad(mesh, corners, frame.x * side, tile, shade(tint, 0.94));
        }
    }
    let half = crown.top_width * 0.5;
    let (z0, z1) = (front(site.top, true), rear(site.top));
    let walk = [
        frame.at(-half, site.top, z0),
        frame.at(half, site.top, z0),
        frame.at(half, site.top, z1),
        frame.at(-half, site.top, z1),
    ];
    quad(
        &mut parts.brick,
        walk,
        Vec3::Y,
        BRICK_TILE,
        shade(BRICK, 0.9),
    );
    (z0, z1)
}

/// The merlons: as thick as the wall of brick they stand on, each with a
/// notch in its top.
fn merlons(site: &Site, frame: &Frame, (z0, z1): (f32, f32), brick: &mut MeshBuffer) {
    let crown = site.survey.crown();
    let half = crown.top_width * 0.5;
    let pitch = site.survey.merlon_pitch();
    let dip = crown.top - crown.notch;
    for merlon in 0..crown.merlons {
        let x0 = -half + f32::from(merlon) * pitch;
        let (x1, middle) = (x0 + crown.merlon, x0 + crown.merlon * 0.5);
        let left = [
            (x0, site.top),
            (middle, site.top),
            (middle, dip),
            (x0, crown.top),
        ];
        let right = [
            (middle, site.top),
            (x1, site.top),
            (x1, crown.top),
            (middle, dip),
        ];
        for (z, toward) in [(z0, -frame.z), (z1, frame.z)] {
            for half in [left, right] {
                let corners = half.map(|(x, y)| frame.at(x, y, z));
                quad(brick, corners, toward, BRICK_TILE, BRICK);
            }
        }
        for (x, toward) in [(x0, -frame.x), (x1, frame.x)] {
            let flank = [
                frame.at(x, site.top, z0),
                frame.at(x, site.top, z1),
                frame.at(x, crown.top, z1),
                frame.at(x, crown.top, z0),
            ];
            quad(brick, flank, toward, BRICK_TILE, shade(BRICK, 0.92));
        }
        for (from, to) in [
            ((x0, crown.top), (middle, dip)),
            ((middle, dip), (x1, crown.top)),
        ] {
            let cap = [
                frame.at(from.0, from.1, z0),
                frame.at(to.0, to.1, z0),
                frame.at(to.0, to.1, z1),
                frame.at(from.0, from.1, z1),
            ];
            quad(brick, cap, Vec3::Y, BRICK_TILE, shade(BRICK, 0.96));
        }
    }
}

/// The ring of bricks of a blind arch, flat on the side of a stump that
/// looks into town.
fn blind_arch(site: &Site, frame: &Frame, stump: &Stump, brick: &mut MeshBuffer) {
    const PIECES: u8 = 10;
    const RING: f32 = 0.32;
    let Some(arch) = stump.arch else {
        return;
    };
    let side = if stump.on_the_right { 1.0 } else { -1.0 };
    let half = (arch.along.1 - arch.along.0) * 0.5;
    let rise = arch.crown - arch.springing;
    // The circle through the two feet and the crown.
    let radius = (half * half + rise * rise) / (2.0 * rise);
    let middle = (
        side * (site.half + f32::midpoint(arch.along.0, arch.along.1)),
        arch.crown - radius,
    );
    let open = rimini_domain::math::asin((half / radius).clamp(-1.0, 1.0));
    let z = -site.deep + stump.back + stump.thick + PROUD * 0.5;
    let point = |piece: u8, reach: f32| {
        let turn = -open + 2.0 * open * f32::from(piece) / f32::from(PIECES);
        let (sin, cos) = sin_cos(turn);
        frame.at(middle.0 + reach * sin, middle.1 + reach * cos, z)
    };
    for piece in 0..PIECES {
        let corners = [
            point(piece, radius),
            point(piece + 1, radius),
            point(piece + 1, radius + RING),
            point(piece, radius + RING),
        ];
        quad(brick, corners, frame.z, BRICK_TILE * 0.5, shade(WALL, 1.08));
    }
}

/// What is left of the town wall at one end: brick, stretch by stretch,
/// and the rubble beyond it that slopes to the ground.
fn stump(site: &Site, frame: &Frame, stump: &Stump, parts: &mut Parts) {
    let side = if stump.on_the_right { 1.0 } else { -1.0 };
    let z = (
        -site.deep + stump.back,
        -site.deep + stump.back + stump.thick,
    );
    // It starts a hand inside the gate: no gap where the sides lean in.
    let mut from = site.half - 0.05;
    for &(long, high) in &stump.steps {
        let (a, b) = (from * side, (from + long) * side);
        let piece = [(a.min(b), a.max(b)), (0.0, high), z];
        block(
            &mut parts.brick,
            frame,
            piece,
            BRICK_TILE,
            shade(WALL, 0.97),
        );
        from += long;
    }
    blind_arch(site, frame, stump, &mut parts.brick);
    let Some((long, high)) = stump.ruin else {
        return;
    };
    // A wedge: as high as given where the wall ends, knee-high at its tip.
    let (near, far) = (from * side, (from + long) * side);
    let low = high.min(0.5);
    let at = |x: f32, y: f32, z: f32| frame.at(x, y, z);
    for (depth, toward) in [(z.0, -frame.z), (z.1, frame.z)] {
        let flank = [
            at(near, 0.0, depth),
            at(far, 0.0, depth),
            at(far, low, depth),
            at(near, high, depth),
        ];
        quad(&mut parts.rubble, flank, toward, STONE_TILE, RUBBLE);
    }
    let slope = [
        at(near, high, z.0),
        at(far, low, z.0),
        at(far, low, z.1),
        at(near, high, z.1),
    ];
    let up = Vec3::Y + frame.x * side;
    quad(
        &mut parts.rubble,
        slope,
        up,
        STONE_TILE,
        shade(RUBBLE, 1.05),
    );
    let tip = [
        at(far, 0.0, z.0),
        at(far, 0.0, z.1),
        at(far, low, z.1),
        at(far, low, z.0),
    ];
    quad(
        &mut parts.rubble,
        tip,
        frame.x * side,
        STONE_TILE,
        shade(RUBBLE, 0.9),
    );
}

/// Builds a gate as it was measured, on level ground around the middle of
/// its opening.
pub(crate) fn gate(arch: &Arch, survey: &ArchSurvey, chunk: &mut Chunk) {
    let site = Site::of(arch, survey);
    // Seen from outside the town, and from inside it: the same wall from
    // its two sides. What is told from outside reads the other way round
    // from inside.
    let outside = Frame::new(arch.centre(), arch.across());
    let inside = Frame::new(arch.centre(), -arch.across());
    let mirrored = Face {
        slabs: survey
            .inner()
            .slabs
            .iter()
            .map(|slab| Slab {
                across: (-slab.across.1, -slab.across.0),
                up: slab.up,
            })
            .collect(),
        ..survey.inner().clone()
    };
    let mut parts = Parts::default();
    for (frame, face, outer) in [
        (&outside, survey.outer(), true),
        (&inside, &mirrored, false),
    ] {
        wall(&site, frame, face, outer, &mut parts);
        surround(&site, frame, &mut parts.stone);
        columns(&site, frame, face, &mut parts.stone);
        entablature(&site, frame, face, &mut parts.stone);
        pediment(&site, frame, &mut parts.stone);
        shields(&site, frame, &mut parts.stone, ISTRIAN);
    }
    let arc = curve(0.0, site.radius, site.springing, site.radius);
    intrados(&outside, &mut parts.stone, &arc, 0.0, site.deep, ISTRIAN);
    podium(&site, &outside, &mut parts.stone);
    let across = ends(&site, &outside, &mut parts);
    merlons(&site, &outside, across, &mut parts.brick);
    for wall in survey.stumps() {
        stump(&site, &outside, wall, &mut parts);
    }
    // What is left of the towers: low rubble on the ground in front.
    for remain in survey.remains() {
        let out = -site.deep - remain.front.1;
        let piece = [
            remain.across,
            (0.0, remain.height),
            (out, -site.deep - remain.front.0),
        ];
        block(&mut parts.rubble, &outside, piece, STONE_TILE, RUBBLE);
    }
    chunk.surface(Surface::Ashlar).append(&parts.stone);
    chunk.surface(Surface::PaleBrick).append(&parts.brick);
    chunk.surface(Surface::Stone).append(&parts.rubble);
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use rimini_domain::city::ElementId;
    use rimini_domain::fixtures;

    use super::*;

    /// A gate like the Arch of Augustus, its wall running east: the outer
    /// face looks south.
    fn gate_at(centre: Vec2) -> Arch {
        Arch::new(
            ElementId(1),
            None,
            centre,
            Vec2::X,
            15.2,
            4.1,
            17.2,
            8.84,
            10.0,
        )
        .and_then(|arch| arch.surveyed(&fixtures::roman_gate()))
        .expect("a gate that fits")
    }

    fn built(centre: Vec2) -> Chunk {
        let arch = gate_at(centre);
        let mut chunk = Chunk::default();
        gate(&arch, arch.survey().expect("measured"), &mut chunk);
        chunk
    }

    fn corners(mesh: &MeshBuffer) -> impl Iterator<Item = Vec3> + '_ {
        mesh.positions.iter().map(|p| Vec3::from_array(*p))
    }

    fn mesh(chunk: &Chunk, wanted: Surface) -> &MeshBuffer {
        chunk
            .surfaces()
            .find(|(surface, _)| *surface == wanted)
            .map(|(_, mesh)| mesh)
            .expect("the surface is there")
    }

    #[test]
    fn a_measured_gate_is_stone_below_and_brick_above_and_one_walks_through_it() {
        let chunk = built(Vec2::ZERO);
        let (stone, brick) = (
            mesh(&chunk, Surface::Ashlar),
            mesh(&chunk, Surface::PaleBrick),
        );
        // Every face is wound the way its normal looks; on the heads in the
        // shields, round and small, a few only roughly.
        for buffer in [stone, brick, mesh(&chunk, Surface::Stone)] {
            let mut steep = 0;
            for triangle in buffer.indices.chunks(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|at| Vec3::from_array(buffer.positions[triangle[at] as usize]));
                let normal = (b - a).cross(c - a);
                let stored = Vec3::from_array(buffer.normals[triangle[0] as usize]);
                let agree = normal.normalize_or(stored).dot(stored);
                assert!(normal.length() < 1e-6 || agree > -0.95, "{agree}");
                steep += usize::from(normal.length() >= 1e-6 && agree <= 0.5);
            }
            assert!(steep * 50 < buffer.triangle_count(), "{steep}");
        }
        // Nothing stands in the opening: 8.84 m wide, clear up to where the
        // arch springs (the mouldings it springs from come in by a hand).
        let in_the_way = corners(stone)
            .chain(corners(brick))
            .any(|p| p.x.abs() < 4.42 - 0.13 && (0.05..5.2).contains(&p.y) && p.z.abs() < 2.0);
        assert!(!in_the_way);
        // The brick ends in the merlons, 18.63 m up; the stone of the outer
        // face ends at 15.1 m, but for the slab of the inscription.
        let top = |buffer: &MeshBuffer| corners(buffer).map(|p| p.y).fold(0.0, f32::max);
        assert!((top(brick) - 18.63).abs() < 1e-3, "{}", top(brick));
        assert!((top(stone) - 16.93).abs() < 1e-3, "{}", top(stone));
        // It stands on the ground, and nothing goes below it.
        let lowest = corners(stone).map(|p| p.y).fold(f32::INFINITY, f32::min);
        assert!(lowest.abs() < 1e-4, "{lowest}");
        // A whole monument for less than a palace costs.
        assert!(
            chunk.triangle_count() < 60_000,
            "{}",
            chunk.triangle_count()
        );
        assert_eq!(chunk, built(Vec2::ZERO));
    }

    #[test]
    fn the_two_faces_are_what_is_left_of_each() {
        let chunk = built(Vec2::ZERO);
        let (stone, brick) = (
            mesh(&chunk, Surface::Ashlar),
            mesh(&chunk, Surface::PaleBrick),
        );
        // The wall runs east and its outer face looks south: world +z.
        // A capital stands out of the outer face beside the shield, and the
        // entablature comes forward over it; on the inner face the shafts
        // are broken at 8.2 m and nothing stands out up there.
        let by_the_column = |p: Vec3| (p.x.abs() - 5.95).abs() < 0.6 && (8.4..11.5).contains(&p.y);
        assert!(corners(stone).any(|p| by_the_column(p) && p.z > 2.05 + 0.3));
        assert!(!corners(stone).any(|p| by_the_column(p) && p.z < -2.05 - 0.05));
        assert!(corners(stone).any(|p| (p.x.abs() - 5.95).abs() < 0.5 && p.z < -2.3 && p.y > 7.0));
        // Brick down to 9.7 m on the inner face, only above 15.1 m on the outer one.
        let lowest = |outer: bool| {
            corners(brick)
                .filter(|p| p.x.abs() < 7.5 && if outer { p.z > 1.0 } else { p.z < -1.0 })
                .map(|p| p.y)
                .fold(f32::INFINITY, f32::min)
        };
        assert!((lowest(true) - 15.1).abs() < 1e-3, "{}", lowest(true));
        assert!((lowest(false) - 9.7).abs() < 1e-3, "{}", lowest(false));
        // The top is narrower than the foot, across and along.
        let at_the_sill: Vec<Vec3> = corners(brick)
            .filter(|p| (p.y - 17.2).abs() < 1e-3)
            .collect();
        let reach = |pick: fn(&Vec3) -> f32| at_the_sill.iter().map(pick).fold(0.0, f32::max);
        assert!((reach(|p| p.x.abs()) - 7.275).abs() < 1e-3);
        assert!((reach(|p| p.z) - (2.05 - 0.9)).abs() < 1e-3);
        assert!((reach(|p| -p.z) - (2.05 - 0.7)).abs() < 1e-3);
    }

    #[test]
    fn the_stumps_of_the_walls_and_the_remains_of_the_towers_stand_at_its_ends() {
        let chunk = built(Vec2::new(40.0, -20.0));
        let brick = mesh(&chunk, Surface::PaleBrick);
        let rubble = mesh(&chunk, Surface::Stone);
        // Seen from outside (from the south) the right is east: a stump
        // 5.3 m long there, 5 m of wall and 3.1 m of ruin on the left.
        let east = corners(brick).map(|p| p.x - 40.0).fold(0.0, f32::max);
        let west = corners(brick).map(|p| 40.0 - p.x).fold(0.0, f32::max);
        assert!((east - (7.6 - 0.05 + 5.3)).abs() < 1e-3, "{east}");
        assert!((west - (7.6 - 0.05 + 5.0)).abs() < 1e-3, "{west}");
        let ruin = corners(rubble).map(|p| 40.0 - p.x).fold(0.0, f32::max);
        assert!((ruin - (7.6 - 0.05 + 5.0 + 3.1)).abs() < 1e-3, "{ruin}");
        // The remains of a tower lie in front of the outer face: south.
        assert!(corners(rubble).any(|p| p.z - 20.0 > 2.05 + 4.9 && p.y < 0.71));
        // A stump is no higher than its highest stretch, away from the gate.
        let beside = corners(brick)
            .filter(|p| (p.x - 40.0).abs() > 8.0)
            .map(|p| p.y)
            .fold(0.0, f32::max);
        assert!((beside - 9.7).abs() < 1e-3, "{beside}");
    }

    #[test]
    fn the_stone_is_a_warm_cream_and_the_walls_are_redder_than_the_attic() {
        let chunk = built(Vec2::new(40.0, -20.0));
        // Istrian stone in the sun is cream, never a grey: more red than
        // green, more green than blue, on every block.
        let stone = mesh(&chunk, Surface::Ashlar);
        assert!(stone.colours.iter().all(|c| c[0] > c[1] && c[1] > c[2]));
        // How much green a brick keeps for its red, at its reddest.
        let brick = mesh(&chunk, Surface::PaleBrick);
        let green = |keep: &dyn Fn(Vec3) -> bool| {
            brick
                .positions
                .iter()
                .zip(&brick.colours)
                .filter(|(p, _)| keep(Vec3::from_array(**p)))
                .map(|(_, c)| c[1] / c[0])
                .fold(f32::INFINITY, f32::min)
        };
        let attic = green(&|p| (p.x - 40.0).abs() < 7.0 && p.y > 15.5);
        let walls = green(&|p| (p.x - 40.0).abs() > 8.0);
        assert!(attic.is_finite() && walls.is_finite());
        assert!(walls < attic - 0.1, "{walls} against {attic}");
    }
}
