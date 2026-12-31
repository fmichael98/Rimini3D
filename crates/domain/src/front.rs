//! The front of a palace that stands on an arcade: a portico of equal
//! arches on piers at the ground, windows above, a cornice or a row of
//! merlons at the top. Palazzo Garampi in piazza Cavour has one, seven
//! round arches long with a window over each; the Arengo beside it has
//! six pointed arches under four polifore and seventeen merlons.
//!
//! Heights are measured from the floor of the portico, as one measures
//! them on a drawing of the front; the floor itself is some steps above
//! the ground.

mod arch;
pub mod climb;
mod crown;
mod flank;
mod gothic;
mod polifora;
mod portal;
mod sides;
mod steps;
mod trim;
mod walled;
mod walls;

use glam::Vec2;
use thiserror::Error;

pub use self::arch::ArchShape;
pub use self::crown::{Battlements, Crown, Eaves, MOST_STONES, Merlon, StoneRow};
pub use self::flank::{Beyond, Flank, FlankArch, Hand, MOST_ON_A_FLANK, Turned};
pub use self::gothic::{
    Archetti, Gothic, Grate, HIGHEST_GABLE, HighMerlon, MOST_PUTLOG_ROWS, MerlonPlace, Putlogs,
    Rosette, gable_at,
};
pub use self::polifora::{MOST_POLIFORE, Polifora};
pub use self::portal::{Hood, Portal};
pub use self::sides::{FROM_THE_CORNER, MOST_SIDE_ROWS, SideRow, Sides};
pub use self::steps::{
    CommonFoot, LAST_TREAD, MOST_ADDED_STEPS, Ramps, TERRACE, TREAD, Terrace, Tread, TreadKind,
};
pub use self::trim::{Tablet, Trim, UnderArch};
pub use self::walls::{
    Arched, CornerFlight, Filling, Flight, MOST_IN_A_WALL, MOST_WALLS, Openings, SideWall,
};
use crate::city::Colour;
use crate::math::right_of;
use crate::shape::Polygon;

/// The fewest and the most arches of a portico.
pub const BAYS: (u8, u8) = (1, 40);
/// The narrowest arch one walks through, in metres.
pub const NARROWEST_ARCH: f32 = 1.2;
/// The highest the floor of a portico stands above the ground.
pub const HIGHEST_FLOOR: f32 = 3.0;
/// The shallowest and the deepest portico, from its face to the wall at the back.
pub const DEPTH: (f32, f32) = (1.5, 12.0);
/// The most rows of windows above the arches.
pub const MOST_ROWS: usize = 6;
/// The farthest a blind hangs behind the face of the wall, in metres.
pub const DEEPEST_RECESS: f32 = 0.6;
/// The farthest the cornice at the eaves reaches out.
pub const WIDEST_EAVES: f32 = 1.5;
/// The lowest and the highest course of a rusticated pier.
pub const COURSE: (f32, f32) = (0.15, 1.0);
/// The most downpipes on a front.
pub const MOST_PIPES: usize = 16;
/// The most openings in the wall at the back of a portico.
pub const MOST_OPENINGS: usize = 64;
/// How far from the stated direction a wall may look and still be the front (cosine).
const FACING: f32 = 0.94;
/// How far from a straight line two stretches of the same front may be, in metres.
const STRAIGHT: f32 = 0.3;

/// A row of windows, one over each arch: heights above the floor of the portico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowRow {
    /// Where the opening starts.
    pub sill: f32,
    /// Where the opening ends.
    pub lintel: f32,
    /// How wide the opening is.
    pub width: f32,
    /// Whether a flat hood on a stone frame crowns it (the main floor) or a plain frame.
    pub hooded: bool,
    /// How far behind the face of the wall its blind hangs.
    pub recess: f32,
}

/// How a portico is covered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ceiling {
    /// A flat ceiling just above the arches.
    #[default]
    Flat,
    /// A groin vault over every bay, springing with the arches; `tied`
    /// when iron ties cross every arch at the springing.
    Vaults {
        /// Whether iron ties hold the arches.
        tied: bool,
    },
}

/// The half column that stands against each side of a pier, under the
/// arch: heights above the floor of the portico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Respond {
    /// How thick its shaft is.
    pub diameter: f32,
    /// The top of the stone plinth pier and half columns stand on.
    pub plinth: f32,
    /// How high its stone capital is, under the springing of the arch.
    pub capital: f32,
}

/// How the piers of a portico are dressed.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Order {
    /// A pilaster on its pedestal on the face of every pier, under an
    /// entablature as long as the front; piers of stone at the two ends,
    /// stones at the corners, a balcony over the first arch and the last.
    #[default]
    Pilasters,
    /// Bare piers on stone plinths, and against their sides, under every
    /// arch, a half column with a stone capital.
    Responds(Respond),
}

/// Where the steps up to the floor of a portico are.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Stair {
    /// In every arch, between the plinths of its piers.
    #[default]
    Between,
    /// In front of the whole front, as long as it is.
    Along {
        /// How deep each step is.
        tread: f32,
    },
    /// Two flights along the front, one from each side, up to a landing
    /// before its door.
    Ramps(Ramps),
}

/// The column that stands against each pier at the two ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerColumn {
    /// How thick its shaft is.
    pub diameter: f32,
    /// Where the shaft starts, on its pedestal.
    pub foot: f32,
    /// Where the shaft ends, under its capital.
    pub head: f32,
}

/// A niche with a round head in the wall above the portico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Niche {
    /// Its middle, as a distance along the front from its left end.
    pub axis: f32,
    /// Where it starts.
    pub sill: f32,
    /// The top of its round head.
    pub head: f32,
    /// How wide it is.
    pub width: f32,
    /// The top of the canopy that hangs over it, when it has one.
    pub canopy: Option<f32>,
}

/// A pipe that brings the rain down the front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Downpipe {
    /// Where it runs down the wall above the portico, as a distance along
    /// the front from its left end.
    pub at: f32,
    /// Where it goes on down a pier to the ground, when it does: it steps
    /// aside around the cornice of the portico.
    pub foot: Option<f32>,
}

/// What an opening in the wall at the back of a portico is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    /// A doorway with a round head in a rusticated surround.
    Portal,
    /// A door in a stone frame.
    Door,
    /// A window in a stone frame.
    Window,
}

/// An opening in the wall at the back of a portico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackOpening {
    /// What it is.
    pub kind: Opening,
    /// Its middle, as a distance along the front from its left end.
    pub axis: f32,
    /// Where it starts: the floor, for a door.
    pub sill: f32,
    /// Where it ends (the top of the round head, for a portal).
    pub head: f32,
    /// How wide it is.
    pub width: f32,
}

/// What stands out of a front, or opens in it, besides arches and windows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Relief {
    /// What ends the front at the top.
    pub crown: Crown,
    /// How wide the band around every arch is, when it has one.
    pub archivolt: Option<f32>,
    /// Rows of stones standing out of the wall above the portico.
    pub stones: Vec<StoneRow>,
    /// How the portico is covered.
    pub ceiling: Ceiling,
    /// How high a course of the rusticated piers at the two ends is.
    pub rustic: Option<f32>,
    /// The column against each of those piers.
    pub column: Option<CornerColumn>,
    /// A niche in the wall above the portico.
    pub niche: Option<Niche>,
    /// The downpipes.
    pub downpipes: Vec<Downpipe>,
    /// The openings of the wall at the back of the portico.
    pub back: Vec<BackOpening>,
    /// How the walls that are not the front are made.
    pub sides: Sides,
    /// What somebody saw in those walls, one by one.
    pub walls: Vec<SideWall>,
    /// The platform before the front its steps go down from, when it has one.
    pub terrace: Option<Terrace>,
    /// Where the ground was measured from, when the front stands on the
    /// terrace of its neighbour.
    pub common_foot: Option<CommonFoot>,
    /// The side walls the portico goes round to, at the left end of the
    /// front and at the right one.
    pub flanks: [Option<Flank>; 2],
    /// What a medieval front has besides: a high merlon, gables, little
    /// arches, grates.
    pub gothic: Gothic,
}

/// What is known of an arcaded front before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct ArcadeFrontSpec {
    /// Where the front looks.
    pub towards: Vec2,
    /// How many arches.
    pub bays: u8,
    /// How high the floor of the portico is above the ground.
    pub floor: f32,
    /// How many steps climb to it.
    pub steps: u8,
    /// Where the steps are.
    pub stair: Stair,
    /// The shape of the arches.
    pub arch: ArchShape,
    /// Where the arches spring.
    pub springing: f32,
    /// How wide a pier between two arches is.
    pub pier: f32,
    /// How wide the pier at the left end is, and the one at the right end.
    pub corners: (f32, f32),
    /// How the piers are dressed.
    pub order: Order,
    /// How thick the piers are, from the face inwards.
    pub thick: f32,
    /// How deep the portico is, from the face to the wall at the back.
    pub depth: f32,
    /// The top of the cornice above the arches: where the storey of the
    /// portico ends, when it has none.
    pub cornice: f32,
    /// The rows of windows above, from the lowest.
    pub rows: Vec<WindowRow>,
    /// The windows of several lights, wherever they are.
    pub polifore: Vec<Polifora>,
    /// The stone course under the top row: where it starts and where it ends.
    pub course: Option<(f32, f32)>,
    /// The dressed stone of piers, frames and courses.
    pub stone: Colour,
    /// The blinds of the windows.
    pub blinds: Colour,
    /// What stands out of the front, or opens in it, besides arches and windows.
    pub relief: Relief,
}

/// Why a spec is not an arcaded front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrontError {
    /// A measure is not a number, or is not positive.
    #[error("every measure of a front must be a positive number")]
    Measure,
    /// The number of arches is out of range.
    #[error("a portico has from 1 to 40 arches")]
    Bays,
    /// The floor is too high above the ground.
    #[error("the floor of a portico stands at most 3 m above the ground")]
    Floor,
    /// The portico is too shallow or too deep, or its piers fill it.
    #[error("a portico is from 1.5 to 12 m deep, and deeper than its piers")]
    Depth,
    /// The building has no straight wall looking that way.
    #[error("no wall of the building looks that way")]
    NoWall,
    /// The arches would be too narrow.
    #[error("the piers leave no room for the arches")]
    NoRoom,
    /// The arches would rise into the cornice.
    #[error("the arches rise above their cornice")]
    Arches,
    /// A pointed arch lower than a round one, or steeper than any arch.
    #[error("a pointed arch rises from once to three times half its span")]
    Pointed,
    /// Groin vaults over arches that are not round.
    #[error("groin vaults spring with round arches")]
    Vaults,
    /// The half columns do not fit their piers, or the plinth is too high.
    #[error("half columns stand on their plinth, within the pier and under the springing")]
    Order,
    /// The steps in front of the portico are too shallow or too deep, or
    /// the terrace they go down from makes no platform before the front.
    #[error("a step before a portico is from 0.2 to 1.5 m deep, its terrace from 0.3 to 20 m")]
    Steps,
    /// A polifora makes no window, is outside the wall, or runs into another opening.
    #[error("a polifora stands above the cornice, clear of the ends and of the other openings")]
    Polifore,
    /// The battlements do not fit the front.
    #[error("merlons stand on a parapet above the windows, with a gap between them")]
    Battlements,
    /// A row of stones is outside the wall above the portico.
    #[error("a row of stones is set in the wall above the portico, under its top")]
    Stones,
    /// The rows of windows of the sides do not stand one above the other under the top.
    #[error(
        "the windows of the sides stand in rows one above the other, under the top of the wall"
    )]
    Sides,
    /// A wall described on its own is no wall of the building, or its openings do not fit it.
    #[error("the openings of a wall stand in a wall of the building, clear of one another")]
    Walls,
    /// A flank the portico goes round to is no wall beside the front, or its pieces do not fit it.
    #[error(
        "the arches of a flank follow one another along the wall at a square corner of the front"
    )]
    Flanks,
    /// The high merlon, the gables, the little arches, the grates or the
    /// holes of the scaffolding do not fit the front.
    #[error("a high merlon, gables, little arches, grates and putlog holes must fit their front")]
    Gothic,
    /// A front with no arcade that has something only a portico has.
    #[error("a front with no arcade has nothing of a portico: no vaults, no windows over arches")]
    Walled,
    /// The rows of windows are not one above the other, over the cornice.
    #[error("the rows of windows must rise one above the other, over the cornice")]
    Rows,
    /// A blind hangs in front of the wall, or too far behind it.
    #[error("a blind hangs at most 0.6 m behind the face of the wall")]
    Recess,
    /// The cornice at the eaves starts among the windows, or reaches too far.
    #[error("the cornice at the eaves starts above the windows and reaches out at most 1.5 m")]
    Eaves,
    /// The column or the courses of the piers at the ends do not fit them.
    #[error("the column and the courses of the piers at the ends must fit them")]
    Corners,
    /// The niche is not in the wall above the portico, or runs into a window.
    #[error("a niche stands above the cornice, clear of the windows and of the ends")]
    Niche,
    /// A downpipe is outside the front, or runs across an opening.
    #[error("a downpipe runs inside the front, clear of windows and niche")]
    Pipes,
    /// An opening at the back does not fit its wall, or runs into another.
    #[error("the openings at the back must fit their wall, clear of one another")]
    Back,
}

/// The front of a palace on an arcade, fitted to a wall of its building.
#[derive(Debug, Clone, PartialEq)]
pub struct ArcadeFront {
    spec: ArcadeFrontSpec,
    from: Vec2,
    to: Vec2,
    spacing: f32,
    square: (bool, bool),
    walls: Vec<walls::Fitted>,
    flanks: [Option<flank::Fitted>; 2],
    /// How far behind the front its building goes.
    behind: f32,
}

/// How far behind a front at `from`, that looks `towards`, an outline goes.
fn depth_behind(outline: &Polygon, from: Vec2, towards: Vec2) -> f32 {
    outline
        .points()
        .iter()
        .map(|point| (from - *point).dot(towards))
        .fold(0.0, f32::max)
}

impl ArcadeFront {
    /// Checks a spec and fits it to the wall of `outline` that looks its way.
    pub fn new(mut spec: ArcadeFrontSpec, outline: &Polygon) -> Result<Self, FrontError> {
        // No arches, and the walls all made as the sides say: a front with no arcade.
        if spec.bays == 0 && matches!(spec.relief.sides, Sides::Like(_)) {
            return walled::fit(spec, outline);
        }
        let measures = [
            spec.springing,
            spec.pier,
            spec.corners.0,
            spec.corners.1,
            spec.thick,
            spec.depth,
            spec.cornice,
        ];
        if measures.iter().any(|m| !m.is_finite() || *m <= 0.0) || !spec.floor.is_finite() {
            return Err(FrontError::Measure);
        }
        if !(BAYS.0..=BAYS.1).contains(&spec.bays) {
            return Err(FrontError::Bays);
        }
        if !(0.0..=HIGHEST_FLOOR).contains(&spec.floor) {
            return Err(FrontError::Floor);
        }
        if !(DEPTH.0..=DEPTH.1).contains(&spec.depth) || spec.thick >= spec.depth {
            return Err(FrontError::Depth);
        }
        spec.towards = spec.towards.try_normalize().ok_or(FrontError::NoWall)?;
        let (from, to) = wall_looking(outline, spec.towards).ok_or(FrontError::NoWall)?;
        let length = from.distance(to);
        let spacing = (length - spec.corners.0 - spec.corners.1 + spec.pier) / f32::from(spec.bays);
        if spacing - spec.pier < NARROWEST_ARCH {
            return Err(FrontError::NoRoom);
        }
        let along = (to - from).normalize_or(Vec2::X);
        spec.towards = right_of(along);
        let square = (
            turns_square(outline, from, along, spec.towards),
            turns_square(outline, to, -along, spec.towards),
        );
        let mut front = Self {
            spec,
            from,
            to,
            spacing,
            square,
            walls: Vec::new(),
            flanks: [None, None],
            behind: depth_behind(outline, from, right_of(along)),
        };
        front.arcade_fits()?;
        front.rows_fit()?;
        front.polifore_fit()?;
        front.relief_fits()?;
        front.terrace_fits()?;
        front.crown_fits()?;
        front.flanks = front.fit_flanks(outline)?;
        front.walls = walls::fit(
            &front.spec.relief.walls,
            outline,
            Some((front.spec.towards, front.spec.cornice)),
            (walls::LOWEST, front.top_of_the_wall()),
            front.spec.floor,
        )?;
        // What was seen in the wall over the arcade keeps clear of its windows.
        let clear = front
            .seen_on_the_front()
            .boxes()
            .all(|(along, up)| !front.crosses_an_opening((along.0 - 0.1, along.1 + 0.1), up));
        if !clear {
            return Err(FrontError::Walls);
        }
        Ok(front)
    }

    /// What somebody saw in the wall over the arcade besides the windows
    /// that stand over each arch and the polifore: distances from the left
    /// end of the front.
    pub fn seen_on_the_front(&self) -> Openings {
        if self.is_walled() {
            return Openings::default();
        }
        self.openings_along(self.from, self.along(), self.length())
    }

    /// What a medieval front has besides its arches, windows and merlons.
    pub fn gothic(&self) -> &Gothic {
        &self.spec.relief.gothic
    }

    /// Where a stretch of wall that starts at `from` and runs `along`, with
    /// the building on its left, is on the gable it is part of: how far
    /// from the start of that whole wall, how long that is, how much its
    /// parapet climbs. Nothing for a wall that is no gable.
    pub fn gable_along(&self, from: Vec2, along: Vec2) -> Option<(f32, f32, f32)> {
        let rise = self.spec.relief.gothic.gable?;
        if along.dot(self.towards()).abs() < 0.99 {
            return None;
        }
        // The two walls beside the front run between it and the farthest
        // wall behind it.
        let back = self.behind;
        let deep = (self.from - from).dot(self.towards());
        let onwards = along.dot(self.towards()) < 0.0;
        let start = if onwards { deep } else { back - deep };
        Some((start, back, rise))
    }

    /// Where the merlons of the front stand, the high one in the middle
    /// among them; none, if the front does not end in merlons.
    pub fn merlon_places(&self) -> Vec<MerlonPlace> {
        self.battlements().map_or_else(Vec::new, |merlons| {
            merlons.places(self.length(), self.spec.relief.gothic.high_merlon)
        })
    }

    /// Where the wall ends at the top, above the floor of the portico: the
    /// parapet under the merlons, the foot of a measured cornice, or as
    /// high as any wall goes.
    fn top_of_the_wall(&self) -> f32 {
        match self.spec.relief.crown {
            Crown::Unmeasured => walls::HIGHEST,
            Crown::Cornice(eaves) => eaves.foot,
            Crown::Battlements(battlements) => battlements.sill,
        }
    }

    /// Whether the front has no arcade: a wall from the ground like the
    /// others of its building, all made as its sides say.
    pub fn is_walled(&self) -> bool {
        self.spec.bays == 0
    }

    /// What somebody saw open in a stretch of a wall that is not the front
    /// on the arcade: the stretch starts at `from` and runs `length` metres
    /// `along`, with the building on its left; distances are from `from`.
    pub fn openings_along(&self, from: Vec2, along: Vec2, length: f32) -> Openings {
        let mut found = Openings::default();
        for wall in &self.walls {
            let seen = wall.along(from, along, length);
            found.polifore.extend(seen.polifore);
            found.arched.extend(seen.arched);
            found.stair = found.stair.or(seen.stair);
        }
        found
    }

    /// Checks the arches against their cornice, and how piers and steps are made.
    fn arcade_fits(&self) -> Result<(), FrontError> {
        let spec = &self.spec;
        if !spec.arch.spans(self.radius()) {
            return Err(FrontError::Pointed);
        }
        let band = spec.relief.archivolt.unwrap_or(0.0);
        if !(0.0..=1.0).contains(&band) || self.crown() + band + 0.2 > spec.cornice {
            return Err(FrontError::Arches);
        }
        let vaulted = matches!(spec.relief.ceiling, Ceiling::Vaults { .. });
        if vaulted && spec.arch != ArchShape::Round {
            return Err(FrontError::Vaults);
        }
        let respond_fits = |respond: Respond| {
            (0.2..=spec.thick).contains(&respond.diameter)
                && respond.diameter <= self.radius() * 0.5
                && (0.05..=1.0).contains(&respond.capital)
                && (0.0..=1.5).contains(&respond.plinth)
                && respond.plinth + 0.5 <= spec.springing - respond.capital
        };
        if matches!(spec.order, Order::Responds(respond) if !respond_fits(respond)) {
            return Err(FrontError::Order);
        }
        if matches!(spec.stair, Stair::Along { tread } if !(0.2..=1.5).contains(&tread)) {
            return Err(FrontError::Steps);
        }
        if matches!(spec.stair, Stair::Ramps(ramps) if !ramps.climb_to(spec.floor)) {
            return Err(FrontError::Steps);
        }
        Ok(())
    }

    /// Checks the rows of windows: one above the other, over the cornice.
    fn rows_fit(&self) -> Result<(), FrontError> {
        let mut below = self.spec.cornice;
        let rows = &self.spec.rows;
        let fit = |row: &WindowRow| row.width > 0.2 && row.width < self.spacing - 0.4;
        if rows.len() > MOST_ROWS || !rows.iter().all(fit) {
            return Err(FrontError::Rows);
        }
        for row in rows {
            if !(row.sill.is_finite() && row.lintel.is_finite())
                || row.sill < below
                || row.lintel < row.sill + 0.3
            {
                return Err(FrontError::Rows);
            }
            below = row.lintel;
        }
        let course_fits = |(under, over): (f32, f32)| {
            under.is_finite() && over.is_finite() && under >= self.spec.cornice && over > under
        };
        if !self.spec.course.is_none_or(course_fits) {
            return Err(FrontError::Rows);
        }
        Ok(())
    }

    /// Checks the polifore: each a window, in the wall above the portico,
    /// clear of the two ends, of the rows of windows and of one another.
    fn polifore_fit(&self) -> Result<(), FrontError> {
        let polifore = &self.spec.polifore;
        let fits = |window: &Polifora| {
            let (from, to) = window.span();
            window.is_a_window()
                && from >= 0.2
                && to <= self.length() - 0.2
                && window.sill >= self.spec.cornice
                && !self.crosses_a_window((from - 0.1, to + 0.1), (window.sill, window.top()))
        };
        let apart = |(index, one): (usize, &Polifora)| {
            polifore.iter().skip(index + 1).all(|other| {
                one.span().1 + 0.2 <= other.span().0
                    || other.span().1 + 0.2 <= one.span().0
                    || one.top() <= other.sill
                    || other.top() <= one.sill
            })
        };
        if polifore.len() > MOST_POLIFORE
            || !polifore.iter().all(fits)
            || !polifore.iter().enumerate().all(apart)
        {
            return Err(FrontError::Polifore);
        }
        Ok(())
    }

    /// Where the highest opening of the wall above the portico ends.
    fn highest_opening(&self) -> f32 {
        let rows = self.spec.rows.last().map(|row| row.lintel);
        let polifore = self.spec.polifore.iter().map(Polifora::top);
        rows.into_iter()
            .chain(polifore)
            .fold(self.spec.cornice, f32::max)
    }

    /// Checks what ends the front at the top, and the stones set under it.
    fn crown_fits(&self) -> Result<(), FrontError> {
        let highest = self.highest_opening();
        let top = match self.spec.relief.crown {
            Crown::Unmeasured => f32::INFINITY,
            Crown::Cornice(eaves) => {
                if !(eaves.foot >= highest && (0.05..=WIDEST_EAVES).contains(&eaves.reach)) {
                    return Err(FrontError::Eaves);
                }
                eaves.foot
            }
            Crown::Battlements(battlements) => {
                let crest = self.spec.relief.gothic.high_merlon.is_some();
                if !battlements.fit(self.length(), highest, crest) {
                    return Err(FrontError::Battlements);
                }
                battlements.sill
            }
        };
        let stones = &self.spec.relief.stones;
        let set = |row: &StoneRow| {
            row.fits(self.length(), (self.spec.cornice, top))
                && !self.crosses_an_opening(row.span(), (row.foot, row.foot + row.height))
        };
        if stones.len() > MOST_STONES.0 || !stones.iter().all(set) {
            return Err(FrontError::Stones);
        }
        if let Sides::Like(rows) = &self.spec.relief.sides {
            // On the sides there is no portico: a row may be on the ground floor.
            let one_over_the_other = rows.windows(2).all(|pair| pair[1].sill >= pair[0].lintel);
            let stand = rows.iter().all(|row| row.fits((0.3, top.min(60.0))));
            if rows.len() > MOST_SIDE_ROWS || !stand || !one_over_the_other {
                return Err(FrontError::Sides);
            }
        }
        let gothic = &self.spec.relief.gothic;
        gothic.fits(self, self.top_of_the_wall(), highest)
    }

    /// Checks what stands out of the front against its arches and windows.
    fn relief_fits(&self) -> Result<(), FrontError> {
        let (relief, rows) = (&self.spec.relief, &self.spec.rows);
        let hangs = |row: &WindowRow| (0.0..=DEEPEST_RECESS).contains(&row.recess);
        if !rows.iter().all(hangs) {
            return Err(FrontError::Recess);
        }
        let narrower = self.spec.corners.0.min(self.spec.corners.1);
        let column_fits = |column: CornerColumn| {
            (0.2..=narrower).contains(&column.diameter)
                && column.foot >= 0.0
                && column.head >= column.foot + 1.0
                && column.head <= self.spec.cornice
        };
        let course_fits = |course: f32| (COURSE.0..=COURSE.1).contains(&course);
        if !relief.column.is_none_or(column_fits) || !relief.rustic.is_none_or(course_fits) {
            return Err(FrontError::Corners);
        }
        if !relief.niche.is_none_or(|niche| self.niche_fits(&niche)) {
            return Err(FrontError::Niche);
        }
        let inside = |at: f32| (0.1..=self.length() - 0.1).contains(&at);
        let pipe_fits = |pipe: &Downpipe| {
            let on_the_niche = relief
                .niche
                .is_some_and(|niche| (pipe.at - niche.axis).abs() < niche.width * 0.5 + 0.1);
            // Below the cornice a pipe goes down a pier, not across an arch.
            let on_a_pier = |foot: f32| {
                inside(foot) && self.axes().all(|axis| (foot - axis).abs() > self.radius())
            };
            inside(pipe.at)
                && !on_the_niche
                && !self.crosses_an_opening((pipe.at - 0.1, pipe.at + 0.1), (f32::MIN, f32::MAX))
                && pipe.foot.is_none_or(on_a_pier)
        };
        if relief.downpipes.len() > MOST_PIPES || !relief.downpipes.iter().all(pipe_fits) {
            return Err(FrontError::Pipes);
        }
        self.back_fits()
    }

    /// Whether a stretch of the wall above the portico runs into a window.
    fn crosses_a_window(&self, along: (f32, f32), up: (f32, f32)) -> bool {
        self.spec.rows.iter().any(|row| {
            up.0 < row.lintel
                && row.sill < up.1
                && self.axes().any(|axis| {
                    along.0 < axis + row.width * 0.5 && axis - row.width * 0.5 < along.1
                })
        })
    }

    /// Whether a stretch of the wall above the portico runs into a window
    /// or into a polifora.
    fn crosses_an_opening(&self, along: (f32, f32), up: (f32, f32)) -> bool {
        self.crosses_a_window(along, up)
            || self.spec.polifore.iter().any(|window| {
                let (from, to) = window.span();
                up.0 < window.top() && window.sill < up.1 && along.0 < to && from < along.1
            })
    }

    fn niche_fits(&self, niche: &Niche) -> bool {
        let half = niche.width * 0.5;
        let sides = (niche.axis - half, niche.axis + half);
        (0.3..=4.0).contains(&niche.width)
            && sides.0 >= 0.1
            && sides.1 <= self.length() - 0.1
            && niche.sill >= self.spec.cornice
            && niche.head >= niche.sill + half + 0.2
            && niche.head.is_finite()
            && niche
                .canopy
                .is_none_or(|top| top > niche.head && top <= niche.head + 4.0)
            && !self.crosses_an_opening(
                (sides.0 - 0.1, sides.1 + 0.1),
                (niche.sill, niche.canopy.unwrap_or(niche.head)),
            )
    }

    /// Checks the openings of the wall at the back: each inside the wall
    /// and under the arches, doors on the floor, none across another.
    fn back_fits(&self) -> Result<(), FrontError> {
        let back = &self.spec.relief.back;
        let fits = |opening: &BackOpening| {
            let half = opening.width * 0.5;
            let stands = match opening.kind {
                Opening::Window => opening.sill >= 0.0,
                Opening::Door => opening.sill == 0.0,
                Opening::Portal => opening.sill == 0.0 && opening.head >= half + 0.3,
            };
            stands
                && opening.width >= 0.3
                && opening.axis - half >= 0.2
                && opening.axis + half <= self.length() - 0.2
                && opening.head >= opening.sill + 0.3
                && opening.head <= self.crown()
        };
        let apart = |(index, one): (usize, &BackOpening)| {
            back.iter().skip(index + 1).all(|other| {
                (one.axis - other.axis).abs() >= f32::midpoint(one.width, other.width) + 0.1
                    || one.head <= other.sill
                    || other.head <= one.sill
            })
        };
        if back.len() > MOST_OPENINGS
            || !back.iter().all(fits)
            || !back.iter().enumerate().all(apart)
        {
            return Err(FrontError::Back);
        }
        Ok(())
    }

    /// Where the front starts: its left end for who looks at it.
    pub fn from(&self) -> Vec2 {
        self.from
    }

    /// Where the front ends: its right end for who looks at it.
    pub fn to(&self) -> Vec2 {
        self.to
    }

    /// The unit direction along the front, from its left end to its right.
    pub fn along(&self) -> Vec2 {
        (self.to - self.from).normalize_or(Vec2::X)
    }

    /// Where the front looks (a unit vector).
    pub fn towards(&self) -> Vec2 {
        self.spec.towards
    }

    /// How long the front is.
    pub fn length(&self) -> f32 {
        self.from.distance(self.to)
    }

    /// How many arches.
    pub fn bays(&self) -> u8 {
        self.spec.bays
    }

    /// The distance from the middle of an arch to the middle of the next.
    pub fn spacing(&self) -> f32 {
        self.spacing
    }

    /// Half the span of the arches: the radius of round ones.
    pub fn radius(&self) -> f32 {
        (self.spacing - self.spec.pier) * 0.5
    }

    /// The shape of the arches.
    pub fn arch(&self) -> ArchShape {
        self.spec.arch
    }

    /// How wide the band around every arch is, when it has one.
    pub fn archivolt(&self) -> Option<f32> {
        self.spec.relief.archivolt
    }

    /// The middle of every arch, as a distance along the front from its left end.
    pub fn axes(&self) -> impl Iterator<Item = f32> + '_ {
        let first = self.spec.corners.0 + self.radius();
        (0..self.spec.bays).map(move |bay| first + f32::from(bay) * self.spacing)
    }

    /// How high the floor of the portico is above the ground.
    pub fn floor(&self) -> f32 {
        self.spec.floor
    }

    /// How many steps climb to the floor (none, when it is at the ground).
    pub fn steps(&self) -> u8 {
        if self.spec.floor > 0.05 {
            self.spec.steps.max(1)
        } else {
            0
        }
    }

    /// Where the arches spring, above the floor.
    pub fn springing(&self) -> f32 {
        self.spec.springing
    }

    /// Where the steps up to the floor are.
    pub fn stair(&self) -> Stair {
        self.spec.stair
    }

    /// The top of the arches, above the floor.
    pub fn crown(&self) -> f32 {
        self.spec.springing + self.spec.arch.rise(self.radius())
    }

    /// How wide a pier between two arches is.
    pub fn pier(&self) -> f32 {
        self.spec.pier
    }

    /// How wide the pier at the left end is, and the one at the right end.
    pub fn corners(&self) -> (f32, f32) {
        self.spec.corners
    }

    /// How the piers are dressed.
    pub fn order(&self) -> Order {
        self.spec.order
    }

    /// How thick the piers are, from the face inwards.
    pub fn thick(&self) -> f32 {
        self.spec.thick
    }

    /// How deep the portico is, from the face to the wall at the back.
    pub fn depth(&self) -> f32 {
        self.spec.depth
    }

    /// The top of the cornice above the arches, above the floor.
    pub fn cornice(&self) -> f32 {
        self.spec.cornice
    }

    /// The rows of windows above the arches, from the lowest.
    pub fn rows(&self) -> &[WindowRow] {
        &self.spec.rows
    }

    /// The stone course under the top row of windows.
    pub fn course(&self) -> Option<(f32, f32)> {
        self.spec.course
    }

    /// The colour of the dressed stone.
    pub fn stone(&self) -> Colour {
        self.spec.stone
    }

    /// The colour of the blinds.
    pub fn blinds(&self) -> Colour {
        self.spec.blinds
    }

    /// The windows of several lights.
    pub fn polifore(&self) -> &[Polifora] {
        &self.spec.polifore
    }

    /// The rows of windows of the walls that are not the front, when those
    /// walls are made like it (the same wall, the same crown going round).
    pub fn sides(&self) -> Option<&[SideRow]> {
        match &self.spec.relief.sides {
            Sides::Unmeasured => None,
            Sides::Like(rows) => Some(rows),
        }
    }

    /// What ends the front at the top.
    pub fn crowning(&self) -> Crown {
        self.spec.relief.crown
    }

    /// The cornice under the roof, when it was measured.
    pub fn eaves(&self) -> Option<Eaves> {
        match self.spec.relief.crown {
            Crown::Cornice(eaves) => Some(eaves),
            Crown::Unmeasured | Crown::Battlements(_) => None,
        }
    }

    /// The parapet with merlons, when the front ends in one.
    pub fn battlements(&self) -> Option<Battlements> {
        match self.spec.relief.crown {
            Crown::Battlements(battlements) => Some(battlements),
            Crown::Unmeasured | Crown::Cornice(_) => None,
        }
    }

    /// The rows of stones standing out of the wall above the portico.
    pub fn stones(&self) -> &[StoneRow] {
        &self.spec.relief.stones
    }

    /// How the portico is covered.
    pub fn ceiling(&self) -> Ceiling {
        self.spec.relief.ceiling
    }

    /// How high a course of the rusticated piers at the two ends is.
    pub fn rustic(&self) -> Option<f32> {
        self.spec.relief.rustic
    }

    /// The column against each pier at the two ends.
    pub fn column(&self) -> Option<CornerColumn> {
        self.spec.relief.column
    }

    /// The niche in the wall above the portico.
    pub fn niche(&self) -> Option<Niche> {
        self.spec.relief.niche
    }

    /// The downpipes.
    pub fn downpipes(&self) -> &[Downpipe] {
        &self.spec.relief.downpipes
    }

    /// The openings of the wall at the back of the portico.
    pub fn back(&self) -> &[BackOpening] {
        &self.spec.relief.back
    }

    /// Whether the building turns a square corner at the left end of the
    /// front and at the right one: there what runs along the front can
    /// turn the corner with it.
    pub fn square_ends(&self) -> (bool, bool) {
        self.square
    }
}

/// Whether the wall of `outline` turns back at a right angle at `corner`,
/// an end of a front that looks `towards` and runs `inwards` from there.
fn turns_square(outline: &Polygon, corner: Vec2, inwards: Vec2, towards: Vec2) -> bool {
    let behind = corner - towards;
    outline.contains(behind + inwards * 0.15) && !outline.contains(behind - inwards * 0.15)
}

/// The longest straight wall of an outline that looks `towards`, from its
/// left end to its right for who looks at it. Stretches the map draws one
/// after the other on the same line are one wall.
fn wall_looking(outline: &Polygon, towards: Vec2) -> Option<(Vec2, Vec2)> {
    // Along the wall, with `towards` on the right.
    let along = Vec2::new(-towards.y, towards.x);
    let looking: Vec<(Vec2, Vec2)> = outline
        .edges()
        .filter(|&(a, b)| {
            let Some(side) = (b - a).try_normalize() else {
                return false;
            };
            let middle = a.midpoint(b);
            let mut out = Vec2::new(side.y, -side.x);
            if outline.contains(middle + out * 0.2) {
                out = -out;
            }
            out.dot(towards) > FACING
        })
        .collect();
    let longest = looking
        .iter()
        .copied()
        .max_by(|p, q| p.0.distance(p.1).total_cmp(&q.0.distance(q.1)))?;
    // From here on, as the wall itself runs: the direction somebody wrote is
    // a whole number of degrees, and half a degree is a hand at the far corner.
    let along = (longest.1 - longest.0).normalize_or(along);
    let along = along * along.dot(Vec2::new(-towards.y, towards.x)).signum();
    let towards = right_of(along);
    let on_the_line = |point: Vec2| (point - longest.0).dot(towards).abs() < STRAIGHT;
    let at = |point: Vec2| (point - longest.0).dot(along);
    let (mut low, mut high) = (
        at(longest.0).min(at(longest.1)),
        at(longest.0).max(at(longest.1)),
    );
    // Grow with the stretches that touch it, until none is left to add.
    for _ in 0..looking.len() {
        for &(a, b) in &looking {
            if !(on_the_line(a) && on_the_line(b)) {
                continue;
            }
            let (start, end) = (at(a).min(at(b)), at(a).max(at(b)));
            if start <= high + 0.1 && end >= low - 0.1 {
                low = low.min(start);
                high = high.max(end);
            }
        }
    }
    Some((longest.0 + along * low, longest.0 + along * high))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_front_lies_on_its_wall_however_roughly_somebody_wrote_where_it_looks() {
        // The wall looks a third of a degree off the south that was written.
        let turned = |x: f32, y: f32| Vec2::new(x, y + 0.006 * x);
        let outline = Polygon::new([
            turned(0.0, 0.0),
            turned(41.7, 0.0),
            turned(41.7, 20.0),
            turned(0.0, 20.0),
        ])
        .expect("a palace");
        let front = ArcadeFront::new(spec(), &outline).expect("its front");
        assert!(front.from().distance(turned(0.0, 0.0)) < 1e-3);
        assert!(front.to().distance(turned(41.7, 0.0)) < 1e-3);
        let across = front.at(20.0, 0.0) - turned(20.0, 0.0);
        assert!(across.length() < 1e-3, "{across}");
        assert!(front.towards().dot(front.along()).abs() < 1e-6);
    }

    fn palace() -> Polygon {
        // A front of 4 + 37.7 m drawn in two stretches, like Palazzo Garampi's.
        Polygon::new([
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(41.7, 0.0),
            Vec2::new(41.7, 20.0),
            Vec2::new(0.0, 20.0),
        ])
        .expect("a rectangle is a polygon")
    }

    fn spec() -> ArcadeFrontSpec {
        ArcadeFrontSpec {
            towards: Vec2::new(0.0, -1.0),
            bays: 7,
            floor: 0.78,
            steps: 4,
            stair: Stair::Between,
            arch: ArchShape::Round,
            springing: 5.56,
            pier: 1.77,
            corners: (1.97, 1.97),
            order: Order::Pilasters,
            thick: 1.4,
            depth: 6.0,
            cornice: 8.58,
            polifore: Vec::new(),
            rows: vec![
                WindowRow {
                    sill: 9.79,
                    lintel: 12.89,
                    width: 1.46,
                    hooded: true,
                    recess: 0.2,
                },
                WindowRow {
                    sill: 16.68,
                    lintel: 17.94,
                    width: 1.27,
                    hooded: false,
                    recess: 0.1,
                },
            ],
            course: Some((16.38, 16.68)),
            stone: Colour::WHITE,
            blinds: Colour::WHITE,
            relief: Relief::default(),
        }
    }

    /// What was measured on Palazzo Garampi besides arches and windows.
    fn relief() -> Relief {
        let door = |axis: f32| BackOpening {
            kind: Opening::Door,
            axis,
            sill: 0.0,
            head: 3.95,
            width: 2.6,
        };
        Relief {
            sides: Sides::default(),
            walls: Vec::new(),
            gothic: Gothic::default(),
            crown: Crown::Cornice(Eaves {
                foot: 18.28,
                reach: 0.53,
            }),
            archivolt: None,
            stones: Vec::new(),
            ceiling: Ceiling::Vaults { tied: true },
            rustic: Some(0.31),
            column: Some(CornerColumn {
                diameter: 0.87,
                foot: 1.5,
                head: 7.2,
            }),
            niche: Some(Niche {
                axis: 39.93,
                sill: 10.6,
                head: 12.6,
                width: 1.05,
                canopy: Some(14.1),
            }),
            downpipes: vec![
                Downpipe {
                    at: 12.18,
                    foot: Some(12.9),
                },
                Downpipe {
                    at: 23.5,
                    foot: None,
                },
            ],
            back: vec![
                BackOpening {
                    kind: Opening::Portal,
                    axis: 4.9,
                    sill: 0.0,
                    head: 4.95,
                    width: 2.1,
                },
                BackOpening {
                    kind: Opening::Window,
                    axis: 10.1,
                    sill: 1.05,
                    head: 3.2,
                    width: 1.05,
                },
                BackOpening {
                    kind: Opening::Window,
                    axis: 10.1,
                    sill: 5.5,
                    head: 6.95,
                    width: 1.05,
                },
                door(15.2),
                door(20.85),
            ],
            ..Relief::default()
        }
    }

    fn detailed() -> ArcadeFrontSpec {
        ArcadeFrontSpec {
            relief: relief(),
            ..spec()
        }
    }

    #[test]
    fn a_front_takes_the_whole_wall_that_looks_its_way_and_shares_it_among_its_arches() {
        let front = ArcadeFront::new(spec(), &palace()).expect("the measures of Palazzo Garampi");
        assert!((front.length() - 41.7).abs() < 1e-3, "{}", front.length());
        // Looking at it from the south, its left end is the western one.
        assert!(front.from().distance(Vec2::ZERO) < 1e-3, "{}", front.from());
        assert!(
            (front.spacing() - 5.647).abs() < 0.01,
            "{}",
            front.spacing()
        );
        assert!((front.radius() - 1.94).abs() < 0.01);
        assert!((front.crown() - 7.5).abs() < 0.01);
        let axes: Vec<f32> = front.axes().collect();
        assert_eq!(axes.len(), 7);
        assert!(
            (axes[0] - 3.91).abs() < 0.01 && (axes[6] - 37.79).abs() < 0.01,
            "{axes:?}"
        );
    }

    #[test]
    fn measures_that_do_not_fit_together_are_not_a_front() {
        let refused = |change: &dyn Fn(&mut ArcadeFrontSpec)| {
            let mut spec = spec();
            change(&mut spec);
            ArcadeFront::new(spec, &palace()).err()
        };
        assert_eq!(refused(&|s| s.bays = 0), Some(FrontError::Bays));
        assert_eq!(refused(&|s| s.pier = f32::NAN), Some(FrontError::Measure));
        assert_eq!(refused(&|s| s.floor = 9.0), Some(FrontError::Floor));
        assert_eq!(refused(&|s| s.depth = 1.0), Some(FrontError::Depth));
        assert_eq!(
            refused(&|s| s.towards = Vec2::new(0.7, 0.7)),
            Some(FrontError::NoWall)
        );
        assert_eq!(refused(&|s| s.bays = 30), Some(FrontError::NoRoom));
        assert_eq!(refused(&|s| s.cornice = 7.0), Some(FrontError::Arches));
        assert_eq!(refused(&|s| s.rows[0].sill = 5.0), Some(FrontError::Rows));
        assert_eq!(refused(&|s| s.rows[1].sill = 12.0), Some(FrontError::Rows));
    }

    #[test]
    fn what_was_measured_on_palazzo_garampi_fits_its_front() {
        let front = ArcadeFront::new(detailed(), &palace()).expect("the palace as it stands");
        assert_eq!(front.ceiling(), Ceiling::Vaults { tied: true });
        assert_eq!(front.downpipes().len(), 2);
        assert_eq!(front.back().len(), 5);
        assert!(front.niche().is_some() && front.column().is_some() && front.eaves().is_some());
        // The rectangle turns a square corner at both ends of its front.
        assert_eq!(front.square_ends(), (true, true));
    }

    #[test]
    fn a_front_that_meets_a_slanting_wall_does_not_turn_the_corner() {
        // The right side leans outwards: 45 degrees instead of 90.
        let outline = [(0.0, 0.0), (41.7, 0.0), (61.7, 20.0), (0.0, 20.0)];
        let outline = Polygon::new(outline.map(|(x, y)| Vec2::new(x, y))).expect("a trapeze");
        let front = ArcadeFront::new(spec(), &outline).expect("the same front");
        assert_eq!(front.square_ends(), (true, false));
    }

    #[test]
    fn relief_that_does_not_fit_the_front_is_refused() {
        let refused = |change: &dyn Fn(&mut ArcadeFrontSpec)| {
            let mut spec = detailed();
            change(&mut spec);
            ArcadeFront::new(spec, &palace()).err()
        };
        assert_eq!(refused(&|_| {}), None);
        // Blinds hang behind the face, and not by much.
        assert_eq!(
            refused(&|s| s.rows[0].recess = -0.1),
            Some(FrontError::Recess)
        );
        assert_eq!(
            refused(&|s| s.rows[1].recess = 2.0),
            Some(FrontError::Recess)
        );
        assert_eq!(
            refused(&|s| s.rows[1].recess = f32::NAN),
            Some(FrontError::Recess)
        );
        // The cornice at the eaves starts above the last window.
        let eaves = |foot, reach| Crown::Cornice(Eaves { foot, reach });
        assert_eq!(
            refused(&|s| s.relief.crown = eaves(17.0, 0.5)),
            Some(FrontError::Eaves)
        );
        assert_eq!(
            refused(&|s| s.relief.crown = eaves(18.3, 3.0)),
            Some(FrontError::Eaves)
        );
        // A column thicker than its pier, or taller than the arcade; courses a brick high.
        let column = |diameter, head| {
            Some(CornerColumn {
                diameter,
                foot: 1.5,
                head,
            })
        };
        assert_eq!(
            refused(&|s| s.relief.column = column(2.5, 7.2)),
            Some(FrontError::Corners)
        );
        assert_eq!(
            refused(&|s| s.relief.column = column(0.87, 9.0)),
            Some(FrontError::Corners)
        );
        assert_eq!(
            refused(&|s| s.relief.rustic = Some(0.05)),
            Some(FrontError::Corners)
        );
    }

    #[test]
    fn niche_pipes_and_doors_keep_clear_of_what_is_already_there() {
        let refused = |change: &dyn Fn(&mut Relief)| {
            let mut spec = detailed();
            change(&mut spec.relief);
            ArcadeFront::new(spec, &palace()).err()
        };
        let niche = |change: &dyn Fn(&mut Niche)| {
            refused(&|relief| {
                if let Some(niche) = relief.niche.as_mut() {
                    change(niche);
                }
            })
        };
        // On the last window, under the cornice, past the corner, too low for its round head.
        assert_eq!(niche(&|n| n.axis = 37.79), Some(FrontError::Niche));
        assert_eq!(niche(&|n| n.sill = 6.0), Some(FrontError::Niche));
        assert_eq!(niche(&|n| n.axis = 41.5), Some(FrontError::Niche));
        assert_eq!(niche(&|n| n.head = 10.9), Some(FrontError::Niche));
        assert_eq!(niche(&|n| n.canopy = Some(12.0)), Some(FrontError::Niche));
        // A pipe outside the front, down the middle of the windows, across the niche.
        let pipe = |at: f32| refused(&|r| r.downpipes.push(Downpipe { at, foot: None }));
        assert_eq!(pipe(50.0), Some(FrontError::Pipes));
        assert_eq!(pipe(20.85), Some(FrontError::Pipes));
        assert_eq!(pipe(39.9), Some(FrontError::Pipes));
        // Below the cornice it goes down a pier: 15.2 is the middle of an arch.
        let astray = refused(&|r| r.downpipes[0].foot = Some(15.2));
        assert_eq!(astray, Some(FrontError::Pipes));
        // A door in the air, one taller than the arches, two in the same place.
        assert_eq!(refused(&|r| r.back[3].sill = 1.0), Some(FrontError::Back));
        assert_eq!(refused(&|r| r.back[3].head = 9.0), Some(FrontError::Back));
        assert_eq!(refused(&|r| r.back[4].axis = 16.0), Some(FrontError::Back));
        assert_eq!(refused(&|r| r.back[0].axis = 0.5), Some(FrontError::Back));
        // A window over a window is fine (the second bay has two), until they touch.
        assert_eq!(refused(&|r| r.back[2].sill = 3.0), Some(FrontError::Back));
    }

    /// The Arengo: a front of 39 m on the map, drawn in two stretches.
    fn hall() -> Polygon {
        let outline = [
            (0.0, 0.0),
            (29.1, 0.0),
            (39.0, 0.0),
            (39.0, 16.9),
            (0.0, 16.9),
        ];
        Polygon::new(outline.map(|(x, y)| Vec2::new(x, y))).expect("a rectangle is a polygon")
    }

    /// What was measured on the Arengo, with the 1.3 m the map lacks taken
    /// off its two ends in equal parts.
    fn arengo() -> ArcadeFrontSpec {
        let polifora = |axis: f32, lights: u8| Polifora {
            axis,
            lights,
            pitch: 1.15,
            sill: 10.51,
            springing: 11.87,
            head: 12.37,
            blind: Some(0.1),
        };
        ArcadeFrontSpec {
            towards: Vec2::new(0.0, -1.0),
            bays: 6,
            floor: 1.0,
            steps: 4,
            stair: Stair::Along { tread: 0.4 },
            arch: ArchShape::Pointed { rise: 2.6 },
            springing: 3.55,
            pier: 1.49,
            corners: (2.55, 2.9),
            order: Order::Responds(Respond {
                diameter: 0.55,
                plinth: 0.39,
                capital: 0.18,
            }),
            thick: 1.0,
            depth: 8.0,
            cornice: 10.37,
            rows: Vec::new(),
            polifore: vec![
                polifora(6.35, 5),
                polifora(14.63, 6),
                polifora(24.4, 6),
                polifora(32.64, 5),
            ],
            course: Some((10.37, 10.51)),
            stone: Colour::WHITE,
            blinds: Colour::WHITE,
            relief: Relief {
                sides: Sides::default(),
                crown: Crown::Battlements(Battlements {
                    merlons: 17,
                    sill: 20.9,
                    top: 22.42,
                    width: 1.43,
                    shape: Merlon::Swallowtail { notch: 0.45 },
                    thick: 0.45,
                    dentils: Some((20.05, 20.34)),
                }),
                archivolt: Some(0.45),
                stones: vec![StoneRow {
                    foot: 17.53,
                    count: 13,
                    width: 0.46,
                    height: 0.33,
                    reach: 0.04,
                    first: 2.8,
                    pitch: 2.79,
                }],
                ..Relief::default()
            },
        }
    }

    #[test]
    fn the_arengo_has_six_pointed_arches_between_two_ends_of_different_width() {
        let front = ArcadeFront::new(arengo(), &hall()).expect("the Arengo as it stands");
        assert!((front.length() - 39.0).abs() < 1e-3);
        // The arches keep the spacing they were measured with.
        assert!(
            (front.spacing() - 5.84).abs() < 0.005,
            "{}",
            front.spacing()
        );
        assert!((front.radius() - 2.175).abs() < 0.005);
        // Pointed: they rise 2.60 m from the springing, not half their span.
        assert!((front.crown() - 6.15).abs() < 1e-4, "{}", front.crown());
        let axes: Vec<f32> = front.axes().collect();
        assert_eq!(axes.len(), 6);
        // The first starts where the left end stops, the last stops where the right one starts.
        assert!((axes[0] - 2.175 - 2.55).abs() < 0.005, "{axes:?}");
        assert!((39.0 - axes[5] - 2.175 - 2.9).abs() < 0.005, "{axes:?}");
        assert_eq!(front.corners(), (2.55, 2.9));
        assert_eq!(front.polifore().len(), 4);
        assert_eq!(front.battlements().map(|merlons| merlons.merlons), Some(17));
        assert!(front.eaves().is_none());
        assert_eq!(front.stair(), Stair::Along { tread: 0.4 });
    }

    #[test]
    fn arches_piers_and_steps_that_could_not_be_built_are_refused() {
        let refused = |change: &dyn Fn(&mut ArcadeFrontSpec)| {
            let mut spec = arengo();
            change(&mut spec);
            ArcadeFront::new(spec, &hall()).err()
        };
        assert_eq!(refused(&|_| {}), None);
        // The other walls, when they are like the front: rows of windows
        // one above the other, under the parapet of the merlons.
        let side = |sill: f32, lintel: f32| SideRow {
            sill,
            lintel,
            width: 1.2,
            pitch: 4.0,
            round: true,
        };
        let sides = |rows: Vec<SideRow>| refused(&|s| s.relief.sides = Sides::Like(rows.clone()));
        assert_eq!(sides(vec![side(2.0, 4.5), side(10.5, 12.4)]), None);
        assert_eq!(
            sides(vec![side(10.5, 12.4), side(11.0, 13.0)]),
            Some(FrontError::Sides)
        );
        assert_eq!(sides(vec![side(19.5, 21.5)]), Some(FrontError::Sides));
        let mut like = arengo();
        like.relief.sides = Sides::Like(vec![side(10.5, 12.4)]);
        let like = ArcadeFront::new(like, &hall()).expect("a front");
        assert_eq!(like.sides().map(<[SideRow]>::len), Some(1));
        let pointed = |rise| ArchShape::Pointed { rise };
        assert_eq!(
            refused(&|s| s.arch = pointed(1.5)),
            Some(FrontError::Pointed)
        );
        assert_eq!(
            refused(&|s| s.arch = pointed(6.8)),
            Some(FrontError::Pointed)
        );
        // The band around the arch counts: it must stay under the cornice too.
        assert_eq!(refused(&|s| s.cornice = 6.5), Some(FrontError::Arches));
        assert_eq!(
            refused(&|s| s.relief.archivolt = Some(4.2)),
            Some(FrontError::Arches)
        );
        // The vaults that are modelled are those of round arches.
        assert_eq!(
            refused(&|s| s.relief.ceiling = Ceiling::Vaults { tied: false }),
            Some(FrontError::Vaults)
        );
        let respond = |diameter, plinth, capital| {
            Order::Responds(Respond {
                diameter,
                plinth,
                capital,
            })
        };
        // A half column thicker than its pier, a plinth up to the capital, no capital.
        assert_eq!(
            refused(&|s| s.order = respond(1.3, 0.39, 0.18)),
            Some(FrontError::Order)
        );
        assert_eq!(
            refused(&|s| s.order = respond(0.55, 3.2, 0.18)),
            Some(FrontError::Order)
        );
        assert_eq!(
            refused(&|s| s.order = respond(0.55, 0.39, 0.0)),
            Some(FrontError::Order)
        );
        assert_eq!(
            refused(&|s| s.stair = Stair::Along { tread: 0.05 }),
            Some(FrontError::Steps)
        );
        // The same arches as round ones are lower, and fit as well.
        assert_eq!(refused(&|s| s.arch = ArchShape::Round), None);
    }

    #[test]
    fn polifore_keep_inside_the_wall_and_clear_of_one_another() {
        let refused = |change: &dyn Fn(&mut ArcadeFrontSpec)| {
            let mut spec = arengo();
            change(&mut spec);
            ArcadeFront::new(spec, &hall()).err()
        };
        let polifore = Some(FrontError::Polifore);
        // Past the end of the front, into the next one, down among the arches.
        assert_eq!(refused(&|s| s.polifore[0].axis = 2.0), polifore);
        assert_eq!(refused(&|s| s.polifore[1].axis = 11.0), polifore);
        assert_eq!(refused(&|s| s.polifore[2].sill = 9.0), polifore);
        // Measures that make no window.
        assert_eq!(refused(&|s| s.polifore[3].lights = 1), polifore);
        // A row of windows across them.
        let row = WindowRow {
            sill: 11.0,
            lintel: 12.0,
            width: 1.2,
            hooded: false,
            recess: 0.1,
        };
        assert_eq!(refused(&|s| s.rows.push(row)), polifore);
        // Pipes and niches keep clear of them as of any window.
        let pipe = Downpipe {
            at: 14.0,
            foot: None,
        };
        assert_eq!(
            refused(&|s| s.relief.downpipes.push(pipe)),
            Some(FrontError::Pipes)
        );
        let niche = Niche {
            axis: 20.0,
            sill: 11.0,
            head: 13.0,
            width: 1.0,
            canopy: None,
        };
        assert_eq!(refused(&|s| s.relief.niche = Some(niche)), None);
        assert_eq!(
            refused(&|s| s.relief.niche = Some(Niche {
                axis: 24.0,
                ..niche
            })),
            Some(FrontError::Niche)
        );
    }

    #[test]
    fn merlons_and_stones_stay_above_the_windows_and_under_the_top() {
        let refused = |change: &dyn Fn(&mut Relief)| {
            let mut spec = arengo();
            change(&mut spec.relief);
            ArcadeFront::new(spec, &hall()).err()
        };
        let merlons = |change: &dyn Fn(&mut Battlements)| {
            refused(&|relief| {
                if let Crown::Battlements(battlements) = &mut relief.crown {
                    change(battlements);
                }
            })
        };
        // The blind arches of the six lights rise to 15.32 m: no parapet below that.
        assert_eq!(merlons(&|m| m.sill = 15.0), Some(FrontError::Battlements));
        assert_eq!(merlons(&|m| m.merlons = 40), Some(FrontError::Battlements));
        assert_eq!(
            merlons(&|m| m.dentils = Some((15.0, 15.2))),
            Some(FrontError::Battlements)
        );
        // A cornice in their place is checked against the same windows.
        let low = Crown::Cornice(Eaves {
            foot: 15.0,
            reach: 0.5,
        });
        assert_eq!(refused(&|r| r.crown = low), Some(FrontError::Eaves));
        // Stones across a polifora, over the parapet, past the end of the front.
        let stones = Some(FrontError::Stones);
        assert_eq!(refused(&|r| r.stones[0].foot = 12.0), stones);
        assert_eq!(refused(&|r| r.stones[0].foot = 20.8), stones);
        assert_eq!(refused(&|r| r.stones[0].count = 14), stones);
        // Under no measured top they may be anywhere above the cornice.
        assert_eq!(
            refused(&|r| {
                r.crown = Crown::Unmeasured;
                r.stones[0].foot = 30.0;
            }),
            None
        );
    }
}
