//! Steps and platforms nothing else draws: somebody who saw them on a free
//! source writes them down with the corrections, under whatever element
//! they belong to, and they become floors of the city: drawn as slabs of
//! stone, and walked on.
//!
//! Under an element, a list called `scale` holds flights of steps: `da`
//! and `a` as `[latitude, longitude]` are the two ends of the lowest riser
//! (left and right for who stands below and looks up the steps), `gradini`
//! says how many steps, `pedata` how deep each is and `alzata` how high,
//! in metres. A list called `pavimenti` holds level floors: `contorno` is
//! a list of `[latitude, longitude]`, `quota` the height above the ground
//! in metres (or `mare`, the height above the sea, for floors that have to
//! meet each other whatever the ground does under them), `sotto` (only for a floor with air below: a footbridge, a
//! gallery) the height of its underside. Both take a `colore` (`#d8d2c4`),
//! what they are of when it is not stone (`"di": "metallo"`, `"mattone"`, `"legno"`, `"marmo"`, `"corten"`), and whatever
//! starts with `_` as a note for people.
//!
//! A list called `ringhiere` holds railings: `linea`, places along the edge
//! of a stair or of a floor, of these or of the map; where somebody looked, its `colore` and how many
//! wires (`cavi`) it has in place of the lower rail.
//!
//! One that cannot be read, or that nobody could walk on (a step higher
//! than a leg lifts), is left out and said in the report.

use std::collections::BTreeMap;

use glam::Vec2;
use rimini_domain::city::Colour;
use rimini_domain::floor::{Floor, PALE_STONE, RailLook, Top, Under, Walkway};
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::matter::Matter;
use rimini_domain::shape::{Polygon, Polyline};
use serde::Deserialize;

use crate::ImportError;
use crate::report::Report;
use crate::tags;

/// The word of the corrections under which flights of steps are listed.
pub(crate) const STEPS: &str = "scale";
/// The word of the corrections under which level floors are listed.
pub(crate) const FLOORS: &str = "pavimenti";
/// The word of the corrections under which the railings on them are listed.
pub(crate) const RAILS: &str = "ringhiere";
/// The lists of the corrections read here.
pub(crate) const LISTS: [&str; 3] = [STEPS, FLOORS, RAILS];
const NOWHERE: &str = "ringhiera che non sta su una scala o su un pavimento";

/// How high a floor is of which only the height above the sea is known, on
/// ground nobody surveyed.
const A_STEP: f32 = 0.15;
const UNREADABLE: &str = "scala o pavimento scritto in un modo che non si legge";
const UNWALKABLE: &str =
    "scala o pavimento su cui non si cammina (misure senza senso, gradini troppo alti)";

/// What somebody saw it is made of.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Made {
    #[default]
    Pietra,
    Metallo,
    Mattone,
    Legno,
    Marmo,
    Corten,
}

impl Made {
    fn matter(self) -> Matter {
        match self {
            Self::Pietra => Matter::Paving,
            Self::Metallo | Self::Corten => Matter::Iron,
            Self::Mattone => Matter::Brick,
            Self::Legno => Matter::Wood,
            Self::Marmo => Matter::Marble,
        }
    }

    /// The same floors, with the look of steel left to rust if that is what
    /// they are of.
    fn dress(self, floors: Walkway, tone: Colour) -> Walkway {
        if matches!(self, Self::Corten) {
            floors.looking(tone, Top::Rusted)
        } else {
            floors
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct Flight {
    da: [f64; 2],
    a: [f64; 2],
    gradini: u8,
    pedata: f32,
    alzata: f32,
    #[serde(default)]
    colore: Option<String>,
    #[serde(default)]
    di: Made,
}

#[derive(Debug, Clone, Deserialize)]
struct Level {
    contorno: Vec<[f64; 2]>,
    #[serde(default)]
    quota: Option<f32>,
    #[serde(default)]
    mare: Option<f32>,
    #[serde(default)]
    sotto: Option<f32>,
    #[serde(default)]
    colore: Option<String>,
    #[serde(default)]
    di: Made,
}

impl Level {
    /// How high it is above the ground under it: as somebody wrote it, or
    /// from its height above the sea. On ground nobody surveyed, where the
    /// sea says nothing, a step.
    fn height(&self, outline: &[Vec2], ground: Option<&dyn Fn(Vec2) -> f32>) -> Option<f32> {
        match (self.quota, self.mare) {
            (Some(height), None) => Some(height),
            (None, Some(level)) => {
                let Some(ground) = ground else {
                    return Some(A_STEP);
                };
                let at = Polygon::new(outline.iter().copied()).ok()?.interior_point();
                Some(level - ground(at))
            }
            _ => None,
        }
    }
}

/// A railing: a line on the plan, along the edge of steps and floors.
#[derive(Debug, Clone, Deserialize)]
struct Rail {
    linea: Vec<[f64; 2]>,
    /// Its colour, and how many wires it has in place of the lower rail.
    #[serde(default)]
    colore: Option<String>,
    #[serde(default)]
    cavi: Option<u8>,
}

#[derive(Debug, Clone)]
enum Entry {
    Rail(Rail),
    Flight(Flight),
    Level(Level),
}

/// What was written, element by element: each entry as read, or not.
#[derive(Debug, Clone, Default)]
pub(crate) struct Walkways(Vec<(String, Option<Entry>)>);

/// Reads the steps and the floors written with the corrections. Only a
/// file that is not what corrections are is an error; an entry that
/// cannot be read is kept as such, to be left out.
pub(crate) fn parse_walkways(bytes: &[u8]) -> Result<Walkways, ImportError> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_slice(bytes)
        .map_err(|source| ImportError::Corrections(source.to_string()))?;
    let mut found = Vec::new();
    for (element, known) in all {
        if element.starts_with('_') {
            continue;
        }
        for list in LISTS {
            let Some(written) = known.get(list) else {
                continue;
            };
            let Some(entries) = written.as_array() else {
                found.push((format!("{element} {list}"), None));
                continue;
            };
            for (index, entry) in entries.iter().enumerate() {
                let read = if list == STEPS {
                    serde_json::from_value(entry.clone())
                        .ok()
                        .map(Entry::Flight)
                } else if list == RAILS {
                    serde_json::from_value(entry.clone()).ok().map(Entry::Rail)
                } else {
                    serde_json::from_value(entry.clone()).ok().map(Entry::Level)
                };
                found.push((format!("{element} {list} {}", index + 1), read));
            }
        }
    }
    Ok(Walkways(found))
}

impl Walkways {
    /// The steps and the floors on the plan: those one can walk on. The
    /// others are left out and said in the report.
    /// `ground` is how high above the sea the ground is, where somebody
    /// surveyed it.
    pub(crate) fn on_the_plan(
        &self,
        projection: &Projection,
        ground: Option<&dyn Fn(Vec2) -> f32>,
        report: &mut Report,
    ) -> Vec<Walkway> {
        let plan = |[latitude, longitude]: [f64; 2]| {
            LatLon::new(latitude, longitude)
                .ok()
                .map(|place| projection.to_plan(place))
        };
        let tone = |colour: &Option<String>| {
            colour
                .as_deref()
                .and_then(crate::tags::colour)
                .unwrap_or(PALE_STONE)
        };
        let mut walkways = Vec::new();
        for (label, entry) in &self.0 {
            let built = match entry {
                None => {
                    report.leave_out(UNREADABLE, label);
                    report.walkways.1 += 1;
                    continue;
                }
                Some(Entry::Rail(_)) => continue,
                Some(Entry::Flight(flight)) => {
                    plan(flight.da).zip(plan(flight.a)).and_then(|foot| {
                        let size = (flight.pedata, flight.alzata);
                        let steps =
                            Walkway::steps(foot, flight.gradini, size, tone(&flight.colore));
                        steps.ok().map(|steps| steps.made_of(flight.di.matter()))
                    })
                }
                Some(Entry::Level(level)) => {
                    let outline: Option<Vec<Vec2>> =
                        level.contorno.iter().map(|&at| plan(at)).collect();
                    let under = level.sotto.map_or(Under::Solid, Under::Open);
                    outline
                        .and_then(|outline| {
                            let height = level.height(&outline, ground)?;
                            Floor::new(outline, height, under, level.di.matter()).ok()
                        })
                        .map(|floor| {
                            let tone = tone(&level.colore);
                            level.di.dress(Walkway::platform(floor.toned(tone)), tone)
                        })
                }
            };
            if let Some(walkway) = built {
                walkways.push(walkway);
                report.walkways.0 += 1;
            } else {
                report.leave_out(UNWALKABLE, label);
                report.walkways.1 += 1;
            }
        }
        walkways
    }

    /// Puts the railings that were written down on the steps and the floors
    /// they go along: on those of the map too, so after all are there.
    pub(crate) fn rail(
        &self,
        walkways: &mut [Walkway],
        projection: &Projection,
        report: &mut Report,
    ) {
        for (label, entry) in &self.0 {
            let Some(Entry::Rail(rail)) = entry else {
                continue;
            };
            let places = rail.linea.iter().filter_map(|&[latitude, longitude]| {
                let place = LatLon::new(latitude, longitude).ok()?;
                Some(projection.to_plan(place))
            });
            let colour = rail.colore.as_deref().and_then(tags::colour);
            let look = colour.map(|colour| RailLook {
                colour,
                wires: rail.cavi.unwrap_or(0),
            });
            let mut stands = false;
            if let Ok(line) = Polyline::new(places) {
                for walkway in &mut *walkways {
                    stands |= match look {
                        Some(look) => walkway.railed_as(&line, look),
                        None => walkway.railed(&line),
                    };
                }
            }
            if !stands {
                report.leave_out(NOWHERE, label);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::Colour;

    use super::*;

    /// A place `east` and `north` metres from the middle of Rimini, as the file writes it.
    fn place(east: f64, north: f64) -> String {
        let here = LatLon::RIMINI;
        let lat = here.lat() + north / 110_950.0;
        let lon = here.lon() + east / (111_320.0 * here.lat().to_radians().cos());
        format!("[{lat}, {lon}]")
    }

    fn built(text: &str) -> (Vec<Walkway>, Report) {
        let walkways = parse_walkways(text.as_bytes()).expect("corrections");
        let mut report = Report::default();
        let projection = Projection::around(LatLon::RIMINI);
        (walkways.on_the_plan(&projection, None, &mut report), report)
    }

    #[test]
    fn steps_and_floors_written_under_an_element_are_put_on_the_plan() {
        let text = format!(
            r##"{{"_cosa_e": "prova", "way/7": {{"height": 12,
                "scale": [{{"_nota": "viste in una foto", "da": {}, "a": {}, "gradini": 5,
                           "pedata": 0.32, "alzata": 0.16, "colore": "#806040"}}],
                "pavimenti": [{{"contorno": [{}, {}, {}, {}], "quota": 0.8, "di": "mattone"}},
                              {{"contorno": [{}, {}, {}], "quota": 4.0, "sotto": 3.7,
                                "di": "metallo"}}]}}}}"##,
            place(0.0, 0.0),
            place(4.0, 0.0),
            place(0.0, 1.6),
            place(4.0, 1.6),
            place(4.0, 6.0),
            place(0.0, 6.0),
            place(10.0, 0.0),
            place(14.0, 0.0),
            place(12.0, 3.0),
        );
        let (walkways, report) = built(&text);
        assert_eq!(report.walkways, (3, 0));
        assert_eq!(report.left_out_count(), 0);
        // Five steps climbing north from the line between the two ends.
        let steps = walkways[0].floors();
        assert_eq!(steps.len(), 5);
        assert_eq!(walkways[1].floors()[0].matter(), Matter::Brick);
        assert!(walkways[0].at().distance(Vec2::new(2.0, 0.0)) < 0.02);
        assert!((steps[4].height() - 0.8).abs() < 1e-5);
        assert!(steps[4].covers(Vec2::new(2.0, 1.5)) && !steps[4].covers(Vec2::new(2.0, 1.0)));
        assert!(steps[0].covers(Vec2::new(2.0, 0.1)) && !steps[0].covers(Vec2::new(2.0, -0.1)));
        assert_eq!(steps[0].tone(), Colour([0x80, 0x60, 0x40]));
        assert_eq!(steps[0].matter(), Matter::Paving);
        // The landing they climb to, and a slab with air below.
        let landing = &walkways[1].floors()[0];
        assert!((landing.height() - 0.8).abs() < 1e-6);
        assert!(landing.covers(Vec2::new(2.0, 3.0)) && !landing.covers(Vec2::new(2.0, 1.0)));
        assert_eq!(landing.tone(), PALE_STONE);
        assert_eq!(walkways[2].floors()[0].under(), Under::Open(3.7));
        assert_eq!(walkways[2].floors()[0].matter(), Matter::Iron);
    }

    #[test]
    fn floors_written_above_the_sea_meet_whatever_the_ground_does() {
        let square = |east: f64| {
            let corners =
                [(0.0, 0.0), (3.0, 0.0), (3.0, 3.0), (0.0, 3.0)].map(|(x, y)| place(east + x, y));
            format!("[{}]", corners.join(","))
        };
        let text = format!(
            r#"{{"way/7": {{"pavimenti": [{{"contorno": {}, "mare": 8.0}},
                {{"contorno": {}, "mare": 8.0}}, {{"contorno": {}, "mare": 8.0, "quota": 1}},
                {{"contorno": {}}}]}}}}"#,
            square(0.0),
            square(20.0),
            square(40.0),
            square(60.0),
        );
        let written = parse_walkways(text.as_bytes()).expect("corrections");
        let mut report = Report::default();
        let projection = Projection::around(LatLon::RIMINI);
        // The ground goes down a metre in twenty to the east.
        let ground = |at: Vec2| 7.5 - at.x * 0.05;
        let floors = written.on_the_plan(&projection, Some(&ground), &mut report);
        assert_eq!(floors.len(), 2);
        for floor in &floors {
            let top = floor.floors()[0].height() + ground(floor.at());
            assert!((top - 8.0).abs() < 1e-3, "{top}");
        }
        // Two heights, or none, are no height.
        assert_eq!(report.left_out[UNWALKABLE].len(), 2);
    }

    #[test]
    fn what_cannot_be_read_or_walked_on_is_left_out_and_said() {
        let text = format!(
            r#"{{"way/7": {{
                "scale": [{{"da": {a}, "a": {b}, "gradini": 3, "pedata": 0.3, "alzata": 0.45}},
                          {{"da": {a}, "a": {b}, "gradini": 3}},
                          {{"da": [99, 12], "a": {b}, "gradini": 3, "pedata": 0.3, "alzata": 0.15}}],
                "pavimenti": {{"quota": 1}}}},
               "way/8": {{"pavimenti": [{{"contorno": [{a}, {b}], "quota": 1}}]}}}}"#,
            a = place(0.0, 0.0),
            b = place(3.0, 0.0),
        );
        let (walkways, report) = built(&text);
        assert_eq!(walkways.len(), 0);
        assert_eq!(report.walkways, (0, 5));
        // Steps too high, no such latitude, an outline of two points.
        assert_eq!(report.left_out[UNWALKABLE].len(), 3);
        // A step without its measures, a list that is not one.
        assert_eq!(
            report.left_out[UNREADABLE],
            vec!["way/7 scale 2", "way/7 pavimenti"]
        );
        assert!(
            report
                .to_string()
                .contains("scale e pavimenti scritti a mano: 0 in piedi, 5 scartati")
        );
        // Only a file that is not corrections at all is an error.
        assert!(parse_walkways(b"[]").is_err());
        assert!(parse_walkways(br#"{"_nota": "vuoto"}"#).is_ok_and(|found| found.0.is_empty()));
    }

    #[test]
    fn a_railing_goes_on_the_steps_it_is_written_along_or_is_told_of() {
        let text = format!(
            r#"{{"way/7": {{"scale": [{{"da": {}, "a": {}, "gradini": 5, "pedata": 0.4, "alzata": 0.16}}],
                "ringhiere": [{{"linea": [{}, {}]}}, {{"linea": [{}, {}]}}]}}}}"#,
            place(0.0, 0.0),
            place(4.0, 0.0),
            place(0.1, 0.0),
            place(0.1, 2.0),
            place(30.0, 0.0),
            place(30.0, 2.0),
        );
        let written = parse_walkways(text.as_bytes()).expect("corrections");
        let mut report = Report::default();
        let projection = Projection::around(LatLon::RIMINI);
        let mut walkways = written.on_the_plan(&projection, None, &mut report);
        written.rail(&mut walkways, &projection, &mut report);
        assert_eq!(walkways.len(), 1);
        assert_eq!(walkways[0].rails().len(), 1);
        assert_eq!(report.left_out_count(), 1);
    }

    #[test]
    fn the_rest_of_the_corrections_still_reads_with_steps_among_them() {
        let text = format!(
            r#"{{"way/7": {{"height": 12, "scale": [{{"da": {}, "a": {}, "gradini": 2,
                "pedata": 0.3, "alzata": 0.15}}]}}}}"#,
            place(0.0, 0.0),
            place(3.0, 0.0),
        );
        let corrections = crate::raw::parse_corrections(text.as_bytes()).expect("corrections");
        assert_eq!(corrections["way/7"].len(), 1);
    }
}
