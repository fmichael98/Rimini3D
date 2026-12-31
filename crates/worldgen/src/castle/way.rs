//! The ways through a castle: the holes they make in the walls, their sides
//! and their vault, and the pale stones around the gate.

use glam::Vec3;
use rimini_domain::castle::{Castle, Head, Passage, Side, Span, Work};
use rimini_domain::math::to_world;
use rimini_domain::rng::DetRng;

use super::openings::{STONE, outline};
use super::{Site, before, colours, laid_quad, level};
use crate::mesh::{Chunk, Surface, Tint, shade};
use crate::monuments::facing;

/// How far the stones around a gate come out of the bricks.
const PROUD: f32 = 0.03;
/// How wide the ring of wedges around the arch is, and how many there are.
const RING: (f32, usize) = (0.46, 13);
/// The height of a course of the stones beside it.
const COURSE: f32 = 0.235;
/// How far the stones reach from the edge of the way: at its foot, by
/// turns; then, over the springing, from the middle, as high as they go
/// over the crown and as wide as they are there.
const JAMB: Span = (0.86, 1.02);
const OVER: Span = (1.15, 0.42);

/// The hole a passage makes in a side of a work, if one goes through it.
pub(super) fn hole(castle: &Castle, work: &Work, side: &Side) -> Option<Vec<(f32, f32)>> {
    let (passage, across) = castle.passage_in(work, side)?;
    let foot = work.measures().foot;
    Some(outline(
        across,
        (foot, passage.arch.1),
        passage.arch.0,
        passage.head,
    ))
}

/// The sides and the vault of every way, work by work, and its frame.
pub(super) fn ways(site: &Site, chunk: &mut Chunk) {
    for passage in site.castle.passages() {
        for work in site.castle.works() {
            let through: Vec<(Side, Span)> = work
                .sides()
                .filter_map(|side| passage.through(&side).map(|across| (side, across)))
                .collect();
            let [one, two] = through[..] else { continue };
            let colour = shade(colours(work).0, 0.8);
            tunnel(
                site,
                passage,
                (one, two),
                work.measures().foot,
                colour,
                chunk,
            );
            let nearer = |(side, _): &(Side, Span)| (side.from - passage.from).dot(passage.along());
            let entrance = if nearer(&one) <= nearer(&two) {
                one
            } else {
                two
            };
            if passage.framed {
                frame(site, passage, entrance, chunk);
            }
        }
    }
}

/// From the hole in one side to the hole in the other.
fn tunnel(
    site: &Site,
    passage: &Passage,
    (one, two): ((Side, Span), (Side, Span)),
    foot: f32,
    colour: Tint,
    chunk: &mut Chunk,
) {
    // The same outline in both, across from 0 to 1: seen from outside the
    // two run one against the other.
    let around = |(side, x): (Side, Span), turned: bool| -> Vec<Vec3> {
        let half = (one.1.1 - one.1.0) * 0.5;
        let unit = outline(
            (-half, half),
            (foot, passage.arch.1),
            passage.arch.0,
            passage.head,
        );
        unit.into_iter()
            .map(|(at, up)| {
                let share = at / (half * 2.0) + 0.5;
                let share = if turned { 1.0 - share } else { share };
                before(&side, (x.0 + (x.1 - x.0) * share, up), 0.0)
            })
            .collect()
    };
    let (near, far) = (around(one, false), around(two, true));
    let middle =
        (near.iter().sum::<Vec3>() + far.iter().sum::<Vec3>()) / (near.len() + far.len()) as f32;
    let mesh = chunk.surface(super::BRICK);
    // The first of its edges is the ground.
    for index in 1..near.len() {
        let next = (index + 1) % near.len();
        let corners = [near[index], near[next], far[next], far[index]];
        let from = (corners[0] + corners[1] + corners[2] + corners[3]) * 0.25;
        laid_quad(mesh, site.seed, corners, middle - from, colour);
    }
}

/// The pale stones around the gate: a ring of wedges on the arch, courses
/// of blocks beside it that end in steps, higher ones over its crown.
fn frame(site: &Site, passage: &Passage, (side, x): (Side, Span), chunk: &mut Chunk) {
    let mut rng = DetRng::new(site.seed ^ 0x6A7E);
    let half = (x.1 - x.0) * 0.5;
    let middle = f32::midpoint(x.0, x.1);
    let (springing, crown) = passage.arch;
    let toward = level(side.out);
    let mesh = chunk.surface(Surface::Marble);
    let tile = Surface::Marble.tile_metres();
    let mut stone = |corners: [(f32, f32); 4], proud: f32, tone: f32| {
        let [a, b, c, d] = corners.map(|at| before(&side, at, proud));
        let along = level(side.along);
        for corner in [[a, b, c], [a, c, d]] {
            facing(mesh, corner, toward, along, tile, shade(STONE, tone));
        }
        // Its edges, down to the bricks.
        let ring = [a, b, c, d];
        let centre = (a + b + c + d) * 0.25;
        for index in 0..4 {
            let (here, next) = (ring[index], ring[(index + 1) % 4]);
            let (deep, out) = (toward * (proud + 0.01), (here + next) * 0.5 - centre);
            for corner in [[here, next, next - deep], [here, next - deep, here - deep]] {
                facing(mesh, corner, out, along, tile, shade(STONE, tone * 0.8));
            }
        }
    };
    let arc = outline((-half, half), (springing, crown), springing, Head::Pointed);
    // Without the line it stands on.
    let arc = &arc[2..];
    let along_arc = |share: f32| -> (f32, f32) {
        let place = share * (arc.len() - 1) as f32;
        let index = (place.floor() as usize).min(arc.len() - 2);
        let (a, b, part) = (arc[index], arc[index + 1], place - index as f32);
        (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part)
    };
    let outwards = |at: (f32, f32)| {
        let way = glam::Vec2::new(at.0, (at.1 - springing).max(0.0) + 0.02).normalize_or_zero();
        (at.0 + way.x * RING.0, at.1 + way.y * RING.0)
    };
    for wedge in 0..RING.1 {
        let (a, b) = (
            along_arc(wedge as f32 / RING.1 as f32),
            along_arc((wedge + 1) as f32 / RING.1 as f32),
        );
        let corners = [a, outwards(a), outwards(b), b].map(|at| (middle + at.0, at.1));
        stone(corners, PROUD + 0.012, rng.range(0.86, 1.04));
    }
    // The blocks: from the edge of the way, or from the ring, to their end.
    let foot = site.castle.ground() - 0.15;
    let top = crown + OVER.0;
    let courses = ((top - foot) / COURSE).round().max(1.0) as usize;
    for course in 0..courses {
        let y = (
            foot + (top - foot) * course as f32 / courses as f32,
            foot + (top - foot) * (course + 1) as f32 / courses as f32,
        );
        let up = f32::midpoint(y.0, y.1);
        let inner = if up <= springing {
            half
        } else if up < crown {
            // Behind the ring: it hides where they begin.
            let near = arc.iter().filter(|at| at.1 >= y.1).map(|at| at.0.abs());
            near.fold(0.0, f32::max) + RING.0 * 0.4
        } else {
            0.0
        };
        let turn = if course % 2 == 0 { 0.0 } else { 0.09 };
        let outer = if up <= springing + 0.35 {
            half + JAMB.0 + (JAMB.1 - JAMB.0) * rng.unit()
        } else {
            let share = (up - springing - 0.35) / (top - springing - 0.35);
            (half + JAMB.0) * (1.0 - share) + OVER.1 * share + turn
        };
        if outer <= inner + 0.05 {
            continue;
        }
        for hand in [-1.0, 1.0] {
            let cut = inner + (outer - inner) * rng.range(0.4, 0.65);
            for (from, to) in [(inner, cut), (cut, outer)] {
                let (a, b) = (middle + hand * from, middle + hand * to);
                let corners = [
                    (a.min(b), y.0),
                    (a.max(b), y.0),
                    (a.max(b), y.1),
                    (a.min(b), y.1),
                ];
                stone(corners, PROUD, rng.range(0.84, 1.05));
            }
        }
    }
    // The threshold, worn down to the ground: nobody's foot is under it.
    let base = to_world(side.from + side.along * middle - side.out * 0.15, foot);
    let size = Vec3::new(half * 2.0, 0.12, 0.5);
    mesh.block(base, level(side.along), size, tile, shade(STONE, 0.8));
}
