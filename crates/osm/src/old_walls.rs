//! Old walls told face by face.
//!
//! What is left of a gate or of a town wall is no wall of a house: its top is
//! broken, one face still has its bricks and the other shows the pebbles of
//! the core, its arch is made of stones each with its own outline. Somebody
//! measures it on photographs and writes it with the corrections, under the
//! element it belongs to, in the list called `muri_antichi`: where it stands
//! (`piede`, where its `x` is nought, and `verso`, the bearing `x` grows to),
//! the height above the sea its measures start from (`quota`), its bodies
//! (`corpi`: a `sagoma` seen from the front, how far out its front is and how
//! far in its back, what each face shows), what is cut through them
//! (`aperture`), the parts of a face that stand out (`rilievi`), the holes
//! (`buche`), the dressed stones (`conci`) and the colours read on the faces
//! (`toni`). Here they become the [`OldWall`]s of the nucleus; one that does
//! not hold together is left out, and the report says so.

use std::collections::BTreeMap;

use glam::Vec2;
use rimini_domain::city::{ElementId, Monument};
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::math::sin_cos;
use rimini_domain::old_wall::{
    Dressing, Hole, Mass, OldWall, OldWallSpec, Relief, Sample, Shade, Side, Stone, StoneKind, Tuft,
};
use rimini_domain::shape::Aabb;
use serde::Deserialize;

use crate::ImportError;
use crate::report::Report;
use crate::tags;

/// The word of the corrections under which these walls are listed.
pub(crate) const LIST: &str = "muri_antichi";

const WRONG: &str = "muro antico con misure che non stanno insieme";
/// The first name of these walls: beyond those of the map, one each.
const FIRST: u64 = 0x6F6C_6400_0000;

type Outline = Vec<[f32; 2]>;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Shows {
    Mattoni,
    Ciottoli,
    Sacco,
    Sassi,
    Intonaco,
    Lontano,
    Niente,
}

impl From<Shows> for Dressing {
    fn from(shows: Shows) -> Self {
        match shows {
            Shows::Mattoni => Self::Bricks,
            Shows::Ciottoli => Self::Pebbles,
            Shows::Sacco => Self::Rough,
            Shows::Sassi => Self::Coursed,
            Shows::Intonaco => Self::Plaster,
            Shows::Lontano => Self::Far,
            Shows::Niente => Self::Hidden,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Which {
    #[default]
    Davanti,
    Dietro,
}

impl From<Which> for Side {
    fn from(which: Which) -> Self {
        match which {
            Which::Davanti => Self::Front,
            Which::Dietro => Self::Back,
        }
    }
}

/// How light and how warm, against the average.
fn shade(tono: Option<[f32; 2]>) -> Shade {
    tono.map_or(Shade::PLAIN, |[light, warm]| Shade { light, warm })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Corpo {
    /// What it is, for people.
    #[serde(default, rename = "_cosa")]
    _what: Option<String>,
    sagoma: Outline,
    /// How far out its front is, and its back.
    da: f32,
    a: f32,
    davanti: Shows,
    dietro: Shows,
    /// What its top and its ends show; as the face one sees if nobody says.
    bordi: Option<Shows>,
    tono: Option<[f32; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rilievo {
    /// What it is, for people.
    #[serde(default, rename = "_cosa")]
    _what: Option<String>,
    #[serde(default)]
    faccia: Which,
    sagoma: Outline,
    sporge: f32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Buca {
    /// What it is, for people.
    #[serde(default, rename = "_cosa")]
    _what: Option<String>,
    #[serde(default)]
    faccia: Which,
    /// Its middle, and how wide and high it is.
    centro: [f32; 2],
    lati: [f32; 2],
    /// How deep; nothing: it goes through.
    fonda: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ciuffo {
    /// What it is, for people.
    #[serde(default, rename = "_cosa")]
    _what: Option<String>,
    /// Where its foot is, and how far out of the front.
    dove: [f32; 2],
    fuori: f32,
    /// How wide and how tall it is, and its colour.
    lati: [f32; 2],
    colore: String,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Of {
    #[default]
    Pietra,
    Mattone,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Concio {
    /// What it is, for people.
    #[serde(default, rename = "_cosa")]
    _what: Option<String>,
    sagoma: Outline,
    da: f32,
    a: f32,
    tono: Option<[f32; 2]>,
    /// What it is of: stone, if nobody says.
    #[serde(default)]
    di: Of,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tono {
    #[serde(default)]
    faccia: Which,
    /// Places with what was read there: across, up, how light, how warm.
    letti: Vec<[f32; 4]>,
}

#[derive(Debug, Clone, Deserialize)]
struct Written {
    piede: [f64; 2],
    verso: f32,
    quota: f32,
    corpi: Vec<Corpo>,
    #[serde(default)]
    aperture: Vec<Outline>,
    #[serde(default)]
    rilievi: Vec<Rilievo>,
    #[serde(default)]
    buche: Vec<Buca>,
    #[serde(default)]
    conci: Vec<Concio>,
    #[serde(default)]
    toni: Vec<Tono>,
    #[serde(default)]
    ciuffi: Vec<Ciuffo>,
}

/// The old walls somebody measured, element by element: each as read, or not.
#[derive(Debug, Clone, Default)]
pub(crate) struct OldWalls(Vec<(String, Option<Written>)>);

/// Reads the old walls written with the corrections. One that cannot be read
/// is kept as such, to be left out and said.
pub(crate) fn parse(bytes: &[u8]) -> Result<OldWalls, ImportError> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_slice(bytes)
        .map_err(|source| ImportError::Corrections(source.to_string()))?;
    let mut found = Vec::new();
    for (element, known) in all {
        let Some(list) = known.get(LIST) else {
            continue;
        };
        for (index, entry) in list.as_array().into_iter().flatten().enumerate() {
            let read = serde_json::from_value(entry.clone()).ok();
            found.push((format!("{element} {LIST} {}", index + 1), read));
        }
    }
    Ok(OldWalls(found))
}

fn plan(outline: &[[f32; 2]]) -> Vec<Vec2> {
    outline.iter().copied().map(Vec2::from_array).collect()
}

impl Corpo {
    /// What its top and its ends show: as the face one sees, if nobody says.
    fn edges(&self) -> Shows {
        self.bordi.unwrap_or(match self.davanti {
            Shows::Niente => self.dietro,
            seen => seen,
        })
    }
}

impl Written {
    /// What grew on it; nothing if a colour is none.
    fn tufts(&self) -> Option<Vec<Tuft>> {
        let tuft = |tuft: &Ciuffo| {
            Some(Tuft {
                at: Vec2::from_array(tuft.dove),
                out: tuft.fuori,
                size: (tuft.lati[0], tuft.lati[1]),
                colour: tags::colour(&tuft.colore)?,
            })
        };
        self.ciuffi.iter().map(tuft).collect()
    }

    fn spec(&self, id: ElementId, projection: &Projection) -> Option<OldWallSpec> {
        let [latitude, longitude] = self.piede;
        let foot = projection.to_plan(LatLon::new(latitude, longitude).ok()?);
        let (east, north) = sin_cos(self.verso.to_radians());
        let hole = |hole: &Buca| {
            let ([x, y], [wide, high]) = (hole.centro, hole.lati);
            let (wide, high) = (wide * 0.5, high * 0.5);
            Hole {
                side: hole.faccia.into(),
                outline: [(-wide, -high), (wide, -high), (wide, high), (-wide, high)]
                    .map(|(dx, dy)| Vec2::new(x + dx, y + dy))
                    .to_vec(),
                deep: hole.fonda,
            }
        };
        Some(OldWallSpec {
            id,
            foot,
            along: Vec2::new(east, north),
            level: self.quota,
            masses: self
                .corpi
                .iter()
                .map(|body| Mass {
                    outline: plan(&body.sagoma),
                    depth: (body.da, body.a),
                    front: body.davanti.into(),
                    back: body.dietro.into(),
                    edges: body.edges().into(),
                    shade: shade(body.tono),
                })
                .collect(),
            openings: self.aperture.iter().map(|open| plan(open)).collect(),
            reliefs: self
                .rilievi
                .iter()
                .map(|relief| Relief {
                    side: relief.faccia.into(),
                    outline: plan(&relief.sagoma),
                    by: relief.sporge,
                })
                .collect(),
            holes: self.buche.iter().map(hole).collect(),
            stones: self
                .conci
                .iter()
                .map(|stone| Stone {
                    outline: plan(&stone.sagoma),
                    depth: (stone.da, stone.a),
                    shade: shade(stone.tono),
                    kind: match stone.di {
                        Of::Pietra => StoneKind::Sandstone,
                        Of::Mattone => StoneKind::Brick,
                    },
                })
                .collect(),
            tufts: self.tufts()?,
            samples: self
                .toni
                .iter()
                .flat_map(|read| {
                    let side = read.faccia.into();
                    read.letti.iter().map(move |&[x, y, light, warm]| Sample {
                        side,
                        at: Vec2::new(x, y),
                        shade: Shade { light, warm },
                    })
                })
                .collect(),
        })
    }
}

impl OldWalls {
    /// The walls that stand on this extract of the map. What does not hold
    /// together is left out, and the report says so.
    pub(crate) fn standing(
        &self,
        projection: &Projection,
        window: Aabb,
        report: &mut Report,
    ) -> Vec<Monument> {
        let mut walls = Vec::new();
        for (index, (label, written)) in self.0.iter().enumerate() {
            let id = ElementId(FIRST + index as u64);
            let spec = written
                .as_ref()
                .and_then(|written| written.spec(id, projection));
            match spec.map(OldWall::new) {
                Some(Ok(wall)) => {
                    if window.contains(wall.centre()) {
                        walls.push(Monument::OldWall(wall));
                    }
                }
                Some(Err(problem)) => report.leave_out(WRONG, &format!("{label}: {problem}")),
                None => report.leave_out(WRONG, label),
            }
        }
        walls
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(at: &str, more: &str) -> String {
        format!(
            r#"{{"_cosa": "prova", "piede": {at}, "verso": 310, "quota": 0.75,
                "corpi": [{{"_cosa": "muro", "sagoma": [[-3, -0.3], [3, -0.3], [3, 4], [-3, 4]],
                            "da": 0, "a": -0.5, "davanti": "mattoni", "dietro": "ciottoli"}}],
                "aperture": [[[-1, -0.4], [1, -0.4], [0, 2.5]]],
                "buche": [{{"centro": [2, 2], "lati": [0.15, 0.15], "fonda": 0.4}}],
                "conci": [{{"sagoma": [[1, 0], [1.4, 0], [1.4, 1], [1, 1]], "da": 0, "a": -0.4, "tono": [0.9, 1.1]}}],
                "rilievi": [{{"_cosa": "zoccolo", "faccia": "dietro", "sagoma": [[-3, 0], [-2, 0], [-2, 1]], "sporge": 0.05}}],
                "toni": [{{"letti": [[-2, 1, 1.8, 0.6]]}}]{more}}}"#
        )
    }

    #[test]
    fn an_old_wall_is_read_where_it_stands_and_a_wrong_one_is_said() {
        let projection = Projection::around(LatLon::RIMINI);
        let place = |x: f32, y: f32| {
            let place = projection.to_geo(Vec2::new(x, y));
            format!("[{}, {}]", place.lat(), place.lon())
        };
        let (here, far) = (place(10.0, 5.0), place(4000.0, 5.0));
        let written = format!(
            r#"{{"way/1": {{"muri_antichi": [{}, {}, {}, {}, 3]}}, "way/2": {{"width": 4}}}}"#,
            wall(&here, ""),
            wall(&far, ""),
            wall(&here, "").replace("\"a\": -0.5", "\"a\": 0.5"),
            wall(&here, "").replace("ciottoli", "velluto"),
        );
        let walls = parse(written.as_bytes()).expect("corrections");
        let window = Aabb {
            min: Vec2::splat(-50.0),
            max: Vec2::splat(50.0),
        };
        let mut report = Report::default();
        let standing = walls.standing(&projection, window, &mut report);
        assert_eq!(standing.len(), 1);
        assert_eq!(report.left_out[WRONG].len(), 3);
        let Monument::OldWall(wall) = &standing[0] else {
            panic!("an old wall");
        };
        assert!(wall.place(0.0, 0.0).distance(Vec2::new(10.0, 5.0)) < 0.05);
        // Its front looks forty degrees east of north.
        let towards = wall.towards();
        assert!(towards.x > 0.6 && towards.y > 0.7, "{towards}");
        assert_eq!(wall.level(), 0.75);
        assert_eq!(wall.samples()[0].shade.light, 1.8);
        assert_eq!(wall.reliefs()[0].side, Side::Back);
        assert_eq!(wall.masses()[0].edges, Dressing::Bricks);
        assert!(parse(b"[").is_err());
    }
}
