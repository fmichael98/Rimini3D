//! What a building was before a passage was cut through it.
//!
//! Where a lane or an arcade goes through a building, the building is built
//! as several pieces: those on the ground, and those over the passage, that
//! begin above people's heads. It is still one building, and whoever draws
//! it must be able to know: the front over an arcade and the wall behind it
//! are the same houses, one above the other, with the same colours. A piece
//! keeps the [`Whole`] it was cut out of.

use glam::Vec2;

use crate::city::ElementId;
use crate::shape::Polygon;

/// How far behind a wall of the whole the wall of one of its pieces may
/// stand, in metres: as deep as the deepest arcade.
const SET_BACK: f32 = 7.0;
/// How far in front of it: nothing but the roundings of the cut.
const IN_FRONT: f32 = 0.3;
/// How nearly a wall of a piece must run as the wall of the whole (the
/// cosine of the angle between the two).
const ALIGNED: f32 = 0.96;

/// The building a piece was cut out of.
#[derive(Debug, Clone, PartialEq)]
pub struct Whole {
    id: ElementId,
    outline: Polygon,
    yards: Vec<Polygon>,
}

/// A wall of a [`Whole`], from corner to corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallOfWhole {
    /// Which wall it is, counting along the outline.
    pub index: usize,
    /// Where it starts.
    pub from: Vec2,
    /// Its direction: the building is on the left.
    pub along: Vec2,
    /// How long it is, in metres.
    pub length: f32,
}

impl WallOfWhole {
    /// How far along the wall a point of the plan is, in metres.
    pub fn reach(&self, point: Vec2) -> f32 {
        (point - self.from).dot(self.along)
    }
}

impl Whole {
    /// The building with this id and this footprint, before it was cut.
    pub fn new(id: ElementId, outline: Polygon) -> Self {
        Self {
            id,
            outline,
            yards: Vec::new(),
        }
    }

    /// The same, with the yards it had.
    #[must_use]
    pub fn around(mut self, yards: &[Polygon]) -> Self {
        self.yards = yards.to_vec();
        self
    }

    /// Its footprint: one roof covers it, whatever was cut out below.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// The yards inside it.
    pub fn yards(&self) -> &[Polygon] {
        &self.yards
    }

    /// Its id.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// The wall of the whole that a stretch of wall of one of its pieces,
    /// from `a` to `b` with the piece on its left, is part of: the wall
    /// itself where the piece reaches it, or the one it stands behind where
    /// an arcade was cut out. None for the walls a passage opened inside.
    pub fn wall_of(&self, a: Vec2, b: Vec2) -> Option<WallOfWhole> {
        let along = (b - a).try_normalize()?;
        let middle = a.midpoint(b);
        let mut nearest: Option<(f32, WallOfWhole)> = None;
        for (index, (from, to)) in self.outline.edges().enumerate() {
            let length = from.distance(to);
            let Some(direction) = (to - from).try_normalize() else {
                continue;
            };
            let wall = WallOfWhole {
                index,
                from,
                along: direction,
                length,
            };
            let behind = (middle - from).dot(direction.perp());
            if direction.dot(along) < ALIGNED
                || !(-IN_FRONT..=SET_BACK).contains(&behind)
                || !(0.0..=length).contains(&wall.reach(middle))
            {
                continue;
            }
            if nearest.is_none_or(|(distance, _)| behind.abs() < distance) {
                nearest = Some((behind.abs(), wall));
            }
        }
        nearest.map(|(_, wall)| wall)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block thirty metres long and ten deep, its front to the south.
    fn block() -> Whole {
        let outline = [(0.0, 0.0), (30.0, 0.0), (30.0, 10.0), (0.0, 10.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        Whole::new(ElementId(7), Polygon::new(outline).expect("a block"))
    }

    #[test]
    fn the_wall_behind_an_arcade_is_part_of_the_front_over_it() {
        let block = block();
        let over = block
            .wall_of(Vec2::new(0.0, 0.0), Vec2::new(30.0, 0.0))
            .expect("the front itself");
        let behind = block
            .wall_of(Vec2::new(4.0, 3.5), Vec2::new(26.0, 3.5))
            .expect("the wall behind the arcade");
        assert_eq!(over, behind);
        assert!((over.length - 30.0).abs() < 1e-4);
        assert!((over.reach(Vec2::new(4.0, 3.5)) - 4.0).abs() < 1e-4);
    }

    #[test]
    fn the_sides_of_a_passage_are_part_of_no_wall_of_the_whole() {
        let block = block();
        // The two sides of a lane through the middle, seen from the lane.
        assert_eq!(
            block.wall_of(Vec2::new(13.0, 0.0), Vec2::new(13.0, 10.0)),
            None
        );
        // The wall that looks the other way is not the front either.
        let back = block
            .wall_of(Vec2::new(30.0, 10.0), Vec2::new(20.0, 10.0))
            .expect("the back");
        assert!(back.along.x < 0.0);
        // Too far behind: an inner wall of a deep block.
        assert_eq!(
            block.wall_of(Vec2::new(4.0, 8.0), Vec2::new(26.0, 8.0)),
            None
        );
        // No wall at all.
        assert_eq!(block.wall_of(Vec2::ZERO, Vec2::ZERO), None);
    }
}
