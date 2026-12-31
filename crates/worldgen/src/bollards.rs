//! What keeps the wheels off a pavement (`rimini_domain::bollard`): posts
//! with a round head, balls of cast iron, posts of stone, and the chains hung
//! between the posts.

use glam::{Vec2, Vec3};
use rimini_domain::bollard::{Bollard, BollardShape, PILE, POST, STONE};
use rimini_domain::city::Barrier;
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;

use crate::mesh::{Chunk, Surface, Tint, World};
use crate::turned::{Shading, around, sweep};

/// Cast iron painted a dark grey.
const CAST: Tint = [0.055, 0.06, 0.068, 1.0];
/// The balls are of bare iron worn by hands and knees: a mid grey.
const BALL: Tint = [0.12, 0.125, 0.135, 1.0];
/// The stone of the other posts of the square.
const PALE_STONE: Tint = [0.86, 0.85, 0.82, 1.0];
/// The white band the headlights find.
const BAND: Tint = [0.72, 0.73, 0.74, 1.0];
/// Straight pieces a hanging chain is made of, and how thick it is.
const LINKS: u8 = 10;
const LINK: f32 = 0.028;
/// How much of its length a chain sags.
const SAG: f32 = 0.13;

/// Builds a bollard on level ground.
pub(crate) fn bollard(at: Vec2, bollard: Bollard, chunk: &mut Chunk) {
    let (foot, high) = (to_world(at, bollard.foot()), bollard.height());
    if bollard.shape() == BollardShape::Stone {
        return stone(at, (bollard.foot(), high), bollard.radius(), chunk);
    }
    if matches!(
        bollard.shape(),
        BollardShape::Pile | BollardShape::PileWithRing
    ) {
        let ring = bollard.shape() == BollardShape::PileWithRing;
        return pile(at, bollard.foot(), high, ring, chunk);
    }
    if bollard.shape() == BollardShape::Ball {
        return ball(at, bollard.foot(), high, chunk);
    }
    let mesh = chunk.surface(Surface::Metal);
    let tile = Surface::Metal.tile_metres();
    let up = |by: f32| foot + Vec3::Y * by;
    match bollard.shape() {
        BollardShape::Stone
        | BollardShape::Ball
        | BollardShape::Pile
        | BollardShape::PileWithRing => {}
        BollardShape::Post => {
            // A foot, the shaft with its white band, a neck, a round head.
            let head = POST * 1.25;
            let neck = high - head * 2.0;
            mesh.post(foot, (POST * 1.7, POST * 1.5), 0.05, 8, tile, CAST);
            mesh.post(up(0.05), (POST, POST), neck - 0.05, 8, tile, CAST);
            mesh.post(
                up(neck - 0.2),
                (POST * 1.04, POST * 1.04),
                0.07,
                8,
                tile,
                BAND,
            );
            mesh.post(
                up(neck - 0.05),
                (POST * 1.35, POST * 1.35),
                0.04,
                8,
                tile,
                CAST,
            );
            mesh.blob(up(high - head), Vec3::splat(head), tile, CAST, 0.85);
        }
    }
}

/// A ball of cast iron, round to the eye, on the small foot it is bolted by.
fn ball(at: Vec2, foot: f32, high: f32, chunk: &mut Chunk) {
    /// Rings from the bottom to the top.
    const RINGS: u8 = 12;
    /// How much of its height is foot, and how wide that is.
    const FOOT: (f32, f32) = (0.04, 0.35);
    let radius = high * (1.0 - FOOT.0) * 0.5;
    let middle = foot + high - radius;
    let mut profile = vec![
        (radius * FOOT.1, foot),
        (radius * FOOT.1, middle - radius * 0.93),
    ];
    profile.extend((1..=RINGS).map(|ring| {
        let turn = core::f32::consts::PI * (0.12 + 0.88 * f32::from(ring) / f32::from(RINGS));
        let (sin, cos) = turn.sin_cos();
        (radius * sin.max(0.0), middle - radius * cos)
    }));
    let mesh = chunk.surface(Surface::Metal);
    sweep(
        mesh,
        at,
        &around(Vec2::X, 20, 0.0),
        &profile,
        Shading::Round,
        BALL,
    );
}

/// A round post of pale stone: a shaft, a thin collar, a domed head; a thick
/// one has no collar, and half a ball for a head.
fn stone(at: Vec2, (foot, high): (f32, f32), radius: f32, chunk: &mut Chunk) {
    let top = foot + high;
    let slender = [
        (radius, foot),
        (radius * 0.96, top - radius * 1.15),
        (radius * 1.03, top - radius * 1.1),
        (radius * 1.03, top - radius),
        (radius * 0.9, top - radius * 0.45),
        (radius * 0.55, top - radius * 0.1),
        (0.0, top),
    ];
    let thick = [
        (radius, foot),
        (radius * 0.99, top - radius),
        (radius * 0.93, top - radius * 0.62),
        (radius * 0.79, top - radius * 0.38),
        (radius * 0.55, top - radius * 0.16),
        (radius * 0.28, top - radius * 0.04),
        (0.0, top),
    ];
    let (profile, sides) = if radius > STONE * 1.1 {
        (thick, 16)
    } else {
        (slender, 12)
    };
    // Each has weathered on its own: a shade more, a shade less.
    let own = ((at.x * 7.3 + at.y * 3.1).fract().abs() - 0.5) * 0.1;
    let tint = crate::mesh::shade(PALE_STONE, 0.97 + own);
    let marble = chunk.made_of(Surface::Marble, Matter::Stone);
    let ring = around(Vec2::X, sides, 0.0);
    sweep(marble, at, &ring, &profile, Shading::Round, tint);
}

/// A mooring pile: a dark shaft from under the bed, a pale head that ends in
/// a point, and on some a lifebuoy (by eye, on photographs of piazza
/// sull'Acqua).
fn pile(at: Vec2, foot: f32, high: f32, ring: bool, chunk: &mut Chunk) {
    /// How far under the ground beside it the pile goes, in metres.
    const DRIVEN: f32 = 2.6;
    const HEAD: (f32, f32) = (0.62, 0.26);
    const TARRED: Tint = [0.055, 0.035, 0.022, 1.0];
    const PAINTED: Tint = [0.8, 0.7, 0.5, 1.0];
    const BUOY: Tint = [0.72, 0.09, 0.03, 1.0];
    let around_it = around(Vec2::X, 12, 0.0);
    let (head, tip) = (foot + high - HEAD.0, foot + high - HEAD.1);
    let wood = chunk.surface(Surface::Wood);
    let shaft = [(PILE, foot - DRIVEN), (PILE, head)];
    sweep(wood, at, &around_it, &shaft, Shading::Round, TARRED);
    let point = [
        (PILE * 1.02, head),
        (PILE * 1.02, tip),
        (PILE * 0.45, foot + high - 0.02),
        (0.0, foot + high),
    ];
    sweep(wood, at, &around_it, &point, Shading::Round, PAINTED);
    if ring {
        // A ring that stands on edge against the pile, in eight pieces.
        const SIDES: u8 = 10;
        const RING: (f32, f32) = (0.3, 0.055);
        let middle = to_world(at + Vec2::X * (PILE + RING.1), head - 0.35);
        let on = |side: u8| {
            let turn = core::f32::consts::TAU * f32::from(side) / f32::from(SIDES);
            let (sin, cos) = turn.sin_cos();
            middle + (Vec3::Y * cos + Vec3::Z * sin) * RING.0
        };
        let buoy = chunk.made_of(Surface::Plaster, Matter::Wood);
        for side in 0..SIDES {
            let (from, to) = (on(side), on(side + 1));
            let size = Vec3::new(from.distance(to) + 0.02, RING.1 * 2.0, RING.1 * 2.0);
            let way = to - from;
            buoy.slab(
                from.midpoint(to),
                way,
                size,
                Surface::Plaster.tile_metres(),
                BUOY,
            );
        }
    }
}

/// Builds the chain hung along each stretch of a line, from the neck of one
/// post to that of the next. The posts are bollards of their own.
pub(crate) fn chain(barrier: &Barrier, world: &mut World) {
    let tile = Surface::Metal.tile_metres();
    let top = barrier.height();
    for (a, b) in barrier.line().segments() {
        let sag = (a.distance(b) * SAG).min(top * 0.4);
        // A parabola: what a chain that sags little cannot be told from.
        let point = |link: u8| {
            let along = f32::from(link) / f32::from(LINKS);
            let down = 4.0 * along * (1.0 - along) * sag;
            to_world(a.lerp(b, along), top - down)
        };
        let mesh = world.chunk_at(a.midpoint(b)).surface(Surface::Metal);
        for link in 0..LINKS {
            let (from, to) = (point(link), point(link + 1));
            let along = (to - from).normalize_or(Vec3::X);
            let side = along.cross(Vec3::Y).normalize_or(Vec3::Z) * (LINK * 0.5);
            let over = side.cross(along).normalize_or(Vec3::Y) * (LINK * 0.5);
            // Three faces close it: nobody counts the links from here.
            let ring = [over, -over + side, -over - side];
            for face in 0..3 {
                let (one, two) = (ring[face], ring[(face + 1) % 3]);
                let out = one + two;
                let mut corners = [from + one, to + one, to + two, from + two];
                if (corners[1] - corners[0])
                    .cross(corners[2] - corners[0])
                    .dot(out)
                    < 0.0
                {
                    corners.reverse();
                }
                mesh.quad_mapped(corners, along, over.normalize_or(Vec3::Y), tile, CAST);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BarrierKind, ElementId};

    use super::*;

    fn heights(mesh: &crate::mesh::MeshBuffer) -> (f32, f32) {
        let up = mesh.positions.iter().map(|p| p[1]);
        up.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), y| {
            (low.min(y), high.max(y))
        })
    }

    #[test]
    fn a_bollard_stands_on_its_floor_and_is_as_high_as_it_was_measured() {
        for (shape, height) in [
            (BollardShape::Post, 0.85),
            (BollardShape::Ball, 0.44),
            (BollardShape::Stone, 0.95),
        ] {
            let mut chunk = Chunk::default();
            let made = Bollard::new(shape, height, 0.23).expect("a bollard");
            bollard(Vec2::new(3.0, 4.0), made, &mut chunk);
            let (_, mesh) = chunk.surfaces().next().expect("iron");
            let (low, high) = heights(mesh);
            assert!((low - 0.23).abs() < 0.02 && (high - 0.23 - height).abs() < 0.02);
            assert!(mesh.triangle_count() < 600, "{}", mesh.triangle_count());
        }
    }

    #[test]
    fn a_chain_hangs_from_post_to_post_and_sags_in_the_middle() {
        let line = vec![Vec2::ZERO, Vec2::new(1.4, 0.0), Vec2::new(1.4, 1.2)];
        let line = Barrier::new(ElementId(1), BarrierKind::Chain, line, Some(0.75));
        let mut world = World::default();
        chain(&line.expect("a chain"), &mut world);
        let (_, chunk) = world.chunks().next().expect("drawn");
        let (_, mesh) = chunk.surfaces().next().expect("iron");
        let (low, high) = heights(mesh);
        assert!((high - 0.75).abs() < 0.03 && (low - (0.75 - 1.4 * SAG)).abs() < 0.03);
        assert_eq!(mesh.triangle_count(), 2 * usize::from(LINKS) * 6);
    }
}
