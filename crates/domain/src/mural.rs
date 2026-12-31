//! A painting on a wall: where the wall is, from what level to what level it
//! is painted, and which of our own pictures is on it.
//!
//! The pictures are ours, made up for this city: what an artist painted on a
//! real wall is theirs, and is not copied (`docs/adr/0002-dati-aperti.md`).

use crate::shape::Polyline;

/// The lowest and the highest a painting can be, in metres.
const HIGH: (f32, f32) = (1.0, 15.0);
/// The shortest and the longest.
const LONG: (f32, f32) = (2.0, 80.0);

/// Which picture it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scene {
    /// Red macaws in flight before a low sun.
    Parrots,
}

/// A painting on a wall.
#[derive(Debug, Clone, PartialEq)]
pub struct Mural {
    line: Polyline,
    levels: (f32, f32),
    scene: Scene,
}

impl Mural {
    /// A painting on the face of the wall along `line`, which looks to the
    /// right of it, from the lower to the upper of two levels over the sea.
    /// Nothing if no wall is so long or so high.
    pub fn new(line: Polyline, levels: (f32, f32), scene: Scene) -> Option<Self> {
        let sound = (LONG.0..=LONG.1).contains(&line.length())
            && (HIGH.0..=HIGH.1).contains(&(levels.1 - levels.0));
        sound.then_some(Self {
            line,
            levels,
            scene,
        })
    }

    /// The foot of the wall, which looks to the right of it.
    pub fn line(&self) -> &Polyline {
        &self.line
    }

    /// From what level over the sea to what level it is painted.
    pub fn levels(&self) -> (f32, f32) {
        self.levels
    }

    /// Which picture it is.
    pub fn scene(&self) -> Scene {
        self.scene
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;

    #[test]
    fn a_painting_is_as_large_as_a_wall() {
        let line = |long: f32| Polyline::new([Vec2::ZERO, Vec2::new(long, 0.0)]).expect("a line");
        let made = Mural::new(line(20.0), (0.6, 4.6), Scene::Parrots).expect("a painting");
        assert_eq!(made.levels(), (0.6, 4.6));
        assert_eq!(Mural::new(line(1.0), (0.6, 4.6), Scene::Parrots), None);
        assert_eq!(Mural::new(line(20.0), (4.6, 0.6), Scene::Parrots), None);
        assert_eq!(
            Mural::new(line(20.0), (0.0, f32::NAN), Scene::Parrots),
            None
        );
    }
}
