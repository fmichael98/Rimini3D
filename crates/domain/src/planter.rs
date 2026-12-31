//! A pot or a tub with something growing in it, on the street before a house.

use crate::city::Colour;

/// How wide a pot is, in metres.
const WIDTH: (f32, f32) = (0.15, 1.6);
/// How high a pot is, in metres.
const HEIGHT: (f32, f32) = (0.12, 1.2);
/// How high what grows in it goes over its rim, in metres.
const GROWTH: (f32, f32) = (0.05, 4.0);

/// What a pot is like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PotShape {
    /// Round, narrower at the foot.
    Round,
    /// Square or long, a box.
    Box,
}

/// What grows in a pot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Growth {
    /// A bush as wide as it is high.
    Bush,
    /// A little tree: a bare stem and a crown.
    Standard,
    /// Something that climbs, thin and high.
    Climber,
}

/// A pot with what grows in it: to the centimetre, so that two are the same
/// or are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Planter {
    shape: PotShape,
    width_cm: u16,
    height_cm: u16,
    colour: Colour,
    growth: Growth,
    over_cm: u16,
    leaves: Option<Colour>,
}

/// Metres as whole centimetres: what has been checked fits.
fn centimetres(metres: f32) -> u16 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between nothing and a few metres, checked by whoever calls"
    )]
    let whole = (metres * 100.0).round() as u16;
    whole
}

impl Planter {
    /// A pot `size` wide and high, with a growth that goes `over` its rim;
    /// `leaves` is their colour where somebody saw it.
    pub fn new(
        (shape, colour): (PotShape, Colour),
        size: (f32, f32),
        (growth, over): (Growth, f32),
        leaves: Option<Colour>,
    ) -> Option<Self> {
        let sound = (WIDTH.0..=WIDTH.1).contains(&size.0)
            && (HEIGHT.0..=HEIGHT.1).contains(&size.1)
            && (GROWTH.0..=GROWTH.1).contains(&over);
        sound.then(|| Self {
            shape,
            width_cm: centimetres(size.0),
            height_cm: centimetres(size.1),
            colour,
            growth,
            over_cm: centimetres(over),
            leaves,
        })
    }

    /// Round or square.
    pub fn shape(self) -> PotShape {
        self.shape
    }

    /// How wide it is at the rim, in metres.
    pub fn width(self) -> f32 {
        f32::from(self.width_cm) / 100.0
    }

    /// How high the pot is.
    pub fn height(self) -> f32 {
        f32::from(self.height_cm) / 100.0
    }

    /// The colour of the pot.
    pub fn colour(self) -> Colour {
        self.colour
    }

    /// What grows in it.
    pub fn growth(self) -> Growth {
        self.growth
    }

    /// How far over the rim that goes.
    pub fn over(self) -> f32 {
        f32::from(self.over_cm) / 100.0
    }

    /// The colour of the leaves, if somebody saw it.
    pub fn leaves(self) -> Option<Colour> {
        self.leaves
    }

    /// How far from its middle it stops a body.
    pub fn radius(self) -> f32 {
        self.width() * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pot_has_the_size_of_a_pot() {
        let clay = (PotShape::Round, Colour([180, 100, 70]));
        let pot = Planter::new(clay, (0.9, 0.7), (Growth::Standard, 2.0), None).expect("a big pot");
        assert!((pot.radius() - 0.45).abs() < 1e-6);
        assert!((pot.height() - 0.7).abs() < 1e-6 && (pot.over() - 2.0).abs() < 1e-6);
        for (size, over) in [
            ((0.0, 0.5), 0.5),
            ((0.5, 3.0), 0.5),
            ((0.5, 0.5), 9.0),
            ((f32::NAN, 0.5), 0.5),
        ] {
            assert_eq!(Planter::new(clay, size, (Growth::Bush, over), None), None);
        }
    }
}
