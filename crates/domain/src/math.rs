//! Deterministic scalar math and the map conventions.
//!
//! Every transcendental function used by the rules goes through this module,
//! which is backed by the pure-Rust `libm`. `clippy.toml` bans the `f32`
//! equivalents in this crate, because their results differ between platforms
//! and would make two machines disagree on where a walker is.

use glam::{Vec2, Vec3};

pub use core::f32::consts::{FRAC_PI_2, PI, TAU};

/// Sine and cosine of `angle` (radians).
#[inline]
pub fn sin_cos(angle: f32) -> (f32, f32) {
    libm::sincosf(angle)
}

/// Four-quadrant arctangent of `y / x`.
#[inline]
pub fn atan2(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}

/// Arcsine; the argument is clamped to `[-1, 1]` first.
#[inline]
pub fn asin(x: f32) -> f32 {
    libm::asinf(x.clamp(-1.0, 1.0))
}

/// `e^x`.
#[inline]
pub fn exp(x: f32) -> f32 {
    libm::expf(x)
}

/// Wraps an angle to `(-PI, PI]`.
#[inline]
pub fn wrap_angle(angle: f32) -> f32 {
    // Angles already in range come back untouched, not rounded.
    if angle > -PI && angle <= PI {
        return angle;
    }
    let wrapped = (angle + PI).rem_euclid(TAU) - PI;
    if wrapped <= -PI { PI } else { wrapped }
}

/// Linear interpolation from `a` to `b`.
#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Moves `current` towards `target` by at most `max_step` (a length).
#[inline]
pub fn approach(current: Vec2, target: Vec2, max_step: f32) -> Vec2 {
    let gap = target - current;
    let distance = gap.length();
    if distance <= max_step || distance < 1e-6 {
        target
    } else {
        current + gap * (max_step / distance)
    }
}

/// A point of the plan at a height, in world coordinates.
#[inline]
pub fn to_world(plan: Vec2, height: f32) -> Vec3 {
    Vec3::new(plan.x, height, -plan.y)
}

/// The plan position below (or above) a world point.
#[inline]
pub fn to_plan(world: Vec3) -> Vec2 {
    Vec2::new(world.x, -world.z)
}

/// The direction on the plan somebody with this yaw is facing.
#[inline]
pub fn facing(yaw: f32) -> Vec2 {
    let (sin, cos) = sin_cos(yaw);
    Vec2::new(-sin, cos)
}

/// The yaw of somebody facing `direction` on the plan.
#[inline]
pub fn yaw_towards(direction: Vec2) -> f32 {
    atan2(-direction.x, direction.y)
}

/// The direction to the right of `direction` on the plan (east when facing north).
#[inline]
pub fn right_of(direction: Vec2) -> Vec2 {
    Vec2::new(direction.y, -direction.x)
}

/// Compass bearing in degrees: 0 = north, 90 = east.
#[inline]
pub fn bearing_degrees(yaw: f32) -> f32 {
    (-yaw).to_degrees().rem_euclid(360.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn north_is_up_on_the_plan_and_minus_z_in_the_world() {
        assert_eq!(
            to_world(Vec2::new(3.0, 5.0), 2.0),
            Vec3::new(3.0, 2.0, -5.0)
        );
        assert_eq!(to_plan(Vec3::new(3.0, 2.0, -5.0)), Vec2::new(3.0, 5.0));
        assert!(facing(0.0).distance(Vec2::Y) < 1e-6);
    }

    #[test]
    fn positive_yaw_turns_left_and_bearings_go_clockwise() {
        // A quarter turn to the left faces west.
        assert!(facing(FRAC_PI_2).distance(-Vec2::X) < 1e-6);
        assert!((bearing_degrees(FRAC_PI_2) - 270.0).abs() < 1e-3);
        assert!((bearing_degrees(-FRAC_PI_2) - 90.0).abs() < 1e-3);
        assert!(right_of(Vec2::Y).distance(Vec2::X) < 1e-6);
        for yaw in [-2.5, -0.3, 0.0, 1.1, 3.0] {
            assert!((wrap_angle(yaw_towards(facing(yaw)) - yaw)).abs() < 1e-5);
        }
    }

    #[test]
    fn angles_wrap_and_vectors_approach() {
        assert!((wrap_angle(TAU + 0.25) - 0.25).abs() < 1e-5);
        assert!((wrap_angle(-PI) - PI).abs() < 1e-6);
        let moved = approach(Vec2::ZERO, Vec2::new(10.0, 0.0), 3.0);
        assert!(moved.distance(Vec2::new(3.0, 0.0)) < 1e-6);
        assert_eq!(approach(Vec2::ZERO, Vec2::ONE, 5.0), Vec2::ONE);
    }
}
