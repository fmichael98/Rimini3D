//! The side walls a portico goes round to. The portico of Palazzo Garampi
//! ends on the side of the Arengo with an arch as wide as the portico is
//! deep; on the side of the Corso it turns the corner, comes down to the
//! level of the street and goes on along the whole flank, behind three
//! arches more, and out through an arch at the back.
//!
//! The arches of a flank spring where those of the front do and rise as
//! high: what goes round the corner goes round level. Distances run along
//! the flank from the corner it shares with the front.

use glam::Vec2;

use super::{ArcadeFront, FrontError, NARROWEST_ARCH, Order, wall_looking};
use crate::shape::Polygon;

/// The most arches, windows of a row or pipes on a flank.
pub const MOST_ON_A_FLANK: usize = 24;
/// The narrowest pier between two arches of a flank, or at its ends.
const NARROWEST_PIER: f32 = 0.6;

/// An arch of a flank.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlankArch {
    /// Its middle, from the corner with the front.
    pub axis: f32,
    /// How wide it is.
    pub width: f32,
}

impl FlankArch {
    /// From where to where it is open.
    pub fn span(&self) -> (f32, f32) {
        (self.axis - self.width * 0.5, self.axis + self.width * 0.5)
    }
}

/// What the portico does behind the arches of a flank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Beyond {
    /// It ends there: steps go down from its floor through them.
    #[default]
    End,
    /// It goes on along the flank to its far end, as deep as behind the
    /// front, on the level of the street, and opens there with an arch.
    Street,
}

/// A side wall the portico goes round to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Flank {
    /// Its arches, from the corner on.
    pub arches: Vec<FlankArch>,
    /// The middles of its windows: each row of the front has one there.
    pub windows: Vec<f32>,
    /// Where its downpipes run, down to the cornice over the arches.
    pub pipes: Vec<f32>,
    /// What is behind its arches.
    pub beyond: Beyond,
}

/// One end of a front, for who looks at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    /// The left end.
    Left,
    /// The right end.
    Right,
}

/// A flank fitted to the wall of its building.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Fitted {
    flank: Flank,
    /// How long the wall is, from the corner to its far end.
    length: f32,
}

/// What of a flank is on a stretch of its wall, measured along the stretch.
#[derive(Debug, Clone, PartialEq)]
pub struct Turned {
    /// Where its arches are open.
    pub arches: Vec<(f32, f32)>,
    /// The middles of its windows.
    pub windows: Vec<f32>,
    /// Its downpipes.
    pub pipes: Vec<f32>,
    /// Where the corner with the front is: before the stretch, at one of
    /// its ends, or beyond it.
    pub corner: f32,
    /// Which end of the front that corner is.
    pub hand: Hand,
    /// What is behind its arches.
    pub beyond: Beyond,
}

impl Flank {
    /// Whether its pieces fit a wall `length` long, with windows `wide`.
    fn fits(&self, length: f32, wide: f32) -> bool {
        let mut free = NARROWEST_PIER;
        for arch in &self.arches {
            let (from, to) = arch.span();
            if !(arch.width >= NARROWEST_ARCH && from >= free && to.is_finite()) {
                return false;
            }
            free = to + NARROWEST_PIER;
        }
        let half = wide * 0.5;
        let inside = |at: f32, half: f32| at - half >= 0.2 && at + half <= length - 0.2;
        let clear = |pipe: f32| {
            self.windows
                .iter()
                .all(|window| (window - pipe).abs() > half + 0.1)
        };
        let apart = self
            .windows
            .windows(2)
            .all(|pair| pair[1] >= pair[0] + wide + 0.3);
        !self.arches.is_empty()
            && free <= length
            && self.arches.len().max(self.windows.len()) <= MOST_ON_A_FLANK
            && self.pipes.len() <= MOST_ON_A_FLANK
            && apart
            && self.windows.iter().all(|&window| inside(window, half))
            && self
                .pipes
                .iter()
                .all(|&pipe| inside(pipe, 0.0) && clear(pipe))
    }
}

impl ArcadeFront {
    /// Fits the flanks to the walls of `outline` beside the front.
    pub(super) fn fit_flanks(&self, outline: &Polygon) -> Result<[Option<Fitted>; 2], FrontError> {
        let mut fitted = [None, None];
        for (index, hand) in [Hand::Left, Hand::Right].into_iter().enumerate() {
            let Some(flank) = &self.spec.relief.flanks[index] else {
                continue;
            };
            let (corner, looks, square) = self.corner(hand);
            let (from, to) = wall_looking(outline, looks).ok_or(FrontError::Flanks)?;
            let near = if hand == Hand::Left { to } else { from };
            let length = from.distance(to);
            let widest = self.rows().iter().map(|row| row.width).fold(0.0, f32::max);
            if !square
                || self.order() != Order::Pilasters
                || near.distance(corner) > 0.15
                || length <= self.depth()
                || !flank.fits(length, widest)
            {
                return Err(FrontError::Flanks);
            }
            fitted[index] = Some(Fitted {
                flank: flank.clone(),
                length,
            });
        }
        Ok(fitted)
    }

    /// The corner at an end of the front, where the wall beside it looks,
    /// and whether it is a square one.
    fn corner(&self, hand: Hand) -> (Vec2, Vec2, bool) {
        match hand {
            Hand::Left => (self.from, -self.along(), self.square.0),
            Hand::Right => (self.to, self.along(), self.square.1),
        }
    }

    fn fitted(&self, hand: Hand) -> Option<&Fitted> {
        self.flanks[usize::from(hand == Hand::Right)].as_ref()
    }

    /// The side wall the portico goes round to at an end of the front, and
    /// how long that wall is.
    pub fn flank(&self, hand: Hand) -> Option<(&Flank, f32)> {
        self.fitted(hand)
            .map(|fitted| (&fitted.flank, fitted.length))
    }

    /// Whether the portico goes on along the flank at that end, on the
    /// level of the street.
    pub fn comes_down(&self, hand: Hand) -> bool {
        self.flank(hand)
            .is_some_and(|(flank, _)| flank.beyond == Beyond::Street)
    }

    /// From where to where along the front the floor of the portico is
    /// raised: all of it, but for the corner bays that belong to an arm of
    /// the portico on the level of the street.
    pub fn raised(&self) -> (f32, f32) {
        let given = |hand: Hand| {
            if self.comes_down(hand) {
                self.depth()
            } else {
                0.0
            }
        };
        (given(Hand::Left), self.length() - given(Hand::Right))
    }

    /// The point `along` metres down the flank at an end of the front and
    /// `deep` metres behind its face.
    pub fn beside(&self, hand: Hand, along: f32, deep: f32) -> Vec2 {
        match hand {
            Hand::Left => self.at(deep, along),
            Hand::Right => self.at(self.length() - deep, along),
        }
    }

    /// What of the flanks is on a stretch of wall that starts at `from` and
    /// runs `length` metres `along`, with the building on its left; `None`
    /// when the stretch is not on a flank.
    pub fn turned_along(&self, from: Vec2, along: Vec2, length: f32) -> Option<Turned> {
        [Hand::Left, Hand::Right].into_iter().find_map(|hand| {
            let (flank, _) = self.flank(hand)?;
            let (corner, looks, _) = self.corner(hand);
            // Who looks at the left flank has the corner on the right.
            let way = if hand == Hand::Left { -1.0 } else { 1.0 };
            if along.dot(-self.towards()) * way < 0.99 || (from - corner).dot(looks).abs() > 0.15 {
                return None;
            }
            let corner = (corner - from).dot(along);
            let inside = |(low, high): (f32, f32)| low >= -0.01 && high <= length + 0.01;
            let at = |distance: f32| corner + way * distance;
            let mut arches: Vec<(f32, f32)> = flank
                .arches
                .iter()
                .map(|arch| {
                    let (near, far) = arch.span();
                    (at(near).min(at(far)), at(near).max(at(far)))
                })
                .filter(|span| inside(*span))
                .collect();
            arches.sort_by(|a, b| a.0.total_cmp(&b.0));
            let points = |points: &[f32]| -> Vec<f32> {
                points
                    .iter()
                    .map(|point| at(*point))
                    .filter(|point| inside((*point, *point)))
                    .collect()
            };
            Some(Turned {
                arches,
                windows: points(&flank.windows),
                pipes: points(&flank.pipes),
                corner,
                hand,
                beyond: flank.beyond,
            })
        })
    }

    /// Where the arch is through which an arm of the portico opens at its
    /// far end, on a stretch of wall that starts at `from` and runs `length`
    /// metres `along`: as wide as the arches of the front, half way between
    /// the piers and the wall at the back.
    pub fn exit_along(&self, from: Vec2, along: Vec2, length: f32) -> Option<(f32, f32)> {
        [Hand::Left, Hand::Right].into_iter().find_map(|hand| {
            let (flank, far) = self.flank(hand)?;
            let middle = self.beside(hand, far, f32::midpoint(self.thick(), self.depth()));
            let across = Vec2::new(-along.y, along.x);
            let at = (middle - from).dot(along);
            let here = flank.beyond == Beyond::Street
                && along.dot(self.along()).abs() > 0.99
                && (middle - from).dot(across).abs() < 0.15
                && at - self.radius() >= 0.0
                && at + self.radius() <= length;
            here.then(|| (at - self.radius(), at + self.radius()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::Colour;
    use crate::front::{ArcadeFrontSpec, ArchShape, Relief, Stair, TreadKind, WindowRow};

    /// A palace of 41.7 m by 20.7 m that looks south.
    fn outline() -> Polygon {
        let corners = [(0.0, 0.0), (41.7, 0.0), (41.7, 20.7), (0.0, 20.7)];
        Polygon::new(corners.map(|(x, y)| Vec2::new(x, y))).expect("a rectangle")
    }

    fn arch(axis: f32, width: f32) -> FlankArch {
        FlankArch { axis, width }
    }

    /// One arch at the west end; three along the east flank, on the street.
    fn flanks() -> [Option<Flank>; 2] {
        [
            Some(Flank {
                arches: vec![arch(3.9, 3.87)],
                windows: vec![4.1],
                ..Flank::default()
            }),
            Some(Flank {
                arches: vec![arch(3.7, 3.4), arch(9.5, 4.6), arch(15.95, 4.7)],
                windows: vec![3.65, 9.9, 16.6],
                pipes: vec![6.4, 13.1],
                beyond: Beyond::Street,
            }),
        ]
    }

    fn spec(flanks: [Option<Flank>; 2]) -> ArcadeFrontSpec {
        ArcadeFrontSpec {
            towards: Vec2::new(0.0, -1.0),
            bays: 7,
            floor: 0.78,
            steps: 5,
            stair: Stair::Between,
            arch: ArchShape::Round,
            springing: 5.56,
            pier: 1.77,
            corners: (1.97, 1.97),
            order: Order::Pilasters,
            thick: 1.4,
            depth: 6.0,
            cornice: 8.58,
            rows: vec![WindowRow {
                sill: 9.79,
                lintel: 12.89,
                width: 1.46,
                hooded: true,
                recess: 0.2,
            }],
            polifore: Vec::new(),
            course: None,
            stone: Colour::WHITE,
            blinds: Colour::WHITE,
            relief: Relief {
                flanks,
                ..Relief::default()
            },
        }
    }

    fn front(flanks: [Option<Flank>; 2]) -> Result<ArcadeFront, FrontError> {
        ArcadeFront::new(spec(flanks), &outline())
    }

    #[test]
    fn a_flank_is_found_on_its_own_wall_from_whichever_end_one_reads_it() {
        let front = front(flanks()).expect("a palace with its flanks");
        // The east wall: the building on the left of who walks north.
        let east = front
            .turned_along(Vec2::new(41.7, 0.0), Vec2::Y, 20.7)
            .expect("the flank on the street");
        assert_eq!((east.hand, east.beyond), (Hand::Right, Beyond::Street));
        assert_eq!(east.arches.len(), 3);
        assert!((east.arches[0].0 - 2.0).abs() < 1e-3 && east.corner.abs() < 1e-3);
        // The west wall is walked south: the corner is at its end.
        let west = front
            .turned_along(Vec2::new(0.0, 20.7), -Vec2::Y, 20.7)
            .expect("the end of the portico");
        assert!((west.corner - 20.7).abs() < 1e-3);
        assert!((west.arches[0].1 - (20.7 - 1.965)).abs() < 1e-3);
        assert!((west.windows[0] - 16.6).abs() < 1e-3);
        // A stretch of it that a neighbour leaves free holds what is on it.
        let far = front.turned_along(Vec2::new(0.0, 20.7), -Vec2::Y, 9.0);
        assert!(far.is_some_and(|far| far.arches.is_empty() && far.windows.is_empty()));
        // The wall at the back is no flank, but the arm opens there.
        let back = (Vec2::new(41.7, 20.7), -Vec2::X);
        assert_eq!(front.turned_along(back.0, back.1, 41.7), None);
        let exit = front.exit_along(back.0, back.1, 41.7).expect("the way out");
        assert!(
            (f32::midpoint(exit.0, exit.1) - 3.7).abs() < 1e-3,
            "{exit:?}"
        );
        assert_eq!(front.exit_along(Vec2::new(41.7, 0.0), Vec2::Y, 20.7), None);
    }

    #[test]
    fn the_portico_comes_down_to_the_street_where_it_turns() {
        let front = front(flanks()).expect("a palace with its flanks");
        assert_eq!(front.raised(), (0.0, front.length() - 6.0));
        let treads = front.treads(&|_| 0.0);
        let top_at = |x: f32, z: f32| {
            treads
                .iter()
                .filter(|tread| {
                    Polygon::new(tread.plan).is_ok_and(|plan| plan.contains(front.at(x, z)))
                })
                .map(|tread| tread.top)
                .reduce(f32::max)
        };
        // The floor behind six arches; nothing behind the seventh.
        assert_eq!(top_at(20.0, 3.0), Some(0.78));
        assert_eq!(top_at(37.8, 0.7), None);
        assert_eq!(top_at(38.0, 3.0), None);
        // Between the two, steps across the whole portico, all equal.
        let mut at = 0.0;
        let mut rises = Vec::new();
        for hand in 0..200_u8 {
            let x = 36.0 - 0.0151 * f32::from(hand);
            let top = top_at(x, 3.0).unwrap_or(0.0);
            if top - at > 0.01 {
                rises.push(top - at);
            }
            at = top;
        }
        assert_eq!(rises.len(), 5);
        assert!(rises.iter().all(|rise| (rise - 0.156).abs() < 1e-3));
        // At the other end, steps down through the arch, out of the wall.
        assert_eq!(top_at(1.2, 3.9), Some(0.78));
        let out = top_at(-0.2, 3.9).expect("the lowest step");
        assert!((out - 0.156).abs() < 1e-3, "{out}");
        assert_eq!(top_at(-0.2, 9.0), None);
        assert!(treads.iter().any(|tread| tread.kind == TreadKind::Step));
    }

    #[test]
    fn a_flank_that_does_not_fit_its_wall_is_refused() {
        let with = |change: fn(&mut Flank)| {
            let mut both = flanks();
            if let Some(flank) = &mut both[1] {
                change(flank);
            }
            front(both)
        };
        assert!(with(|_| {}).is_ok());
        for change in [
            (|flank| flank.arches.clear()) as fn(&mut Flank),
            |flank| flank.arches[1].axis = 6.0,
            |flank| flank.arches[2].axis = 19.0,
            |flank| flank.arches[0].width = f32::NAN,
            |flank| flank.windows[0] = 0.5,
            |flank| flank.windows[1] = 4.0,
            |flank| flank.pipes[0] = 3.5,
        ] {
            assert_eq!(with(change), Err(FrontError::Flanks));
        }
    }
}
