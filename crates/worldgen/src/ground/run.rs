//! Which way the stones of a piece of ground run.
//!
//! Most pavings are laid by the compass of their street: one direction for
//! the whole of it, wherever one stands. Two things are not: the stones of
//! a kerb lie end to end along the kerb, round every bend; and a paving
//! with an axis (flagstones laid herringbone, their mitre down the middle
//! of the street) follows the middle line of its street stretch by stretch.

use std::collections::HashMap;

use glam::Vec2;

use crate::plan::Region;

/// The side of the squares the stretches are filed under, in metres.
const FILE: f32 = 4.0;

/// How the texture of a piece of ground runs: from a place, in a direction,
/// with some of it already behind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Run {
    /// Where the texture is counted from: across it, this is its top edge.
    pub origin: Vec2,
    /// Unit direction on the plan the texture runs along.
    pub along: Vec2,
    /// Metres of texture already run before `origin`.
    pub start: f32,
}

impl Run {
    /// The same everywhere: counted from the middle of the map.
    pub(super) fn by_the_compass(along: Vec2) -> Self {
        Self {
            origin: Vec2::ZERO,
            along,
            start: 0.0,
        }
    }

    /// The same with the texture moved out from its line, on the side `at` is
    /// on: what was `from` metres from the line comes to `by` metres from it.
    pub(super) fn moved_out(self, at: Vec2, from: f32, by: f32) -> Self {
        let across = self.along.perp();
        let side = (at - self.origin).dot(across).signum();
        Self {
            origin: self.origin + across * (side * (from - by)),
            ..self
        }
    }

    /// Where on a texture repeated every `tile` metres a point of the plan
    /// falls. With the run pointing east this is the texture as it is
    /// painted: `u` to the east, `v` to the south.
    pub(super) fn uv(&self, point: Vec2, tile: f32) -> Vec2 {
        let from = point - self.origin;
        Vec2::new(
            self.start + from.dot(self.along),
            -from.dot(self.along.perp()),
        ) / tile
    }
}

/// A stretch of line, from one end to the other, and how a texture runs
/// along it.
type Stretch = (Vec2, Vec2, Run);

/// Stretches of line filed by place: the run of the one nearest to a point.
pub(super) struct Sides {
    files: HashMap<(i32, i32), Vec<Stretch>>,
}

impl Sides {
    fn filed(stretches: impl Iterator<Item = Stretch>, reach: f32) -> Self {
        let mut files: HashMap<(i32, i32), Vec<Stretch>> = HashMap::new();
        let file = |value: f32| (value / FILE).floor() as i32;
        for (from, to, run) in stretches {
            let (low, high) = (from.min(to) - reach, from.max(to) + reach);
            for row in file(low.y)..=file(high.y) {
                for column in file(low.x)..=file(high.x) {
                    files
                        .entry((column, row))
                        .or_default()
                        .push((from, to, run));
                }
            }
        }
        Self { files }
    }

    /// The sides of some outlines, found from up to `reach` metres away.
    /// Each runs its own way by the compass: two sides in line continue
    /// each other, whatever outline they belong to.
    pub(super) fn of(regions: &[Region], reach: f32) -> Self {
        let sides = regions.iter().flatten().flat_map(|ring| {
            (0..ring.len()).filter_map(|index| {
                let (from, to) = (
                    Vec2::from_array(ring[index]),
                    Vec2::from_array(ring[(index + 1) % ring.len()]),
                );
                let along = (to - from).try_normalize()?;
                Some((from, to, Run::by_the_compass(along)))
            })
        });
        Self::filed(sides, reach)
    }

    /// The stretches of a line, found from up to `reach` metres away: each
    /// counted from its own beginning, with the length of those before it
    /// already behind, so that what runs along the line goes on round its
    /// bends.
    pub(super) fn along(line: &[Vec2], reach: f32) -> Self {
        let mut behind = 0.0;
        let stretches: Vec<Stretch> = line
            .windows(2)
            .filter_map(|pair| {
                let (from, to) = (pair[0], pair[1]);
                let along = (to - from).try_normalize()?;
                let run = Run {
                    origin: from,
                    along,
                    start: behind,
                };
                behind += from.distance(to);
                Some((from, to, run))
            })
            .collect();
        Self::filed(stretches.into_iter(), reach)
    }

    /// The run of the stretch nearest to a point, if one was filed near it.
    pub(super) fn nearest(&self, at: Vec2) -> Option<Run> {
        let file = |value: f32| (value / FILE).floor() as i32;
        let distance = |(from, to, _): &Stretch| {
            let side = *to - *from;
            let part = ((at - *from).dot(side) / side.length_squared()).clamp(0.0, 1.0);
            at.distance_squared(*from + side * part)
        };
        self.files
            .get(&(file(at.x), file(at.y)))?
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .map(|(_, _, run)| *run)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_the_compass_a_texture_is_the_same_wherever_one_stands() {
        let east = Run::by_the_compass(Vec2::X);
        assert_eq!(east.uv(Vec2::new(6.0, 3.0), 3.0), Vec2::new(2.0, -1.0));
        // Turned to the north, what was along is now across.
        let north = Run::by_the_compass(Vec2::Y);
        assert_eq!(north.uv(Vec2::new(6.0, 3.0), 3.0), Vec2::new(1.0, 2.0));
    }

    #[test]
    fn along_a_line_the_texture_follows_every_stretch_and_goes_on_round_the_bends() {
        // Ten metres east, then ten north.
        let line = [Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)];
        let sides = Sides::along(&line, 4.0);
        // On the first stretch: three metres along, on the line itself.
        let first = sides.nearest(Vec2::new(3.0, 0.0)).expect("a stretch");
        assert_eq!(first.uv(Vec2::new(3.0, 0.0), 1.0), Vec2::new(3.0, 0.0));
        // To the left of who walks it the texture goes up (v shrinks), and
        // as much down to the right: the line is its axis.
        assert_eq!(first.uv(Vec2::new(3.0, 2.0), 1.0).y, -2.0);
        assert_eq!(first.uv(Vec2::new(3.0, -2.0), 1.0).y, 2.0);
        // On the second stretch the ten metres of the first are behind.
        let second = sides.nearest(Vec2::new(10.5, 6.0)).expect("a stretch");
        let uv = second.uv(Vec2::new(10.5, 6.0), 1.0);
        assert!(
            (uv.x - 16.0).abs() < 1e-5 && (uv.y - 0.5).abs() < 1e-5,
            "{uv}"
        );
        // Far from the line nobody answers.
        assert_eq!(sides.nearest(Vec2::new(40.0, 40.0)), None);
    }

    #[test]
    fn a_texture_moved_out_is_the_same_distance_from_the_line_on_both_sides() {
        let line = Run::by_the_compass(Vec2::X);
        for side in [1.0, -1.0] {
            // What lies 1.6 m from the line is laid as if it were at 2.2 m.
            let at = Vec2::new(5.0, 1.6 * side);
            let uv = line.moved_out(at, 1.6, 2.2).uv(at, 1.0);
            assert!((uv.x - 5.0).abs() < 1e-5 && (uv.y + 2.2 * side).abs() < 1e-5);
        }
    }

    #[test]
    fn the_sides_of_an_outline_each_run_their_own_way() {
        let square: Region = vec![vec![[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]]];
        let sides = Sides::of(&[square], 1.0);
        let south = sides.nearest(Vec2::new(4.0, -0.2)).expect("a side");
        let east = sides.nearest(Vec2::new(8.2, 4.0)).expect("a side");
        assert_eq!((south.along, east.along), (Vec2::X, Vec2::Y));
        // Counted by the compass: a place has one number along a side,
        // whichever outline the side belongs to.
        assert_eq!(south.uv(Vec2::new(4.0, -0.2), 2.0).x, 2.0);
        // Far from every side nobody answers.
        assert_eq!(sides.nearest(Vec2::new(40.0, 4.0)), None);
    }
}
