//! The city: buildings, streets, squares, water, walls — and the questions
//! the rest of the game asks about them.
//!
//! Map data is patchy: a footprint is always there, a height almost never.
//! Each element is built from a *spec* that says what the source knows;
//! whatever is missing gets a plausible value that depends only on the
//! element's id, so the same building looks the same on every run and on
//! every machine. Once built, an element is complete and valid.

use std::collections::BTreeMap;

use glam::Vec2;

use crate::bank::Bank;
use crate::barrier::BarrierMake;
use crate::basilica::{Basilica, BasilicaError, BasilicaSpec};
use crate::bed::Bed;
use crate::blockwork::{Blockwork, BlockworkSpec};
use crate::bollard::Bollard;
use crate::bridge::{BridgeSurvey, BridgeSurveySpec};
use crate::cable::Cable;
use crate::canopy::{Canopy, CanopyError, CanopySpec};
use crate::castle::Castle;
use crate::church::{Church, ChurchError, ChurchSpec};
use crate::clock_tower::ClockTower;
use crate::colonnade::ArmEnd;
use crate::cover::Cover;
use crate::elevation::{Elevation, ElevationError, ElevationSpec};
use crate::floor::{Against, Floor, Reach, Solid, Under, Walkway};
use crate::fountain::Fountain;
use crate::front::{ArcadeFront, ArcadeFrontSpec, FrontError};
use crate::gate::{self, ArchSurvey, ArchSurveySpec};
use crate::geo::{LatLon, Projection};
use crate::inlay::Inlay;
use crate::light::Light;
use crate::loggia::{Loggia, LoggiaError, LoggiaSpec};
use crate::lot::Lot;
use crate::matter::Matter;
use crate::mural::Mural;
use crate::on_roof::{OnRoof, OnRoofError, OnRoofSpec};
use crate::patina::{Patina, Subject};
use crate::planter::Planter;
use crate::playhouse::{Playhouse, PlayhouseError, PlayhouseSpec};
use crate::quay::Fall;
use crate::railway::{Platform, Track};
use crate::rng::DetRng;
use crate::roof::RoofSurvey;
use crate::seen::{SeenError, SeenWalls, SeenWallsSpec};
use crate::shape::{
    Aabb, Polygon, Polyline, ShapeError, closest_on_segment, distance_to_segment, ray_to_segment,
};
use crate::shrubs::Shrubs;
use crate::sign::Sign;
use crate::statue::Statue;
use crate::stops::{self, Stops};
use crate::strip::Beside;
use crate::temple::Temple;
use crate::terrain::Terrain;
use crate::tone::Tone;
use crate::tree::Tree;
use crate::whole::Whole;

/// Height of a ground floor, in metres.
pub const GROUND_FLOOR: f32 = 3.7;
/// Height of every floor above the ground floor.
pub const UPPER_FLOOR: f32 = 3.15;
/// Wall between the last ceiling and the eaves.
pub const CORNICE: f32 = 0.35;
/// Rise of a tiled roof per metre of run (about 21°, as *coppi* need).
pub const ROOF_PITCH: f32 = 0.38;
/// The smallest footprint (m²) that counts as a building.
pub const MIN_FOOTPRINT: f32 = 3.0;

/// The id of an element in its source (the OpenStreetMap id, for real data).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ElementId(pub u64);

/// What kind of thing an [`ElementId`] names in its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ElementSource {
    /// A line or an outline of the map.
    Way,
    /// A group of outlines (a shape with holes).
    Relation,
    /// A single point of the map.
    Node,
    /// Not in the map: derived from it (a tree of a row, a piece of a wall).
    Derived,
}

impl ElementId {
    const NUMBER: u64 = (1 << 62) - 1;
    /// Numbers from here on are not of the map: things people saw and wrote
    /// down beside it. The map has given out none so high, nor ever will.
    pub const OURS: u64 = 1 << 60;

    /// Whether it names something that is not on the map: seen and written
    /// down beside it, or derived.
    pub fn is_ours(self) -> bool {
        self.source() == ElementSource::Derived || self.number() >= Self::OURS
    }

    /// The id of something that is `source` number `number` in the map.
    /// The two top bits keep the kinds apart: way 7 and node 7 differ.
    pub fn of(source: ElementSource, number: u64) -> Self {
        let kind: u64 = match source {
            ElementSource::Way => 0,
            ElementSource::Relation => 1,
            ElementSource::Node => 2,
            ElementSource::Derived => 3,
        };
        Self((number & Self::NUMBER) | (kind << 62))
    }

    /// What it names.
    pub fn source(self) -> ElementSource {
        match self.0 >> 62 {
            0 => ElementSource::Way,
            1 => ElementSource::Relation,
            2 => ElementSource::Node,
            _ => ElementSource::Derived,
        }
    }

    /// Its number in the source.
    pub fn number(self) -> u64 {
        self.0 & Self::NUMBER
    }
}

impl core::fmt::Display for ElementId {
    /// As OpenStreetMap writes it: `way 1081796634`.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let kind = match self.source() {
            ElementSource::Way => "way",
            ElementSource::Relation => "relation",
            ElementSource::Node => "node",
            ElementSource::Derived => "derived",
        };
        write!(f, "{kind} {}", self.number())
    }
}

/// A colour as the source gives it: red, green, blue in sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Colour(pub [u8; 3]);

impl Colour {
    /// White: a finish that keeps the colours of its own material.
    pub const WHITE: Self = Self([255, 255, 255]);
}

/// Plaster colours of the old town of Rimini, each with how often it is
/// seen (in parts of the whole): mostly light and warm (ivory, straw yellow,
/// pale ochre, peach, pink, warm grey), with a few stronger ochres and reds.
/// They are a painter's guess at the town as a whole: the colour of one
/// given house is right only where a correction says it (`building:colour`).
pub const PLASTER_COLOURS: [(Colour, u8); 13] = [
    (Colour([242, 232, 208]), 5),
    (Colour([238, 233, 222]), 3),
    (Colour([240, 222, 168]), 5),
    (Colour([232, 200, 132]), 4),
    (Colour([236, 198, 166]), 4),
    (Colour([232, 196, 184]), 3),
    (Colour([214, 208, 196]), 3),
    (Colour([222, 204, 172]), 3),
    (Colour([218, 172, 98]), 2),
    (Colour([212, 142, 104]), 2),
    (Colour([186, 104, 84]), 1),
    (Colour([198, 204, 180]), 1),
    (Colour([196, 206, 212]), 1),
];

/// A plaster colour for a house nobody described: the common ones come up
/// more often.
pub fn plaster_colour(rng: &mut DetRng) -> Colour {
    let total: u32 = PLASTER_COLOURS
        .iter()
        .map(|(_, parts)| u32::from(*parts))
        .sum();
    let mut roll = rng.below(total);
    for (colour, parts) in PLASTER_COLOURS {
        if roll < u32::from(parts) {
            return colour;
        }
        roll -= u32::from(parts);
    }
    PLASTER_COLOURS[0].0
}

/// What the walls are made of, as seen from the street.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WallFinish {
    /// Painted plaster: the usual house.
    Plaster,
    /// Bare brick: churches, towers, walls, many old houses.
    Brick,
    /// Dressed stone.
    Stone,
}

impl WallFinish {
    /// What a wall with this finish is made of, where one touches it.
    pub fn matter(self) -> Matter {
        match self {
            Self::Plaster => Matter::Plaster,
            Self::Brick => Matter::Brick,
            Self::Stone => Matter::Stone,
        }
    }
}

/// The shape of a roof.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoofShape {
    /// A terrace.
    Flat,
    /// One slope, from one side to the other.
    Lean,
    /// Two slopes meeting at a ridge.
    Gabled,
    /// A slope on every side.
    Hipped,
    /// Slopes meeting in a point: towers.
    Pyramidal,
}

/// What a building is, as far as its looks are concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuildingKind {
    /// Houses, shops, offices: the fabric of the town.
    House,
    /// Town hall, theatre, museum: grander fronts.
    Civic,
    /// Churches and chapels.
    Church,
    /// Bell towers, clock towers.
    Tower,
    /// Castles, gates, bastions: no windows, battlements.
    Fortification,
    /// Garages, sheds, kiosks.
    Utility,
    /// A roof on posts.
    Canopy,
}

/// Where the height of a building comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeightSource {
    /// The source gives a height in metres.
    Measured,
    /// The source gives the number of floors.
    FromLevels,
    /// Neither: guessed from the kind and the size of the footprint.
    Estimated,
}

/// What a source says about a building.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildingSpec {
    /// Id in the source.
    pub id: ElementId,
    /// The footprint, in any direction, with or without a repeated last point.
    pub outline: Vec<Vec2>,
    /// Inner courtyards.
    pub courtyards: Vec<Vec<Vec2>>,
    /// What it is.
    pub kind: BuildingKind,
    /// Its name, if it has one.
    pub name: Option<String>,
    /// Total height including the roof, in metres.
    pub height: Option<f32>,
    /// Height at which it starts (parts above a passage); usually 0.
    pub base: f32,
    /// Floors above ground.
    pub levels: Option<u8>,
    /// Roof shape.
    pub roof: Option<RoofShape>,
    /// Height of the roof alone.
    pub roof_height: Option<f32>,
    /// How the roof lies, where somebody measured it from above. What is
    /// written of its shape (`roof`) wins: a measure of another shape is
    /// not kept.
    pub roof_survey: Option<RoofSurvey>,
    /// What the walls are made of.
    pub finish: Option<WallFinish>,
    /// Colour of the walls.
    pub wall_colour: Option<Colour>,
    /// Colour of the roof, as seen from above.
    pub roof_colour: Option<Colour>,
    /// The front on an arcade, when it has one.
    pub front: Option<ArcadeFrontSpec>,
    /// Its measured elevation, when somebody measured one.
    pub elevation: Option<ElevationSpec>,
    /// Height of the eaves above the ground, where somebody measured it: it
    /// wins over what `height` and `levels` would make of it.
    pub eaves: Option<f32>,
    /// The house this is, when somebody told it from the rest of its block.
    pub lot: Option<Lot>,
    /// The theatre this is, when somebody measured one: its footprint and
    /// its eaves are then the measured ones.
    pub playhouse: Option<PlayhouseSpec>,
    /// The market hall this is, when somebody measured one: the same holds.
    pub loggia: Option<LoggiaSpec>,
    /// The church with a lantern this is, when somebody measured one: the
    /// same holds.
    pub church: Option<ChurchSpec>,
    /// The church wrapped in marble this is, when somebody measured one: the
    /// same holds.
    pub basilica: Option<BasilicaSpec>,
    /// The building this is a piece of, where a passage was cut through one.
    pub part_of: Option<Whole>,
    /// What somebody saw in its walls, opening by opening.
    pub seen: Option<SeenWallsSpec>,
    /// The row of piers it stands on, for the roof of a platform.
    pub canopy: Option<CanopySpec>,
}

impl BuildingSpec {
    /// A spec with only an id, a footprint and a kind: everything else unknown.
    pub fn new(id: ElementId, outline: Vec<Vec2>, kind: BuildingKind) -> Self {
        Self {
            id,
            outline,
            courtyards: Vec::new(),
            kind,
            name: None,
            height: None,
            base: 0.0,
            levels: None,
            roof: None,
            roof_height: None,
            roof_survey: None,
            finish: None,
            wall_colour: None,
            roof_colour: None,
            front: None,
            elevation: None,
            eaves: None,
            lot: None,
            playhouse: None,
            loggia: None,
            church: None,
            basilica: None,
            part_of: None,
            seen: None,
            canopy: None,
        }
    }
}

/// Why a spec is not a building.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ElementError {
    /// The geometry is not usable.
    #[error("{what} {}: {error}", id.0)]
    Shape {
        /// What kind of element.
        what: &'static str,
        /// Its id.
        id: ElementId,
        /// What is wrong with it.
        error: ShapeError,
    },
    /// The footprint is too small to be a building.
    #[error("building {}: a footprint of {area:.1} m² is too small", id.0)]
    TinyBuilding {
        /// Its id.
        id: ElementId,
        /// Its area in m².
        area: f32,
    },
    /// What somebody saw in the walls of a house does not fit them.
    #[error("building {}: {problem}", id.0)]
    Seen {
        /// Its id.
        id: ElementId,
        /// What does not fit.
        problem: SeenError,
    },
    /// The front of a building does not fit its walls.
    #[error("building {}: {problem}", id.0)]
    Front {
        /// Its id.
        id: ElementId,
        /// What does not fit.
        problem: FrontError,
    },
    /// The measured elevation of a building does not fit its walls.
    #[error("building {}: {problem}", id.0)]
    Elevation {
        /// Its id.
        id: ElementId,
        /// What does not fit.
        problem: ElevationError,
    },
    /// The measures of a theatre do not hold together.
    #[error("building {}: {problem}", id.0)]
    Playhouse {
        /// Its id.
        id: ElementId,
        /// What does not fit.
        problem: PlayhouseError,
    },
    /// The measures of a market hall do not hold together.
    #[error("building {}: {problem}", id.0)]
    Loggia {
        /// Its id.
        id: ElementId,
        /// What does not fit.
        problem: LoggiaError,
    },
    /// The measures of a church do not hold together.
    #[error("building {}: {problem}", id.0)]
    Church {
        /// Its id.
        id: ElementId,
        /// What does not fit.
        problem: ChurchError,
    },
    /// The measures of a church wrapped in marble do not hold together.
    #[error("building {}: {problem}", id.0)]
    Basilica {
        /// Its id.
        id: ElementId,
        /// What does not fit.
        problem: BasilicaError,
    },
    /// The measures of a canopy do not hold together, or it is a building.
    #[error("building {}: {problem}", id.0)]
    Canopy {
        /// Its id.
        id: ElementId,
        /// What does not fit.
        problem: CanopyError,
    },
    /// A track or a platform that is none.
    #[error("railway {}: {problem}", id.0)]
    Railway {
        /// Its id.
        id: ElementId,
        /// What is wrong with it.
        problem: &'static str,
    },
    /// The measures of a monument do not fit together.
    #[error("monument {}: {problem}", id.0)]
    Monument {
        /// Its id.
        id: ElementId,
        /// What does not fit.
        problem: &'static str,
    },
    /// What was measured of a quay does not fit together.
    #[error("quay {}: {problem}", id.0)]
    Quay {
        /// Its id.
        id: ElementId,
        /// What does not fit.
        problem: &'static str,
    },
}

fn shape_error(what: &'static str, id: ElementId) -> impl Fn(ShapeError) -> ElementError {
    move |error| ElementError::Shape { what, id, error }
}

/// The front of a building, fitted to the wall that looks its way.
fn fitted(
    front: Option<ArcadeFrontSpec>,
    outline: &Polygon,
    id: ElementId,
) -> Result<Option<ArcadeFront>, ElementError> {
    front
        .map(|front| ArcadeFront::new(front, outline))
        .transpose()
        .map_err(|problem| ElementError::Front { id, problem })
}

/// The piers of the roof of a platform, under a slab so high.
fn on_piers(
    canopy: Option<CanopySpec>,
    outline: &Polygon,
    underside: f32,
    id: ElementId,
) -> Result<Option<Canopy>, ElementError> {
    canopy
        .map(|canopy| Canopy::new(canopy, outline, underside))
        .transpose()
        .map_err(|problem| ElementError::Canopy { id, problem })
}

/// The measured elevation of a building, checked against its walls.
fn surveyed_walls(
    elevation: Option<ElevationSpec>,
    outline: &Polygon,
    wall: f32,
    id: ElementId,
) -> Result<Option<Elevation>, ElementError> {
    elevation
        .map(|elevation| Elevation::new(elevation, outline, wall))
        .transpose()
        .map_err(|problem| ElementError::Elevation { id, problem })
}

/// The theatre somebody measured: what was measured says where its walls
/// are and how high, whatever the map draws.
fn measured_theatre(spec: &mut BuildingSpec) -> Result<Option<Playhouse>, ElementError> {
    let Some(measured) = spec.playhouse.take() else {
        return Ok(None);
    };
    let id = spec.id;
    let house =
        Playhouse::new(measured).map_err(|problem| ElementError::Playhouse { id, problem })?;
    spec.outline = house.outline();
    spec.courtyards.clear();
    (spec.base, spec.eaves) = (0.0, Some(house.eaves()));
    // The wings round the nave slope from every wall.
    (spec.roof, spec.roof_height) = (Some(RoofShape::Hipped), None);
    Ok(Some(house))
}

/// The market hall somebody measured, in the same way.
fn measured_hall(spec: &mut BuildingSpec) -> Result<Option<Loggia>, ElementError> {
    let Some(measured) = spec.loggia.take() else {
        return Ok(None);
    };
    let id = spec.id;
    let hall = Loggia::new(measured).map_err(|problem| ElementError::Loggia { id, problem })?;
    spec.outline = hall.outline();
    spec.courtyards.clear();
    let heights = &hall.measures().heights;
    (spec.base, spec.eaves) = (0.0, Some(heights.eaves.1));
    let rise = heights.ridge - heights.eaves.1;
    (spec.roof, spec.roof_height) = (Some(RoofShape::Gabled), Some(rise));
    Ok(Some(hall))
}

/// The church with a lantern somebody measured, in the same way.
fn measured_church(spec: &mut BuildingSpec) -> Result<Option<Church>, ElementError> {
    let Some(measured) = spec.church.take() else {
        return Ok(None);
    };
    let id = spec.id;
    let church = Church::new(measured).map_err(|problem| ElementError::Church { id, problem })?;
    spec.outline = church.outline();
    spec.courtyards.clear();
    let heights = &church.measures().heights;
    (spec.base, spec.eaves) = (0.0, Some(heights.eaves));
    let rise = heights.tip - heights.eaves;
    (spec.roof, spec.roof_height) = (Some(RoofShape::Pyramidal), Some(rise));
    Ok(Some(church))
}

/// The church wrapped in marble somebody measured, in the same way.
fn measured_basilica(spec: &mut BuildingSpec) -> Result<Option<Basilica>, ElementError> {
    let Some(measured) = spec.basilica.take() else {
        return Ok(None);
    };
    let id = spec.id;
    let church =
        Basilica::new(measured).map_err(|problem| ElementError::Basilica { id, problem })?;
    spec.outline = church.outline();
    spec.courtyards.clear();
    let heights = &church.measures().heights;
    (spec.base, spec.eaves) = (0.0, Some(heights.entablature[3]));
    let rise = heights.roof.1 - heights.entablature[3];
    (spec.roof, spec.roof_height) = (Some(RoofShape::Gabled), Some(rise));
    Ok(Some(church))
}

/// A building: a footprint with a height, a number of floors and a finish.
#[derive(Debug, Clone, PartialEq)]
pub struct Building {
    id: ElementId,
    outline: Polygon,
    courtyards: Vec<Polygon>,
    kind: BuildingKind,
    name: Option<String>,
    base: f32,
    eaves: f32,
    levels: u8,
    height_source: HeightSource,
    roof: Option<RoofShape>,
    roof_height: Option<f32>,
    roof_survey: Option<RoofSurvey>,
    finish: WallFinish,
    wall_colour: Colour,
    roof_colour: Option<Colour>,
    front: Option<ArcadeFront>,
    elevation: Option<Elevation>,
    lot: Option<Lot>,
    playhouse: Option<Playhouse>,
    loggia: Option<Loggia>,
    church: Option<Church>,
    basilica: Option<Basilica>,
    part_of: Option<Whole>,
    seen: Option<SeenWalls>,
    canopy: Option<Canopy>,
    on_roof: Vec<OnRoof>,
}

/// What is written of how high a building is.
#[derive(Debug, Clone, Copy)]
struct Stated {
    /// Height of the eaves above the ground.
    eaves: Option<f32>,
    /// Height of the top of the roof above the ground.
    height: Option<f32>,
    /// Floors above ground.
    levels: Option<u8>,
    /// How much the roof rises over the eaves, already checked.
    roof_height: Option<f32>,
    /// How the roof lies, where it was measured.
    roof_survey: Option<RoofSurvey>,
}

/// The eaves and the floors of a building, and where they come from: what
/// is written wins over what is counted, and that over a guess.
fn heights(
    stated: Stated,
    (kind, roof, base): (BuildingKind, Option<RoofShape>, f32),
    outline: &Polygon,
    rng: &mut DetRng,
) -> (f32, u8, HeightSource) {
    let measured = stated
        .height
        .filter(|height| height.is_finite() && *height > 1.5);
    let floors = stated
        .levels
        .filter(|levels| *levels > 0)
        .map(|levels| levels.min(60));
    // Eaves somebody measured are the eaves, whatever else is known.
    let eaves = stated
        .eaves
        .filter(|eaves| eaves.is_finite() && *eaves > base + 2.2);
    match (eaves, measured, floors) {
        (Some(eaves), _, floors) => (
            eaves,
            floors.unwrap_or_else(|| levels_under(eaves - base)),
            HeightSource::Measured,
        ),
        (None, Some(height), floors) => {
            // A measured height reaches the top of the roof.
            let rise = match roof {
                Some(RoofShape::Flat) => 0.0,
                // What is written of the rise, else what was measured of
                // the slopes, else the usual pitch.
                _ => stated.roof_height.unwrap_or_else(|| {
                    stated.roof_survey.map_or_else(
                        || outline.oriented_box().half_width * ROOF_PITCH,
                        |survey| survey.rise_over(outline),
                    )
                }),
            };
            let eaves = (height - rise.min(height * 0.4)).max(2.2);
            (
                eaves,
                floors.unwrap_or_else(|| levels_under(eaves - base)),
                HeightSource::Measured,
            )
        }
        (None, None, Some(levels)) => (base + eaves_over(levels), levels, HeightSource::FromLevels),
        (None, None, None) => {
            let (eaves, levels) = guess_height(kind, outline.area(), rng);
            (base + eaves, levels, HeightSource::Estimated)
        }
    }
}

/// The shape of a roof and how it lies: what is written of the shape wins, a
/// measure from above of another shape is not kept, and where nobody says
/// anything the kind of the building may.
fn roof_of(
    written: Option<RoofShape>,
    survey: Option<RoofSurvey>,
    kind: BuildingKind,
) -> (Option<RoofShape>, Option<RoofSurvey>) {
    let survey = survey.filter(|survey| written.is_none_or(|written| written == survey.shape()));
    let usual = match kind {
        BuildingKind::Utility | BuildingKind::Canopy | BuildingKind::Fortification => {
            Some(RoofShape::Flat)
        }
        BuildingKind::Tower => Some(RoofShape::Pyramidal),
        BuildingKind::Church => Some(RoofShape::Gabled),
        BuildingKind::House | BuildingKind::Civic => None,
    };
    let shape = written.or(survey.map(|survey| survey.shape())).or(usual);
    (shape, survey)
}

impl Building {
    /// Validates the footprint and fills in whatever the source does not say.
    pub fn new(mut spec: BuildingSpec) -> Result<Self, ElementError> {
        let id = spec.id;
        let playhouse = measured_theatre(&mut spec)?;
        let loggia = measured_hall(&mut spec)?;
        let church = measured_church(&mut spec)?;
        let basilica = measured_basilica(&mut spec)?;
        let outline = Polygon::new(spec.outline).map_err(shape_error("building", id))?;
        if outline.area() < MIN_FOOTPRINT {
            return Err(ElementError::TinyBuilding {
                id,
                area: outline.area(),
            });
        }
        // A courtyard the source got wrong is dropped: the building stays.
        let courtyards = spec
            .courtyards
            .into_iter()
            .filter_map(|ring| Polygon::new(ring).ok())
            .filter(|yard| outline.contains(yard.interior_point()))
            .collect();
        let front = fitted(spec.front, &outline, id)?;

        let mut rng = DetRng::new(id.0 ^ 0x52_49_4D_49_4E_49);
        let kind = spec.kind;
        let base = if spec.base.is_finite() {
            spec.base.clamp(0.0, 150.0)
        } else {
            0.0
        };
        let (roof, roof_survey) = roof_of(spec.roof, spec.roof_survey, kind);
        let roof_height = spec
            .roof_height
            .filter(|rise| rise.is_finite() && *rise >= 0.0);

        let (eaves, levels, height_source) = heights(
            Stated {
                eaves: spec.eaves,
                height: spec.height,
                levels: spec.levels,
                roof_height,
                roof_survey,
            },
            (kind, roof, base),
            &outline,
            &mut rng,
        );

        let finish = spec.finish.unwrap_or_else(|| {
            let roll = rng.unit();
            let (brick, stone) = match kind {
                BuildingKind::Fortification | BuildingKind::Tower => (0.95, 1.0),
                // Bare brick is for the old and the grand; a house is nearly always plastered.
                BuildingKind::Church => (0.50, 0.70),
                BuildingKind::Civic => (0.22, 0.34),
                BuildingKind::House => (0.07, 0.08),
                BuildingKind::Utility | BuildingKind::Canopy => (0.10, 0.10),
            };
            if roll < brick {
                WallFinish::Brick
            } else if roll < stone {
                WallFinish::Stone
            } else {
                WallFinish::Plaster
            }
        });
        let wall = eaves.clamp(base + 2.2, 250.0) - base;
        let elevation = surveyed_walls(spec.elevation, &outline, wall, id)?;
        // Only a roof on posts stands on piers: a house keeps its walls.
        let piers = spec.canopy.filter(|_| kind == BuildingKind::Canopy);
        let canopy = on_piers(piers, &outline, wall, id)?;
        let seen = spec
            .seen
            .map(|seen| SeenWalls::new(seen, spec.lot.as_ref(), outline.points(), wall))
            .transpose()
            .map_err(|problem| ElementError::Seen { id, problem })?;
        let wall_colour = spec.wall_colour.unwrap_or_else(|| match finish {
            WallFinish::Plaster => plaster_colour(&mut rng),
            WallFinish::Brick | WallFinish::Stone => Colour::WHITE,
        });

        Ok(Self {
            id,
            outline,
            courtyards,
            kind,
            name: spec.name.filter(|name| !name.trim().is_empty()),
            base,
            eaves: wall + base,
            levels,
            height_source,
            roof,
            roof_height,
            roof_survey,
            finish,
            wall_colour,
            roof_colour: spec.roof_colour,
            front,
            elevation,
            lot: spec.lot,
            playhouse,
            loggia,
            church,
            basilica,
            part_of: spec.part_of,
            seen,
            canopy,
            on_roof: Vec::new(),
        })
    }

    /// Puts a thing on the roof: only what stands on it, and in nobody's
    /// place. The pieces a passage leaves of a building are under its one
    /// roof: a thing belongs to the piece under its middle.
    pub fn put_on_roof(&mut self, spec: OnRoofSpec) -> Result<(), OnRoofError> {
        if self.kind == BuildingKind::Canopy {
            return Err(OnRoofError::OnPosts);
        }
        let thing = OnRoof::new(spec)?;
        let stands = match &self.part_of {
            Some(whole) => {
                self.covers(thing.at()) && thing.stands_on(whole.outline(), whole.yards())
            }
            None => thing.stands_on(&self.outline, &self.courtyards),
        };
        if !stands {
            return Err(OnRoofError::OffTheRoof);
        }
        if self.on_roof.iter().any(|there| there.meets(&thing)) {
            return Err(OnRoofError::Taken);
        }
        self.on_roof.push(thing);
        Ok(())
    }

    /// What stands on its roof: chimneys, dormers, skylights.
    pub fn on_roof(&self) -> &[OnRoof] {
        &self.on_roof
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// The footprint.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// Inner courtyards.
    pub fn courtyards(&self) -> &[Polygon] {
        &self.courtyards
    }

    /// What it is.
    pub fn kind(&self) -> BuildingKind {
        self.kind
    }

    /// Its name, if it has one.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Height at which the walls start; 0 unless it hangs over a passage.
    pub fn base(&self) -> f32 {
        self.base
    }

    /// Height at which the walls end and the roof starts.
    pub fn eaves(&self) -> f32 {
        self.eaves
    }

    /// Floors above ground, at least one.
    pub fn levels(&self) -> u8 {
        self.levels
    }

    /// Where the height comes from.
    pub fn height_source(&self) -> HeightSource {
        self.height_source
    }

    /// The roof shape, if the source or the kind of building decides it;
    /// otherwise whoever draws the building chooses what suits its position.
    pub fn roof(&self) -> Option<RoofShape> {
        self.roof
    }

    /// The height of the roof alone, if the source gives it.
    pub fn roof_height(&self) -> Option<f32> {
        self.roof_height
    }

    /// How the roof lies, where somebody measured it from above and nothing
    /// written says otherwise.
    pub fn roof_survey(&self) -> Option<RoofSurvey> {
        self.roof_survey
    }

    /// What the walls are made of.
    pub fn finish(&self) -> WallFinish {
        self.finish
    }

    /// Colour of the walls ([`Colour::WHITE`] for bare brick and stone).
    pub fn wall_colour(&self) -> Colour {
        self.wall_colour
    }

    /// Colour of the roof, where somebody saw it from above; else the roof
    /// takes one of the colours tiles have.
    pub fn roof_colour(&self) -> Option<Colour> {
        self.roof_colour
    }

    /// Its front on an arcade, when it has one.
    pub fn front(&self) -> Option<&ArcadeFront> {
        self.front.as_ref()
    }

    /// The theatre it is, when somebody measured one.
    pub fn playhouse(&self) -> Option<&Playhouse> {
        self.playhouse.as_ref()
    }

    /// The market hall it is, when somebody measured one.
    pub fn loggia(&self) -> Option<&Loggia> {
        self.loggia.as_ref()
    }

    /// How high its walls are near a point of its edge: what a neighbour
    /// that leans on it there does not show.
    pub fn wall_top_near(&self, point: Vec2) -> f32 {
        if let Some(church) = &self.basilica {
            return church.top_near(point);
        }
        self.church
            .as_ref()
            .map_or(self.eaves, |church| church.top_near(point))
    }

    /// The church wrapped in marble it is, when somebody measured one.
    pub fn basilica(&self) -> Option<&Basilica> {
        self.basilica.as_ref()
    }

    /// The church with a lantern it is, when somebody measured one.
    pub fn church(&self) -> Option<&Church> {
        self.church.as_ref()
    }

    /// Its measured elevation, when somebody measured one.
    pub fn elevation(&self) -> Option<&Elevation> {
        self.elevation.as_ref()
    }

    /// The house this is, when somebody told it from the rest of its block
    /// and described it: one house from one party wall to the other.
    pub fn lot(&self) -> Option<&Lot> {
        self.lot.as_ref()
    }

    /// What somebody saw in its walls, opening by opening, with the house
    /// it is told from its block as: the sides are those of its front.
    pub fn seen(&self) -> Option<(&Lot, &SeenWalls)> {
        self.lot.as_ref().zip(self.seen.as_ref())
    }

    /// Opens the ends of its portico on piers that nobody saw closed and
    /// beyond which one walks on: `free` says where nothing stands. Returns
    /// the ends it opened.
    pub fn open_its_portico(&mut self, free: &dyn Fn(Vec2) -> bool) -> Vec<ArmEnd> {
        let portico = self.seen.as_mut().and_then(SeenWalls::portico_mut);
        portico.map_or_else(Vec::new, |portico| portico.open_where_free(free))
    }

    /// The row of piers it stands on, if it is the roof of a platform and
    /// somebody measured it.
    pub fn canopy(&self) -> Option<&Canopy> {
        self.canopy.as_ref()
    }

    /// The building it is a piece of, where a passage was cut through one.
    pub fn part_of(&self) -> Option<&Whole> {
        self.part_of.as_ref()
    }

    /// The id its look follows: its own, or for a piece that of the whole
    /// building, so that all the pieces look like the one building they are.
    pub fn look_id(&self) -> ElementId {
        self.part_of.as_ref().map_or(self.id, Whole::id)
    }

    /// Whether a point of the plan is under this building (courtyards are not).
    pub fn covers(&self, point: Vec2) -> bool {
        self.outline.contains(point) && !self.courtyards.iter().any(|yard| yard.contains(point))
    }
}

/// Height of the eaves above the ground for a number of floors.
pub fn eaves_over(levels: u8) -> f32 {
    GROUND_FLOOR + f32::from(levels.max(1) - 1) * UPPER_FLOOR + CORNICE
}

/// Floors that fit under eaves at this height.
fn levels_under(eaves: f32) -> u8 {
    (((eaves - CORNICE - GROUND_FLOOR) / UPPER_FLOOR)
        .round()
        .clamp(0.0, 59.0) as u8)
        + 1
}

/// Eaves height and floors of a building nobody measured.
fn guess_height(kind: BuildingKind, area: f32, rng: &mut DetRng) -> (f32, u8) {
    match kind {
        BuildingKind::Church => (rng.range(12.0, 17.0), 1),
        BuildingKind::Tower => (rng.range(18.0, 27.0), 5),
        BuildingKind::Fortification => (rng.range(10.0, 14.0), 3),
        BuildingKind::Utility => (rng.range(2.6, 3.2), 1),
        BuildingKind::Canopy => (rng.range(3.0, 4.0), 1),
        BuildingKind::House | BuildingKind::Civic => {
            // Old-town houses: mostly three floors; small ones lower, big ones higher.
            let choices: &[u8] = if area < 40.0 {
                &[1, 2, 2]
            } else if area < 160.0 {
                &[2, 3, 3, 3, 4]
            } else if area < 700.0 {
                &[3, 3, 4, 4]
            } else {
                &[3, 4, 4, 5]
            };
            let levels = choices[rng.below(choices.len() as u32) as usize];
            // Not every house of three floors is equally tall.
            (eaves_over(levels) + rng.range(-0.35, 0.45), levels)
        }
    }
}

/// How a street is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreetKind {
    /// Through roads with traffic.
    Main,
    /// Ordinary streets.
    Local,
    /// Streets and squares for people on foot.
    Pedestrian,
    /// Access lanes, courtyards, car parks.
    Service,
    /// Paths.
    Footpath,
    /// Cycle paths.
    Cycleway,
    /// Stairs.
    Steps,
}

/// What the ground is paved with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paving {
    /// Asphalt.
    Asphalt,
    /// Small stone cubes in rows (*sanpietrini*), of whatever stone.
    Sett,
    /// Small cubes of stones of several colours, in straight rows
    /// (*cubetti*): the bands beside the flagstones of the Corso.
    Cubes,
    /// Porphyry cubes laid in arcs side by side (*ad archi contrastanti*).
    Porphyry,
    /// Large stone slabs, of whatever stone and cut.
    Slabs,
    /// Narrow grey flagstones laid herringbone down the street.
    Flagstone,
    /// Small oblong blocks of dark porphyry in courses at 45 degrees from
    /// both sides of the street, their points down its middle, and across it
    /// beside the walls: the lanes of the Borgo San Giuliano.
    Chevron,
    /// Large slabs of pale granite.
    Granite,
    /// Slabs of grey stone sawn smooth, in courses along the street.
    SawnSlabs,
    /// Slabs of grey sandstone split by hand, in courses, no two alike.
    SplitSlabs,
    /// Cubes of fourteen centimetres in rows, grey and pale beige mixed.
    TwoToneCubes,
    /// Boards laid side by side along the way (*assito*).
    Planks,
    /// River pebbles set in sand (*acciottolato*).
    Pebbles,
    /// Gravel or packed earth.
    Gravel,
    /// A lawn walked bare: straw and earth where people pass, grass again
    /// beside it.
    Earth,
    /// Bricks laid flat in courses.
    Bricks,
    /// Concrete cast smooth.
    Concrete,
    /// Boards of iron grating laid one after the other: the ground goes on
    /// between them and under them, and nothing is laid on it.
    Grating,
}

impl Paving {
    /// Whether it is laid in stone: level from wall to wall, as in the old
    /// town, and of a colour one can see from the air. (Boards are not
    /// stone; they are laid level all the same.)
    pub fn is_stone(self) -> bool {
        match self {
            Self::Sett
            | Self::Cubes
            | Self::Porphyry
            | Self::Slabs
            | Self::Flagstone
            | Self::Chevron
            | Self::Granite
            | Self::SawnSlabs
            | Self::SplitSlabs
            | Self::TwoToneCubes
            | Self::Bricks
            | Self::Pebbles => true,
            Self::Asphalt
            | Self::Gravel
            | Self::Earth
            | Self::Planks
            | Self::Concrete
            | Self::Grating => false,
        }
    }
}

/// A street: a centre line with a width.
#[derive(Debug, Clone, PartialEq)]
pub struct Street {
    id: ElementId,
    line: Polyline,
    width: f32,
    kind: StreetKind,
    paving: Paving,
    name: Option<String>,
    bridge: bool,
    lanes: Option<u8>,
    one_way: bool,
    unlined: bool,
    beside: Option<Beside>,
    tone: Option<Colour>,
    deck: Option<Deck>,
    side: BridgeSide,
}

/// What keeps who crosses a bridge from falling off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BridgeSide {
    /// A low wall.
    #[default]
    Parapet,
    /// A railing of iron: posts and rails, one sees through.
    Railing,
}

/// A side of a bridge where it is over water: its outer edge, the outside
/// on the right of who walks from the one end to the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BridgeEdge {
    /// Where it begins.
    pub from: Vec2,
    /// Where it ends.
    pub to: Vec2,
    /// What stands there.
    pub side: BridgeSide,
}

/// How far a deck is taken to go on over its banks, in metres.
const ASHORE: f32 = 4.0;

/// The deck of a bridge wider than the street that crosses it: a rectangle
/// from bank to bank, with other ways on it beside the street.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deck {
    from: Vec2,
    to: Vec2,
    width: f32,
    spans: Option<u8>,
}

impl Deck {
    /// A deck between the middles of its two ends; nothing if that is no
    /// bridge (shorter than two metres, narrower than one, or wider than
    /// sixty).
    pub fn new(from: Vec2, to: Vec2, width: f32, spans: Option<u8>) -> Option<Self> {
        let real = from.distance(to) >= 2.0 && (1.0..=60.0).contains(&width);
        real.then_some(Self {
            from,
            to,
            width,
            spans: spans.filter(|spans| (1..=20).contains(spans)),
        })
    }

    /// The middle of one end.
    pub fn from(&self) -> Vec2 {
        self.from
    }

    /// The middle of the other.
    pub fn to(&self) -> Vec2 {
        self.to
    }

    /// How wide it is, from edge to edge.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// How many spans somebody counted between bank and bank.
    pub fn spans(&self) -> Option<u8> {
        self.spans
    }
}

/// The height of a kerb, in metres: how much lower than the pavement a
/// carriageway lies.
pub const KERB: f32 = 0.12;
/// One walks under what begins higher than this above the ground, in
/// metres: the room over a passage, an arcade.
pub const HEADROOM: f32 = 2.4;
/// A carriageway narrower than this has one lane, if nobody counted them.
const TWO_LANES: f32 = 5.6;

impl Street {
    /// Validates the line; a missing width or paving follows from the kind.
    pub fn new(
        id: ElementId,
        points: Vec<Vec2>,
        kind: StreetKind,
        width: Option<f32>,
        paving: Option<Paving>,
        name: Option<String>,
        bridge: bool,
    ) -> Result<Self, ElementError> {
        let line = Polyline::new(points).map_err(shape_error("street", id))?;
        let usual = match kind {
            StreetKind::Main => 9.0,
            StreetKind::Local => 6.0,
            StreetKind::Pedestrian => 5.5,
            StreetKind::Service => 3.8,
            StreetKind::Footpath => 2.2,
            StreetKind::Cycleway => 2.5,
            StreetKind::Steps => 2.6,
        };
        let usual_paving = match kind {
            StreetKind::Main | StreetKind::Local | StreetKind::Service | StreetKind::Cycleway => {
                Paving::Asphalt
            }
            StreetKind::Pedestrian | StreetKind::Steps => Paving::Sett,
            StreetKind::Footpath => Paving::Gravel,
        };
        Ok(Self {
            id,
            line,
            width: width
                .filter(|w| w.is_finite())
                .unwrap_or(usual)
                .clamp(1.2, 40.0),
            kind,
            paving: paving.unwrap_or(usual_paving),
            name: name.filter(|name| !name.trim().is_empty()),
            bridge,
            lanes: None,
            one_way: false,
            unlined: false,
            beside: None,
            tone: None,
            deck: None,
            side: BridgeSide::default(),
        })
    }

    /// The same street, whose bridge has these sides.
    #[must_use]
    pub fn with_side(mut self, side: BridgeSide) -> Self {
        self.side = side;
        self
    }

    /// What its bridge has along its sides.
    pub fn side(&self) -> BridgeSide {
        self.side
    }

    /// The same street, with what lies beside its carriageway, out to the
    /// houses, if somebody knows: the pavements of a road, the strips of
    /// stones and of cubes beside the flagstones of an old street.
    #[must_use]
    pub fn with_beside(mut self, beside: Option<Beside>) -> Self {
        self.beside = beside;
        self
    }

    /// The same street, whose stone was seen in this colour from the air.
    #[must_use]
    pub fn with_tone(mut self, tone: Option<Colour>) -> Self {
        self.tone = tone;
        self
    }

    /// The same street, which carries a bridge with this deck.
    #[must_use]
    pub fn with_deck(mut self, deck: Deck) -> Self {
        (self.bridge, self.deck) = (true, Some(deck));
        self
    }

    /// The same street, laid on the deck of a bridge another one carries:
    /// on it the ground goes on.
    #[must_use]
    pub fn on_a_deck(mut self) -> Self {
        (self.bridge, self.deck) = (false, None);
        self
    }

    /// The deck of the bridge it carries, where that is wider than itself.
    pub fn deck(&self) -> Option<&Deck> {
        self.deck.as_ref()
    }

    /// The middle line of the bridge it runs on, and how wide that is: of
    /// its deck, from well inside one bank to well inside the other (the
    /// edge of the water is drawn by somebody else than the deck), or its
    /// own.
    pub fn crossing(&self) -> (Vec<Vec2>, f32) {
        match &self.deck {
            Some(deck) => {
                let ashore = (deck.to - deck.from).normalize_or(Vec2::X) * ASHORE;
                (vec![deck.from - ashore, deck.to + ashore], deck.width)
            }
            None => (self.line.points().to_vec(), self.width),
        }
    }

    /// The colour its stone was seen in from the air, if somebody looked.
    pub fn tone(&self) -> Option<Colour> {
        self.tone
    }

    /// What lies on each side of its carriageway, if somebody said.
    pub fn beside(&self) -> Option<&Beside> {
        self.beside.as_ref()
    }

    /// The same street, with what is known of its traffic: how many lanes
    /// (none: not counted) and whether they all run the same way.
    #[must_use]
    pub fn with_traffic(mut self, lanes: Option<u8>, one_way: bool) -> Self {
        self.lanes = lanes.filter(|lanes| *lanes > 0).map(|lanes| lanes.min(8));
        self.one_way = one_way;
        self
    }

    /// The same street, on which nobody painted lines between the lanes.
    #[must_use]
    pub fn unlined(mut self) -> Self {
        self.unlined = true;
        self
    }

    /// Lanes side by side: counted by the source, or as many as the width
    /// allows (one, or two on a street wide enough for two cars to pass).
    pub fn lanes(&self) -> u8 {
        self.lanes
            .unwrap_or(if self.width >= TWO_LANES { 2 } else { 1 })
    }

    /// The lanes that lines are painted between: those the source counted;
    /// where nobody counted, a street wide enough for two cars to pass has
    /// a line down its middle only if they pass in opposite directions.
    /// One, if the source says no lines are painted.
    pub fn lined_lanes(&self) -> u8 {
        match self.lanes {
            _ if self.unlined => 1,
            Some(lanes) => lanes,
            None if self.one_way => 1,
            None => self.lanes(),
        }
    }

    /// Whether all its lanes run the same way.
    pub fn is_one_way(&self) -> bool {
        self.one_way
    }

    /// Whether vehicles run on it between two kerbs: an asphalt road, lower
    /// than the pavements beside it by [`KERB`]. The stone streets of the
    /// old town are level from wall to wall.
    pub fn is_carriageway(&self) -> bool {
        self.paving == Paving::Asphalt
            && matches!(
                self.kind,
                StreetKind::Main | StreetKind::Local | StreetKind::Service
            )
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// The centre line.
    pub fn line(&self) -> &Polyline {
        &self.line
    }

    /// Width in metres, kerb to kerb.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// How it is used.
    pub fn kind(&self) -> StreetKind {
        self.kind
    }

    /// What it is paved with.
    pub fn paving(&self) -> Paving {
        self.paving
    }

    /// Its name, if it has one.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Whether it runs on a bridge.
    pub fn is_bridge(&self) -> bool {
        self.bridge
    }
}

/// What is painted across a carriageway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoadMarkKind {
    /// A pedestrian crossing: stripes along the street.
    Crossing,
    /// A stop line.
    Stop,
    /// A give-way line: a row of triangles.
    GiveWay,
}

/// Paint across a carriageway at a point of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadMark {
    kind: RoadMarkKind,
    at: Vec2,
    along: Vec2,
    width: f32,
}

impl RoadMark {
    /// A mark in the middle of `at`, across a street that runs `along`
    /// there (for a stop or a give-way: the way the traffic it stops is
    /// going), `width` metres wide. Nothing if the numbers make no sense.
    pub fn new(kind: RoadMarkKind, at: Vec2, along: Vec2, width: f32) -> Option<Self> {
        let along = along.try_normalize()?;
        (at.is_finite() && width.is_finite() && width >= 1.0).then(|| Self {
            kind,
            at,
            along,
            width: width.min(40.0),
        })
    }

    /// What it is.
    pub fn kind(&self) -> RoadMarkKind {
        self.kind
    }

    /// Its middle.
    pub fn at(&self) -> Vec2 {
        self.at
    }

    /// Unit direction of the street there.
    pub fn along(&self) -> Vec2 {
        self.along
    }

    /// How much of the street it spans, in metres.
    pub fn width(&self) -> f32 {
        self.width
    }
}

/// What an open area is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AreaKind {
    /// A paved square.
    Square(Paving),
    /// Grass, gardens, parks.
    Green,
    /// Rivers, canals, basins: nobody walks here.
    Water,
}

/// The deepest water one still walks through as if it were not there, in
/// metres: it does not cover a shoe.
pub const DEEPEST_FILM: f32 = 0.12;

/// An open area: a square, a garden, a stretch of water.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    id: ElementId,
    kind: AreaKind,
    outline: Polygon,
    holes: Vec<Polygon>,
    name: Option<String>,
    level: Option<f32>,
    tone: Option<Tone>,
    film: Option<f32>,
    sunken: bool,
    kerb_tone: Option<Colour>,
}

impl Area {
    /// Validates the outline; holes that are not valid are dropped.
    pub fn new(
        id: ElementId,
        kind: AreaKind,
        outline: Vec<Vec2>,
        holes: Vec<Vec<Vec2>>,
        name: Option<String>,
    ) -> Result<Self, ElementError> {
        Ok(Self {
            id,
            kind,
            outline: Polygon::new(outline).map_err(shape_error("area", id))?,
            holes: holes
                .into_iter()
                .filter_map(|ring| Polygon::new(ring).ok())
                .collect(),
            name: name.filter(|name| !name.trim().is_empty()),
            level: None,
            tone: None,
            film: None,
            sunken: false,
            kerb_tone: None,
        })
    }

    /// The same area laid a kerb lower than the pavements around it: a lane
    /// of small blocks between two of them, a gutter along the asphalt.
    #[must_use]
    pub fn sunken(mut self) -> Self {
        self.sunken = true;
        self
    }

    /// Whether it lies a [`KERB`] lower than what is around it.
    pub fn is_sunken(&self) -> bool {
        self.sunken
    }

    /// The same area with the colour of the kerb stones along its edge.
    #[must_use]
    pub fn with_kerbs_of(mut self, tone: Colour) -> Self {
        self.kerb_tone = Some(tone);
        self
    }

    /// The colour of the kerb stones along its edge, where somebody saw it.
    pub fn kerb_tone(&self) -> Option<Colour> {
        self.kerb_tone
    }

    /// The same area with the height of its surface above the sea: for
    /// water somebody measured. A height that is not a number is ignored.
    #[must_use]
    pub fn with_level(mut self, level: f32) -> Self {
        if level.is_finite() {
            self.level = Some(level);
        }
        self
    }

    /// The height of its surface above the sea, where somebody measured it
    /// (water); elsewhere the area lies on the ground.
    pub fn level(&self) -> Option<f32> {
        self.level
    }

    /// The same area with the colour its ground was seen in.
    #[must_use]
    pub fn with_tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The same area under a film of water so many metres deep: a basin one
    /// walks through. Deeper than a hand it would be a pond, and is ignored.
    #[must_use]
    pub fn under_water(mut self, deep: f32) -> Self {
        if deep > 0.0 && deep <= DEEPEST_FILM {
            self.film = Some(deep);
        }
        self
    }

    /// How deep the water that stands on it is, if any does.
    pub fn film(&self) -> Option<f32> {
        self.film
    }

    /// The colour its ground was seen in, where somebody looked.
    pub fn tone(&self) -> Option<Tone> {
        self.tone
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// What it is.
    pub fn kind(&self) -> AreaKind {
        self.kind
    }

    /// Its outline.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// Islands: parts inside the outline that do not belong to it.
    pub fn holes(&self) -> &[Polygon] {
        &self.holes
    }

    /// Its name, if it has one.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Whether a point is in the area (and not on one of its islands).
    pub fn covers(&self, point: Vec2) -> bool {
        self.outline.contains(point) && !self.holes.iter().any(|hole| hole.contains(point))
    }
}

/// What a linear obstacle is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarrierKind {
    /// The old town walls.
    CityWall,
    /// A garden or boundary wall.
    Wall,
    /// Railings.
    Fence,
    /// A hedge.
    Hedge,
    /// A chain hung from post to post: as high as where it hangs.
    Chain,
}

impl BarrierKind {
    /// Usual height and thickness, in metres.
    pub fn size(self) -> (f32, f32) {
        match self {
            Self::CityWall => (7.5, 1.6),
            Self::Wall => (2.2, 0.35),
            Self::Fence => (1.4, 0.06),
            Self::Hedge => (1.3, 0.7),
            Self::Chain => (0.75, 0.03),
        }
    }
}

/// A wall, a fence, a hedge: a line one does not walk through, but for a low
/// hedge.
#[derive(Debug, Clone, PartialEq)]
pub struct Barrier {
    id: ElementId,
    kind: BarrierKind,
    line: Polyline,
    height: f32,
    make: Option<BarrierMake>,
}

impl Barrier {
    /// Validates the line; a missing height follows from the kind.
    pub fn new(
        id: ElementId,
        kind: BarrierKind,
        points: Vec<Vec2>,
        height: Option<f32>,
    ) -> Result<Self, ElementError> {
        Ok(Self {
            id,
            kind,
            line: Polyline::new(points).map_err(shape_error("barrier", id))?,
            height: height
                .filter(|h| h.is_finite())
                .unwrap_or(kind.size().0)
                .clamp(0.3, 40.0),
            make: None,
        })
    }

    /// The same barrier, made as somebody saw it.
    #[must_use]
    pub fn made(mut self, make: BarrierMake) -> Self {
        self.make = Some(make);
        self
    }

    /// What it is made of, where somebody looked at it.
    pub fn make(&self) -> Option<&BarrierMake> {
        self.make.as_ref()
    }

    /// How thick it is, in metres.
    pub fn thickness(&self) -> f32 {
        self.make
            .and_then(|make| make.thickness())
            .unwrap_or(self.kind.size().1)
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// What it is.
    pub fn kind(&self) -> BarrierKind {
        self.kind
    }

    /// Where it runs.
    pub fn line(&self) -> &Polyline {
        &self.line
    }

    /// Height in metres.
    pub fn height(&self) -> f32 {
        self.height
    }
}

/// A street lamp on a tall pole, its head on an arm over the roadway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mast {
    decimetres: u8,
    bearing: u16,
}

impl Mast {
    /// A pole so many metres high whose arm points this way, in degrees
    /// clockwise from north; nothing if that is no pole of a street (lower
    /// than five metres, higher than twenty).
    pub fn new(height: f32, bearing: f32) -> Option<Self> {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "checked: at most two hundred, and less than a turn"
        )]
        let made = |height: f32, bearing: f32| Self {
            decimetres: (height * 10.0).round() as u8,
            bearing: bearing.rem_euclid(360.0) as u16,
        };
        ((5.0..=20.0).contains(&height) && bearing.is_finite()).then(|| made(height, bearing))
    }

    /// How high it is, in metres.
    pub fn height(self) -> f32 {
        f32::from(self.decimetres) * 0.1
    }

    /// How far from its pole the middle of its head is, in metres: an
    /// estimate, for all of them.
    pub const ARM: f32 = 1.3;

    /// Unit direction its arm points in.
    pub fn towards(self) -> Vec2 {
        let (east, north) = crate::math::sin_cos(f32::from(self.bearing).to_radians());
        Vec2::new(east, north)
    }
}

/// Small things standing at a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropKind {
    /// A tree: its habit and its size.
    Tree(Tree),
    /// A street lamp.
    Lamp,
    /// A tall one of cast iron with two arms that bend over and a lamp under
    /// each: how high it is, in decimetres, and the bearing of its arms, in
    /// degrees from north.
    TwinLamp(u8, u16),
    /// The same with one arm only: how high it is, in decimetres, and the
    /// bearing its arm points in.
    HookLamp(u8, u16),
    /// One of cast iron with a lamp under a hat on its top: how high it is,
    /// in decimetres.
    Lantern(u8),
    /// One of cast iron, turned and fluted, with a lantern of four panes on
    /// its top like that of a carriage: how high it is, in decimetres.
    CarriageLamp(u8),
    /// A street lamp on a tall pole.
    Mast(Mast),
    /// A mast with a crown of floodlights that look down on all sides, over
    /// a roundabout or a car park: how high it is, in decimetres.
    LightTower(u8),
    /// A bare pole that carries floodlights (each of them is a light of its
    /// own): how high it is, in decimetres.
    Pole(u8),
    /// A fountain.
    Fountain,
    /// A bench.
    Bench,
    /// A bench of white stone in one piece, a slab on two feet: the bearing
    /// it runs along, in degrees from north.
    StoneBench(u16),
    /// A waste basket.
    Basket,
    /// A pier of a portico: it carries the floors above ([`PORTICO`] high).
    /// The way the portico goes, in degrees from north turning east: the
    /// pier is square with its front.
    Pillar(u16),
    /// A post or a ball of iron, or a post of stone, that keeps the wheels
    /// away.
    Bollard(Bollard),
    /// A pot with something growing in it.
    Planter(Planter),
}

impl PropKind {
    /// Where its lamps are, if it has any: how far from its foot on the plan,
    /// how high.
    pub fn lamps(self) -> Vec<(Vec2, f32)> {
        match self {
            Self::Lamp => vec![(Vec2::ZERO, crate::light::ON_A_POST)],
            Self::TwinLamp(high, bearing) | Self::HookLamp(high, bearing) => {
                let (reach, below) = TWIN_LAMP;
                let (east, north) = crate::math::sin_cos(f32::from(bearing).to_radians());
                let out = Vec2::new(east, north) * reach;
                let height = f32::from(high) / 10.0 - below;
                let mut lamps = vec![(out, height)];
                if matches!(self, Self::TwinLamp(..)) {
                    lamps.push((-out, height));
                }
                lamps
            }
            Self::Lantern(high) | Self::CarriageLamp(high) | Self::LightTower(high) => {
                vec![(Vec2::ZERO, f32::from(high) / 10.0 - LANTERN_LIGHT)]
            }
            _ => Vec::new(),
        }
    }

    /// Radius (metres) of the part one cannot walk through.
    pub fn footprint(self) -> f32 {
        match self {
            // The trunk, a little wider at the foot than at the chest.
            Self::Tree(tree) => (tree.trunk() * 0.6).clamp(0.12, 1.5),
            Self::Pillar(_) => 0.3,
            Self::Lamp | Self::Mast(_) | Self::Pole(_) => 0.12,
            Self::LightTower(_) => 0.25,
            Self::TwinLamp(..)
            | Self::HookLamp(..)
            | Self::Lantern(_)
            | Self::CarriageLamp(_)
            | Self::Basket => 0.2,
            Self::Fountain => 2.6,
            Self::Bench | Self::StoneBench(_) => 0.5,
            Self::Bollard(bollard) => bollard.radius(),
            Self::Planter(pot) => pot.radius(),
        }
    }
}

/// How far from the pole the two lamps of a [`PropKind::TwinLamp`] hang, and
/// how far below the top of its arms, in metres.
pub const TWIN_LAMP: (f32, f32) = (0.92, 0.95);
/// How far below its top the light of a [`PropKind::Lantern`] is, in metres.
pub const LANTERN_LIGHT: f32 = 0.45;

/// How high the ground floor of a portico is open, in metres, where the
/// map does not say.
pub const PORTICO: f32 = 4.0;

/// A tree, a lamp, a fountain, a bench, a pier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prop {
    /// Id in the source.
    pub id: ElementId,
    /// What it is.
    pub kind: PropKind,
    /// Where it stands.
    pub at: Vec2,
}

/// What a place worth visiting is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaceKind {
    /// A square.
    Square,
    /// A monument: arch, bridge, castle, fountain.
    Monument,
    /// A church.
    Church,
    /// Anything else with a name.
    Other,
}

/// A place with a name: where to go, what the map labels.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: PlaceKind,
    /// Where it is.
    pub at: Vec2,
}

/// What is known of how an arch is made, beyond its measures.
#[derive(Debug, Clone, PartialEq)]
enum Make {
    /// Nothing: a plain wall with an opening.
    Plain,
    /// What is carved on it and what is left of each face.
    Surveyed(ArchSurvey),
    /// Its blocks, one by one: it lost the wall around it.
    Blocks(Blockwork),
}

/// A free-standing arch (a city gate, a triumphal arch): a thick wall with
/// one arched opening.
#[derive(Debug, Clone, PartialEq)]
pub struct Arch {
    id: ElementId,
    name: Option<String>,
    centre: Vec2,
    across: Vec2,
    width: f32,
    depth: f32,
    height: f32,
    opening_width: f32,
    opening_height: f32,
    make: Make,
}

impl Arch {
    /// `across` is the direction of the wall (one walks through at right
    /// angles to it). The opening must leave a pier on each side and
    /// masonry above.
    #[allow(
        clippy::too_many_arguments,
        reason = "the measures of an arch, all needed"
    )]
    pub fn new(
        id: ElementId,
        name: Option<String>,
        centre: Vec2,
        across: Vec2,
        width: f32,
        depth: f32,
        height: f32,
        opening_width: f32,
        opening_height: f32,
    ) -> Result<Self, ElementError> {
        let problem = |problem| Err(ElementError::Monument { id, problem });
        let measures = [width, depth, height, opening_width, opening_height];
        if !centre.is_finite() || measures.iter().any(|m| !m.is_finite() || *m <= 0.0) {
            return problem("every measure must be a positive number");
        }
        let Some(across) = across.try_normalize() else {
            return problem("the direction of the wall is missing");
        };
        if opening_width > width - 1.0 {
            return problem("the opening leaves no piers");
        }
        // The opening ends in a half circle: it needs room for it.
        if opening_height > height - 0.5 || opening_height < opening_width * 0.5 {
            return problem("the opening does not fit under the top");
        }
        Ok(Self {
            id,
            name,
            centre,
            across,
            width,
            depth,
            height,
            opening_width,
            opening_height,
            make: Make::Plain,
        })
    }

    /// The same arch with what was measured on it: its columns, what they
    /// carry, what is left of each face, the stumps of the walls at its
    /// ends. Measures that do not fit the arch are refused.
    pub fn surveyed(mut self, spec: &ArchSurveySpec) -> Result<Self, ElementError> {
        self.make = Make::Surveyed(ArchSurvey::new(self.id, spec, self.body())?);
        Ok(self)
    }

    /// The same arch with its blocks, one by one, as somebody read them on
    /// photographs. Blocks that do not make this arch are refused.
    pub fn of_blocks(mut self, spec: &BlockworkSpec) -> Result<Self, ElementError> {
        self.make = Make::Blocks(Blockwork::new(self.id, spec, self.body())?);
        Ok(self)
    }

    fn body(&self) -> gate::Body {
        gate::Body {
            width: self.width,
            depth: self.depth,
            height: self.height,
            opening_width: self.opening_width,
            opening_height: self.opening_height,
        }
    }

    /// Its blocks, if somebody read them one by one.
    pub fn blocks(&self) -> Option<&Blockwork> {
        match &self.make {
            Make::Blocks(blocks) => Some(blocks),
            Make::Plain | Make::Surveyed(_) => None,
        }
    }

    /// What was measured on it, if anybody did: without, it is a plain
    /// wall with an opening.
    pub fn survey(&self) -> Option<&ArchSurvey> {
        match &self.make {
            Make::Surveyed(survey) => Some(survey),
            Make::Plain | Make::Blocks(_) => None,
        }
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// Its name, if it has one.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The middle of the opening, on the ground.
    pub fn centre(&self) -> Vec2 {
        self.centre
    }

    /// Unit direction of the wall.
    pub fn across(&self) -> Vec2 {
        self.across
    }

    /// Unit direction of the passage (at right angles to the wall).
    pub fn through(&self) -> Vec2 {
        Vec2::new(-self.across.y, self.across.x)
    }

    /// Width of the whole arch, along the wall.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// Thickness of the wall.
    pub fn depth(&self) -> f32 {
        self.depth
    }

    /// Height to the top.
    pub fn height(&self) -> f32 {
        self.height
    }

    /// Width of the opening.
    pub fn opening_width(&self) -> f32 {
        self.opening_width
    }

    /// Height of the opening at its highest point.
    pub fn opening_height(&self) -> f32 {
        self.opening_height
    }

    /// The footprints of the stumps of the town walls at its ends, each
    /// with the height of its lowest stretch, and of the low remains in
    /// front of it: one does not walk through them. The ruin beyond a
    /// stump is part of its footprint.
    pub fn stumps(&self) -> Vec<(Polygon, f32)> {
        let Some(survey) = self.survey() else {
            return Vec::new();
        };
        let through = self.through();
        let low = survey.remains().iter().filter_map(|remain| {
            let along = f32::midpoint(remain.across.0, remain.across.1);
            let out = self.depth * 0.5 + f32::midpoint(remain.front.0, remain.front.1);
            Polygon::rectangle(
                self.centre + self.across * along - through * out,
                self.across,
                (remain.across.1 - remain.across.0) * 0.5,
                (remain.front.1 - remain.front.0) * 0.5,
            )
            .ok()
            .map(|outline| (outline, remain.height))
        });
        survey
            .stumps()
            .iter()
            .filter_map(|stump| {
                let wall: f32 = stump.steps.iter().map(|step| step.0).sum();
                let length = wall + stump.ruin.map_or(0.0, |ruin| ruin.0);
                let side = if stump.on_the_right { 1.0 } else { -1.0 };
                let along = self.width * 0.5 + length * 0.5;
                let inwards = stump.back + stump.thick * 0.5 - self.depth * 0.5;
                let lowest = stump
                    .steps
                    .iter()
                    .map(|step| step.1)
                    .fold(f32::INFINITY, f32::min);
                Polygon::rectangle(
                    self.centre + self.across * (along * side) + through * inwards,
                    self.across,
                    length * 0.5,
                    stump.thick * 0.5,
                )
                .ok()
                .map(|outline| (outline, lowest))
            })
            .chain(low)
            .chain(self.masses())
            .collect()
    }

    /// The footprints of what somebody read piece by piece beside the gate,
    /// each with how high it is there.
    fn masses(&self) -> Vec<(Polygon, f32)> {
        let masses = self.survey().and_then(ArchSurvey::ruin);
        let masses = masses.map_or(&[][..], |ruin| ruin.masses());
        let through = self.through();
        let footprint = |depth: (f32, f32), (from, to): (f32, f32)| {
            let out = self.depth * 0.5 + f32::midpoint(depth.0, depth.1);
            Polygon::rectangle(
                self.centre + self.across * f32::midpoint(from, to) - through * out,
                self.across,
                (to - from) * 0.5,
                (depth.0 - depth.1) * 0.5,
            )
        };
        masses
            .iter()
            .flat_map(|mass| {
                let stops = mass.stops().into_iter();
                stops.map(move |(across, high)| (mass.depth, across, high))
            })
            .filter_map(|(depth, across, high)| Some((footprint(depth, across).ok()?, high)))
            .collect()
    }

    /// What stands out of the faces of the two piers: the plans of the
    /// podium around each and of the columns before them, with how high each is.
    pub fn dressing(&self) -> Vec<(Vec<Vec2>, f32)> {
        let (radius, half) = (self.opening_width * 0.5, self.width * 0.5);
        let at = |along: f32, out: f32| self.centre + self.across * along + self.through() * out;
        let columns = match self.survey() {
            Some(survey) => {
                let columns = survey.columns();
                let top = survey.entablature().foot;
                (columns.axis, 0.0, columns.diameter * 0.5, top)
            }
            None => (
                radius + gate::USUAL_COLUMN.0,
                gate::USUAL_COLUMN.1,
                gate::USUAL_COLUMN.2,
                self.opening_height,
            ),
        };
        let (axis, back, thick, top) = columns;
        let mut dressing = Vec::with_capacity(6);
        for side in [-1.0, 1.0] {
            for face in [-1.0, 1.0] {
                let middle = at(side * axis, face * (self.depth * 0.5 - back));
                let round = (0..12_u8).map(|corner| {
                    let (sin, cos) =
                        crate::math::sin_cos(crate::math::TAU * f32::from(corner) / 12.0);
                    middle + Vec2::new(cos, sin) * thick
                });
                dressing.push((round.collect(), top));
            }
            if let Some(podium) = self.survey().map(ArchSurvey::podium) {
                let (near, far) = (radius - podium.reach, half + podium.reach);
                let deep = self.depth * 0.5 + podium.reach;
                // Where a face lost its podium it does not go beyond the pier.
                let ruin = self.survey().and_then(ArchSurvey::ruin);
                let lost = |face: &crate::ruin::FaceRuin| face.bare[usize::from(side > 0.0)];
                let (out, inn) = ruin.map_or((deep, deep), |ruin| {
                    let to = |bare: bool| if bare { self.depth * 0.5 - 0.3 } else { deep };
                    (to(lost(ruin.outer())), to(lost(ruin.inner())))
                });
                let plan = [(near, -out), (far, -out), (far, inn), (near, inn)];
                let plan = plan.map(|(along, out)| at(side * along, out));
                dressing.push((plan.to_vec(), podium.height));
            }
        }
        dressing
    }

    /// What of it stops a body at the sides of its opening: the plans of
    /// its piers and of what stands out of them, each between two heights.
    pub(crate) fn standing(&self) -> Vec<(Vec<Vec2>, Option<Reach>)> {
        if let Some(blocks) = self.blocks() {
            return blocks.solids(self);
        }
        let whole = Reach::from_the_ground(self.height);
        let piers = self.piers().into_iter().flatten();
        let piers = piers.map(|pier| (pier.points().to_vec(), Some(whole)));
        let dressing = self.dressing().into_iter();
        piers
            .chain(dressing.map(|(plan, height)| (plan, Some(Reach::from_the_ground(height)))))
            .collect()
    }

    /// The footprints of the two piers.
    fn piers(&self) -> [Option<Polygon>; 2] {
        let pier = (self.width - self.opening_width) * 0.5;
        let offset = f32::midpoint(self.opening_width, pier);
        [-1.0, 1.0].map(|side| {
            Polygon::rectangle(
                self.centre + self.across * (offset * side),
                self.across,
                pier * 0.5,
                self.depth * 0.5,
            )
            .ok()
        })
    }
}

/// A stone bridge on round arches.
#[derive(Debug, Clone, PartialEq)]
pub struct ArchBridge {
    id: ElementId,
    name: Option<String>,
    from: Vec2,
    to: Vec2,
    width: f32,
    arches: u8,
    drop: f32,
    survey: Option<BridgeSurvey>,
}

impl ArchBridge {
    /// A bridge from one bank to the other, `drop` metres above the water.
    pub fn new(
        id: ElementId,
        name: Option<String>,
        from: Vec2,
        to: Vec2,
        width: f32,
        arches: u8,
        drop: f32,
    ) -> Result<Self, ElementError> {
        let problem = |problem| Err(ElementError::Monument { id, problem });
        if !from.is_finite() || !to.is_finite() || !width.is_finite() || !drop.is_finite() {
            return problem("every measure must be a number");
        }
        if from.distance(to) < 6.0 {
            return problem("the banks are too close");
        }
        if arches == 0 || arches > 20 {
            return problem("between 1 and 20 arches");
        }
        Ok(Self {
            id,
            name,
            from,
            to,
            width: width.clamp(2.0, 30.0),
            arches,
            drop: drop.clamp(0.5, 30.0),
            survey: None,
        })
    }

    /// The same bridge with its arches as they were measured, one by one,
    /// from the end it starts at: it has as many arches as the survey
    /// says. Measures that do not fit the bridge are refused.
    pub fn surveyed(mut self, spec: &BridgeSurveySpec) -> Result<Self, ElementError> {
        let problem = |problem| ElementError::Monument {
            id: self.id,
            problem,
        };
        let length = self.from.distance(self.to);
        let survey = BridgeSurvey::new(self.id, spec, length, self.width)?;
        self.arches = u8::try_from(survey.openings().len())
            .map_err(|_| problem("between 1 and 20 arches"))?;
        self.survey = Some(survey);
        Ok(self)
    }

    /// Its arches as they were measured, if anybody did: without, they are
    /// all alike.
    pub fn survey(&self) -> Option<&BridgeSurvey> {
        self.survey.as_ref()
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// Its name, if it has one.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// One end, on the bank.
    pub fn from(&self) -> Vec2 {
        self.from
    }

    /// The other end.
    pub fn to(&self) -> Vec2 {
        self.to
    }

    /// Width of the deck between the parapets.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// Number of arches.
    pub fn arches(&self) -> u8 {
        self.arches
    }

    /// Height of the deck above the water.
    pub fn drop(&self) -> f32 {
        self.drop
    }
}

/// A monument with a shape of its own.
#[derive(Debug, Clone, PartialEq)]
pub enum Monument {
    /// A free-standing arch.
    Arch(Arch),
    /// A bridge on arches.
    Bridge(ArchBridge),
    /// A small temple on a regular plan, with a dome.
    Temple(Temple),
    /// A clock tower on a square plan.
    ClockTower(ClockTower),
    /// A fountain in tiers: basins, drums, a pine cone.
    Fountain(Fountain),
    /// A statue on its pedestal.
    Statue(Statue),
    /// A castle, work by work.
    Castle(Castle),
}

/// Everything a city is made of, already validated piece by piece.
#[derive(Debug, Clone, PartialEq)]
pub struct CityParts {
    /// What the city (or the part of it) is called.
    pub name: String,
    /// The place the plan is centred on.
    pub origin: LatLon,
    /// Buildings.
    pub buildings: Vec<Building>,
    /// Streets.
    pub streets: Vec<Street>,
    /// Squares, gardens, water.
    pub areas: Vec<Area>,
    /// Walls, fences, hedges.
    pub barriers: Vec<Barrier>,
    /// Shrubs that cover a piece of ground: wide hedges, flower beds.
    pub shrubs: Vec<Shrubs>,
    /// Trees, lamps, fountains, benches.
    pub props: Vec<Prop>,
    /// Named places.
    pub places: Vec<Place>,
    /// Monuments with a shape of their own.
    pub monuments: Vec<Monument>,
    /// What is painted across the carriageways.
    pub marks: Vec<RoadMark>,
    /// What is drawn into the pavings with a paler stone.
    pub inlays: Vec<Inlay>,
    /// How the cubes of a square are laid, where somebody looked.
    pub beds: Vec<Bed>,
    /// The banks of the water somebody looked at.
    pub banks: Vec<Bank>,
    /// Lids and grates somebody found in the ground.
    pub covers: Vec<Cover>,
    /// The lights somebody saw by night (not the street lamps: those stand
    /// among the props).
    pub lights: Vec<Light>,
    /// The cables that hang across the streets.
    pub cables: Vec<Cable>,
    /// What is painted on its walls.
    pub murals: Vec<Mural>,
    /// The signs of the shops and the plates of the streets.
    pub signs: Vec<Sign>,
    /// Steps and platforms that stand on their own.
    pub walkways: Vec<Walkway>,
    /// Railway tracks.
    pub tracks: Vec<Track>,
    /// The platforms beside them.
    pub platforms: Vec<Platform>,
    /// How high the ground is.
    pub terrain: Terrain,
    /// What the years left on its walls and pavings, where somebody said.
    pub patinas: Vec<(Subject, Patina)>,
}

/// The parts do not make a city.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CityError {
    /// Nothing to stand between or walk on.
    #[error("the city has no buildings and no streets")]
    Empty,
}

pub use crate::floor::Obstacle;

/// Size of the cells of the lookup grid, in metres.
const CELL: f32 = 16.0;
/// How far behind a one-sided obstacle a body is still pushed back out:
/// more than it goes in one step of the walk, and less than its radius, so
/// that who walks past the far side of a post is not taken through it.
pub const RESCUE_DEPTH: f32 = 0.3;
/// Empty ground kept around the outermost elements.
const MARGIN: f32 = 40.0;

/// A grid of buckets over the plan.
#[derive(Debug, Clone, PartialEq)]
struct Grid {
    origin: Vec2,
    columns: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
}

impl Grid {
    fn new(bounds: Aabb) -> Self {
        let size = bounds.size();
        let columns = ((size.x / CELL).ceil() as usize).clamp(1, 4096);
        let rows = ((size.y / CELL).ceil() as usize).clamp(1, 4096);
        Self {
            origin: bounds.min,
            columns,
            rows,
            cells: vec![Vec::new(); columns * rows],
        }
    }

    fn span(
        &self,
        area: Aabb,
    ) -> (
        std::ops::RangeInclusive<usize>,
        std::ops::RangeInclusive<usize>,
    ) {
        let cell =
            |value: f32, count: usize| ((value / CELL).floor().max(0.0) as usize).min(count - 1);
        let (low, high) = (area.min - self.origin, area.max - self.origin);
        (
            cell(low.x, self.columns)..=cell(high.x, self.columns),
            cell(low.y, self.rows)..=cell(high.y, self.rows),
        )
    }

    fn insert(&mut self, area: Aabb, index: u32) {
        let (columns, rows) = self.span(area);
        for row in rows {
            for column in columns.clone() {
                self.cells[row * self.columns + column].push(index);
            }
        }
    }

    /// Indices stored in the cells an area touches (possibly repeated).
    fn near(&self, area: Aabb) -> impl Iterator<Item = u32> + '_ {
        let (columns, rows) = self.span(area);
        rows.flat_map(move |row| {
            columns
                .clone()
                .flat_map(move |column| self.cells[row * self.columns + column].iter().copied())
        })
    }
}

/// A validated city with its lookup tables.
#[derive(Debug, Clone, PartialEq)]
pub struct City {
    parts: CityParts,
    projection: Projection,
    bounds: Aabb,
    obstacles: Vec<Obstacle>,
    obstacle_grid: Grid,
    floors: Vec<Floor>,
    floor_grid: Grid,
    grounds: Vec<Polygon>,
    solids: Vec<Solid>,
    solid_grid: Grid,
    parapets: Vec<BridgeEdge>,
    falls: Vec<Fall>,
    basins: Vec<Polygon>,
    building_grid: Grid,
    street_grid: Grid,
    /// Where the patina of each element is among those of the parts.
    worn: BTreeMap<ElementId, usize>,
}

impl City {
    /// Puts the parts together and prepares the lookups. What is drawn into
    /// the pavings outside the ground of the city is left out.
    pub fn new(mut parts: CityParts) -> Result<Self, CityError> {
        if parts.buildings.is_empty() && parts.streets.is_empty() {
            return Err(CityError::Empty);
        }
        let corners = parts
            .buildings
            .iter()
            .map(|building| building.outline().bounds())
            .chain(parts.streets.iter().map(|street| street.line().bounds()))
            .chain(parts.areas.iter().map(|area| area.outline().bounds()))
            .chain(parts.barriers.iter().map(|barrier| barrier.line().bounds()))
            .flat_map(|bounds| [bounds.min, bounds.max]);
        let bounds = Aabb::around(corners).ok_or(CityError::Empty)?.grown(MARGIN);
        // A design is drawn into the ground of the city: one that lies
        // somewhere else is not of this city.
        parts.inlays.retain(|inlay| bounds.contains(inlay.middle()));
        parts
            .beds
            .retain(|bed| bounds.overlaps(&bed.outline().bounds()));

        let mut building_grid = Grid::new(bounds);
        for (index, building) in parts.buildings.iter().enumerate() {
            building_grid.insert(building.outline().bounds(), index as u32);
        }
        let mut street_grid = Grid::new(bounds);
        for (index, street) in parts.streets.iter().enumerate() {
            street_grid.insert(
                street.line().bounds().grown(street.width() * 0.5),
                index as u32,
            );
        }
        let Stops {
            obstacles,
            floors,
            grounds,
            solids,
            parapets,
            falls,
            basins,
        } = stops::of(&parts);
        let mut solid_grid = Grid::new(bounds);
        for (index, solid) in solids.iter().enumerate() {
            solid_grid.insert(solid.plan().bounds(), index as u32);
        }
        let mut floor_grid = Grid::new(bounds);
        for (index, floor) in floors.iter().enumerate() {
            floor_grid.insert(floor.outline().bounds(), index as u32);
        }
        let mut obstacle_grid = Grid::new(bounds);
        for (index, obstacle) in obstacles.iter().enumerate() {
            if let Some(area) = Aabb::around([obstacle.a, obstacle.b]) {
                obstacle_grid.insert(area, index as u32);
            }
        }
        let projection = Projection::around(parts.origin);
        let worn = (parts.patinas.iter().enumerate())
            .filter_map(|(index, (subject, _))| match subject {
                Subject::Element(id) => Some((*id, index)),
                Subject::Within(_) => None,
            })
            .collect();
        Ok(Self {
            parts,
            projection,
            bounds,
            obstacles,
            obstacle_grid,
            floors,
            floor_grid,
            grounds,
            solids,
            solid_grid,
            parapets,
            falls,
            basins,
            building_grid,
            street_grid,
            worn,
        })
    }

    /// What the city is called.
    pub fn name(&self) -> &str {
        &self.parts.name
    }

    /// The map projection of this city's plan.
    pub fn projection(&self) -> &Projection {
        &self.projection
    }

    /// The rectangle everything lies in, with some empty ground around.
    pub fn bounds(&self) -> Aabb {
        self.bounds
    }

    /// Buildings.
    pub fn buildings(&self) -> &[Building] {
        &self.parts.buildings
    }

    /// Streets.
    pub fn streets(&self) -> &[Street] {
        &self.parts.streets
    }

    /// Squares, gardens, water.
    pub fn areas(&self) -> &[Area] {
        &self.parts.areas
    }

    /// Walls, fences, hedges.
    pub fn barriers(&self) -> &[Barrier] {
        &self.parts.barriers
    }

    /// Shrubs that cover a piece of ground: wide hedges, flower beds.
    pub fn shrubs(&self) -> &[Shrubs] {
        &self.parts.shrubs
    }

    /// Trees, lamps, fountains, benches.
    pub fn props(&self) -> &[Prop] {
        &self.parts.props
    }

    /// Named places.
    pub fn places(&self) -> &[Place] {
        &self.parts.places
    }

    /// Monuments with a shape of their own.
    pub fn monuments(&self) -> &[Monument] {
        &self.parts.monuments
    }

    /// The lids and the grates let into the ground.
    pub fn covers(&self) -> &[Cover] {
        &self.parts.covers
    }

    /// What is painted on its walls.
    pub fn murals(&self) -> &[Mural] {
        &self.parts.murals
    }

    /// The cables that hang across the streets.
    pub fn cables(&self) -> &[Cable] {
        &self.parts.cables
    }

    /// The signs of the shops and the plates of the streets.
    pub fn signs(&self) -> &[Sign] {
        &self.parts.signs
    }

    /// The lights somebody wrote down. Every light of the town, with the
    /// street lamps and those nobody saw: [`crate::light::of_the_town`].
    pub fn lights(&self) -> &[Light] {
        &self.parts.lights
    }

    /// The banks of the water somebody looked at.
    pub fn banks(&self) -> &[Bank] {
        &self.parts.banks
    }

    /// What is painted across the carriageways: crossings, stop lines.
    pub fn marks(&self) -> &[RoadMark] {
        &self.parts.marks
    }

    /// What is drawn into the pavings with a paler stone.
    pub fn inlays(&self) -> &[Inlay] {
        &self.parts.inlays
    }

    /// How the cubes of a square are laid, where somebody looked: the
    /// earlier a bed is written, the more it counts.
    pub fn beds(&self) -> &[Bed] {
        &self.parts.beds
    }

    /// Railway tracks.
    pub fn tracks(&self) -> &[Track] {
        &self.parts.tracks
    }

    /// The platforms beside the tracks.
    pub fn platforms(&self) -> &[Platform] {
        &self.parts.platforms
    }

    /// How high the ground is, everywhere.
    pub fn terrain(&self) -> &Terrain {
        &self.parts.terrain
    }

    /// What the years left on an element, if somebody said.
    pub fn patina_of(&self, id: ElementId) -> Option<&Patina> {
        let index = self.worn.get(&id)?;
        self.parts.patinas.get(*index).map(|(_, patina)| patina)
    }

    /// What the years left on pieces of the ground, each with its outline.
    pub fn patinas_within(&self) -> impl Iterator<Item = (&Polygon, &Patina)> {
        (self.parts.patinas.iter()).filter_map(|(subject, patina)| match subject {
            Subject::Within(outline) => Some((outline, patina)),
            Subject::Element(_) => None,
        })
    }

    /// The height of the ground at a point of the plan, in metres above the sea.
    pub fn ground(&self, point: Vec2) -> f32 {
        self.parts.terrain.height_at(point)
    }

    /// Everything one cannot walk through.
    pub fn obstacles(&self) -> &[Obstacle] {
        &self.obstacles
    }

    /// Every floor one can stand on besides the ground: steps, the floors
    /// of porticoes, platforms. Heights above the sea.
    pub fn floors(&self) -> &[Floor] {
        &self.floors
    }

    /// The outer edges of the parapets of road bridges, each with the
    /// outside on its right: one stops at them, and they are drawn there.
    pub fn parapets(&self) -> &[BridgeEdge] {
        &self.parapets
    }

    /// The walls behind the quays, wherever the ground beside one is higher
    /// or lower ([`Quay::falls`](crate::quay::Quay::falls)): one stops at
    /// their foot, and they are drawn there.
    pub fn falls(&self) -> &[Fall] {
        &self.falls
    }

    /// The steps and the platforms that stand on their own: those of its
    /// floors that nothing else draws.
    pub fn walkways(&self) -> &[Walkway] {
        &self.parts.walkways
    }

    /// The floors over a point of the plan.
    fn floors_at(&self, point: Vec2) -> impl Iterator<Item = &Floor> {
        let here = Aabb {
            min: point,
            max: point,
        };
        self.floor_grid
            .near(here)
            .filter_map(|index| self.floors.get(index as usize))
            .filter(move |floor| floor.covers(point))
    }

    /// What carries somebody at a point of the plan with the feet at `feet`
    /// metres above the sea: the highest floor there that a step reaches,
    /// or the ground.
    pub fn support(&self, point: Vec2, feet: f32) -> Support {
        let ground = self.ground(point);
        let floor = self
            .floors_at(point)
            .filter(|floor| floor.carries(feet))
            .map(Floor::height)
            .fold(f32::NEG_INFINITY, f32::max);
        if floor > ground {
            Support::Floor(floor)
        } else {
            Support::Ground(ground)
        }
    }

    /// Where somebody put down at a point of the plan stands: on the
    /// highest floor there that is solid down to the ground or lies on one
    /// that is (the seat of a bench on its side), or on the ground (under a
    /// balcony, not on it).
    pub fn standing(&self, point: Vec2) -> Support {
        /// A floor no farther than this over another lies on it.
        const ON_IT: f32 = 0.05;
        let ground = self.ground(point);
        let solid = self
            .floors_at(point)
            .filter(|floor| floor.under() == Under::Solid)
            .map(Floor::height)
            .fold(ground, f32::max);
        let floor = self
            .floors_at(point)
            .filter(|floor| match floor.under() {
                Under::Solid => false,
                Under::Open(below) => below <= solid + ON_IT,
            })
            .map(Floor::height)
            .fold(solid, f32::max);
        if floor > ground {
            Support::Floor(floor)
        } else {
            Support::Ground(ground)
        }
    }

    /// The building covering a point of the plan, if any.
    pub fn building_at(&self, point: Vec2) -> Option<&Building> {
        self.building_grid
            .near(Aabb {
                min: point,
                max: point,
            })
            .filter_map(|index| self.parts.buildings.get(index as usize))
            .find(|building| building.covers(point))
    }

    /// The buildings whose footprint may reach into a box of the plan (those
    /// whose own box overlaps it), each once, in the order of the city.
    pub fn buildings_in(&self, area: Aabb) -> Vec<&Building> {
        let mut found: Vec<u32> = self.building_grid.near(area).collect();
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .filter_map(|index| self.parts.buildings.get(index as usize))
            .filter(|building| building.outline().bounds().overlaps(&area))
            .collect()
    }

    /// Whether a point is on water (and not on a bridge over it).
    pub fn is_water(&self, point: Vec2) -> bool {
        self.parts
            .areas
            .iter()
            .any(|area| area.kind() == AreaKind::Water && area.covers(point))
            && !crossings(&self.parts).any(|crossing| crossing.covers(point))
    }

    /// Moves a body of the given radius, standing at `point` with its feet
    /// `height` metres above the ground, out of whatever it overlaps: what
    /// a step climbs and what begins above the head do not count
    /// ([`Reach::stops`]). Returns where it ends up.
    pub fn push_out(&self, mut point: Vec2, radius: f32, height: f32) -> Vec2 {
        let (ground, body) = (self.ground(point), radius);
        for _ in 0..4 {
            let mut moved = false;
            let reach = Aabb {
                min: point,
                max: point,
            }
            .grown(body + RESCUE_DEPTH);
            for index in self.obstacle_grid.near(reach) {
                let Some(obstacle) = self.obstacles.get(index as usize) else {
                    continue;
                };
                if !obstacle.stops(height, ground) {
                    continue;
                }
                // The side of a floor stops the feet, not the shoulders.
                let radius = match obstacle.against {
                    Against::Body => body,
                    Against::Feet => body.min(crate::walk::TOE),
                };
                let nearest = closest_on_segment(point, obstacle.a, obstacle.b);
                let gap = point - nearest;
                let distance = gap.length();
                let side = (point - obstacle.a).dot(obstacle.normal);
                let beside = (nearest - obstacle.a).length_squared() > 1e-8
                    && (nearest - obstacle.b).length_squared() > 1e-8;
                if !obstacle.two_sided && beside {
                    // In front of the wall but too close, or just behind it.
                    if side < radius && side > -RESCUE_DEPTH {
                        point += obstacle.normal * (radius - side);
                        moved = true;
                    }
                } else if distance < radius {
                    let away = if distance > 1e-5 {
                        gap / distance
                    } else if side >= 0.0 {
                        obstacle.normal
                    } else {
                        -obstacle.normal
                    };
                    point += away * (radius - distance);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        point
    }

    /// Whether a body of the given radius can stand at a point.
    pub fn is_free(&self, point: Vec2, radius: f32) -> bool {
        let above = self.standing(point).height() - self.ground(point);
        self.can_stand(point, radius, above)
    }

    /// Whether a body of the given radius can be at a point with its feet
    /// `above` the ground: on the map, not on water, not in what stops at
    /// that height, and inside a building only where it has a floor to
    /// stand on (its portico).
    pub fn can_stand(&self, point: Vec2, radius: f32, above: f32) -> bool {
        // Under a building that begins above the heads one stands as in the street.
        let indoors = self.building_at(point).is_some_and(|building| {
            building.base() <= HEADROOM && building.kind() != BuildingKind::Canopy
        });
        self.bounds.contains(point)
            && (!indoors || self.is_open_ground(point) || self.floors_at(point).next().is_some())
            && !self.is_water(point)
            && !self.is_in_a_basin(point)
            && !self.is_in_a_solid(point, above)
            && self.push_out(point, radius, above).distance(point) < 1e-3
    }

    /// Whether a point is in the water of a fountain: one gets there with
    /// a jump over the rim, but nobody is put down there.
    fn is_in_a_basin(&self, point: Vec2) -> bool {
        self.basins
            .iter()
            .any(|basin| basin.bounds().contains(point) && basin.contains(point))
    }

    /// Whether a point is in the middle of something that stops a body
    /// with the feet `above` the ground: a pier, a pedestal, a thick wall.
    fn is_in_a_solid(&self, point: Vec2, above: f32) -> bool {
        let here = Aabb {
            min: point,
            max: point,
        };
        let ground = self.ground(point);
        self.solid_grid
            .near(here)
            .filter_map(|index| self.solids.get(index as usize))
            .any(|solid| solid.holds(point, above, ground))
    }

    /// Whether one stands on the ground there although a building covers
    /// it: in an arm of its portico on the level of the street.
    fn is_open_ground(&self, point: Vec2) -> bool {
        self.grounds
            .iter()
            .any(|ground| ground.bounds().contains(point) && ground.contains(point))
    }

    /// The streets whose edge is within `reach` of a point, with how far
    /// their edge is (negative on the street itself).
    fn streets_within(&self, point: Vec2, reach: f32) -> impl Iterator<Item = (&Street, f32)> {
        let area = Aabb {
            min: point,
            max: point,
        }
        .grown(reach);
        self.street_grid
            .near(area)
            .filter_map(|index| self.parts.streets.get(index as usize))
            .filter(move |street| {
                street
                    .line()
                    .bounds()
                    .grown(street.width() * 0.5)
                    .overlaps(&area)
            })
            .map(move |street| {
                (
                    street,
                    street.line().distance_to(point) - street.width() * 0.5,
                )
            })
            .filter(move |(_, distance)| *distance <= reach)
    }

    /// The named street a point is on or nearest to, within `reach` of its edge.
    pub fn street_near(&self, point: Vec2, reach: f32) -> Option<&Street> {
        self.streets_within(point, reach)
            .filter(|(street, _)| street.name().is_some())
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(street, _)| street)
    }

    /// Whether any street or path, named or not, has its edge within
    /// `reach` of a point.
    pub fn is_near_a_street(&self, point: Vec2, reach: f32) -> bool {
        self.streets_within(point, reach).next().is_some()
    }

    /// The nearest named place within `reach` metres.
    pub fn place_near(&self, point: Vec2, reach: f32) -> Option<&Place> {
        self.parts
            .places
            .iter()
            .map(|place| (place, place.at.distance(point)))
            .filter(|(_, distance)| *distance <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(place, _)| place)
    }

    /// The first building a look from `from` towards `direction` (a unit
    /// vector on the plan) meets within `reach`, and how far it is.
    pub fn building_ahead(
        &self,
        from: Vec2,
        direction: Vec2,
        reach: f32,
    ) -> Option<(&Building, f32)> {
        let swept = Aabb::around([from, from + direction * reach])?;
        self.building_grid
            .near(swept)
            .filter_map(|index| self.parts.buildings.get(index as usize))
            .filter(|building| building.outline().bounds().overlaps(&swept))
            .filter_map(|building| {
                building
                    .outline()
                    .edges()
                    .filter_map(|(a, b)| ray_to_segment(from, direction, a, b))
                    .fold(None, |best: Option<f32>, hit| {
                        Some(best.map_or(hit, |b| b.min(hit)))
                    })
                    .filter(|distance| *distance <= reach)
                    .map(|distance| (building, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// A good place to start from: the first square, else the first place,
    /// else the middle of the longest street — moved clear of obstacles.
    pub fn arrival_point(&self, radius: f32) -> Vec2 {
        let square = self
            .parts
            .places
            .iter()
            .find(|place| place.kind == PlaceKind::Square);
        let wanted = square
            .or(self.parts.places.first())
            .map(|place| place.at)
            .or_else(|| {
                self.parts
                    .streets
                    .iter()
                    .max_by(|a, b| a.line().length().total_cmp(&b.line().length()))
                    .map(|street| street.line().point_at(street.line().length() * 0.5).0)
            })
            .unwrap_or(self.bounds.centre());
        self.free_point_near(wanted, radius)
    }

    /// The free point closest to `wanted`, looking further and further
    /// around it; `wanted` itself if nothing is free within 60 metres.
    pub fn free_point_near(&self, wanted: Vec2, radius: f32) -> Vec2 {
        let above = self.standing(wanted).height() - self.ground(wanted);
        let pushed = self.push_out(wanted, radius, above);
        if self.is_free(pushed, radius) {
            return pushed;
        }
        // A spiral of candidate points: 16 directions, growing distance.
        for ring in 1..=40 {
            let distance = ring as f32 * 1.5;
            for step in 0..16 {
                let (sin, cos) = crate::math::sin_cos(step as f32 * crate::math::TAU / 16.0);
                let candidate = wanted + Vec2::new(cos, sin) * distance;
                if self.is_free(candidate, radius) {
                    return candidate;
                }
            }
        }
        wanted
    }

    /// Distance from a point to the nearest obstacle; `None` if nothing is
    /// within `reach`.
    pub fn clearance(&self, point: Vec2, reach: f32) -> Option<f32> {
        let area = Aabb {
            min: point,
            max: point,
        }
        .grown(reach);
        self.obstacle_grid
            .near(area)
            .filter_map(|index| self.obstacles.get(index as usize))
            .map(|obstacle| distance_to_segment(point, obstacle.a, obstacle.b))
            .filter(|distance| *distance <= reach)
            .min_by(f32::total_cmp)
    }
}

/// What is under the feet of somebody, and how high it is above the sea.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Support {
    /// The ground.
    Ground(f32),
    /// A floor: a step, the floor of a portico, a platform.
    Floor(f32),
}

impl Support {
    /// How high it is, in metres above the sea.
    pub fn height(self) -> f32 {
        match self {
            Self::Ground(height) | Self::Floor(height) => height,
        }
    }
}

/// The strip of a bridge: where one can stand over water.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Crossing {
    from: Vec2,
    to: Vec2,
    half_width: f32,
}

impl Crossing {
    fn covers(&self, point: Vec2) -> bool {
        distance_to_segment(point, self.from, self.to) <= self.half_width
    }

    /// The parts of segment `a`–`b` (as ranges of its 0–1 parameter) that lie
    /// outside the strip, taken from the given ranges.
    pub(crate) fn cut(&self, a: Vec2, b: Vec2, kept: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let along = (self.to - self.from).normalize_or(Vec2::X);
        let across = Vec2::new(-along.y, along.x);
        let length = self.from.distance(self.to);
        let local = |point: Vec2| {
            Vec2::new(
                (point - self.from).dot(along),
                (point - self.from).dot(across),
            )
        };
        let (start, end) = (local(a), local(b));
        // Liang–Barsky against the rectangle [0, length] x [-half, +half].
        let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
        let delta = end - start;
        let limits = [
            (-delta.x, start.x),
            (delta.x, length - start.x),
            (-delta.y, start.y + self.half_width),
            (delta.y, self.half_width - start.y),
        ];
        for (p, q) in limits {
            if p.abs() < 1e-9 {
                if q < 0.0 {
                    return kept.to_vec();
                }
            } else if p < 0.0 {
                enter = enter.max(q / p);
            } else {
                leave = leave.min(q / p);
            }
        }
        if enter >= leave {
            return kept.to_vec();
        }
        let mut left = Vec::new();
        for &(low, high) in kept {
            if low < enter.min(high) {
                left.push((low, enter.min(high)));
            }
            if leave.max(low) < high {
                left.push((leave.max(low), high));
            }
        }
        left
    }
}

/// Every strip over water: streets on bridges and bridge monuments.
pub(crate) fn crossings(parts: &CityParts) -> impl Iterator<Item = Crossing> + '_ {
    let streets = parts
        .streets
        .iter()
        .filter(|street| street.is_bridge())
        .flat_map(|street| {
            let (line, width) = street.crossing();
            let pairs: Vec<Crossing> = line
                .windows(2)
                .map(|pair| Crossing {
                    from: pair[0],
                    to: pair[1],
                    half_width: width * 0.5,
                })
                .collect();
            pairs
        });
    let bridges = parts
        .monuments
        .iter()
        .filter_map(|monument| match monument {
            Monument::Bridge(bridge) => Some(Crossing {
                from: bridge.from(),
                to: bridge.to(),
                half_width: bridge.width() * 0.5,
            }),
            Monument::Arch(_)
            | Monument::Temple(_)
            | Monument::ClockTower(_)
            | Monument::Fountain(_)
            | Monument::Statue(_)
            | Monument::Castle(_) => None,
        });
    streets.chain(bridges)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ids_keep_ways_nodes_and_relations_apart() {
        use super::{ElementId, ElementSource};
        let way = ElementId::of(ElementSource::Way, 1_081_796_634);
        let node = ElementId::of(ElementSource::Node, 1_081_796_634);
        assert_ne!(way, node);
        assert_eq!(way, ElementId(1_081_796_634));
        assert_eq!(
            (node.source(), node.number()),
            (ElementSource::Node, 1_081_796_634)
        );
        assert_eq!(way.to_string(), "way 1081796634");
        assert_eq!(
            ElementId::of(ElementSource::Relation, 5).to_string(),
            "relation 5"
        );
    }

    use super::*;

    fn rectangle(x: f32, y: f32, width: f32, depth: f32) -> Vec<Vec2> {
        vec![
            Vec2::new(x, y),
            Vec2::new(x + width, y),
            Vec2::new(x + width, y + depth),
            Vec2::new(x, y + depth),
        ]
    }

    fn house(id: u64, x: f32, y: f32) -> BuildingSpec {
        BuildingSpec::new(
            ElementId(id),
            rectangle(x, y, 8.0, 10.0),
            BuildingKind::House,
        )
    }

    #[test]
    fn floors_and_heights_follow_from_each_other() {
        let by_levels = Building::new(BuildingSpec {
            levels: Some(3),
            ..house(1, 0.0, 0.0)
        })
        .expect("valid");
        assert_eq!(by_levels.levels(), 3);
        assert!((by_levels.eaves() - eaves_over(3)).abs() < 1e-5);
        assert_eq!(by_levels.height_source(), HeightSource::FromLevels);

        // 13 m to the ridge of an 8 m wide house: about 11.5 m of wall, three floors.
        let by_height = Building::new(BuildingSpec {
            height: Some(13.0),
            ..house(2, 0.0, 0.0)
        })
        .expect("valid");
        assert_eq!(by_height.height_source(), HeightSource::Measured);
        assert!(
            (by_height.eaves() - (13.0 - 4.0 * ROOF_PITCH)).abs() < 1e-3,
            "{}",
            by_height.eaves()
        );
        assert_eq!(by_height.levels(), 3);

        let flat = Building::new(BuildingSpec {
            height: Some(13.0),
            roof: Some(RoofShape::Flat),
            ..house(3, 0.0, 0.0)
        })
        .expect("valid");
        assert!((flat.eaves() - 13.0).abs() < 1e-5);
    }

    #[test]
    fn a_roof_measured_from_above_gives_shape_and_eaves_where_nothing_is_written() {
        use crate::roof::{RoofForm, RoofSurvey};
        // 8 m wide and 10 m deep: a ridge along the depth, slopes of 4 m.
        let survey = RoofSurvey::new(RoofForm::Ridged {
            ridge: Vec2::Y,
            offset: 0.0,
            pitch: 0.3,
        })
        .expect("a roof");
        let measured = Building::new(BuildingSpec {
            height: Some(11.0),
            roof_survey: Some(survey),
            ..house(1, 0.0, 0.0)
        })
        .expect("valid");
        assert_eq!(measured.roof(), Some(RoofShape::Gabled));
        assert_eq!(measured.roof_survey(), Some(survey));
        // The height reaches the ridge: the eaves are the measured rise below.
        assert!((measured.eaves() - (11.0 - 0.3 * 4.0)).abs() < 1e-3);
        // A rise somebody wrote wins over the measured pitch.
        let written = Building::new(BuildingSpec {
            height: Some(11.0),
            roof_height: Some(2.5),
            roof_survey: Some(survey),
            ..house(2, 0.0, 0.0)
        })
        .expect("valid");
        assert!((written.eaves() - 8.5).abs() < 1e-3);
    }

    #[test]
    fn a_shape_somebody_wrote_wins_over_a_roof_measured_otherwise() {
        use crate::roof::{RoofForm, RoofSurvey};
        let ridged = RoofSurvey::new(RoofForm::Ridged {
            ridge: Vec2::Y,
            offset: 0.0,
            pitch: 0.3,
        })
        .expect("a roof");
        let hipped = Building::new(BuildingSpec {
            roof: Some(RoofShape::Hipped),
            roof_survey: Some(ridged),
            ..house(1, 0.0, 0.0)
        })
        .expect("valid");
        assert_eq!(hipped.roof(), Some(RoofShape::Hipped));
        assert_eq!(hipped.roof_survey(), None);
        // The same shape written and measured: the measure tells the rest.
        let gabled = Building::new(BuildingSpec {
            roof: Some(RoofShape::Gabled),
            roof_survey: Some(ridged),
            ..house(2, 0.0, 0.0)
        })
        .expect("valid");
        assert_eq!(gabled.roof_survey(), Some(ridged));
        // A measured terrace on a church is a terrace: the kind of a
        // building decides only where nobody measured.
        let level = RoofSurvey::new(RoofForm::Level).expect("a terrace");
        let church = Building::new(BuildingSpec {
            roof_survey: Some(level),
            ..BuildingSpec::new(
                ElementId(3),
                rectangle(0.0, 0.0, 8.0, 10.0),
                BuildingKind::Church,
            )
        })
        .expect("valid");
        assert_eq!(church.roof(), Some(RoofShape::Flat));
    }

    #[test]
    fn eaves_somebody_measured_are_the_eaves_whatever_else_is_known() {
        // Measured to the ridge at 13 m, three floors counted, eaves seen at 9.8 m.
        let seen = Building::new(BuildingSpec {
            height: Some(13.0),
            levels: Some(3),
            eaves: Some(9.8),
            ..house(4, 0.0, 0.0)
        })
        .expect("valid");
        assert!((seen.eaves() - 9.8).abs() < 1e-5);
        assert_eq!(seen.levels(), 3);
        assert_eq!(seen.height_source(), HeightSource::Measured);
        // With nothing else, the floors are those that fit under them.
        let alone = Building::new(BuildingSpec {
            eaves: Some(9.8),
            ..house(5, 0.0, 0.0)
        })
        .expect("valid");
        assert_eq!(alone.levels(), 3);
        // Eaves that are not above the ground say nothing.
        let silly = Building::new(BuildingSpec {
            levels: Some(2),
            eaves: Some(-4.0),
            ..house(6, 0.0, 0.0)
        })
        .expect("valid");
        assert_eq!(silly.height_source(), HeightSource::FromLevels);
    }

    #[test]
    fn a_house_told_from_its_block_remembers_its_lot() {
        use crate::lot::{HouseLook, LotSpec, Shutters};
        let block = Polygon::new(rectangle(0.0, 0.0, 30.0, 12.0)).expect("a rectangle");
        let south_west = block.bounds().min;
        let lot = Lot::new(
            LotSpec {
                from: south_west,
                to: south_west + Vec2::new(8.0, 0.0),
                depth: None,
                look: HouseLook {
                    shutters: Shutters::Absent,
                    ..HouseLook::default()
                },
            },
            &block,
            &[],
        )
        .expect("a house of the block");
        let described = Building::new(BuildingSpec {
            lot: Some(lot),
            ..house(7, 0.0, 0.0)
        })
        .expect("valid");
        assert_eq!(
            described.lot().map(|lot| lot.look().shutters),
            Some(Shutters::Absent)
        );
        assert!(
            Building::new(house(8, 0.0, 0.0))
                .expect("valid")
                .lot()
                .is_none()
        );
    }

    #[test]
    fn what_the_source_does_not_say_is_guessed_the_same_way_every_time() {
        let first = Building::new(house(77, 0.0, 0.0)).expect("valid");
        let again = Building::new(house(77, 0.0, 0.0)).expect("valid");
        assert_eq!(first, again);
        assert_eq!(first.height_source(), HeightSource::Estimated);
        assert!((1..=5).contains(&first.levels()) && first.eaves() > 2.2);

        // Different houses differ; kinds keep their character.
        let levels: std::collections::BTreeSet<u8> = (0..40)
            .map(|id| Building::new(house(id, 0.0, 0.0)).expect("valid").levels())
            .collect();
        assert!(levels.len() >= 2, "{levels:?}");
        let tower = Building::new(BuildingSpec::new(
            ElementId(5),
            rectangle(0.0, 0.0, 6.0, 6.0),
            BuildingKind::Tower,
        ))
        .expect("valid");
        assert!(tower.eaves() >= 18.0 && tower.roof() == Some(RoofShape::Pyramidal));
        let shed = Building::new(BuildingSpec::new(
            ElementId(6),
            rectangle(0.0, 0.0, 3.0, 4.0),
            BuildingKind::Utility,
        ))
        .expect("valid");
        assert!(shed.eaves() < 3.5 && shed.roof() == Some(RoofShape::Flat));
    }

    #[test]
    fn nonsense_is_refused_or_ignored_never_kept() {
        assert!(matches!(
            Building::new(BuildingSpec::new(
                ElementId(1),
                rectangle(0.0, 0.0, 1.0, 1.0),
                BuildingKind::House
            )),
            Err(ElementError::TinyBuilding { .. })
        ));
        assert!(matches!(
            Building::new(BuildingSpec::new(
                ElementId(1),
                vec![Vec2::ZERO, Vec2::X],
                BuildingKind::House
            )),
            Err(ElementError::Shape { .. })
        ));
        let odd = Building::new(BuildingSpec {
            height: Some(f32::NAN),
            levels: Some(0),
            base: f32::INFINITY,
            courtyards: vec![rectangle(100.0, 100.0, 2.0, 2.0), vec![Vec2::ZERO]],
            name: Some("  ".to_owned()),
            ..house(9, 0.0, 0.0)
        })
        .expect("the footprint is fine");
        assert_eq!(odd.height_source(), HeightSource::Estimated);
        assert_eq!(odd.base(), 0.0);
        assert!(odd.courtyards().is_empty() && odd.name().is_none());
    }

    #[test]
    fn a_courtyard_is_not_under_the_building() {
        let palace = Building::new(BuildingSpec {
            courtyards: vec![rectangle(10.0, 10.0, 10.0, 10.0)],
            ..BuildingSpec::new(
                ElementId(4),
                rectangle(0.0, 0.0, 30.0, 30.0),
                BuildingKind::Civic,
            )
        })
        .expect("valid");
        assert!(palace.covers(Vec2::new(5.0, 5.0)));
        assert!(!palace.covers(Vec2::new(15.0, 15.0)) && !palace.covers(Vec2::new(40.0, 5.0)));
    }

    #[test]
    fn an_arch_needs_piers_and_masonry_above_the_opening() {
        let arch = |opening_width, opening_height| {
            Arch::new(
                ElementId(1),
                None,
                Vec2::ZERO,
                Vec2::Y,
                15.0,
                4.0,
                17.0,
                opening_width,
                opening_height,
            )
        };
        assert!(arch(8.8, 10.2).is_ok());
        assert!(arch(14.5, 10.2).is_err(), "no piers");
        assert!(arch(8.8, 16.8).is_err(), "nothing above");
        assert!(arch(8.8, 3.0).is_err(), "no room for the round top");
        let valid = arch(8.8, 10.2).expect("valid");
        assert!(valid.through().dot(valid.across()).abs() < 1e-6);
    }

    fn town() -> City {
        City::new(town_parts()).expect("a town")
    }

    fn town_parts() -> CityParts {
        // Two houses with a 4 m lane between them, a river to the east
        // crossed by a bridge, a wall to the north.
        CityParts {
            name: "Test".to_owned(),
            origin: LatLon::new(44.06, 12.567).expect("valid"),
            buildings: vec![
                Building::new(house(1, -10.0, 0.0)).expect("valid"),
                Building::new(house(2, 2.0, 0.0)).expect("valid"),
            ],
            streets: vec![
                Street::new(
                    ElementId(10),
                    vec![Vec2::new(-30.0, -5.0), Vec2::new(30.0, -5.0)],
                    StreetKind::Pedestrian,
                    None,
                    None,
                    Some("Corso".to_owned()),
                    false,
                )
                .expect("valid"),
                Street::new(
                    ElementId(11),
                    vec![Vec2::new(30.0, -5.0), Vec2::new(50.0, -5.0)],
                    StreetKind::Pedestrian,
                    Some(6.0),
                    None,
                    Some("Ponte".to_owned()),
                    true,
                )
                .expect("valid"),
            ],
            areas: vec![
                Area::new(
                    ElementId(20),
                    AreaKind::Water,
                    rectangle(30.0, -60.0, 20.0, 120.0),
                    vec![],
                    None,
                )
                .expect("valid"),
            ],
            barriers: vec![
                Barrier::new(
                    ElementId(30),
                    BarrierKind::Wall,
                    vec![Vec2::new(-30.0, 20.0), Vec2::new(28.0, 20.0)],
                    None,
                )
                .expect("valid"),
            ],
            shrubs: Vec::new(),
            props: vec![Prop {
                id: ElementId(40),
                kind: PropKind::Tree(Tree::guessed(40)),
                at: Vec2::new(-20.0, -5.0),
            }],
            places: vec![Place {
                name: "Piazza".to_owned(),
                kind: PlaceKind::Square,
                at: Vec2::new(0.0, -5.0),
            }],
            monuments: vec![],
            marks: Vec::new(),
            inlays: Vec::new(),
            beds: Vec::new(),
            banks: Vec::new(),
            covers: Vec::new(),
            lights: Vec::new(),
            cables: Vec::new(),
            murals: Vec::new(),
            signs: Vec::new(),
            walkways: Vec::new(),
            tracks: Vec::new(),
            platforms: Vec::new(),
            terrain: Terrain::flat(),
            patinas: Vec::new(),
        }
    }

    #[test]
    fn one_walks_under_the_arches_of_a_clock_tower_and_around_its_piers() {
        use crate::clock_tower::{ClockTower, ClockTowerSpec};

        let mut parts = town_parts();
        let tower = ClockTower::new(ClockTowerSpec {
            id: ElementId(78),
            name: None,
            centre: Vec2::new(0.0, -40.0),
            side: 4.2,
            towards: -Vec2::Y,
            base: 7.0,
            porch: 10.0,
            shaft: 10.5,
            belfry: 3.5,
            spire: 2.0,
            dials: 2,
            survey: None,
        })
        .expect("a tower");
        let (centre, across) = (tower.centre(), tower.towards().perp());
        let (at, wide) = tower.bays().expect("two arches");
        parts.monuments.push(Monument::ClockTower(tower));
        let city = City::new(parts).expect("a city");
        for hand in [-1.0, 1.0] {
            // Through an arch from front to back; not through the pier beside it, nor the end one.
            for step in [-2.0, 0.0, 2.0] {
                let under = centre + across * hand * at - Vec2::Y * step;
                assert!(city.is_free(under, 0.3), "{under}");
            }
            assert!(!city.is_free(centre + across * hand * (at - wide * 0.5), 0.3));
            assert!(!city.is_free(centre + across * hand * 4.6, 0.3));
        }
        // Under the tower itself there is its middle pier.
        assert!(!city.is_free(centre - Vec2::Y * 2.0, 0.3));
    }

    #[test]
    fn one_walks_around_a_temple_not_through_its_walls() {
        use crate::temple::{Temple, TempleSpec};

        let mut parts = town_parts();
        let temple = Temple::new(TempleSpec {
            id: ElementId(77),
            name: None,
            centre: Vec2::new(0.0, -40.0),
            sides: 8,
            radius: 2.3,
            towards: Vec2::X,
            walls: 4.0,
            dome: 1.8,
            wall_colour: Colour::WHITE,
            dome_colour: Colour::WHITE,
            survey: None,
        })
        .expect("a temple");
        let (centre, apothem) = (temple.centre(), 2.3 * 0.9239);
        parts.monuments.push(Monument::Temple(temple));
        let city = City::new(parts).expect("a city");
        for towards in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
            assert!(!city.is_free(centre + towards * apothem, 0.3), "{towards}");
            assert!(
                city.is_free(centre + towards * (apothem + 0.6), 0.3),
                "{towards}"
            );
        }
        // Whoever jumps high enough passes over it.
        let on_the_wall = centre + Vec2::X * apothem;
        assert!(city.push_out(on_the_wall, 0.3, 6.0).distance(on_the_wall) < 1e-3);
    }

    #[test]
    fn one_walks_around_a_fountain_between_its_bollards_and_around_a_pedestal() {
        use crate::fountain::{Basin, Bollards, Finial, Fountain, FountainSpec, Plan};
        use crate::statue::{Pose, Statue, StatueSpec};

        let mut parts = town_parts();
        let fountain = Fountain::new(FountainSpec {
            id: ElementId(79),
            name: None,
            centre: Vec2::new(0.0, -40.0),
            towards: Vec2::Y,
            plan: Plan::Sided(12),
            basins: vec![Basin {
                radius: 3.0,
                wall: 0.4,
                rim: 1.0,
            }],
            drums: Vec::new(),
            finial: Finial::Bare,
            spouts: None,
            bollards: Some(Bollards {
                count: 8,
                ring: 4.2,
                height: 0.75,
                radius: 0.12,
            }),
            colour: Colour::WHITE,
        })
        .expect("a fountain");
        let statue = Statue::new(StatueSpec {
            id: ElementId(80),
            name: None,
            centre: Vec2::new(0.0, -55.0),
            towards: Vec2::X,
            plinth: (3.0, 0.9),
            shaft: 2.2,
            cut: 0.5,
            cornice: (2.8, 0.9),
            pedestal: 4.7,
            figure: 3.0,
            pose: Pose::Seated,
            stone: Colour::WHITE,
            metal: Colour::WHITE,
        })
        .expect("a statue");
        let (middle, bollards) = (fountain.centre(), fountain.bollard_points());
        let foot = statue.centre();
        parts.monuments.push(Monument::Fountain(fountain));
        parts.monuments.push(Monument::Statue(statue));
        let city = City::new(parts).expect("a city");
        for towards in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
            // Not into the water, not through the pedestal; beside them, yes.
            assert!(!city.is_free(middle + towards * 2.7, 0.3), "{towards}");
            assert!(city.is_free(middle + towards * 3.6, 0.3), "{towards}");
            assert!(!city.is_free(foot + towards * 1.3, 0.3), "{towards}");
            assert!(city.is_free(foot + towards * 2.0, 0.3), "{towards}");
        }
        // A bollard stops; between two of them one passes.
        assert!(!city.is_free(bollards[0], 0.3));
        assert!(city.is_free(bollards[0].midpoint(bollards[1]), 0.3));
        // Whoever flies above the rim but below the top of the figure is still stopped.
        let wall = foot + Vec2::X * 1.3;
        assert!(city.push_out(wall, 0.3, 6.0).distance(wall) > 0.1);
    }

    #[test]
    fn a_design_drawn_outside_the_city_is_not_part_of_it() {
        let mut parts = town_parts();
        parts.inlays = vec![
            Inlay::ring(Vec2::new(0.0, -5.0), 4.0, 0.4).expect("a ring"),
            Inlay::ring(Vec2::new(9_000.0, 0.0), 4.0, 0.4).expect("a ring"),
        ];
        let city = City::new(parts).expect("a city");
        assert_eq!(city.inlays().len(), 1);
        assert_eq!(city.inlays()[0].middle(), Vec2::new(0.0, -5.0));
    }

    #[test]
    fn one_walks_and_stands_under_a_building_that_begins_above_the_heads() {
        // A room over the lane between the two houses, from wall to wall.
        let over_the_lane = |base: f32| {
            let mut parts = town_parts();
            parts.buildings.extend(Building::new(BuildingSpec {
                height: Some(9.0),
                base,
                ..BuildingSpec::new(
                    ElementId(3),
                    rectangle(-2.0, 0.0, 4.0, 10.0),
                    BuildingKind::House,
                )
            }));
            City::new(parts).expect("a town")
        };
        let in_the_lane = Vec2::new(0.0, 5.0);
        let open = over_the_lane(3.0);
        assert!(open.building_at(in_the_lane).is_some());
        assert!(open.is_free(in_the_lane, 0.3));
        assert_eq!(open.push_out(in_the_lane, 0.3, 0.0), in_the_lane);
        // The houses beside it are as closed as ever.
        assert!(!open.is_free(Vec2::new(-6.0, 5.0), 0.3));
        // A room that begins at the height of a table is a wall.
        let shut = over_the_lane(1.0);
        assert!(!shut.is_free(in_the_lane, 0.3));
        // Its walls push back who comes against them from the lane outside.
        let at_its_door = Vec2::new(0.0, -0.1);
        assert!(shut.push_out(at_its_door, 0.3, 0.0).distance(at_its_door) > 0.1);
        assert_eq!(open.push_out(at_its_door, 0.3, 0.0), at_its_door);
    }

    #[test]
    fn nothing_is_not_a_city() {
        let parts = CityParts {
            name: String::new(),
            origin: LatLon::new(0.0, 0.0).expect("valid"),
            buildings: vec![],
            streets: vec![],
            areas: vec![],
            barriers: vec![],
            shrubs: Vec::new(),
            props: vec![],
            places: vec![],
            monuments: vec![],
            marks: Vec::new(),
            inlays: Vec::new(),
            beds: Vec::new(),
            banks: Vec::new(),
            covers: Vec::new(),
            lights: Vec::new(),
            cables: Vec::new(),
            murals: Vec::new(),
            signs: Vec::new(),
            walkways: Vec::new(),
            tracks: Vec::new(),
            platforms: Vec::new(),
            terrain: Terrain::flat(),
            patinas: Vec::new(),
        };
        assert_eq!(City::new(parts), Err(CityError::Empty));
    }

    #[test]
    fn lines_are_painted_between_the_lanes_that_somebody_counted_or_that_meet() {
        let street = |width: f32| {
            Street::new(
                ElementId(1),
                vec![Vec2::ZERO, Vec2::new(80.0, 0.0)],
                StreetKind::Local,
                Some(width),
                None,
                None,
                false,
            )
            .expect("a street")
        };
        // Nobody counted: two cars pass on seven metres, not on four, and a
        // line keeps them apart only if they come from opposite sides.
        assert_eq!((street(7.0).lanes(), street(7.0).lined_lanes()), (2, 2));
        assert_eq!(street(4.0).lined_lanes(), 1);
        assert_eq!(street(7.0).with_traffic(None, true).lined_lanes(), 1);
        // Somebody counted: as many as that, one-way or not.
        assert_eq!(street(7.0).with_traffic(Some(2), true).lined_lanes(), 2);
        assert_eq!(street(11.0).with_traffic(Some(3), false).lined_lanes(), 3);
        // And where the map says no lines are painted, none.
        let bare = street(7.0).with_traffic(Some(2), false).unlined();
        assert_eq!((bare.lanes(), bare.lined_lanes()), (2, 1));
        // Nobody knows what lies beside a street until somebody says.
        assert_eq!(street(7.0).beside(), None);
        let beside = Beside::new(Vec::new(), Some(Paving::Sett)).ok();
        assert_eq!(
            street(7.0)
                .with_beside(beside)
                .beside()
                .and_then(Beside::rest),
            Some(Paving::Sett)
        );
    }

    #[test]
    fn buildings_and_streets_are_found_by_position() {
        let town = town();
        assert_eq!(
            town.building_at(Vec2::new(-5.0, 5.0)).map(Building::id),
            Some(ElementId(1))
        );
        assert_eq!(town.building_at(Vec2::new(0.0, 5.0)), None, "the lane");
        assert_eq!(
            town.street_near(Vec2::new(5.0, -3.0), 10.0)
                .and_then(Street::name),
            Some("Corso")
        );
        assert_eq!(town.street_near(Vec2::new(5.0, 100.0), 10.0), None);
        assert_eq!(
            town.place_near(Vec2::new(3.0, -4.0), 20.0)
                .map(|p| p.name.as_str()),
            Some("Piazza")
        );
        let (ahead, distance) = town
            .building_ahead(Vec2::new(0.0, -5.0), Vec2::new(0.6, 0.8), 50.0)
            .expect("house 2");
        assert_eq!(ahead.id(), ElementId(2));
        assert!((distance - 6.25).abs() < 1e-3, "{distance}");
        assert_eq!(
            town.building_ahead(Vec2::new(0.0, -5.0), -Vec2::Y, 50.0),
            None
        );
    }

    #[test]
    fn a_body_is_pushed_out_of_walls_and_kept_out_of_buildings() {
        const RADIUS: f32 = 0.3;
        let town = town();
        // Leaning on the east wall of house 1 (x = -2) from the lane.
        let leaning = town.push_out(Vec2::new(-1.9, 5.0), RADIUS, 0.0);
        assert!(
            (leaning.x + 1.7).abs() < 1e-4 && (leaning.y - 5.0).abs() < 1e-4,
            "{leaning}"
        );
        // A step into the wall ends outside, not inside.
        let stepped_in = town.push_out(Vec2::new(-2.3, 5.0), RADIUS, 0.0);
        assert!((stepped_in.x + 1.7).abs() < 1e-4, "{stepped_in}");
        // The middle of the lane is free; so is the corner once pushed.
        assert!(town.is_free(Vec2::new(0.0, 5.0), RADIUS));
        let corner = town.push_out(Vec2::new(-1.9, -0.1), RADIUS, 0.0);
        assert!(corner.distance(Vec2::new(-2.0, 0.0)) >= RADIUS - 1e-4);
        // The garden wall blocks from both sides, and can be flown over.
        assert!(town.push_out(Vec2::new(0.0, 19.9), RADIUS, 0.0).y < 19.71);
        assert!(town.push_out(Vec2::new(0.0, 20.1), RADIUS, 0.0).y > 20.29);
        assert_eq!(
            town.push_out(Vec2::new(0.0, 20.1), RADIUS, 3.0),
            Vec2::new(0.0, 20.1)
        );
        // A tree trunk is in the way too.
        assert!(!town.is_free(Vec2::new(-20.0, -5.0), RADIUS));
    }

    #[test]
    fn water_stops_people_except_on_the_bridge() {
        const RADIUS: f32 = 0.3;
        let town = town();
        // Walking east along the bank, away from the bridge: stopped at the water.
        let at_bank = town.push_out(Vec2::new(29.9, 30.0), RADIUS, 0.0);
        assert!(at_bank.x <= 29.7 + 1e-4, "{at_bank}");
        assert!(
            town.is_water(Vec2::new(40.0, 30.0)) && !town.is_free(Vec2::new(40.0, 30.0), RADIUS)
        );
        // On the bridge (y = -5, 6 m wide) one walks over the water...
        for x in [29.0, 30.0, 31.0, 40.0, 49.9, 51.0] {
            let on_deck = Vec2::new(x, -5.0);
            assert_eq!(town.push_out(on_deck, RADIUS, 0.0), on_deck, "x = {x}");
            assert!(!town.is_water(on_deck));
        }
        // ...but not off its side.
        let at_parapet = town.push_out(Vec2::new(40.0, -2.2), RADIUS, 0.0);
        assert!(at_parapet.y <= -2.3 + 1e-4, "{at_parapet}");
    }

    #[test]
    fn arrivals_land_on_free_ground() {
        let town = town();
        let arrival = town.arrival_point(0.3);
        assert!(town.is_free(arrival, 0.3) && arrival.distance(Vec2::new(0.0, -5.0)) < 1.0);
        // Asked for the inside of a house, one lands next to it.
        let rescued = town.free_point_near(Vec2::new(-6.0, 5.0), 0.3);
        assert!(town.is_free(rescued, 0.3) && rescued.distance(Vec2::new(-6.0, 5.0)) < 12.0);
        assert!(
            town.clearance(Vec2::new(0.0, 5.0), 5.0)
                .is_some_and(|d| (d - 2.0).abs() < 1e-4)
        );
    }
}
