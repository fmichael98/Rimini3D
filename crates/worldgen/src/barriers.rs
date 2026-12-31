//! Walls and fences as somebody saw them: a parapet along a river with its
//! slab of stone, the brick wall between two houses, the railing of a
//! boardwalk, a wall of concrete that comes down with a flight of stairs.
//!
//! A barrier nobody described is drawn as they usually are
//! ([`crate::props`]). One with its own [`BarrierMake`] is drawn here: the
//! body runs along the line without a gap at its corners, as thick and as
//! high as it was measured. Everything is built on level ground; whoever
//! calls lifts it to the ground under each corner.

use glam::{Vec2, Vec3};
use rimini_domain::barrier::{BarrierMake, Coping, Masonry, Railing};
use rimini_domain::city::{Barrier, BarrierKind};
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;
use rimini_domain::shape::Polyline;
use rimini_materials::MIXED;

use crate::mesh::{MeshBuffer, Surface, Tint, World, tint};
use crate::shrubs;

/// The iron of a railing nobody saw the colour of.
const IRON: Tint = [0.05, 0.06, 0.055, 1.0];
/// Old bricks nobody saw the colour of.
pub(crate) const REDS: Tint = [0.24, 0.13, 0.085, 1.0];
/// The stone of a coping.
const COPING: Tint = [0.88, 0.85, 0.8, 1.0];
/// The coping of a wall nobody looked at closely, in metres.
const USUAL_COPING: f32 = 0.07;
/// How far a coping goes past the faces of its wall, in metres.
const LIP: f32 = 0.03;
/// How far under the ground the foot of a wall goes, in metres: the ground
/// at its two faces is not as high as under its line.
const FOOT: f32 = 0.35;
/// The post of a railing: along it and across it, in metres.
const POST: (f32, f32) = (0.07, 0.05);
/// The rails of a railing, the top one and the one half way: how thick, in
/// metres; and how high the second is, as a part of the first.
const RAILS: (f32, f32, f32) = (0.05, 0.035, 0.68);
/// The wires of a net between posts: how thick, and how many.
const WIRES: (f32, usize) = (0.008, 4);
/// The kerb a railing stands on: how wide and how high, in metres.
const KERB: (f32, f32) = (0.12, 0.1);
/// A corner is not drawn further out than this many times its offset.
const SHARPEST: f32 = 2.5;

/// A line moved sideways to the right of who walks along it, its corners
/// kept corners.
fn beside(line: &[Vec2], by: f32) -> Vec<Vec2> {
    let right = |a: Vec2, b: Vec2| {
        let along = (b - a).normalize_or(Vec2::X);
        Vec2::new(along.y, -along.x)
    };
    (0..line.len())
        .map(|index| {
            let before = index.checked_sub(1).map(|to| right(line[to], line[index]));
            let after = line.get(index + 1).map(|next| right(line[index], *next));
            let out = match (before, after) {
                (Some(before), Some(after)) => {
                    let middle = (before + after).normalize_or(before);
                    middle / middle.dot(before).max(1.0 / SHARPEST)
                }
                (Some(only), None) | (None, Some(only)) => only,
                (None, None) => Vec2::ZERO,
            };
            line[index] + out * by
        })
        .collect()
}

/// How far each corner of a line is from its start, as a part of the whole.
fn shares(line: &[Vec2]) -> Vec<f32> {
    let mut walked = 0.0;
    let mut reached = vec![0.0];
    for pair in line.windows(2) {
        walked += pair[0].distance(pair[1]);
        reached.push(walked);
    }
    reached.iter().map(|at| at / walked.max(1e-3)).collect()
}

/// A body along a line: its two faces, its top and its two ends, from
/// `low` to `high` at each corner.
struct Body<'a> {
    left: Vec<Vec2>,
    right: Vec<Vec2>,
    low: &'a dyn Fn(usize) -> f32,
    high: &'a dyn Fn(usize) -> f32,
    /// Whether it is seen from below as well.
    underside: bool,
}

impl Body<'_> {
    /// The faces of the stretch between corner `index` and the next.
    fn stretch(&self, index: usize, mesh: &mut MeshBuffer, tile: f32, colour: Tint) {
        let next = index + 1;
        let at = |side: &[Vec2], corner: usize, up: f32| to_world(side[corner], up);
        let along =
            (at(&self.right, next, 0.0) - at(&self.right, index, 0.0)).normalize_or(Vec3::X);
        let (low, high) = (self.low, self.high);
        let mut face = |side: &[Vec2], a: usize, b: usize, along: Vec3| {
            let corners = [
                at(side, a, low(a)),
                at(side, b, low(b)),
                at(side, b, high(b)),
                at(side, a, high(a)),
            ];
            mesh.quad_mapped(corners, along, -Vec3::Y, tile, colour);
        };
        face(&self.right, index, next, along);
        face(&self.left, next, index, -along);
        let across = along.cross(Vec3::Y);
        let level = |up: &dyn Fn(usize) -> f32| {
            [
                at(&self.right, index, up(index)),
                at(&self.right, next, up(next)),
                at(&self.left, next, up(next)),
                at(&self.left, index, up(index)),
            ]
        };
        mesh.quad_mapped(level(high), along, across, tile, colour);
        if self.underside {
            let [a, b, c, d] = level(low);
            mesh.quad_mapped([d, c, b, a], along, across, tile, colour);
        }
    }

    /// One of the two ends: `from` and `to` as seen from outside, left to right.
    fn end(&self, corner: usize, mesh: &mut MeshBuffer, tile: f32, colour: Tint) {
        let first = corner == 0;
        let (from, to) = if first {
            (self.left[corner], self.right[corner])
        } else {
            (self.right[corner], self.left[corner])
        };
        let (low, high) = ((self.low)(corner), (self.high)(corner));
        let corners = [
            to_world(from, low),
            to_world(to, low),
            to_world(to, high),
            to_world(from, high),
        ];
        let along = (corners[1] - corners[0]).normalize_or(Vec3::X);
        mesh.quad_mapped(corners, along, -Vec3::Y, tile, colour);
    }

    /// Builds it into the chunks its stretches are in.
    fn build(&self, world: &mut World, (surface, matter): (Surface, Matter), colour: Tint) {
        let tile = surface.tile_metres();
        let count = self.left.len();
        for index in 0..count.saturating_sub(1) {
            let middle = (self.left[index] + self.right[index + 1]) * 0.5;
            let mesh = world.chunk_at(middle).made_of(surface, matter);
            self.stretch(index, mesh, tile, colour);
            if index == 0 {
                self.end(0, mesh, tile, colour);
            }
            if index + 2 == count {
                self.end(count - 1, mesh, tile, colour);
            }
        }
    }
}

/// The colour old bricks are given to be seen with the one somebody read:
/// their picture is darker than the others.
pub(crate) fn old([red, green, blue, opaque]: Tint) -> Tint {
    [red / MIXED, green / MIXED, blue / MIXED, opaque]
}

/// What the body of a wall is drawn with, and its colour where nobody said.
fn masonry(make: &BarrierMake) -> ((Surface, Matter), Tint) {
    let seen = make.colour().map(tint);
    match make.masonry() {
        // The scanned brick is red: one of another colour is laid in bricks
        // painted pale, which take it.
        Masonry::Brick => seen.map_or(
            ((Surface::Brick, Matter::Brick), [0.93, 0.93, 0.93, 1.0]),
            |seen| ((Surface::PaleBrick, Matter::Brick), seen),
        ),
        Masonry::OldBrick => (
            (Surface::OldBrick, Matter::Brick),
            old(seen.unwrap_or(REDS)),
        ),
        Masonry::Stone => (
            (Surface::Stone, Matter::Stone),
            seen.unwrap_or([0.9, 0.9, 0.9, 1.0]),
        ),
        Masonry::Marble => (
            (Surface::Marble, Matter::Marble),
            seen.unwrap_or([0.9, 0.9, 0.9, 1.0]),
        ),
        Masonry::Concrete => (
            (Surface::Plaster, Matter::Stone),
            seen.unwrap_or([0.72, 0.71, 0.68, 1.0]),
        ),
        Masonry::Plaster => (
            (Surface::Plaster, Matter::Plaster),
            seen.unwrap_or([0.85, 0.8, 0.7, 1.0]),
        ),
        Masonry::Sheet => (
            (Surface::Metal, Matter::Iron),
            seen.unwrap_or([0.3, 0.3, 0.3, 1.0]),
        ),
        Masonry::Corten => (
            (Surface::Corten, Matter::Iron),
            seen.unwrap_or([1.0, 1.0, 1.0, 1.0]),
        ),
    }
}

/// How far apart the corners of the crest of a worn wall are, in metres.
const BRICKFUL: f32 = 0.6;
/// How much of its thickness, at most, the rounded crest of a worn wall is
/// lower at its two faces than in the middle.
const ROUNDED: f32 = 0.16;

/// A wall the weather has eaten: its crest goes up and down, lower at the
/// two faces than in the middle, with no slab on it; tufts hang from its
/// faces and grass stands on it.
fn worn_wall(barrier: &Barrier, make: &BarrierMake, world: &mut World) {
    let mut dice = DetRng::new(barrier.id().0 ^ 0x57_4F_52_4E);
    let mut line: Vec<Vec2> = barrier.line().points().iter().take(1).copied().collect();
    for (a, b) in barrier.line().segments() {
        let pieces = (a.distance(b) / BRICKFUL).ceil().max(1.0) as u16;
        let share = |piece: u16| f32::from(piece) / f32::from(pieces);
        line.extend((1..=pieces).map(|piece| a.lerp(b, share(piece))));
    }
    let shares = shares(&line);
    let end = make.end_height().unwrap_or(barrier.height());
    // Long waves, and in them a brick more here, a brick less there.
    let mut wave = (dice.unit(), dice.unit());
    let crest: Vec<f32> = (0..line.len())
        .map(|corner| {
            let step = corner % 5;
            if step == 0 {
                wave = (wave.1, dice.unit());
            }
            let long = wave.0 + (wave.1 - wave.0) * step as f32 / 5.0;
            let gone = make.worn() * (long * 0.65 + dice.unit() * 0.35);
            barrier.height() + (end - barrier.height()) * shares[corner] - gone
        })
        .collect();
    let half = barrier.thickness() * 0.5;
    let round = (half * 2.0 * ROUNDED).min(make.worn());
    let ((surface, matter), colour) = masonry(make);
    let (left, right) = (beside(&line, -half), beside(&line, half));
    let sides = |corner: usize| crest[corner] - round;
    let body = Body {
        left: left.clone(),
        right: right.clone(),
        low: &|_| -FOOT,
        high: &sides,
        underside: false,
    };
    body.build(world, (surface, matter), colour);
    // Over its flat top, the hump, of bricks eaten away.
    let (surface, tile) = match surface {
        Surface::OldBrick => (Surface::WornBrick, Surface::WornBrick.tile_metres()),
        other => (other, other.tile_metres()),
    };
    for corner in 0..line.len().saturating_sub(1) {
        let next = corner + 1;
        let mesh = world.chunk_at(line[corner]).made_of(surface, matter);
        let ridge = [corner, next].map(|at| to_world(line[at], crest[at]));
        let along = (ridge[1] - ridge[0]).normalize_or(Vec3::X);
        let edge = |side: &[Vec2], at: usize| to_world(side[at], sides(at));
        for corners in [
            [edge(&right, corner), edge(&right, next), ridge[1], ridge[0]],
            [edge(&left, next), edge(&left, corner), ridge[0], ridge[1]],
        ] {
            let across = (corners[0] - corners[3]).normalize_or(Vec3::Z);
            mesh.quad_mapped(corners, along, across, tile, colour);
        }
    }
    let ends = [(0, &left, &right), (line.len() - 1, &right, &left)];
    for (at, from, to) in ends {
        let mesh = world.chunk_at(line[at]).made_of(surface, matter);
        let corners = [
            to_world(from[at], sides(at)),
            to_world(to[at], sides(at)),
            to_world(line[at], crest[at]),
        ];
        let along = (corners[1] - corners[0]).normalize_or(Vec3::X);
        let uv = |point: Vec3| Vec2::new(point.dot(along), -point.y) / tile;
        mesh.triangle(corners, corners.map(uv), colour);
    }
    overgrown(&line, &crest, half, make.growth(), &mut dice, world);
}

/// What grows on a worn wall: one tuft in three is grass on its crest, the
/// others hang from its faces.
fn overgrown(
    line: &[Vec2],
    crest: &[f32],
    half: f32,
    growth: f32,
    dice: &mut DetRng,
    world: &mut World,
) {
    for (corner, pair) in line.windows(2).enumerate() {
        let length = pair[0].distance(pair[1]);
        if dice.unit() >= growth * length / 10.0 {
            continue;
        }
        let share = dice.unit();
        let place = pair[0].lerp(pair[1], share);
        let top = crest[corner] + (crest[corner + 1] - crest[corner]) * share;
        let seed = u64::from(dice.next_u32());
        if dice.unit() < 0.34 {
            let at = to_world(place, top - 0.04);
            shrubs::on_a_crest(at, dice.range(0.14, 0.34), seed, world);
            continue;
        }
        let ahead = (pair[1] - pair[0]).normalize_or(Vec2::X);
        let out = Vec2::new(ahead.y, -ahead.x) * if dice.unit() < 0.5 { 1.0 } else { -1.0 };
        let size = (dice.range(0.22, 0.6), dice.range(0.22, 0.5));
        let up = dice.range(0.35, 1.0) * (top - 0.1);
        let at = to_world(place + out * half, up);
        shrubs::on_a_wall(at, to_world(out, 0.0), size, seed, world);
    }
}

/// A wall as it was seen: its body, and the slab on top of it.
fn wall(barrier: &Barrier, make: &BarrierMake, world: &mut World) {
    if make.worn() > 0.0 {
        worn_wall(barrier, make, world);
        return;
    }
    let line = barrier.line().points();
    let shares = shares(line);
    let end = make.end_height().unwrap_or(barrier.height());
    let top = |corner: usize| barrier.height() + (end - barrier.height()) * shares[corner];
    let slab = match make.coping() {
        Coping::None => 0.0,
        Coping::Usual => USUAL_COPING,
        Coping::Slab(thick) => thick,
    };
    let half = barrier.thickness() * 0.5;
    let (stuff, colour) = masonry(make);
    let body = Body {
        left: beside(line, -half),
        right: beside(line, half),
        low: &|_| -FOOT,
        high: &|corner| top(corner) - slab,
        underside: false,
    };
    body.build(world, stuff, colour);
    if slab > 0.0 {
        let lid = Body {
            left: beside(line, -half - LIP),
            right: beside(line, half + LIP),
            low: &|corner| top(corner) - slab,
            high: &top,
            underside: true,
        };
        lid.build(world, (Surface::Stone, Matter::Stone), COPING);
    }
}

/// A railing as it was seen: posts, two rails, a net of wires between them,
/// a low kerb at their feet.
fn posts(barrier: &Barrier, make: &BarrierMake, apart: f32, world: &mut World) {
    let height = barrier.height();
    let colour = make.colour().map_or(IRON, tint);
    let tile = Surface::Metal.tile_metres();
    let whole = barrier.line().length();
    let count = (whole / apart).round().max(1.0) as usize;
    // Where along the line the next post stands.
    let (mut post, mut walked) = (0, 0.0);
    for (a, b) in barrier.line().segments() {
        let length = a.distance(b);
        let direction = (b - a) / length;
        let along = Vec3::new(direction.x, 0.0, -direction.y);
        let middle = a.midpoint(b);
        let iron = world.chunk_at(middle).made_of(Surface::Metal, Matter::Iron);
        while post <= count {
            let at = post as f32 * whole / count as f32;
            if at > walked + length + 1e-3 {
                break;
            }
            let foot = to_world(a + direction * (at - walked).max(0.0), 0.0);
            iron.block(
                foot,
                along,
                Vec3::new(POST.0, height - 0.02, POST.1),
                tile,
                colour,
            );
            post += 1;
        }
        let mut run = |up: f32, thick: f32| {
            let size = Vec3::new(length, thick, thick);
            iron.slab(to_world(middle, up - thick), along, size, tile, colour);
        };
        run(height, RAILS.0);
        run(height * RAILS.2, RAILS.1);
        for wire in 0..WIRES.1 {
            let share = (wire as f32 + 0.6) / WIRES.1 as f32;
            run(KERB.1 + (height * RAILS.2 - KERB.1) * share, WIRES.0);
        }
        run_kerb(world, (middle, along, length));
        walked += length;
    }
}

/// Where the posts of a railing stand, about so far `apart`.
fn posts_of(line: &Polyline, apart: f32) -> Vec<Vec2> {
    /// The cosine of the least turn that makes a corner: two degrees.
    const STRAIGHT: f32 = 0.9994;
    // A post at every corner: a panel that cut one off would not stand where
    // the railing stops people. (Where the line only bends with the ground
    // under it there is no corner.)
    let mut corners: Vec<Vec2> = Vec::new();
    for &point in line.points() {
        if let [.., before, last] = corners[..] {
            let (one, two) = ((last - before).normalize(), (point - last).normalize());
            if one.dot(two) > STRAIGHT {
                corners.pop();
            }
        }
        corners.push(point);
    }
    let mut posts: Vec<Vec2> = corners.first().copied().into_iter().collect();
    for side in corners.windows(2) {
        let count = (side[0].distance(side[1]) / apart).round().max(1.0) as usize;
        posts.extend((1..=count).map(|post| side[0].lerp(side[1], post as f32 / count as f32)));
    }
    posts
}

/// A railing over the water: upright blades of brown steel, seven thin rods
/// between them, and two handrails of bright steel, one on top and one lower
/// down on the side one walks on, the left of its line.
fn bladed(barrier: &Barrier, make: &BarrierMake, apart: f32, world: &mut World) {
    /// A blade: how thick, how deep across the line.
    const BLADE: (f32, f32) = (0.02, 0.085);
    const RODS: u8 = 7;
    /// The lowest rod and the highest, as parts of the height.
    const FROM: (f32, f32) = (0.11, 0.76);
    const ROD: f32 = 0.014;
    /// A handrail, and where the lower one is: how high (a part of the
    /// height) and how far in.
    const RAIL: f32 = 0.045;
    const LOWER: (f32, f32) = (0.83, 0.13);
    const BRIGHT: Tint = [0.74, 0.75, 0.76, 1.0];
    let height = barrier.height();
    let colour = make.colour().map_or(IRON, tint);
    let tile = Surface::Metal.tile_metres();
    let bar = |world: &mut World, a: (Vec2, f32), b: (Vec2, f32), thick: f32, colour: Tint| {
        let [from, to] = [a, b].map(|(place, up)| to_world(place, up));
        let iron = world.chunk_at(a.0).made_of(Surface::Metal, Matter::Iron);
        let size = Vec3::new(from.distance(to), thick, thick);
        let foot = from.midpoint(to) - Vec3::Y * (thick * 0.5);
        iron.slab(foot, to - from, size, tile, colour);
    };
    let posts = posts_of(barrier.line(), apart);
    let aside = |from: Vec2, to: Vec2| (to - from).normalize_or(Vec2::X).perp();
    for (index, &place) in posts.iter().enumerate() {
        let near = posts.get(index + 1).map_or_else(
            || {
                index
                    .checked_sub(1)
                    .map_or(Vec2::Y, |last| aside(posts[last], place))
            },
            |next| aside(place, *next),
        );
        let (thick, deep) = BLADE;
        let iron = world.chunk_at(place).made_of(Surface::Metal, Matter::Iron);
        let size = Vec3::new(deep, height - RAIL * 0.5, thick);
        iron.block(
            to_world(place, 0.0),
            to_world(near, 0.0),
            size,
            tile,
            colour,
        );
        // The arm that holds the lower handrail.
        let (up, inside) = LOWER;
        bar(
            world,
            (place, height * up - 0.1),
            (place + near * inside, height * up),
            0.03,
            colour,
        );
    }
    for pair in posts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        for rod in 0..RODS {
            let share = f32::from(rod) / f32::from(RODS - 1);
            let up = height * (FROM.0 + (FROM.1 - FROM.0) * share);
            bar(world, (a, up), (b, up), ROD, colour);
        }
        let inside = aside(a, b) * LOWER.1;
        let (top, low) = (height - RAIL * 0.5, height * LOWER.0);
        bar(world, (a, top), (b, top), RAIL, BRIGHT);
        bar(world, (a + inside, low), (b + inside, low), RAIL, BRIGHT);
    }
}

/// Posts of white stone with a round head, and between each and the next
/// panels of iron: an upright every metre or so, a rail at the top and one
/// at the foot, and a cross in each panel. The iron follows the ground from
/// post to post.
fn crossed(barrier: &Barrier, make: &BarrierMake, apart: f32, world: &mut World) {
    /// How thick a post is (its half), and how much lower the iron is.
    const STONE: f32 = 0.17;
    const LOWER: f32 = 0.24;
    /// How long a panel is, about; how thick its bars; how high its foot.
    const PANEL: f32 = 1.2;
    const BAR: f32 = 0.035;
    const FROM: f32 = 0.1;
    let line = barrier.line();
    let height = barrier.height();
    let colour = make.colour().map_or(IRON, tint);
    let posts = posts_of(line, apart);
    for &place in &posts {
        let tile = Surface::Marble.tile_metres();
        let stone = world
            .chunk_at(place)
            .made_of(Surface::Marble, Matter::Stone);
        let shaft = height - STONE;
        let foot = to_world(place, 0.0);
        stone.post(foot, (STONE, STONE), shaft, 10, tile, COPING);
        stone.blob(
            foot + Vec3::Y * shaft,
            Vec3::splat(STONE),
            tile,
            COPING,
            0.9,
        );
    }
    let tile = Surface::Metal.tile_metres();
    let bar = |world: &mut World, a: (Vec2, f32), b: (Vec2, f32)| {
        let [from, to] = [a, b].map(|(place, up)| to_world(place, up));
        let iron = world.chunk_at(a.0).made_of(Surface::Metal, Matter::Iron);
        let size = Vec3::new(from.distance(to), BAR, BAR);
        iron.slab(from.midpoint(to), to - from, size, tile, colour);
    };
    let top = height - LOWER;
    for (a, b) in posts.iter().copied().zip(posts.iter().copied().skip(1)) {
        let clear = a.distance(b) - STONE * 2.0;
        let Some(along) = (b - a).try_normalize().filter(|_| clear > PANEL * 0.5) else {
            continue;
        };
        let start = a + along * STONE;
        let panels = (clear / PANEL).round().max(1.0) as usize;
        let edge = |panel: usize| start + along * (clear * panel as f32 / panels as f32);
        for panel in 0..panels {
            let (one, two) = (edge(panel), edge(panel + 1));
            bar(world, (one, top), (two, top));
            bar(world, (one, FROM), (two, FROM));
            bar(world, (one, FROM), (two, top - BAR));
            bar(world, (one, top - BAR), (two, FROM));
        }
        for panel in 0..=panels {
            // An upright: a bar laid on its end.
            let foot = edge(panel);
            let iron = world.chunk_at(foot).made_of(Surface::Metal, Matter::Iron);
            let size = Vec3::new(BAR, top, BAR);
            iron.block(
                to_world(foot, 0.0),
                to_world(along, 0.0),
                size,
                tile,
                colour,
            );
        }
    }
}

/// The kerb at the foot of a railing.
fn run_kerb(world: &mut World, (middle, along, length): (Vec2, Vec3, f32)) {
    world
        .chunk_at(middle)
        .made_of(Surface::Stone, Matter::Stone)
        .block(
            to_world(middle, 0.0),
            along,
            Vec3::new(length, KERB.1, KERB.0),
            Surface::Stone.tile_metres(),
            [0.6, 0.6, 0.58, 1.0],
        );
}

/// Builds a barrier somebody described, and says whether it did: town walls
/// and fences of bars are drawn as they always are, hedges somewhere else.
pub(crate) fn as_seen(barrier: &Barrier, world: &mut World) -> bool {
    let Some(make) = barrier.make() else {
        return false;
    };
    match (barrier.kind(), make.railing()) {
        (BarrierKind::Wall, _) => wall(barrier, make, world),
        (BarrierKind::Fence, Railing::Posts(apart)) => posts(barrier, make, apart, world),
        (BarrierKind::Fence, Railing::Crossed(apart)) => crossed(barrier, make, apart, world),
        (BarrierKind::Fence, Railing::Bladed(apart)) => bladed(barrier, make, apart, world),
        (
            BarrierKind::Fence | BarrierKind::CityWall | BarrierKind::Hedge | BarrierKind::Chain,
            _,
        ) => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use rimini_domain::barrier::BarrierMakeSpec;
    use rimini_domain::city::ElementId;

    use super::*;

    fn built(kind: BarrierKind, height: f32, make: BarrierMakeSpec) -> World {
        // Ten metres east, then ten metres north.
        let line = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
        ];
        let make = BarrierMake::new(make).expect("measures");
        let barrier = Barrier::new(ElementId(3), kind, line, Some(height))
            .expect("a line")
            .made(make);
        let mut world = World::default();
        assert!(as_seen(&barrier, &mut world));
        world
    }

    fn corners(world: &World, wanted: Surface) -> Vec<[f32; 3]> {
        world
            .chunks()
            .flat_map(|(_, chunk)| chunk.surfaces())
            .filter(|(surface, _)| *surface == wanted)
            .flat_map(|(_, mesh)| mesh.positions.clone())
            .collect()
    }

    #[test]
    fn a_parapet_is_as_thick_and_as_high_as_it_was_measured() {
        let world = built(
            BarrierKind::Wall,
            1.2,
            BarrierMakeSpec {
                thickness: Some(0.8),
                coping: Coping::Slab(0.15),
                colour: Some(rimini_domain::city::Colour([181, 154, 120])),
                ..BarrierMakeSpec::default()
            },
        );
        let bricks = corners(&world, Surface::PaleBrick);
        let stone = corners(&world, Surface::Stone);
        let top = |of: &[[f32; 3]]| of.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((top(&bricks) - 1.05).abs() < 1e-5);
        assert!((top(&stone) - 1.2).abs() < 1e-5);
        // Forty centimetres each side of the line, and at the corner the
        // two stretches meet: outside at (10.4, -0.4), inside at (9.6, 0.4).
        for (x, y) in [(0.0, -0.4), (0.0, 0.4), (10.4, -0.4), (9.6, 0.4)] {
            let there = bricks
                .iter()
                .any(|p| (p[0] - x).abs() < 1e-3 && (-p[2] - y).abs() < 1e-3);
            assert!(there, "({x}, {y})");
        }
        assert!(bricks.iter().all(|p| p[0] < 10.401 && -p[2] > -0.401));
    }

    #[test]
    fn a_worn_wall_has_an_uneven_crest_and_what_grows_on_it_and_no_slab() {
        let make = BarrierMakeSpec {
            thickness: Some(0.6),
            masonry: Some(Masonry::OldBrick),
            worn: 0.25,
            growth: 8.0,
            ..BarrierMakeSpec::default()
        };
        let world = built(BarrierKind::Wall, 1.1, make);
        let mut bricks = corners(&world, Surface::OldBrick);
        bricks.extend(corners(&world, Surface::WornBrick));
        assert_eq!(corners(&world, Surface::Stone), Vec::<[f32; 3]>::new());
        assert_ne!(corners(&world, Surface::Fronds), Vec::<[f32; 3]>::new());
        // On its line the crest is never higher than the wall was measured,
        // nor lower than the weather left it, and it is not level.
        let crest: Vec<f32> = bricks
            .iter()
            .filter(|p| p[2].abs() < 1e-3 && p[0] < 9.9 && p[1] > 0.0)
            .map(|p| p[1])
            .collect();
        let (low, high) = crest.iter().fold((f32::MAX, f32::MIN), |(low, high), up| {
            (low.min(*up), high.max(*up))
        });
        assert!(low > 1.1 - 0.2501 && high < 1.1001, "{low} {high}");
        assert!(high - low > 0.08, "{low} {high}");
        // The faces are as far apart as it is thick, and end lower.
        let faces = bricks.iter().filter(|p| (p[2].abs() - 0.3).abs() < 1e-3);
        assert!(faces.map(|p| p[1]).fold(f32::MIN, f32::max) < high);
        // The same wall has the same crest every time.
        assert_eq!(world, built(BarrierKind::Wall, 1.1, make));
    }

    #[test]
    fn posts_of_stone_stand_as_far_apart_as_told_with_crosses_of_iron_between() {
        let world = built(
            BarrierKind::Fence,
            1.15,
            BarrierMakeSpec {
                railing: Railing::Crossed(4.8),
                ..BarrierMakeSpec::default()
            },
        );
        // Two sides of ten metres: two stretches each, a post at the corner.
        let stone = corners(&world, Surface::Marble);
        let heads: Vec<&[f32; 3]> = stone.iter().filter(|p| p[1] > 1.149).collect();
        for along in [0.0, 5.0, 10.0] {
            let near = |p: &&&[f32; 3]| (p[0] - along).abs() < 0.02 && p[2].abs() < 0.02;
            assert!(heads.iter().any(|p| near(&p)), "a head at {along}");
        }
        assert!(!heads.iter().any(|p| (p[0] - 2.5).abs() < 0.5));
        // The iron stays under the heads and over the ground, and reaches
        // the middle of its panels: that is where the crosses meet.
        let iron = corners(&world, Surface::Metal);
        let highest = iron.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((highest - 0.945).abs() < 0.01, "{highest}");
        assert!(iron.len() > 600, "{}", iron.len());
    }

    #[test]
    fn blades_carry_seven_rods_and_two_handrails_the_lower_one_on_the_left() {
        let world = built(
            BarrierKind::Fence,
            1.15,
            BarrierMakeSpec {
                railing: Railing::Bladed(1.5),
                ..BarrierMakeSpec::default()
            },
        );
        let iron = corners(&world, Surface::Metal);
        // Between two blades, on the first side: what crosses that place.
        let across: Vec<&[f32; 3]> = iron
            .iter()
            .filter(|p| p[0] > 0.2 && p[0] < 9.8 && -p[2] < 0.5)
            .collect();
        let highest = across.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((highest - 1.15).abs() < 1e-3, "{highest}");
        // The lower handrail is on the left of who goes along, to the north.
        let inside = across.iter().map(|p| -p[2]).fold(f32::MIN, f32::max);
        assert!((inside - 0.1525).abs() < 0.01, "{inside}");
        // Seven rods and two rails on every stretch, seven stretches a side.
        let lengths = corners(&world, Surface::Metal).len();
        assert!(lengths > 14 * 9 * 8, "{lengths}");
    }

    #[test]
    fn a_wall_comes_down_from_one_end_to_the_other() {
        let world = built(
            BarrierKind::Wall,
            3.5,
            BarrierMakeSpec {
                masonry: Some(Masonry::Concrete),
                coping: Coping::None,
                end_height: Some(0.5),
                ..BarrierMakeSpec::default()
            },
        );
        let wall = corners(&world, Surface::Plaster);
        let highest = |near: Vec2| {
            wall.iter()
                .filter(|p| Vec2::new(p[0], -p[2]).distance(near) < 0.5)
                .map(|p| p[1])
                .fold(f32::MIN, f32::max)
        };
        assert!((highest(Vec2::ZERO) - 3.5).abs() < 1e-4);
        assert!((highest(Vec2::new(10.0, 0.0)) - 2.0).abs() < 1e-3);
        assert!((highest(Vec2::new(10.0, 10.0)) - 0.5).abs() < 1e-4);
        assert_eq!(corners(&world, Surface::Stone).len(), 0);
    }

    #[test]
    fn a_railing_has_its_posts_all_along_and_nothing_between_them_to_hide_the_river() {
        let world = built(
            BarrierKind::Fence,
            1.05,
            BarrierMakeSpec {
                railing: Railing::Posts(1.25),
                ..BarrierMakeSpec::default()
            },
        );
        let iron = corners(&world, Surface::Metal);
        let top = iron.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((top - 1.05).abs() < 1e-4, "{top}");
        // Seventeen posts of ten triangles, two rails and four wires of
        // twelve on each of the two stretches.
        assert_eq!(iron.len() / 4 * 2, 17 * 10 + 2 * 6 * 12);
    }

    #[test]
    fn what_nobody_described_is_not_drawn_here() {
        let line = vec![Vec2::ZERO, Vec2::new(5.0, 0.0)];
        let plain = Barrier::new(ElementId(4), BarrierKind::Wall, line, None).expect("a wall");
        let mut world = World::default();
        assert!(!as_seen(&plain, &mut world));
        assert_eq!(world.triangle_count(), 0);
    }
}
