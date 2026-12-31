//! What people set against the wall of a house: stones around a portal,
//! boards and boxes, awnings over the shops, cables on their hooks, and the
//! rough blocks a ground floor is dressed with.

use glam::Vec3;
use rimini_domain::city::WallFinish;
use rimini_domain::hung::{Awning, AwningShape, Block, Facing, Rustic, Wire};
use rimini_domain::math::sin_cos;
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;

use super::WallPlane;
use super::seen::Placed;
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};
use crate::tube::tube;

/// How far a rough block stands out of the wall, the least and the most,
/// and how wide the groove around it is, in metres.
const ROUGH: ((f32, f32), f32) = ((0.018, 0.034), 0.022);
/// A stretch of blocks shorter than this is one with the next, in metres.
const STUB: f32 = 0.12;
/// An awning: how thick its front bar is, how large the box it rolls into.
const BAR: (f32, f32) = (0.045, 0.14);
/// How thin a cloth is: its two faces stand so far apart.
const CLOTH: f32 = 0.006;
/// In how many pieces a bonnet is round, and how wide its ribs are apart.
const BONNET: (u8, f32) = (6, 0.7);
/// How far a cable stands out of the wall, how thick it is and how far
/// apart its hooks are.
const CABLE: (f32, f32, f32) = (0.045, 0.011, 1.6);
const DARK: Tint = [0.09, 0.088, 0.085, 1.0];
/// The pale metal of the arms and of the box of an awning.
const ALUMINIUM: Tint = [0.62, 0.62, 0.6, 1.0];

/// What a facing is drawn with, and what it is.
fn drawn(facing: Facing) -> (Surface, Matter) {
    match facing {
        Facing::Wall(WallFinish::Plaster) => (Surface::Plaster, Matter::Plaster),
        Facing::Wall(WallFinish::Brick) => (Surface::PaleBrick, Matter::Brick),
        Facing::Wall(WallFinish::Stone) => (Surface::Stone, Matter::Stone),
        Facing::Travertine => (Surface::Travertine, Matter::Stone),
        Facing::Roughcast => (Surface::Roughcast, Matter::Plaster),
        Facing::Metal => (Surface::Metal, Matter::Iron),
        // Painted, not bare: the front of a shop.
        Facing::Timber => (Surface::Plaster, Matter::Wood),
    }
}

/// A box against a wall: `out` is from where to where it stands out of it.
fn boxed(
    mesh: &mut MeshBuffer,
    plane: &WallPlane,
    x: (f32, f32),
    y: (f32, f32),
    out: (f32, f32),
    tile: f32,
    tint: Tint,
) {
    let base = plane.at(f32::midpoint(x.0, x.1), y.0, f32::midpoint(out.0, out.1));
    let size = Vec3::new(x.1 - x.0, y.1 - y.0, out.1 - out.0);
    mesh.slab(base, plane.along, size, tile, tint);
}

/// A block set against the wall.
pub(super) fn block(plane: &WallPlane, x: (f32, f32), base: f32, seen: &Block, chunk: &mut Chunk) {
    let (surface, matter) = drawn(seen.facing);
    // Behind its face it goes a finger into the wall: no light behind it.
    let out = (seen.out.0 - 0.01, seen.out.1);
    boxed(
        chunk.made_of(surface, matter),
        plane,
        x,
        (base + seen.heights.0, base + seen.heights.1),
        out,
        surface.tile_metres(),
        tint(seen.colour),
    );
}

/// A piece of wall of rough blocks: each course of its own height give or
/// take, each block of its own length, tone and thickness, a groove around
/// it; cut where the openings are.
pub(super) fn rustic(
    plane: &WallPlane,
    x: (f32, f32),
    base: f32,
    seen: &Rustic,
    openings: &[Placed],
    chunk: &mut Chunk,
) {
    let ((least, most), groove) = ROUGH;
    let (surface, matter) = drawn(seen.facing);
    let mesh = chunk.made_of(surface, matter);
    let (low, high) = (base + seen.heights.0, base + seen.heights.1);
    let mut rng = DetRng::new(u64::from(
        plane.at(x.0, low, 0.0).x.to_bits() ^ plane.at(x.1, high, 0.0).z.to_bits().rotate_left(7),
    ));
    let courses = ((high - low) / seen.course).round().max(1.0);
    let colour = tint(seen.colour);
    let mut course = 0.0;
    while course < courses {
        let at = |course: f32| low + (high - low) * course / courses;
        let y = (at(course) + groove * 0.5, at(course + 1.0) - groove * 0.5);
        // What the openings leave of this course.
        let mut free = vec![x];
        for hole in openings
            .iter()
            .filter(|hole| hole.y.0 < y.1 && hole.y.1 > y.0)
        {
            free = free
                .into_iter()
                .flat_map(|(from, to)| [(from, to.min(hole.x.0)), (from.max(hole.x.1), to)])
                .filter(|(from, to)| to - from > STUB)
                .collect();
        }
        for (from, to) in free {
            let mut start = from;
            let mut half = course % 2.0 > 0.5;
            while start < to {
                let long = seen.block * rng.range(0.86, 1.14) * if half { 0.55 } else { 1.0 };
                half = false;
                let mut end = start + long;
                if to - end < seen.block * 0.3 {
                    end = to;
                }
                let across = (start + groove * 0.5, end - groove * 0.5);
                let out = (-0.01, rng.range(least, most));
                let tone = shade(colour, rng.range(0.93, 1.05));
                boxed(mesh, plane, across, y, out, surface.tile_metres(), tone);
                start = end;
            }
        }
        course += 1.0;
    }
}

/// Both faces of a piece of cloth.
fn cloth(mesh: &mut MeshBuffer, corners: [Vec3; 4], tint: Tint) {
    let tile = Surface::Plaster.tile_metres();
    let along = (corners[1] - corners[0]).normalize_or(Vec3::X);
    let down = (corners[0] - corners[3]).normalize_or(-Vec3::Y);
    let normal = along.cross(corners[3] - corners[0]).normalize_or(Vec3::Y);
    mesh.quad_mapped(corners, along, down, tile, tint);
    // From under it one sees the light through it.
    let mut under = corners.map(|corner| corner - normal * CLOTH);
    under.reverse();
    mesh.quad_mapped(under, along, down, tile, shade(tint, 0.86));
}

/// An awning on its wall.
pub(super) fn awning(
    plane: &WallPlane,
    x: (f32, f32),
    base: f32,
    seen: &Awning,
    chunk: &mut Chunk,
) {
    let (bar, housing) = BAR;
    let (colour, top) = (tint(seen.colour), base + seen.top);
    let metal = Surface::Metal.tile_metres();
    match seen.shape {
        AwningShape::Bonnet => return bonnet(plane, x, top, seen, chunk),
        AwningShape::Barrel => return barrel(plane, x, top, seen, chunk),
        AwningShape::Sloped | AwningShape::Rolled => {}
    }
    let edge = top - seen.drop;
    let rolled = seen.shape == AwningShape::Rolled;
    let out = if rolled { housing } else { seen.out };
    {
        let mesh = chunk.made_of(Surface::Metal, Matter::Iron);
        // The box it rolls into, and its front bar.
        boxed(
            mesh,
            plane,
            x,
            (top - 0.05, top + 0.07),
            (0.0, housing),
            metal,
            ALUMINIUM,
        );
        if !rolled {
            let bar_y = (edge - bar, edge);
            boxed(mesh, plane, x, bar_y, (out - bar, out), metal, ALUMINIUM);
            for at in [x.0 + 0.12, x.1 - 0.12] {
                let elbow = plane.at(at, f32::midpoint(top, edge) - 0.16, out * 0.52);
                let line = [
                    plane.at(at, top - 0.04, 0.05),
                    elbow,
                    plane.at(at, edge - bar, out - bar),
                ];
                tube(mesh, &line, 0.016, 4, Surface::Metal, ALUMINIUM);
            }
        }
    }
    let mesh = chunk.made_of(Surface::Plaster, Matter::Foliage);
    if !rolled {
        cloth(
            mesh,
            [
                plane.at(x.0, edge, out),
                plane.at(x.1, edge, out),
                plane.at(x.1, top, 0.06),
                plane.at(x.0, top, 0.06),
            ],
            colour,
        );
    }
    if seen.valance > 0.0 {
        // The strip that hangs from its edge is cut in scallops: every
        // piece a hair shorter or longer than the next.
        let hang = if rolled { top - 0.05 } else { edge };
        let pieces = ((x.1 - x.0) / 0.24).round().max(1.0);
        let mut piece = 0.0;
        while piece < pieces {
            let at = |piece: f32| x.0 + (x.1 - x.0) * piece / pieces;
            let short = if piece % 2.0 > 0.5 { 0.82 } else { 1.0 };
            let low = hang - seen.valance * short;
            cloth(
                mesh,
                [
                    plane.at(at(piece), low, out + 0.004),
                    plane.at(at(piece + 1.0), low, out + 0.004),
                    plane.at(at(piece + 1.0), hang, out + 0.002),
                    plane.at(at(piece), hang, out + 0.002),
                ],
                shade(colour, 0.94),
            );
            piece += 1.0;
        }
    }
}

/// A barrel: an arch as wide as it was measured, that goes from the wall
/// straight out, with a strip that hangs from its front edge.
fn barrel(plane: &WallPlane, x: (f32, f32), top: f32, seen: &Awning, chunk: &mut Chunk) {
    let pieces = BONNET.0 * 2;
    let mesh = chunk.made_of(Surface::Plaster, Matter::Foliage);
    let (middle, half) = (f32::midpoint(x.0, x.1), (x.1 - x.0) * 0.5);
    let on = |piece: u8| {
        let turn = core::f32::consts::PI * (1.0 - f32::from(piece) / f32::from(pieces));
        let (sin, cos) = sin_cos(turn);
        (middle + half * cos, top - seen.drop * (1.0 - sin))
    };
    for piece in 0..pieces {
        let ((from, low), (to, high)) = (on(piece), on(piece + 1));
        let tone = shade(tint(seen.colour), if piece % 2 == 0 { 1.0 } else { 0.95 });
        cloth(
            mesh,
            [
                plane.at(from, low, seen.out),
                plane.at(to, high, seen.out),
                plane.at(to, high, 0.02),
                plane.at(from, low, 0.02),
            ],
            tone,
        );
        if seen.valance > 0.0 {
            // It hangs towards the middle of the arch.
            let inner = |(at, up): (f32, f32)| {
                let share = seen.valance / half.max(0.1);
                (at + (middle - at) * share, up - seen.valance * 0.8)
            };
            let (a, b) = (inner((from, low)), inner((to, high)));
            cloth(
                mesh,
                [
                    plane.at(a.0, a.1, seen.out),
                    plane.at(b.0, b.1, seen.out),
                    plane.at(to, high, seen.out),
                    plane.at(from, low, seen.out),
                ],
                tone,
            );
        }
    }
}

/// A bonnet: a quarter of a round from the wall down to its edge, in ribs,
/// its two ends closed.
fn bonnet(plane: &WallPlane, x: (f32, f32), top: f32, seen: &Awning, chunk: &mut Chunk) {
    let (pieces, apart) = BONNET;
    let colour = tint(seen.colour);
    let mesh = chunk.made_of(Surface::Plaster, Matter::Foliage);
    let on = |piece: u8| {
        let turn = core::f32::consts::FRAC_PI_2 * f32::from(piece) / f32::from(pieces);
        let (sin, cos) = sin_cos(turn);
        // How far out, and how much lower than its top.
        (0.03 + (seen.out - 0.03) * sin, (1.0 - cos) * seen.drop)
    };
    let ribs = ((x.1 - x.0) / apart).round().max(1.0);
    let hem = top - seen.drop - seen.valance;
    let mut rib = 0.0;
    while rib < ribs {
        let at = |rib: f32| x.0 + (x.1 - x.0) * rib / ribs;
        let across = (at(rib), at(rib + 1.0));
        // Between two hoops the cloth is a little slack: each its own light.
        let tone = shade(colour, if rib % 2.0 > 0.5 { 0.95 } else { 1.0 });
        for piece in 0..pieces {
            let ((out, down), (further, lower)) = (on(piece), on(piece + 1));
            cloth(
                mesh,
                [
                    plane.at(across.0, top - lower, further),
                    plane.at(across.1, top - lower, further),
                    plane.at(across.1, top - down, out),
                    plane.at(across.0, top - down, out),
                ],
                tone,
            );
        }
        if seen.valance > 0.0 {
            cloth(
                mesh,
                [
                    plane.at(across.0, hem, seen.out),
                    plane.at(across.1, hem, seen.out),
                    plane.at(across.1, top - seen.drop, seen.out),
                    plane.at(across.0, top - seen.drop, seen.out),
                ],
                tone,
            );
        }
        rib += 1.0;
    }
    let tile = Surface::Plaster.tile_metres();
    for (at, side) in [(x.0, -1.0), (x.1, 1.0)] {
        for piece in 0..pieces {
            let (out, down) = on(piece);
            let (further, lower) = on(piece + 1);
            let foot = top - seen.drop - seen.valance;
            let face = [
                plane.at(at, foot, out),
                plane.at(at, foot, further),
                plane.at(at, top - lower, further),
                plane.at(at, top - down, out),
            ];
            let mut inner = face;
            inner.reverse();
            let (outer, inner) = if side < 0.0 {
                (face, inner)
            } else {
                (inner, face)
            };
            let way = plane.normal;
            mesh.quad_mapped(
                outer.map(|p| p + plane.along * side * CLOTH),
                way,
                -Vec3::Y,
                tile,
                shade(colour, 0.93),
            );
            mesh.quad_mapped(inner, way, -Vec3::Y, tile, shade(colour, 0.85));
        }
    }
}

/// A cable along a wall: straight from hook to hook, or a little slack.
pub(super) fn wire(plane: &WallPlane, x: (f32, f32), base: f32, seen: &Wire, chunk: &mut Chunk) {
    let (out, thick, apart) = CABLE;
    let hooks = ((x.1 - x.0) / apart).ceil().max(1.0);
    let at = |share: f32, sag: f32| {
        let high = seen.heights.0 + (seen.heights.1 - seen.heights.0) * share;
        plane.at(x.0 + (x.1 - x.0) * share, base + high - sag, out)
    };
    let mut line = vec![at(0.0, 0.0)];
    let mut hook = 0.0;
    while hook < hooks {
        if seen.sag > 0.0 {
            line.push(at((hook + 0.5) / hooks, seen.sag));
        }
        line.push(at((hook + 1.0) / hooks, 0.0));
        hook += 1.0;
    }
    let colour = seen.colour.map_or(DARK, tint);
    let mesh = chunk.made_of(Surface::Metal, Matter::Iron);
    tube(mesh, &line, thick, 3, Surface::Metal, colour);
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::Colour;

    use glam::Vec2;

    use super::*;

    /// Where the middle of something is, for whoever counts from it.
    fn middle(points: &[Vec3]) -> Vec2 {
        let sum: Vec3 = points.iter().copied().sum();
        Vec2::new(sum.x, sum.y) / points.len() as f32
    }

    const RED: Colour = Colour([180, 40, 40]);

    fn wall() -> WallPlane {
        WallPlane::new(Vec2::ZERO, Vec2::X, 0.0)
    }

    fn points(chunk: &Chunk, wanted: Surface) -> Vec<Vec3> {
        chunk
            .surfaces()
            .filter(|(surface, _)| *surface == wanted)
            .flat_map(|(_, mesh)| mesh.positions.iter().copied().map(Vec3::from))
            .collect()
    }

    #[test]
    fn a_block_goes_from_where_to_where_it_was_measured() {
        let mut chunk = Chunk::default();
        let seen = Block {
            axis: 3.0,
            heights: (4.0, 4.6),
            width: 2.0,
            out: (-0.35, 0.05),
            facing: Facing::Travertine,
            colour: RED,
        };
        block(&wall(), (2.0, 4.0), 1.0, &seen, &mut chunk);
        let stone = points(&chunk, Surface::Travertine);
        assert!(stone.len() >= 4, "{} corners", stone.len());
        for p in &stone {
            assert!((1.99..4.01).contains(&p.x) && (4.99..5.61).contains(&p.y));
            assert!((-0.37..0.051).contains(&p.z), "{p}");
        }
        assert!((middle(&stone).x - 3.0).abs() < 1e-3);
    }

    #[test]
    fn rough_blocks_leave_the_openings_free_and_no_two_are_the_same() {
        let mut chunk = Chunk::default();
        let seen = Rustic {
            axis: 3.0,
            heights: (0.0, 3.0),
            width: 6.0,
            course: 0.4,
            block: 0.9,
            facing: Facing::Roughcast,
            colour: RED,
        };
        let door = Placed {
            x: (2.0, 3.0),
            y: (0.0, 2.1),
            seen: None,
        };
        rustic(&wall(), (0.0, 6.0), 0.0, &seen, &[door], &mut chunk);
        let rough = points(&chunk, Surface::Roughcast);
        assert!(rough.len() > 300);
        let inside = |p: &&Vec3| (2.01..2.99).contains(&p.x) && p.y < 2.0;
        assert_eq!(rough.iter().filter(inside).count(), 0);
        let mut far: Vec<u32> = rough.iter().map(|p| (p.z * 1e4) as u32).collect();
        far.sort_unstable();
        far.dedup();
        assert!(far.len() > 20, "{}", far.len());
    }

    #[test]
    fn an_awning_hangs_over_the_street_and_a_rolled_one_stays_on_its_wall() {
        let built = |shape| {
            let seen = Awning {
                axis: 3.0,
                top: 3.2,
                width: 3.0,
                out: 1.3,
                drop: 0.6,
                valance: 0.2,
                shape,
                colour: RED,
            };
            let mut chunk = Chunk::default();
            awning(&wall(), (1.5, 4.5), 0.0, &seen, &mut chunk);
            points(&chunk, Surface::Plaster)
        };
        let reach = |points: &[Vec3]| points.iter().map(|p| p.z).fold(0.0, f32::max);
        for shape in [
            AwningShape::Sloped,
            AwningShape::Bonnet,
            AwningShape::Barrel,
        ] {
            let cloth = built(shape);
            assert!((reach(&cloth) - 1.3).abs() < 0.02, "{shape:?}");
            assert!(cloth.iter().all(|p| (2.38..3.22).contains(&p.y)));
        }
        assert!(reach(&built(AwningShape::Rolled)) < 0.2);
    }

    #[test]
    fn a_cable_hangs_a_little_between_its_hooks() {
        let seen = Wire {
            along: (0.0, 8.0),
            heights: (5.0, 5.4),
            sag: 0.08,
            colour: None,
        };
        let mut chunk = Chunk::default();
        wire(&wall(), (0.0, 8.0), 0.0, &seen, &mut chunk);
        let iron = points(&chunk, Surface::Metal);
        let low = iron.iter().map(|p| p.y).fold(9.0, f32::min);
        assert!((4.88..5.0).contains(&low), "{low}");
        assert!(iron.iter().all(|p| p.z < 0.07 && p.z > 0.02));
    }
}
