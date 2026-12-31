//! A small random number generator whose output never changes.
//!
//! Replays, ghosts and tests rely on a seed reproducing the same race
//! forever, so the algorithm (PCG-XSH-RR 64/32) is written out here instead
//! of depending on a crate that may change its stream between releases.

/// Deterministic pseudo-random generator. Not for cryptography.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetRng {
    state: u64,
    increment: u64,
}

impl DetRng {
    const MULTIPLIER: u64 = 6_364_136_223_846_793_005;

    /// A generator whose whole stream is determined by `seed`.
    pub fn new(seed: u64) -> Self {
        let mut rng = Self {
            state: 0,
            increment: (seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) << 1) | 1,
        };
        rng.next_u32();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u32();
        rng
    }

    /// Next 32 random bits.
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old
            .wrapping_mul(Self::MULTIPLIER)
            .wrapping_add(self.increment);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        xorshifted.rotate_right((old >> 59) as u32)
    }

    /// Uniform in `0.0..1.0`.
    pub fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Uniform in `min..max`.
    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.unit()
    }

    /// Uniform integer in `0..bound` (`0` when `bound` is `0`).
    pub fn below(&mut self, bound: u32) -> u32 {
        ((u64::from(self.next_u32()) * u64::from(bound)) >> 32) as u32
    }

    /// An independent generator derived from this one, e.g. one per CPU driver.
    #[must_use]
    pub fn fork(&mut self) -> Self {
        let high = u64::from(self.next_u32());
        let low = u64::from(self.next_u32());
        Self::new((high << 32) | low)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_stream() {
        let mut a = DetRng::new(42);
        let mut b = DetRng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn different_seeds_differ() {
        let mut a = DetRng::new(1);
        let mut b = DetRng::new(2);
        assert!((0..8).any(|_| a.next_u32() != b.next_u32()));
    }

    /// Pins the algorithm: if this fails, old replays no longer reproduce.
    #[test]
    fn stream_is_frozen() {
        let mut rng = DetRng::new(1986);
        let first: Vec<u32> = (0..3).map(|_| rng.next_u32()).collect();
        assert_eq!(first, FROZEN_1986);
    }

    const FROZEN_1986: [u32; 3] = [1_457_377_723, 3_439_922_571, 388_294_460];

    #[test]
    fn ranges_hold() {
        let mut rng = DetRng::new(7);
        for _ in 0..1000 {
            let unit = rng.unit();
            assert!((0.0..1.0).contains(&unit));
            assert!(rng.below(5) < 5);
            let ranged = rng.range(-2.0, 3.0);
            assert!((-2.0..3.0).contains(&ranged));
        }
        assert_eq!(rng.below(0), 0);
    }
}
