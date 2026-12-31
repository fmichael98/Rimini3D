//! Walking (and flying) through the city.
//!
//! The walker is a body 64 cm wide with its eyes at 1.68 m. Each call to
//! [`Walker::step`] advances it by one simulation step ([`DT`]): the same
//! inputs give the same path on every machine.

use glam::{Vec2, Vec3};

use crate::city::{City, Support};
use crate::math::{approach, facing, right_of, sin_cos, to_world, wrap_angle};
use crate::units::{Axis, DT};

/// Height of the eyes above the feet, in metres.
pub const EYE_HEIGHT: f32 = 1.68;
/// Radius of the body, in metres.
pub const BODY_RADIUS: f32 = 0.32;
/// Walking speed in m/s: a brisk pace, the city is a kilometre and a half wide.
pub const WALK_SPEED: f32 = 3.2;
/// Running speed in m/s.
pub const RUN_SPEED: f32 = 7.0;
/// Flying speed in m/s.
pub const FLY_SPEED: f32 = 16.0;
/// Flying speed in m/s with the "fast" key.
pub const FLY_FAST_SPEED: f32 = 55.0;
/// How far up or down one can look, in radians.
pub const PITCH_LIMIT: f32 = 1.5;
/// Nobody flies higher than this (metres).
pub const CEILING: f32 = 600.0;

/// Height of the whole body, in metres: what begins above it is passed under.
pub const BODY_HEIGHT: f32 = 1.8;
/// The highest step a leg climbs without jumping, in metres. The steps of
/// the old palaces rise up to 25 cm (a metre in four), a kerb is 12; a bench,
/// a parapet, a low wall begin at 40 and are walls. What is higher than
/// this above the feet stops, until one jumps.
pub const STEP_RISE: f32 = 0.3;
/// How near the middle of the body comes to the side of a floor it cannot
/// step onto, in metres: the toes against the riser, not the shoulders.
pub const TOE: f32 = 0.15;
/// How quickly the eyes catch up with the feet after a step up or down, as
/// a share of what is left per second: the feet climb a step at once, the
/// head does not jerk.
pub const SETTLE: f32 = 18.0;

/// How quickly the body reaches the wanted speed, in m/s².
pub const ACCELERATION: f32 = 28.0;
/// Upward speed of a jump, in m/s: a little over a metre high, so that with
/// the leg that steps up one gets over a railing or a low wall.
pub const JUMP_SPEED: f32 = 5.2;
/// Pull of gravity, in m/s² (stronger than the real one: jumps feel crisper).
pub const GRAVITY: f32 = 12.5;

/// How the walker moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// On foot: gravity, walls, water.
    Walking,
    /// Free flight, to look at the city from above; only walls taller than
    /// the flight stop it.
    Flying,
}

/// What the person at the keyboard wants during one step.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WalkInput {
    /// Forwards (+) or backwards (−).
    pub forward: Axis,
    /// To the right (+) or to the left (−).
    pub strafe: Axis,
    /// Flying only: up (+) or down (−).
    pub climb: Axis,
    /// Run, or fly fast.
    pub fast: bool,
    /// Jump (walking only).
    pub jump: bool,
    /// Radians to turn to the left during this step.
    pub turn: f32,
    /// Radians to look further up during this step.
    pub tilt: f32,
}

/// Somebody exploring the city.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Walker {
    position: Vec2,
    /// How high what carries the feet is, above the sea: the ground, or a
    /// floor.
    ground: f32,
    /// How high the feet are above it.
    height: f32,
    /// How far the eyes still are from where the feet have put them (they
    /// lag behind a step, for an instant).
    lag: f32,
    velocity: Vec2,
    climb_speed: f32,
    yaw: f32,
    pitch: f32,
    mode: Mode,
    /// Whether what carries the feet is a floor (not the ground).
    on_a_floor: bool,
}

impl Walker {
    /// Somebody standing still on the ground, facing `yaw`.
    pub fn standing_at(position: Vec2, yaw: f32) -> Self {
        Self {
            position,
            ground: 0.0,
            height: 0.0,
            lag: 0.0,
            velocity: Vec2::ZERO,
            climb_speed: 0.0,
            yaw: wrap_angle(yaw),
            pitch: 0.0,
            mode: Mode::Walking,
            on_a_floor: false,
        }
    }

    /// Where the feet are on the plan.
    pub fn position(&self) -> Vec2 {
        self.position
    }

    /// Height of the feet above what carries them: the ground, or a floor.
    pub fn height(&self) -> f32 {
        self.height
    }

    /// Direction faced: 0 = north, positive = towards west.
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Looking up (+) or down (−), in radians.
    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    /// Walking or flying.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Speed over the ground in m/s.
    pub fn speed(&self) -> f32 {
        self.velocity.length()
    }

    /// Whether the feet are on the ground.
    pub fn is_grounded(&self) -> bool {
        self.mode == Mode::Walking && self.height <= 0.0 && self.climb_speed <= 0.0
    }

    /// How high what is under the feet is (the ground, a step, the floor
    /// of a portico), in metres above the sea, as of the last step.
    pub fn ground(&self) -> f32 {
        self.ground
    }

    /// How high the feet are, in metres above the sea.
    pub fn feet(&self) -> f32 {
        self.ground + self.height
    }

    /// Where the eyes are, in world coordinates.
    pub fn eye(&self) -> Vec3 {
        to_world(self.position, self.feet() + self.lag + EYE_HEIGHT)
    }

    /// Puts the walker on the free ground nearest to `position`, standing
    /// still and facing `yaw`.
    pub fn place(&mut self, city: &City, position: Vec2, yaw: f32) {
        *self = Self::standing_at(city.free_point_near(position, BODY_RADIUS), yaw);
        self.ground = city.standing(self.position).height();
    }

    /// Turns the head: faces `yaw` and looks up by `pitch` (within the limit).
    pub fn look(&mut self, yaw: f32, pitch: f32) {
        if yaw.is_finite() && pitch.is_finite() {
            self.yaw = wrap_angle(yaw);
            self.pitch = pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
        }
    }

    /// Hovers at a height above the ground (flying).
    pub fn hover(&mut self, height: f32) {
        if height.is_finite() {
            self.mode = Mode::Flying;
            self.height = height.clamp(0.0, CEILING);
            self.climb_speed = 0.0;
            self.lag = 0.0;
        }
    }

    /// Takes off, or comes back down. Coming down over a roof or over water,
    /// the walker lands on the nearest free ground instead.
    pub fn toggle_flight(&mut self, city: &City) {
        self.mode = match self.mode {
            Mode::Walking => {
                // From a floor one takes off at the height of that floor.
                let ground = city.ground(self.position);
                (self.height, self.ground) = (self.feet() - ground, ground);
                (self.lag, self.on_a_floor) = (0.0, false);
                Mode::Flying
            }
            Mode::Flying => {
                if !city.is_free(self.position, BODY_RADIUS) {
                    self.position = city.free_point_near(self.position, BODY_RADIUS);
                    self.velocity = Vec2::ZERO;
                }
                Mode::Walking
            }
        };
        self.climb_speed = 0.0;
    }

    /// Advances by one simulation step.
    pub fn step(&mut self, city: &City, input: &WalkInput) {
        let finite = |value: f32| if value.is_finite() { value } else { 0.0 };
        self.yaw = wrap_angle(self.yaw + finite(input.turn));
        self.pitch = (self.pitch + finite(input.tilt)).clamp(-PITCH_LIMIT, PITCH_LIMIT);

        let grounded = self.is_grounded();
        let forward = facing(self.yaw);
        let mut wish = forward * input.forward.get() + right_of(forward) * input.strafe.get();
        if wish.length_squared() > 1.0 {
            wish = wish.normalize();
        }

        match self.mode {
            Mode::Walking => {
                let speed = if input.fast { RUN_SPEED } else { WALK_SPEED };
                // In the air the legs push against nothing: little control.
                let grip = if grounded {
                    ACCELERATION
                } else {
                    ACCELERATION * 0.2
                };
                self.velocity = approach(self.velocity, wish * speed, grip * DT);
                if grounded && input.jump {
                    self.climb_speed = JUMP_SPEED;
                }
                if self.height > 0.0 || self.climb_speed > 0.0 {
                    self.climb_speed -= GRAVITY * DT;
                    self.height += self.climb_speed * DT;
                    if self.height <= 0.0 {
                        self.height = 0.0;
                        self.climb_speed = 0.0;
                    }
                }
            }
            Mode::Flying => {
                let speed = if input.fast {
                    FLY_FAST_SPEED
                } else {
                    FLY_SPEED
                };
                self.velocity = approach(self.velocity, wish * speed, ACCELERATION * 4.0 * DT);
                // Flying forwards follows the eyes: look up to gain height.
                let (looking_up, _) = sin_cos(self.pitch);
                self.climb_speed =
                    speed * (input.climb.get() * 0.6 + input.forward.get() * looking_up);
                self.height = (self.height + self.climb_speed * DT).clamp(0.0, CEILING);
            }
        }

        let before = self.position;
        let wanted = before + self.velocity * DT;
        let bounds = city.bounds();
        // Heights of obstacles are measured from the ground, not from the
        // floor one may be standing on.
        let above = self.feet() - city.ground(wanted);
        let reached = city
            .push_out(wanted, BODY_RADIUS, above)
            .clamp(bounds.min, bounds.max);
        if reached.distance_squared(wanted) > 1e-10 {
            // Something was in the way: keep only the speed that was not lost
            // against it, so the body slides along walls instead of sticking.
            let kept = (reached - before) / DT;
            self.velocity = kept.clamp_length_max(self.velocity.length());
        }
        self.position = reached;
        match self.mode {
            Mode::Walking => self.stand(city, grounded),
            Mode::Flying => {
                // Flying, the height is above the ground, whatever is built on it.
                self.ground = city.ground(reached);
                self.lag = 0.0;
            }
        }
    }

    /// Puts the feet on what carries them where the body has arrived: up a
    /// step, down a step, or into the air where the floor ends higher than
    /// a step above what is below. `grounded`: whether the feet were on
    /// something before moving.
    fn stand(&mut self, city: &City, grounded: bool) {
        let feet = self.feet();
        let support = city.support(self.position, feet);
        let onto = support.height();
        let was_on_a_floor = self.on_a_floor;
        self.on_a_floor = matches!(support, Support::Floor(_));
        // Leaving the ground with a jump is not stepping down.
        let walking = grounded && self.climb_speed <= 0.0;
        if onto >= feet || (walking && feet - onto <= STEP_RISE) {
            // A slope is followed foot by foot; a step is taken at once,
            // and the eyes follow in a moment.
            if was_on_a_floor || self.on_a_floor {
                self.lag += feet - onto;
            }
            self.height = 0.0;
            self.climb_speed = self.climb_speed.max(0.0);
        } else {
            self.height = feet - onto;
        }
        self.ground = onto;
        self.lag -= self.lag * (SETTLE * DT).min(1.0);
        if self.lag.abs() < 1e-4 {
            self.lag = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::units::TICK_RATE;

    #[test]
    fn the_eyes_follow_the_ground() {
        let city = City::new(fixtures::hilly_district_parts()).expect("a city");
        let mut walker = Walker::standing_at(Vec2::ZERO, 0.0);
        walker.place(&city, city.arrival_point(BODY_RADIUS), 0.3);
        let start = walker.position();
        assert_eq!(walker.ground(), city.ground(start));
        assert!((walker.eye().y - (city.ground(start) + EYE_HEIGHT)).abs() < 1e-6);
        // A minute of walking: the ground under the feet changes, the feet stay on it.
        let (mut lowest, mut highest) = (f32::INFINITY, f32::NEG_INFINITY);
        for _ in 0..60 * TICK_RATE {
            walker.step(&city, &ahead());
            assert_eq!(walker.height(), 0.0);
            assert_eq!(walker.ground(), city.ground(walker.position()));
            let feet = walker.eye().y - EYE_HEIGHT;
            assert!((feet - walker.ground()).abs() < 1e-5);
            lowest = lowest.min(feet);
            highest = highest.max(feet);
        }
        assert!(walker.position().distance(start) > 5.0);
        assert!(highest - lowest > 0.05, "{lowest} to {highest}");
        // Flying, the height is above the ground below.
        walker.toggle_flight(&city);
        walker.hover(40.0);
        assert!((walker.eye().y - (walker.ground() + 40.0 + EYE_HEIGHT)).abs() < 1e-4);
    }

    fn city() -> City {
        City::new(fixtures::district_parts()).expect("the fixture is a city")
    }

    fn ahead() -> WalkInput {
        WalkInput {
            forward: Axis::clamped(1.0),
            ..WalkInput::default()
        }
    }

    fn run(walker: &mut Walker, city: &City, input: &WalkInput, seconds: f32) {
        for _ in 0..(seconds * TICK_RATE as f32) as u32 {
            walker.step(city, input);
        }
    }

    #[test]
    fn walking_reaches_its_pace_and_running_is_faster() {
        let city = city();
        let start = city.arrival_point(BODY_RADIUS);
        let mut walker = Walker::standing_at(start, 0.0);
        run(&mut walker, &city, &ahead(), 1.0);
        assert!(
            (walker.speed() - WALK_SPEED).abs() < 0.01,
            "{}",
            walker.speed()
        );
        // One second minus the short start: a bit less than 3.2 m, due north.
        let walked = walker.position() - start;
        assert!(
            walked.y > 2.8 && walked.y < WALK_SPEED && walked.x.abs() < 1e-3,
            "{walked}"
        );
        run(
            &mut walker,
            &city,
            &WalkInput {
                fast: true,
                ..ahead()
            },
            1.0,
        );
        assert!((walker.speed() - RUN_SPEED).abs() < 0.01);
    }

    #[test]
    fn a_wall_stops_the_walker_and_lets_it_slide_along() {
        let city = city();
        let house = &city.buildings()[0];
        let (a, b) = house.outline().edges().next().expect("a side");
        let side = (b - a).normalize();
        let outward = right_of(side);
        // Two metres in front of the middle of the wall, walking straight at it.
        let start = (a + b) * 0.5 + outward * 2.0;
        let mut walker = Walker::standing_at(start, crate::math::yaw_towards(-outward));
        run(&mut walker, &city, &ahead(), 3.0);
        let gap = (walker.position() - a).dot(outward);
        assert!(
            (gap - BODY_RADIUS).abs() < 1e-3,
            "stopped {gap} m from the wall"
        );
        assert!(city.building_at(walker.position()).is_none());
        assert!(
            walker.speed() < 0.05,
            "no speed left against the wall: {}",
            walker.speed()
        );

        // Walking at the wall at an angle slides along it.
        let mut slider = Walker::standing_at(start, crate::math::yaw_towards(side - outward));
        run(&mut slider, &city, &ahead(), 1.5);
        assert!(
            (slider.position() - start).dot(side) > 1.0,
            "moved along the wall"
        );
        assert!((slider.position() - a).dot(outward) >= BODY_RADIUS - 1e-3);
    }

    #[test]
    fn a_jump_goes_up_and_comes_back() {
        let city = city();
        let mut walker = Walker::standing_at(city.arrival_point(BODY_RADIUS), 0.0);
        walker.step(
            &city,
            &WalkInput {
                jump: true,
                ..WalkInput::default()
            },
        );
        assert!(!walker.is_grounded());
        let mut highest = 0.0_f32;
        for _ in 0..TICK_RATE {
            walker.step(&city, &WalkInput::default());
            highest = highest.max(walker.height());
        }
        assert!(highest > 1.0 && highest < 1.2, "{highest}");
        assert!(walker.is_grounded() && walker.height() == 0.0);
    }

    #[test]
    fn flying_goes_over_houses_and_lands_beside_them() {
        let city = city();
        let house = &city.buildings()[0];
        let inside = house.outline().interior_point();
        let mut walker = Walker::standing_at(city.arrival_point(BODY_RADIUS), 0.0);
        walker.toggle_flight(&city);
        assert_eq!(walker.mode(), Mode::Flying);
        // Straight up, above every roof.
        run(
            &mut walker,
            &city,
            &WalkInput {
                climb: Axis::clamped(1.0),
                ..WalkInput::default()
            },
            6.0,
        );
        assert!(walker.height() > 50.0);
        // Hover over the house, then come down: the feet end on free ground.
        walker.position = inside;
        walker.toggle_flight(&city);
        assert_eq!(walker.mode(), Mode::Walking);
        run(&mut walker, &city, &WalkInput::default(), 8.0);
        assert!(walker.is_grounded() && city.is_free(walker.position(), BODY_RADIUS));
    }

    #[test]
    fn the_head_turns_and_the_body_hovers_on_request() {
        let city = city();
        let mut walker = Walker::standing_at(city.arrival_point(BODY_RADIUS), 0.0);
        walker.look(1.0, 9.0);
        assert_eq!((walker.yaw(), walker.pitch()), (1.0, PITCH_LIMIT));
        walker.look(f32::NAN, 0.0);
        assert_eq!(walker.yaw(), 1.0);
        walker.hover(40.0);
        assert_eq!((walker.mode(), walker.height()), (Mode::Flying, 40.0));
        // Hovering stays where it is put.
        run(&mut walker, &city, &WalkInput::default(), 1.0);
        assert_eq!(walker.height(), 40.0);
    }

    #[test]
    fn looking_is_limited_and_nonsense_input_is_ignored() {
        let city = city();
        let mut walker = Walker::standing_at(city.arrival_point(BODY_RADIUS), 0.0);
        let before = walker;
        walker.step(
            &city,
            &WalkInput {
                turn: f32::NAN,
                tilt: f32::INFINITY,
                ..WalkInput::default()
            },
        );
        assert_eq!(walker, before);
        walker.step(
            &city,
            &WalkInput {
                tilt: 9.0,
                turn: 7.0,
                ..WalkInput::default()
            },
        );
        assert_eq!(walker.pitch(), PITCH_LIMIT);
        assert!(walker.yaw().abs() <= crate::math::PI);
        assert!((walker.eye().y - EYE_HEIGHT).abs() < 1e-6);
    }

    #[test]
    fn nobody_leaves_the_map_and_two_runs_are_identical() {
        let city = city();
        let journey = |city: &City| {
            let mut walker = Walker::standing_at(city.arrival_point(BODY_RADIUS), 0.7);
            walker.toggle_flight(city);
            let east = WalkInput {
                strafe: Axis::clamped(1.0),
                fast: true,
                turn: 0.0004,
                ..ahead()
            };
            run(
                &mut walker,
                city,
                &WalkInput {
                    climb: Axis::clamped(1.0),
                    ..WalkInput::default()
                },
                3.0,
            );
            run(&mut walker, city, &east, 60.0);
            walker
        };
        let (first, second) = (journey(&city), journey(&city));
        assert_eq!(first, second);
        assert!(city.bounds().contains(first.position()));
    }
}
