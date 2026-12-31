//! The bank of a river as somebody saw it: which stretch of it, and what
//! the wall that holds it is made of.
//!
//! Where the water ends a map draws a line; what stands there it does not
//! say. A bank nobody looked at is of stone.

use glam::Vec2;

use crate::barrier::Masonry;
use crate::city::Colour;
use crate::shape::{Polyline, ShapeError};

/// How far from the line somebody drew the edge of the water may be, in
/// metres: a bank is seen from across the river.
const NEAR: f32 = 3.0;

/// A tuft of what grows out of the joints of a wall and hangs from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Growth {
    /// How far along the bank its middle is, in metres.
    pub along: f32,
    /// How high its middle is, in metres above the sea.
    pub height: f32,
    /// How wide it is, along the wall.
    pub wide: f32,
    /// How tall it is.
    pub tall: f32,
}

/// Masonry that stands out of the wall from the bed of the river up: a
/// buttress, the stump of something that fell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stump {
    /// How far along the bank its middle is, in metres.
    pub along: f32,
    /// How wide it is.
    pub wide: f32,
    /// How far out of the wall it comes.
    pub out: f32,
    /// How high its top is, in metres above the sea.
    pub top: f32,
}

/// A low arch in the wall, walled up long ago.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blocked {
    /// How far along the bank its middle is, in metres.
    pub along: f32,
    /// How wide it opened.
    pub wide: f32,
    /// Where its arch springs, in metres above the sea.
    pub springing: f32,
    /// How high its crown is, in metres above the sea.
    pub crown: f32,
}

/// What time did to a bank, where somebody saw it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wear {
    /// What grows on it.
    pub growth: Vec<Growth>,
    /// What stands out of it.
    pub stumps: Vec<Stump>,
    /// The arches walled up in it.
    pub blocked: Vec<Blocked>,
    /// How far above the water it is dark with weed.
    pub weed: f32,
}

/// Why a wear is not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("what is on a bank is on it, and has a size")]
pub struct WearError;

/// The largest thing on a bank, in metres: a wall is not a wood.
const LARGEST: f32 = 6.0;

/// A stretch of bank, faced as somebody saw it.
#[derive(Debug, Clone, PartialEq)]
pub struct Bank {
    line: Polyline,
    masonry: Masonry,
    colour: Option<Colour>,
    wear: Wear,
}

impl Bank {
    /// A bank along a line.
    ///
    /// # Errors
    ///
    /// If the points do not make a line.
    pub fn new(
        points: Vec<Vec2>,
        masonry: Masonry,
        colour: Option<Colour>,
    ) -> Result<Self, ShapeError> {
        Ok(Self {
            line: Polyline::new(points)?,
            masonry,
            colour,
            wear: Wear::default(),
        })
    }

    /// The same bank, with what time did to it.
    ///
    /// # Errors
    ///
    /// If something is beyond its ends, or has no size.
    pub fn worn(mut self, wear: Wear) -> Result<Self, WearError> {
        let on = |along: f32| (0.0..=self.line.length()).contains(&along);
        let sized = |size: f32| size > 0.0 && size <= LARGEST;
        let growth = wear
            .growth
            .iter()
            .all(|it| on(it.along) && it.height.is_finite() && sized(it.wide) && sized(it.tall));
        let stumps = wear
            .stumps
            .iter()
            .all(|it| on(it.along) && it.top.is_finite() && sized(it.wide) && sized(it.out));
        let blocked = wear
            .blocked
            .iter()
            .all(|it| on(it.along) && sized(it.wide) && sized(it.crown - it.springing));
        if !(growth && stumps && blocked && (0.0..=LARGEST).contains(&wear.weed)) {
            return Err(WearError);
        }
        self.wear = wear;
        Ok(self)
    }

    /// The line it was drawn along.
    pub fn line(&self) -> &Polyline {
        &self.line
    }

    /// What time did to it.
    pub fn wear(&self) -> &Wear {
        &self.wear
    }

    /// What its wall is made of.
    pub fn masonry(&self) -> Masonry {
        self.masonry
    }

    /// Its colour, if somebody said.
    pub fn colour(&self) -> Option<Colour> {
        self.colour
    }

    /// Whether the edge of the water at a place is part of it.
    pub fn holds(&self, at: Vec2) -> bool {
        self.line.distance_to(at) <= NEAR
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bank_holds_the_water_along_its_line_and_nowhere_else() {
        let bank = Bank::new(
            vec![Vec2::ZERO, Vec2::new(40.0, 0.0)],
            Masonry::Brick,
            Some(Colour([170, 110, 84])),
        )
        .expect("a bank");
        assert_eq!(bank.masonry(), Masonry::Brick);
        assert!(bank.holds(Vec2::new(20.0, 2.0)) && bank.holds(Vec2::new(41.0, -1.0)));
        assert!(!bank.holds(Vec2::new(20.0, 4.0)) && !bank.holds(Vec2::new(50.0, 0.0)));
        assert!(Bank::new(vec![Vec2::ONE], Masonry::Brick, None).is_err());
    }

    #[test]
    fn what_is_on_a_bank_is_on_it_and_has_a_size() {
        let bank = || {
            let line = vec![Vec2::ZERO, Vec2::new(40.0, 0.0)];
            Bank::new(line, Masonry::Brick, None).expect("a bank")
        };
        let tuft = |along: f32, wide: f32| Wear {
            growth: vec![Growth {
                along,
                height: 4.0,
                wide,
                tall: 1.0,
            }],
            ..Wear::default()
        };
        assert_eq!(bank().wear(), &Wear::default());
        let worn = bank().worn(tuft(12.0, 1.0)).expect("a tuft");
        assert_eq!(worn.wear().growth.len(), 1);
        for (along, wide) in [(41.0, 1.0), (-1.0, 1.0), (12.0, 0.0), (12.0, f32::NAN)] {
            assert_eq!(bank().worn(tuft(along, wide)), Err(WearError));
        }
        let stump = Wear {
            stumps: vec![Stump {
                along: 10.0,
                wide: 1.0,
                out: 9.0,
                top: 2.0,
            }],
            ..Wear::default()
        };
        assert_eq!(bank().worn(stump), Err(WearError));
        let upside_down = Wear {
            blocked: vec![Blocked {
                along: 10.0,
                wide: 3.0,
                springing: 2.0,
                crown: 1.0,
            }],
            ..Wear::default()
        };
        assert_eq!(bank().worn(upside_down), Err(WearError));
    }
}
