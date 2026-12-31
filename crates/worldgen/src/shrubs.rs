//! Hedges and shrubs: a mass of leaves up to a height, over a piece of ground.
//!
//! Made like the crowns of the trees (`docs/adr/0014`): sprays of leaves with
//! their outline cut out ([`Surface::Fronds`]), laid close together on what
//! they clothe. A clipped hedge has a dark body a hand inside its leaves, so
//! that nobody sees through it; bushes and tufts are full enough by
//! themselves. They are drawn as plain triangles and not as repeated models:
//! a hedge bends with its path and lies on its slope, and the whole town has
//! less than a kilometre of them.
//!
//! What it costs: the test `a_hedge_costs_what_it_is_said_to` keeps the
//! numbers true. Built on level ground: whoever calls lifts every corner to
//! the ground under it.

use core::f32::consts::TAU;

use glam::{Vec2, Vec3};
use rimini_domain::barrier::BarrierMake;
use rimini_domain::city::{Barrier, Colour};
use rimini_domain::math::{to_plan, to_world};
use rimini_domain::matter::Matter;
use rimini_domain::planter::{Growth, Planter};
use rimini_domain::rng::DetRng;
use rimini_domain::shrubs::{ShrubHabit, Shrubs};
use rimini_domain::terrain::Terrain;
use rimini_materials::{Frame, SPRAY_MEAN, Spray};

use crate::Detail;
use crate::mesh::{Chunk, Surface, Tint, World, shade, tint};
use crate::patina::noise::noise;
use crate::plan::{Region, Ring, area, grown, region_of, triangles, union};
use crate::relief;
use crate::trees::leaf_tint;

/// The green of a hedge, of bushes, and the grey green of lavender and the
/// like, picked on screen, where nobody saw the colour.
const HEDGE: Colour = Colour([62, 86, 42]);
const BUSHES: Colour = Colour([70, 98, 46]);
const TUFTS: Colour = Colour([112, 124, 82]);

/// How far inside the leaves the body of a hedge is, in metres: less where
/// the hedge is so thin that nothing would be left.
const INSIDE: [f32; 3] = [0.12, 0.07, 0.03];
/// How far under the ground that body goes: the ground at its two faces is
/// not as high as under its line.
const FOOT: f32 = 0.25;
/// How light that body is, and its top: it is seen between the leaves.
const WITHIN: (f32, f32) = (0.42, 0.6);

/// How large the sprays of a hedge are (half their side) and how far apart,
/// in metres.
fn sprays(detail: Detail) -> (f32, f32) {
    match detail {
        Detail::Full => (0.24, 0.27),
        Detail::Light => (0.27, 0.29),
    }
}

/// A spray in its place: the middle of the card, half its height as a
/// vector towards its tip, and the way it faces; the way the mass of leaves
/// faces there, which is what the light sees; how light it is at its foot
/// and at its tip.
pub(crate) struct Sprig {
    pub(crate) middle: Vec3,
    pub(crate) up: Vec3,
    pub(crate) face: Vec3,
    pub(crate) mass: Vec3,
    pub(crate) light: (f32, f32),
}

/// Leaves of one kind and one green.
pub(crate) struct Leaves {
    spray: Spray,
    tint: Tint,
}

impl Leaves {
    /// A spray in a green picked on screen, each mass its own shade of it.
    pub(crate) fn new(spray: Spray, green: Colour, rng: &mut DetRng) -> Self {
        let (tone, warm) = (rng.range(0.9, 1.1), rng.range(-0.05, 0.05));
        let [red, green, blue, opaque] = shade(tint(green), tone / SPRAY_MEAN);
        Self {
            spray,
            tint: [red * (1.0 + warm), green, blue * (1.0 - warm), opaque],
        }
    }

    /// Adds a spray: two triangles, their front the way the card faces. Half
    /// of them are mirrored: two pictures look like four.
    fn lay(&self, sprig: &Sprig, rng: &mut DetRng, world: &mut World) {
        self.lay_in(sprig, rng, world.chunk_at(to_plan(sprig.middle)));
    }

    /// The same, into a chunk one has in hand.
    fn lay_in(&self, sprig: &Sprig, rng: &mut DetRng, chunk: &mut Chunk) {
        self.lay_slim(sprig, 1.0, rng, chunk);
    }

    /// The same, as wide as a part of its height.
    pub(crate) fn lay_slim(&self, sprig: &Sprig, slim: f32, rng: &mut DetRng, chunk: &mut Chunk) {
        let frames = self.spray.frames();
        let frame: Frame = frames[rng.below(frames.len() as u32) as usize % frames.len()];
        let hand = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
        let across = sprig.up.cross(sprig.face).normalize_or(Vec3::X);
        let right = across * (sprig.up.length() * slim);
        // Now and then a spray of this year's leaves, paler.
        let young = if rng.unit() < 0.12 { 1.3 } else { 1.0 };
        let tone = rng.range(0.84, 1.12) * young;
        let mesh = chunk.surface(Surface::Fronds);
        // A little inside the picture, or its edge would show the next one.
        let on = |side: f32| 0.5 + 0.488 * side;
        let made = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(side, end)| {
            let light = if end < 0.0 {
                sprig.light.0
            } else {
                sprig.light.1
            };
            mesh.vertex_along(
                sprig.middle + right * side + sprig.up * end,
                (sprig.mass, right * hand),
                Vec2::from(frame.at(on(side * hand), on(-end))),
                shade(self.tint, light * tone),
            )
        });
        mesh.face(made[0], made[1], made[2]);
        mesh.face(made[0], made[2], made[3]);
    }
}

/// Any direction, not of unit length: added to one, it strays from it.
fn any(rng: &mut DetRng) -> Vec3 {
    let mut one = || rng.range(-1.0, 1.0);
    Vec3::new(one(), one(), one())
}

/// The light that reaches the side of a hedge at a part of its height: the
/// foot is in the shade of what is above it.
fn on_the_side(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    0.5 + 0.5 * part * (2.0 - part)
}

/// A hedge along a line: as long, as thick and as high as it stops who
/// walks, stretch by stretch.
pub(crate) fn hedge(barrier: &Barrier, terrain: &Terrain, detail: Detail, world: &mut World) {
    let half = barrier.thickness() * 0.5;
    let stretches: Vec<Region> = barrier
        .line()
        .segments()
        .map(|(a, b)| {
            let along = (b - a).normalize_or(Vec2::X) * half;
            let aside = along.perp();
            let (a, b) = (a - along, b + along);
            let corners = [a - aside, b - aside, b + aside, a + aside];
            vec![corners.map(|corner| corner.to_array()).to_vec()]
        })
        .collect();
    let mut rng = DetRng::new(barrier.id().0 ^ 0x48_45_44_47_45);
    let colour = barrier.make().and_then(BarrierMake::colour);
    let ground = union(&stretches);
    let height = barrier.height();
    clipped(
        (&ground, height, colour.unwrap_or(HEDGE)),
        (terrain, detail),
        &mut rng,
        world,
    );
}

/// A mass of shrubs, as it grows.
pub(crate) fn mass(shrubs: &Shrubs, terrain: &Terrain, detail: Detail, world: &mut World) {
    let mut rng = DetRng::new(shrubs.id().0 ^ 0x53_48_52_55_42);
    let ground = vec![region_of(shrubs.outline(), &[])];
    let (height, colour) = (shrubs.height(), shrubs.colour());
    match shrubs.habit() {
        ShrubHabit::Clipped => clipped(
            (&ground, height, colour.unwrap_or(HEDGE)),
            (terrain, detail),
            &mut rng,
            world,
        ),
        ShrubHabit::Loose => {
            let leaves = Leaves::new(Spray::Broadleaf, colour.unwrap_or(BUSHES), &mut rng);
            let wide = (height * 1.25).clamp(0.45, 1.3);
            // First all around, for there one is stopped; then what is left.
            let around = lined(&ground, wide * 0.75, wide * 0.22);
            let inside = scattered(&ground, wide * 0.75, wide * 0.8, &mut rng);
            for place in around.into_iter().chain(inside) {
                bush(place, (wide, height), &leaves, &mut rng, world);
            }
        }
        ShrubHabit::Tufts => {
            let leaves = Leaves::new(Spray::Pine, colour.unwrap_or(TUFTS), &mut rng);
            let apart = (height * 0.7).clamp(0.22, 0.5);
            for place in scattered(&ground, apart, apart * 0.3, &mut rng) {
                tuft((place, 0.0), height, &leaves, &mut rng, world);
            }
        }
        ShrubHabit::Climbing => climbing(
            (&ground, height, colour.unwrap_or(HEDGE)),
            terrain,
            &mut rng,
            world,
        ),
        // They are not on the ground: see `algae`.
        ShrubHabit::Algae => {}
    }
}

/// Whether a point is on the ground of some regions.
fn covers(regions: &[Region], point: Vec2) -> bool {
    let crossed = |ring: &Ring| {
        let edges = ring.iter().zip(ring.iter().cycle().skip(1));
        edges
            .filter(|(a, b)| {
                (a[1] > point.y) != (b[1] > point.y)
                    && point.x < (b[0] - a[0]) * (point.y - a[1]) / (b[1] - a[1]) + a[0]
            })
            .count()
    };
    regions.iter().flatten().map(crossed).sum::<usize>() % 2 == 1
}

/// Places along the edge of some ground, so far apart at most and so far
/// inside.
fn lined(ground: &[Region], apart: f32, inside: f32) -> Vec<Vec2> {
    let mut places = Vec::new();
    for ring in grown(ground, -inside).iter().flatten() {
        let around: f32 = edges(ring).map(|(a, b)| a.distance(b)).sum();
        let step = around / (around / apart).ceil().max(1.0);
        let mut next = 0.0;
        for (a, b) in edges(ring) {
            let long = a.distance(b);
            while next < long {
                places.push(a.lerp(b, next / long));
                next += step;
            }
            next -= long;
        }
    }
    places
}

/// Places on some ground, about so far apart and at least so far from its
/// edge, none in line with the next.
pub(crate) fn scattered(ground: &[Region], apart: f32, inside: f32, rng: &mut DetRng) -> Vec<Vec2> {
    let within = grown(ground, -inside);
    let points = || within.iter().flatten().flatten();
    let least = |axis: usize| points().map(|p| p[axis]).fold(f32::INFINITY, f32::min);
    let most = |axis: usize| points().map(|p| p[axis]).fold(f32::NEG_INFINITY, f32::max);
    if within.is_empty() {
        return Vec::new();
    }
    let from = Vec2::new(least(0), least(1));
    let size = Vec2::new(most(0), most(1)) - from;
    let (columns, rows) = (
        (size.x / apart).ceil() as u32 + 1,
        (size.y / apart).ceil() as u32 + 1,
    );
    let mut places = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let shift = if row % 2 == 0 { 0.0 } else { 0.5 };
            let step = Vec2::new(
                column as f32 + shift + rng.range(-0.45, 0.45),
                row as f32 + rng.range(-0.45, 0.45),
            );
            let place = from + step * apart;
            if covers(&within, place) {
                places.push(place);
            }
        }
    }
    // What grows in a pot: too small for the grid, and still there.
    if places.is_empty() {
        places.push(from + size * 0.5);
    }
    places
}

/// A clipped mass: a dark body, leaves close together on its sides and on
/// its level top, here and there a shoot nobody has clipped yet.
fn clipped(
    (ground, height, colour): (&[Region], f32, Colour),
    (terrain, detail): (&Terrain, Detail),
    rng: &mut DetRng,
    world: &mut World,
) {
    body(ground, height, colour, terrain, world);
    let leaves = Leaves::new(Spray::HolmOak, colour, rng);
    let (half, apart) = sprays(detail);
    // A low hedge has smaller sprays, or they would stand over it.
    let half = half.min(height * 0.42);
    let apart = apart.min(height * 0.62);
    for ring in ground.iter().flatten() {
        side(ring, height, (half, apart), &leaves, rng, world);
    }
    for place in scattered(ground, apart, half * 0.3, rng) {
        let shoot = rng.unit() < 0.22;
        let (middle, up, face) = if shoot {
            let up = (Vec3::Y + any(rng) * 0.4).normalize_or(Vec3::Y);
            (height - half * 0.15, up * half * 0.55, any(rng))
        } else {
            let face = (Vec3::Y + any(rng) * 0.35).normalize_or(Vec3::Y);
            let grows = any(rng);
            let tip = (grows - face * grows.dot(face)).normalize_or(Vec3::X);
            (height - half * rng.range(0.22, 0.4), tip * half, face)
        };
        let light = if shoot { (0.95, 1.1) } else { (1.0, 1.0) };
        let sprig = Sprig {
            middle: to_world(place, middle),
            up,
            face,
            mass: Vec3::Y + any(rng) * 0.2,
            light,
        };
        leaves.lay(&sprig, rng, world);
    }
}

/// Leaves on a wall: small sprays flat on what is under them, closer
/// together than those of a hedge, up to a top that is nowhere as high as
/// beside it. The side that is against the wall has none.
fn climbing(
    (ground, height, colour): (&[Region], f32, Colour),
    terrain: &Terrain,
    rng: &mut DetRng,
    world: &mut World,
) {
    /// Half the side of a spray, and how far apart they are.
    const SMALL: (f32, f32) = (0.14, 0.18);
    /// How much higher than its mean the top goes, and over what length.
    const RAGGED: (f32, f32) = (0.22, 0.9);
    /// How far out of its strip the leaves are: its body is as thin.
    const OUT: f32 = 0.07;
    /// How much higher the ground is behind a side that is against a wall.
    const HELD: f32 = 0.8;
    let leaves = Leaves::new(Spray::Broadleaf, colour, rng);
    body(
        ground,
        height * (1.0 - RAGGED.0) - SMALL.0,
        colour,
        terrain,
        world,
    );
    let seed = u64::from(rng.next_u32());
    let (half, apart) = SMALL;
    for (a, b) in ground.iter().flatten().flat_map(edges) {
        let long = a.distance(b);
        let along = (b - a) / long.max(1e-4);
        let out = -along.perp();
        let middle = a.midpoint(b);
        let against = [0.15, 0.4, 0.7].iter().any(|far| {
            terrain.height_at(middle + out * *far) > terrain.height_at(middle - out * 0.05) + HELD
        });
        if against {
            continue;
        }
        for column in 0..(long / apart).round().max(1.0) as u32 {
            let there = (column as f32 + rng.unit()) * apart;
            let at = a + along * there.min(long);
            let place = Vec3::new(at.x, at.y, 0.0);
            let high = noise(seed, place, RAGGED.1) * 0.7 + noise(seed ^ 1, place, 0.3) * 0.3;
            let top = height * (1.0 + (high - 0.6) * 2.0 * RAGGED.0);
            for row in 0..(top / apart).round().max(1.0) as u32 {
                let up = (row as f32 + rng.unit()) * apart;
                let foot = to_world(at, up.clamp(half * 0.5, top));
                let away = to_world(out, 0.0);
                let sprig = on_a_side(foot + away * OUT, away, (up, top), half, rng);
                leaves.lay(&sprig, rng, world);
            }
        }
    }
}

/// The dark body of a clipped mass, a hand inside its leaves.
fn body(ground: &[Region], height: f32, colour: Colour, terrain: &Terrain, world: &mut World) {
    let whole = area(ground);
    let inner = INSIDE
        .iter()
        .map(|inside| grown(ground, -inside))
        .find(|inner| area(inner) > whole * 0.35);
    let Some(inner) = inner else {
        return;
    };
    let top = height - INSIDE[0].min(height * 0.2);
    // The leaves in there are as small as those of the sprays before them.
    let tile = Surface::Foliage.tile_metres() * 0.4;
    let green = leaf_tint(colour.0, 1.0);
    for ring in inner.iter().flatten() {
        for (from, to) in edges(ring) {
            for pair in relief::along(terrain, from, to).windows(2) {
                let Some(along) = (pair[1] - pair[0]).try_normalize() else {
                    continue;
                };
                let corner = |point: Vec2, up: f32| to_world(point, up);
                world
                    .chunk_at(pair[0].midpoint(pair[1]))
                    .surface(Surface::Foliage)
                    .quad_mapped(
                        [
                            corner(pair[0], -FOOT),
                            corner(pair[1], -FOOT),
                            corner(pair[1], top),
                            corner(pair[0], top),
                        ],
                        to_world(along, 0.0),
                        -Vec3::Y,
                        tile,
                        shade(green, WITHIN.0),
                    );
            }
        }
    }
    let (points, indices) = triangles(&inner);
    let lid: Vec<[Vec2; 3]> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|[a, b, c]| {
            let point = |index: &u32| points.get(*index as usize).copied();
            Some([point(a)?, point(b)?, point(c)?])
        })
        .collect();
    let lid = if terrain.is_flat() {
        lid
    } else {
        relief::on_the_lattice(terrain, &lid)
    };
    for corners in lid {
        let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
        world
            .chunk_at(middle)
            .surface(Surface::Foliage)
            .triangle_mapped(
                corners.map(|corner| to_world(corner, top)),
                Vec3::X,
                Vec3::Z,
                tile,
                shade(green, WITHIN.1),
            );
    }
}

/// The edges of a ring, in metres on the plan.
fn edges(ring: &Ring) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    let next = ring.iter().cycle().skip(1);
    ring.iter()
        .zip(next)
        .map(|(a, b)| (Vec2::from(*a), Vec2::from(*b)))
}

/// Clothes the side of a mass along a ring that has the open air on its
/// right: rows of sprays, one over the other like tiles the other way up.
fn side(
    ring: &Ring,
    height: f32,
    (half, apart): (f32, f32),
    leaves: &Leaves,
    rng: &mut DetRng,
    world: &mut World,
) {
    let around: f32 = edges(ring).map(|(a, b)| a.distance(b)).sum();
    let columns = (around / apart).round().max(3.0);
    let rows = (height / apart).round().max(1.0);
    for row in 0..rows as u32 {
        let shift = if row % 2 == 0 { 0.25 } else { 0.75 };
        let mut stops = (0..columns as u32)
            .map(|column| (column as f32 + shift + rng.range(-0.25, 0.25)) / columns * around)
            .collect::<Vec<_>>()
            .into_iter()
            .peekable();
        let mut walked = 0.0;
        for (a, b) in edges(ring) {
            let long = a.distance(b);
            let along = (b - a) / long.max(1e-4);
            let out = to_world(-along.perp(), 0.0);
            while let Some(stop) = stops.next_if(|stop| *stop <= walked + long) {
                let part = (row as f32 + 0.5 + rng.range(-0.25, 0.25)) / rows;
                // The highest reach the top and not over it.
                let up = (part * height).clamp(half * 0.6, (height - half * 0.8).max(half * 0.6));
                let foot = to_world(a + along * (stop - walked), up);
                leaves.lay(&on_a_side(foot, out, (up, height), half, rng), rng, world);
            }
            walked += long;
        }
    }
}

/// A spray on the side of a hedge that faces `out`: most lie on it, one in
/// five stands out from it.
fn on_a_side(at: Vec3, out: Vec3, (up, height): (f32, f32), half: f32, rng: &mut DetRng) -> Sprig {
    let part = up / height;
    let sticks_out = rng.unit() < 0.2;
    let (middle, tip, face, half) = if sticks_out {
        let tip = out * 0.8 + Vec3::Y * 0.7 + any(rng) * 0.4;
        (at - out * 0.05, tip, any(rng), half * 0.62)
    } else {
        let face = (out + any(rng) * 0.42).normalize_or(out);
        let grows = Vec3::Y * 0.9 + any(rng) * 0.8;
        let tip = grows - face * grows.dot(face);
        (at - out * rng.range(0.0, 0.07), tip, face, half)
    };
    let tall = half / height;
    Sprig {
        middle,
        up: tip.normalize_or(Vec3::Y) * half,
        face,
        // It looks out, and up the more the nearer it is to the top.
        mass: out + Vec3::Y * (0.2 + 0.7 * part * part) + any(rng) * 0.15,
        light: (on_the_side(part - tall), on_the_side(part + tall)),
    }
}

/// A bush: sprays that stand up from its foot and lean out, others over
/// them like a dome.
fn bush(at: Vec2, (wide, tall): (f32, f32), leaves: &Leaves, rng: &mut DetRng, world: &mut World) {
    let tall = tall * rng.range(0.72, 1.0);
    let reach = wide * 0.5 * rng.range(0.9, 1.15);
    let start = rng.range(0.0, TAU);
    for number in 0..6_u32 {
        let low = number < 3;
        let turn = start + (number as f32 + if low { 0.0 } else { 0.5 }) * TAU / 3.0;
        let (sin, cos) = (turn + rng.range(-0.3, 0.3)).sin_cos();
        let out = Vec3::new(cos, 0.0, sin);
        let sprig = if low {
            let half = (tall * 0.52).min(reach * 1.1);
            Sprig {
                middle: to_world(at, half * 0.86) + out * reach * 0.45,
                up: (Vec3::Y + out * 0.35 + any(rng) * 0.15).normalize_or(Vec3::Y) * half,
                face: out,
                mass: out + Vec3::Y * 0.5,
                light: (0.42, 0.92),
            }
        } else {
            let half = (tall * 0.42).min(reach * 0.85);
            let face = (Vec3::Y + out * 0.55 + any(rng) * 0.25).normalize_or(Vec3::Y);
            Sprig {
                middle: to_world(at, tall - half * 0.42) + out * reach * 0.42,
                up: (out - face * out.dot(face)).normalize_or(Vec3::X) * half,
                face,
                mass: Vec3::Y + out * 0.45,
                light: (1.0, 0.88),
            }
        };
        leaves.lay(&sprig, rng, world);
    }
}

/// The green of what grows out of old walls: pellitory, capers, ivy.
const ON_WALLS: Colour = Colour([74, 92, 44]);

/// The straw colour of a plant that died where it grew.
const DRY: Colour = Colour([128, 104, 72]);

/// A tuft that grows out of a joint of an old wall, green or dry: see
/// [`on_a_wall`].
pub(crate) fn out_of_a_joint(
    at: Vec3,
    out: Vec3,
    size: (f32, f32),
    dry: bool,
    seed: u64,
    world: &mut World,
) {
    let colour = if dry { DRY } else { ON_WALLS };
    tuft_on_a_wall(at, out, size, colour, seed, world);
}

/// A tuft that grows out of a wall and hangs from it: `at` is its middle on
/// the wall, `out` the way the wall looks, then how wide and tall it is.
pub(crate) fn on_a_wall(at: Vec3, out: Vec3, size: (f32, f32), seed: u64, world: &mut World) {
    tuft_on_a_wall(at, out, size, ON_WALLS, seed, world);
}

fn tuft_on_a_wall(
    at: Vec3,
    out: Vec3,
    (wide, tall): (f32, f32),
    colour: Colour,
    seed: u64,
    world: &mut World,
) {
    let mut rng = DetRng::new(seed ^ 0x57_41_4C_4C_53);
    let leaves = Leaves::new(Spray::Broadleaf, colour, &mut rng);
    let along = Vec3::Y.cross(out).normalize_or(Vec3::X);
    // As large as the smaller side takes, as many as cover the tuft.
    let half = (wide.min(tall) * 0.42).clamp(0.16, 0.4);
    let count = (wide * tall / (half * half) * 0.8).ceil().clamp(3.0, 40.0) as u32;
    for _ in 0..count {
        // More of them near the middle, and lower ones hang farther out.
        let (x, y) = (
            (rng.unit() + rng.unit() - 1.0) * (wide * 0.5 - half * 0.5).max(0.0),
            (rng.unit() + rng.unit() - 1.0) * (tall * 0.5 - half * 0.5).max(0.0),
        );
        let away = half * rng.range(0.25, 0.75);
        let face = (out + Vec3::Y * 0.3 + any(&mut rng) * 0.5).normalize_or(out);
        let tip = -Vec3::Y * 0.8 + along * rng.range(-0.9, 0.9) + out * 0.3;
        let up = (tip - face * tip.dot(face)).normalize_or(Vec3::Y) * half;
        let sprig = Sprig {
            middle: at + along * x + Vec3::Y * y + out * away,
            up,
            face,
            mass: out + Vec3::Y * 0.6,
            light: (1.0, 0.62),
        };
        leaves.lay(&sprig, &mut rng, world);
    }
}

/// Grass that grew by itself where a wall broke: blades from one foot, some
/// up and some hanging over, so wide and so tall.
pub(crate) fn wild(
    at: Vec3,
    (wide, tall): (f32, f32),
    colour: Colour,
    seed: u64,
    chunk: &mut Chunk,
) {
    /// How wide a blade is at its foot, in metres.
    const BLADE: f32 = 0.011;
    let mut rng = DetRng::new(seed ^ 0x57_49_4C_44);
    let green = tint(colour);
    let mesh = chunk.made_of(Surface::Plaster, Matter::Foliage);
    for _ in 0..(wide * 110.0).clamp(12.0, 70.0) as u32 {
        let (sin, cos) = (TAU * rng.unit()).sin_cos();
        let away = Vec3::new(cos, 0.0, sin);
        let foot = at + away * wide * 0.5 * rng.unit() * rng.unit() - Vec3::Y * 0.02;
        let high = tall * rng.range(0.4, 1.0);
        let bend = high * rng.range(0.1, 0.75);
        let half_way = foot + Vec3::Y * high * 0.62 + away * bend * 0.35;
        let tip = foot + Vec3::Y * high * rng.range(0.75, 1.0) + away * bend;
        let side = Vec3::new(-sin, 0.0, cos) * BLADE * rng.range(0.6, 1.2);
        let own = shade(green, rng.range(0.7, 1.25));
        let normal = (Vec3::Y + away * 0.5).normalize_or(Vec3::Y);
        let points = [
            (foot - side, 0.55),
            (foot + side, 0.55),
            (half_way + side * 0.7, 0.9),
            (half_way - side * 0.7, 0.9),
            (tip, 1.1),
        ];
        let made = points.map(|(place, light)| {
            mesh.vertex_along(place, (normal, away), Vec2::ZERO, shade(own, light))
        });
        let [a, b, c, d, e] = made;
        // Seen from both sides.
        for [a, b, c] in [[a, b, c], [a, c, d], [d, c, e]] {
            mesh.face(a, b, c);
            mesh.face(a, c, b);
        }
    }
}

/// Grass in a joint between two stones: a few low blades from `at`.
pub(crate) fn in_a_joint(at: Vec3, tall: f32, seed: u64, chunk: &mut Chunk) {
    let mut rng = DetRng::new(seed ^ 0x4A_4F_49_4E_54);
    let leaves = Leaves::new(Spray::Pine, IN_POTS, &mut rng);
    let start = rng.range(0.0, TAU);
    for number in 0..2_u8 {
        let (sin, cos) = (start + TAU * 0.27 * f32::from(number)).sin_cos();
        let half = tall * rng.range(0.5, 0.7);
        let sprig = Sprig {
            middle: at + Vec3::Y * (tall - half),
            up: (Vec3::Y + any(&mut rng) * 0.3).normalize_or(Vec3::Y) * half,
            face: Vec3::new(cos, 0.0, sin),
            mass: Vec3::Y,
            light: (0.6, 1.05),
        };
        leaves.lay_in(&sprig, &mut rng, chunk);
    }
}

/// Grass on the top of an old wall, upright: `at` is its foot.
pub(crate) fn on_a_crest(at: Vec3, tall: f32, seed: u64, world: &mut World) {
    let mut rng = DetRng::new(seed ^ 0x43_52_45_53_54);
    let leaves = Leaves::new(Spray::Pine, TUFTS, &mut rng);
    tuft((to_plan(at), at.y), tall, &leaves, &mut rng, world);
}

/// The green of what people grow in pots.
const IN_POTS: Colour = Colour([66, 96, 44]);

/// What grows in a box on a wall, from `at`, the middle of its top, for
/// `long` metres: leaves that stand up and others that hang over its edge,
/// and among them, where somebody saw them, flowers of a colour.
pub(crate) fn in_a_box(
    at: Vec3,
    (along, out): (Vec3, Vec3),
    long: f32,
    flowers: Option<Colour>,
    seed: u64,
    chunk: &mut Chunk,
) {
    let mut rng = DetRng::new(seed ^ 0x42_4F_58);
    let green = Leaves::new(Spray::Broadleaf, IN_POTS, &mut rng);
    let bloom = flowers.map(|colour| Leaves::new(Spray::Broadleaf, colour, &mut rng));
    let count = (long / 0.045).round().clamp(6.0, 90.0) as u32;
    for number in 0..count {
        let x = (((number as f32 + rng.unit()) / count as f32) - 0.5) * long;
        // Two in three hang over the edge, down as far as they like.
        let hangs = number % 3 != 0;
        let half = rng.range(0.13, 0.22);
        let (middle, tip) = if hangs {
            (
                out * rng.range(0.1, 0.28) - Vec3::Y * rng.range(0.0, 0.46),
                -Vec3::Y + out * 0.4,
            )
        } else {
            (
                out * rng.range(-0.02, 0.1) + Vec3::Y * half * 0.7,
                Vec3::Y + out * 0.35,
            )
        };
        let face = (out + Vec3::Y * 0.4 + any(&mut rng) * 0.5).normalize_or(out);
        let tip = tip + along * rng.range(-0.6, 0.6);
        let sprig = Sprig {
            middle: at + along * x + middle,
            up: (tip - face * tip.dot(face)).normalize_or(Vec3::Y) * half,
            face,
            mass: out + Vec3::Y * 0.8,
            light: (0.95, 1.3),
        };
        // Nearly half are in flower.
        let leaves = bloom.as_ref().filter(|_| number % 7 < 3).unwrap_or(&green);
        leaves.lay_in(&sprig, &mut rng, chunk);
    }
}

/// What grows in a pot, from the middle of its top.
pub(crate) fn in_a_pot(pot: Planter, rim: Vec3, seed: u64, world: &mut World) {
    let mut rng = DetRng::new(seed ^ 0x50_4F_54);
    let leaves = Leaves::new(Spray::Broadleaf, pot.leaves().unwrap_or(IN_POTS), &mut rng);
    let (at, over) = (to_plan(rim), pot.over());
    // A spray may lie past the edge of the cell of its pot.
    let mark = world.mark();
    match pot.growth() {
        Growth::Bush => {
            let wide = (pot.width() * 1.35).max(over * 0.8).min(1.8);
            bush(at, (wide, over / 0.86), &leaves, &mut rng, world);
            bush(at, (wide * 0.8, over * 0.9), &leaves, &mut rng, world);
        }
        Growth::Standard => {
            // A bare stem for half of it, then two bushes for a crown.
            let bare = over * 0.45;
            let bark = world.chunk_at(at).surface(Surface::Bark);
            let foot = to_world(at, 0.0);
            bark.post(
                foot,
                (0.035, 0.022),
                bare + over * 0.15,
                5,
                1.0,
                [0.5, 0.45, 0.38, 1.0],
            );
            let crown = world.mark();
            for part in [1.0, 0.75] {
                let size = (over * 0.62 * part, (over - bare) * part / 0.86);
                bush(at, size, &leaves, &mut rng, world);
            }
            world.lift_since(&crown, &|_| bare);
        }
        Growth::Climber => {
            let count = (over / 0.17).ceil().clamp(3.0, 24.0) as u32;
            for number in 0..count {
                let part = (number as f32 + rng.unit()) / count as f32;
                let turn = rng.range(0.0, TAU);
                let face = Vec3::new(turn.cos(), 0.25, turn.sin()).normalize_or(Vec3::X);
                let half = 0.2 * (1.15 - 0.5 * part);
                let sprig = Sprig {
                    middle: to_world(at, over * part) + face * 0.09,
                    up: (Vec3::Y - face * face.y + any(&mut rng) * 0.4).normalize_or(Vec3::Y)
                        * half,
                    face,
                    mass: face + Vec3::Y * 0.4,
                    light: (0.7, 1.0),
                };
                leaves.lay(&sprig, &mut rng, world);
            }
        }
    }
    world.lift_since(&mark, &|_| rim.y);
}

/// An upright tuft on a place at a height: two sprays across each other.
fn tuft((at, foot): (Vec2, f32), tall: f32, leaves: &Leaves, rng: &mut DetRng, world: &mut World) {
    // The bare foot of the brush is under the ground.
    let half = tall * 0.62 * rng.range(0.78, 1.0);
    let turn = rng.range(0.0, TAU);
    for quarter in [0.0, 0.25] {
        let (sin, cos) = (turn + quarter * TAU).sin_cos();
        let face = Vec3::new(cos, 0.0, sin);
        let sprig = Sprig {
            middle: to_world(at, foot + tall - half),
            up: (Vec3::Y + any(rng) * 0.18).normalize_or(Vec3::Y) * half,
            face,
            mass: Vec3::Y + face * 0.3,
            light: (0.55, 1.05),
        };
        leaves.lay(&sprig, rng, world);
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::barrier::BarrierMakeSpec;
    use rimini_domain::city::{BarrierKind, ElementId};
    use rimini_domain::shrubs::ShrubsSpec;
    use rimini_materials::{CUT, Texture, paint};

    use super::*;
    use crate::mesh::{Chunk, MeshBuffer};

    /// Thirty metres to the north east, 1.8 m thick and 1.4 m high.
    fn thick() -> Barrier {
        let line = vec![Vec2::new(3.0, 5.0), Vec2::new(21.0, 29.0)];
        let make = BarrierMake::new(BarrierMakeSpec {
            thickness: Some(1.8),
            ..BarrierMakeSpec::default()
        });
        Barrier::new(ElementId(5), BarrierKind::Hedge, line, Some(1.4))
            .expect("a hedge")
            .made(make.expect("a thickness"))
    }

    fn bed(habit: ShrubHabit, height: f32) -> Shrubs {
        let square = [Vec2::ZERO, Vec2::X * 5.0, Vec2::splat(5.0), Vec2::Y * 5.0];
        Shrubs::new(ShrubsSpec {
            id: ElementId(8),
            outline: square.to_vec(),
            habit,
            height: Some(height),
            colour: None,
        })
        .expect("a bed")
    }

    fn grown_as(shrubs: &Shrubs) -> World {
        let mut world = World::default();
        mass(shrubs, &Terrain::flat(), Detail::Full, &mut world);
        world
    }

    #[test]
    fn what_grows_in_a_pot_is_there_whatever_the_dice_say() {
        let mut dice = DetRng::new(5);
        for at in 0..40_u8 {
            let at = f32::from(at) * 3.7;
            let pot = [(at, 0.0), (at + 0.66, 0.0), (at + 0.66, 0.66), (at, 0.66)];
            let ring = pot.map(|(x, y)| [x, y]).to_vec();
            let places = scattered(&[vec![ring]], 0.5, 0.15, &mut dice);
            assert_ne!(places.len(), 0, "{at}");
        }
    }

    fn drawn(barrier: &Barrier, detail: Detail) -> World {
        let mut world = World::default();
        hedge(barrier, &Terrain::flat(), detail, &mut world);
        world
    }

    fn all(world: &World, surface: Surface) -> MeshBuffer {
        let mut whole = MeshBuffer::default();
        for (_, chunk) in world.chunks() {
            let chunk: &Chunk = chunk;
            for (_, mesh) in chunk.surfaces().filter(|(found, _)| *found == surface) {
                whole.append(mesh);
            }
        }
        whole
    }

    /// The points where there is a leaf and not a hole.
    fn seen(world: &World, sheet: &Texture) -> Vec<Vec3> {
        let mesh = all(world, Surface::Fronds);
        let mut seen = Vec::new();
        for face in mesh.indices.as_chunks::<3>().0 {
            for a in 0..=12 {
                for b in 0..=12 - a {
                    let (a, b) = (a as f32 / 12.0, b as f32 / 12.0);
                    let parts = [a, b, 1.0 - a - b];
                    let (mut point, mut at) = (Vec3::ZERO, Vec2::ZERO);
                    for (corner, part) in face.iter().zip(parts) {
                        point += Vec3::from(mesh.positions[*corner as usize]) * part;
                        at += Vec2::from(mesh.uvs[*corner as usize]) * part;
                    }
                    let at = at * sheet.size as f32;
                    let pixel = (at.y as usize * sheet.size as usize + at.x as usize) * 4 + 3;
                    if f32::from(sheet.albedo[pixel]) >= CUT * 255.0 {
                        seen.push(point);
                    }
                }
            }
        }
        seen
    }

    #[test]
    fn a_hedge_is_as_high_as_thick_and_as_long_as_it_was_measured() {
        let sheet = paint(Surface::Fronds, 256);
        let hedge = thick();
        let (from, to) = (Vec2::new(3.0, 5.0), Vec2::new(21.0, 29.0));
        let along = (to - from).normalize();
        for detail in [Detail::Full, Detail::Light] {
            let leaves = seen(&drawn(&hedge, detail), &sheet);
            let most = |of: &dyn Fn(Vec3) -> f32| leaves.iter().map(|p| of(*p)).fold(0.0, f32::max);
            let high = most(&|p| p.y);
            assert!((1.36..1.52).contains(&high), "{high} m high");
            // Half its thickness to each side, and as much beyond its ends.
            for side in [1.0, -1.0] {
                let out = most(&|p| along.perp_dot(to_plan(p) - from) * side);
                assert!((0.88..1.12).contains(&out), "{out} m to a side");
            }
            let far = most(&|p| along.dot(to_plan(p) - from));
            assert!((30.8..31.15).contains(&far), "{far} m long");
            assert!(leaves.iter().map(|p| p.y).fold(9.0, f32::min) < 0.12);
        }
    }

    #[test]
    fn nobody_sees_through_a_hedge_and_its_leaves_hide_its_body() {
        let sheet = paint(Surface::Fronds, 256);
        let world = drawn(&thick(), Detail::Light);
        let along = (Vec2::new(21.0, 29.0) - Vec2::new(3.0, 5.0)).normalize();
        // The body, from under the ground to just under the leaves on top.
        let body = all(&world, Surface::Foliage);
        let of = |axis: usize| body.positions.iter().map(move |p| p[axis]);
        assert!(of(1).fold(9.0, f32::min) < -0.2);
        assert!((of(1).fold(0.0, f32::max) - 1.28).abs() < 1e-3);
        // Square by square of the side, a leaf over nine in ten.
        let mut found = std::collections::BTreeSet::new();
        for point in seen(&world, &sheet) {
            let place = to_plan(point) - Vec2::new(3.0, 5.0);
            if along.perp_dot(place) > 0.6 {
                let (far, up) = (along.dot(place), point.y);
                if (0.0..30.0).contains(&far) && (0.0..1.4).contains(&up) {
                    found.insert(((far * 10.0) as u32, (up * 10.0) as u32));
                }
            }
        }
        assert!(found.len() > 300 * 14 * 9 / 10, "{}", found.len());
    }

    #[test]
    fn a_hedge_costs_what_it_is_said_to() {
        // Triangles a metre of a hedge 0.7 m thick and 1.3 m high.
        let line = vec![Vec2::ZERO, Vec2::X * 100.0];
        let usual = Barrier::new(ElementId(5), BarrierKind::Hedge, line, None).expect("a hedge");
        let found = [Detail::Full, Detail::Light]
            .map(|detail| (drawn(&usual, detail).triangle_count() as f32 / 100.0).round());
        assert_eq!(found, [90.0, 69.0]);
        // And a square metre of the beds.
        let bed = |habit, height| grown_as(&bed(habit, height)).triangle_count() / 25;
        assert_eq!(bed(ShrubHabit::Loose, 0.7), 28);
        assert_eq!(bed(ShrubHabit::Tufts, 0.45), 38);
    }

    #[test]
    fn beds_stay_on_their_ground_and_under_their_height() {
        let sheet = paint(Surface::Fronds, 256);
        for (habit, height) in [
            (ShrubHabit::Clipped, 1.0),
            (ShrubHabit::Clipped, 0.4),
            (ShrubHabit::Loose, 0.7),
            (ShrubHabit::Tufts, 0.45),
        ] {
            let leaves = seen(&grown_as(&bed(habit, height)), &sheet);
            let high = leaves.iter().map(|p| p.y).fold(0.0, f32::max);
            assert!(
                high <= height + 0.08 && high >= height * 0.85,
                "{habit:?}: {high} m and not {height}"
            );
            for leaf in leaves {
                let over = (to_plan(leaf) - Vec2::splat(2.5)).abs().max_element() - 2.5;
                assert!(over < 0.36, "{habit:?}: {over} m over the edge");
            }
        }
    }

    #[test]
    fn the_same_hedge_is_always_the_same_and_its_leaves_face_the_light() {
        assert_eq!(drawn(&thick(), Detail::Full), drawn(&thick(), Detail::Full));
        for world in [
            drawn(&thick(), Detail::Full),
            grown_as(&bed(ShrubHabit::Loose, 0.8)),
        ] {
            let mesh = all(&world, Surface::Fronds);
            assert!(mesh.normals.iter().all(|normal| normal[1] > -0.3));
            assert!(mesh.colours.iter().all(|tint| tint[1] * SPRAY_MEAN < 0.35));
        }
    }
}
