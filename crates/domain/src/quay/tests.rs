use super::fixtures::{QUAY, STAIR, STREET, WATER, quay_spec, quayside_parts, town};
use super::*;
use crate::city::City;
use crate::math::yaw_towards;
use crate::units::{Axis, TICK_RATE};
use crate::walk::{BODY_RADIUS, STEP_RISE, WalkInput, Walker};

fn dry(_: Vec2, _: Vec2) -> Vec<(f32, f32)> {
    Vec::new()
}

/// Somebody put down at a place, walking the given way for so long.
fn walked(city: &City, from: Vec2, towards: Vec2, seconds: f32) -> Walker {
    let mut walker = Walker::standing_at(from, 0.0);
    walker.place(city, from, yaw_towards(towards));
    assert!(
        walker.position().distance(from) < 1e-3,
        "{from} is not free"
    );
    let ahead = WalkInput {
        forward: Axis::clamped(1.0),
        ..WalkInput::default()
    };
    for _ in 0..(seconds * TICK_RATE as f32) as u32 {
        walker.step(city, &ahead);
    }
    walker
}

#[test]
fn the_ground_of_a_quay_is_its_own_and_the_lattice_goes_on_around_it() {
    let town = town();
    let quay = Quay::new(&quay_spec(), &town).expect("a quay");
    let ground = town.clone().with_quays(vec![quay]);
    let at = |x: f32, y: f32| ground.height_at(Vec2::new(x, y));
    assert!((at(-20.0, -3.0) - QUAY).abs() < 1e-5);
    assert!((at(-20.0, -6.2) - STREET).abs() < 1e-5, "behind the wall");
    assert!((at(-41.0, -3.0) - STREET).abs() < 1e-5, "before it begins");
    // Up the slope, half way half as high; at its brink the town.
    assert!((at(30.0, -9.0) - f32::midpoint(QUAY, STREET)).abs() < 1e-3);
    assert!((at(30.0, -11.999) - STREET).abs() < 2e-3);
    // Whoever lays the town on the ground asks the lattice.
    assert!((ground.lattice_at(Vec2::new(-20.0, -3.0)) - STREET).abs() < 1e-5);
    assert_eq!(town.height_at(Vec2::new(-20.0, -3.0)), STREET);
    // Told from east to west it is the same quay.
    let mut turned = quay_spec();
    for line in &mut turned.lines {
        line.places.reverse();
        line.heights.reverse();
    }
    turned.brink.as_mut().expect("a brink").reverse();
    let turned = town
        .clone()
        .with_quays(vec![Quay::new(&turned, &town).expect("a quay")]);
    for point in [(-20.0, -3.0), (30.0, -9.0), (15.0, -7.0)] {
        let point = Vec2::from(point);
        assert!((turned.height_at(point) - ground.height_at(point)).abs() < 1e-3);
    }
}

#[test]
fn every_facet_turns_the_same_way_and_together_they_cover_the_quay() {
    let quay = Quay::new(&quay_spec(), &town()).expect("a quay");
    let mut covered = 0.0;
    for facet in quay.facets() {
        let [a, b, c] = facet.corners();
        let area = (b.0 - a.0).perp_dot(c.0 - a.0) * 0.5;
        assert!(area > 0.0);
        covered += area;
        for (place, height) in facet.corners() {
            assert!((facet.height_at(place) - height).abs() < 1e-4 && facet.holds(place));
        }
    }
    assert!((covered - quay.outline().area()).abs() < 1e-2, "{covered}");
    // The slope is cut where the lattice bends (every ten metres here).
    assert!(
        quay.facets()
            .iter()
            .filter(|facet| facet.laid() == Laid::Grass)
            .count()
            >= 5
    );
}

#[test]
fn a_wall_stands_where_the_ground_falls_and_none_where_it_slopes() {
    let town = town();
    let quay = Quay::new(&quay_spec(), &town).expect("a quay");
    let ground = town.with_quays(vec![quay.clone()]);
    let falls = quay.falls(&ground, &dry);
    let mut along_the_foot = 0.0;
    for fall in &falls {
        let ahead = (fall.to - fall.from).normalize();
        // The lower side, the quay, is on the right.
        let below = fall.from.midpoint(fall.to) + Vec2::new(ahead.y, -ahead.x) * 0.1;
        assert!(quay.height_at(below).is_some(), "{fall:?}");
        assert!(fall.high.0 >= fall.low.0 && fall.high.1 >= fall.low.1);
        assert!(fall.high.0.max(fall.high.1) <= STREET + 0.11);
        if fall.from.y == -6.0 && fall.to.y == -6.0 {
            along_the_foot += fall.from.distance(fall.to);
        }
        assert!(
            fall.from.y > -11.9 || fall.to.y > -11.9,
            "a wall at the brink: {fall:?}"
        );
    }
    assert!(
        (along_the_foot - 50.0).abs() < 1e-3,
        "{along_the_foot} m of wall"
    );
    // Over water there is none: the bank is there.
    let wet = |_: Vec2, _: Vec2| vec![(0.0, 1.0)];
    assert_eq!(quay.falls(&ground, &wet), Vec::new());
    // Nor around what floats.
    let afloat = QuaySpec {
        afloat: true,
        ..quay_spec()
    };
    let afloat = Quay::new(&afloat, &ground).expect("a landing stage");
    assert_eq!(afloat.falls(&ground, &dry), Vec::new());
}

#[test]
fn the_walls_across_its_ends_can_be_of_something_else() {
    let town = town();
    let spec = QuaySpec {
        brink: None,
        strips: vec![quay_spec().strips[0]; quay_spec().lines.len() - 1],
        ends: Some((Masonry::Marble, None)),
        ..quay_spec()
    };
    let quay = Quay::new(&spec, &town).expect("a basin");
    let ground = town.with_quays(vec![quay.clone()]);
    let falls = quay.falls(&ground, &dry);
    let (first, last) = (
        spec.lines[0].places[0].x,
        spec.lines[0].places.last().map_or(0.0, |at| at.x),
    );
    let across = |fall: &Fall| {
        [first, last]
            .iter()
            .any(|end| (fall.from.x - end).abs() < 1e-3 && (fall.to.x - end).abs() < 1e-3)
    };
    assert!(falls.iter().any(across) && falls.iter().any(|fall| !across(fall)));
    for fall in &falls {
        let marble = fall.wall.0 == Masonry::Marble;
        assert_eq!(marble, across(fall), "{fall:?}");
    }
}

#[test]
fn where_two_quays_meet_at_one_height_there_is_no_wall_between_them() {
    let town = town();
    let part = |stations: std::ops::Range<usize>, height: f32| {
        let mut spec = quay_spec();
        for line in &mut spec.lines {
            line.places = line.places[stations.clone()].to_vec();
            line.heights = vec![height; stations.len()];
        }
        spec.brink = None;
        spec.strips.pop();
        spec.id = ElementId(10 + stations.start as u64);
        Quay::new(&spec, &town).expect("a quay")
    };
    let between = |falls: &[Fall]| {
        let there = |at: Vec2| (at.x + 15.0).abs() < 1e-3;
        falls
            .iter()
            .filter(|fall| there(fall.from) && there(fall.to))
            .count()
    };
    for (height, walls) in [(QUAY, 0), (1.2, 1)] {
        let (west, east) = (part(0..2, QUAY), part(1..4, height));
        let ground = town.clone().with_quays(vec![west.clone(), east.clone()]);
        let (of_west, of_east) = (west.falls(&ground, &dry), east.falls(&ground, &dry));
        // One wall, told by the lower of the two.
        assert_eq!((between(&of_west) > 0, between(&of_east)), (walls > 0, 0));
    }
}

#[test]
fn what_is_no_quay_is_refused() {
    let wrong = |change: &dyn Fn(&mut QuaySpec)| {
        let mut spec = quay_spec();
        change(&mut spec);
        Quay::new(&spec, &town()).is_err()
    };
    assert!(!wrong(&|_| {}));
    assert!(wrong(&|spec| {
        spec.lines.pop();
    }));
    assert!(wrong(&|spec| {
        spec.lines[1].places.pop();
    }));
    assert!(wrong(&|spec| spec.lines[0].heights[2] = f32::NAN));
    assert!(wrong(&|spec| spec.strips.clear()));
    assert!(wrong(
        &|spec| spec.lines[1].places[1] = spec.lines[0].places[1]
    ));
    // The foot beyond the water at one end: the lines cross.
    assert!(wrong(&|spec| spec.lines[1].places[0].y = 9.0));
    // A bank as steep as a wall is a wall.
    assert!(wrong(&|spec| {
        spec.brink = Some(
            spec.lines[1]
                .places
                .iter()
                .map(|at| *at - Vec2::Y)
                .collect(),
        );
    }));
}

#[test]
fn one_walks_along_a_quay_against_its_wall_and_up_its_stair() {
    let city = City::new(quayside_parts()).expect("a bank");
    // On the quay one is stopped by the wall, and by the edge of the water.
    let south = walked(&city, Vec2::new(-10.0, -3.0), -Vec2::Y, 4.0);
    assert!(
        (south.position().y - (BODY_RADIUS - 6.0)).abs() < 0.01,
        "{:?}",
        south.position()
    );
    assert!((south.feet() - QUAY).abs() < 1e-4);
    let north = walked(&city, Vec2::new(-10.0, -3.0), Vec2::Y, 4.0);
    assert!(
        (north.position().y + BODY_RADIUS).abs() < 0.01,
        "{:?}",
        north.position()
    );
    assert!(north.feet() > WATER);
    // Up the slope of grass one comes to the street.
    let up = walked(&city, Vec2::new(30.0, -3.0), -Vec2::Y, 9.0);
    assert!((up.feet() - STREET).abs() < 1e-3 && up.position().y < -12.0);
    // Up the stair, step by step, and off it onto the street.
    let mut walker = Walker::standing_at(STAIR.0, 0.0);
    walker.place(&city, STAIR.0 - Vec2::X, yaw_towards(Vec2::X));
    let ahead = WalkInput {
        forward: Axis::clamped(1.0),
        ..WalkInput::default()
    };
    let mut feet = walker.feet();
    while walker.position().x < STAIR.1.x {
        walker.step(&city, &ahead);
        let rise = walker.feet() - feet;
        assert!((-1e-4..STEP_RISE).contains(&rise), "a rise of {rise}");
        feet = walker.feet();
    }
    walker.look(yaw_towards(-Vec2::Y), 0.0);
    for _ in 0..3 * TICK_RATE {
        walker.step(&city, &ahead);
    }
    assert!((walker.feet() - STREET).abs() < 1e-3, "{}", walker.feet());
    assert!(walker.position().y < -7.0);
}

#[test]
fn from_above_one_falls_onto_the_quay_and_does_not_climb_back() {
    let city = City::new(quayside_parts()).expect("a bank");
    let mut walker = Walker::standing_at(Vec2::new(0.0, -9.0), 0.0);
    walker.place(&city, Vec2::new(0.0, -9.0), yaw_towards(Vec2::Y));
    assert!((walker.feet() - STREET).abs() < 1e-4);
    let ahead = WalkInput {
        forward: Axis::clamped(1.0),
        ..WalkInput::default()
    };
    let mut highest_drop = 0.0_f32;
    for _ in 0..5 * TICK_RATE {
        walker.step(&city, &ahead);
        highest_drop = highest_drop.max(walker.height());
    }
    assert!(highest_drop > 3.0, "one falls, and is not put down");
    assert!((walker.feet() - QUAY).abs() < 1e-4 && walker.position().y > -5.7);
    walker.look(yaw_towards(-Vec2::Y), 0.0);
    for _ in 0..5 * TICK_RATE {
        walker.step(&city, &ahead);
    }
    assert!((walker.feet() - QUAY).abs() < 1e-4 && walker.position().y > -5.7);
}

#[test]
fn a_wall_ends_where_another_quay_begins_and_none_stands_inside_one_told_before() {
    // A platform a metre and a half higher than the town, and a strip as
    // high as the platform that runs into it and comes out on the other side.
    let ground = town();
    let level = |name: u64, corners: [(f32, f32); 4]| QuaySpec {
        id: ElementId(name),
        lines: [[0, 1], [3, 2]]
            .map(|line| QuayLine {
                places: line.map(|index| Vec2::from(corners[index])).to_vec(),
                heights: vec![STREET + 1.5; 2],
            })
            .to_vec(),
        front: None,
        brink: None,
        strips: vec![Laid::Grass],
        along: None,
        wall: (Masonry::Corten, None),
        ends: None,
        growth: 0.0,
        afloat: false,
    };
    // Askew, so that no side runs along another.
    let platform = level(1, [(12.0, 2.0), (12.4, -2.0), (8.4, -2.4), (8.0, 1.6)]);
    let strip = level(2, [(20.0, 0.5), (20.0, -0.5), (9.0, -0.5), (9.0, 0.5)]);
    let quays =
        [&platform, &strip].map(|spec| Quay::new(spec, &ground).expect("a quay").all_around());
    let ground = ground.with_quays(quays.to_vec());
    let falls: Vec<Fall> = quays
        .iter()
        .flat_map(|quay| quay.falls(&ground, &|_, _| Vec::new()))
        .collect();
    let mut long = 0.0;
    for fall in &falls {
        // Every wall is as high at one end as at the other: none is a blade
        // that comes to nothing where the other quay begins.
        for (low, high) in [(fall.low.0, fall.high.0), (fall.low.1, fall.high.1)] {
            assert!((high - low - 1.5).abs() < 0.01, "{fall:?}");
        }
        // The two are one level place: no wall between them.
        let middle = fall.from.midpoint(fall.to);
        let around = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y];
        let low = around.map(|step| ground.height_at(middle + step * 0.1) < STREET + 1.0);
        assert!(low.contains(&true), "a wall inside, at {middle}");
        long += fall.from.distance(fall.to);
    }
    // All the way around both, once: four sides of four metres and what the
    // strip has outside, less the metre it is wide where they meet.
    assert!(
        (long - (16.16 - 1.0 + 7.75 * 2.0 + 1.0)).abs() < 0.3,
        "{long}"
    );
}
