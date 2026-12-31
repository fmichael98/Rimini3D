//! What keeps the wheels off a pavement: an iron post with a round head, a
//! ball of cast iron, a post of stone.

/// The lowest and the highest a bollard is, in metres.
const HEIGHT: (f32, f32) = (0.2, 1.6);
/// How far above the ground the floor it stands on may be.
const HIGHEST_FOOT: f32 = 1.0;
/// How thick a post is, in metres: its radius.
pub const POST: f32 = 0.055;
/// How thick one of stone is.
pub const STONE: f32 = 0.15;

/// What a bollard is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BollardShape {
    /// A post with a round head and a foot.
    Post,
    /// A ball: as wide as it is high.
    Ball,
    /// A round post of stone with a domed head.
    Stone,
}

/// A bollard somebody measured: it has a height one meets with the knees or
/// the waist, and stands on the ground or on a floor not much above it. To
/// the centimetre, so that two of them are the same or are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bollard {
    shape: BollardShape,
    height_cm: u8,
    foot_cm: u8,
}

/// Metres as whole centimetres: what has been checked fits.
fn centimetres(metres: f32) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between nothing and 1.6 m, checked by whoever calls"
    )]
    let whole = (metres * 100.0).round() as u8;
    whole
}

impl Bollard {
    /// `foot` is how far above the ground the floor it stands on is.
    pub fn new(shape: BollardShape, height: f32, foot: f32) -> Option<Self> {
        let sound = (HEIGHT.0..=HEIGHT.1).contains(&height) && (0.0..=HIGHEST_FOOT).contains(&foot);
        sound.then(|| Self {
            shape,
            height_cm: centimetres(height),
            foot_cm: centimetres(foot),
        })
    }

    /// What it is.
    pub fn shape(self) -> BollardShape {
        self.shape
    }

    /// From its foot to its top.
    pub fn height(self) -> f32 {
        f32::from(self.height_cm) / 100.0
    }

    /// How far above the ground its foot is.
    pub fn foot(self) -> f32 {
        f32::from(self.foot_cm) / 100.0
    }

    /// How far from its middle it stops a body.
    pub fn radius(self) -> f32 {
        match self.shape {
            BollardShape::Post => POST,
            BollardShape::Stone => STONE,
            BollardShape::Ball => self.height() * 0.5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bollard_has_a_height_one_walks_into_and_a_ball_is_as_wide_as_high() {
        let ball = Bollard::new(BollardShape::Ball, 0.44, 0.23).expect("a ball");
        assert!((ball.radius() - 0.22).abs() < 1e-6 && (ball.foot() - 0.23).abs() < 1e-6);
        let post = Bollard::new(BollardShape::Post, 0.85, 0.0).expect("a post");
        assert!(post.radius() < 0.1 && (post.height() - 0.85).abs() < 1e-6);
        let stone = Bollard::new(BollardShape::Stone, 0.95, 0.0).expect("a stone");
        assert!(stone.radius() > post.radius());
        for (height, foot) in [
            (0.0, 0.0),
            (3.0, 0.0),
            (f32::NAN, 0.0),
            (0.8, -1.0),
            (0.8, 4.0),
        ] {
            assert!(Bollard::new(BollardShape::Post, height, foot).is_none());
        }
    }
}
