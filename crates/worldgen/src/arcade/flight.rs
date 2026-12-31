//! A flight of steps built against a wall, outside it: steps of stone that
//! climb along the wall to a landing, and on the open side a parapet of
//! brick under a coping of stone, with a pier at its foot. The stair of
//! the Arengo, between the palace and its tower, is one: it starts before
//! the front, climbs along it to a landing at the corner and turns there;
//! on its pier sits a lion, two slabs hang on its landing, and an arch
//! carries its upper flight ([`Trim`](rimini_domain::front::Trim)).

use glam::{Vec2, Vec3};
use rimini_domain::floor::portico::{BEAST_PLINTH, PIER_CAP, beast_on};
use rimini_domain::front::climb::{COPING, Climb, PARAPET, Slab, Stretch, Turn};
use rimini_domain::front::{Flight, Tablet, UnderArch};

use super::{Parts, Site, boxed, boxed_by, treads};
use crate::carved::{Volume, figure, sitting_lion, upright};
use crate::mesh::{Surface, Tint, shade};
use crate::monuments::Frame;

/// How far above the foot of the stair the courses of big stones go.
const STONES: f32 = 0.6;
/// The pier at the foot: how far its base of stone stands out and how high
/// it is, how high the capital under its cap, how far the cap stands out.
const BASE: (f32, f32) = (0.06, 0.33);
/// See [`BASE`].
const CAPITAL: f32 = 0.24;
/// See [`BASE`].
const CAP: f32 = 0.1;
/// The bricks around the arch under a flight: how wide the band, how proud.
const RING: (f32, f32) = (0.38, 0.02);
/// How many flat pieces that arch is drawn with.
const PIECES: u8 = 14;
/// How far before what it covers a face of the vault is, and a step before
/// the wall it leans on: no wall of a map is quite straight.
const HAIR: f32 = 0.04;
/// How proud of its wall a slab of marble stands.
const PROUD: f32 = 0.05;
/// White marble that has been out for years; the rosy stone of the beast
/// on the pier (read on the photographs, in the sun).
const WHITE: Tint = [0.82, 0.8, 0.77, 1.0];
/// See [`WHITE`].
const ROSY: Tint = [0.72, 0.58, 0.52, 1.0];
/// How finely the beast is carved, and how much its parts melt together, as
/// parts of its height.
const CARVED: (f32, f32) = (0.045, 0.06);

type Span = (f32, f32);

fn ordered(a: f32, b: f32) -> Span {
    (a.min(b), a.max(b))
}

/// Builds a flight against the wall `site` is laid along: `x` along the
/// wall, the steps at `z` < 0. Which steps, and where its parapet goes, the
/// flight says itself ([`Flight::climb`]): one climbs the same ones.
pub(super) fn build(site: &Site, flight: &Flight, parts: &mut Parts) {
    let ground = |x: f32, z: f32| {
        let foot = site.frame.at(x, 0.0, z);
        (site.land)(Vec2::new(foot.x, -foot.z))
    };
    let Some(climb) = flight.climb(site.floor, &ground) else {
        return;
    };
    for slab in &climb.slabs {
        block(site, slab, climb.arch, parts);
    }
    for stretch in climb.parapet() {
        for (stretch, over) in climb.over_the_arch(stretch) {
            parapet(site, &climb, (stretch, over), parts);
        }
    }
    if let Some(arch) = climb.arch {
        vault(site, arch, flight.width, parts);
    }
    if let Some(pier) = climb.pier() {
        foot(site, &climb, &pier, flight.trim.beast, parts);
    }
    if let Some(corner) = flight.corner {
        tablets(site, flight, corner.width, climb.way, parts);
    }
}

/// A block of stone: a step, a landing. From the ground up, or from inside
/// the vault it lies on.
fn block(site: &Site, slab: &Slab, arch: Option<UnderArch>, parts: &mut Parts) {
    let low = match (slab.under, arch) {
        // Over the higher end of the vault, so that nothing shows under it.
        (Some(_), Some(arch)) => [slab.x.0, slab.x.1]
            .into_iter()
            .filter_map(|x| arch.open_at(x.clamp(arch.from, arch.to)))
            .fold(f32::NEG_INFINITY, f32::max),
        _ => site.under(&site.frame, slab.x, slab.z),
    };
    // Against the wall a step ends a finger before it, and only its top
    // goes on: the hall behind the wall does not see its side.
    let (near, far) = slab.z;
    let far = if far.abs() < 1e-3 { far - HAIR } else { far };
    let worn = treads::worn(site.stone);
    let heights = (low.min(slab.top - 0.05), slab.top);
    let step = [slab.x, heights, (near, far)];
    boxed_by(
        treads::STONES,
        &mut parts.steps,
        &site.frame,
        step,
        false,
        worn,
    );
    if far < slab.z.1 {
        let (a, b) = slab.x;
        let edge = [(a, far), (b, far), (b, slab.z.1), (a, slab.z.1)]
            .map(|(x, z)| site.frame.at(x, slab.top, z));
        Frame::panel_by(
            treads::STONES,
            &mut parts.steps,
            edge,
            Vec3::Y,
            site.frame.x,
            worn,
        );
    }
}

/// A stretch of the parapet on the open side: it follows the line of the
/// stair, rises with the steps, runs level along the landings; over the
/// arch it starts from its curve.
fn parapet(site: &Site, climb: &Climb, (stretch, over): (Stretch, bool), parts: &mut Parts) {
    let (from, to, inwards) = stretch;
    let frame = &site.frame;
    let high = PARAPET.0;
    let long = (to.0 - from.0).hypot(to.1 - from.1);
    let ahead = ((to.0 - from.0) / long, (to.1 - from.1) / long);
    let at = |turn: Turn, y: f32, deep: f32| {
        frame.at(turn.0 + inwards.0 * deep, y, turn.1 + inwards.1 * deep)
    };
    let (x, z) = (ordered(from.0, to.0), ordered(from.1, to.1));
    let low = site.under(frame, x, z);
    let steps_side = frame.x * inwards.0 + frame.z * inwards.1;
    let along = frame.x * ahead.0 + frame.z * ahead.1;
    if over {
        spandrel(site, climb, stretch, (steps_side, along), parts);
    } else {
        // Outside, at its foot, it is of big stones.
        let stones = climb.foot + STONES;
        for (deep, outwards, foot, colour) in [
            (0.0, -steps_side, stones, site.brick),
            (PARAPET.1, steps_side, low, shade(site.brick, 0.85)),
        ] {
            let face = [
                at(from, foot, deep),
                at(to, foot, deep),
                at(to, to.2 + high, deep),
                at(from, from.2 + high, deep),
            ];
            Frame::panel(&mut parts.wall, face, outwards, along, colour);
        }
        let base = [
            at(from, low, 0.0),
            at(to, low, 0.0),
            at(to, stones, 0.0),
            at(from, stones, 0.0),
        ];
        let rough = shade(site.stone, 0.88);
        Frame::panel(&mut parts.ashlar, base, -steps_side, along, rough);
    }
    coping(site, stretch, (steps_side, along), parts);
}

/// The coping of a stretch of parapet: its two faces, its underside and
/// its edges.
fn coping(
    site: &Site,
    (from, to, inwards): Stretch,
    (steps_side, along): (Vec3, Vec3),
    parts: &mut Parts,
) {
    let stone = shade(site.stone, 0.95);
    let high = PARAPET.0;
    let at = |turn: Turn, y: f32, deep: f32| {
        let (x, z) = (turn.0 + inwards.0 * deep, turn.1 + inwards.1 * deep);
        site.frame.at(x, y, z)
    };
    let (near, far) = (-COPING.1, PARAPET.1 + COPING.1);
    for (lift, toward) in [(0.0, -Vec3::Y), (COPING.0, Vec3::Y)] {
        let lid = [
            at(from, from.2 + high + lift, near),
            at(to, to.2 + high + lift, near),
            at(to, to.2 + high + lift, far),
            at(from, from.2 + high + lift, far),
        ];
        Frame::panel(&mut parts.stone, lid, toward, along, stone);
    }
    for (deep, outwards) in [(near, -steps_side), (far, steps_side)] {
        let edge = [
            at(from, from.2 + high, deep),
            at(to, to.2 + high, deep),
            at(to, to.2 + high + COPING.0, deep),
            at(from, from.2 + high + COPING.0, deep),
        ];
        Frame::panel(&mut parts.stone, edge, outwards, along, stone);
    }
}

/// The places along the wall an arch is drawn at, each with how high it is
/// open there.
fn curve(arch: UnderArch) -> Vec<(f32, f32)> {
    (0..=PIECES)
        .map(|piece| {
            let x = arch.from + (arch.to - arch.from) * f32::from(piece) / f32::from(PIECES);
            (x, arch.open_at(x).unwrap_or(arch.crown))
        })
        .collect()
}

/// The wall of a stair over its arch, on both sides, and the band of
/// bricks around the arch outside.
fn spandrel(
    site: &Site,
    climb: &Climb,
    (from, to, inwards): Stretch,
    (steps_side, along): (Vec3, Vec3),
    parts: &mut Parts,
) {
    let Some(arch) = climb.arch else { return };
    let frame = &site.frame;
    let top = |x: f32| {
        let share = (x - from.0) / (to.0 - from.0);
        from.2 + (to.2 - from.2) * share + PARAPET.0
    };
    let at = |x: f32, y: f32, deep: f32| frame.at(x, y, from.1 + inwards.1 * deep);
    let line = curve(arch);
    for pair in line.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        for (deep, outwards, colour) in [
            (0.0, -steps_side, site.brick),
            (PARAPET.1, steps_side, shade(site.brick, 0.85)),
        ] {
            let face = [
                at(x0, y0, deep),
                at(x1, y1, deep),
                at(x1, top(x1), deep),
                at(x0, top(x0), deep),
            ];
            Frame::panel(&mut parts.wall, face, outwards, along, colour);
        }
        // The band stands out of the wall by a finger, square to the curve.
        let out = |(x, y): (f32, f32)| {
            let (across, up) = (x - arch.at, y - arch.crown + arch.radius);
            let wide = 1.0 + RING.0 / arch.radius;
            (
                arch.at + across * wide,
                arch.crown - arch.radius + up * wide,
            )
        };
        let (far0, far1) = (out((x0, y0)), out((x1, y1)));
        let band = [
            at(x0, y0, -RING.1),
            at(x1, y1, -RING.1),
            at(far1.0, far1.1, -RING.1),
            at(far0.0, far0.1, -RING.1),
        ];
        let ring = shade(site.brick, 0.93);
        Frame::panel(&mut parts.wall, band, -steps_side, along, ring);
    }
}

/// The vault behind the arch, as deep as the stair is wide, the two walls
/// it stands between and the wall of the palace at its end, down to the
/// ground: a finger before the steps and the footing they hide.
fn vault(site: &Site, arch: UnderArch, width: f32, parts: &mut Parts) {
    let (frame, dark) = (&site.frame, shade(site.brick, 0.72));
    let line = curve(arch);
    let low = site.under(frame, (arch.from, arch.to), (-width, 0.0));
    let mut end = vec![(arch.from, low), (arch.to, low)];
    end.extend(line.iter().rev().copied());
    frame.upright(&mut parts.wall, -1.0, -HAIR, &end, shade(site.brick, 0.85));
    for pair in line.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let face = [
            frame.at(x0, y0, -width),
            frame.at(x1, y1, -width),
            frame.at(x1, y1, 0.0),
            frame.at(x0, y0, 0.0),
        ];
        Frame::panel(&mut parts.wall, face, -Vec3::Y, frame.z, dark);
    }
    for (end, inwards) in [(line.first(), frame.x), (line.last(), -frame.x)] {
        let Some(&(x, top)) = end else { continue };
        let jamb = [(low, -width), (low, 0.0), (top, 0.0), (top, -width)]
            .map(|(y, z)| frame.at(x, y, z) + inwards * HAIR);
        Frame::panel(&mut parts.wall, jamb, inwards, frame.z, dark);
        // Its edge, flush with the face of the stair.
        let edge = [(low, 0.0), (low, HAIR), (top, HAIR), (top, 0.0)]
            .map(|(y, by)| frame.at(x, y, -width) + inwards * by);
        Frame::panel(&mut parts.wall, edge, -frame.z, frame.x, site.brick);
    }
}

/// The pier at the foot of the parapet: a base of stone, bricks, a capital
/// of white marble under a cap of stone; and on it, if somebody saw one, a
/// beast on its plinth, that looks at who comes.
fn foot(site: &Site, climb: &Climb, pier: &Slab, beast: Option<f32>, parts: &mut Parts) {
    let frame = &site.frame;
    let (x, z, top) = (pier.x, pier.z, pier.top);
    let grown = |(low, high): Span, by: f32| (low - by, high + by);
    let shaft = [x, (climb.foot, top - CAPITAL), z];
    boxed(&mut parts.wall, frame, shaft, false, site.brick);
    let (wide, high) = BASE;
    let base = [
        grown(x, wide),
        (site.under(frame, x, z), climb.foot + high),
        grown(z, wide),
    ];
    boxed(
        &mut parts.ashlar,
        frame,
        base,
        false,
        shade(site.stone, 0.88),
    );
    // The capital flares: two courses, each wider than the one below.
    for (from, to, out) in [(0.0, 0.18, 0.02), (0.18, 0.7, 0.0), (0.7, 1.0, 0.05)] {
        let heights = (top - CAPITAL * (1.0 - from), top - CAPITAL * (1.0 - to));
        let course = [grown(x, out), heights, grown(z, out)];
        boxed(&mut parts.marble, frame, course, true, WHITE);
    }
    let cap = [grown(x, CAP), (top, top + PIER_CAP), grown(z, CAP * 0.6)];
    boxed(&mut parts.stone, frame, cap, true, shade(site.stone, 0.85));
    let Some(tall) = beast else { return };
    let (own_x, own_z) = beast_on(pier);
    let up = top + PIER_CAP;
    let plinth = [own_x, (up, up + BEAST_PLINTH), own_z];
    boxed(&mut parts.marble, frame, plinth, false, ROSY);
    // It looks away from the stair, at who is about to climb it.
    let Some((from, to, _)) = climb.parapet().next() else {
        return;
    };
    let back = frame.x * (from.0 - to.0) + frame.z * (from.1 - to.1);
    let middle = |(low, high): Span| f32::midpoint(low, high);
    let stand = upright(
        frame.at(middle(own_x), up + BEAST_PLINTH, middle(own_z)),
        Vec2::new(back.x, -back.z),
    );
    let volumes: Vec<Volume> = sitting_lion()
        .into_iter()
        .map(|volume| volume.scaled(tall))
        .collect();
    let (cell, melt) = (CARVED.0 * tall, CARVED.1 * tall);
    let look = (Surface::Marble.tile_metres(), ROSY);
    figure(&mut parts.marble, &volumes, (melt, cell), &stand, look);
}

/// The slabs of marble in the two faces of the landing at the corner.
fn tablets(site: &Site, flight: &Flight, before: f32, way: f32, parts: &mut Parts) {
    let start = flight.from;
    let marble = &mut parts.marble;
    let heights = |tablet: Tablet| {
        let (low, high) = tablet.heights;
        (site.floor + low, site.floor + high)
    };
    if let Some(tablet) = flight.trim.before {
        // On the face that looks where the front looks: across the wall.
        let (near, far) = tablet.along;
        let face = start - way * before;
        let x = ordered(face - way * PROUD, face + way * 0.02);
        let slab = [x, heights(tablet), (-far, -near)];
        boxed(marble, &site.frame, slab, true, WHITE);
    }
    if let Some(tablet) = flight.trim.beside {
        let (near, far) = tablet.along;
        let x = ordered(start - way * near, start - way * far);
        let z = (-flight.width - PROUD, -flight.width + 0.02);
        boxed(marble, &site.frame, [x, heights(tablet), z], true, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use rimini_domain::front::climb::{LANDING, RISER};
    use rimini_domain::front::{CornerFlight, Relief, SideWall, Sides, Terrace, Trim};

    use super::super::joints::on_the_slope;
    use super::super::tests::{loggia_with, points};
    use super::*;
    use crate::mesh::{Chunk, Surface};

    /// The loggia of the Arengo with its stair: from the terrace before the
    /// front up to a landing at the corner, then along the flank.
    fn palace(trim: Trim) -> rimini_domain::city::Building {
        let stair = Flight {
            from: 0.0,
            to: 11.9,
            top: 5.2,
            width: 3.1,
            corner: Some(CornerFlight {
                run: 3.3,
                top: 1.7,
                width: 2.8,
            }),
            trim,
        };
        loggia_with(Relief {
            sides: Sides::Like(Vec::new()),
            walls: vec![SideWall {
                towards: Vec2::X,
                polifore: Vec::new(),
                arched: Vec::new(),
                stair: Some(stair),
            }],
            terrace: Some(Terrace {
                depth: 4.2,
                from: 0.0,
                to: 36.5,
                round: (false, false),
            }),
            ..Relief::default()
        })
    }

    #[test]
    fn a_stair_that_turns_the_corner_starts_from_the_terrace_and_never_jumps() {
        let city = on_the_slope(palace(Trim::default()));
        let building = &city.buildings()[0];
        let level = crate::standing(&city, building);
        let floor = level + 1.0;
        let world = crate::build(&city);
        let slabs: Vec<Vec3> = world
            .chunks()
            .flat_map(|(_, chunk): (_, &Chunk)| points(chunk, Surface::Kerb))
            .collect();
        // How high one stands at a point of the plan, on the slabs: the
        // highest corner of theirs a hand away.
        let tops = |low: Vec2, high: Vec2| {
            slabs
                .iter()
                .filter(|p| {
                    let plan = Vec2::new(p.x, -p.z);
                    plan.cmpge(low - 0.01).all() && plan.cmple(high + 0.01).all()
                })
                .map(|p| p.y)
                .fold(f32::NEG_INFINITY, f32::max)
        };
        // Along the front, before its last pier (it starts at x = 35.7),
        // then the landing at the corner, then along the flank (x > 39).
        let lower: Vec<f32> = (0..10_u8)
            .map(|step| 35.7 + 0.33 * f32::from(step))
            .map(|x| tops(Vec2::new(x, -2.5), Vec2::new(x + 0.2, 0.0)))
            .collect();
        assert!((lower[0] - floor - 0.17).abs() < 1e-3, "{lower:?}");
        assert!((lower[9] - floor - 1.7).abs() < 1e-3, "{lower:?}");
        let landing = tops(Vec2::new(39.0, -2.5), Vec2::new(41.8, 0.0));
        assert!((landing - floor - 1.7).abs() < 0.18, "{landing}");
        let upper: Vec<f32> = (0..20_u8)
            .map(|step| (11.9 - LANDING) / 20.0 * f32::from(step))
            .map(|y| tops(Vec2::new(39.0, y), Vec2::new(41.8, y + 0.3)))
            .collect();
        assert!((upper[19] - floor - 5.2).abs() < 1e-3, "{upper:?}");
        for pair in lower.windows(2).chain(upper.windows(2)) {
            let rise = pair[1] - pair[0];
            assert!((0.1..=RISER + 1e-3).contains(&rise), "{rise}");
        }
    }

    #[test]
    fn a_stair_on_an_arch_has_its_lion_its_slabs_and_a_way_under_it() {
        use crate::audit::{Kind, Sampling, check};

        let slab = Tablet {
            along: (0.2, 2.2),
            heights: (0.9, 2.1),
        };
        let trim = Trim {
            beast: Some(0.9),
            before: Some(slab),
            beside: Some(slab),
            arch: Some(UnderArch {
                from: 3.0,
                to: 9.4,
                crown: 2.6,
                at: 8.8,
                radius: 6.8,
            }),
        };
        let (plain, dressed) = (
            on_the_slope(palace(Trim::default())),
            on_the_slope(palace(trim)),
        );
        let marble = |city: &rimini_domain::city::City| {
            let world = crate::build(city);
            let found: Vec<Vec3> = world
                .chunks()
                .flat_map(|(_, chunk): (_, &Chunk)| points(chunk, Surface::Marble))
                .collect();
            (world, found)
        };
        let (world, stone) = marble(&dressed);
        let building = &dressed.buildings()[0];
        let floor = crate::standing(&dressed, building) + 1.0;
        // The lion on the pier before the first step: its crown is the
        // highest marble there, over the pier, its cap and its plinth.
        let on_the_pier = |p: &&Vec3| p.x < 36.0 && -p.z < 0.0;
        let crown = stone
            .iter()
            .filter(on_the_pier)
            .map(|p| p.y)
            .fold(0.0, f32::max);
        let wanted = 1.47 + PIER_CAP + BEAST_PLINTH + 0.9;
        assert!((crown - floor - wanted).abs() < 0.05, "{}", crown - floor);
        // Two slabs, one on each outer face of the landing.
        for (axis, face) in [(0, 39.0 + 3.1 + PROUD), (2, 2.8 + PROUD)] {
            let found = stone
                .iter()
                .filter(|p| (p[axis] - face).abs() < 1e-3)
                .count();
            assert!(found >= 4, "axis {axis}: {found}");
        }
        let (_, before) = marble(&plain);
        assert!(before.len() < stone.len());
        // Under the arch one stands on the ground, as high as one is; up the
        // stair one walks over it; and what stops is what is drawn.
        let under = Vec2::new(40.5, 8.0);
        let standing =
            |city: &rimini_domain::city::City| city.standing(under).height() - city.ground(under);
        assert!(dressed.is_free(under, 0.32) && standing(&dressed) < 0.01);
        assert!(standing(&plain) > 3.0, "without an arch it is solid");
        let report = check(&dressed, &world, &Sampling::close());
        for kind in [Kind::Unseen, Kind::Unfelt, Kind::Unlaid] {
            let found: Vec<_> = report.of(kind).take(8).collect();
            assert!(found.is_empty(), "{kind:?}: {found:?}");
        }
        let low = dressed.ground(under);
        let up = dressed.support(under, low + 20.0).height();
        assert!(up > low + 3.0, "the steps are up there: {}", up - low);
    }
}
