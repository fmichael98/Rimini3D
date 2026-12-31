//! Time steps and input ranges.

/// Simulation steps per second. Movement is always computed in steps of
/// [`DT`], however fast the screen refreshes.
pub const TICK_RATE: u32 = 120;

/// Duration of one simulation step, in seconds.
pub const DT: f32 = 1.0 / TICK_RATE as f32;

/// A key pair or a stick: a number in `[-1, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Axis(f32);

impl Axis {
    /// Nothing pressed.
    pub const ZERO: Self = Self(0.0);

    /// Clamps any number into the range; not-a-number counts as zero.
    pub fn clamped(value: f32) -> Self {
        Self(if value.is_nan() {
            0.0
        } else {
            value.clamp(-1.0, 1.0)
        })
    }

    /// The value, guaranteed to be in `[-1, 1]`.
    pub fn get(self) -> f32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_axis_never_leaves_its_range() {
        assert_eq!(Axis::clamped(7.0).get(), 1.0);
        assert_eq!(Axis::clamped(-7.0).get(), -1.0);
        assert_eq!(Axis::clamped(f32::NAN).get(), 0.0);
        assert_eq!(Axis::clamped(0.25).get(), 0.25);
    }
}
