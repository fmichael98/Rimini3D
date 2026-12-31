//! The wall at the back, as somebody saw it: doors for the scenery, rows of
//! small windows (some only of plaster), half-round ones in two rings of
//! brick, courses, downpipes.

use rimini_domain::playhouse::rear::{Behind, Pane};

use super::flank::{grated, half_round};
use super::front::glazed;
use super::{
    DOORS, Hole, IRON, Parts, Site, Span, archivolt, block, brick_tile, filled, lining, pierced,
    raised, wall,
};
use crate::mesh::{Surface, Tint, shade, tint};
use crate::monuments::Frame;
use crate::turned::bar;
use rimini_domain::city::Colour;

/// How deep in the wall a window is, a walled one, a door.
const DEEP: (f32, f32, f32) = (0.22, 0.05, 0.3);
/// The rosy plaster of the windows that are only a shape.
const ROSY: Colour = Colour([205, 138, 126]);
/// The two rings of a half-round window: how wide each is, how proud.
const RINGS: [(f32, f32); 2] = [(0.55, 0.02), (0.5, 0.07)];
/// A band: how high each of its two courses is, how far they are apart, how
/// far out they are.
const COURSES: (f32, f32, f32) = (0.08, 0.13, 0.07);

/// The pieces of the wall at the back that open it, each with its place.
fn openings(pieces: &[Behind]) -> Vec<(Hole, &Behind)> {
    let mut found = Vec::new();
    for piece in pieces {
        for (x, y) in piece.openings() {
            let (middle, wide) = (f32::midpoint(x.0, x.1), x.1 - x.0);
            let hole = if let Behind::Lunettes { sill, radius, .. } = piece {
                half_round(middle, *radius, *sill)
            } else {
                Hole::square(middle, wide, y)
            };
            found.push((hole, piece));
        }
    }
    found
}

/// Builds the wall at the back of the last body, `half` metres on each side
/// of its middle, and what is in it.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let measures = site.measures;
    let (Some(last), facade) = (measures.bodies.last(), &measures.facade) else {
        return;
    };
    let half = last.width * 0.5;
    let brick = site.upper_brick(measures.bodies.len() - 1);
    let foot = site.lowest([-half, half], [last.to, last.to]);
    let frame = raised(
        site.house.at(0.0, last.to),
        -site.house.along(),
        measures.floor,
    );
    let open = openings(&measures.rear);
    let holes: Vec<Hole> = open.iter().map(|(hole, _)| *hole).collect();
    let whole = ((-half, half), (foot, facade.upper.cornice));
    pierced(&mut parts.brick, &frame, (-1.0, 0.0), whole, &holes, brick);
    for (hole, piece) in &open {
        closed(site, &frame, hole, piece, brick, parts);
    }
    for piece in &measures.rear {
        match piece {
            Behind::Band(at) => band(&frame, (-half, half), *at, brick, parts),
            Behind::Pipe(at) => {
                let ends = [foot, facade.upper.cornice - 0.3].map(|y| frame.at(*at, y, -0.12));
                bar(&mut parts.iron, ends[0], ends[1], (0.06, 0.06), 6, IRON);
            }
            _ => {}
        }
    }
}

/// The half-round window of the gable, if somebody saw one.
pub(super) fn in_the_gable(site: &Site) -> Vec<Hole> {
    let gable = |piece: &Behind| match piece {
        Behind::Gable { sill, radius } => Some(half_round(0.0, *radius, *sill)),
        _ => None,
    };
    site.measures.rear.iter().filter_map(gable).collect()
}

/// What closes an opening, and what is round it.
fn closed(site: &Site, frame: &Frame, hole: &Hole, piece: &Behind, brick: Tint, parts: &mut Parts) {
    let jamb = shade(brick, 0.84);
    match piece {
        Behind::Door { .. } => {
            lining(&mut parts.brick, frame, hole, (0.0, DEEP.2), jamb);
            let leaf = (Surface::Wood.tile_metres(), DOORS);
            filled(&mut parts.wood, frame, hole, DEEP.2, leaf);
            let middle = f32::midpoint(hole.x.0, hole.x.1);
            let joint = (middle - 0.02, middle + 0.02);
            let dark = shade(DOORS, 0.4);
            wall(&mut parts.wood, frame, joint, hole.y, DEEP.2 - 0.01, dark);
            let sill = [hole.x, (hole.y.0 - 0.14, hole.y.0), (-0.03, DEEP.2)];
            block(&mut parts.stone, frame, sill, 1.0, shade(site.stone, 0.95));
        }
        Behind::Lunettes { .. } => {
            lining(&mut parts.brick, frame, hole, (0.0, DEEP.0), jamb);
            glazed(parts, frame, hole, DEEP.0, (1, 1));
            let mut within = hole.radius();
            for (wide, proud) in RINGS {
                let ring = half_round(f32::midpoint(hole.x.0, hole.x.1), within, hole.y.0);
                let tone = shade(brick, 1.05);
                archivolt(&mut parts.brick, frame, &ring, (wide, proud), 0.0, tone);
                within += wide;
            }
        }
        Behind::Windows {
            pane: Pane::Walled, ..
        } => {
            lining(&mut parts.brick, frame, hole, (0.0, DEEP.1), jamb);
            let rosy = (Surface::Plaster.tile_metres(), tint(ROSY));
            filled(&mut parts.plaster, frame, hole, DEEP.1, rosy);
        }
        Behind::Windows { pane, .. } => {
            lining(&mut parts.brick, frame, hole, (0.0, DEEP.0), jamb);
            glazed(parts, frame, hole, DEEP.0, (2, 2));
            if *pane == Pane::Grated {
                grated(frame, hole, 0.06, parts);
            }
        }
        Behind::Gable { .. } | Behind::Band(_) | Behind::Pipe(_) => {}
    }
}

/// Two courses of brick, one over the other.
fn band(frame: &Frame, x: Span, at: f32, brick: Tint, parts: &mut Parts) {
    let (high, apart, out) = COURSES;
    for (low, reach) in [(at - apart, out), (at + apart - high, out * 1.4)] {
        let course = [x, (low, low + high), (-reach, 0.0)];
        let dark = shade(brick, 0.7);
        block(&mut parts.brick, frame, course, brick_tile(), dark);
    }
}
