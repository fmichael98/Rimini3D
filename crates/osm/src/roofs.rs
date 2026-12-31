//! Roofs measured from the air.
//!
//! `scripts/tetti_dal_laser.py` fits simple forms (a terrace, one slope, two
//! slopes on a ridge, a slope from every side) to the heights the Region
//! measured over every building of the map and over every body the
//! buildings are cut into, and writes what it finds, roof by roof, in
//! `data/regione/tetti.json.gz` (see `docs/DATI.md`). Here that file is
//! read, and each roof the script believed is given to the building, or the
//! body, it was measured on.
//!
//! Which roof belongs to which building is told by **where** it is, not by a
//! name: the bodies of a block have no name in the map. A roof goes to the
//! footprint that has the same middle and the same area; if the bodies are
//! cut otherwise than when the script ran, the roof finds no footprint and
//! the building keeps the roof the rules give it.
//!
//! What is written wins: a shape in the map or in the corrections that is
//! not the measured one, a front with its own crown, a roof whose way is
//! written (`roof:direction`).

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};

use glam::Vec2;
use rimini_domain::city::{BuildingKind, BuildingSpec, ROOF_PITCH, RoofShape};
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::math::sin_cos;
use rimini_domain::roof::{RoofForm, RoofSurvey};
use rimini_domain::shape::Polygon;
use serde::Deserialize;

use crate::ImportError;
use crate::raw::{Tags, opened};
use crate::tags::get;

/// A roof is that of a footprint whose middle is no further than this from
/// where the roof was measured, in metres.
const SAME_PLACE: f32 = 1.5;
/// …and whose area differs by no more than this share.
const SAME_AREA: f32 = 0.1;
/// No roof was measured lower than this above the ground, or higher than
/// this, in metres.
const TOPS: (f32, f32) = (2.0, 150.0);
/// Side of a cell of the index, in degrees: a dozen metres.
const CELL: f64 = 1.0e-4;
/// The pitch of one slope whose way is written and whose angle is not.
const LEAN_PITCH: f32 = 0.2;

#[derive(Debug, Deserialize)]
struct File {
    /// For each building of the map (`way/123`), the roofs measured on it
    /// and on its bodies.
    #[serde(rename = "tetti")]
    roofs: BTreeMap<String, Vec<Record>>,
}

#[derive(Debug, Deserialize)]
struct Record {
    /// Latitude and longitude of the middle of the footprint.
    #[serde(rename = "centro")]
    centre: [f64; 2],
    /// Area of the footprint, in m².
    #[serde(default)]
    area: f32,
    /// Whether the script believes what it read.
    #[serde(default, rename = "misurato")]
    believed: bool,
    #[serde(default, rename = "forma")]
    form: Option<String>,
    #[serde(default, rename = "pendenza")]
    pitch: Option<f32>,
    /// Height of the top above the ground.
    #[serde(default, rename = "cima")]
    top: Option<f32>,
    /// The way the ridge runs, in degrees from north turning east.
    #[serde(default, rename = "colmo")]
    ridge: Option<f32>,
    /// Where the ridge sits across the roof.
    #[serde(default, rename = "sfalsato")]
    offset: Option<f32>,
    /// The way one slope comes down, in degrees from north turning east.
    #[serde(default, rename = "scende")]
    down: Option<f32>,
}

/// One roof the script measured and believed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Measured {
    at: LatLon,
    area: f32,
    /// How it lies.
    pub survey: RoofSurvey,
    /// Height of its top above the ground, in metres.
    pub top: f32,
}

/// The roofs measured from the air, to be asked by place.
#[derive(Debug, Default)]
pub(crate) struct Roofs {
    measured: Vec<Measured>,
    /// The roofs by the cell of the index their middle falls in.
    cells: HashMap<(i64, i64), Vec<usize>>,
    /// Roofs the script believed whose numbers make no roof.
    refused: usize,
    /// Roofs given to a building so far.
    laid: Cell<usize>,
}

/// A direction on the plan from degrees from north turning east.
pub(crate) fn towards(bearing: f32) -> Vec2 {
    let (east, north) = sin_cos(bearing.to_radians());
    Vec2::new(east, north)
}

impl Record {
    /// The roof this record tells, if its numbers make one.
    fn read(&self) -> Option<Measured> {
        let at = LatLon::new(self.centre[0], self.centre[1]).ok()?;
        let top = self
            .top
            .filter(|top| top.is_finite() && (TOPS.0..=TOPS.1).contains(top))?;
        if !(self.area.is_finite() && self.area > 0.0) {
            return None;
        }
        let pitch = self.pitch.unwrap_or(f32::NAN);
        let form = match self.form.as_deref()? {
            "piano" => RoofForm::Level,
            "falda" => RoofForm::Lean {
                down: towards(self.down?),
                pitch,
            },
            "due_falde" => RoofForm::Ridged {
                ridge: towards(self.ridge?),
                offset: self.offset.unwrap_or(0.0),
                pitch,
            },
            "padiglione" => RoofForm::Hipped { pitch },
            _ => return None,
        };
        Some(Measured {
            at,
            area: self.area,
            survey: RoofSurvey::new(form).ok()?,
            top,
        })
    }
}

impl Roofs {
    /// Reads the file the script writes, gzipped or not. A roof whose
    /// numbers make no sense is left out and counted; a file that is not
    /// the script's is an error.
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, ImportError> {
        let text = opened(bytes)?;
        let file: File = serde_json::from_slice(&text)
            .map_err(|problem| ImportError::Measures(format!("roofs: {problem}")))?;
        let mut roofs = Self::default();
        for record in file
            .roofs
            .values()
            .flatten()
            .filter(|record| record.believed)
        {
            match record.read() {
                Some(measured) => {
                    let cell = Self::cell(measured.at);
                    roofs
                        .cells
                        .entry(cell)
                        .or_default()
                        .push(roofs.measured.len());
                    roofs.measured.push(measured);
                }
                None => roofs.refused += 1,
            }
        }
        Ok(roofs)
    }

    fn cell(at: LatLon) -> (i64, i64) {
        (
            (at.lat() / CELL).floor() as i64,
            (at.lon() / CELL).floor() as i64,
        )
    }

    /// The roof measured on a footprint: the one whose middle and area are
    /// those of the footprint.
    pub(crate) fn over(
        &self,
        outline: &Polygon,
        yards: f32,
        projection: &Projection,
    ) -> Option<Measured> {
        let middle = outline.centroid();
        let area = outline.area() - yards;
        let (row, column) = Self::cell(projection.to_geo(middle));
        let mut nearest: Option<(f32, Measured)> = None;
        for cell in
            (-1..=1).flat_map(|north| (-1..=1).map(move |east| (row + north, column + east)))
        {
            for &index in self.cells.get(&cell).map_or(&[][..], Vec::as_slice) {
                let Some(measured) = self.measured.get(index) else {
                    continue;
                };
                let apart = projection.to_plan(measured.at).distance(middle);
                let same_area = (measured.area - area).abs() <= SAME_AREA * area.max(1.0);
                if apart <= SAME_PLACE
                    && same_area
                    && nearest.is_none_or(|(closest, _)| apart < closest)
                {
                    nearest = Some((apart, *measured));
                }
            }
        }
        nearest.map(|(_, measured)| measured)
    }

    /// How many roofs the file holds that can be believed, how many of them
    /// were given to a building, and how many were left out because their
    /// numbers make no roof.
    pub(crate) fn tally(&self) -> (usize, usize, usize) {
        (self.measured.len(), self.laid.get(), self.refused)
    }
}

/// Gives a building the roof measured on its footprint, if there is one and
/// nothing written says otherwise.
///
/// `written`: the shape the map (or a correction) gives the roof; a guess
/// made from the air (`spec.roof`) gives way to the measure, a written shape
/// does not. `height_from_the_air`: whether the height of the building is
/// one measured from the air too, so that the top the roof was measured at
/// replaces it.
pub(crate) fn lay(
    spec: &mut BuildingSpec,
    roofs: Option<&Roofs>,
    projection: &Projection,
    written: Option<RoofShape>,
    height_from_the_air: bool,
) {
    let Some(roofs) = roofs else {
        return;
    };
    // Towers, walls and canopies have forms of their own; a front somebody
    // measured keeps its crown; a roof whose way is written is known better.
    let own_form = matches!(
        spec.kind,
        BuildingKind::Tower | BuildingKind::Fortification | BuildingKind::Canopy
    );
    if own_form || spec.front.is_some() || spec.roof_survey.is_some() {
        return;
    }
    let Ok(outline) = Polygon::new(spec.outline.iter().copied()) else {
        return;
    };
    let yards: f32 = spec
        .courtyards
        .iter()
        .filter_map(|ring| Polygon::new(ring.iter().copied()).ok())
        .filter(|yard| outline.contains(yard.interior_point()))
        .map(|yard| yard.area())
        .sum();
    let Some(measured) = roofs.over(&outline, yards, projection) else {
        return;
    };
    let shape = measured.survey.shape();
    // A church is a nave under a ridge: of what was measured only a ridge is taken.
    if spec.kind == BuildingKind::Church && shape != RoofShape::Gabled {
        return;
    }
    if written.is_some_and(|written| written != shape) {
        return;
    }
    spec.roof = written;
    spec.roof_survey = Some(measured.survey);
    if height_from_the_air && spec.levels.is_none() && spec.eaves.is_none() {
        spec.height = Some(measured.top);
    }
    roofs.laid.set(roofs.laid.get() + 1);
}

/// The way a roof runs, where the map or a correction writes it
/// (`roof:direction`, in degrees from north turning east or as a point of
/// the compass: the way the roof faces, that is the way one slope comes
/// down, square to the ridge of two), with `roof:angle` in degrees if the
/// pitch is written too.
pub(crate) fn written(tags: &Tags, shape: Option<RoofShape>) -> Option<RoofSurvey> {
    let faces = get(tags, "roof:direction")?.trim();
    let bearing = match faces.to_ascii_uppercase().as_str() {
        "N" => 0.0,
        "NE" => 45.0,
        "E" => 90.0,
        "SE" => 135.0,
        "S" => 180.0,
        "SW" => 225.0,
        "W" => 270.0,
        "NW" => 315.0,
        _ => faces.parse::<f32>().ok()?,
    };
    let down = towards(bearing);
    let angle = get(tags, "roof:angle")
        .and_then(|angle| angle.trim().parse::<f32>().ok())
        .filter(|angle| angle.is_finite() && (1.0..=60.0).contains(angle))
        .map(|angle| {
            let (sine, cosine) = sin_cos(angle.to_radians());
            sine / cosine
        });
    let form = match shape? {
        RoofShape::Lean => RoofForm::Lean {
            down,
            pitch: angle.unwrap_or(LEAN_PITCH),
        },
        RoofShape::Gabled => RoofForm::Ridged {
            ridge: Vec2::new(-down.y, down.x),
            offset: 0.0,
            pitch: angle.unwrap_or(ROOF_PITCH),
        },
        RoofShape::Flat | RoofShape::Hipped | RoofShape::Pyramidal => return None,
    };
    RoofSurvey::new(form).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rimini_domain::city::ElementId;

    fn projection() -> Projection {
        Projection::around(LatLon::new(44.06, 12.568).expect("on Earth"))
    }

    /// A file with one roof at a point of the plan.
    fn file(at: Vec2, area: f32, rest: &str) -> String {
        let here = projection().to_geo(at);
        format!(
            r#"{{"tetti": {{"way/7": [{{"centro": [{}, {}], "area": {area}, {rest}}}]}}}}"#,
            here.lat(),
            here.lon()
        )
    }

    fn house(x: f32) -> BuildingSpec {
        // 8 m wide, 10 m deep: 80 m², its middle at (x + 4, 5).
        BuildingSpec::new(
            ElementId(7),
            vec![
                Vec2::new(x, 0.0),
                Vec2::new(x + 8.0, 0.0),
                Vec2::new(x + 8.0, 10.0),
                Vec2::new(x, 10.0),
            ],
            BuildingKind::House,
        )
    }

    const GABLE: &str = r#""misurato": true, "forma": "due_falde", "pendenza": 0.3, "cima": 9.5, "colmo": 0.0, "sfalsato": 0.2"#;

    fn laid(text: &str, mut spec: BuildingSpec, written: Option<RoofShape>) -> BuildingSpec {
        let roofs = Roofs::parse(text.as_bytes()).expect("the script's file");
        lay(&mut spec, Some(&roofs), &projection(), written, true);
        spec
    }

    #[test]
    fn a_roof_goes_to_the_footprint_with_its_middle_and_its_area() {
        let text = file(Vec2::new(4.0, 5.0), 80.0, GABLE);
        let roofed = laid(&text, house(0.0), None);
        let survey = roofed.roof_survey.expect("measured");
        // A ridge that runs north, a fifth of the way towards its left (west).
        match survey.form() {
            RoofForm::Ridged {
                ridge,
                offset,
                pitch,
            } => {
                assert!(ridge.distance(Vec2::Y) < 1e-3);
                assert!((offset - 0.2).abs() < 1e-6 && (pitch - 0.3).abs() < 1e-6);
            }
            other => panic!("not a ridge: {other:?}"),
        }
        // The height measured with the roof is that of the building.
        assert_eq!(roofed.height, Some(9.5));
        // The house next door, and a house twice as large on the same spot,
        // are not the one that was measured.
        assert!(laid(&text, house(8.0), None).roof_survey.is_none());
        let mut large = house(0.0);
        large.outline = vec![
            Vec2::new(-4.0, -3.0),
            Vec2::new(12.0, -3.0),
            Vec2::new(12.0, 13.0),
            Vec2::new(-4.0, 13.0),
        ];
        assert!(laid(&text, large, None).roof_survey.is_none());
    }

    #[test]
    fn what_is_written_wins_over_what_was_measured() {
        let text = file(Vec2::new(4.0, 5.0), 80.0, GABLE);
        // Another shape in the map: the measure is not taken.
        let mut hipped = house(0.0);
        hipped.roof = Some(RoofShape::Hipped);
        let kept = laid(&text, hipped, Some(RoofShape::Hipped));
        assert!(kept.roof_survey.is_none() && kept.roof == Some(RoofShape::Hipped));
        // A terrace guessed from the air is no writing: the measure replaces it.
        let mut guessed = house(0.0);
        guessed.roof = Some(RoofShape::Flat);
        let measured = laid(&text, guessed, None);
        assert!(measured.roof_survey.is_some() && measured.roof.is_none());
        // Floors somebody counted keep the height they give.
        let mut counted = house(0.0);
        counted.levels = Some(3);
        counted.height = Some(12.0);
        assert_eq!(laid(&text, counted, None).height, Some(12.0));
        // A tower keeps its spire.
        let mut tower = house(0.0);
        tower.kind = BuildingKind::Tower;
        assert!(laid(&text, tower, None).roof_survey.is_none());
        // A church takes a ridge and nothing else.
        let mut church = house(0.0);
        church.kind = BuildingKind::Church;
        assert!(laid(&text, church.clone(), None).roof_survey.is_some());
        let level = file(
            Vec2::new(4.0, 5.0),
            80.0,
            r#""misurato": true, "forma": "piano", "cima": 9.0"#,
        );
        assert!(laid(&level, church, None).roof_survey.is_none());
    }

    #[test]
    fn roofs_not_believed_are_skipped_and_roofs_that_make_no_sense_are_counted() {
        let doubtful = file(
            Vec2::new(4.0, 5.0),
            80.0,
            r#""misurato": false, "forma": "due_falde", "pendenza": 0.3, "cima": 9.5, "colmo": 0.0"#,
        );
        let roofs = Roofs::parse(doubtful.as_bytes()).expect("the script's file");
        assert_eq!(roofs.tally(), (0, 0, 0));
        for nonsense in [
            r#""misurato": true, "forma": "due_falde", "pendenza": 7.0, "cima": 9.5, "colmo": 0.0"#,
            r#""misurato": true, "forma": "due_falde", "pendenza": 0.3, "cima": 9.5"#,
            r#""misurato": true, "forma": "cupola", "pendenza": 0.3, "cima": 9.5"#,
            r#""misurato": true, "forma": "piano", "cima": 900.0"#,
            r#""misurato": true, "forma": "falda", "pendenza": 0.3, "cima": 9.5"#,
        ] {
            let text = file(Vec2::new(4.0, 5.0), 80.0, nonsense);
            let roofs = Roofs::parse(text.as_bytes()).expect("the script's file");
            assert_eq!(roofs.tally(), (0, 0, 1), "{nonsense}");
        }
        // A file of something else is an error, not an empty file.
        assert!(Roofs::parse(br#"{"altro": 3}"#).is_err());
        // Roofs given to buildings are counted.
        let text = file(Vec2::new(4.0, 5.0), 80.0, GABLE);
        let roofs = Roofs::parse(text.as_bytes()).expect("the script's file");
        let mut spec = house(0.0);
        lay(&mut spec, Some(&roofs), &projection(), None, true);
        assert_eq!(roofs.tally(), (1, 1, 0));
    }

    #[test]
    fn one_slope_comes_down_the_way_the_file_says() {
        let text = file(
            Vec2::new(4.0, 5.0),
            80.0,
            r#""misurato": true, "forma": "falda", "pendenza": 0.15, "cima": 4.0, "scende": 90.0"#,
        );
        let survey = laid(&text, house(0.0), None).roof_survey.expect("measured");
        match survey.form() {
            RoofForm::Lean { down, pitch } => {
                assert!(down.distance(Vec2::X) < 1e-3 && (pitch - 0.15).abs() < 1e-6);
            }
            other => panic!("not one slope: {other:?}"),
        }
    }

    #[test]
    fn the_way_a_roof_runs_can_be_written_with_the_words_of_the_map() {
        let tags = |pairs: &[(&str, &str)]| -> Tags {
            pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect()
        };
        // A gable that faces south-east: its ridge runs square to that.
        let gable =
            written(&tags(&[("roof:direction", "135")]), Some(RoofShape::Gabled)).expect("a roof");
        match gable.form() {
            RoofForm::Ridged { ridge, offset, .. } => {
                assert!(ridge.dot(towards(135.0)).abs() < 1e-4 && offset == 0.0);
            }
            other => panic!("not a ridge: {other:?}"),
        }
        // One slope down towards the west, at 10 degrees.
        let lean = written(
            &tags(&[("roof:direction", "w"), ("roof:angle", "10")]),
            Some(RoofShape::Lean),
        )
        .expect("a roof");
        match lean.form() {
            RoofForm::Lean { down, pitch } => {
                assert!(down.distance(-Vec2::X) < 1e-3 && (pitch - 0.1763).abs() < 1e-3);
            }
            other => panic!("not one slope: {other:?}"),
        }
        // A way that cannot be read, or a shape that has none, is no roof.
        assert!(
            written(
                &tags(&[("roof:direction", "laggiù")]),
                Some(RoofShape::Gabled)
            )
            .is_none()
        );
        assert!(written(&tags(&[("roof:direction", "90")]), Some(RoofShape::Hipped)).is_none());
        assert!(written(&tags(&[("roof:direction", "90")]), None).is_none());
    }
}
