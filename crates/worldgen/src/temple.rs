//! A small temple somebody measured ([`TempleSurvey`]): walls between columns
//! on pedestals, a grated window to each hand of the door, a drum and a dome
//! in slices, the lantern with its own small dome, the gable with a bell over
//! the door. Built on level ground at height zero.

use glam::{Vec2, Vec3};
use rimini_domain::math::{FRAC_PI_2, PI, sin_cos, to_world};
use rimini_domain::matter::Matter;
use rimini_domain::temple::{STEP, Temple, TempleSurvey};

use crate::arcade::moulding::{Bed, sweep as moulding};
use crate::building::WallPlane;
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};
use crate::monuments::{Frame, curve, intrados};
use crate::turned::{Shading, around, plate, sweep};

/// How high the pedestals of the columns are, with the plinth of the walls.
const PEDESTAL: f32 = 0.63;
/// From the capitals to the cornice, and the cornice: how high, how far out.
const ENTABLATURE: f32 = 0.45;
const CORNICE: (f32, f32) = (0.22, 0.2);
/// The door and the windows beside it: how wide, how high their heads are.
const DOOR: (f32, f32) = (1.2, 3.05);
const WINDOW: (f32, f32) = (1.02, 2.95);
/// The frame around an opening.
const FRAME: f32 = 0.17;
/// The lantern: how far out its glass is.
const LANTERN: f32 = 0.33;
/// The gable with the bell: how wide, how thick, how wide its arch is.
const GABLE: (f32, f32, f32) = (0.94, 0.42, 0.36);
/// The shells over the columns beside the door: how far out.
const SHELL: f32 = 0.56;
const DARK: Tint = [0.012, 0.012, 0.014, 1.0];
/// Bronze leaves gone green, and what is left of their brown.
const LEAF: Tint = [0.045, 0.085, 0.06, 1.0];
/// The slab over the door, brown with the years.
const LINTEL: Tint = [0.24, 0.17, 0.115, 1.0];
/// The panes of the lantern, painted pale.
const PANE: Tint = [0.24, 0.26, 0.24, 1.0];

/// A cornice of the temple: how far out and how high, as parts of it.
const CYMA: [(f32, f32); 8] = [
    (0.0, 0.0),
    (0.2, 0.0),
    (0.3, 0.3),
    (0.55, 0.42),
    (0.85, 0.55),
    (1.0, 0.68),
    (1.0, 1.0),
    (0.0, 1.05),
];

fn cyma((reach, high): (f32, f32)) -> Vec<(f32, f32)> {
    CYMA.map(|(out, up)| (out * reach, up * high)).to_vec()
}

/// Builds the temple.
pub(crate) fn surveyed(temple: &Temple, survey: &TempleSurvey, chunk: &mut Chunk) {
    let (radius, walls) = (temple.radius(), temple.walls());
    let marble = tint(temple.wall_colour());
    let metal = tint(temple.dome_colour());
    let turn = PI / f32::from(temple.sides());
    let spokes = around(temple.towards(), temple.sides(), turn);
    let centre = temple.centre();
    let floor = 2.0 * STEP.1;
    let foot = floor + PEDESTAL;
    let frieze = walls - CORNICE.0 - ENTABLATURE;
    let wall = radius * temple.wall();
    // The entablature stands between the wall and the columns.
    let face = wall + (radius - wall) * 0.45;

    let stone = chunk.made_of(Surface::Marble, Matter::Marble);
    let flat = |mesh: &mut MeshBuffer, profile: &[(f32, f32)], colour: Tint| {
        sweep(mesh, centre, &spokes, profile, Shading::Flat, colour);
    };
    // Steps, plinth, wall, entablature, cornice, attic: one profile.
    let out = 2.0 * STEP.0;
    flat(
        stone,
        &[
            (radius + out, 0.0),
            (radius + out, STEP.1),
            (radius + STEP.0, STEP.1),
            (radius + STEP.0, floor),
            (face, floor),
            (face, foot - 0.1),
            (face + 0.06, foot - 0.07),
            (face + 0.06, foot),
            (wall, foot),
            (wall, frieze),
            (face - 0.06, frieze),
            (face - 0.06, frieze + 0.12),
            (face - 0.02, frieze + 0.14),
            (face - 0.02, frieze + 0.24),
            (face, frieze + 0.26),
            (face, walls - CORNICE.0),
            (face + CORNICE.1 * 0.5, walls - CORNICE.0 * 0.8),
            (face + CORNICE.1 * 0.6, walls - CORNICE.0 * 0.45),
            (face + CORNICE.1, walls - CORNICE.0 * 0.35),
            (face + CORNICE.1, walls),
            (wall + 0.06, walls + 0.02),
            (wall + 0.06, survey.drum - 0.12),
            (wall + 0.14, survey.drum - 0.09),
            (wall + 0.24, survey.drum - 0.04),
            (wall + 0.24, survey.drum),
            (wall - 0.1, survey.drum + 0.03),
        ],
        marble,
    );
    columns(temple, stone, (floor, foot, frieze, walls), marble);
    // The dome, a little under a quarter of a circle, with a rib of copper
    // on each of its edges.
    let (start, neck) = (wall + 0.1, LANTERN * 1.5);
    let rise = survey.dome - survey.drum;
    let slope: Vec<(f32, f32)> = (0..=10_u8)
        .map(|step| {
            let (sin, cos) = sin_cos(f32::from(step) / 10.0 * FRAC_PI_2 * 0.86);
            let top = sin_cos(FRAC_PI_2 * 0.86);
            let out = (cos - top.1) / (1.0 - top.1);
            (
                neck + (start - neck) * out,
                survey.drum + rise * sin / top.0,
            )
        })
        .collect();
    let copper = chunk.made_of(Surface::Plaster, Matter::Bronze);
    flat(copper, &slope, metal);
    for spoke in &spokes {
        for pair in slope.windows(2) {
            let at = |(out, up): (f32, f32)| to_world(centre + *spoke * out, up);
            let ends = (at(pair[0]), at(pair[1]));
            crate::turned::bar(copper, ends.0, ends.1, (0.022, 0.022), 5, shade(metal, 0.8));
        }
    }
    lantern(temple, survey, chunk, (&spokes, marble, metal));
    let sides = temple.sides();
    for (side, way) in around(temple.towards(), sides, 0.0).into_iter().enumerate() {
        // The door looks where the first side does; its neighbours are the
        // second and the last.
        let apothem = sin_cos(turn).1 * wall;
        // A plane looks to the right of the way it runs.
        let plane = WallPlane::new(centre + way * apothem, way.perp(), 0.0);
        if side == 0 {
            door(&plane, chunk, (floor, frieze), marble);
            let out = sin_cos(turn).1 * face - apothem;
            gable(&plane, chunk, (survey, walls), out, marble);
        } else if side == 1 || side + 1 == usize::from(sides) {
            window(&plane, chunk, foot + 0.02, marble);
        } else {
            blank(&plane, chunk, (foot, frieze), marble);
        }
    }
}

/// A column at every corner: pedestal, base, shaft, capital, and the piece of
/// entablature that comes out over it.
fn columns(
    temple: &Temple,
    stone: &mut MeshBuffer,
    (floor, foot, frieze, walls): (f32, f32, f32, f32),
    marble: Tint,
) {
    let (out, thick) = temple.column();
    let tile = Surface::Marble.tile_metres();
    for corner in temple.ring(out) {
        let way = (corner - temple.centre()).normalize_or(Vec2::X);
        let along = to_world(way.perp(), 0.0);
        // Everything but the column itself reaches back to the wall.
        let mut block = |half: f32, y: (f32, f32), front: f32| {
            let deep = front + thick * 3.0;
            let size = Vec3::new(half * 2.0, y.1 - y.0, deep);
            let at = corner + way * (front - deep * 0.5);
            stone.slab(to_world(at, y.0), along, size, tile, marble);
        };
        block(thick * 1.4, (floor, foot - 0.09), thick * 1.4);
        block(thick * 1.6, (floor, floor + 0.07), thick * 1.6);
        block(thick * 1.7, (foot - 0.09, foot), thick * 1.7);
        block(thick * 1.05, (frieze, walls - CORNICE.0), thick * 1.05);
        block(thick * 1.25, (frieze + 0.13, frieze + 0.2), thick * 1.25);
        let frame = Frame {
            origin: to_world(corner, 0.0),
            x: along,
            z: Vec3::Y.cross(along),
        };
        // `z` of a frame is up x along: which side the open air is on.
        let ahead = frame.z.dot(to_world(way, 0.0)).signum();
        let reach = thick * 1.05;
        let mut path = vec![
            (reach, -thick * 2.0),
            (reach, reach),
            (-reach, reach),
            (-reach, -thick * 2.0),
        ];
        if ahead < 0.0 {
            path = path.into_iter().rev().map(|(x, z)| (x, -z)).collect();
        }
        for (high, size) in [
            (walls - CORNICE.0, (CORNICE.1, CORNICE.0)),
            (frieze - 0.12, (thick * 0.7, 0.12)),
        ] {
            let bed = Bed::level(&frame, high);
            moulding(stone, &bed, &path, &cyma(size), false, marble);
        }
        let profile = [
            (thick * 1.35, foot),
            (thick * 1.35, foot + 0.05),
            (thick * 1.1, foot + 0.07),
            (thick * 1.2, foot + 0.11),
            (thick, foot + 0.15),
            (thick * 0.99, foot + (frieze - foot) * 0.4),
            (thick * 0.84, frieze - 0.3),
            (thick * 0.97, frieze - 0.28),
            (thick * 0.84, frieze - 0.25),
            (thick * 0.86, frieze - 0.17),
            (thick * 1.1, frieze - 0.12),
        ];
        let ring = around(Vec2::X, 14, 0.0);
        sweep(stone, corner, &ring, &profile, Shading::Round, marble);
    }
}

/// The scrolls at the corners of the lantern: thick at the foot, hollow in the
/// middle.
fn scrolls(
    centre: Vec2,
    spokes: &[Vec2],
    stone: &mut MeshBuffer,
    (low, high): (f32, f32),
    marble: Tint,
) {
    let tall = high - low - 0.2;
    let outline = [
        (-0.02, 0.0),
        (0.17, 0.0),
        (0.19, 0.08),
        (0.16, 0.2),
        (0.08, 0.34),
        (0.05, 0.55),
        (0.08, 0.78),
        (0.12, 0.9),
        (0.11, 1.0),
        (-0.02, 1.0),
    ];
    for spoke in spokes {
        let foot = to_world(centre + *spoke * LANTERN, low + 0.09);
        let (out, across) = (to_world(*spoke, 0.0), to_world(spoke.perp(), 0.0));
        let half = 0.045;
        let point =
            |(x, up): (f32, f32), side: f32| foot + out * x + Vec3::Y * up * tall + across * side;
        for side in [-half, half] {
            // Hollow: from the back of each stretch to its edge.
            for pair in outline[1..9].windows(2) {
                let ear = [
                    point((-0.02, pair[0].1), side),
                    point(pair[0], side),
                    point(pair[1], side),
                    point((-0.02, pair[1].1), side),
                ];
                crate::turned::face(stone, &ear, across * side, marble);
            }
        }
        for pair in outline.windows(2) {
            let edge = [
                point(pair[0], -half),
                point(pair[1], -half),
                point(pair[1], half),
                point(pair[0], half),
            ];
            let toward = out * (pair[1].1 - pair[0].1) + Vec3::Y * (pair[0].0 - pair[1].0);
            crate::turned::face(stone, &edge, toward, marble);
        }
    }
}

/// The lantern: a sill, pale panes, a scroll of stone at every corner, a
/// cornice, a small dome and the iron cross in its crown.
fn lantern(
    temple: &Temple,
    survey: &TempleSurvey,
    chunk: &mut Chunk,
    (spokes, marble, metal): (&[Vec2], Tint, Tint),
) {
    let centre = temple.centre();
    let (low, high) = (survey.dome, survey.lantern);
    let glass = [(LANTERN, low), (LANTERN, high - 0.1)];
    let panes = chunk.made_of(Surface::Plaster, Matter::Glass);
    sweep(panes, centre, spokes, &glass, Shading::Flat, PANE);
    let stone = chunk.made_of(Surface::Marble, Matter::Marble);
    let sill = [
        (LANTERN * 1.75, low - 0.08),
        (LANTERN * 1.75, low - 0.02),
        (LANTERN * 1.5, low + 0.03),
        (LANTERN * 1.5, low + 0.09),
        (LANTERN, low + 0.12),
    ];
    let eave = [
        (LANTERN, high - 0.14),
        (LANTERN * 1.25, high - 0.12),
        (LANTERN * 1.35, high - 0.06),
        (LANTERN * 1.6, high - 0.03),
        (LANTERN * 1.6, high),
        (LANTERN, high + 0.02),
    ];
    for profile in [&sill[..], &eave[..]] {
        sweep(stone, centre, spokes, profile, Shading::Flat, marble);
    }
    scrolls(centre, spokes, stone, (low, high), marble);
    let cap = survey.cap - high;
    let dome = [
        (LANTERN * 1.28, high),
        (LANTERN * 1.26, high + cap * 0.2),
        (LANTERN * 1.12, high + cap * 0.5),
        (LANTERN * 0.8, high + cap * 0.78),
        (LANTERN * 0.35, high + cap * 0.96),
        (0.06, survey.cap),
        (0.09, survey.cap + 0.05),
        (0.05, survey.cap + 0.1),
        (0.07, survey.cap + 0.14),
        (0.0, survey.cap + 0.2),
    ];
    let bronze = chunk.made_of(Surface::Plaster, Matter::Bronze);
    sweep(bronze, centre, spokes, &dome, Shading::Flat, metal);
    let iron = chunk.made_of(Surface::Metal, Matter::Iron);
    let at = |up: f32| to_world(centre, up);
    let bar = crate::turned::bar;
    bar(
        iron,
        at(survey.cap + 0.15),
        at(survey.tip),
        (0.016, 0.012),
        5,
        DARK,
    );
    let crown = survey.cap + 0.26;
    for spoke in spokes {
        let leaf = to_world(*spoke, 0.0);
        let ends = (
            at(crown - 0.08) + leaf * 0.03,
            at(crown + 0.06) + leaf * 0.1,
        );
        bar(iron, ends.0, ends.1, (0.02, 0.012), 4, DARK);
    }
    // The arms of the cross are square to the door.
    let arm = to_world(temple.towards().perp(), 0.0) * 0.23;
    let cross = at(survey.tip - 0.24);
    bar(iron, cross - arm, cross + arm, (0.012, 0.012), 5, DARK);
}

/// The frame of an opening: two jambs and a head of stone.
fn framed(
    face: &WallPlane,
    stone: &mut MeshBuffer,
    (wide, from, to): (f32, f32, f32),
    deep: f32,
    marble: Tint,
) {
    let half = wide * 0.5;
    let along = face.at(1.0, 0.0, 0.0) - face.at(0.0, 0.0, 0.0);
    let tile = Surface::Marble.tile_metres();
    let mut bar = |x: (f32, f32), y: (f32, f32), out: f32| {
        let base = face.at(f32::midpoint(x.0, x.1), y.0, out * 0.5 - 0.05);
        let size = Vec3::new(x.1 - x.0, y.1 - y.0, out + 0.1);
        stone.slab(base, along, size, tile, marble);
    };
    // Two flat bands, the outer one further out.
    for (near, far, out) in [(0.0, FRAME * 0.6, deep), (FRAME * 0.6, FRAME, deep + 0.03)] {
        bar((-half - far, -half - near), (from, to + near), out);
        bar((half + near, half + far), (from, to + near), out);
        bar((-half - far, half + far), (to + near, to + far), out);
    }
}

/// The door: a frame, two leaves of green bronze under two fixed panels, and
/// the brown slab over it.
fn door(face: &WallPlane, chunk: &mut Chunk, (floor, frieze): (f32, f32), marble: Tint) {
    let (wide, top) = DOOR;
    let half = wide * 0.5;
    let stone = chunk.made_of(Surface::Marble, Matter::Marble);
    framed(face, stone, (wide, floor, top), 0.12, marble);
    let along = face.at(1.0, 0.0, 0.0) - face.at(0.0, 0.0, 0.0);
    let out = face.at(0.0, 0.0, 1.0) - face.at(0.0, 0.0, 0.0);
    let slab = face.at(0.0, frieze + 0.03, 0.2);
    let size = Vec3::new(1.5, ENTABLATURE - 0.04, 0.24);
    stone.slab(slab, along, size, Surface::Marble.tile_metres(), LINTEL);
    let bronze = chunk.made_of(Surface::Plaster, Matter::Bronze);
    // The fixed panels stand at two thirds of the height.
    let lintel = floor + (top - floor) * 0.7;
    let back = [
        face.at(-half, floor, 0.02),
        face.at(half, floor, 0.02),
        face.at(half, top, 0.02),
        face.at(-half, top, 0.02),
    ];
    crate::turned::face(bronze, &back, out, LEAF);
    for hand in [-1.0_f32, 1.0] {
        let x = hand * half * 0.5;
        let reach = half * 0.42;
        for (y, tone) in [
            ((lintel + 0.09, top - 0.06), 1.5),
            ((floor + 0.1, floor + 0.5), 0.9),
            ((floor + 0.58, lintel - 0.12), 1.0),
        ] {
            let low = face.at(0.0, y.0, 0.02);
            let tall = y.1 - y.0;
            let outline = [
                (x - reach, 0.0),
                (x + reach, 0.0),
                (x + reach, tall),
                (x - reach, tall),
            ];
            plate(bronze, low, (along, out), &outline, 0.03, shade(LEAF, tone));
            let inner = [
                (x - reach * 0.72, 0.07),
                (x + reach * 0.72, 0.07),
                (x + reach * 0.72, tall - 0.07),
                (x - reach * 0.72, tall - 0.07),
            ];
            let near = low + out * 0.03;
            plate(
                bronze,
                near,
                (along, out),
                &inner,
                0.02,
                shade(LEAF, tone * 0.85),
            );
        }
    }
}

/// A window with its lattice of iron, square bars set on their corners.
fn window(face: &WallPlane, chunk: &mut Chunk, from: f32, marble: Tint) {
    let (wide, to) = WINDOW;
    let half = wide * 0.5;
    let stone = chunk.made_of(Surface::Marble, Matter::Marble);
    framed(face, stone, (wide, from, to), 0.1, marble);
    // Behind the lattice it is dark: no pane that mirrors the sky.
    let glass = chunk.made_of(Surface::Plaster, Matter::Glass);
    face.rect(glass, 1.0, (-half, half), (from, to), 0.01, DARK);
    let iron = chunk.made_of(Surface::Metal, Matter::Iron);
    let tall = to - from;
    // Each bar leans one across for one and a half up.
    let (step, lean) = (0.2, 1.5);
    let lines = ((wide + tall / lean) / step).ceil() as i32;
    for index in 0..=lines {
        let foot = -half - tall / lean + step * index as f32;
        for hand in [-1.0_f32, 1.0] {
            // Where the bar enters the opening and where it leaves it.
            let start = foot.max(-half);
            let end = (foot + tall / lean).min(half);
            if end - start < 0.03 {
                continue;
            }
            let at = |x: f32| face.at(hand * x, from + (x - foot) * lean, 0.05);
            crate::turned::bar(iron, at(start), at(end), (0.009, 0.009), 4, DARK);
        }
    }
}

/// A side with neither door nor window: two pale slabs in a frame.
fn blank(face: &WallPlane, chunk: &mut Chunk, (foot, frieze): (f32, f32), marble: Tint) {
    let stone = chunk.made_of(Surface::Marble, Matter::Marble);
    let (half, y) = (WINDOW.0 * 0.5, (foot + 0.02, WINDOW.1.min(frieze - 0.2)));
    framed(face, stone, (WINDOW.0, y.0, y.1), 0.05, marble);
    let tile = Surface::Marble.tile_metres();
    let pale = shade(marble, 1.04);
    face.rect(stone, tile, (-half, half), y, 0.012, pale);
}

/// Over the door: the block with the gable on it, open in a small arch with a
/// bell, and a shell over the column to each side.
fn gable(
    face: &WallPlane,
    chunk: &mut Chunk,
    (survey, walls): (&TempleSurvey, f32),
    out: f32,
    marble: Tint,
) {
    let (wide, thick, clear) = GABLE;
    let along = face.at(1.0, 0.0, 0.0) - face.at(0.0, 0.0, 0.0);
    let forth = face.at(0.0, 0.0, 1.0) - face.at(0.0, 0.0, 0.0);
    let frame = Frame {
        origin: face.at(0.0, 0.0, out - thick * 0.5 + 0.08),
        x: along,
        z: forth,
    };
    let (half, deep) = (wide * 0.5, thick * 0.5);
    let sill = survey.drum + 0.12;
    let brow = survey.gable - 0.42;
    let stone = chunk.made_of(Surface::Marble, Matter::Marble);
    let tile = Surface::Marble.tile_metres();
    let mut block = |x: (f32, f32), y: (f32, f32), more: f32| {
        let base = frame.at(f32::midpoint(x.0, x.1), y.0, 0.0);
        let size = Vec3::new(x.1 - x.0, y.1 - y.0, thick + more);
        stone.slab(base, along, size, tile, marble);
    };
    block((-half * 1.2, half * 1.2), (walls, sill - 0.1), 0.08);
    block((-half * 1.05, half * 1.05), (sill - 0.1, sill), 0.03);
    let arm = (half - clear * 0.5) * 0.5 + clear * 0.5;
    let springing = brow - clear * 0.5 - 0.06;
    for hand in [-1.0_f32, 1.0] {
        let (a, b) = (hand * half, hand * clear * 0.5);
        let x = (a.min(b), a.max(b));
        block(x, (sill, springing), 0.0);
        let x = (hand * arm - 0.16, hand * arm + 0.16);
        block(x, (springing - 0.1, springing), 0.06);
    }
    let arch = curve(0.0, clear * 0.5, springing, clear * 0.5);
    for (way, z) in [(1.0, deep), (-1.0, -deep)] {
        for pair in arch.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let over = [(x0, y0), (x1, y1), (x1, brow), (x0, brow)];
            frame.upright(stone, way, z, &over, marble);
        }
        for (x0, x1) in [(-half, -clear * 0.5), (clear * 0.5, half)] {
            let over = [(x0, springing), (x1, springing), (x1, brow), (x0, brow)];
            frame.upright(stone, way, z, &over, marble);
        }
    }
    for hand in [-1.0_f32, 1.0] {
        let x = hand * half;
        let end = [
            frame.at(x, springing, -deep),
            frame.at(x, springing, deep),
            frame.at(x, brow, deep),
            frame.at(x, brow, -deep),
        ];
        Frame::panel(stone, end, along * hand, forth, marble);
    }
    intrados(&frame, stone, &arch, springing, deep, shade(marble, 0.8));
    pediment(stone, &frame, (half, deep), (brow, survey.gable), marble);
    for hand in [-1.0_f32, 1.0] {
        shell(
            stone,
            &frame,
            (hand * (half * 1.2 + SHELL + 0.02), walls),
            hand,
            marble,
        );
    }
    let bell = chunk.made_of(Surface::Metal, Matter::Bronze);
    let at = frame.at(0.0, 0.0, 0.0);
    let (hang, tall) = (springing + 0.08, 0.36);
    let profile = [
        (tall * 0.42, hang - tall),
        (tall * 0.3, hang - tall * 0.7),
        (tall * 0.24, hang - tall * 0.2),
        (0.0, hang),
    ];
    let ring = around(Vec2::X, 10, 0.0);
    let plan = Vec2::new(at.x, -at.z);
    sweep(bell, plan, &ring, &profile, Shading::Round, DARK);
}

/// The pediment of the gable: a cornice, two slopes, a small round hole.
fn pediment(
    stone: &mut MeshBuffer,
    frame: &Frame,
    (half, deep): (f32, f32),
    (brow, top): (f32, f32),
    marble: Tint,
) {
    let ring = [(half, deep), (-half, deep), (-half, -deep), (half, -deep)];
    let bed = Bed::level(frame, brow);
    moulding(stone, &bed, &ring, &cyma((0.12, 0.1)), true, marble);
    let eave = brow + 0.1;
    let reach = half + 0.12;
    for (way, z) in [(1.0, deep), (-1.0, -deep)] {
        let gable = [(-reach, eave), (reach, eave), (0.0, top - 0.05)];
        frame.upright(stone, way, z, &gable, shade(marble, 0.95));
        let hole = [
            (-0.05, eave + 0.05),
            (0.05, eave + 0.05),
            (0.05, eave + 0.16),
            (-0.05, eave + 0.16),
        ];
        frame.upright(stone, way, z + way * 0.004, &hole, shade(marble, 0.25));
    }
    for hand in [-1.0_f32, 1.0] {
        let out = deep + 0.1;
        let slope = |lift: f32| {
            [
                frame.at(hand * reach, eave + lift, out),
                frame.at(0.0, top - 0.05 + lift, out),
                frame.at(0.0, top - 0.05 + lift, -out),
                frame.at(hand * reach, eave + lift, -out),
            ]
        };
        let (low, high) = (slope(0.0), slope(0.05));
        let up = frame.x * hand + Vec3::Y;
        crate::turned::face(stone, &high, up, marble);
        crate::turned::face(stone, &low, -up, marble);
        for (a, b, way) in [(0, 1, 1.0), (3, 2, -1.0)] {
            let edge = [low[a], low[b], high[b], high[a]];
            crate::turned::face(stone, &edge, frame.z * way, marble);
        }
    }
}

/// A quarter of a wheel over a column, its outer rim raised, hollowed inside
/// like a shell: `foot` is where its rays start from.
fn shell(stone: &mut MeshBuffer, frame: &Frame, foot: (f32, f32), hand: f32, marble: Tint) {
    const RAYS: u8 = 8;
    let z = (-0.12, 0.14);
    // The rays start at the foot nearest the middle and open outwards.
    let from = (foot.0 - hand * SHELL, foot.1 + 0.02);
    let rim = |ray: u8, reach: f32| {
        let (sin, cos) = sin_cos(FRAC_PI_2 * f32::from(ray) / f32::from(RAYS));
        (from.0 + hand * reach * cos, from.1 + reach * sin)
    };
    for ray in 0..RAYS {
        let (inner, outer) = (SHELL * 0.84, SHELL);
        let (a, b) = (rim(ray, outer), rim(ray + 1, outer));
        let (c, d) = (rim(ray, inner), rim(ray + 1, inner));
        for (way, at) in [(1.0, z.1), (-1.0, z.0)] {
            frame.upright(stone, way, at, &[a, b, d, c], marble);
        }
        let edge = |p: (f32, f32), q: (f32, f32)| {
            [
                frame.at(p.0, p.1, z.0),
                frame.at(q.0, q.1, z.0),
                frame.at(q.0, q.1, z.1),
                frame.at(p.0, p.1, z.1),
            ]
        };
        let out = frame.at(a.0, a.1, 0.0) - frame.at(from.0, from.1, 0.0);
        crate::turned::face(stone, &edge(a, b), out, marble);
        crate::turned::face(stone, &edge(c, d), -out, shade(marble, 0.75));
        // Between two rays the shell goes in.
        let middle = {
            let (p, q) = (rim(ray, inner * 0.97), rim(ray + 1, inner * 0.97));
            (f32::midpoint(p.0, q.0), f32::midpoint(p.1, q.1))
        };
        let foot = frame.at(from.0, from.1, 0.06);
        let deep = frame.at(middle.0, middle.1, 0.0);
        for (side, tone) in [(c, 1.0), (d, 0.82)] {
            let ear = [foot, frame.at(side.0, side.1, 0.07), deep];
            crate::turned::face(stone, &ear, frame.z, shade(marble, tone));
        }
        let back = [
            frame.at(from.0, from.1, z.0),
            frame.at(c.0, c.1, z.0),
            frame.at(d.0, d.1, z.0),
        ];
        crate::turned::face(stone, &back, -frame.z, shade(marble, 0.9));
    }
}
