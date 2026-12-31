//! Repeating noise: the raw material of every texture.
//!
//! All functions take coordinates in *cells* and a `period` (cells across,
//! cells down): the pattern repeats exactly every period, so textures built
//! from them tile without seams. Different periods across and down give
//! stretched patterns: streaks, wood grain.

/// A pseudo-random number in `[0, 1)` for a lattice point.
pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut state = (x as u32).wrapping_mul(0x85EB_CA6B)
        ^ (y as u32).wrapping_mul(0xC2B2_AE35)
        ^ seed.wrapping_mul(0x27D4_EB2F);
    state ^= state >> 15;
    state = state.wrapping_mul(0x2C1B_3C6D);
    state ^= state >> 12;
    state = state.wrapping_mul(0x297A_2D39);
    state ^= state >> 15;
    (state >> 8) as f32 / (1 << 24) as f32
}

fn wrap(x: i32, y: i32, period: (i32, i32)) -> (i32, i32) {
    (x.rem_euclid(period.0.max(1)), y.rem_euclid(period.1.max(1)))
}

/// Smooth noise in `[0, 1]`: one random value per cell corner, blended.
pub fn value(x: f32, y: f32, period: (i32, i32), seed: u32) -> f32 {
    let (cell_x, cell_y) = (x.floor(), y.floor());
    let (fx, fy) = (x - cell_x, y - cell_y);
    let (ix, iy) = (cell_x as i32, cell_y as i32);
    let corner = |dx: i32, dy: i32| {
        let (wx, wy) = wrap(ix + dx, iy + dy, period);
        hash(wx, wy, seed)
    };
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (ease(fx), ease(fy));
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * sx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * sx;
    top + (bottom - top) * sy
}

/// Several layers of [`value`] noise, each twice as fine and half as strong:
/// the cloudy look of stains, grain and weathering. In `[0, 1]`.
pub fn clouds(x: f32, y: f32, period: (i32, i32), octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut weight, mut total) = (0.0, 1.0, 0.0);
    let (mut scale, mut period) = (1.0, period);
    for octave in 0..octaves {
        sum += value(
            x * scale,
            y * scale,
            period,
            seed.wrapping_add(octave * 7919),
        ) * weight;
        total += weight;
        weight *= 0.5;
        scale *= 2.0;
        period = (period.0 * 2, period.1 * 2);
    }
    sum / total
}

/// Scattered points, one per cell: distance to the nearest (in cells), to
/// the second nearest, and a random number that identifies the nearest.
pub fn cells(x: f32, y: f32, period: (i32, i32), seed: u32) -> (f32, f32, f32) {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (mut nearest, mut second, mut id) = (f32::INFINITY, f32::INFINITY, 0.0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (ix + dx, iy + dy);
            let (wx, wy) = wrap(cx, cy, period);
            let px = cx as f32 + hash(wx, wy, seed);
            let py = cy as f32 + hash(wx, wy, seed ^ 0x9E37_79B9);
            let distance = ((px - x) * (px - x) + (py - y) * (py - y)).sqrt();
            if distance < nearest {
                second = nearest;
                nearest = distance;
                id = hash(wx, wy, seed ^ 0x51ED_270B);
            } else if distance < second {
                second = distance;
            }
        }
    }
    (nearest, second, id)
}

/// 0 below `low`, 1 above `high`, smooth in between.
pub fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_stays_in_range_and_repeats_with_its_period() {
        for step in 0..500 {
            let (x, y) = (step as f32 * 0.37, step as f32 * 0.113);
            for noise in [value(x, y, (8, 8), 3), clouds(x, y, (8, 8), 4, 3)] {
                assert!((0.0..=1.0).contains(&noise), "{noise}");
            }
            assert!((value(x, y, (8, 4), 3) - value(x + 8.0, y - 16.0, (8, 4), 3)).abs() < 1e-4);
            assert!(
                (clouds(x, y, (8, 4), 4, 3) - clouds(x - 8.0, y + 8.0, (8, 4), 4, 3)).abs() < 1e-3
            );
            let (near, far, id) = cells(x, y, (8, 8), 3);
            let (near2, far2, id2) = cells(x + 8.0, y + 8.0, (8, 8), 3);
            assert!(
                near <= far
                    && (near - near2).abs() < 1e-3
                    && (far - far2).abs() < 1e-3
                    && id == id2
            );
        }
    }

    #[test]
    fn different_seeds_give_different_patterns() {
        let differing = (0..100)
            .filter(|step| {
                (value(*step as f32 * 0.7, 0.3, (64, 64), 1)
                    - value(*step as f32 * 0.7, 0.3, (64, 64), 2))
                .abs()
                    > 0.05
            })
            .count();
        assert!(differing > 60, "{differing}");
        let mean = (0..10_000).map(|step| hash(step, step * 7, 5)).sum::<f32>() / 10_000.0;
        assert!((mean - 0.5).abs() < 0.02, "{mean}");
    }
}
