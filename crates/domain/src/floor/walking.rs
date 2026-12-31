//! Walking where the city has floors: into a portico, up and down its
//! steps, around its piers. The rule under test: only what is drawn stops.

use glam::Vec2;

use super::fixtures::{self, LOGGIA, PALACE};
use crate::city::{City, Support};
use crate::math::yaw_towards;
use crate::units::{Axis, DT, TICK_RATE};
use crate::walk::{BODY_RADIUS, EYE_HEIGHT, Mode, STEP_RISE, TOE, WalkInput, Walker};

fn square() -> City {
    City::new(fixtures::square_parts()).expect("a square")
}

fn ahead() -> WalkInput {
    WalkInput {
        forward: Axis::clamped(1.0),
        ..WalkInput::default()
    }
}

/// Somebody standing at a point of the square, looking the given way.
fn walker_at(city: &City, at: Vec2, towards: Vec2) -> Walker {
    let mut walker = Walker::standing_at(at, 0.0);
    walker.place(city, at, yaw_towards(towards));
    assert!(walker.position().distance(at) < 1e-3, "{at} is not free");
    walker
}

fn run(walker: &mut Walker, city: &City, input: &WalkInput, seconds: f32) {
    for _ in 0..(seconds * TICK_RATE as f32) as u32 {
        walker.step(city, input);
    }
}

/// The middle of an arch of a building of the square, along its front.
fn arch(city: &City, building: usize, bay: usize) -> f32 {
    let front = city.buildings()[building].front().expect("its front");
    front.from().x + front.axes().nth(bay).expect("an arch")
}

#[test]
fn one_walks_into_a_portico_up_its_steps_as_far_as_the_wall_at_the_back() {
    let city = square();
    let axis = arch(&city, 0, 3);
    let mut walker = walker_at(&city, Vec2::new(axis, -4.0), Vec2::Y);
    assert_eq!(walker.ground(), 0.0);
    // Step by step: the feet never leave what carries them, never rise by
    // more than a step at once, and the eyes never jerk.
    let (mut feet, mut eyes, mut climbed) = (0.0, walker.eye().y, Vec::new());
    for _ in 0..4 * TICK_RATE {
        walker.step(&city, &ahead());
        assert_eq!(walker.height(), 0.0);
        let rise = walker.feet() - feet;
        assert!((0.0..=STEP_RISE).contains(&rise), "a rise of {rise}");
        if rise > 0.01 {
            climbed.push(walker.feet());
        }
        assert!((walker.eye().y - eyes).abs() < 0.05, "the eyes jump");
        (feet, eyes) = (walker.feet(), walker.eye().y);
    }
    // Four steps of 19.5 cm, the last is the floor.
    assert_eq!(climbed.len(), 4, "{climbed:?}");
    assert!((walker.ground() - 0.78).abs() < 1e-5);
    assert!(matches!(
        city.support(walker.position(), walker.feet()),
        Support::Floor(_)
    ));
    // Inside the building, under its portico, against the wall at the back.
    let palace = &city.buildings()[0];
    assert!(palace.covers(walker.position()));
    let depth = palace.front().expect("its front").depth();
    assert!((walker.position().y - (depth - BODY_RADIUS)).abs() < 1e-3);
    assert!(walker.speed() < 0.05);
    // The eyes have caught up with the feet.
    assert!((walker.eye().y - (0.78 + EYE_HEIGHT)).abs() < 1e-3);
    // And back out, down the same steps, onto the square.
    walker.look(yaw_towards(-Vec2::Y), 0.0);
    run(&mut walker, &city, &ahead(), 4.0);
    assert!(walker.position().y < -2.0 && walker.ground() == 0.0);
    assert!(walker.is_grounded());
}

#[test]
fn a_pier_stops_from_the_square_and_from_inside_and_one_walks_around_it() {
    let city = square();
    let front = city.buildings()[0].front().expect("its front");
    let pier = arch(&city, 0, 2) + front.spacing() * 0.5;
    // Straight at the pier from the square: stopped by the pedestal before
    // it, 30 cm out of its face.
    let mut walker = walker_at(&city, Vec2::new(pier, -4.0), Vec2::Y);
    run(&mut walker, &city, &ahead(), 3.0);
    assert!(
        (walker.position().y + 0.3 + BODY_RADIUS).abs() < 1e-3,
        "{}",
        walker.position()
    );
    assert_eq!(walker.ground(), 0.0);
    // At an angle: one slides along it to the arch beside it, and goes in.
    let mut slider = walker_at(&city, Vec2::new(pier, -4.0), Vec2::new(0.35, 1.0));
    run(&mut slider, &city, &ahead(), 5.0);
    assert!(slider.position().y > front.thick(), "{}", slider.position());
    assert!((slider.ground() - 0.78).abs() < 1e-5);
    // From inside the portico, along its floor: the back of the pier is free
    // to pass (the portico is 4.6 m deep behind it), its sides are not.
    let inside = Vec2::new(arch(&city, 0, 2), 3.5);
    assert!(city.is_free(inside, BODY_RADIUS));
    let mut along = walker_at(&city, inside, Vec2::X);
    run(&mut along, &city, &ahead(), 4.0);
    assert!(
        along.position().x > pier + 4.0,
        "walked past the pier inside"
    );
    // Towards the square through the pier: no.
    let behind = Vec2::new(pier, 3.0);
    let mut out = walker_at(&city, behind, -Vec2::Y);
    run(&mut out, &city, &ahead(), 3.0);
    assert!((out.position().y - (front.thick() + BODY_RADIUS)).abs() < 1e-3);
    // The two ends of the portico are walled.
    let mut west = walker_at(&city, inside, -Vec2::X);
    run(&mut west, &city, &ahead(), 8.0);
    assert!((west.position().x - (PALACE.x + BODY_RADIUS)).abs() < 1e-3);
}

#[test]
fn the_columns_at_the_ends_of_a_front_stand_in_the_way() {
    let city = square();
    let front = city.buildings()[0].front().expect("its front");
    // In front of the end pier a column stands on its pedestal, out of the wall.
    let middle = PALACE.x + front.corners().0 * 0.5;
    let mut walker = walker_at(&city, Vec2::new(middle, -4.0), Vec2::Y);
    run(&mut walker, &city, &ahead(), 3.0);
    let stopped = walker.position().y;
    assert!(stopped < -0.9 && stopped > -1.4, "{stopped}");
}

#[test]
fn the_steps_of_a_loggia_are_climbed_from_the_front_and_from_their_ends() {
    let city = square();
    let front = city.buildings()[1].front().expect("its front");
    let axis = arch(&city, 1, 0);
    let mut walker = walker_at(&city, Vec2::new(axis, -5.0), Vec2::Y);
    run(&mut walker, &city, &ahead(), 5.0);
    assert!((walker.ground() - 1.0).abs() < 1e-5);
    assert!((walker.position().y - (front.depth() - BODY_RADIUS)).abs() < 1e-3);
    // In front of a pier the steps are the same; its plinth, a hand out of
    // the wall and too high to step on, stops on the third.
    let pier = axis + front.spacing() * 0.5;
    let mut blocked = walker_at(&city, Vec2::new(pier, -5.0), Vec2::Y);
    run(&mut blocked, &city, &ahead(), 5.0);
    assert!((blocked.ground() - 0.75).abs() < 1e-5);
    assert!((blocked.position().y + 0.15 + BODY_RADIUS).abs() < 1e-3);
    // From beyond the end of the front, walking along it over the ends of the steps:
    // the plinths of the piers keep him on the third.
    let mut sideways = walker_at(&city, Vec2::new(LOGGIA.x - 4.0, -0.2), Vec2::X);
    run(&mut sideways, &city, &ahead(), 3.0);
    assert!(
        sideways.position().x > LOGGIA.x + 2.0,
        "{}",
        sideways.position()
    );
    assert!((sideways.ground() - 0.75).abs() < 1e-5);
}

#[test]
fn a_floor_higher_than_a_step_is_a_low_wall_until_one_jumps() {
    let palace = fixtures::high_stepped_palace().expect("a palace");
    let city = City::new(fixtures::square_with(vec![palace])).expect("a square");
    let axis = arch(&city, 0, 3);
    let mut walker = walker_at(&city, Vec2::new(axis, -4.0), Vec2::Y);
    run(&mut walker, &city, &ahead(), 3.0);
    // The toes against the riser, 26 cm in front of the face of the palace.
    assert_eq!(walker.ground(), 0.0);
    assert!(
        (walker.position().y - (-0.26 - TOE)).abs() < 1e-3,
        "{}",
        walker.position()
    );
    // Jumping against it, one lands on it.
    let jumping = WalkInput {
        jump: true,
        ..ahead()
    };
    run(&mut walker, &city, &jumping, 1.5);
    assert!((walker.ground() - 0.78).abs() < 1e-5, "{}", walker.ground());
    assert!(walker.position().y > 0.0);
    run(&mut walker, &city, &WalkInput::default(), 1.0);
    // Walking back off its edge one falls to the square: the feet come down
    // through the air, they are not put down at once.
    walker.look(yaw_towards(-Vec2::Y), 0.0);
    let mut in_the_air = 0;
    for _ in 0..3 * TICK_RATE {
        walker.step(&city, &ahead());
        in_the_air += u32::from(!walker.is_grounded());
    }
    assert!(walker.ground() == 0.0 && walker.is_grounded());
    // Falling 78 cm takes a third of a second.
    assert!(
        (30..60).contains(&in_the_air),
        "{in_the_air} steps in the air"
    );
}

#[test]
fn one_stands_under_a_portico_and_nowhere_else_inside_a_palace() {
    let city = square();
    let front = city.buildings()[0].front().expect("its front");
    let axis = arch(&city, 0, 1);
    for free in [
        Vec2::new(axis, 3.0),
        Vec2::new(axis, 0.7),
        Vec2::new(axis, -3.0),
    ] {
        assert!(city.is_free(free, BODY_RADIUS), "{free}");
    }
    let pier = axis + front.spacing() * 0.5;
    for taken in [
        // In a pier, behind the wall at the back, in the wall itself.
        Vec2::new(pier, 0.7),
        Vec2::new(axis, 8.0),
        Vec2::new(axis, front.depth() - 0.1),
    ] {
        assert!(!city.is_free(taken, BODY_RADIUS), "{taken}");
    }
    // Who is put down in the hall behind the portico lands somewhere free.
    let landed = city.free_point_near(Vec2::new(axis, 12.0), BODY_RADIUS);
    assert!(city.is_free(landed, BODY_RADIUS));
    // Put down under the portico, one stands on its floor.
    assert_eq!(city.standing(Vec2::new(axis, 3.0)), Support::Floor(0.78));
    assert_eq!(city.standing(Vec2::new(axis, -3.0)), Support::Ground(0.0));
    let mut walker = Walker::standing_at(Vec2::ZERO, 0.0);
    walker.place(&city, Vec2::new(axis, 3.0), 0.0);
    assert_eq!((walker.ground(), walker.height()), (0.78, 0.0));
}

#[test]
fn where_the_square_slopes_the_steps_go_down_to_it_and_the_portico_is_level() {
    let city = City::new(fixtures::sloping_square_parts()).expect("a square");
    for (building, bays) in [(0, 7), (1, 6)] {
        let palace = &city.buildings()[building];
        let front = palace.front().expect("its front");
        let level = crate::standing::level(city.terrain(), palace);
        let mut climbed = Vec::new();
        for bay in 0..bays {
            let axis = arch(&city, building, bay);
            let start = Vec2::new(axis, -6.0);
            let mut walker = walker_at(&city, start, Vec2::Y);
            assert_eq!(walker.ground(), city.ground(start));
            let (mut feet, mut steps) = (walker.feet(), 0);
            for _ in 0..5 * TICK_RATE {
                walker.step(&city, &ahead());
                // No step is higher than a leg lifts, wherever the ground is.
                assert_eq!(walker.height(), 0.0, "in the air at bay {bay}");
                let rise = walker.feet() - feet;
                assert!(
                    rise <= STEP_RISE,
                    "bay {bay} of {building}: a rise of {rise}"
                );
                steps += usize::from(rise > 0.05);
                feet = walker.feet();
            }
            assert!(
                walker.position().y > front.thick(),
                "bay {bay} of {building}"
            );
            // The same floor under every arch, wherever the ground outside is.
            assert!((walker.ground() - (level + front.floor())).abs() < 1e-4);
            climbed.push(steps);
        }
        // The square rises to the east: at the west end, where it lies
        // furthest below the level the palace stands at, there are more
        // steps than the four that were measured, and more than at the east end.
        let (west, east) = (climbed[0], climbed[bays - 1]);
        assert!(west > 4 && east < west, "{climbed:?}");
    }
}

#[test]
fn flying_one_takes_off_from_a_floor_and_meets_the_wall_over_an_arch() {
    let city = square();
    let axis = arch(&city, 0, 3);
    let mut walker = walker_at(&city, Vec2::new(axis, 3.0), -Vec2::Y);
    let eyes = walker.eye();
    walker.toggle_flight(&city);
    assert_eq!(walker.mode(), Mode::Flying);
    assert!(
        (walker.eye() - eyes).length() < 1e-5,
        "taking off moves nobody"
    );
    // Out through the arch at the height of the floor: nothing stops.
    run(&mut walker, &city, &ahead(), 1.0);
    assert!(walker.position().y < -5.0);
    // Back at the height of the first windows: the wall over the arch is there.
    walker.hover(9.0);
    walker.look(yaw_towards(Vec2::Y), 0.0);
    run(&mut walker, &city, &ahead(), 2.0);
    assert!(walker.position().y < 1.0, "{}", walker.position());
    assert!(walker.speed() < 0.05);
}

#[test]
fn two_walks_through_a_portico_are_the_same_walk() {
    let city = square();
    let walk = || {
        let mut walker = walker_at(
            &city,
            Vec2::new(arch(&city, 0, 0), -6.0),
            Vec2::new(0.1, 1.0),
        );
        let weaving = WalkInput {
            strafe: Axis::clamped(0.4),
            turn: -0.3 * DT,
            ..ahead()
        };
        run(&mut walker, &city, &ahead(), 2.5);
        run(&mut walker, &city, &weaving, 6.0);
        walker
    };
    let (first, second) = (walk(), walk());
    assert_eq!(first, second);
    assert!(first.ground() > 0.7, "it ends under the portico");
}

#[test]
fn steps_and_a_platform_somebody_wrote_down_are_climbed_wherever_the_ground_is() {
    use crate::floor::{Floor, PALE_STONE, Under, Walkway};
    use crate::matter::Matter;

    for parts in [fixtures::square_parts(), fixtures::sloping_square_parts()] {
        let mut parts = parts;
        // Five steps of 16 cm climbing north in the middle of the square,
        // and the platform they lead to, 80 cm above the ground.
        let foot = (Vec2::new(40.0, -20.0), Vec2::new(44.0, -20.0));
        let landing = [
            Vec2::new(40.0, -18.4),
            Vec2::new(44.0, -18.4),
            Vec2::new(44.0, -14.0),
            Vec2::new(40.0, -14.0),
        ];
        let landing = Floor::new(landing, 0.8, Under::Solid, Matter::Paving).expect("a floor");
        parts.walkways = vec![
            Walkway::steps(foot, 5, (0.32, 0.16), PALE_STONE).expect("steps"),
            Walkway::platform(landing),
        ];
        let city = City::new(parts).expect("a square");
        assert_eq!(
            city.floors()
                .iter()
                .filter(|floor| floor.covers(Vec2::new(42.0, -19.9)))
                .count(),
            1
        );
        let mut walker = walker_at(&city, Vec2::new(42.0, -24.0), Vec2::Y);
        let mut feet = walker.feet();
        for _ in 0..2 * TICK_RATE {
            walker.step(&city, &ahead());
            assert!(walker.height() == 0.0 && walker.feet() - feet <= STEP_RISE);
            feet = walker.feet();
        }
        // On the platform: 80 cm above the ground where it stands.
        let on_it = walker.position();
        assert!(on_it.y > -18.4 && on_it.y < -14.0, "{on_it}");
        let ground = city.ground(Vec2::new(42.0, -16.2));
        assert!(
            (walker.ground() - ground - 0.8).abs() < 0.1,
            "{}",
            walker.ground() - ground
        );
        assert!(matches!(city.standing(on_it), Support::Floor(_)));
        // From its side, with no steps, it is a low wall.
        let mut beside = walker_at(&city, Vec2::new(47.0, -16.0), -Vec2::X);
        run(&mut beside, &city, &ahead(), 2.0);
        assert!(
            (beside.position().x - (44.0 + TOE)).abs() < 1e-3,
            "{}",
            beside.position()
        );
        // Off its far end one falls back to the square.
        run(&mut walker, &city, &ahead(), 2.0);
        assert!(walker.position().y > -14.0 && walker.is_grounded());
        assert_eq!(walker.ground(), city.ground(walker.position()));
    }
}

#[test]
fn one_stands_on_what_lies_on_a_solid_floor_and_not_on_a_balcony_over_it() {
    use crate::floor::{Floor, Under, Walkway};
    use crate::matter::Matter;

    let at = Vec2::new(42.0, -16.0);
    let piece = |half: f32, height: f32, under: Under| {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let outline = corners.map(|(x, y)| at + Vec2::new(x, y) * half);
        Walkway::platform(Floor::new(outline, height, under, Matter::Wood).expect("a floor"))
    };
    let mut parts = fixtures::square_parts();
    // The seat of a bench on its side, and a balcony three metres up.
    parts.walkways = vec![
        piece(0.2, 0.36, Under::Solid),
        piece(0.4, 0.44, Under::Open(0.36)),
        piece(1.0, 3.0, Under::Open(2.8)),
    ];
    let city = City::new(parts).expect("a square");
    let above = |off: f32| {
        let place = at + Vec2::X * off;
        city.standing(place).height() - city.ground(place)
    };
    assert!((above(0.0) - 0.44).abs() < 1e-4, "{}", above(0.0));
    // Beside it, under the balcony: on the ground.
    assert!(above(0.7).abs() < 1e-4, "{}", above(0.7));
}
