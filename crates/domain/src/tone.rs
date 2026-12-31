//! The colour somebody saw a ground in, and from where.
//!
//! From the air a paving is seen through all the air there is: washed out,
//! and a breath too blue. It says how dark a square is and which way its
//! hue leans, no more. From the street, in full light, one sees the colour
//! of the stone itself, and that is the colour it has to come out in.

use crate::city::Colour;

/// A colour a ground was seen in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// In a picture from the air: a hint.
    FromTheAir(Colour),
    /// By somebody standing on it: the colour of the stone.
    FromTheGround(Colour),
}

impl Tone {
    /// The colour, wherever it was seen from.
    #[must_use]
    pub fn colour(self) -> Colour {
        match self {
            Self::FromTheAir(colour) | Self::FromTheGround(colour) => colour,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_remembers_from_where_it_was_seen() {
        let stone = Colour([157, 135, 114]);
        assert_eq!(Tone::FromTheAir(stone).colour(), stone);
        assert_eq!(Tone::FromTheGround(stone).colour(), stone);
        assert_ne!(Tone::FromTheAir(stone), Tone::FromTheGround(stone));
    }
}
