//! What stands on the roofs, as somebody saw it on the picture from the air
//! ([`crate::ON_ROOFS_FILE`]), and what is put where nobody could look.
//!
//! On a picture where a span of the hand is a dot a chimney is four dots and
//! a shadow. The file lists what was read, one thing a line, under `visti`:
//! `cosa` says what (`comignolo`, `canna`, `abbaino`, `lucernario`, `pannelli`,
//! `altana`, `terrazzino`, `torrino`, `impianto`), `dove` where its middle
//! is on the map (`[latitude, longitude]`), `largo` and `profondo` its sides
//! in metres, `alto` how far it rises above the tiles, `verso` the way it
//! looks in degrees from north turning east (without it, square to the walls
//! of its building), `colore` its colour, `cappello` (`lastra`, `coppi`,
//! `aperto`), `tetto` (`capanna`, `falda`) and `bordo` (`ringhiera`,
//! `parapetto`) how it is made, where somebody saw it.
//!
//! `zone` are the parts of the town somebody looked at from end to end: there
//! a bare roof is bare. Outside, if `altrove` is `stimati`, the roofs of
//! tiles get the chimneys such a roof usually has
//! ([`usual_stacks`]), marked as what they are: a guess.

use glam::Vec2;
use rimini_domain::city::{Building, Colour};
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::math::sin_cos;
use rimini_domain::on_roof::{
    Cap, DormerRoof, Edge, Known, OnRoofError, OnRoofKind, OnRoofSpec, usual_stacks,
};
use serde::Deserialize;

use crate::ImportError;
use crate::report::Report;

const UNREADABLE: &str = "cosa vista su un tetto scritta in un modo che non si legge";
const NOWHERE: &str = "cosa vista su un tetto dove non c'è un edificio";
const OFF: &str = "cosa vista su un tetto che sporge dal suo edificio";
const TAKEN: &str = "cosa vista su un tetto al posto di un'altra";
const SENSELESS: &str = "cosa vista su un tetto dalle misure senza senso";

/// The map and the picture agree to about half a metre: what comes out over
/// the edge of its roof is moved in by no more than this, in metres.
const NUDGE: f32 = 0.6;
/// How far from a point there must be no building for the point to be off
/// the extract.
const AROUND: f32 = 60.0;

/// The file, as it is written. What begins with `_` is for who reads it.
#[derive(Debug, Clone, Default, Deserialize)]
struct File {
    #[serde(default, rename = "zone")]
    zones: Vec<WrittenZone>,
    #[serde(default, rename = "altrove")]
    elsewhere: Elsewhere,
    #[serde(default, rename = "visti")]
    seen: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
struct WrittenZone {
    #[serde(rename = "centro")]
    middle: [f64; 2],
    #[serde(rename = "raggio")]
    radius: f32,
}

/// What to put on the roofs nobody could look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Elsewhere {
    /// Nothing.
    #[default]
    #[serde(rename = "niente")]
    Nothing,
    /// The chimneys such roofs usually have.
    #[serde(rename = "stimati")]
    Estimated,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    #[serde(rename = "cosa")]
    what: String,
    #[serde(rename = "dove")]
    at: [f64; 2],
    #[serde(rename = "largo")]
    wide: f32,
    #[serde(default, rename = "profondo")]
    deep: Option<f32>,
    #[serde(default, rename = "alto")]
    rises: Option<f32>,
    #[serde(default, rename = "verso")]
    towards: Option<f32>,
    #[serde(default, rename = "colore")]
    colour: Option<String>,
    #[serde(default, rename = "cappello")]
    cap: Option<String>,
    #[serde(default, rename = "tetto")]
    roof: Option<String>,
    #[serde(default, rename = "bordo")]
    edge: Option<String>,
    #[serde(default, rename = "_nota")]
    _note: Option<String>,
}

/// A thing as it was seen: where it is on Earth, and the rest of it (its
/// place on the plan and, unless it was told, the way it looks are not
/// known until the map is there).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    at: LatLon,
    turned: bool,
    spec: OnRoofSpec,
}

/// The cap of a chimney nobody wrote: from above one sees nothing else of
/// it, so its colour tells. Red is tiles; anything paler is a slab or, one
/// time in three, a bare crown: which one, the place it stands in says.
fn cap_of(colour: Option<Colour>, at: [f64; 2]) -> Cap {
    const REDDER: u8 = 34;
    let red = colour.is_some_and(|Colour([red, _, blue])| red.saturating_sub(blue) > REDDER);
    if red {
        Cap::Tiles
    } else if (at[0] * 1e6).rem_euclid(3.0) < 1.0 {
        Cap::Open
    } else {
        Cap::Slab
    }
}

impl Written {
    fn kind(&self, colour: Option<Colour>) -> Option<OnRoofKind> {
        let rises = self.rises.filter(|rises| rises.is_finite());
        let cap = match self.cap.as_deref() {
            None => cap_of(colour, self.at),
            Some("lastra") => Cap::Slab,
            Some("coppi") => Cap::Tiles,
            Some("aperto") => Cap::Open,
            Some(_) => return None,
        };
        let roof = match self.roof.as_deref() {
            None | Some("capanna") => DormerRoof::Gabled,
            Some("falda") => DormerRoof::Lean,
            Some(_) => return None,
        };
        let edge = match self.edge.as_deref() {
            None | Some("ringhiera") => Edge::Railing,
            Some("parapetto") => Edge::Parapet,
            Some(_) => return None,
        };
        Some(match self.what.as_str() {
            "comignolo" => OnRoofKind::Chimney { rises: rises?, cap },
            "canna" => OnRoofKind::Flue { rises: rises? },
            "abbaino" => OnRoofKind::Dormer {
                rises: rises?,
                roof,
            },
            "lucernario" => OnRoofKind::Skylight,
            "pannelli" => OnRoofKind::Panels,
            "altana" => OnRoofKind::Deck {
                rises: rises?,
                edge,
            },
            "terrazzino" => OnRoofKind::Pocket,
            "torrino" => OnRoofKind::Hut { rises: rises? },
            "impianto" => OnRoofKind::Plant { rises: rises? },
            _ => return None,
        })
    }

    fn read(&self) -> Option<Seen> {
        let colour = match &self.colour {
            Some(text) => Some(crate::tags::colour(text)?),
            None => None,
        };
        let (east, north) = sin_cos(self.towards.unwrap_or_default().to_radians());
        Some(Seen {
            at: LatLon::new(self.at[0], self.at[1]).ok()?,
            turned: self.towards.is_some(),
            spec: OnRoofSpec {
                kind: self.kind(colour)?,
                at: Vec2::ZERO,
                towards: Vec2::new(east, north),
                wide: self.wide,
                deep: self.deep.unwrap_or(self.wide),
                colour,
                known: Known::Seen,
            },
        })
    }
}

/// What the file says, each thing as read, or not.
#[derive(Debug, Clone, Default)]
pub(crate) struct OnRoofs {
    zones: Vec<(LatLon, f32)>,
    elsewhere: Elsewhere,
    seen: Vec<Option<Seen>>,
}

/// How many things stand on the roofs: those seen there, and those put
/// where one usually is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OnRoofCount {
    /// Seen from the air.
    pub seen: usize,
    /// Put by the rule.
    pub estimated: usize,
}

/// Reads the file. A thing that cannot be read is kept as such, to be left
/// out and said.
pub(crate) fn parse(bytes: &[u8]) -> Result<OnRoofs, ImportError> {
    let file: File =
        serde_json::from_slice(bytes).map_err(|source| ImportError::OnRoofs(source.to_string()))?;
    let zones = file
        .zones
        .iter()
        .map(|zone| {
            LatLon::new(zone.middle[0], zone.middle[1])
                .ok()
                .filter(|_| zone.radius.is_finite() && zone.radius > 0.0)
                .map(|middle| (middle, zone.radius))
                .ok_or_else(|| ImportError::OnRoofs("una zona che non è un posto".to_owned()))
        })
        .collect::<Result<_, _>>()?;
    let read = |entry: serde_json::Value| {
        serde_json::from_value::<Written>(entry)
            .ok()
            .and_then(|written| written.read())
    };
    Ok(OnRoofs {
        zones,
        elsewhere: file.elsewhere,
        seen: file.seen.into_iter().map(read).collect(),
    })
}

/// Puts a thing on a building; one the edge of its roof cuts is moved
/// inwards, as far as the map and the picture may disagree.
fn put(building: &mut Building, spec: OnRoofSpec) -> Result<(), OnRoofError> {
    let first = building.put_on_roof(spec);
    if first != Err(OnRoofError::OffTheRoof) {
        return first;
    }
    let inwards = |step: u8| {
        let by = NUDGE * f32::from(step) / 4.0;
        [
            spec.towards,
            -spec.towards,
            spec.towards.perp(),
            -spec.towards.perp(),
            spec.towards + spec.towards.perp(),
            spec.towards - spec.towards.perp(),
            -spec.towards - spec.towards.perp(),
            spec.towards.perp() - spec.towards,
        ]
        .map(|way| spec.at + way.normalize_or_zero() * by)
    };
    (1..=4)
        .flat_map(inwards)
        .map(|at| building.put_on_roof(OnRoofSpec { at, ..spec }))
        .find(Result::is_ok)
        .unwrap_or(first)
}

/// Whether somebody measured the building by hand: what is on its roof is
/// then only what somebody saw.
fn measured(building: &Building) -> bool {
    building.front().is_some()
        || building.elevation().is_some()
        || building.playhouse().is_some()
        || building.loggia().is_some()
        || building.church().is_some()
        || building.basilica().is_some()
        || building.seen().is_some()
}

impl OnRoofs {
    /// Puts everything on its roof: first what was seen, then, where nobody
    /// looked, what is usual.
    pub(crate) fn lay(
        &self,
        buildings: &mut [Building],
        projection: &Projection,
        report: &mut Report,
    ) {
        for (index, seen) in self.seen.iter().enumerate() {
            let label = format!("visti {}", index + 1);
            let Some(seen) = seen else {
                report.leave_out(UNREADABLE, &label);
                continue;
            };
            let at = projection.to_plan(seen.at);
            // Over a passage two buildings could cover it: the higher.
            let under = buildings
                .iter_mut()
                .filter(|one| one.outline().bounds().contains(at) && one.covers(at))
                .max_by(|one, other| one.eaves().total_cmp(&other.eaves()));
            let Some(building) = under else {
                let near = |one: &Building| one.outline().bounds().grown(AROUND).contains(at);
                if buildings.iter().any(near) {
                    report.leave_out(NOWHERE, &label);
                }
                continue;
            };
            let axis = building.outline().oriented_box().axis;
            let towards = if seen.turned { seen.spec.towards } else { axis };
            let spec = OnRoofSpec {
                at,
                towards,
                ..seen.spec
            };
            match put(building, spec) {
                Ok(()) => report.on_roofs.seen += 1,
                Err(OnRoofError::Taken) => report.leave_out(TAKEN, &label),
                Err(OnRoofError::Measures(..) | OnRoofError::Nowhere) => {
                    report.leave_out(SENSELESS, &label);
                }
                Err(OnRoofError::OffTheRoof | OnRoofError::OnPosts) => {
                    report.leave_out(OFF, &label);
                }
            }
        }
        if self.elsewhere == Elsewhere::Nothing {
            return;
        }
        let zones: Vec<(Vec2, f32)> = self
            .zones
            .iter()
            .map(|(middle, radius)| (projection.to_plan(*middle), *radius))
            .collect();
        for building in buildings {
            let middle = building.outline().centroid();
            let looked_at = zones
                .iter()
                .any(|(centre, radius)| centre.distance(middle) <= *radius);
            if looked_at || measured(building) || !building.on_roof().is_empty() {
                continue;
            }
            for spec in usual_stacks(building) {
                report.on_roofs.estimated += usize::from(building.put_on_roof(spec).is_ok());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingKind, BuildingSpec, ElementId, RoofShape};

    use super::*;

    fn house(number: u64, west: f32) -> Building {
        let ring = [(0.0, 0.0), (12.0, 0.0), (12.0, 10.0), (0.0, 10.0)]
            .map(|(x, y)| Vec2::new(west + x, y))
            .to_vec();
        Building::new(BuildingSpec {
            roof: Some(RoofShape::Gabled),
            ..BuildingSpec::new(ElementId(number), ring, BuildingKind::House)
        })
        .expect("a house")
    }

    fn place(x: f32, y: f32) -> String {
        let at = Projection::around(LatLon::RIMINI).to_geo(Vec2::new(x, y));
        format!("[{}, {}]", at.lat(), at.lon())
    }

    fn laid(text: &str, buildings: &mut [Building]) -> Report {
        let mut report = Report::default();
        parse(text.as_bytes()).expect("a file").lay(
            buildings,
            &Projection::around(LatLon::RIMINI),
            &mut report,
        );
        report
    }

    #[test]
    fn what_was_seen_goes_on_the_roof_under_it() {
        let text = format!(
            r##"{{"_fonte": "prova", "visti": [
                {{"_nota": "si vede", "cosa": "comignolo", "dove": {}, "largo": 0.8, "profondo": 0.5, "alto": 1.2, "verso": 90, "colore": "#f0f0e8", "cappello": "coppi"}},
                {{"cosa": "lucernario", "dove": {}, "largo": 0.8, "profondo": 1.2}},
                {{"cosa": "canna", "dove": {}, "largo": 0.25, "alto": 0.8}},
                {{"cosa": "comignolo", "dove": {}, "largo": 0.8}},
                {{"cosa": "comignolo", "dove": {}, "largo": 0.8, "alto": 1, "altezza": 3}},
                {{"cosa": "comignolo", "dove": {}, "largo": 0.8, "alto": 1}},
                {{"cosa": "comignolo", "dove": {}, "largo": 0.8, "alto": 1}},
                {{"cosa": "comignolo", "dove": {}, "largo": 40, "alto": 1}}]}}"##,
            place(4.0, 5.0),
            place(8.0, 3.0),
            // Over the wall by a hand: moved in.
            place(3.0, 0.02),
            // How high nobody says; a word nobody knows.
            place(5.0, 8.0),
            place(5.0, 8.0),
            // In the street; in the place of the first; as large as a square.
            place(5.0, -4.0),
            place(4.2, 5.1),
            place(5.0, 8.0),
        );
        let mut buildings = [house(1, 0.0)];
        let report = laid(&text, &mut buildings);
        assert_eq!(
            report.on_roofs,
            OnRoofCount {
                seen: 3,
                estimated: 0
            }
        );
        let [chimney, skylight, flue] = buildings[0].on_roof() else {
            panic!("{:?}", buildings[0].on_roof());
        };
        assert!(matches!(
            chimney.kind(),
            OnRoofKind::Chimney { rises, cap: Cap::Tiles } if (rises - 1.2).abs() < 1e-6
        ));
        assert!(chimney.towards().distance(Vec2::X) < 1e-5);
        assert!(chimney.at().distance(Vec2::new(4.0, 5.0)) < 0.02);
        assert_eq!(chimney.known(), Known::Seen);
        // Nobody said which way the skylight looks: square to the walls.
        assert!(skylight.towards().x.abs() < 1e-3 || skylight.towards().y.abs() < 1e-3);
        assert!(flue.at().distance(Vec2::new(3.0, 0.02)) <= NUDGE + 0.02);
        let reasons: Vec<usize> = [UNREADABLE, NOWHERE, TAKEN, SENSELESS]
            .iter()
            .map(|reason| report.left_out.get(reason).map_or(0, Vec::len))
            .collect();
        assert_eq!(reasons, [2, 1, 1, 1]);
    }

    #[test]
    fn where_nobody_looked_roofs_get_what_is_usual_and_it_is_marked_so() {
        let zone = place(5.0, 5.0);
        let write = |elsewhere: &str| {
            format!(
                r#"{{"zone": [{{"nome": "prova", "centro": {zone}, "raggio": 20}}],
                    "altrove": "{elsewhere}", "visti": []}}"#
            )
        };
        let rows = || -> Vec<Building> { (0..40).map(|n| house(n, 20.0 * n as f32)).collect() };
        let mut buildings = rows();
        let report = laid(&write("stimati"), &mut buildings);
        assert!(report.on_roofs.estimated > 8, "{:?}", report.on_roofs);
        // The house somebody looked at is bare: it was seen to be.
        assert_eq!(buildings[0].on_roof(), []);
        for thing in buildings.iter().flat_map(Building::on_roof) {
            assert_eq!(thing.known(), Known::Estimated);
        }
        // The same town, the same chimneys.
        let mut again = rows();
        laid(&write("stimati"), &mut again);
        assert_eq!(buildings, again);
        let mut bare = rows();
        assert_eq!(
            laid(&write("niente"), &mut bare).on_roofs,
            OnRoofCount::default()
        );
        assert!(parse(b"{\"altrove\": \"boh\"}").is_err());
    }
}
