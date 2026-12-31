//! How one walks into a market hall ([`Loggia`]): from the square through
//! any arch of its front, between its counters, out through any arch of its
//! sides or of its rear. Its floor lies on the ground as it goes.
//!
//! What stands there is what the hall says stands there
//! ([`Loggia::stands`]): the world draws the same plans.

use glam::Vec2;

use super::{Access, Gap, Obstacle, Reach, Solid};
use crate::loggia::{Arch, Loggia, Standing};
use crate::matter::Matter;
use crate::shape::Polygon;

/// The way into a hall whose walls, made of `wall`, stop up to `top`.
///
/// `ground` is how high the ground is at a point, above the level the hall
/// stands at: what is low is as high over its own ground.
pub fn access(hall: &Loggia, top: f32, wall: Matter, ground: &dyn Fn(Vec2) -> f32) -> Access {
    let outline = hall.outline();
    let gaps = (0..outline.len()).map(|at| Gap {
        a: outline[at],
        b: outline[(at + 1) % outline.len()],
        head: None,
    });
    let solids = hall.stands().into_iter().map(|(what, plan, high)| {
        let matter = match what {
            Standing::Pier => wall,
            Standing::Counter | Standing::Bowl | Standing::Post => Matter::Stone,
        };
        let high = high.map_or(top, |high| ground(plan.interior_point()) + high);
        Solid::new(plan, Reach::from_the_ground(high), matter)
    });
    Access {
        gaps: gaps.collect(),
        solids: solids.collect(),
        walls: lintels(hall, top, wall),
        grounds: Polygon::plan(outline.iter().copied()).into_iter().collect(),
        ..Access::default()
    }
}

/// What is over every arch, from where it starts to turn.
fn lintels(hall: &Loggia, top: f32, wall: Matter) -> Vec<Obstacle> {
    let measures = hall.measures();
    let (front, room) = (&measures.front, &measures.hall);
    let mut over: Vec<(Vec2, Vec2, Arch)> = Vec::new();
    let deep = front.thick * 0.5;
    let (axis, side) = front.side;
    for (middle, arch) in [(-axis, side), (0.0, front.middle), (axis, side)] {
        let at = |x: f32| hall.on_the_front(middle + x, deep);
        over.push((at(-arch.radius), at(arch.radius), arch));
    }
    let across = room.half - room.wall * 0.5;
    for (from, to) in hall.openings() {
        for x in [-across, across] {
            over.push((hall.at(x, from), hall.at(x, to), hall.arch()));
        }
    }
    let (arch, thick) = measures.rear;
    let s = measures.length - thick * 0.5;
    over.push((hall.at(-arch.radius, s), hall.at(arch.radius, s), arch));
    over.into_iter()
        .filter_map(|(a, b, arch)| {
            let reach = Reach::between(arch.springing, top)?;
            Some(Obstacle::wall(a, b, top, wall).reaching(reach))
        })
        .collect()
}
