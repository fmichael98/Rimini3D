//! A cable that hangs across a street from one house to another: nobody can
//! touch it, everybody sees it against the sky.

use glam::Vec2;

/// How high an end of it is, in metres above the ground.
const HEIGHTS: (f32, f32) = (2.6, 30.0);
/// The longest, in metres.
const LONGEST: f32 = 80.0;

/// A cable between two points of two walls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cable {
    ends: [(Vec2, f32); 2],
    sag: f32,
    thick: f32,
}

impl Cable {
    /// A cable from one end to the other, each with its height above the
    /// ground there; in the middle it hangs `sag` metres under the straight
    /// line, and it is `thick` metres thick. Nothing if it is none, or low
    /// enough to walk into.
    pub fn new(ends: [(Vec2, f32); 2], sag: f32, thick: f32) -> Option<Self> {
        let [(from, low), (to, high)] = ends;
        let long = from.distance(to);
        let sound = (0.5..=LONGEST).contains(&long)
            && [low, high]
                .iter()
                .all(|height| (HEIGHTS.0..=HEIGHTS.1).contains(height))
            && (0.0..=long * 0.2).contains(&sag)
            && low.min(high) - sag >= HEIGHTS.0
            && (0.004..=0.1).contains(&thick);
        sound.then_some(Self { ends, sag, thick })
    }

    /// Its two ends, each with how high above the ground it is.
    pub fn ends(&self) -> [(Vec2, f32); 2] {
        self.ends
    }

    /// How far it hangs in the middle.
    pub fn sag(&self) -> f32 {
        self.sag
    }

    /// How thick it is.
    pub fn thick(&self) -> f32 {
        self.thick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cable_hangs_over_the_heads_of_everybody() {
        let ends = |low, long| [(Vec2::ZERO, low), (Vec2::new(long, 0.0), 5.0)];
        let made = Cable::new(ends(5.2, 4.0), 0.2, 0.02).expect("a cable");
        assert!((made.sag() - 0.2).abs() < 1e-6 && (made.ends()[0].1 - 5.2).abs() < 1e-6);
        for (ends, sag) in [
            (ends(2.0, 4.0), 0.1),
            (ends(5.0, 0.1), 0.0),
            (ends(2.7, 10.0), 0.5),
            (ends(5.0, 4.0), 2.0),
            (ends(f32::NAN, 4.0), 0.1),
        ] {
            assert_eq!(Cable::new(ends, sag, 0.02), None);
        }
    }
}
