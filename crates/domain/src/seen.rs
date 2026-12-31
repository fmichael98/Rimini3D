//! What somebody saw in the walls of a house, opening by opening.
//!
//! A house told from its block (see [`crate::lot`]) can say how many windows
//! its front has; where they are, how high, which of them is a shop or a
//! cellar hatch is left to the dice. Where a photograph was measured, or
//! somebody stood in front of the wall with a tape, each opening is written
//! in its place: [`SeenWalls`] is that, wall by wall, with the plinth and
//! the string courses at the height they were measured. A wall nobody saw
//! is a plain one: what is not known is not made up.
//!
//! Measures run along each wall from the corner with the front (the front
//! itself from its left end, for who looks at it) and up from the ground at
//! the foot of the house.

use glam::Vec2;
use thiserror::Error;

use crate::bent::FrontLine;
use crate::city::Colour;
use crate::colonnade::{Colonnade, ColonnadeError, ColonnadeSpec};
use crate::hung::Hung;
use crate::lot::Lot;

/// The narrowest and the widest opening, in metres.
pub const WIDTHS: (f32, f32) = (0.2, 8.0);
/// The least height of an opening, in metres.
pub const LEAST_HEIGHT: f32 = 0.2;
/// The highest plinth, in metres: a whole ground floor of another colour,
/// or faced with stone up to the first floor.
pub const HIGHEST_PLINTH: f32 = 5.0;
/// How far below the foot of the house an opening may start, in metres:
/// where the street goes down along the wall.
pub const BELOW: f32 = 0.6;
/// How far past the corner of a wall an opening may go, in metres: a wall
/// is as long as the map says, give or take.
const PAST_THE_CORNER: f32 = 0.05;
/// How far a string course may stand out of the wall, in metres.
pub const FURTHEST_COURSE: f32 = 1.5;
/// How far a string course stands out when nobody measured it.
pub const USUAL_COURSE: f32 = 0.05;
/// The most balconies of a house.
pub const MOST_BALCONIES: usize = 600;
/// How far a wall may stray from the line of its side and still be it: a
/// wall further in, around a courtyard, is another one.
const OFF_THE_SIDE: f32 = 1.5;
/// How much further, for a metre along a side that is not square.
const ASKEW: f32 = 0.12;
/// The lowest and the highest floor of a balcony over the ground: under the
/// first one would walk into it.
const BALCONY: (f32, f32) = (2.4, 80.0);
/// The shortest and the longest balcony, in metres.
const LEAST_BALCONY: f32 = 0.6;
/// See [`LEAST_BALCONY`].
const LONGEST_BALCONY: f32 = 40.0;
/// How far out of the wall a balcony may go, in metres.
const OUT: (f32, f32) = (0.2, 3.0);
/// The most openings of one wall: a tower of twenty-seven floors has many.
pub const MOST_OPENINGS: usize = 600;
/// How deep in its wall what closes an opening may stand, in metres: no
/// deeper than whoever walks along the wall may be from it without meeting
/// it.
pub const DEPTHS: (f32, f32) = (0.02, 1.2);
/// The narrowest and the widest measured frame of an opening, in metres.
pub const BORDERS: (f32, f32) = (0.05, 0.8);
/// How far an edging of stone under the eaves may stand out of the wall, and
/// how high it may be, in metres.
const CROWN: ((f32, f32), (f32, f32)) = ((0.05, 1.5), (0.1, 2.0));
/// How far a pilaster may stand out of its wall, in metres.
const PROUD: (f32, f32) = (0.02, 0.6);
/// The highest cross on the tip of a gable, in metres.
const HIGHEST_CROSS: f32 = 6.0;
/// The highest panel under a window, in metres.
const HIGHEST_PANEL: f32 = 2.0;

/// One of the four sides of a house.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    /// The front.
    Front,
    /// The side on the right of who looks at the front.
    Right,
    /// The side on his left.
    Left,
    /// The back.
    Back,
}

/// What an opening is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpeningKind {
    /// A window, on its sill.
    Window,
    /// A door.
    Door,
    /// A shop window or a glazed shop door, in a dark frame.
    Shop,
    /// A hole that is dark inside: a hatch to a cellar, a vent.
    Hatch,
    /// A window from floor to ceiling in a frame of metal: a pane at the
    /// foot, two leaves, a pane over them.
    Glazed,
    /// A deep recess closed at the back: a covered terrace under the roof.
    Loggia,
    /// A recess with nothing in it, its back of the same stuff as the wall:
    /// a blind arch, a blind window.
    Niche,
    /// A recess with figures carved at its back: over the door of a church.
    Relief,
    /// A roller shutter of metal, down.
    Roller,
}

/// How a window is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Leaves {
    /// It has no shutters.
    #[default]
    Absent,
    /// Its shutters stand open against the wall.
    Open,
    /// Its shutters are closed.
    Closed,
    /// Its roller blind is down.
    Blind,
    /// Its shutters are ajar: each leaf a hand out of the wall.
    Ajar,
    /// Its roller blind is pushed out at the foot, for the air.
    Awning,
}

/// The iron in front of an opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Grate {
    /// None.
    #[default]
    Absent,
    /// Plain bars.
    Bars,
    /// Bars with a wrought crest that goes up to a point over the window.
    Crested,
    /// A low railing at the foot of a window that goes down to the floor.
    Rail,
}

/// What goes round an opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Frame {
    /// Nothing that stands out.
    #[default]
    Plain,
    /// A moulded frame.
    Moulded,
    /// Rusticated blocks of stone.
    Rusticated,
    /// A ring of bricks over its head.
    Bricks,
}

/// How the top of an opening goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Head {
    /// Level.
    #[default]
    Flat,
    /// A low arch.
    LowArch,
    /// Half a circle as wide as the opening.
    Round,
    /// The whole opening is a circle as wide as it is.
    Circle,
}

/// An opening, as it is written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpeningSpec {
    /// What it is.
    pub kind: OpeningKind,
    /// The middle of it along the wall, in metres.
    pub axis: f32,
    /// Its sill (or threshold) and its head above the ground, in metres.
    pub heights: (f32, f32),
    /// How wide it is, in metres.
    pub width: f32,
    /// How it is closed.
    pub leaves: Leaves,
    /// The iron in front of it.
    pub grate: Grate,
    /// What goes round it.
    pub frame: Frame,
    /// Whether it has a pale band over its head.
    pub banded: bool,
    /// Whether a hood of stone sticks out over it.
    pub hooded: bool,
    /// How its top goes.
    pub head: Head,
    /// How high the painted panel under its sill is, in metres; none is 0.
    pub panel: f32,
    /// The colour of what closes it, where it is not that of the others.
    pub colour: Option<Colour>,
    /// How far into the wall what closes it stands, in metres, where
    /// somebody measured it.
    pub depth: Option<f32>,
    /// Which share of the window its roller blind covers, from the top: all
    /// of it unless somebody saw it stopped half way.
    pub lowered: f32,
    /// Whether thin irons go out like rays in its round head (or in the
    /// whole of a round window), in front of the glass.
    pub rayed: bool,
    /// How wide its flat frame is, in metres, where somebody measured it:
    /// one that wide is of blocks and stands out of the wall more.
    pub border: Option<f32>,
}

impl OpeningSpec {
    /// An opening with nothing around it.
    pub fn plain(kind: OpeningKind, axis: f32, heights: (f32, f32), width: f32) -> Self {
        Self {
            kind,
            axis,
            heights,
            width,
            leaves: Leaves::Absent,
            grate: Grate::Absent,
            frame: Frame::Plain,
            banded: false,
            hooded: false,
            head: Head::Flat,
            panel: 0.0,
            colour: None,
            depth: None,
            lowered: 1.0,
            rayed: false,
            border: None,
        }
    }

    /// Where it starts and ends along the wall.
    pub fn span(&self) -> (f32, f32) {
        (self.axis - self.width * 0.5, self.axis + self.width * 0.5)
    }

    /// The same some floors further up.
    #[must_use]
    pub fn raised(self, by: f32) -> Self {
        Self {
            heights: (self.heights.0 + by, self.heights.1 + by),
            ..self
        }
    }

    fn is_sound(&self) -> bool {
        let (bottom, top) = self.heights;
        let numbers = [self.axis, bottom, top, self.width];
        numbers.iter().all(|number| number.is_finite())
            && (WIDTHS.0..=WIDTHS.1).contains(&self.width)
            && bottom >= -BELOW
            && top - bottom >= LEAST_HEIGHT
            && (0.0..=HIGHEST_PANEL).contains(&self.panel)
            && self
                .depth
                .is_none_or(|depth| (DEPTHS.0..=DEPTHS.1).contains(&depth))
            && (0.05..=1.0).contains(&self.lowered)
            // Rays start from the middle of something round.
            && self.border.is_none_or(|wide| {
                self.frame == Frame::Moulded && (BORDERS.0..=BORDERS.1).contains(&wide)
            })
            && (!self.rayed || matches!(self.head, Head::Round | Head::Circle))
    }

    fn overlaps(&self, other: &Self) -> bool {
        let shared = |a: (f32, f32), b: (f32, f32)| a.1.min(b.1) - a.0.max(b.0) > 1e-3;
        shared(self.span(), other.span()) && shared(self.heights, other.heights)
    }
}

/// A band that runs along the walls and stands out of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Course {
    /// Where it starts and ends above the ground, in metres.
    pub heights: (f32, f32),
    /// How far it stands out of the wall, in metres.
    pub out: f32,
}

/// The blocks of stone at the corners of the walls somebody saw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quoins {
    /// Where they start and end above the ground, in metres.
    pub heights: (f32, f32),
    /// How wide the widest are, in metres.
    pub width: f32,
}

/// What keeps who stands on a balcony from falling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Parapet {
    /// An iron railing.
    #[default]
    Railing,
    /// Panes of glass under a rail.
    Glass,
    /// A low wall.
    Masonry,
    /// A stone rail on turned balusters.
    Balusters,
}

/// A balcony, as it is written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BalconySpec {
    /// The middle of it along the wall, in metres.
    pub axis: f32,
    /// How high above the ground one stands on it.
    pub floor: f32,
    /// How wide it is along the wall, and how far it sticks out.
    pub width: f32,
    /// See `width`.
    pub out: f32,
    /// What stands at its edge.
    pub parapet: Parapet,
    /// The colour of its railing; dark iron when nobody says.
    pub rail: Option<Colour>,
    /// Whether it is a slab of bare stone on curved brackets; otherwise it
    /// is painted like the trim of the house.
    pub bracketed: bool,
}

impl BalconySpec {
    /// Where it starts and ends along the wall.
    pub fn span(&self) -> (f32, f32) {
        (self.axis - self.width * 0.5, self.axis + self.width * 0.5)
    }

    /// The same some floors further up.
    #[must_use]
    pub fn raised(self, by: f32) -> Self {
        Self {
            floor: self.floor + by,
            ..self
        }
    }

    fn is_sound(&self) -> bool {
        self.axis.is_finite()
            && (BALCONY.0..=BALCONY.1).contains(&self.floor)
            && (LEAST_BALCONY..=LONGEST_BALCONY).contains(&self.width)
            && (OUT.0..=OUT.1).contains(&self.out)
    }
}

/// A flat pilaster: a strip that stands out of a wall from its foot to its
/// head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lesene {
    /// The middle of it along the wall, in metres.
    pub axis: f32,
    /// Where it starts and ends above the ground, in metres.
    pub heights: (f32, f32),
    /// How wide it is, in metres.
    pub width: f32,
    /// How far out of the wall it stands, where it is a plain strip of the
    /// wall itself; else it is one of plaster, with its foot and its head.
    pub plain: Option<f32>,
}

/// The great cornice that goes round under the eaves of a church or of a
/// palace: a bed of stone with a broader face over it. On a gable end it
/// turns the corner, stops, and goes up along the two slopes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crown {
    /// How far out of the wall it goes, in metres.
    pub reach: f32,
    /// How high it is.
    pub height: f32,
    /// Whether it is a cove, a hollow quarter round under a narrow edge.
    pub cove: bool,
    /// How far it comes back along a gable end from each corner; from one
    /// to the other where nobody saw it stop.
    pub returns: Option<f32>,
}

/// The cross on the tip of a gable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cross {
    /// How high it is, in metres.
    pub height: f32,
    /// Whether a second pair of arms, shorter, is over the first: the cross
    /// of an archbishop.
    pub double: bool,
}

impl Crown {
    fn is_sound(&self) -> bool {
        (CROWN.0.0..=CROWN.0.1).contains(&self.reach)
            && (CROWN.1.0..=CROWN.1.1).contains(&self.height)
            && self.returns.is_none_or(|long| (0.2..=30.0).contains(&long))
    }
}

impl Lesene {
    /// Where it starts and ends along the wall.
    pub fn span(&self) -> (f32, f32) {
        (self.axis - self.width * 0.5, self.axis + self.width * 0.5)
    }
}

/// The brackets that carry the eaves: how far apart they are, how far they
/// stand out of the wall, how high they are, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Brackets {
    /// From the middle of one to the middle of the next.
    pub apart: f32,
    /// How far out of the wall they go.
    pub out: f32,
    /// How high they are.
    pub height: f32,
}

impl Brackets {
    fn is_sound(&self) -> bool {
        (0.25..=4.0).contains(&self.apart)
            && (0.05..=1.5).contains(&self.out)
            && (0.05..=1.5).contains(&self.height)
    }
}

/// What somebody saw in the walls of a house, as it is written.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SeenWallsSpec {
    /// The walls somebody saw, with their openings; one with none is blank.
    pub walls: Vec<(Side, Vec<OpeningSpec>)>,
    /// The balconies, each on its wall.
    pub balconies: Vec<(Side, BalconySpec)>,
    /// The flat pilasters, each on its wall.
    pub lesenes: Vec<(Side, Lesene)>,
    /// The pipes, the patches and the flowers, each on its wall.
    pub hung: Vec<(Side, Hung)>,
    /// How high the plinth is, in metres, and its colour.
    pub plinth: Option<(f32, Option<Colour>)>,
    /// The walls whose plinth is not that of the others: a front faced with
    /// stone where the lane beside it is only painted.
    pub plinths: Vec<(Side, (f32, Option<Colour>))>,
    /// The string courses, and the bands that stand out of the walls.
    pub courses: Vec<Course>,
    /// How high the band under the eaves is, in metres.
    pub cornice: Option<f32>,
    /// The great cornice that goes round under the eaves.
    pub crown: Option<Crown>,
    /// The cross on the tip of the front gable.
    pub cross: Option<Cross>,
    /// The brackets under the eaves.
    pub brackets: Option<Brackets>,
    /// The colour of courses, bands and frames.
    pub trim: Option<Colour>,
    /// The blocks at the corners.
    pub quoins: Option<Quoins>,
    /// The portico on piers the walls stand on.
    pub portico: Option<ColonnadeSpec>,
    /// How high above the sea the level is the heights are measured from,
    /// where somebody measured it: else it is the ground before the middle
    /// of the front. Houses that share a portico have it in common.
    pub level: Option<f32>,
}

/// Why what somebody saw does not fit the house.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SeenError {
    /// A measure is not a number, or no house has it.
    #[error("the measures of the walls of a house must be numbers a house can have")]
    Measure,
    /// Two openings of a wall overlap.
    #[error("two openings of a wall are in the same place")]
    Overlap,
    /// An opening is not in its wall.
    #[error("an opening goes past the end of its wall or above its eaves")]
    OffTheWall,
    /// Nobody told the house from its block, so its walls have no sides.
    #[error("only a house told from its block has a front and sides")]
    NoFront,
    /// The portico under it is not one.
    #[error(transparent)]
    Portico(#[from] ColonnadeError),
    /// An opening is where the portico leaves no wall.
    #[error("an opening is where the portico leaves no wall")]
    InThePortico,
    /// The front was said to go round and does not.
    #[error("a front that goes round follows its wall without a sharp corner, and has no portico")]
    NoCurve,
}

/// The walls of a house as somebody saw them: every opening in its wall,
/// under the eaves, clear of the others.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenWalls {
    spec: SeenWallsSpec,
    /// The line of the front, where it goes round.
    line: Option<FrontLine>,
    portico: Option<Colonnade>,
}

impl SeenWallsSpec {
    /// Whether every measure is one a house can have, under its eaves.
    fn is_sound(&self, eaves: f32) -> bool {
        let ordered = |(low, high): (f32, f32)| low >= 0.0 && high > low && high <= eaves;
        let own = self.plinths.iter().map(|(_, plinth)| *plinth);
        (self.plinth.into_iter().chain(own))
            .all(|(height, _)| (0.05..=HIGHEST_PLINTH).contains(&height))
            && self.courses.iter().all(|course| {
                ordered(course.heights) && (0.0..=FURTHEST_COURSE).contains(&course.out)
            })
            && self
                .cornice
                .is_none_or(|height| height > 0.0 && height < eaves)
            && self.brackets.is_none_or(|brackets| brackets.is_sound())
            && self
                .crown
                .is_none_or(|crown| crown.is_sound() && crown.height < eaves)
            && self
                .cross
                .is_none_or(|cross| (0.3..=HIGHEST_CROSS).contains(&cross.height))
            && self.lesenes.len() <= MOST_OPENINGS
            && self.lesenes.iter().all(|(_, strip)| {
                strip.axis.is_finite()
                    && ordered(strip.heights)
                    && (0.05..=WIDTHS.1).contains(&strip.width)
                    && strip
                        .plain
                        .is_none_or(|out| (PROUD.0..=PROUD.1).contains(&out))
            })
            && self
                .quoins
                .is_none_or(|quoins| ordered(quoins.heights) && (0.2..=3.0).contains(&quoins.width))
            && self
                .level
                .is_none_or(|level| (-10.0..=9000.0).contains(&level))
            && self.walls.iter().all(|(_, openings)| {
                openings.len() <= MOST_OPENINGS && openings.iter().all(OpeningSpec::is_sound)
            })
            && self.hung.len() <= MOST_OPENINGS
            && self.hung.iter().all(|(_, thing)| thing.is_sound(eaves))
            && self.balconies.len() <= MOST_BALCONIES
            && self.balconies.iter().all(|(_, seen)| seen.is_sound())
    }
}

impl SeenWalls {
    /// Checks a spec against the house: `lot` is where its front is,
    /// `corners` its footprint, `eaves` how high its walls go.
    pub fn new(
        spec: SeenWallsSpec,
        lot: Option<&Lot>,
        corners: &[Vec2],
        eaves: f32,
    ) -> Result<Self, SeenError> {
        let lot = lot.ok_or(SeenError::NoFront)?;
        if !spec.is_sound(eaves) {
            return Err(SeenError::Measure);
        }
        let line = if lot.look().curved {
            let line = FrontLine::along(corners, lot.from(), lot.to());
            // A portico runs straight.
            Some(
                line.filter(|_| spec.portico.is_none())
                    .ok_or(SeenError::NoCurve)?,
            )
        } else {
            None
        };
        let length_of = |side: Side| {
            if let Some(line) = line.as_ref().filter(|_| side == Side::Front) {
                return line.length();
            }
            corners
                .iter()
                .map(|corner| lot.reach(side, *corner))
                .fold(0.0, f32::max)
        };
        let hangs = |(side, seen): &(Side, BalconySpec)| {
            let (from, to) = seen.span();
            // One that goes on around a corner goes past it as far as it
            // sticks out.
            let past = seen.out + PAST_THE_CORNER;
            from >= -past && to <= length_of(*side) + past && seen.floor < eaves
        };
        if !spec.balconies.iter().all(hangs) {
            return Err(SeenError::OffTheWall);
        }
        let stands = |(side, strip): &(Side, Lesene)| {
            let (from, to) = strip.span();
            from >= -PAST_THE_CORNER && to <= length_of(*side) + PAST_THE_CORNER
        };
        if !spec.lesenes.iter().all(stands) {
            return Err(SeenError::OffTheWall);
        }
        let on_it = |(side, thing): &(Side, Hung)| {
            let (from, to) = thing.span();
            from >= -PAST_THE_CORNER && to <= length_of(*side) + PAST_THE_CORNER
        };
        if !spec.hung.iter().all(on_it) {
            return Err(SeenError::OffTheWall);
        }
        for (side, openings) in &spec.walls {
            let length = length_of(*side);
            for (index, opening) in openings.iter().enumerate() {
                let (from, to) = opening.span();
                if from < -PAST_THE_CORNER
                    || to > length + PAST_THE_CORNER
                    || opening.heights.1 > eaves
                {
                    return Err(SeenError::OffTheWall);
                }
                if openings[..index]
                    .iter()
                    .any(|other| opening.overlaps(other))
                {
                    return Err(SeenError::Overlap);
                }
            }
        }
        let portico = spec
            .portico
            .clone()
            .map(|portico| Colonnade::new(portico, lot, corners, eaves))
            .transpose()?;
        if let Some(portico) = &portico {
            let taken = |side: Side, opening: &OpeningSpec| {
                portico.arms().iter().any(|arm| {
                    let (from, to) = (arm.span(), opening.span());
                    arm.side() == side
                        && opening.heights.0 < portico.beam() - 1e-3
                        && from.1.min(to.1) - from.0.max(to.0) > PAST_THE_CORNER
                })
            };
            let clash = spec
                .walls
                .iter()
                .any(|(side, openings)| openings.iter().any(|opening| taken(*side, opening)));
            if clash {
                return Err(SeenError::InThePortico);
            }
        }
        Ok(Self {
            spec,
            line,
            portico,
        })
    }

    /// The line of the front, where it goes round: what is on the front is
    /// measured along it.
    pub fn front_line(&self) -> Option<&FrontLine> {
        self.line.as_ref()
    }

    /// The portico on piers these walls stand on.
    pub fn portico(&self) -> Option<&Colonnade> {
        self.portico.as_ref()
    }

    /// The same portico, to open its ends.
    pub(crate) fn portico_mut(&mut self) -> Option<&mut Colonnade> {
        self.portico.as_mut()
    }

    /// How high above the sea the level is the heights are measured from,
    /// where somebody measured it.
    pub fn level(&self) -> Option<f32> {
        self.spec.level
    }

    /// The blocks at the corners of the walls somebody saw.
    pub fn quoins(&self) -> Option<Quoins> {
        self.spec.quoins
    }

    /// Whether somebody saw a side, be there anything in it or not.
    pub fn saw(&self, side: Side) -> bool {
        self.spec.walls.iter().any(|(of, _)| *of == side)
    }

    /// The openings of a side; none if it is blank, or nobody saw it.
    pub fn on(&self, side: Side) -> &[OpeningSpec] {
        self.spec
            .walls
            .iter()
            .find(|(of, _)| *of == side)
            .map_or(&[], |(_, openings)| openings)
    }

    /// The balconies of a side.
    pub fn balconies(&self, side: Side) -> impl Iterator<Item = &BalconySpec> {
        self.spec
            .balconies
            .iter()
            .filter(move |(of, _)| *of == side)
            .map(|(_, seen)| seen)
    }

    /// The flat pilasters of a side.
    pub fn lesenes(&self, side: Side) -> impl Iterator<Item = &Lesene> {
        self.spec
            .lesenes
            .iter()
            .filter(move |(of, _)| *of == side)
            .map(|(_, strip)| strip)
    }

    /// The pipes, the patches and the flowers of a side.
    pub fn hung(&self, side: Side) -> impl Iterator<Item = &Hung> {
        self.spec
            .hung
            .iter()
            .filter(move |(of, _)| *of == side)
            .map(|(_, thing)| thing)
    }

    /// The great cornice that goes round under the eaves.
    pub fn crown(&self) -> Option<Crown> {
        self.spec.crown
    }

    /// The cross on the tip of the front gable.
    pub fn cross(&self) -> Option<Cross> {
        self.spec.cross
    }

    /// The brackets under the eaves.
    pub fn brackets(&self) -> Option<Brackets> {
        self.spec.brackets
    }

    /// How high the plinth is and its colour, on a side of the house or
    /// (`None`) on a wall that is on none of them.
    pub fn plinth(&self, side: Option<Side>) -> Option<(f32, Option<Colour>)> {
        let own = (self.spec.plinths.iter()).find(|(of, _)| Some(*of) == side);
        own.map(|(_, plinth)| *plinth).or(self.spec.plinth)
    }

    /// The string courses, and the bands that stand out of the walls.
    pub fn courses(&self) -> &[Course] {
        &self.spec.courses
    }

    /// How high the band under the eaves is.
    pub fn cornice(&self) -> Option<f32> {
        self.spec.cornice
    }

    /// The colour of courses, bands and frames.
    pub fn trim(&self) -> Option<Colour> {
        self.spec.trim
    }
}

impl Lot {
    /// Which side of the house a wall is, from the way it looks.
    pub fn side(&self, outward: Vec2) -> Side {
        let (along, inwards) = (outward.dot(self.along()), outward.dot(self.inwards()));
        if along.abs() > inwards.abs() {
            if along > 0.0 { Side::Right } else { Side::Left }
        } else if inwards > 0.0 {
            Side::Back
        } else {
            Side::Front
        }
    }

    /// Whether a point of a wall that looks like `side` is on that side, and
    /// not on a wall further in that looks the same way (a courtyard, the
    /// far wing of an L). `corners` is the outline of the house.
    pub fn is_on(&self, side: Side, point: Vec2, corners: &[Vec2]) -> bool {
        let along = self.reach(side, point).max(0.0);
        let room = OFF_THE_SIDE + along * ASKEW;
        let off = match side {
            Side::Front => (point - self.from()).dot(self.inwards()),
            Side::Right => (point - self.to()).dot(self.along()),
            Side::Left => (point - self.from()).dot(self.along()),
            Side::Back => {
                let depth = |corner: Vec2| (corner - self.from()).dot(self.inwards());
                let deepest = corners.iter().map(|corner| depth(*corner));
                deepest.fold(0.0, f32::max) - depth(point)
            }
        };
        off.abs()
            <= if side == Side::Front {
                crate::lot::BEND + 0.5
            } else {
                room
            }
    }

    /// How far a point of a side is along it: from the left end of the
    /// front, from the corner with the front on the two sides, from the
    /// left end for who looks at it on the back.
    pub fn reach(&self, side: Side, point: Vec2) -> f32 {
        match side {
            Side::Front => (point - self.from()).dot(self.along()),
            Side::Right => (point - self.to()).dot(self.inwards()),
            Side::Left => (point - self.from()).dot(self.inwards()),
            Side::Back => (self.to() - point).dot(self.along()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lot::{HouseLook, LotSpec};
    use crate::shape::Polygon;

    /// A house twelve metres wide and eight deep, its front to the south.
    fn house() -> (Lot, Vec<Vec2>) {
        let corners = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        let block = Polygon::new(corners.clone()).expect("a block");
        let spec = LotSpec {
            from: Vec2::ZERO,
            to: Vec2::new(12.0, 0.0),
            depth: Some(8.0),
            look: HouseLook::default(),
        };
        (Lot::new(spec, &block, &[]).expect("a house"), corners)
    }

    fn window(axis: f32, bottom: f32) -> OpeningSpec {
        OpeningSpec::plain(OpeningKind::Window, axis, (bottom, bottom + 1.6), 1.0)
    }

    fn seen(walls: Vec<(Side, Vec<OpeningSpec>)>) -> Result<SeenWalls, SeenError> {
        let (lot, corners) = house();
        let spec = SeenWallsSpec {
            walls,
            ..SeenWallsSpec::default()
        };
        SeenWalls::new(spec, Some(&lot), &corners, 9.0)
    }

    #[test]
    fn each_wall_has_its_side_and_is_measured_from_the_corner_with_the_front() {
        let (lot, _) = house();
        for (outward, side, point, reach) in [
            (-Vec2::Y, Side::Front, Vec2::new(3.0, 0.0), 3.0),
            (Vec2::X, Side::Right, Vec2::new(12.0, 2.0), 2.0),
            (-Vec2::X, Side::Left, Vec2::new(0.0, 2.0), 2.0),
            (Vec2::Y, Side::Back, Vec2::new(11.0, 8.0), 1.0),
        ] {
            assert_eq!(lot.side(outward), side);
            assert!((lot.reach(side, point) - reach).abs() < 1e-4, "{side:?}");
        }
    }

    #[test]
    fn what_somebody_saw_stays_in_its_wall() {
        let walls = seen(vec![
            (Side::Front, vec![window(2.0, 1.0), window(2.0, 4.0)]),
            (Side::Left, vec![]),
        ])
        .expect("it fits");
        assert_eq!(walls.on(Side::Front).len(), 2);
        // A blank wall and one nobody saw have nothing in them.
        assert!(walls.on(Side::Left).is_empty() && walls.on(Side::Back).is_empty());
        // Past the corner of a side eight metres deep, over the eaves, one
        // on the other, no height at all.
        let on = |side: Side, openings: Vec<OpeningSpec>| seen(vec![(side, openings)]);
        assert_eq!(
            on(Side::Right, vec![window(9.0, 1.0)]),
            Err(SeenError::OffTheWall)
        );
        assert!(on(Side::Front, vec![window(9.0, 1.0)]).is_ok());
        assert_eq!(
            on(Side::Front, vec![window(3.0, 8.0)]),
            Err(SeenError::OffTheWall)
        );
        assert_eq!(
            on(Side::Front, vec![window(3.0, 1.0), window(3.5, 2.0)]),
            Err(SeenError::Overlap)
        );
        let flat = OpeningSpec {
            heights: (2.0, 2.0),
            ..window(3.0, 1.0)
        };
        assert_eq!(on(Side::Front, vec![flat]), Err(SeenError::Measure));
        let lost = OpeningSpec {
            axis: f32::NAN,
            ..window(3.0, 1.0)
        };
        assert_eq!(on(Side::Front, vec![lost]), Err(SeenError::Measure));
        // What closes an opening is in the wall, not in the next room; rays
        // want something round to start from.
        for (depth, head, rayed, sound) in [
            (Some(0.4), Head::Flat, false, true),
            (Some(4.0), Head::Flat, false, false),
            (None, Head::Round, true, true),
            (None, Head::Flat, true, false),
        ] {
            let seen = OpeningSpec {
                head,
                depth,
                rayed,
                ..window(3.0, 1.0)
            };
            assert_eq!(on(Side::Front, vec![seen]).is_ok(), sound, "{seen:?}");
        }
        // A frame has a width only where there is a frame.
        for (frame, border, sound) in [
            (Frame::Moulded, Some(0.4), true),
            (Frame::Plain, Some(0.4), false),
            (Frame::Moulded, Some(3.0), false),
        ] {
            let seen = OpeningSpec {
                frame,
                border,
                ..window(3.0, 1.0)
            };
            assert_eq!(on(Side::Front, vec![seen]).is_ok(), sound, "{seen:?}");
        }
        // A building nobody told from its block has no front to speak of.
        let (_, corners) = house();
        assert_eq!(
            SeenWalls::new(SeenWallsSpec::default(), None, &corners, 9.0),
            Err(SeenError::NoFront)
        );
    }

    #[test]
    fn a_great_cornice_a_cross_and_a_strip_of_wall_have_measures_of_their_own() {
        let (lot, corners) = house();
        let fits = |spec: SeenWallsSpec| SeenWalls::new(spec, Some(&lot), &corners, 9.0).is_ok();
        let crown = |reach, height, returns| SeenWallsSpec {
            crown: Some(Crown {
                reach,
                height,
                cove: false,
                returns,
            }),
            ..SeenWallsSpec::default()
        };
        assert!(fits(crown(0.35, 0.5, Some(2.3))) && fits(crown(0.35, 0.5, None)));
        // It sticks out like a roof, is not there, stops before it starts.
        for (reach, height, returns) in [
            (2.0, 0.5, None),
            (0.35, 0.0, None),
            (0.35, 0.5, Some(0.0)),
            (f32::NAN, 0.5, None),
        ] {
            assert!(!fits(crown(reach, height, returns)));
        }
        let cross = |height| SeenWallsSpec {
            cross: Some(Cross {
                height,
                double: false,
            }),
            ..SeenWallsSpec::default()
        };
        assert!(fits(cross(1.8)) && !fits(cross(0.0)) && !fits(cross(60.0)));
        let strip = |plain| SeenWallsSpec {
            lesenes: vec![(
                Side::Front,
                Lesene {
                    axis: 2.0,
                    heights: (0.0, 8.0),
                    width: 1.9,
                    plain,
                },
            )],
            ..SeenWallsSpec::default()
        };
        assert!(fits(strip(None)) && fits(strip(Some(0.12))) && !fits(strip(Some(3.0))));
    }
}
