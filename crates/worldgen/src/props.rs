//! Small things: lamps, fountains, benches, walls and fences.

use glam::{Vec2, Vec3};
use rimini_domain::city::{Barrier, BarrierKind, Mast, PORTICO, Prop, PropKind, TWIN_LAMP};
use rimini_domain::math::{sin_cos, to_world};
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;
use rimini_domain::stops::{BASIN, PIER, STONE_BENCH, bench_along};

use crate::bollards;
use crate::carriage_lamp;
use crate::mesh::{Chunk, Surface, Tint, World, shade};
use crate::turned::{Shading, around, bar, sweep};

pub(crate) const IRON: Tint = [0.05, 0.06, 0.055, 1.0];
const PALE_STONE: Tint = [0.86, 0.85, 0.82, 1.0];
/// The slabs the piers of the porticoes are faced with: travertine, as on
/// those of the Corso somebody looked at (sRGB 205 191 171).
const PIER_STONE: Tint = [0.61, 0.52, 0.41, 1.0];
/// How many slabs one over the other face a pier.
const PIER_SLABS: u32 = 4;

/// The zinc of a tall lamp, gone dull, and its head.
pub(crate) const ZINC: Tint = [0.3, 0.31, 0.32, 1.0];
const HEAD: Tint = [0.72, 0.73, 0.74, 1.0];
/// How long the head of a tall lamp is, and how far its arm reaches to it.
const HEAD_LONG: f32 = 0.75;
const ARM: (f32, f32) = (Mast::ARM - HEAD_LONG * 0.5, HEAD_LONG);

/// A lamp on a tall pole: the pole, thinner towards its top, a short arm
/// and at its end a flat head that looks down.
fn tall_lamp(foot: Vec3, mast: Mast, chunk: &mut Chunk) {
    let (top, along) = (mast.height(), to_world(mast.towards(), 0.0));
    let tile = Surface::Metal.tile_metres();
    let mesh = chunk.surface(Surface::Metal);
    mesh.post(foot, (0.1, 0.045), top - 0.1, 8, tile, ZINC);
    let arm = foot + along * (ARM.0 * 0.5) + Vec3::Y * (top - 0.16);
    mesh.slab(arm, along, Vec3::new(ARM.0 + 0.1, 0.06, 0.06), tile, ZINC);
    let head = foot + along * (ARM.0 + ARM.1 * 0.5) + Vec3::Y * (top - 0.18);
    mesh.slab(head, along, Vec3::new(ARM.1, 0.14, 0.3), tile, HEAD);
    // The glass under it.
    let glass = head - Vec3::Y * 0.02;
    let size = Vec3::new(ARM.1 * 0.7, 0.03, 0.22);
    let lit = [1.0, 0.95, 0.85, 1.0];
    chunk
        .surface(Surface::Glass)
        .slab(glass, along, size, 1.0, lit);
}

/// Builds one prop into the chunk it stands in. Not a tree: those are
/// planted, a trunk here and a crown in the grove (`trees`).
#[expect(
    clippy::too_many_lines,
    reason = "one part after the other: split up, the measures of a single object would be scattered"
)]
pub(crate) fn prop(prop: &Prop, chunk: &mut Chunk) {
    let foot = to_world(prop.at, 0.0);
    match prop.kind {
        // Planted by whoever has the world in hand: leaves go anywhere.
        PropKind::Tree(_) | PropKind::Planter(_) => {}
        PropKind::Bollard(made) => bollards::bollard(prop.at, made, chunk),
        PropKind::Lamp => {
            let mesh = chunk.surface(Surface::Metal);
            let tile = Surface::Metal.tile_metres();
            mesh.post(foot, (0.11, 0.075), 0.9, 8, tile, IRON);
            mesh.post(foot + Vec3::Y * 0.9, (0.055, 0.045), 3.1, 8, tile, IRON);
            mesh.slab(
                foot + Vec3::Y * 4.42,
                Vec3::X,
                Vec3::new(0.36, 0.05, 0.36),
                tile,
                IRON,
            );
            // The lantern: a warm glass box under a little roof.
            chunk.surface(Surface::Glass).slab(
                foot + Vec3::Y * 4.0,
                Vec3::X,
                Vec3::new(0.26, 0.42, 0.26),
                1.0,
                [1.0, 0.82, 0.55, 1.0],
            );
        }
        PropKind::TwinLamp(high, bearing) => {
            let hands = [1.0, -1.0];
            crook_lamp(prop.at, f32::from(high) / 10.0, bearing, &hands, chunk);
        }
        PropKind::HookLamp(high, bearing) => {
            crook_lamp(prop.at, f32::from(high) / 10.0, bearing, &[1.0], chunk);
        }
        PropKind::Lantern(high) => lantern(prop.at, f32::from(high) / 10.0, chunk),
        PropKind::CarriageLamp(high) => {
            carriage_lamp::carriage_lamp(prop.at, f32::from(high) / 10.0, chunk);
        }
        PropKind::Mast(mast) => tall_lamp(foot, mast, chunk),
        PropKind::LightTower(high) => light_tower(prop.at, f32::from(high) / 10.0, chunk),
        PropKind::Pole(high) => {
            let mesh = chunk.surface(Surface::Metal);
            let tile = Surface::Metal.tile_metres();
            mesh.post(foot, (0.09, 0.055), f32::from(high) / 10.0, 8, tile, ZINC);
            // The plate it is bolted to.
            mesh.post(foot, (0.17, 0.17), 0.03, 8, tile, ZINC);
        }
        PropKind::Fountain => {
            let stone = chunk.surface(Surface::Stone);
            let tile = Surface::Stone.tile_metres();
            // Basin: outside, rim, inside.
            let (_, inner, rim) = BASIN;
            stone.post(foot, (BASIN.0, 2.5), rim, 16, tile, PALE_STONE);
            for step in 0..16 {
                let turn = |k: u32| (k as f32 / 16.0 * core::f32::consts::TAU).sin_cos();
                let ((s0, c0), (s1, c1)) = (turn(step), turn(step + 1));
                let at = |sin: f32, cos: f32, radius: f32, y: f32| {
                    foot + Vec3::new(cos * radius, y, sin * radius)
                };
                stone.quad_mapped(
                    [
                        at(s0, c0, 2.5, rim),
                        at(s0, c0, inner, rim),
                        at(s1, c1, inner, rim),
                        at(s1, c1, 2.5, rim),
                    ],
                    Vec3::X,
                    Vec3::Z,
                    tile,
                    PALE_STONE,
                );
                stone.quad_mapped(
                    [
                        at(s0, c0, inner, rim),
                        at(s0, c0, inner, 0.3),
                        at(s1, c1, inner, 0.3),
                        at(s1, c1, inner, rim),
                    ],
                    Vec3::X,
                    -Vec3::Y,
                    tile,
                    shade(PALE_STONE, 0.8),
                );
            }
            // Stem, bowl and the pine cone on top.
            stone.post(foot, (0.42, 0.3), 1.5, 10, tile, PALE_STONE);
            stone.post(
                foot + Vec3::Y * 1.5,
                (0.3, 1.05),
                0.28,
                12,
                tile,
                PALE_STONE,
            );
            stone.post(
                foot + Vec3::Y * 1.78,
                (1.05, 1.05),
                0.1,
                12,
                tile,
                PALE_STONE,
            );
            stone.blob(
                foot + Vec3::Y * 2.35,
                Vec3::new(0.3, 0.5, 0.3),
                tile,
                PALE_STONE,
                0.7,
            );
            let water = chunk.surface(Surface::Water);
            for step in 0..16 {
                let turn = |k: u32| (k as f32 / 16.0 * core::f32::consts::TAU).sin_cos();
                let ((s0, c0), (s1, c1)) = (turn(step), turn(step + 1));
                let rim = |sin: f32, cos: f32| foot + Vec3::new(cos * 2.2, 0.48, sin * 2.2);
                water.triangle_mapped(
                    [foot + Vec3::Y * 0.48, rim(s1, c1), rim(s0, c0)],
                    Vec3::X,
                    Vec3::Z,
                    Surface::Water.tile_metres(),
                    [1.0, 1.0, 1.0, 1.0],
                );
            }
        }
        PropKind::Pillar(bearing) => {
            // A square pier faced with slabs of smooth stone, one over the
            // other, on a low plinth and with no cap: what the porticoes of
            // the Corso that somebody looked at stand on. Square with the
            // front it carries.
            let mesh = chunk.made_of(Surface::Marble, Matter::Stone);
            let tile = Surface::Marble.tile_metres();
            let (east, north) = sin_cos(f32::from(bearing).to_radians());
            let along = to_world(Vec2::new(east, north), 0.0);
            let mut rng = DetRng::new(prop.id.0 ^ 0x5049_4552);
            let (plinth, wide) = (0.12, PIER * 1.08);
            let size = Vec3::new(wide, plinth, wide);
            mesh.block(foot, along, size, tile, shade(PIER_STONE, 0.84));
            // Each slab its own shade: no two come out of the same block.
            let slab = (PORTICO - plinth) / PIER_SLABS as f32;
            for course in 0..PIER_SLABS {
                let up = foot + Vec3::Y * (plinth + slab * course as f32);
                let tone = shade(PIER_STONE, rng.range(0.93, 1.05));
                mesh.block(up, along, Vec3::new(PIER, slab, PIER), tile, tone);
            }
        }
        PropKind::StoneBench(_) => {
            let along = to_world(bench_along(prop), 0.0);
            let (long, deep, high) = STONE_BENCH;
            let stone = chunk.made_of(Surface::Marble, Matter::Stone);
            let tile = Surface::Marble.tile_metres();
            let white = [0.86, 0.79, 0.69, 1.0];
            let slab = 0.11;
            let top = Vec3::Y * (high - slab);
            stone.slab(foot + top, along, Vec3::new(long, slab, deep), tile, white);
            for side in [-1.0, 1.0] {
                stone.block(
                    foot + along * (side * (long * 0.5 - 0.15)),
                    along,
                    Vec3::new(0.26, high - slab, deep * 0.94),
                    tile,
                    white,
                );
            }
        }
        PropKind::Basket => {
            // Nobody measured one: a round bin of sheet metal on its foot,
            // with a rim.
            let iron = chunk.surface(Surface::Metal);
            let mut round = |up: f32, radii: (f32, f32), high: f32| {
                iron.post(foot + Vec3::Y * up, radii, high, 10, 1.2, IRON);
            };
            round(0.0, (0.14, 0.19), 0.88);
            round(0.88, (0.2, 0.2), 0.04);
        }
        PropKind::Bench => {
            // It lies where one walks around it.
            let along = to_world(bench_along(prop), 0.0);
            let across = Vec3::new(-along.z, 0.0, along.x);
            let wood = chunk.surface(Surface::Wood);
            let tile = Surface::Wood.tile_metres();
            let brown = [0.42, 0.27, 0.16, 1.0];
            wood.slab(
                foot + Vec3::Y * 0.42,
                along,
                Vec3::new(1.7, 0.06, 0.46),
                tile,
                brown,
            );
            wood.slab(
                foot + Vec3::Y * 0.55 + across * 0.24,
                along,
                Vec3::new(1.7, 0.38, 0.05),
                tile,
                brown,
            );
            let iron = chunk.surface(Surface::Metal);
            for side in [-0.7, 0.7] {
                iron.block(
                    foot + along * side,
                    along,
                    Vec3::new(0.06, 0.42, 0.44),
                    1.2,
                    IRON,
                );
            }
        }
    }
}

/// Builds a wall or a fence, stretch by stretch. Not a hedge: `shrubs` has
/// those.
pub(crate) fn barrier(barrier: &Barrier, world: &mut World) {
    let (_, thickness) = barrier.kind().size();
    let height = barrier.height();
    let mut rng = DetRng::new(barrier.id().0 ^ 0x57_41_4C_4C_53);
    let weathered = rng.range(0.85, 1.0);
    for (a, b) in barrier.line().segments() {
        let length = a.distance(b);
        let direction = (b - a) / length;
        let along = Vec3::new(direction.x, 0.0, -direction.y);
        let middle = (a + b) * 0.5;
        let chunk = world.chunk_at(middle);
        let foot = to_world(middle, 0.0);
        match barrier.kind() {
            BarrierKind::CityWall => {
                let mesh = chunk.surface(Surface::Brick);
                let tile = Surface::Brick.tile_metres();
                let tint = [weathered, weathered * 0.97, weathered * 0.95, 1.0];
                // Thick at the foot, with a walk and battlements on top.
                mesh.block(
                    foot,
                    along,
                    Vec3::new(length + thickness, height, thickness),
                    tile,
                    tint,
                );
                let outer = to_world(
                    middle + Vec2::new(direction.y, -direction.x) * (thickness * 0.5 - 0.25),
                    height,
                );
                mesh.block(
                    outer,
                    along,
                    Vec3::new(length + thickness, 0.9, 0.5),
                    tile,
                    tint,
                );
                let merlons = (length / 2.4).floor() as usize;
                for merlon in 0..merlons {
                    let at = outer
                        + along * ((merlon as f32 + 0.5) * length / merlons as f32 - length * 0.5)
                        + Vec3::Y * 0.9;
                    mesh.block(at, along, Vec3::new(1.2, 0.95, 0.5), tile, tint);
                }
            }
            BarrierKind::Wall => {
                let mesh = chunk.surface(Surface::Brick);
                mesh.block(
                    foot,
                    along,
                    Vec3::new(length + thickness, height, thickness),
                    Surface::Brick.tile_metres(),
                    [weathered; 4],
                );
                chunk.surface(Surface::Stone).slab(
                    foot + Vec3::Y * height,
                    along,
                    Vec3::new(length + thickness, 0.07, thickness + 0.1),
                    Surface::Stone.tile_metres(),
                    PALE_STONE,
                );
            }
            BarrierKind::Fence => {
                let mesh = chunk.surface(Surface::Metal);
                for rail in [0.25, height - 0.08] {
                    mesh.slab(
                        foot + Vec3::Y * rail,
                        along,
                        Vec3::new(length, 0.04, 0.03),
                        1.2,
                        IRON,
                    );
                }
                let bars = ((length / 0.14).round() as usize).clamp(1, 4000);
                for bar in 0..bars {
                    let at =
                        foot + along * ((bar as f32 + 0.5) * length / bars as f32 - length * 0.5);
                    mesh.block(at, along, Vec3::new(0.018, height, 0.018), 1.2, IRON);
                }
            }
            // Leaves, and not a box: `shrubs` has them.
            BarrierKind::Hedge | BarrierKind::Chain => {}
        }
    }
}

/// The cast-iron foot of a lamp and its pole up to `top`: a turned base, a
/// fluted stem, two rings.
fn cast_iron_pole(at: Vec2, top: f32, chunk: &mut Chunk) {
    let mesh = chunk.surface(Surface::Metal);
    let profile = [
        (0.2, 0.0),
        (0.2, 0.1),
        (0.15, 0.14),
        (0.15, 0.42),
        (0.11, 0.62),
        (0.12, 0.68),
        (0.085, 0.76),
        (0.075, 1.25),
        (0.095, 1.3),
        (0.055, 1.38),
        (0.045, top * 0.62),
        (0.065, top * 0.62 + 0.05),
        (0.04, top * 0.62 + 0.1),
        (0.032, top),
        (0.0, top + 0.03),
    ];
    let ring = around(Vec2::X, 10, 0.0);
    sweep(mesh, at, &ring, &profile, Shading::Round, IRON);
    // The slab of pale stone it stands on.
    let slab = [(0.33, 0.0), (0.33, 0.04), (0.0, 0.045)];
    let ring = around(Vec2::X, 16, 0.0);
    let stone = chunk.made_of(Surface::Marble, Matter::Paving);
    sweep(stone, at, &ring, &slab, Shading::Flat, PALE_STONE);
}

/// A tall lamp with an arm for each hand it has, one way or the other: it
/// goes up beside the stem, bends over like a crook and carries a lamp under
/// a wide hat.
fn crook_lamp(at: Vec2, high: f32, bearing: u16, hands: &[f32], chunk: &mut Chunk) {
    const REACH: f32 = TWIN_LAMP.0;
    cast_iron_pole(at, high, chunk);
    let (east, north) = sin_cos(f32::from(bearing).to_radians());
    let along = Vec2::new(east, north);
    let bend = high - 0.42;
    for &hand in hands {
        let point = |out: f32, up: f32| to_world(at + along * out * hand, up);
        // The arm: out of the stem, then half a circle over the lamp.
        let radius = REACH * 0.36;
        let mut path = vec![
            point(0.03, high - 1.25),
            point(0.12, high - 0.95),
            point(REACH - 2.0 * radius - 0.08, bend - 0.12),
        ];
        path.extend((0..=8_u8).map(|step| {
            let (sin, cos) = sin_cos(core::f32::consts::PI * (1.0 - f32::from(step) / 8.0));
            point(REACH - radius + radius * cos, bend + radius * sin)
        }));
        path.push(point(REACH, bend - 0.2));
        let mesh = chunk.surface(Surface::Metal);
        for pair in path.windows(2) {
            bar(mesh, pair[0], pair[1], (0.02, 0.02), 6, IRON);
        }
        hat(at + along * REACH * hand, bend - 0.52, 0.27, chunk);
    }
}

/// A tall mast with a crown of six floodlights that look out and down.
fn light_tower(at: Vec2, high: f32, chunk: &mut Chunk) {
    let mesh = chunk.surface(Surface::Metal);
    let tile = Surface::Metal.tile_metres();
    mesh.post(to_world(at, 0.0), (0.24, 0.09), high, 10, tile, ZINC);
    let ring = high - 0.35;
    let spokes = around(Vec2::X, 6, 0.0);
    for spoke in &spokes {
        let point = |out: f32, up: f32| to_world(at + *spoke * out, up);
        let mesh = chunk.surface(Surface::Metal);
        bar(
            mesh,
            point(0.05, ring),
            point(0.75, ring),
            (0.03, 0.03),
            5,
            ZINC,
        );
        bar(
            mesh,
            point(0.6, ring + 0.1),
            point(0.95, ring - 0.2),
            (0.12, 0.2),
            6,
            ZINC,
        );
        let glass = chunk.surface(Surface::Glass);
        let warm = [1.0, 0.82, 0.55, 1.0];
        bar(
            glass,
            point(0.97, ring - 0.21),
            point(0.94, ring - 0.19),
            (0.0, 0.19),
            6,
            warm,
        );
    }
}

/// A lamp with its light on top, under a wide hat, in a cage of four bars.
fn lantern(at: Vec2, high: f32, chunk: &mut Chunk) {
    cast_iron_pole(at, high - 0.78, chunk);
    let low = high - 0.74;
    let mesh = chunk.surface(Surface::Metal);
    for spoke in around(Vec2::X, 4, 0.4) {
        let point = |out: f32, up: f32| to_world(at + spoke * out, low + up);
        let path = [point(0.03, -0.04), point(0.12, 0.06), point(0.19, 0.36)];
        for pair in path.windows(2) {
            bar(mesh, pair[0], pair[1], (0.014, 0.014), 5, IRON);
        }
    }
    hat(at, high - 0.36, 0.31, chunk);
}

/// The lamp itself: a hat of iron like a bell with a wide brim, its knob, and
/// the pale glass under it. `brim` is the height of its edge.
fn hat(at: Vec2, brim: f32, wide: f32, chunk: &mut Chunk) {
    let ring = around(Vec2::X, 14, 0.0);
    let profile = [
        (wide * 0.5, brim + 0.03),
        (wide, brim),
        (wide * 0.97, brim + 0.025),
        (wide * 0.6, brim + 0.11),
        (wide * 0.46, brim + 0.17),
        (wide * 0.42, brim + 0.27),
        (wide * 0.2, brim + 0.32),
        (wide * 0.2, brim + 0.35),
        (0.0, brim + 0.36),
    ];
    let mesh = chunk.surface(Surface::Metal);
    sweep(mesh, at, &ring, &profile, Shading::Round, IRON);
    let bulb = [
        (0.0, brim - 0.1),
        (wide * 0.26, brim - 0.08),
        (wide * 0.42, brim),
        (wide * 0.5, brim + 0.03),
    ];
    let glass = chunk.made_of(Surface::Plaster, Matter::Glass);
    sweep(
        glass,
        at,
        &ring,
        &bulb,
        Shading::Round,
        [0.8, 0.79, 0.72, 1.0],
    );
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{City, ElementId};
    use rimini_domain::fixtures;
    use rimini_domain::tree::Tree;

    use super::*;

    #[test]
    fn every_prop_stands_on_the_ground_where_the_map_says() {
        for (index, kind) in [
            PropKind::Lamp,
            PropKind::TwinLamp(62, 50),
            PropKind::HookLamp(62, 50),
            PropKind::Lantern(46),
            PropKind::CarriageLamp(41),
            PropKind::Mast(Mast::new(12.0, 57.0).expect("a pole")),
            PropKind::Pole(65),
            PropKind::LightTower(150),
            PropKind::Fountain,
            PropKind::Bench,
            PropKind::StoneBench(54),
            PropKind::Basket,
            PropKind::Pillar(35),
        ]
        .into_iter()
        .enumerate()
        {
            let at = Vec2::new(40.0, -25.0);
            let mut chunk = Chunk::default();
            prop(
                &Prop {
                    id: ElementId(index as u64 + 1),
                    kind,
                    at,
                },
                &mut chunk,
            );
            assert!(chunk.triangle_count() > 20, "{kind:?}");
            let (mut low, mut high, mut reach) = (f32::INFINITY, f32::NEG_INFINITY, 0.0_f32);
            for (_, mesh) in chunk.surfaces() {
                for position in &mesh.positions {
                    low = low.min(position[1]);
                    high = high.max(position[1]);
                    reach = reach.max(Vec2::new(position[0] - at.x, -position[2] - at.y).length());
                    assert!(position.iter().all(|value| value.is_finite()));
                }
            }
            let (tallest, widest) = match kind {
                // Planted, not built here: `trees` has its own tests.
                PropKind::Tree(_) | PropKind::Bollard(_) | PropKind::Planter(_) => (0.0, 0.0),
                PropKind::Lamp => (4.6, 0.4),
                PropKind::TwinLamp(..) | PropKind::HookLamp(..) => (6.3, 1.25),
                PropKind::Lantern(_) => (4.65, 0.4),
                PropKind::CarriageLamp(_) => (4.15, 0.4),
                PropKind::Mast(mast) => {
                    // Its head hangs over the side it was told to.
                    let head = at + mast.towards() * Mast::ARM;
                    let over = chunk.surfaces().any(|(_, mesh)| {
                        mesh.positions
                            .iter()
                            .any(|p| p[1] > 11.5 && Vec2::new(p[0], -p[2]).distance(head) < 0.5)
                    });
                    assert!(over && high > 11.9);
                    (12.0, 1.7)
                }
                PropKind::Pole(_) => (6.55, 0.2),
                PropKind::LightTower(_) => (15.1, 1.2),
                PropKind::Fountain => (3.0, 2.6),
                PropKind::Bench | PropKind::StoneBench(_) => (1.0, 1.05),
                PropKind::Basket => (0.93, 0.21),
                PropKind::Pillar(_) => (4.0, 0.5),
            };
            assert!(
                low.abs() < 1e-4 && high <= tallest && high > 0.4 && reach <= widest,
                "{kind:?}: {low}..{high}, {reach} m wide"
            );
        }
        // A tree is not built here: it would come out twice.
        let tree = Prop {
            id: ElementId(9),
            kind: PropKind::Tree(Tree::guessed(1)),
            at: Vec2::ZERO,
        };
        let mut nothing = Chunk::default();
        prop(&tree, &mut nothing);
        assert_eq!(nothing.triangle_count(), 0);
    }

    #[test]
    fn walls_are_as_high_as_the_map_says_and_the_town_wall_has_battlements() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        let built = |wall: &&Barrier| wall.kind() != BarrierKind::Hedge;
        for wall in city.barriers().iter().filter(built) {
            let mut world = World::default();
            barrier(wall, &mut world);
            let top = world
                .chunks()
                .flat_map(|(_, chunk)| {
                    chunk
                        .surfaces()
                        .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| p[1]))
                        .collect::<Vec<_>>()
                })
                .fold(f32::NEG_INFINITY, f32::max);
            let extra = if wall.kind() == BarrierKind::CityWall {
                1.85
            } else {
                0.0
            };
            assert!(
                (top - (wall.height() + extra)).abs() < 0.08,
                "{:?}: {top}",
                wall.kind()
            );
        }
    }
}
