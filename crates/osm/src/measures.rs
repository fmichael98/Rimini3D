//! Heights measured from the air, building by building.
//!
//! `scripts/istantanea_regione.py` writes, for every building of the map,
//! how much of its footprint is lower than a few heights, out of the
//! elevation models of the Region (a laser survey where it reaches, an older
//! and coarser model elsewhere; see `docs/DATI.md`). Here those numbers
//! become what the map itself could have said: a `height` tag, and a flat
//! roof where the survey sees one.
//!
//! They go *under* the tags of the map and under the corrections: what
//! somebody wrote wins over what an aeroplane saw.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::ImportError;
use crate::raw::{Tags, opened};

/// Lower than this, what stands on a footprint is not a building one walks
/// past: a yard, a shed, a ruin. Its height stays a guess.
const LOWEST: f32 = 2.5;
/// Where a fine survey sees less than this, in metres, nothing stands: cars,
/// a bush, a low wall.
const NOTHING: f32 = 1.5;
/// Cells narrower than this, in metres, see a roof as it is.
const FINE_CELL: f32 = 1.5;
/// A coarse model rounds the ridges off: this much is given back, in metres.
const ROUNDED_OFF: f32 = 0.4;
/// Footprints with fewer cells than this are too small for the numbers to
/// mean much: for a fine survey, and for a coarse one.
const FEWEST_CELLS: (u32, u32) = (12, 40);
/// The tag of a roof a fine survey found level: not a shape somebody wrote,
/// so it gives way to the slopes measured on it and to the tiles seen on it.
pub(crate) const LEVEL_TOP: &str = "roof:level";
/// On a flat roof the upper half of the footprint is all within this of one
/// height, in metres.
const FLAT_WITHIN: f32 = 0.6;

#[derive(Debug, Deserialize)]
struct File {
    /// The surface models the measures come from, finest first.
    #[serde(default, rename = "modelli")]
    models: Vec<Model>,
    #[serde(rename = "edifici")]
    buildings: BTreeMap<String, Measure>,
}

#[derive(Debug, Deserialize)]
struct Model {
    #[serde(default, rename = "cella_m")]
    cell: Option<f32>,
}

/// One building: how many cells of the model fall in its footprint, which
/// model, and the heights above the ground below which half and nine tenths
/// of them are.
#[derive(Debug, Clone, Copy, Deserialize)]
struct Measure {
    #[serde(rename = "celle")]
    cells: u32,
    #[serde(default, rename = "modello")]
    model: usize,
    p50: f32,
    /// Missing in the older files.
    #[serde(default)]
    p70: Option<f32>,
    p90: f32,
}

impl Measure {
    /// What the measure says, as tags; nothing if it says too little.
    fn tags(&self, fine: bool) -> Option<Tags> {
        let fewest = if fine { FEWEST_CELLS.0 } else { FEWEST_CELLS.1 };
        if self.cells < fewest
            || !(self.p50.is_finite() && self.p90.is_finite())
            || self.p90 < LOWEST
            // Seen by a fine survey, a footprint with nothing on seven tenths
            // of it is a building newer than the survey: what stands on the
            // rest is a tree, or the house next door.
            || (fine && self.p70.is_some_and(|upper| upper < NOTHING))
        {
            return None;
        }
        // Nine tenths of the footprint are lower than this: the top of the
        // roof, without the chimney and the aerial.
        let height = self.p90 + if fine { 0.0 } else { ROUNDED_OFF };
        let mut tags = Tags::new();
        tags.insert("height".to_owned(), format!("{height:.1}"));
        if fine && self.p50 >= LOWEST && self.p90 - self.p50 < FLAT_WITHIN {
            tags.insert(LEVEL_TOP.to_owned(), "yes".to_owned());
        }
        Some(tags)
    }
}

/// What the surveys say of the buildings, as tags by element (`way/123`).
pub(crate) type Measures = BTreeMap<String, Tags>;

/// Reads the measures (gzipped or not).
pub(crate) fn parse_measures(bytes: &[u8]) -> Result<Measures, ImportError> {
    let text = opened(bytes)?;
    let file: File = serde_json::from_slice(&text)
        .map_err(|source| ImportError::Measures(source.to_string()))?;
    let fine = |measure: &Measure| {
        file.models
            .get(measure.model)
            .and_then(|model| model.cell)
            .is_some_and(|cell| cell <= FINE_CELL)
    };
    Ok(file
        .buildings
        .iter()
        .filter_map(|(element, measure)| Some((element.clone(), measure.tags(fine(measure))?)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"{
        "fonte": "prova",
        "modelli": [{"nome": "laser", "cella_m": 1.0}, {"nome": "vecchio", "cella_m": 2}],
        "edifici": {
            "way/1": {"suolo": 4.1, "celle": 120, "modello": 0, "p10": 0.5, "p30": 9.0, "p50": 9.8, "p70": 10.9, "p90": 12.3, "p97": 12.9},
            "way/2": {"suolo": 4.0, "celle": 300, "modello": 0, "p10": 14.8, "p30": 15.0, "p50": 15.1, "p70": 15.2, "p90": 15.3, "p97": 17.0},
            "way/3": {"suolo": 5.2, "celle": 90, "modello": 1, "p10": 1.0, "p30": 6.0, "p50": 8.9, "p70": 9.6, "p90": 10.0, "p97": 10.4},
            "way/4": {"suolo": 5.0, "celle": 80, "modello": 1, "p10": 0.0, "p30": 0.1, "p50": 0.3, "p70": 0.8, "p90": 1.9, "p97": 2.2},
            "way/5": {"suolo": 5.0, "celle": 28, "modello": 1, "p10": 0.9, "p30": 1.3, "p50": 1.7, "p70": 2.1, "p90": 5.7, "p97": 6.2},
            "relation/6": {"suolo": 5.0, "celle": 14, "modello": 0, "p10": 2.9, "p30": 3.0, "p50": 3.0, "p70": 3.1, "p90": 3.1, "p97": 3.1},
            "way/7": {"suolo": 5.0, "celle": 300, "modello": 0, "p10": 0.0, "p30": 0.0, "p50": 0.0, "p70": 1.0, "p90": 6.9, "p97": 8.3},
            "way/8": {"suolo": 5.0, "celle": 300, "modello": 1, "p10": 0.9, "p30": 1.1, "p50": 1.4, "p70": 2.0, "p90": 6.9, "p97": 8.3}
        }
    }"#;

    #[test]
    fn a_measure_becomes_the_height_the_map_did_not_give() {
        let measures = parse_measures(FILE.as_bytes()).expect("measures");
        let tag = |element: &str, key: &str| {
            measures
                .get(element)
                .and_then(|tags| tags.get(key))
                .map(String::as_str)
        };
        // A pitched roof seen by the laser: its top, as it is.
        assert_eq!(
            (tag("way/1", "height"), tag("way/1", LEVEL_TOP)),
            (Some("12.3"), None)
        );
        // A roof all at one height is flat.
        assert_eq!(
            (tag("way/2", "height"), tag("way/2", LEVEL_TOP)),
            (Some("15.3"), Some("yes"))
        );
        // The coarse model rounds the ridge off (a little is given back) and cannot tell a flat roof.
        assert_eq!(
            (tag("way/3", "height"), tag("way/3", LEVEL_TOP)),
            (Some("10.4"), None)
        );
        // Small things count too, where the survey is fine.
        assert_eq!(
            (tag("relation/6", "height"), tag("relation/6", LEVEL_TOP)),
            (Some("3.1"), Some("yes"))
        );
    }

    #[test]
    fn a_measure_that_says_too_little_is_left_out() {
        let measures = parse_measures(FILE.as_bytes()).expect("measures");
        // Nothing worth the name stands there; too few cells of a coarse model.
        assert!(!measures.contains_key("way/4") && !measures.contains_key("way/5"));
        // A fine survey sees where nothing stood yet; a coarse one is not so sure.
        assert!(!measures.contains_key("way/7") && measures.contains_key("way/8"));
        assert_eq!(measures.len(), 5);
    }

    #[test]
    fn measures_are_read_gzipped_too_and_a_wrong_file_is_refused() {
        use std::io::Write as _;
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        packed.write_all(FILE.as_bytes()).expect("written");
        let packed = packed.finish().expect("packed");
        assert_eq!(parse_measures(&packed).expect("measures").len(), 5);
        assert!(matches!(
            parse_measures(b"{\"edifici\": []}"),
            Err(ImportError::Measures(_))
        ));
        assert!(matches!(
            parse_measures(b"non json"),
            Err(ImportError::Measures(_))
        ));
    }
}
