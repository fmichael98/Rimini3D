//! The ground floor of a house on piers ([`Colonnade`]): the piers, the beam
//! on them, the ceiling, the walls inside with what somebody saw in them,
//! the railings. Its floors and its steps are drawn once the house stands
//! where it stands (`floors`), the walls above by [`super::seen`].
//!
//! Everything is where the domain says one walks or is stopped: the same
//! plans, the same heights.

use glam::{Vec2, Vec3};
use rimini_domain::colonnade::{Arm, Colonnade, PierShape, RAIL};
use rimini_domain::floor::PALE_STONE;
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;

use super::{Painter, Style, WallPlane, columns, seen};
use crate::DUG_IN;
use crate::mesh::{Surface, Tint, shade, tint};
use crate::plan;

/// The ceiling: whitewash, always in the shade.
const CEILING: Tint = [0.6, 0.59, 0.56, 1.0];
/// How far over the bottom of the beam the ceiling is, not to fight with
/// it; the walls at the back go up to it.
const LIFT: f32 = 0.02;
/// How much darker than the walls outside the walls inside are, where nobody
/// saw their colour.
const INSIDE: f32 = 0.92;
/// The metal of the railings.
const GREY: Tint = [0.33, 0.36, 0.37, 1.0];
/// A railing: how far apart its posts are, how thick posts, rails and wires.
const POSTS: (f32, f32, f32, f32) = (1.45, 0.05, 0.035, 0.012);
/// How far apart the wires of its net cross.
const NET: f32 = 0.16;
/// How far from the floor and from the top rail the net stops.
const HEM: f32 = 0.09;

/// The ground around the house, over the level it stands at.
type Land<'a> = dyn Fn(Vec2) -> f32 + 'a;

/// Builds the portico of a house, but for its floors.
pub(super) fn build(painter: &mut Painter, portico: &Colonnade, land: &Land) {
    let [stone, lintel, inside] = portico.colours().map(|colour| colour.map(tint));
    let work = Work {
        portico,
        land,
        stone: stone.unwrap_or(tint(PALE_STONE)),
        lintel: lintel.unwrap_or(painter.style.wall_tint),
        inside: Style {
            wall_tint: inside.unwrap_or(shade(painter.style.wall_tint, INSIDE)),
            ..painter.style.clone()
        },
    };
    for arm in portico.arms() {
        work.piers(painter, arm);
        work.beam(painter, arm);
        columns::arches(painter, portico, arm, work.lintel);
        work.ceiling(painter, arm);
        work.walls(painter, arm);
        for rail in portico.railings(arm) {
            work.railing(painter, arm, rail);
        }
    }
}

/// Where a portico goes on under the house next door there is no wall over
/// the piers: what shows there is the end of the beam, from both sides.
pub(super) fn beam_end(painter: &mut Painter, plane: &WallPlane, x: (f32, f32), y: (f32, f32)) {
    let (surface, tile) = (Surface::Plaster, Surface::Plaster.tile_metres());
    let colour = painter.style.wall_tint;
    let behind = plane.turned(x.0 + x.1);
    let mesh = painter.chunk.surface(surface);
    plane.rect(mesh, tile, x, y, 0.0, colour);
    behind.rect(mesh, tile, x, y, 0.0, colour);
}

/// A portico being built.
struct Work<'a> {
    portico: &'a Colonnade,
    land: &'a Land<'a>,
    stone: Tint,
    lintel: Tint,
    inside: Style,
}

/// A direction of the plan in the world.
fn upon(way: Vec2) -> Vec3 {
    Vec3::new(way.x, 0.0, -way.y)
}

/// The vertical plane through two points that faces `towards`, and how long
/// it is; whether it starts at the first of the two.
fn facing(a: Vec2, b: Vec2, towards: Vec2) -> (WallPlane, f32, bool) {
    let along = (b - a).normalize_or(Vec2::X);
    let length = a.distance(b);
    // A plane faces to the right of the way it runs.
    if Vec2::new(along.y, -along.x).dot(towards) >= 0.0 {
        (WallPlane::new(a, along, 0.0), length, true)
    } else {
        (WallPlane::new(b, -along, 0.0), length, false)
    }
}

impl Work<'_> {
    /// Under the lowest ground at some points.
    fn dug(&self, points: &[Vec2]) -> f32 {
        let ground = points.iter().map(|point| (self.land)(*point));
        ground.fold(f32::INFINITY, f32::min) - DUG_IN
    }

    /// Where what stands at a point of an arm starts: on its floor, or dug
    /// into the ground.
    fn foot(&self, arm: &Arm, points: &[Vec2]) -> f32 {
        arm.floor().unwrap_or_else(|| self.dug(points))
    }

    fn piers(&self, painter: &mut Painter, arm: &Arm) {
        let (near, far) = self.portico.pier_line();
        // Under arches a pier ends where they spring.
        let height = self.portico.springing().unwrap_or(self.portico.height());
        for middle in arm.piers() {
            let plan = self.portico.pier(arm, *middle);
            // Down through the floor: beside a stair, and in front of the
            // line of the walls, one sees it go on to the ground.
            let foot = self.foot(arm, &plan).min(self.dug(&plan));
            if self.portico.stands_on(arm, *middle) == PierShape::Round {
                let at = arm.at(*middle, f32::midpoint(near, far));
                let ground = arm.floor().unwrap_or_else(|| (self.land)(at));
                let wide = self.portico.pier_width();
                let rise = (foot, ground, height);
                columns::column(painter, at, arm.along(), rise, wide, self.stone);
                continue;
            }
            let stone = painter.chunk.made_of(Surface::Marble, Matter::Stone);
            let base = to_world(arm.at(*middle, f32::midpoint(near, far)), foot);
            let size = Vec3::new(self.portico.pier_width(), height - foot, far - near);
            stone.block(
                base,
                upon(arm.along()),
                size,
                Surface::Marble.tile_metres(),
                self.stone,
            );
        }
    }

    /// The beam from the first pier to the last; at a corner of the house it
    /// starts behind the face of the beam it meets.
    fn beam(&self, painter: &mut Painter, arm: &Arm) {
        let (height, top) = (self.portico.height(), self.portico.beam());
        if top - height < 0.01 {
            return;
        }
        let (near, far) = self.portico.pier_line();
        let (from, to) = arm.span();
        let from = if arm.is_joined() { near } else { from };
        let middle = arm.at(f32::midpoint(from, to), f32::midpoint(near, far));
        painter.chunk.surface(Surface::Plaster).slab(
            to_world(middle, height),
            upon(arm.along()),
            Vec3::new(to - from, top - height, far - near),
            Surface::Plaster.tile_metres(),
            self.lintel,
        );
    }

    /// The ceiling behind the beam, and the underside of the walls that
    /// stand out before it.
    fn ceiling(&self, painter: &mut Painter, arm: &Arm) {
        let (depth, (near, _)) = (self.portico.depth(), self.portico.pier_line());
        let colour = CEILING;
        let mesh = painter.chunk.surface(Surface::Plaster);
        let tile = Surface::Plaster.tile_metres();
        let mut lid = |plan: [Vec2; 4], height: f32| {
            let region = vec![plan.iter().map(Vec2::to_array).collect()];
            let (points, indices) = plan::triangles(&[region]);
            for corner in indices.as_chunks::<3>().0 {
                let corners = [0, 2, 1].map(|index| points.get(corner[index] as usize).copied());
                let [Some(a), Some(b), Some(c)] = corners else {
                    continue;
                };
                mesh.triangle(
                    [a, b, c].map(|point| to_world(point, height)),
                    [a, b, c].map(|point| point / tile),
                    colour,
                );
            }
        };
        // A finger over the underside of the beam: they are not to fight for
        // the same plane.
        lid(arm.ground(depth, near), self.portico.height() + LIFT);
        if near > 0.02 {
            let (from, to) = arm.span();
            let under = [
                arm.at(from, 0.0),
                arm.at(to, 0.0),
                arm.at(to, near),
                arm.at(from, near),
            ];
            lid(under, self.portico.beam());
        }
    }

    /// The wall at the back, with what somebody saw in it, and those across
    /// the ends nobody walks out of.
    fn walls(&self, painter: &mut Painter, arm: &Arm) {
        let (depth, height) = (self.portico.depth(), self.portico.height());
        let mut inner = Painter {
            style: &self.inside,
            chunk: &mut *painter.chunk,
            rng: painter.rng.clone(),
            plinth_top: None,
        };
        let (from, to) = arm.back_span();
        let (a, b) = (arm.at(from, depth), arm.at(to, depth));
        let (plane, length, forwards) = facing(a, b, -arm.inwards());
        let place = |at: f32| {
            if forwards { at - from } else { to - at }
        };
        let foot = self.foot(arm, &[a, a.midpoint(b), b]);
        let across = ((0.0, length), (foot, height + LIFT));
        seen::inner_wall(&mut inner, plane, across, arm.back(), &place);
        let ends = self.portico.closed_ends(arm);
        for (end, towards) in ends.into_iter().zip([arm.along(), -arm.along()]) {
            let Some((a, b)) = end else { continue };
            let (plane, length, _) = facing(a, b, towards);
            let across = ((0.0, length), (self.foot(arm, &[a, b]), height + LIFT));
            seen::inner_wall(&mut inner, plane, across, &[], &|at| at);
        }
        // A way out lower than the portico: the wall goes on over it.
        let over = self.portico.over_the_ends(arm);
        for (end, towards) in over.into_iter().zip([arm.along(), -arm.along()]) {
            let Some((a, b, way)) = end else { continue };
            let (plane, length, _) = facing(a, b, towards);
            let across = ((0.0, length), (way, height + LIFT));
            seen::inner_wall(&mut inner, plane, across, &[], &|at| at);
        }
    }

    /// A railing between the piers: posts, two rails, a net of crossed wires.
    fn railing(&self, painter: &mut Painter, arm: &Arm, (a, b): (Vec2, Vec2)) {
        let foot = arm
            .floor()
            .unwrap_or_else(|| (self.land)(a).max((self.land)(b)));
        let (plane, length, _) = facing(a, b, -arm.inwards());
        let (top, low) = (foot + RAIL, foot + HEM);
        let (apart, post, rail, wire) = POSTS;
        let iron = painter.chunk.made_of(Surface::Metal, Matter::Iron);
        let tile = Surface::Metal.tile_metres();
        let along = plane.along;
        let posts = (length / apart).round().max(1.0);
        let mut at = 0.0;
        while at <= posts {
            let base = plane.at(length * at / posts, foot, 0.0);
            iron.block(base, along, Vec3::new(post, RAIL, post), tile, GREY);
            at += 1.0;
        }
        for (height, thick) in [(top - rail, rail), (low, rail * 0.7)] {
            let base = plane.at(length * 0.5, height, 0.0);
            iron.slab(base, along, Vec3::new(length, thick, thick), tile, GREY);
        }
        // The net: wires that lean one way and wires that lean the other,
        // each a thin strip seen from both sides.
        let (low, high) = (low + rail, top - rail);
        let rise = high - low;
        let behind = plane.turned(length);
        let mut start = -rise;
        while start < length {
            for (plane, lean) in [(plane, 1.0), (behind, -1.0), (plane, -1.0), (behind, 1.0)] {
                strip(
                    iron,
                    &plane,
                    (start, rise * lean),
                    (low, high),
                    length,
                    wire,
                );
            }
            start += NET;
        }
    }
}

/// A wire that climbs from `low` to `high` while it goes `run` metres along
/// the wall (backwards if `run` is below zero), cut where the railing ends.
fn strip(
    mesh: &mut crate::mesh::MeshBuffer,
    plane: &WallPlane,
    (start, run): (f32, f32),
    (low, high): (f32, f32),
    length: f32,
    thick: f32,
) {
    let from = if run > 0.0 { start } else { start - run };
    // Where along itself it enters the railing and leaves it.
    let share = |at: f32| ((at - from) / run).clamp(0.0, 1.0);
    let (one, other) = (share(0.0), share(length));
    let (first, last) = (one.min(other), one.max(other));
    if last - first < 0.02 {
        return;
    }
    let point = |share: f32| (from + run * share, low + (high - low) * share);
    let (a, b) = (point(first), point(last));
    let (a, b) = if a.0 <= b.0 { (a, b) } else { (b, a) };
    let half = thick * 0.7;
    plane.sloped(
        mesh,
        Surface::Metal.tile_metres(),
        (a.0, b.0),
        (a.1 - half, b.1 - half),
        (a.1 + half, b.1 + half),
        GREY,
    );
}
