//! Roofs somebody looked at on the picture from the air, one by one.
//!
//! The rules guess how a roof lies from its walls; on a picture where a
//! span of the hand is a dot one sees it. What is seen is written with the
//! corrections, under the element of the map it is on, in a list called
//! `tetti`: `dove` is a point of the roof (`[latitude, longitude]`), by
//! which the building is found however its block was cut; `forma` is `piano`
//! (a terrace), `capanna` (two slopes), `falda` (one) or `padiglione` (from
//! every side); `colmo` says which way the ridge of two slopes runs and
//! `scende` which way one slope comes down, in degrees from north turning
//! east; `manto` its colour, where it is not the one the rules read. The
//! pitch cannot be seen from above: it is the usual one.
//!
//! A roof written with the building it covers wins over one seen here.

use std::collections::BTreeMap;

use rimini_domain::city::{Building, Colour, ROOF_PITCH, RoofShape};
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::roof::{RoofForm, RoofSurvey};
use serde::Deserialize;

use crate::ImportError;
use crate::eaves::Standing;
use crate::report::Report;
use crate::roofs::towards;

/// The word of the corrections under which roofs are listed.
pub(crate) const LIST: &str = "tetti";

const UNREADABLE: &str = "tetto visto dall'alto scritto in un modo che non si legge";
const NOWHERE: &str = "tetto visto dall'alto dove non c'è un edificio, o ce n'è uno col suo tetto";

#[derive(Debug, Clone, Deserialize)]
struct Written {
    #[serde(rename = "dove")]
    at: [f64; 2],
    #[serde(rename = "forma")]
    form: String,
    #[serde(default, rename = "colmo")]
    ridge: Option<f32>,
    #[serde(default, rename = "scende")]
    down: Option<f32>,
    #[serde(default, rename = "manto")]
    colour: Option<String>,
}

/// A roof as it was seen.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    at: LatLon,
    survey: RoofSurvey,
    colour: Option<Colour>,
}

impl Written {
    fn read(&self) -> Option<Seen> {
        let form = match self.form.as_str() {
            "piano" => RoofForm::Level,
            "capanna" => {
                let ridge = towards(self.ridge?);
                RoofForm::Ridged {
                    ridge,
                    offset: 0.0,
                    pitch: ROOF_PITCH,
                }
            }
            "falda" => RoofForm::Lean {
                down: towards(self.down?),
                pitch: ROOF_PITCH * 0.5,
            },
            "padiglione" => RoofForm::Hipped { pitch: ROOF_PITCH },
            _ => return None,
        };
        let colour = match &self.colour {
            Some(text) => Some(crate::tags::colour(text)?),
            None => None,
        };
        Some(Seen {
            at: LatLon::new(self.at[0], self.at[1]).ok()?,
            survey: RoofSurvey::new(form).ok()?,
            colour,
        })
    }
}

/// The roofs somebody saw, element by element: each as read, or not.
#[derive(Debug, Clone, Default)]
pub(crate) struct SeenRoofs(Vec<(String, Option<Seen>)>);

/// Reads the roofs written with the corrections. One that cannot be read is
/// kept as such, to be left out and said.
pub(crate) fn parse(bytes: &[u8]) -> Result<SeenRoofs, ImportError> {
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
            let read = serde_json::from_value::<Written>(entry.clone())
                .ok()
                .and_then(|written| written.read());
            found.push((format!("{element} {LIST} {}", index + 1), read));
        }
    }
    Ok(SeenRoofs(found))
}

impl SeenRoofs {
    /// Gives each roof to the building that stands where it was seen.
    pub(crate) fn lay(
        &self,
        standing: &mut [Standing],
        projection: &Projection,
        report: &mut Report,
    ) {
        for (label, seen) in &self.0 {
            let Some(seen) = seen else {
                report.leave_out(UNREADABLE, label);
                continue;
            };
            let at = projection.to_plan(seen.at);
            let under = standing.iter_mut().find(|one| {
                Building::new(one.spec.clone()).is_ok_and(|building| {
                    building.outline().bounds().contains(at) && building.covers(at)
                })
            });
            let Some(one) =
                under.filter(|one| one.spec.front.is_none() && one.spec.roof_height.is_none())
            else {
                // Off this extract there is nothing to say.
                if standing.iter().any(|one| {
                    one.spec
                        .outline
                        .iter()
                        .any(|point| point.distance(at) < 60.0)
                }) {
                    report.leave_out(NOWHERE, label);
                }
                continue;
            };
            let level = seen.survey.shape() == RoofShape::Flat;
            one.spec.roof = level.then_some(RoofShape::Flat);
            one.spec.roof_survey = Some(seen.survey);
            one.spec.roof_colour = seen.colour.or(one.spec.roof_colour);
            report.roofs_by_eye += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use rimini_domain::city::{BuildingKind, BuildingSpec, ElementId};

    use super::*;
    use crate::eaves::Said;

    #[test]
    fn a_roof_seen_from_above_goes_to_the_building_under_it() {
        let projection = Projection::around(LatLon::RIMINI);
        let place = |x: f32, y: f32| {
            let at = projection.to_geo(Vec2::new(x, y));
            format!("[{}, {}]", at.lat(), at.lon())
        };
        let text = format!(
            r##"{{"_cosa": "prova", "way/1": {{"tetti": [
                {{"_nota": "si vede", "dove": {}, "forma": "capanna", "colmo": 90}},
                {{"dove": {}, "forma": "piano", "manto": "#5a7d62"}},
                {{"dove": {}, "forma": "capanna"}},
                {{"dove": {}, "forma": "padiglione"}}]}}}}"##,
            place(5.0, 5.0),
            place(25.0, 5.0),
            place(5.0, 5.0),
            place(15.0, 5.0),
        );
        let house = |west: f32| {
            let ring = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
                .map(|(x, y)| Vec2::new(west + x, y))
                .to_vec();
            Standing {
                spec: BuildingSpec::new(ElementId(west as u64), ring, BuildingKind::House),
                height: Said::ByTheAir,
            }
        };
        let mut standing = vec![house(0.0), house(20.0)];
        let mut report = Report::default();
        parse(text.as_bytes())
            .expect("corrections")
            .lay(&mut standing, &projection, &mut report);
        // The ridge runs east; the other is a green terrace; a gable with no
        // ridge says nothing, and between the houses there is no roof.
        assert_eq!(report.roofs_by_eye, 2);
        assert!(matches!(
            standing[0].spec.roof_survey.map(|survey| survey.form()),
            Some(RoofForm::Ridged { ridge, .. }) if ridge.x.abs() > 0.99
        ));
        assert_eq!(standing[1].spec.roof, Some(RoofShape::Flat));
        assert_eq!(
            standing[1].spec.roof_colour,
            Some(Colour([0x5a, 0x7d, 0x62]))
        );
        assert_eq!(report.left_out.values().map(Vec::len).sum::<usize>(), 2);
    }
}
