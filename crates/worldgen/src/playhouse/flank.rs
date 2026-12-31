//! The two flanks: on each storey a row of blind arches, each with a
//! lunette of plaster sunk into it and a window or a door under it, a
//! course where the arches spring, and the downpipes between one bay and
//! the next. The first arch on the ground is open: the end of the portico.

use rimini_domain::floor::theatre::{LEAF, RECESS, door_of};
use rimini_domain::playhouse::{Above, Arches, Bay, Ground};

use super::front::glazed;
use super::{
    DOORS, Hole, IRON, LUNETTE, Parts, Site, Span, archivolt, block, brick_tile, filled, floor,
    lining, pierced, raised, wall,
};
use crate::mesh::{Surface, Tint, shade, tint};
use crate::monuments::Frame;
use crate::turned::bar;

/// How deep a blind arch is sunk into its wall (as deep as one steps into
/// it), and its lunette into that.
const SUNK: (f32, f32) = (RECESS, 0.22);
/// How large a lunette is against its arch.
const LIGHT: f32 = 0.66;
/// The frame of a window: how wide, how proud, and how far in the window is.
const FRAME: (f32, f32, f32) = (0.22, 0.07, 0.2);
/// The band around the arches: how wide, how proud.
const RING: (f32, f32) = (0.4, 0.05);
/// The course the arches spring from: how high, how proud.
const IMPOST: (f32, f32) = (0.22, 0.09);
/// The windows of a flank: how wide and from where to where, on the ground
/// above the floor, over the string course above its sill.
const TALL: (f32, Span) = (1.05, (1.2, 4.0));
const SMALL: (f32, Span) = (1.3, (2.55, 3.8));
const HIGH: (f32, Span) = (1.05, (0.12, 2.6));

/// One of the flanks of one of the bodies: its wall, seen from outside.
pub(super) struct Flank {
    /// Along the wall, up from the floor, into the building.
    pub(super) frame: Frame,
    /// Which way depths run along the wall for who looks at it: to the
    /// right on the right of the building, to the left on the other side.
    way: f32,
}

impl Flank {
    /// The place along the wall of a depth of the building.
    fn at(&self, depth: f32) -> f32 {
        depth * self.way
    }

    /// The place along the wall of a stretch of depths.
    pub(super) fn stretch(&self, (from, to): Span) -> Span {
        let (a, b) = (self.at(from), self.at(to));
        (a.min(b), a.max(b))
    }
}

impl Site<'_> {
    /// The flank of the first body on one side: -1 for the left of who
    /// looks at the front, 1 for the right.
    pub(super) fn flank(&self, side: f32) -> Flank {
        self.flank_of(side, self.half())
    }

    fn flank_of(&self, side: f32, half: f32) -> Flank {
        let into = -self.measures.towards;
        Flank {
            frame: raised(
                self.house.at(side * half, 0.0),
                into * side,
                self.measures.floor,
            ),
            way: side,
        }
    }
}

/// Builds both flanks, body by body.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let measures = site.measures;
    for (side, bays) in [(-1.0, &measures.flanks.left), (1.0, &measures.flanks.right)] {
        for (index, body) in measures.bodies.iter().enumerate() {
            let flank = site.flank_of(side, body.width * 0.5);
            // In front of the wall of the arches there are only columns.
            let from = site.house.start_of(index).max(if index == 0 {
                measures.facade.wall
            } else {
                0.0
            });
            let here: Vec<&Bay> = bays
                .iter()
                .filter(|bay| bay.at > from && bay.at < body.to)
                .collect();
            let along = (from, body.to);
            on_the_ground(site, &flank, along, &here, parts);
            above(site, &flank, along, (&here, site.upper_brick(index)), parts);
            pipes(site, &flank, &here, parts);
        }
    }
}

/// The storey on the ground.
fn on_the_ground(site: &Site, flank: &Flank, along: Span, bays: &[&Bay], parts: &mut Parts) {
    let (measures, frame) = (site.measures, &flank.frame);
    let (radius, impost) = (measures.flanks.width * 0.5, measures.flanks.impost);
    // Into the ground: on a square that slopes it is lower at one end.
    let side = if flank.way < 0.0 { -1.0 } else { 1.0 };
    let x = side * site.half();
    let foot = site.lowest([x, x], [along.0, along.1]);
    let holes: Vec<Hole> = bays
        .iter()
        .map(|bay| {
            // One steps through the open arch: its threshold is the floor.
            let sill = if bay.ground == Ground::Open {
                0.0
            } else {
                foot
            };
            Hole::arched(flank.at(bay.at), radius, sill, impost)
        })
        .collect();
    let whole = (flank.stretch(along), (foot, measures.facade.lower.cornice));
    pierced(
        &mut parts.brick,
        frame,
        (-1.0, 0.0),
        whole,
        &holes,
        site.brick,
    );
    course(flank, along, &holes, impost, site.brick, parts);
    for (bay, hole) in bays.iter().zip(&holes) {
        archivolt(
            &mut parts.brick,
            frame,
            hole,
            RING,
            0.0,
            shade(site.brick, 1.06),
        );
        if bay.ground == Ground::Open {
            open_end(site, hole, frame, parts);
            continue;
        }
        let axis = flank.at(bay.at);
        let tall = Hole::square(axis, TALL.0, TALL.1);
        let small = Hole::square(axis, SMALL.0, SMALL.1);
        let windows = match bay.ground {
            Ground::Open | Ground::Blank | Ground::Door => vec![],
            Ground::Window => vec![tall],
            Ground::Small | Ground::DoorAndSmall => vec![small],
        };
        let doors: Vec<Hole> = door_of(bay.ground)
            .map(|(wide, high)| Hole::square(axis, wide, (foot, high)))
            .into_iter()
            .collect();
        let filling = Filling {
            hole,
            impost,
            windows: &windows,
            doors: &doors,
            walled: false,
            brick: site.brick,
        };
        recess(site, frame, &filling, parts);
        for window in &windows {
            grating(frame, window, parts);
        }
    }
}

/// The storey above the string course.
fn above(
    site: &Site,
    flank: &Flank,
    along: Span,
    (bays, brick): (&[&Bay], Tint),
    parts: &mut Parts,
) {
    let (measures, frame) = (site.measures, &flank.frame);
    let flanks = &measures.flanks;
    let (radius, impost, sill) = (flanks.width * 0.5, flanks.upper_impost, flanks.sill);
    let holes: Vec<Hole> = bays
        .iter()
        .map(|bay| Hole::arched(flank.at(bay.at), radius, sill, impost))
        .collect();
    let y = (measures.facade.lower.top, measures.facade.upper.cornice);
    let whole = (flank.stretch(along), y);
    pierced(&mut parts.brick, frame, (-1.0, 0.0), whole, &holes, brick);
    course(flank, along, &holes, impost, brick, parts);
    ledge(frame, flank.stretch(along), sill, brick, parts);
    for (bay, hole) in bays.iter().zip(&holes) {
        archivolt(&mut parts.brick, frame, hole, RING, 0.0, shade(brick, 1.06));
        let (low, high) = HIGH.1;
        let window = Hole::square(flank.at(bay.at), HIGH.0, (sill + low, sill + high));
        let windows = if bay.above == Above::Blank {
            vec![]
        } else {
            vec![window]
        };
        let filling = Filling {
            hole,
            impost,
            windows: &windows,
            doors: &[],
            walled: bay.above == Above::Walled,
            brick,
        };
        recess(site, frame, &filling, parts);
        // The string course goes on into the arch: its wall stands on it.
        let bed = (hole.x, (0.0, SUNK.0));
        let look = (true, brick_tile());
        floor(&mut parts.brick, frame, bed, sill, look, shade(brick, 0.86));
    }
}

/// What is in a blind arch.
struct Filling<'a> {
    hole: &'a Hole,
    impost: f32,
    windows: &'a [Hole],
    doors: &'a [Hole],
    /// Whether the frames of the windows have only wall in them.
    walled: bool,
    brick: Tint,
}

/// The wall at the back of a blind arch, with its lunette, its windows and
/// its doors.
fn recess(site: &Site, frame: &Frame, filling: &Filling, parts: &mut Parts) {
    let (hole, brick) = (filling.hole, filling.brick);
    let (deep, deeper) = (SUNK.0, SUNK.0 + SUNK.1);
    lining(
        &mut parts.brick,
        frame,
        hole,
        (0.0, deep),
        shade(brick, 0.92),
    );
    let axis = f32::midpoint(hole.x.0, hole.x.1);
    let light = Hole::arched(axis, hole.radius() * LIGHT, filling.impost, filling.impost);
    let mut open = vec![light];
    open.extend(filling.windows.iter().chain(filling.doors));
    // Behind the head of the arch the wall goes on: a square of it is enough.
    let whole = (hole.x, hole.y);
    pierced(&mut parts.brick, frame, (-1.0, deep), whole, &open, brick);
    lining(
        &mut parts.brick,
        frame,
        &light,
        (deep, deeper),
        shade(brick, 0.86),
    );
    let rosy = (Surface::Plaster.tile_metres(), tint(LUNETTE));
    filled(&mut parts.plaster, frame, &light, deeper, rosy);
    let band = [
        hole.x,
        (filling.impost - IMPOST.0, filling.impost),
        (deep - 0.06, deep),
    ];
    block(
        &mut parts.brick,
        frame,
        band,
        brick_tile(),
        shade(brick, 0.84),
    );
    for window in filling.windows {
        lining(
            &mut parts.brick,
            frame,
            window,
            (deep, deep + FRAME.2),
            shade(brick, 0.86),
        );
        framed(frame, window, deep, brick, parts);
        if filling.walled {
            filled(&mut parts.plaster, frame, window, deep + FRAME.2, rosy);
        } else {
            glazed(parts, frame, window, deep + FRAME.2, (2, 4));
        }
        let sill = [
            (window.x.0 - FRAME.0, window.x.1 + FRAME.0),
            (window.y.0 - 0.14, window.y.0),
            (deep - FRAME.1 - 0.05, deep + FRAME.2),
        ];
        block(&mut parts.stone, frame, sill, 1.0, shade(site.stone, 0.95));
    }
    for door in filling.doors {
        let leaf = (Surface::Wood.tile_metres(), DOORS);
        lining(
            &mut parts.brick,
            frame,
            door,
            (deep, deep + LEAF),
            shade(brick, 0.8),
        );
        filled(&mut parts.wood, frame, door, deep + LEAF, leaf);
        // Where its two leaves meet.
        let middle = f32::midpoint(door.x.0, door.x.1);
        let joint = (middle - 0.02, middle + 0.02);
        wall(
            &mut parts.wood,
            frame,
            joint,
            door.y,
            deep + LEAF - 0.01,
            shade(DOORS, 0.4),
        );
    }
}

/// The frame of moulded brick round a window, on the wall at depth `z`.
fn framed(frame: &Frame, window: &Hole, z: f32, brick: Tint, parts: &mut Parts) {
    let (wide, proud) = (FRAME.0, FRAME.1);
    let (x, y) = (window.x, window.y);
    let pieces = [
        [(x.0 - wide, x.0), (y.0, y.1 + wide), (z - proud, z)],
        [(x.1, x.1 + wide), (y.0, y.1 + wide), (z - proud, z)],
        [x, (y.1, y.1 + wide), (z - proud, z)],
        // A lip that goes over the head of it.
        [
            (x.0 - wide - 0.04, x.1 + wide + 0.04),
            (y.1 + wide, y.1 + wide + 0.07),
            (z - proud - 0.05, z),
        ],
    ];
    for piece in pieces {
        block(
            &mut parts.brick,
            frame,
            piece,
            brick_tile(),
            shade(brick, 1.04),
        );
    }
}

/// The grating in front of a window on the ground: bars that cross aslant.
fn grating(frame: &Frame, window: &Hole, parts: &mut Parts) {
    grated(frame, window, SUNK.0 + FRAME.2 * 0.4, parts);
}

/// The same at a depth in the wall.
pub(super) fn grated(frame: &Frame, window: &Hole, z: f32, parts: &mut Parts) {
    let (x, y) = (window.x, window.y);
    let (wide, high) = (x.1 - x.0, y.1 - y.0);
    let pitch = 0.3;
    let count = ((wide + high) / pitch).floor() as usize;
    for step in 1..=count {
        // Each bar goes up at 45 degrees from the left or the bottom side,
        // and another one mirrors it.
        let along = step as f32 * pitch;
        let low = (along.min(wide), (along - wide).max(0.0));
        let up = ((along - high).max(0.0), along.min(high));
        for mirrored in [false, true] {
            let at = |(across, rise): (f32, f32)| {
                let across = if mirrored { wide - across } else { across };
                frame.at(x.0 + across, y.0 + rise, z)
            };
            bar(&mut parts.iron, at(low), at(up), (0.012, 0.012), 3, IRON);
        }
    }
}

/// The course along the piers where the arches spring.
fn course(flank: &Flank, along: Span, holes: &[Hole], impost: f32, brick: Tint, parts: &mut Parts) {
    let whole = flank.stretch(along);
    let mut edges: Vec<f32> = holes.iter().flat_map(|hole| [hole.x.0, hole.x.1]).collect();
    edges.extend([whole.0, whole.1]);
    edges.sort_by(f32::total_cmp);
    for pier in edges.chunks(2) {
        if let [from, to] = *pier {
            let piece = [(from, to), (impost - IMPOST.0, impost), (-IMPOST.1, 0.0)];
            block(
                &mut parts.brick,
                &flank.frame,
                piece,
                brick_tile(),
                shade(brick, 0.84),
            );
        }
    }
}

/// The string course the upper windows stand on.
fn ledge(frame: &Frame, x: Span, sill: f32, brick: Tint, parts: &mut Parts) {
    let piece = [x, (sill - 0.12, sill), (-0.05, 0.0)];
    let colour = shade(brick, 0.86);
    block(&mut parts.brick, frame, piece, brick_tile(), colour);
}

/// The courses of both storeys where they turn the corner onto a wall with
/// no arches.
pub(super) fn courses(site: &Site, frame: &Frame, x: Span, upper: Tint, parts: &mut Parts) {
    let flanks = &site.measures.flanks;
    for (impost, brick) in [(flanks.impost, site.brick), (flanks.upper_impost, upper)] {
        let piece = [x, (impost - IMPOST.0, impost), (-IMPOST.1, 0.0)];
        let colour = shade(brick, 0.84);
        block(&mut parts.brick, frame, piece, brick_tile(), colour);
    }
    ledge(frame, x, flanks.sill, upper, parts);
}

/// The end of the portico: the wall is as thick as that of the front, and
/// one sees through it.
fn open_end(site: &Site, hole: &Hole, frame: &Frame, parts: &mut Parts) {
    let facade = &site.measures.facade;
    let thick = facade.thick;
    lining(
        &mut parts.brick,
        frame,
        hole,
        (0.0, thick),
        shade(site.brick, 0.84),
    );
    let (near, far) = (facade.wall + thick, facade.back);
    let inside = if hole.x.0 < 0.0 {
        (-far, -near)
    } else {
        (near, far)
    };
    let whole = (inside, (0.0, facade.lower.head));
    pierced(
        &mut parts.brick,
        frame,
        (1.0, thick),
        whole,
        std::slice::from_ref(hole),
        shade(site.brick, 0.95),
    );
    // Its threshold.
    let step = [hole.x, (-0.16, 0.0), (0.0, thick)];
    block(&mut parts.stone, frame, step, 1.0, shade(site.stone, 0.92));
}

/// The downpipes, one between each bay and the next, on both storeys.
fn pipes(site: &Site, flank: &Flank, bays: &[&Bay], parts: &mut Parts) {
    let facade = &site.measures.facade;
    let frame = &flank.frame;
    let stretches = [
        (
            -site.measures.floor - crate::DUG_IN,
            facade.lower.cornice + 0.1,
        ),
        (facade.lower.top, facade.upper.cornice - 0.3),
    ];
    for pair in bays.windows(2) {
        let at = flank.at(f32::midpoint(pair[0].at, pair[1].at));
        for (low, high) in stretches {
            let ends = (frame.at(at, low, -0.13), frame.at(at, high, -0.13));
            bar(&mut parts.iron, ends.0, ends.1, (0.06, 0.06), 6, IRON);
        }
    }
}

/// The glass of a window whose head is an arch like those of the front.
pub(super) fn half_round(axis: f32, radius: f32, springing: f32) -> Hole {
    let light = Arches {
        width: radius * 2.0,
        sill: springing,
        springing,
    };
    Hole::arched(axis, light.width * 0.5, light.sill, light.springing)
}
