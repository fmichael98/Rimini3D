//! Shores that are no walls: where the ground comes down to the water on its
//! own, grass and paths and all.
//!
//! The model takes every bank for a quay, level up to its edge: what an
//! aeroplane saw beside water is mostly the side of a wall (see
//! [`crate::terrain::lattice`]). Where somebody looked and there is no wall,
//! the corrections say so, under the element of the water, in a list called
//! `sponde_naturali`: `contorno` is a list of `[latitude, longitude]`
//! around the shore, a piece of the water taken in; whatever starts with
//! `_` is a note for people. Inside it the ground is as it was surveyed.
//!
//! The quays somebody measured along the same water are read with them
//! ([`crate::quays`]).

use std::collections::BTreeMap;

use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::shape::Polygon;
use serde::Deserialize;

use crate::ImportError;
use crate::quays::{self, Quays};
use crate::report::Report;

/// The word of the corrections under which these shores are listed.
pub(crate) const LIST: &str = "sponde_naturali";

const UNREADABLE: &str = "sponda naturale scritta in un modo che non si legge";

#[derive(Debug, Clone, Deserialize)]
struct Written {
    contorno: Vec<[f64; 2]>,
}

/// The shores somebody saw, element by element: each as read, or not; and
/// the quays somebody measured.
#[derive(Debug, Clone, Default)]
pub(crate) struct Shores {
    natural: Vec<(String, Option<Written>)>,
    pub(crate) quays: Quays,
}

/// Reads the shores written with the corrections. One that cannot be read is
/// kept as such, to be left out and said.
pub(crate) fn parse(bytes: &[u8]) -> Result<Shores, ImportError> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_slice(bytes)
        .map_err(|source| ImportError::Corrections(source.to_string()))?;
    let mut found = Vec::new();
    for (element, known) in all {
        let Some(list) = known.get(LIST) else {
            continue;
        };
        let entries = list.as_array().map_or(&[][..], Vec::as_slice);
        if entries.is_empty() {
            found.push((format!("{element} {LIST}"), None));
        }
        for (index, entry) in entries.iter().enumerate() {
            let read = serde_json::from_value(entry.clone()).ok();
            found.push((format!("{element} {LIST} {}", index + 1), read));
        }
    }
    Ok(Shores {
        natural: found,
        quays: quays::parse(bytes)?,
    })
}

impl Shores {
    /// The shores on the plan. One that is no outline is left out and said
    /// in the report.
    pub(crate) fn on_the_plan(&self, projection: &Projection, report: &mut Report) -> Vec<Polygon> {
        let mut shores = Vec::new();
        for (label, written) in &self.natural {
            let places = written.iter().flat_map(|written| &written.contorno);
            let outline: Option<Vec<_>> = places
                .map(|&[latitude, longitude]| {
                    let place = LatLon::new(latitude, longitude).ok()?;
                    Some(projection.to_plan(place))
                })
                .collect();
            match outline.and_then(|outline| Polygon::new(outline).ok()) {
                Some(shore) => shores.push(shore),
                None => report.leave_out(UNREADABLE, label),
            }
        }
        shores
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;

    #[test]
    fn a_shore_is_read_with_its_water_and_a_wrong_one_is_said() {
        let origin = LatLon::RIMINI;
        let projection = Projection::around(origin);
        let place = |x: f32, y: f32| {
            let place = projection.to_geo(Vec2::new(x, y));
            format!("[{}, {}]", place.lat(), place.lon())
        };
        let (a, b, c) = (place(0.0, 0.0), place(40.0, 0.0), place(40.0, 30.0));
        let written = format!(
            r#"{{"way/1": {{"sponde_naturali": [
                    {{"_nota": "prato", "contorno": [{a}, {b}, {c}]}},
                    {{"contorno": [{a}, {b}]}}, {{"contorno": "qui"}}]}},
                "way/2": {{"sponde_naturali": 3}}, "way/3": {{"width": 4}}}}"#
        );
        let mut report = Report::default();
        let shores = parse(written.as_bytes()).expect("corrections");
        let shores = shores.on_the_plan(&projection, &mut report);
        assert_eq!(shores.len(), 1);
        assert!(shores[0].contains(Vec2::new(30.0, 10.0)));
        assert!(!shores[0].contains(Vec2::new(10.0, 20.0)));
        assert_eq!(report.left_out[UNREADABLE].len(), 3);
        assert!(parse(b"[").is_err());
    }
}
