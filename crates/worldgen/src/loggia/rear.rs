//! The rear on the lane: one large arch between two pilasters under a
//! gable, and the cornice that comes round from the sides.

use glam::Vec3;
use rimini_domain::loggia::{PILASTER, REAR_PILASTER};

use super::roof::{line, slope};
use super::{IRON, Parts, Site, mirrored, moulded, plinth};
use crate::arcade::moulding::{BAND, Bed, CAPITAL, CORNICE, scaled};
use crate::monuments::Frame;
use crate::playhouse::{Hole, Span, archivolt, block, brick_tile, lining, pierced, sheet};

/// How far a pilaster starts from the edge of the arch.
const BESIDE: f32 = rimini_domain::loggia::REAR_ORDER;
/// The ring of bricks round the arch.
const RING: Span = (0.35, 0.05);
/// How thick the cornice of the gable is.
const RAKING: f32 = 0.26;

/// Builds the rear.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let hall = &site.measures.hall;
    let frame = Frame::new(site.hall.at(0.0, site.measures.length), -site.hall.across());
    let (arch, thick) = site.measures.rear;
    let heights = &site.measures.heights;
    let brick = site.brick;
    let y = (site.low, heights.eaves.1);
    let hole = Hole::arched(0.0, arch.radius, y.0, arch.springing);
    let mesh = &mut parts.brick;
    let outside = ((-hall.half, hall.half), y);
    pierced(mesh, &frame, (-1.0, 0.0), outside, &[hole], brick);
    let inside = ((-site.inside(), site.inside()), y);
    pierced(mesh, &frame, (1.0, thick), inside, &[hole], brick);
    lining(mesh, &frame, &hole, (0.0, thick), brick);
    archivolt(mesh, &frame, &hole, RING, 0.0, brick);
    let order = (arch.radius + BESIDE, hall.half + PILASTER);
    for x in [order, (-order.1, -order.0)] {
        let shaft = [x, (y.0, heights.eaves.0), (-REAR_PILASTER, 0.0)];
        block(mesh, &frame, shaft, brick_tile(), brick);
    }
    let tie = arch.springing + 0.75;
    let bar = [(-order.0, order.0), (tie, tie + 0.04), (-0.05, -0.01)];
    block(&mut parts.iron, &frame, bar, 1.2, IRON);
    mouldings(site, &frame, order, parts);
    gable(site, &frame, parts);
    panel(site, &frame, parts);
}

fn mouldings(site: &Site, frame: &Frame, order: Span, parts: &mut Parts) {
    let (arch, thick) = site.measures.rear;
    let heights = &site.measures.heights;
    let level = Bed::level(frame, 0.0);
    let out = -REAR_PILASTER;
    let (foot, head) = heights.capital;
    let shaft = [
        (order.0, 0.0),
        (order.0, out),
        (order.1, out),
        (order.1, 0.0),
    ];
    let capital = scaled(&CAPITAL, 0.15, (foot, head - foot));
    let necking = scaled(&BAND, 0.045, (foot - 0.33, 0.07));
    let mesh = &mut parts.brick;
    for path in [shaft.to_vec(), mirrored(&shaft)] {
        for profile in [&capital[..], &necking[..]] {
            moulded(mesh, &level, &path, profile, false, site.brick);
        }
    }
    let top = heights.impost;
    let impost = scaled(&CAPITAL, 0.13, (top - 0.63, 0.63));
    let jamb = [(arch.radius, thick), (arch.radius, 0.0), (order.0, 0.0)];
    let mut pier = jamb.to_vec();
    pier.extend(&shaft[1..]);
    for (path, profile) in [(jamb.to_vec(), &impost[..]), (pier, &plinth(site.low)[..])] {
        for path in [path.clone(), mirrored(&path)] {
            moulded(mesh, &level, &path, profile, false, site.brick);
        }
    }
    let across = [(-order.0, 0.0), (order.0, 0.0)];
    for fillet in [head - 0.07, head + 0.12] {
        let fillet = scaled(&BAND, 0.045, (fillet, 0.055));
        moulded(mesh, &level, &across, &fillet, false, site.brick);
    }
    cornice(site, order.0, parts);
}

/// The cornice along one side, across the rear and back along the other.
fn cornice(site: &Site, order: f32, parts: &mut Parts) {
    let (low, top) = site.measures.heights.eaves;
    let half = site.measures.hall.half + PILASTER;
    let length = site.measures.length;
    let start = |x: f32| site.hall.behind_the_front(x) - 0.02;
    let out = length + REAR_PILASTER;
    let path = [
        (half, start(half)),
        (half, out),
        (order, out),
        (order, length),
        (-order, length),
        (-order, out),
        (-half, out),
        (-half, start(-half)),
    ];
    let profile = scaled(&CORNICE, 0.34, (low, top - low));
    let level = Bed::level(&site.room, 0.0);
    moulded(&mut parts.brick, &level, &path, &profile, false, site.brick);
    // Its top, where the roof does not reach.
    for side in [-1.0, 1.0] {
        let lid = [
            (order * side, length - 0.05),
            (half * side, length - 0.05),
            (half * side, out),
            (order * side, out),
        ];
        let lid = lid.map(|(x, s)| site.room.at(x, top, s));
        Frame::panel(&mut parts.brick, lid, Vec3::Y, site.room.x, site.brick);
    }
}

fn gable(site: &Site, frame: &Frame, parts: &mut Parts) {
    let thick = site.measures.rear.1;
    let foot = site.measures.heights.eaves.1;
    // The foot of the raking cornice, so far under the tiles.
    let under = RAKING * slope(site).hypot(1.0);
    let reach = site.measures.hall.half + 0.4;
    let path = [
        (reach, line(site, reach) - under),
        (0.0, line(site, 0.0) - under),
        (-reach, line(site, reach) - under),
    ];
    let half = site.measures.hall.half;
    let side = (line(site, half) - under).max(foot);
    let face = [
        (-half, foot),
        (half, foot),
        (half, side),
        (0.0, path[1].1),
        (-half, side),
    ];
    for (side, z) in [(-1.0, 0.0), (1.0, thick)] {
        let corners = face.map(|(x, y)| frame.at(x, y, z));
        let look = (frame.z * side, frame.x * -side);
        sheet(&mut parts.brick, &corners, look, brick_tile(), site.brick);
    }
    let profile = [
        (0.0, -thick),
        (0.0, 0.1),
        (0.07, 0.14),
        (0.11, 0.3),
        (0.19, 0.36),
        (RAKING, 0.38),
        (RAKING, -0.2),
    ];
    let bed = Bed::upright(frame, 0.0);
    moulded(&mut parts.brick, &bed, &path, &profile, false, site.brick);
}

/// What is over the arch on the inside: a frame of pale plaster round a dark
/// picture. That there is one was seen; what it shows is not here.
fn panel(site: &Site, frame: &Frame, parts: &mut Parts) {
    /// Half its width, and from where to where over the crown of the arch.
    const FRAME: (f32, Span) = (2.05, (-0.75, 1.55));
    const EDGE: f32 = 0.2;
    let (arch, thick) = site.measures.rear;
    let (half, (low, high)) = FRAME;
    let y = (arch.crown() + low, arch.crown() + high);
    let ring = Hole::arched(0.0, arch.radius + 0.12, y.0 - 1.0, arch.springing);
    let plaster = [0.6, 0.53, 0.42, 1.0];
    let dark = [0.05, 0.035, 0.028, 1.0];
    let within = ((EDGE - half, half - EDGE), (y.0 + EDGE, y.1 - EDGE));
    for (out, area, colour) in [(0.02, ((-half, half), y), plaster), (0.035, within, dark)] {
        let face = (1.0, thick + out);
        pierced(&mut parts.plaster, frame, face, area, &[ring], colour);
    }
}
