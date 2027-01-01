//! Driven adapter: reads an extract of OpenStreetMap and makes a validated
//! city of it.
//!
//! The extract is what the Overpass API answers to a query ending in
//! `out body geom;` (see `data/osm/` in the repository), as JSON, gzipped or
//! not. Whatever the map does not say (most heights, in Rimini) is filled in
//! by the domain and marked as estimated; whatever cannot be used is left out
//! and listed in the [`Report`]. Bad data never stop the import: only a file
//! that is not an extract at all, or one without buildings, is an error.
//!
//! The data are © OpenStreetMap contributors, under the Open Database
//! License: the game must say so wherever it shows them.

mod added;
mod basilica;
mod blocks;
mod canopy;
mod castle;
mod church;
mod convert;
mod decks;
mod drawn_bodies;
mod eaves;
mod elevation;
mod gate;
mod geometry;
mod heights;
mod houses;
mod lights;
mod loggia;
mod measures;
mod on_roofs;
mod passages;
mod patina;
mod pavings;
mod photo;
mod playhouse;
mod portico_ends;
mod quays;
mod railway;
mod raw;
mod report;
mod roofs;
mod ruin;
mod sections;
mod seen;
mod seen_roofs;
mod shores;
mod shrubs;
mod signs;
mod stairs;
mod street_things;
mod surface;
mod tags;
mod terrain;
mod tower;
mod trees;
mod volumes;
mod walkways;

use std::path::{Path, PathBuf};

use rimini_app::ports::{CitySource, SourceError, Stage};
use rimini_domain::city::{City, CityError};

pub use on_roofs::OnRoofCount;
pub use report::Report;
pub use signs::SignCount;
pub use trees::TreeCount;

/// A city read from an extract, with the account of the reading.
#[derive(Debug)]
pub struct Import {
    /// The city.
    pub city: City,
    /// What was found and what was left out.
    pub report: Report,
}

/// Why an extract could not become a city.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The file is not there, or cannot be read.
    #[error("cannot read {path}: {problem}")]
    File {
        /// The file.
        path: PathBuf,
        /// What the system said.
        problem: String,
    },
    /// It starts like a gzip archive but is not a whole one.
    #[error("the file looks gzipped but cannot be opened: {0}")]
    Packed(String),
    /// It is not the JSON the Overpass API writes.
    #[error("the file is not an Overpass JSON answer: {0}")]
    Format(String),
    /// The corrections are not what they should be.
    #[error("the corrections cannot be read: {0}")]
    Corrections(String),
    /// The measured heights are not what they should be.
    #[error("the measured heights cannot be read: {0}")]
    Measures(String),
    /// The designs of the pavings are not what they should be.
    #[error("the designs of the pavings cannot be read: {0}")]
    Pavings(String),
    /// The picture from the air is not what it should be.
    #[error("the picture from the air cannot be read: {0}")]
    Photo(String),
    /// The file of the trees is not what it should be.
    #[error("the trees cannot be read: {0}")]
    Trees(String),
    /// The file of what stands on the roofs is not what it should be.
    #[error("what stands on the roofs cannot be read: {0}")]
    OnRoofs(String),
    /// The file of the signs is not what it should be.
    #[error("the signs cannot be read: {0}")]
    Signs(String),
    /// Nothing to build a city around.
    #[error("the extract holds no buildings")]
    NoBuildings,
    /// The domain refused the result.
    #[error(transparent)]
    City(#[from] CityError),
}

/// What else is known about the place, besides the map: each of them a file
/// of the repository, gzipped or not.
#[derive(Debug, Clone, Copy, Default)]
pub struct Known<'a> {
    /// Corrections written by hand: they go on top of the map.
    pub corrections: Option<&'a [u8]>,
    /// Heights measured from the air, building by building: they go under
    /// the map, where it says nothing (see [`MEASURES_FILE`]).
    pub measures: Option<&'a [u8]>,
    /// Heights measured from the air, cell by cell: where they change, a
    /// building the map draws whole is cut into its bodies (see
    /// [`HEIGHTS_FILE`]).
    pub heights: Option<&'a [u8]>,
    /// The town photographed from the air: the colour of each roof, and
    /// whether it is tiles, where the map does not say (see [`PHOTO_FILE`]).
    pub photo: Option<Aerial<'a>>,
    /// The height of the bare ground, cell by cell: the terrain the city
    /// stands on, and the level of its water (see [`TERRAIN_FILE`]).
    pub terrain: Option<&'a [u8]>,
    /// The roofs measured from the air: which way each lies and how steep
    /// it is, where the heights tell (see [`ROOFS_FILE`]).
    pub roofs: Option<&'a [u8]>,
    /// What is drawn into the pavings with a paler stone, measured by hand
    /// on a picture from the air (see [`PAVINGS_FILE`]).
    pub pavings: Option<&'a [u8]>,
    /// The trees: what was measured of those of the map, and those the map
    /// does not have, seen from the air (see [`TREES_FILE`]).
    pub trees: Option<&'a [u8]>,
    /// What stands on the roofs: what was seen from the air, where somebody
    /// looked, and what to do elsewhere (see [`ON_ROOFS_FILE`]).
    pub on_roofs: Option<&'a [u8]>,
    /// The signs of the shops, the plates of the streets, the numbers of the
    /// doors (see [`SIGNS_FILE`]).
    pub signs: Option<&'a [u8]>,
}

/// A picture taken from the air and where it lies.
#[derive(Debug, Clone, Copy)]
pub struct Aerial<'a> {
    /// The picture: a colour JPEG running along meridians and parallels.
    pub picture: &'a [u8],
    /// Its frame: JSON with the longitudes `ovest` and `est` and the
    /// latitudes `nord` and `sud` of its sides.
    pub frame: &'a [u8],
}

/// Makes a city of an extract, with corrections on top if there are any.
pub fn read(extract: &[u8], corrections: Option<&[u8]>) -> Result<Import, ImportError> {
    read_with(
        extract,
        Known {
            corrections,
            ..Known::default()
        },
    )
}

/// Makes a city of an extract, with what else is known about the place.
pub fn read_with(extract: &[u8], known: Known) -> Result<Import, ImportError> {
    let document = raw::parse(extract)?;
    let corrections = known
        .corrections
        .map(raw::parse_corrections)
        .transpose()?
        .unwrap_or_default();
    let measures = known
        .measures
        .map(measures::parse_measures)
        .transpose()?
        .unwrap_or_default();
    let drawn = known
        .corrections
        .map(added::parse_drawn)
        .transpose()?
        .unwrap_or_default();
    let mut heights = known.heights.map(heights::Heights::parse).transpose()?;
    if let Some(heights) = &mut heights {
        drawn.towers().for_each(|tower| heights.forget(&tower));
    }
    let photo = known
        .photo
        .map(|aerial| photo::Photo::parse(aerial.picture, aerial.frame))
        .transpose()?;
    let ground = known.terrain.map(terrain::Survey::parse).transpose()?;
    let roofs = known.roofs.map(roofs::Roofs::parse).transpose()?;
    let bodies = known.corrections.map(drawn_bodies::parse).transpose()?;
    let air = convert::Air {
        heights: heights.as_ref(),
        photo: photo.as_ref(),
        ground: ground.as_ref(),
        roofs: roofs.as_ref(),
        bodies: bodies.as_ref(),
    };
    let pavings = known
        .pavings
        .map(pavings::parse_pavings)
        .transpose()?
        .unwrap_or_default();
    let trees = known
        .trees
        .map(trees::parse_trees)
        .transpose()?
        .unwrap_or_default();
    // The houses somebody told from the rest of their block are written
    // with the corrections, under the block they are part of.
    let houses = known
        .corrections
        .map(houses::parse_houses)
        .transpose()?
        .unwrap_or_default();
    // So are the steps and the platforms nothing else draws.
    let walkways = known
        .corrections
        .map(walkways::parse_walkways)
        .transpose()?
        .unwrap_or_default();
    let seen_roofs = known
        .corrections
        .map(seen_roofs::parse)
        .transpose()?
        .unwrap_or_default();
    let on_roofs = known
        .on_roofs
        .map(on_roofs::parse)
        .transpose()?
        .unwrap_or_default();
    let signs = known
        .signs
        .map(signs::parse)
        .transpose()?
        .unwrap_or_default();
    let shores = known
        .corrections
        .map(shores::parse)
        .transpose()?
        .unwrap_or_default();
    let written = convert::Written {
        corrections: &corrections,
        shores: &shores,
        pavings: &pavings,
        trees: &trees,
        houses: &houses,
        drawn: &drawn,
        walkways: &walkways,
        roofs: &seen_roofs,
        on_roofs: &on_roofs,
        signs: &signs,
    };
    let mut import = convert::convert(document, written, &measures, air)?;
    import.report.roofs_measured = roofs.as_ref().map(roofs::Roofs::tally).unwrap_or_default();
    Ok(import)
}

/// The name of the corrections file looked for next to an extract.
pub const CORRECTIONS_FILE: &str = "correzioni.json";

/// The name of the file with the designs of the pavings looked for next to
/// an extract.
pub const PAVINGS_FILE: &str = "pavimentazioni.json";

/// The name of the file of the trees looked for next to an extract: the
/// measures of the trees of the map and the trees the map does not have,
/// written by `scripts/alberi_regione.py`.
pub const TREES_FILE: &str = "alberi.json";

/// The name of the file of what stands on the roofs looked for next to an
/// extract: chimneys, dormers, skylights read on the picture from the air.
pub const ON_ROOFS_FILE: &str = "sui-tetti.json";

/// The name of the file of the signs looked for next to an extract: what is
/// written over the shops, at the corners of the streets, beside the doors.
pub const SIGNS_FILE: &str = "insegne.json";

/// Where the heights measured from the air, building by building, are looked
/// for from the folder of an extract: a file `scripts/istantanea_regione.py`
/// writes.
pub const MEASURES_FILE: &str = "../regione/edifici.json.gz";

/// Where the heights measured from the air, cell by cell, are looked for
/// from the folder of an extract: another file of the same script.
pub const HEIGHTS_FILE: &str = "../regione/altezze.json.gz";

/// Where the picture of the town from the air is looked for from the folder
/// of an extract, and the frame that says where it lies: two more files of
/// the same script.
pub const PHOTO_FILE: &str = "../regione/ortofoto.jpg";
/// See [`PHOTO_FILE`].
pub const PHOTO_FRAME_FILE: &str = "../regione/ortofoto.json";

/// Where the heights of the bare ground are looked for from the folder of an
/// extract: one more file of the same script.
pub const TERRAIN_FILE: &str = "../regione/terreno.json.gz";

/// Where the roofs measured from the air are looked for from the folder of
/// an extract: a file `scripts/tetti_dal_laser.py` writes.
pub const ROOFS_FILE: &str = "../regione/tetti.json.gz";

/// Makes a city of an extract in a file. A file called
/// [`CORRECTIONS_FILE`] in the same folder is applied on top, with the
/// designs of the pavings in [`PAVINGS_FILE`], the trees in [`TREES_FILE`],
/// what stands on the roofs in [`ON_ROOFS_FILE`] and the signs in
/// [`SIGNS_FILE`]; the measures
/// in [`MEASURES_FILE`] and [`HEIGHTS_FILE`], the picture in [`PHOTO_FILE`]
/// the ground in [`TERRAIN_FILE`] and the roofs in [`ROOFS_FILE`], if they
/// are there, underneath.
pub fn read_file(path: &Path) -> Result<Import, ImportError> {
    let load = |path: &Path| {
        std::fs::read(path).map_err(|source| ImportError::File {
            path: path.to_owned(),
            problem: source.to_string(),
        })
    };
    let beside = |name: &str| {
        let file = path.with_file_name(name);
        file.is_file().then(|| load(&file)).transpose()
    };
    let extract = load(path)?;
    let (corrections, measures, heights) = (
        beside(CORRECTIONS_FILE)?,
        beside(MEASURES_FILE)?,
        beside(HEIGHTS_FILE)?,
    );
    let (picture, frame) = (beside(PHOTO_FILE)?, beside(PHOTO_FRAME_FILE)?);
    let terrain = beside(TERRAIN_FILE)?;
    let roofs = beside(ROOFS_FILE)?;
    let pavings = beside(PAVINGS_FILE)?;
    let trees = beside(TREES_FILE)?;
    let on_roofs = beside(ON_ROOFS_FILE)?;
    let signs = beside(SIGNS_FILE)?;
    read_with(
        &extract,
        Known {
            corrections: corrections.as_deref(),
            measures: measures.as_deref(),
            heights: heights.as_deref(),
            photo: picture
                .as_deref()
                .zip(frame.as_deref())
                .map(|(picture, frame)| Aerial { picture, frame }),
            terrain: terrain.as_deref(),
            roofs: roofs.as_deref(),
            pavings: pavings.as_deref(),
            trees: trees.as_deref(),
            on_roofs: on_roofs.as_deref(),
            signs: signs.as_deref(),
        },
    )
}

/// The extract built into the program.
#[derive(Debug, Clone, Copy)]
pub struct Snapshot {
    /// The extract, gzipped or not.
    pub extract: &'static [u8],
    /// What else is known about the place.
    pub known: Known<'static>,
}

impl CitySource for Snapshot {
    fn load(&self, progress: &mut dyn FnMut(Stage)) -> Result<City, SourceError> {
        progress(Stage::Reading);
        read_with(self.extract, self.known)
            .map(|import| import.city)
            .map_err(|problem| SourceError(problem.to_string()))
    }
}

/// An extract in a file chosen by the player.
#[derive(Debug, Clone)]
pub struct ExtractFile(pub PathBuf);

impl CitySource for ExtractFile {
    fn load(&self, progress: &mut dyn FnMut(Stage)) -> Result<City, SourceError> {
        progress(Stage::Reading);
        read_file(&self.0)
            .map(|import| import.city)
            .map_err(|problem| SourceError(problem.to_string()))
    }
}
