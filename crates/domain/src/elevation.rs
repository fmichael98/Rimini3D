//! The measured elevation of a building that stands on no arcade: a railway
//! station, a school, a palace with a plain front. Somebody measured its
//! openings one by one along its main front (and along the opposite one),
//! the pilasters between them, the plinth, the entablature under the eaves
//! and the parapet above them: here they are checked against the walls they
//! belong to.
//!
//! Distances run **along the main front from its left end, for who looks at
//! it**; the opposite front uses the same distances (so that a door through
//! the building has one number). Heights are above the foot of the walls.

use glam::Vec2;

use crate::city::Colour;
use crate::shape::Polygon;

/// The most openings on one face.
pub const MOST_BAYS: usize = 240;
/// The most pilasters along a front.
pub const MOST_PILASTERS: usize = 120;
/// How wide an opening may be, in metres.
pub const BAY_WIDTHS: (f32, f32) = (0.4, 12.0);
/// How high a plinth may be.
pub const HIGHEST_PLINTH: f32 = 2.5;
/// How high an entablature may be.
pub const ENTABLATURE: (f32, f32) = (0.15, 3.5);
/// How high the wall between the cornice and the roof may be.
pub const HIGHEST_ATTIC: f32 = 4.0;
/// How high a parapet may be, and the least distance between its piers.
pub const PARAPET: (f32, f32) = (0.2, 3.5);
/// How wide a pilaster may be.
pub const PILASTER: (f32, f32) = (0.2, 3.0);
/// Wall left between an opening and the end of its wall, or the next opening.
pub const BETWEEN: f32 = 0.1;
/// How close to looking the same way a wall must be to belong to a front.
const FACING: f32 = 0.94;

/// What an opening is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BayKind {
    /// A glazed window that ends in a half circle, in a moulded band.
    Arch,
    /// A doorway that ends in a half circle: glazed doors under a fanlight.
    Portal,
    /// A door in a stone frame, under a hood.
    Door,
    /// A window in a stone frame.
    Window,
}

impl BayKind {
    /// Whether the opening ends in a half circle.
    pub fn is_round(self) -> bool {
        matches!(self, Self::Arch | Self::Portal)
    }
}

/// One opening of a front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bay {
    /// What it is.
    pub kind: BayKind,
    /// Its middle, as a distance along the front.
    pub axis: f32,
    /// Where it starts.
    pub sill: f32,
    /// Where it ends (the crown of the arch, if it is round).
    pub head: f32,
    /// How wide it is.
    pub width: f32,
}

impl Bay {
    /// From where to where along the front.
    pub fn span(&self) -> (f32, f32) {
        (self.axis - self.width * 0.5, self.axis + self.width * 0.5)
    }

    /// Where the half circle of a round opening springs (its head, if it is square).
    pub fn springing(&self) -> f32 {
        if self.kind.is_round() {
            self.head - self.width * 0.5
        } else {
            self.head
        }
    }

    fn is_an_opening(&self) -> bool {
        let numbers = [self.axis, self.sill, self.head, self.width];
        numbers.iter().all(|number| number.is_finite())
            && (BAY_WIDTHS.0..=BAY_WIDTHS.1).contains(&self.width)
            && self.sill >= 0.0
            && self.head - self.sill >= 0.3
            && (!self.kind.is_round() || self.springing() > self.sill)
    }

    fn runs_into(&self, other: &Self) -> bool {
        let (a, b) = (self.span(), other.span());
        a.0 < b.1 + BETWEEN
            && b.0 < a.1 + BETWEEN
            && self.sill < other.head + BETWEEN
            && other.sill < self.head + BETWEEN
    }
}

/// A banded pilaster on the fronts, from the plinth to the entablature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pilaster {
    /// Its middle, as a distance along the front.
    pub axis: f32,
    /// How wide it is.
    pub width: f32,
}

/// The low wall above the eaves, with a pier every so often.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parapet {
    /// How high it rises above the eaves.
    pub height: f32,
    /// The distance from a pier to the next.
    pub pitch: f32,
}

/// The clock that crowns the main front, in its little house of stone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    /// Its middle, as a distance along the front.
    pub axis: f32,
    /// How wide its housing is.
    pub width: f32,
    /// How high the housing rises above the cornice.
    pub height: f32,
    /// How wide the dial is.
    pub dial: f32,
}

/// Which way a wall of the building looks, as far as its elevation goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// The main front.
    Front,
    /// The opposite one.
    Back,
    /// Any other wall: nobody measured its openings.
    Flank,
}

/// What somebody measured of an elevation.
#[derive(Debug, Clone, PartialEq)]
pub struct ElevationSpec {
    /// The point distances along the front are measured from.
    pub origin: Vec2,
    /// Where the main front looks.
    pub towards: Vec2,
    /// The openings of the main front.
    pub front: Vec<Bay>,
    /// The openings of the opposite front, at the same distances.
    pub back: Vec<Bay>,
    /// The pilasters of the two fronts.
    pub pilasters: Vec<Pilaster>,
    /// How wide the banded pilaster at every corner is, where there is one.
    pub quoins: Option<f32>,
    /// How high the plinth is.
    pub plinth: f32,
    /// How high the entablature is, cornice included.
    pub entablature: f32,
    /// How much wall there is between the top of the cornice and the roof:
    /// nothing, where the roof begins at the cornice.
    pub attic: f32,
    /// The parapet above the roof, where there is one.
    pub parapet: Option<Parapet>,
    /// The clock on the main front, where there is one.
    pub clock: Option<Clock>,
    /// The dressed stone of pilasters, frames and cornices.
    pub stone: Colour,
    /// The stone of the plinth.
    pub base: Colour,
}

/// Why what was measured is not the elevation of its building.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ElevationError {
    /// A measure is not a number, or the front looks nowhere.
    #[error("a measure of the elevation is not a number")]
    NotANumber,
    /// The building has no wall looking where the front looks.
    #[error("no wall of the building looks where the front does")]
    NoWall,
    /// Plinth and entablature leave no wall between them.
    #[error("plinth and entablature do not fit the height of the wall")]
    Storey,
    /// An opening is no opening, or does not fit its wall.
    #[error("an opening does not fit its wall")]
    Bay,
    /// Two openings run into each other.
    #[error("two openings run into each other")]
    Crowded,
    /// A pilaster is outside the front, or across an opening.
    #[error("a pilaster does not fit the front")]
    Pilaster,
    /// The parapet is too low, too high, or its piers too close.
    #[error("the parapet does not fit")]
    Parapet,
    /// The clock is outside the front, or its dial larger than its housing.
    #[error("the clock does not fit the front")]
    Clock,
}

/// A checked elevation: every opening lies in a wall of its building.
#[derive(Debug, Clone, PartialEq)]
pub struct Elevation {
    spec: ElevationSpec,
    along: Vec2,
    extent: (f32, f32),
}

impl Elevation {
    /// Checks what was measured against the outline of the building and the
    /// height of its walls (`wall`, from their foot to the eaves).
    pub fn new(
        mut spec: ElevationSpec,
        outline: &Polygon,
        wall: f32,
    ) -> Result<Self, ElevationError> {
        let towards = spec
            .towards
            .try_normalize()
            .filter(|_| spec.origin.is_finite() && wall.is_finite())
            .ok_or(ElevationError::NotANumber)?;
        spec.towards = towards;
        // Along the front from left to right, for who looks at it.
        let along = Vec2::new(-towards.y, towards.x);
        let looks = |out: Vec2| out.dot(towards) > FACING;
        if !outward_normals(outline).any(|(_, _, out)| looks(out)) {
            return Err(ElevationError::NoWall);
        }
        let at = |point: Vec2| (point - spec.origin).dot(along);
        let extent = outline
            .points()
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), point| {
                (low.min(at(*point)), high.max(at(*point)))
            });
        let measures = [spec.plinth, spec.entablature, spec.attic];
        if measures.iter().any(|measure| !measure.is_finite()) {
            return Err(ElevationError::NotANumber);
        }
        let top = wall - spec.attic - spec.entablature;
        if !(0.0..=HIGHEST_PLINTH).contains(&spec.plinth)
            || !(0.0..=HIGHEST_ATTIC).contains(&spec.attic)
            || !(ENTABLATURE.0..=ENTABLATURE.1).contains(&spec.entablature)
            || top - spec.plinth < 1.0
        {
            return Err(ElevationError::Storey);
        }
        for bays in [&spec.front, &spec.back] {
            checked(bays, extent, top)?;
        }
        if spec.pilasters.len() > MOST_PILASTERS
            || spec.quoins.is_some_and(|width| !in_range(width, PILASTER))
            || spec.pilasters.iter().any(|pilaster| {
                !in_range(pilaster.width, PILASTER)
                    || !pilaster.axis.is_finite()
                    || pilaster.axis - pilaster.width * 0.5 < extent.0 - 1e-3
                    || pilaster.axis + pilaster.width * 0.5 > extent.1 + 1e-3
                    || spec.front.iter().chain(&spec.back).any(|bay| {
                        let span = bay.span();
                        pilaster.axis + pilaster.width * 0.5 > span.0
                            && pilaster.axis - pilaster.width * 0.5 < span.1
                    })
            })
        {
            return Err(ElevationError::Pilaster);
        }
        if spec.parapet.is_some_and(|parapet| {
            !in_range(parapet.height, (PARAPET.0, PARAPET.1))
                || !in_range(parapet.pitch, (0.8, 1.0e3))
        }) {
            return Err(ElevationError::Parapet);
        }
        if spec.clock.is_some_and(|clock| {
            let numbers = [clock.axis, clock.width, clock.height, clock.dial];
            numbers.iter().any(|number| !number.is_finite())
                || clock.dial < 0.3
                || clock.dial > clock.width.min(clock.height)
                || clock.height > 8.0
                || clock.axis - clock.width * 0.5 < extent.0
                || clock.axis + clock.width * 0.5 > extent.1
        }) {
            return Err(ElevationError::Clock);
        }
        Ok(Self {
            spec,
            along,
            extent,
        })
    }

    /// Where the main front looks (a unit vector).
    pub fn towards(&self) -> Vec2 {
        self.spec.towards
    }

    /// The direction distances grow in: along the main front from left to
    /// right, for who looks at it.
    pub fn along(&self) -> Vec2 {
        self.along
    }

    /// The distance along the front of a point of the plan.
    pub fn abscissa(&self, point: Vec2) -> f32 {
        (point - self.spec.origin).dot(self.along)
    }

    /// From where to where along the front the building reaches.
    pub fn extent(&self) -> (f32, f32) {
        self.extent
    }

    /// Which face a wall is, from the direction it looks in.
    pub fn face(&self, outward: Vec2) -> Face {
        let facing = outward.dot(self.spec.towards);
        if facing > FACING {
            Face::Front
        } else if facing < -FACING {
            Face::Back
        } else {
            Face::Flank
        }
    }

    /// The openings of a face, in no particular order (a flank has none).
    pub fn bays(&self, face: Face) -> &[Bay] {
        match face {
            Face::Front => &self.spec.front,
            Face::Back => &self.spec.back,
            Face::Flank => &[],
        }
    }

    /// The pilasters of the two fronts.
    pub fn pilasters(&self) -> &[Pilaster] {
        &self.spec.pilasters
    }

    /// How wide the banded pilaster at every corner is, where there is one.
    pub fn quoins(&self) -> Option<f32> {
        self.spec.quoins
    }

    /// How high the plinth is.
    pub fn plinth(&self) -> f32 {
        self.spec.plinth
    }

    /// How high the entablature is, cornice included.
    pub fn entablature(&self) -> f32 {
        self.spec.entablature
    }

    /// How much wall there is between the top of the cornice and the roof.
    pub fn attic(&self) -> f32 {
        self.spec.attic
    }

    /// The parapet above the roof.
    pub fn parapet(&self) -> Option<Parapet> {
        self.spec.parapet
    }

    /// The clock on the main front.
    pub fn clock(&self) -> Option<Clock> {
        self.spec.clock
    }

    /// The colour of the dressed stone.
    pub fn stone(&self) -> Colour {
        self.spec.stone
    }

    /// The colour of the plinth.
    pub fn base(&self) -> Colour {
        self.spec.base
    }
}

fn in_range(value: f32, (low, high): (f32, f32)) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

/// The edges of an outline, each with the unit vector that points out of it.
fn outward_normals(outline: &Polygon) -> impl Iterator<Item = (Vec2, Vec2, Vec2)> + '_ {
    // Outlines run counter-clockwise: the outside is on the right.
    outline.edges().filter_map(|(from, to)| {
        let side = (to - from).try_normalize()?;
        Some((from, to, Vec2::new(side.y, -side.x)))
    })
}

/// Checks the openings of one face: each an opening, inside the building
/// and under the entablature, none into another.
fn checked(bays: &[Bay], extent: (f32, f32), top: f32) -> Result<(), ElevationError> {
    if bays.len() > MOST_BAYS {
        return Err(ElevationError::Bay);
    }
    for (index, bay) in bays.iter().enumerate() {
        let span = bay.span();
        if !bay.is_an_opening()
            || span.0 < extent.0 + BETWEEN
            || span.1 > extent.1 - BETWEEN
            || bay.head > top + 1e-3
        {
            return Err(ElevationError::Bay);
        }
        if bays[..index].iter().any(|other| bay.runs_into(other)) {
            return Err(ElevationError::Crowded);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hall 20 m long and 8 m deep whose front looks south.
    fn hall() -> Polygon {
        Polygon::rectangle(Vec2::new(10.0, 4.0), Vec2::X, 10.0, 4.0).expect("a hall")
    }

    fn bay(kind: BayKind, axis: f32, sill: f32, head: f32, width: f32) -> Bay {
        Bay {
            kind,
            axis,
            sill,
            head,
            width,
        }
    }

    fn spec() -> ElevationSpec {
        ElevationSpec {
            origin: Vec2::ZERO,
            towards: Vec2::new(0.0, -2.0),
            front: vec![
                bay(BayKind::Portal, 10.0, 0.0, 6.0, 3.0),
                bay(BayKind::Door, 3.0, 0.0, 3.0, 1.4),
                bay(BayKind::Window, 3.0, 5.0, 6.5, 1.2),
            ],
            back: vec![bay(BayKind::Arch, 10.0, 1.0, 4.0, 2.0)],
            pilasters: vec![Pilaster {
                axis: 6.0,
                width: 0.9,
            }],
            quoins: Some(0.8),
            plinth: 1.0,
            entablature: 1.5,
            attic: 0.0,
            parapet: Some(Parapet {
                height: 1.2,
                pitch: 3.0,
            }),
            clock: Some(Clock {
                axis: 10.0,
                width: 3.0,
                height: 2.5,
                dial: 1.4,
            }),
            stone: Colour([240, 236, 224]),
            base: Colour([120, 80, 70]),
        }
    }

    #[test]
    fn what_was_measured_fits_the_walls_of_its_building() {
        let elevation = Elevation::new(spec(), &hall(), 10.0).expect("fits");
        // Distances grow from the left end, for who stands south and looks north: eastwards.
        assert_eq!(elevation.along(), Vec2::X);
        assert_eq!(elevation.towards(), Vec2::new(0.0, -1.0));
        assert_eq!(elevation.extent(), (0.0, 20.0));
        assert!((elevation.abscissa(Vec2::new(7.5, 3.0)) - 7.5).abs() < 1e-6);
        assert_eq!(elevation.face(Vec2::new(0.0, -1.0)), Face::Front);
        assert_eq!(elevation.face(Vec2::new(0.0, 1.0)), Face::Back);
        assert_eq!(elevation.face(Vec2::X), Face::Flank);
        assert_eq!(elevation.bays(Face::Front).len(), 3);
        assert_eq!(elevation.bays(Face::Back).len(), 1);
        assert_eq!(elevation.bays(Face::Flank).len(), 0);
        // A round opening springs half its width below its crown.
        assert!((elevation.bays(Face::Front)[0].springing() - 4.5).abs() < 1e-6);
        assert!((elevation.bays(Face::Front)[1].springing() - 3.0).abs() < 1e-6);
    }

    fn refused(change: impl FnOnce(&mut ElevationSpec)) -> ElevationError {
        let mut spec = spec();
        change(&mut spec);
        Elevation::new(spec, &hall(), 10.0).expect_err("refused")
    }

    #[test]
    fn an_opening_that_does_not_fit_its_wall_is_refused() {
        use ElevationError as E;
        // Into the entablature, beyond the end of the wall, too narrow, a round head on nothing.
        assert_eq!(refused(|spec| spec.front[0].head = 9.0), E::Bay);
        assert_eq!(refused(|spec| spec.front[1].axis = 0.5), E::Bay);
        assert_eq!(refused(|spec| spec.back[0].axis = 19.5), E::Bay);
        assert_eq!(refused(|spec| spec.front[2].width = 0.1), E::Bay);
        assert_eq!(refused(|spec| spec.back[0].head = 1.9), E::Bay);
        assert_eq!(refused(|spec| spec.front[0].sill = f32::NAN), E::Bay);
        // The window over the door comes down into it.
        assert_eq!(refused(|spec| spec.front[2].sill = 2.95), E::Crowded);
        // Side by side with nothing between them.
        assert_eq!(refused(|spec| spec.front[1].axis = 7.85), E::Crowded);
    }

    #[test]
    fn what_stands_on_the_front_is_refused_where_it_cannot_stand() {
        use ElevationError as E;
        assert_eq!(refused(|spec| spec.pilasters[0].axis = 10.0), E::Pilaster);
        assert_eq!(refused(|spec| spec.pilasters[0].axis = 19.8), E::Pilaster);
        assert_eq!(refused(|spec| spec.quoins = Some(5.0)), E::Pilaster);
        assert_eq!(refused(|spec| spec.plinth = 9.0), E::Storey);
        assert_eq!(refused(|spec| spec.entablature = 0.0), E::Storey);
        assert_eq!(refused(|spec| spec.attic = -1.0), E::Storey);
        // An attic takes its height from the wall under the cornice: the doorway no longer fits.
        assert_eq!(refused(|spec| spec.attic = 3.0), E::Bay);
        assert_eq!(
            refused(|spec| spec.parapet = Some(Parapet {
                height: 9.0,
                pitch: 3.0
            })),
            E::Parapet
        );
        assert_eq!(
            refused(|spec| spec.parapet = Some(Parapet {
                height: 1.0,
                pitch: f32::NAN
            })),
            E::Parapet
        );
        assert_eq!(
            refused(|spec| spec.clock.as_mut().expect("a clock").axis = 19.0),
            E::Clock
        );
        assert_eq!(
            refused(|spec| spec.clock.as_mut().expect("a clock").dial = 4.0),
            E::Clock
        );
        assert_eq!(refused(|spec| spec.towards = Vec2::ZERO), E::NotANumber);
        // No wall of the hall looks north-east.
        assert_eq!(
            refused(|spec| spec.towards = Vec2::new(1.0, 1.0)),
            E::NoWall
        );
    }
}
