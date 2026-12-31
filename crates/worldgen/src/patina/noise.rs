//! Smooth noise in space, for what is uneven for no reason one can see.

use glam::Vec3;
use rimini_domain::rng::DetRng;

/// Smooth noise between 0 and 1, one lump every `size` metres.
pub(crate) fn noise(seed: u64, point: Vec3, size: f32) -> f32 {
    let scaled = point / size;
    let low = scaled.floor();
    let part = scaled - low;
    let part = part * part * (Vec3::splat(3.0) - 2.0 * part);
    let at = |x: f32, y: f32, z: f32| {
        let [x, y, z] =
            [low.x + x, low.y + y, low.z + z].map(|n| u64::from((n as i32).cast_unsigned()));
        let mixed = x.wrapping_mul(0x9E37_79B9)
            ^ y.wrapping_mul(0x0085_EBCA_6B01)
            ^ z.wrapping_mul(0xC2B2_AE35_0003);
        DetRng::new(seed ^ mixed).unit()
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let level = |y: f32| {
        let near = mix(at(0.0, y, 0.0), at(1.0, y, 0.0), part.x);
        mix(near, mix(at(0.0, y, 1.0), at(1.0, y, 1.0), part.x), part.z)
    };
    mix(level(0.0), level(1.0), part.y)
}

/// 0 up to `low`, 1 from `high` on, smooth in between.
pub(super) fn step(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_smooth_always_the_same_and_goes_everywhere_between_0_and_1() {
        let along = |at: usize| Vec3::new(at as f32 * 0.05, 1.3, -7.0);
        let all: Vec<f32> = (0..4000).map(|at| noise(7, along(at), 1.7)).collect();
        assert!(all.iter().all(|value| (0.0..=1.0).contains(value)));
        assert!(all.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.06));
        let (low, high) = all.iter().fold((1.0_f32, 0.0_f32), |(low, high), value| {
            (low.min(*value), high.max(*value))
        });
        assert!(low < 0.15 && high > 0.85, "{low} {high}");
        assert_eq!(all[11], noise(7, along(11), 1.7));
        assert_ne!(all[11], noise(8, along(11), 1.7));
    }
}
