//! Smooth numbers for a place of the plan: the same place, the same number,
//! whoever asks. What changes slowly over a street or a square hangs on
//! them: how dirty the stones are, how far the hand that laid them strayed.

use glam::Vec2;

/// How far the arcs of a paving stray from the lines they were set out by,
/// in metres, and over what length: a hand's breadth in a dozen steps. The
/// cusps of real arcs are not ruled across a square, and yet no cube is
/// stretched by it: a cube is as large as it was to a few parts in a hundred.
const STRAYING: (f32, f32) = (0.13, 9.0);

/// A number between 0 and 1 that waves over about `length` metres.
pub(super) fn wave(at: Vec2, length: f32, seed: u32) -> f32 {
    fn knot(x: i32, y: i32, seed: u32) -> f32 {
        let mut mixed = (x as u32)
            .wrapping_mul(0x9E37_79B1)
            .wrapping_add((y as u32).wrapping_mul(0x85EB_CA77))
            .wrapping_add(seed.wrapping_mul(0xC2B2_AE3D));
        mixed ^= mixed >> 15;
        mixed = mixed.wrapping_mul(0x2C1B_3C6D);
        mixed ^= mixed >> 12;
        (mixed >> 8) as f32 / (1 << 24) as f32
    }
    let scaled = at / length;
    let (column, row) = (scaled.x.floor(), scaled.y.floor());
    let part = scaled - Vec2::new(column, row);
    let ease = part * part * (Vec2::splat(3.0) - 2.0 * part);
    let (column, row) = (column as i32, row as i32);
    let low =
        knot(column, row, seed) + (knot(column + 1, row, seed) - knot(column, row, seed)) * ease.x;
    let high = knot(column, row + 1, seed)
        + (knot(column + 1, row + 1, seed) - knot(column, row + 1, seed)) * ease.x;
    low + (high - low) * ease.y
}

/// How far from where it was set out a cube was laid at a place, in metres.
pub(super) fn straying(at: Vec2) -> Vec2 {
    let (most, length) = STRAYING;
    Vec2::new(wave(at, length, 3) - 0.5, wave(at, length, 4) - 0.5) * 2.0 * most
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paving_strays_by_a_hand_and_stretches_no_cube() {
        let mut farthest = 0.0_f32;
        for step in 0..4000 {
            let at = Vec2::new(
                step as f32 * 0.731 - 900.0,
                (step % 97) as f32 * 1.37 - 60.0,
            );
            let here = straying(at);
            farthest = farthest.max(here.length());
            // A metre away it has strayed nearly as much, whichever way.
            for way in [Vec2::X, Vec2::Y] {
                let stretch = straying(at + way).distance(here);
                assert!(stretch < 0.06, "{stretch} m in one at {at}");
            }
        }
        let (most, _) = STRAYING;
        assert!(
            (most * 0.7..most * 1.5).contains(&farthest),
            "{farthest} m at most"
        );
    }
}
