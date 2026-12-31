//! What is written on the town: the signs of the shops, the plates with the
//! names of the streets, the numbers of the doors.
//!
//! A sign is told like the openings of a wall ([`crate::seen`]): what it is,
//! where its middle is along the wall, from what height to what height, how
//! wide it is; then what is written on it, line by line, in which hand and in
//! which colours. The words are those of the real sign, the letters are ours
//! (`docs/adr/0031`): no mark of a company is drawn, only its name written.
//!
//! What cannot be on a sign of ours cannot be made: a character no font of
//! ours has, a telephone number, an address of the web, a flag so low that
//! who walks by would knock against it.

use glam::Vec2;

use crate::city::Colour;
use crate::light::{Known, Light, LightKind, LightSpec};
use crate::shape::Polygon;

/// Every character a sign can be written with, besides the space. Each font
/// has them all: `rimini-worldgen` proves it.
pub const WRITABLE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789\
     ÀÁÂÄÇÈÉÊËÌÍÎÏÑÒÓÔÖÙÚÛÜàáâäçèéêëìíîïñòóôöùúûüß\
     .,:;!?'’\"“”«»()/-–—+*=&%°ªº•·€";
/// The longest a line can be, in characters.
pub const LONGEST: usize = 60;
/// The most lines on a sign.
pub const MOST_LINES: usize = 8;
/// What sticks out over the street begins at least this high, in metres.
pub const OVER_THE_HEADS: f32 = 2.2;
/// How far out of the wall something may stand below that, in metres: a
/// plate, a thin board.
const FLUSH: f32 = 0.2;
/// So many digits are no number of a house nor a year: a telephone.
const A_TELEPHONE: usize = 6;

/// The hand a line is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Hand {
    /// Without serifs.
    Plain,
    /// Without serifs, bold: how most signs are.
    #[default]
    Bold,
    /// With serifs.
    Serif,
}

/// Which way a sign is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Reading {
    /// From left to right.
    #[default]
    Across,
    /// From the top down, each letter upright under the one before.
    Down,
    /// From the foot up, lying on its side.
    Up,
}

/// The outline of the face of a sign.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Outline {
    /// Four corners.
    #[default]
    Square,
    /// Round above, as in the arch over a door: how much of its height the
    /// arch rises, in metres.
    Arched(f32),
    /// A disc, or an oval where it is wider than high.
    Round,
}

/// What a sign is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SignKind {
    /// A box on the wall.
    Box {
        /// How far its face stands out of its back, in metres.
        deep: f32,
    },
    /// Letters one by one on the wall, or painted on it.
    Letters,
    /// Letters on the glass of a shop window.
    Decal,
    /// Letters on the hem of an awning.
    Valance,
    /// A thin board square to the wall, read from both sides.
    Flag {
        /// How thick it is, in metres.
        deep: f32,
        /// How far from the wall it begins, in metres.
        arm: f32,
    },
    /// The cross of a pharmacy, square to the wall.
    Cross {
        /// How thick it is, in metres.
        deep: f32,
        /// How far from the wall it begins, in metres.
        arm: f32,
    },
    /// A post that stands on the ground, read from both sides.
    Totem {
        /// How thick it is, in metres.
        deep: f32,
    },
    /// A slab of stone or enamel: the name of a street, the number of a door.
    Plate {
        /// Whether it is stone.
        stone: bool,
    },
}

impl SignKind {
    /// How thick what carries the letters is, in metres.
    pub fn deep(self) -> f32 {
        match self {
            Self::Box { deep }
            | Self::Flag { deep, .. }
            | Self::Cross { deep, .. }
            | Self::Totem { deep } => deep,
            Self::Plate { .. } => 0.02,
            Self::Letters | Self::Decal | Self::Valance => 0.0,
        }
    }
}

/// A line as somebody read it.
#[derive(Debug, Clone, PartialEq)]
pub struct LineSpec {
    /// What it says.
    pub text: String,
    /// The hand.
    pub hand: Hand,
    /// Whether it leans to the right.
    pub slanted: bool,
    /// The colour of its letters.
    pub colour: Colour,
    /// How high its capitals are, in metres; as fits where nobody measured.
    pub high: Option<f32>,
    /// How wide it is from end to end, in metres; as comes from the pen where
    /// nobody measured.
    pub wide: Option<f32>,
    /// Where its middle is, right of the middle of the sign, and the foot of
    /// its letters above the foot of the sign; in its turn among the others
    /// where nobody said.
    pub at: Option<Vec2>,
}

/// A line of a sign, fit to be written.
#[derive(Debug, Clone, PartialEq)]
pub struct Line(LineSpec);

impl Line {
    /// What it says.
    pub fn text(&self) -> &str {
        &self.0.text
    }

    /// The hand.
    pub fn hand(&self) -> Hand {
        self.0.hand
    }

    /// Whether it leans to the right.
    pub fn is_slanted(&self) -> bool {
        self.0.slanted
    }

    /// The colour of its letters.
    pub fn colour(&self) -> Colour {
        self.0.colour
    }

    /// How high its capitals are, where somebody measured.
    pub fn high(&self) -> Option<f32> {
        self.0.high
    }

    /// How wide it is, where somebody measured.
    pub fn wide(&self) -> Option<f32> {
        self.0.wide
    }

    /// Where it is on the sign, where somebody said.
    pub fn at(&self) -> Option<Vec2> {
        self.0.at
    }
}

/// A part of the face of a sign in a colour of its own: the dark square
/// behind the T of a tobacconist, a band along its foot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    /// Its middle, right of the middle of the sign and up from its foot.
    pub middle: Vec2,
    /// How wide and how high it is, in metres.
    pub size: Vec2,
    /// Its colour.
    pub colour: Colour,
}

impl Field {
    /// Whether it lies on a face so wide and so high.
    fn lies_on(&self, (wide, high): (f32, f32)) -> bool {
        const LEEWAY: f32 = 0.01;
        let half = self.size * 0.5;
        self.size.min_element() > 0.005
            && self.middle.x.abs() + half.x <= wide * 0.5 + LEEWAY
            && self.middle.y - half.y >= -LEEWAY
            && self.middle.y + half.y <= high + LEEWAY
    }
}

/// A sign as a source tells it.
#[derive(Debug, Clone, PartialEq)]
pub struct SignSpec {
    /// What it is.
    pub kind: SignKind,
    /// The point of the wall behind its middle, on the plan.
    pub at: Vec2,
    /// The way the wall looks.
    pub out: Vec2,
    /// Its foot and its top above the ground before the wall, in metres.
    pub heights: (f32, f32),
    /// How wide it is, in metres.
    pub width: f32,
    /// How far out of the wall its back is, in metres; behind it, in a
    /// portico or in a doorway, less than nothing.
    pub off: f32,
    /// How thick its letters are, in metres; nothing if they are painted.
    pub relief: f32,
    /// The outline of its face.
    pub outline: Outline,
    /// The colour of its face; none if it is only letters.
    pub board: Option<Colour>,
    /// The colour of its sides and of the rim of its face; that of the face
    /// where nobody said.
    pub frame: Option<Colour>,
    /// The parts of its face in another colour, under what is written.
    pub fields: Vec<Field>,
    /// What is written on it; nothing where nobody could read it.
    pub lines: Vec<LineSpec>,
    /// Which way it is read.
    pub reading: Reading,
    /// Whether it shines by night.
    pub lit: bool,
}

/// Why something is no sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SignError {
    /// It is nowhere, or looks nowhere.
    #[error("the sign is nowhere")]
    Nowhere,
    /// Its measures are not those of a sign.
    #[error("no sign has such measures")]
    Measures,
    /// It sticks out where people walk.
    #[error("what sticks out begins at least {OVER_THE_HEADS} m high")]
    InTheWay,
    /// An empty line, one too long, or too many.
    #[error("a sign has at most {MOST_LINES} lines of at most {LONGEST} characters")]
    Lines,
    /// A character no font of ours has.
    #[error("the character {0:?} cannot be written")]
    Character(char),
    /// A telephone number or an address of the web.
    #[error("telephone numbers and addresses stay out")]
    Address,
}

/// Whether a text is one of those that stay out of the town.
fn is_an_address(text: &str) -> bool {
    const WEB: [&str; 5] = ["www", "http", ".it", ".com", ".net"];
    let small = text.to_lowercase();
    // The digits of a telephone come with spaces and dashes among them.
    let mut digits = 0;
    let telephone = text.chars().any(|letter| {
        if letter.is_ascii_digit() {
            digits += 1;
        } else if !matches!(letter, ' ' | '.' | '-' | '/' | '+') {
            digits = 0;
        }
        digits >= A_TELEPHONE
    });
    telephone || WEB.iter().any(|word| small.contains(word))
}

impl LineSpec {
    fn checked(mut self) -> Result<Line, SignError> {
        self.text = self.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let length = self.text.chars().count();
        if length == 0 || length > LONGEST {
            return Err(SignError::Lines);
        }
        let strange = |letter: &char| *letter != ' ' && !WRITABLE.contains(*letter);
        if let Some(letter) = self.text.chars().find(strange) {
            return Err(SignError::Character(letter));
        }
        if is_an_address(&self.text) {
            return Err(SignError::Address);
        }
        let sound = self.high.is_none_or(|high| (0.01..=4.0).contains(&high))
            && self.wide.is_none_or(|wide| (0.02..=30.0).contains(&wide))
            && self.at.is_none_or(Vec2::is_finite);
        sound.then_some(Line(self)).ok_or(SignError::Measures)
    }
}

/// A sign of the town.
#[derive(Debug, Clone, PartialEq)]
pub struct Sign {
    spec: SignSpec,
    lines: Vec<Line>,
}

impl Sign {
    /// Checks what was told.
    pub fn new(mut spec: SignSpec) -> Result<Self, SignError> {
        let out = spec.out.try_normalize().ok_or(SignError::Nowhere)?;
        if !spec.at.is_finite() {
            return Err(SignError::Nowhere);
        }
        spec.out = out;
        let (foot, top) = spec.heights;
        let deep = spec.kind.deep();
        let arm = match spec.kind {
            SignKind::Flag { arm, .. } | SignKind::Cross { arm, .. } => arm,
            _ => 0.0,
        };
        let sound = (0.0..=40.0).contains(&foot)
            && (0.03..=20.0).contains(&(top - foot))
            && (0.03..=30.0).contains(&spec.width)
            && (0.0..=1.5).contains(&deep)
            && (0.0..=2.0).contains(&arm)
            && (-12.0..=3.0).contains(&spec.off)
            && (0.0..=0.3).contains(&spec.relief)
            && match spec.outline {
                Outline::Arched(rise) => (0.02..=top - foot).contains(&rise),
                Outline::Square | Outline::Round => true,
            };
        if !sound {
            return Err(SignError::Measures);
        }
        let reach = match spec.kind {
            SignKind::Flag { .. } | SignKind::Cross { .. } => arm + spec.width,
            SignKind::Totem { .. } => 0.0,
            _ => spec.off + deep.max(spec.relief),
        };
        if foot < OVER_THE_HEADS && reach > FLUSH {
            return Err(SignError::InTheWay);
        }
        let face = (spec.width, top - foot);
        if !spec.fields.iter().all(|field| field.lies_on(face)) {
            return Err(SignError::Measures);
        }
        if spec.lines.len() > MOST_LINES {
            return Err(SignError::Lines);
        }
        let lines = core::mem::take(&mut spec.lines);
        let lines = lines.into_iter().map(LineSpec::checked);
        let lines = lines.collect::<Result<_, _>>()?;
        Ok(Self { spec, lines })
    }

    /// What it is.
    pub fn kind(&self) -> SignKind {
        self.spec.kind
    }

    /// The point of the wall behind its middle, on the plan.
    pub fn at(&self) -> Vec2 {
        self.spec.at
    }

    /// The way the wall looks.
    pub fn out(&self) -> Vec2 {
        self.spec.out
    }

    /// The way of the plan that is to the right of who looks at the wall.
    pub fn right(&self) -> Vec2 {
        self.spec.out.perp()
    }

    /// Its foot and its top above the ground before the wall.
    pub fn heights(&self) -> (f32, f32) {
        self.spec.heights
    }

    /// How wide it is.
    pub fn width(&self) -> f32 {
        self.spec.width
    }

    /// How far out of the wall its back is.
    pub fn off(&self) -> f32 {
        self.spec.off
    }

    /// How thick its letters are; nothing if they are painted.
    pub fn relief(&self) -> f32 {
        self.spec.relief
    }

    /// The outline of its face.
    pub fn outline(&self) -> Outline {
        self.spec.outline
    }

    /// The colour of its face, if it has one.
    pub fn board(&self) -> Option<Colour> {
        self.spec.board
    }

    /// The colour of its sides and of its rim, where somebody saw it.
    pub fn frame(&self) -> Option<Colour> {
        self.spec.frame
    }

    /// The parts of its face in another colour, under what is written.
    pub fn fields(&self) -> &[Field] {
        &self.spec.fields
    }

    /// What is written on it; nothing where nobody could read it.
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// Which way it is read.
    pub fn reading(&self) -> Reading {
        self.spec.reading
    }

    /// Whether it shines by night.
    pub fn is_lit(&self) -> bool {
        self.spec.lit
    }

    /// The plan of what of it stands on the ground, and how high it goes:
    /// nobody walks through it. Nothing for what hangs on a wall.
    pub fn stands(&self) -> Option<(Polygon, f32)> {
        let SignKind::Totem { deep } = self.spec.kind else {
            return None;
        };
        let middle = self.at() + self.out() * self.off();
        let (along, across) = (self.right() * self.width() * 0.5, self.out() * deep * 0.5);
        let corners = [
            middle + along + across,
            middle - along + across,
            middle - along - across,
            middle + along - across,
        ];
        Some((Polygon::plan(corners).ok()?, self.heights().1))
    }

    /// The light it gives by night to the street before it: more the larger
    /// it is, of the colour that shines most. Nothing if it is not lit.
    pub fn light(&self) -> Option<Light> {
        if !self.spec.lit {
            return None;
        }
        let (foot, top) = self.spec.heights;
        let wide = self.spec.width;
        let writing = self.lines.first().map(Line::colour);
        let colour = self.spec.board.or(writing)?;
        let deep = self.spec.kind.deep();
        // Far enough from the wall for its light to fall on it too.
        let away = match self.spec.kind {
            SignKind::Flag { arm, .. } | SignKind::Cross { arm, .. } => arm + wide * 0.5,
            _ => self.spec.off.max(0.0) + deep + 0.4,
        };
        Light::new(LightSpec {
            kind: LightKind::Sign { out: self.spec.out },
            at: self.spec.at + self.spec.out * away,
            height: f32::midpoint(foot, top),
            colour,
            reach: (4.0 + 3.0 * (wide * (top - foot)).sqrt()).min(9.0),
            known: Known::Seen,
        })
        .ok()
    }
}

#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures {
    //! A sign for the tests.

    use super::{Colour, Hand, LineSpec, Outline, Reading, SignKind, SignSpec, Vec2};

    /// A line in white, as it comes from the pen.
    pub fn line(text: &str) -> LineSpec {
        LineSpec {
            text: text.to_owned(),
            hand: Hand::Bold,
            slanted: false,
            colour: Colour([255, 255, 255]),
            high: None,
            wide: None,
            at: None,
        }
    }

    /// A box three metres wide and half a metre high on a wall that looks
    /// south, over a door.
    pub fn over_a_door(text: &str) -> SignSpec {
        SignSpec {
            kind: SignKind::Box { deep: 0.15 },
            at: Vec2::ZERO,
            out: Vec2::NEG_Y,
            heights: (3.0, 3.5),
            width: 3.0,
            off: 0.0,
            relief: 0.0,
            outline: Outline::Square,
            board: Some(Colour([20, 70, 50])),
            frame: None,
            fields: Vec::new(),
            lines: vec![line(text)],
            reading: Reading::Across,
            lit: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{line, over_a_door};
    use super::*;

    fn refused(change: impl Fn(&mut SignSpec)) -> Option<SignError> {
        let mut spec = over_a_door("BAR");
        change(&mut spec);
        Sign::new(spec).err()
    }

    #[test]
    fn a_sign_says_what_was_read_with_its_accents() {
        let sign = Sign::new(over_a_door("  CAFFÈ   dell’Orso, perché no? ")).expect("a sign");
        assert_eq!(sign.lines()[0].text(), "CAFFÈ dell’Orso, perché no?");
        // Who looks at a wall that looks south has the east on his right.
        assert!(sign.right().distance(Vec2::X) < 1e-6);
        // Nobody could read it: a box with nothing on it is a sign all the same.
        assert_eq!(refused(|spec| spec.lines.clear()), None);
    }

    #[test]
    fn what_cannot_be_written_is_refused_and_so_are_telephones_and_addresses() {
        let says = |text: &str| refused(|spec| spec.lines = vec![line(text)]);
        assert_eq!(says("\u{4e2d}"), Some(SignError::Character('\u{4e2d}')));
        assert_eq!(says("caffè @bar"), Some(SignError::Character('@')));
        assert_eq!(says("  "), Some(SignError::Lines));
        assert_eq!(says(&"a".repeat(LONGEST + 1)), Some(SignError::Lines));
        for text in [
            "Tel. 0541 123456",
            "www.bar.eu",
            "barmario.it",
            "333-12 34 567",
        ] {
            assert_eq!(says(text), Some(SignError::Address), "{text}");
        }
        // Years, hours and numbers of houses are not telephones.
        for text in ["dal 1925", "113", "7,30 - 13,00", "N. 12 / 14"] {
            assert_eq!(says(text), None, "{text}");
        }
        let many = |spec: &mut SignSpec| spec.lines = vec![line("x"); MOST_LINES + 1];
        assert_eq!(refused(many), Some(SignError::Lines));
    }

    #[test]
    fn a_flag_hangs_over_the_heads_and_a_plate_lies_on_the_wall() {
        let flag = SignKind::Flag {
            deep: 0.1,
            arm: 0.2,
        };
        let at = |kind: SignKind, foot: f32| {
            refused(|spec| {
                (spec.kind, spec.heights, spec.width) = (kind, (foot, foot + 0.6), 0.6);
            })
        };
        assert_eq!(at(flag, 2.1), Some(SignError::InTheWay));
        assert_eq!(at(flag, 2.2), None);
        assert_eq!(at(SignKind::Plate { stone: true }, 1.6), None);
        assert_eq!(
            at(SignKind::Box { deep: 0.4 }, 1.0),
            Some(SignError::InTheWay)
        );
        // A post stands on the ground, and is walked around.
        let post = |spec: &mut SignSpec| {
            (spec.kind, spec.heights) = (SignKind::Totem { deep: 0.2 }, (0.0, 2.5));
            (spec.width, spec.off) = (0.8, 1.0);
        };
        assert_eq!(refused(post), None);
        let mut spec = over_a_door("BAR");
        post(&mut spec);
        let (plan, top) = Sign::new(spec).expect("a post").stands().expect("a plan");
        assert!((plan.area() - 0.16).abs() < 1e-3 && (top - 2.5).abs() < 1e-6);
        assert!(plan.contains(Vec2::new(0.3, -1.0)));
        assert_eq!(
            Sign::new(over_a_door("BAR")).expect("a sign").stands(),
            None
        );
    }

    #[test]
    fn measures_no_sign_has_are_refused() {
        assert_eq!(
            refused(|spec| spec.out = Vec2::ZERO),
            Some(SignError::Nowhere)
        );
        assert_eq!(
            refused(|spec| spec.at.x = f32::NAN),
            Some(SignError::Nowhere)
        );
        for heights in [
            (3.0, 3.0),
            (3.5, 3.0),
            (-1.0, 1.0),
            (f32::NAN, 3.0),
            (3.0, 60.0),
        ] {
            assert_eq!(
                refused(|spec| spec.heights = heights),
                Some(SignError::Measures)
            );
        }
        assert_eq!(refused(|spec| spec.width = 80.0), Some(SignError::Measures));
        // A part of the face lies on the face.
        let part = |x: f32, high: f32| {
            refused(|spec| {
                spec.fields.push(Field {
                    middle: Vec2::new(x, 0.25),
                    size: Vec2::new(1.0, high),
                    colour: Colour([0, 0, 90]),
                });
            })
        };
        assert_eq!(part(-1.0, 0.5), None);
        assert_eq!(part(1.2, 0.5), Some(SignError::Measures));
        assert_eq!(part(0.0, 0.9), Some(SignError::Measures));
        // An arch no higher than the sign it is on.
        let arched = |rise: f32| refused(|spec| spec.outline = Outline::Arched(rise));
        assert_eq!(
            (arched(0.4), arched(0.6)),
            (None, Some(SignError::Measures))
        );
        let tall = |spec: &mut SignSpec| spec.lines[0].high = Some(9.0);
        assert_eq!(refused(tall), Some(SignError::Measures));
    }

    #[test]
    fn a_sign_that_shines_lights_the_street_before_it() {
        assert_eq!(Sign::new(over_a_door("BAR")).expect("a sign").light(), None);
        let mut spec = over_a_door("BAR");
        spec.lit = true;
        let light = Sign::new(spec).expect("a sign").light().expect("a light");
        assert!(light.at().y < -0.3 && (light.height() - 3.25).abs() < 1e-6);
        assert!((5.0..9.0).contains(&light.reach()) && light.is_a_lamp());
        assert_eq!(light.colour(), Colour([20, 70, 50]));
    }
}
