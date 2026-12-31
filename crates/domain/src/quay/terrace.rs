//! A terrace in a lawn: a step of the ground held up by a low wall, with a
//! level strip at its foot where one walks and sits.
//!
//! The lattice of the ground is too coarse to show a step half a metre high,
//! and shows the slope it is part of. A terrace is told by the line of the
//! foot of its wall and its heights; what it needs of the ground around it
//! is made of two quays: the strip at the foot, with a slope before it that
//! meets the lawn, and the edge at the top, with one behind it. Where the
//! wall ends the ground beside is neither as low nor as high: the falls at
//! the ends are the wall that turns into the slope, as it does.

use glam::Vec2;

use super::{Laid, QuayLine, QuaySpec};
use crate::barrier::Masonry;
use crate::city::{Colour, ElementId};
use crate::math::right_of;

/// What was measured of a terrace.
#[derive(Debug, Clone, PartialEq)]
pub struct Terrace {
    /// The names of the two pieces of ground it is made of.
    pub ids: [ElementId; 2],
    /// The foot of its wall, with the hill on the left, and its height above
    /// the sea at each place.
    pub foot: QuayLine,
    /// How high the wall is, in metres.
    pub rise: f32,
    /// How wide the level strip at its foot is, in metres.
    pub strip: f32,
    /// Over how many metres the ground goes back to the lawn's own, before
    /// the strip and behind the wall.
    pub slopes: (f32, f32),
    /// What the wall is made of.
    pub wall: (Masonry, Option<Colour>),
}

/// How wide the level edge at the top of the wall is, in metres.
const EDGE: f32 = 0.4;

impl Terrace {
    /// The strip at the foot of the wall and the edge at its top, to be laid
    /// one after the other.
    pub fn quays(&self) -> [QuaySpec; 2] {
        let line = |aside: f32, up: f32| QuayLine {
            places: moved(&self.foot.places, aside),
            heights: self.foot.heights.iter().map(|height| height + up).collect(),
        };
        let quay = |id, lines, front, brink| QuaySpec {
            id,
            lines,
            front,
            brink,
            strips: vec![Laid::Grass; 2],
            along: None,
            wall: self.wall,
            ends: None,
            growth: 0.0,
            afloat: false,
        };
        let (before, behind) = self.slopes;
        let front = moved(&self.foot.places, -self.strip - before);
        let brink = moved(&self.foot.places, EDGE + behind);
        let foot = vec![line(-self.strip, 0.0), line(0.0, 0.0)];
        let top = vec![line(0.0, self.rise), line(EDGE, self.rise)];
        [
            quay(self.ids[0], foot, Some(front), None),
            quay(self.ids[1], top, None, Some(brink)),
        ]
    }
}

/// A line moved to its left by some metres, its corners with it.
fn moved(line: &[Vec2], aside: f32) -> Vec<Vec2> {
    let way = |index: usize| {
        let (from, to) = (line.get(index)?, line.get(index + 1)?);
        (*to - *from).try_normalize()
    };
    (0..line.len())
        .map(|index| {
            let before = index.checked_sub(1).and_then(way);
            let after = way(index);
            let along = match (before, after) {
                (Some(before), Some(after)) => (before + after).normalize_or(before),
                (Some(only), None) | (None, Some(only)) => only,
                (None, None) => Vec2::X,
            };
            // At a corner a side is as far from its own line as elsewhere.
            let straight = after.or(before).map_or(1.0, |side| along.dot(side));
            line[index] - right_of(along) * (aside / straight.max(0.5))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quay::Quay;
    use crate::terrain::Terrain;

    /// A lawn that climbs a metre in ten to the north.
    fn lawn() -> Terrain {
        let heights = (0..49_u8).map(|index| f32::from(index / 7)).collect();
        Terrain::new(Vec2::splat(-30.0), 10.0, 7, heights).expect("a slope")
    }

    fn terrace() -> Terrace {
        let places = vec![
            Vec2::new(-8.0, 0.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(8.0, 1.0),
        ];
        Terrace {
            ids: [ElementId(1), ElementId(2)],
            foot: QuayLine {
                places,
                heights: vec![2.8; 3],
            },
            rise: 0.5,
            strip: 1.4,
            slopes: (1.2, 2.0),
            wall: (Masonry::Corten, None),
        }
    }

    #[test]
    fn a_terrace_is_a_step_in_the_lawn_and_meets_it_all_around() {
        let lawn = lawn();
        let quays = terrace().quays();
        let quays = quays.map(|spec| Quay::new(&spec, &lawn).expect("a quay"));
        let ground = lawn.with_quays(quays.to_vec());
        let height = |x: f32, y: f32| ground.height_at(Vec2::new(x, y));
        // Level at the foot, half a metre higher at the top.
        for y in [-1.3, -0.7, -0.05] {
            assert!((height(-4.0, y) - 2.8).abs() < 1e-3, "{y}");
        }
        assert!((height(-4.0, 0.05) - 3.3).abs() < 1e-3);
        // Before and behind it the lawn, without a step.
        for y in [-2.6, 2.4] {
            let (inside, outside) = (height(-4.0, y * 0.999), height(-4.0, y * 1.001));
            assert!((inside - outside).abs() < 0.02, "{inside} {outside}");
        }
        let falls: Vec<_> = ground
            .quays()
            .iter()
            .flat_map(|quay| quay.falls(&ground, &|_, _| Vec::new()))
            .collect();
        // The wall between the two, once.
        let step = falls.iter().filter(|fall| {
            let high = fall.high.0 - fall.low.0;
            (high - 0.5).abs() < 1e-3 && (fall.high.1 - fall.low.1 - 0.5).abs() < 1e-3
        });
        let long: f32 = step.map(|fall| fall.from.distance(fall.to)).sum();
        assert!((long - 16.06).abs() < 0.05, "{long}");
        // And at the ends what turns into the slope: lower than the wall.
        let ends = falls
            .iter()
            .filter(|fall| (fall.from.x - fall.to.x).abs() < 0.6);
        assert!(ends.clone().count() >= 4);
        for fall in ends {
            assert!(fall.high.0 - fall.low.0 < 0.51);
        }
    }

    #[test]
    fn a_terrace_has_no_strip_too_thin_to_be_laid() {
        // The lawn bends along lines ten metres apart: one passes three
        // centimetres from the middle of the wall.
        let mut told = terrace();
        told.foot.places[1].x = 0.03;
        let lawn = lawn();
        for spec in told.quays() {
            let quay = Quay::new(&spec, &lawn).expect("a quay");
            for facet in quay.facets() {
                let [a, b, c] = facet.corners().map(|(place, _)| place);
                let wide = [(a, b), (b, c), (c, a)].map(|(one, other)| one.distance(other));
                assert!(wide.iter().all(|side| *side > 0.1), "{a} {b} {c}");
            }
        }
    }
}
