//! The quays measured along the water: ground lower than the town that the
//! lattice of the terrain is too coarse to show.
//!
//! The corrections tell them under the element of the water, in a list
//! called `banchine`; `scripts/banchine_regione.py` writes it from what the
//! laser of the Region saw every half metre (`docs/DATI.md`). Each is told
//! line by line, from the water inland (`linee`: the places, `punti`, and
//! their heights above the sea, `quote`), with what lies between two lines
//! (`di`), where the slope behind it meets the town if there is a slope
//! (`ciglio`) and what the wall is of (`muro`). Here they become the
//! [`Quay`]s of the nucleus; one that does not hold together is left out,
//! and the report says so.
//!
//! A list called `terrazze` tells the steps of a lawn ([`Terrace`]): the
//! foot of each low wall (`alzata`, with the hill on the left, and its
//! `quote`), how high it is (`alta`), how wide the level strip at its foot
//! (`fascia`), over how many metres the ground goes back to the lawn before
//! and behind it (`raccordi`), and what it is of (`muro`). One called
//! `piazzole` the small level places between its stairs, as quays are told.

use std::collections::BTreeMap;

use glam::Vec2;
use rimini_domain::barrier::Masonry;
use rimini_domain::city::{Colour, ElementId, Paving};
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::math::sin_cos;
use rimini_domain::quay::terrace::Terrace;
use rimini_domain::quay::{Laid, Quay, QuayLine, QuaySpec};
use rimini_domain::shape::{Aabb, Polygon};
use rimini_domain::terrain::Terrain;
use serde::Deserialize;

use crate::ImportError;
use crate::report::Report;
use crate::tags;

/// The word of the corrections under which the quays are listed.
pub(crate) const LIST: &str = "banchine";

/// The word under which the terraces of the lawns are listed.
pub(crate) const TERRACES: &str = "terrazze";

/// The word under which the small level places between the stairs of a lawn
/// are listed, written as the quays are.
pub(crate) const LANDINGS: &str = "piazzole";
/// Two cuts nearer than this, as shares of the way between two stations, are
/// one.
const SAME: f32 = 1e-3;

const WRONG: &str = "banchina con misure che non stanno insieme";

#[derive(Debug, Clone, Deserialize)]
struct Line {
    punti: Vec<[f64; 2]>,
    quote: Heights,
}

/// How high the places of a line are: measured one by one, or as high as the
/// ground of the town is there (`suolo`), where the quay goes over into it.
/// Of a line that goes over only at some stations, those have no height.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Heights {
    Measured(Vec<Option<f32>>),
    Town(Town),
}

impl Heights {
    /// The height measured at each of so many stations: nothing where it is
    /// that of the town.
    fn told(&self, stations: usize) -> Vec<Option<f32>> {
        match self {
            Self::Measured(heights) => heights.clone(),
            Self::Town(Town::Ground) => vec![None; stations],
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum Town {
    #[serde(rename = "suolo")]
    Ground,
}

#[derive(Debug, Clone, Deserialize)]
struct Written {
    linee: Vec<Line>,
    #[serde(default)]
    ciglio: Option<Vec<[f64; 2]>>,
    di: Vec<String>,
    #[serde(default)]
    muro: Option<String>,
    /// The walls across its two ends, where they are of something else.
    #[serde(default)]
    muro_capi: Option<String>,
    /// How many tufts grow on ten metres of its walls.
    #[serde(default)]
    erba: f32,
    #[serde(default)]
    galleggia: bool,
    /// Which way what it is laid in runs, in degrees from north.
    #[serde(default)]
    verso: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
struct Step {
    alzata: Vec<[f64; 2]>,
    quote: Vec<f32>,
    alta: f32,
    fascia: f32,
    raccordi: [f32; 2],
    #[serde(default)]
    muro: Option<String>,
}

/// The quays somebody measured, element by element, and the terraces: each
/// as read, or not.
#[derive(Debug, Clone, Default)]
pub(crate) struct Quays {
    banks: Vec<(String, Option<Written>)>,
    terraces: Vec<(String, Option<Step>)>,
    landings: Vec<(String, Option<Written>)>,
}

/// Reads the quays written with the corrections. One that cannot be read is
/// kept as such, to be left out and said.
pub(crate) fn parse(bytes: &[u8]) -> Result<Quays, ImportError> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_slice(bytes)
        .map_err(|source| ImportError::Corrections(source.to_string()))?;
    let mut found = Quays::default();
    for (element, known) in all {
        found.banks.extend(listed(&element, &known, LIST));
        found.terraces.extend(listed(&element, &known, TERRACES));
        found.landings.extend(listed(&element, &known, LANDINGS));
    }
    Ok(found)
}

/// The entries of a list under an element, each with its name, as read.
fn listed<T: serde::de::DeserializeOwned>(
    element: &str,
    known: &serde_json::Value,
    list: &str,
) -> Vec<(String, Option<T>)> {
    let entries = known.get(list).and_then(serde_json::Value::as_array);
    let entries = entries.into_iter().flatten().enumerate();
    entries
        .map(|(index, entry)| {
            let read = serde_json::from_value(entry.clone()).ok();
            (format!("{element} {list} {}", index + 1), read)
        })
        .collect()
}

/// What a strip is laid in: `prato`, or a paving in the words of the map
/// (`surface`) with its colour after it, if somebody saw it.
fn laid(words: &str) -> Option<Laid> {
    let mut words = words.split_whitespace();
    let name = words.next()?;
    if name == "prato" {
        return Some(Laid::Grass);
    }
    let set_in_mortar = name == "acciottolato";
    let paving = match name {
        "acciottolato" => Paving::Pebbles,
        "lastre" => Paving::Slabs,
        "lastre_segate" => Paving::SawnSlabs,
        "selciato" => Paving::Sett,
        "due_toni" => Paving::TwoToneCubes,
        "ciottoli" => Paving::Pebbles,
        "ghiaia" => Paving::Gravel,
        "assito" => Paving::Planks,
        "cemento" => Paving::Concrete,
        "mattoni" => Paving::Bricks,
        "asfalto" => Paving::Asphalt,
        _ => return None,
    };
    let tone = match words.next() {
        Some(colour) => Some(tags::colour(colour)?),
        None => None,
    };
    if set_in_mortar {
        return Some(Laid::Set(tone));
    }
    Some(Laid::Paved(paving, tone))
}

/// What the wall is of: `brick #b1896a`; stone where nobody says.
fn wall(words: Option<&str>) -> Option<(Masonry, Option<Colour>)> {
    let Some(words) = words else {
        return Some((Masonry::Stone, None));
    };
    let mut words = words.split_whitespace();
    let masonry = match words.next()? {
        "brick" => Masonry::Brick,
        "old_brick" => Masonry::OldBrick,
        "stone" => Masonry::Stone,
        "marble" => Masonry::Marble,
        "concrete" => Masonry::Concrete,
        "plaster" => Masonry::Plaster,
        "corten" => Masonry::Corten,
        _ => return None,
    };
    let colour = match words.next() {
        Some(colour) => Some(tags::colour(colour)?),
        None => None,
    };
    Some((masonry, colour))
}

fn placed(places: &[[f64; 2]], projection: &Projection) -> Option<Vec<Vec2>> {
    let place = |&[latitude, longitude]: &[f64; 2]| {
        let place = LatLon::new(latitude, longitude).ok()?;
        Some(projection.to_plan(place))
    };
    places.iter().map(place).collect()
}

impl Step {
    /// The terrace, its two pieces of ground named after its place in the
    /// list, after all the quays.
    fn terrace(&self, index: usize, projection: &Projection) -> Option<Terrace> {
        let name = |half: u64| ElementId(1_000 + 2 * index as u64 + half);
        let [before, behind] = self.raccordi;
        let fine = self.alta > 0.0 && self.fascia > 0.2 && before > 0.2 && behind > 0.2;
        fine.then_some(())?;
        Some(Terrace {
            ids: [name(0), name(1)],
            foot: QuayLine {
                places: placed(&self.alzata, projection)?,
                heights: self.quote.clone(),
            },
            rise: self.alta,
            strip: self.fascia,
            slopes: (before, behind),
            wall: wall(self.muro.as_deref())?,
        })
    }
}

/// The places of a line of a quay, with the height somebody measured at each.
type Told = Vec<(Vec2, Option<f32>)>;

/// A line with its heights: those of the town where nobody measured any.
fn on_the_ground(line: &Told, town: Option<&Terrain>) -> QuayLine {
    let level = |place: Vec2| town.map_or(0.0, |town| town.lattice_at(place));
    QuayLine {
        places: line.iter().map(|(place, _)| *place).collect(),
        heights: line
            .iter()
            .map(|(place, height)| height.unwrap_or_else(|| level(*place)))
            .collect(),
    }
}

/// The lines with one more station wherever one of them, lying on the ground
/// of the town, crosses a line of its lattice: between two of them the town
/// is straight, and the quay goes over into it without a crack.
fn bent_with(lines: &[Told], town: &Terrain) -> Vec<Told> {
    let stations = lines.first().map_or(0, Vec::len);
    if lines.iter().any(|line| line.len() != stations) {
        return lines.to_vec();
    }
    let mut bent: Vec<Told> = vec![Told::new(); lines.len()];
    for station in 1..stations {
        let mut cuts = vec![0.0];
        for line in lines {
            if let [(from, None), (to, None)] = line[station - 1..=station] {
                let length = from.distance(to).max(f32::EPSILON);
                let crossed = town.along(from, to);
                let folds = crossed.iter().skip(1).take(crossed.len().saturating_sub(2));
                cuts.extend(folds.map(|fold| fold.distance(from) / length));
            }
        }
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|next, last| *next - *last < SAME);
        for (line, bent) in lines.iter().zip(&mut bent) {
            let [(from, low), (to, high)] = [line[station - 1], line[station]];
            let level =
                |place: Vec2, told: Option<f32>| told.unwrap_or_else(|| town.lattice_at(place));
            bent.extend(cuts.iter().map(|&share| {
                let height = (low.is_some() || high.is_some()).then(|| {
                    let (low, high) = (level(from, low), level(to, high));
                    low + (high - low) * share
                });
                (from.lerp(to, share), height)
            }));
        }
    }
    for (line, bent) in lines.iter().zip(&mut bent) {
        bent.extend(line.last().copied());
    }
    bent
}

impl Written {
    /// What was measured, over the ground of the town if it is there yet.
    fn spec(
        &self,
        id: ElementId,
        projection: &Projection,
        town: Option<&Terrain>,
    ) -> Option<QuaySpec> {
        let on_the_plan = |places: &[[f64; 2]]| placed(places, projection);
        let mut lines = Vec::new();
        for line in &self.linee {
            let places = on_the_plan(&line.punti)?;
            let told = line.quote.told(places.len());
            if told.len() != places.len() {
                return None;
            }
            lines.push(places.into_iter().zip(told).collect::<Vec<_>>());
        }
        let brink = match &self.ciglio {
            Some(brink) => Some(on_the_plan(brink)?),
            None => None,
        };
        if let (Some(town), None) = (town, &brink) {
            lines = bent_with(&lines, town);
        }
        Some(QuaySpec {
            id,
            lines: lines.iter().map(|line| on_the_ground(line, town)).collect(),
            front: None,
            brink,
            along: self.verso.map(|bearing| {
                let (east, north) = sin_cos(bearing.to_radians());
                Vec2::new(east, north)
            }),
            strips: self
                .di
                .iter()
                .map(|words| laid(words))
                .collect::<Option<_>>()?,
            wall: wall(self.muro.as_deref())?,
            ends: match &self.muro_capi {
                Some(words) => Some(wall(Some(words))?),
                None => None,
            },
            growth: self.erba,
            afloat: self.galleggia,
        })
    }
}

/// The quays of a list that are inside a window, named from `first` on; what
/// is wrong with the others is said.
fn dug(
    list: &[(String, Option<Written>)],
    first: u64,
    (terrain, projection, window): (&Terrain, &Projection, Aabb),
    report: &mut Report,
) -> Vec<Quay> {
    let mut quays = Vec::new();
    for (index, (label, written)) in list.iter().enumerate() {
        let id = ElementId(first + index as u64);
        let spec = written
            .as_ref()
            .and_then(|written| written.spec(id, projection, Some(terrain)));
        match spec.map(|spec| Quay::new(&spec, terrain)) {
            Some(Ok(quay)) if quay.outline().bounds().overlaps(&window) => quays.push(quay),
            Some(Ok(_)) => {}
            Some(Err(problem)) => report.leave_out(WRONG, &format!("{label}: {problem}")),
            None => report.leave_out(WRONG, label),
        }
    }
    quays
}

impl Quays {
    /// Where the quays are, with the slopes behind them: what the ground
    /// around them is measured without.
    pub(crate) fn plans(&self, projection: &Projection) -> Vec<Polygon> {
        let written = self
            .banks
            .iter()
            .filter_map(|(_, written)| written.as_ref());
        let on_land = written.filter(|written| !written.galleggia);
        let outline = |written: &Written| {
            let spec = written.spec(ElementId(1), projection, None)?;
            let (front, last) = (spec.lines.first()?, spec.lines.last()?);
            let back = spec.brink.as_ref().unwrap_or(&last.places);
            let ring = front.places.iter().chain(back.iter().rev());
            Polygon::new(ring.copied()).ok()
        };
        on_land.filter_map(outline).collect()
    }

    /// The ground with the quays that lie on this extract; on ground nobody
    /// surveyed there is nothing they are lower than, and none is dug.
    pub(crate) fn dug_in(
        &self,
        terrain: Terrain,
        projection: &Projection,
        window: Aabb,
        report: &mut Report,
    ) -> Terrain {
        if terrain.is_flat() {
            return terrain;
        }
        // The level places first, then the terraces: where one overlaps the
        // slope behind a quay it is the terrace that is there.
        let around = (&terrain, projection, window);
        let landings = dug(&self.landings, 2_000, around, report);
        let mut quays: Vec<Quay> = landings.into_iter().map(Quay::all_around).collect();
        for (index, (label, step)) in self.terraces.iter().enumerate() {
            let terrace = step
                .as_ref()
                .and_then(|step| step.terrace(index, projection));
            let made = terrace.map(|terrace| {
                let [foot, top] = terrace.quays().map(|spec| Quay::new(&spec, &terrain));
                Ok::<_, rimini_domain::city::ElementError>([foot?, top?])
            });
            match made {
                Some(Ok(pieces)) => quays.extend(
                    pieces
                        .into_iter()
                        .filter(|piece| piece.outline().bounds().overlaps(&window)),
                ),
                Some(Err(problem)) => report.leave_out(WRONG, &format!("{label}: {problem}")),
                None => report.leave_out(WRONG, label),
            }
        }
        quays.extend(dug(&self.banks, 1, around, report));
        report.quays = quays.len();
        terrain.with_quays(quays)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terrace_goes_over_into_the_ground_fold_by_fold_where_it_has_no_wall() {
        let projection = Projection::around(LatLon::RIMINI);
        let places = |y: f32| {
            let place = |x: f32| {
                let place = projection.to_geo(Vec2::new(x, y));
                format!("[{}, {}]", place.lat(), place.lon())
            };
            [-22.0, 23.0].map(place).join(", ")
        };
        let written = |heights: &str| {
            format!(
                r#"{{"way/1": {{"banchine": [{{
                    "linee": [{{"punti": [{}], "quote": "suolo"}},
                              {{"punti": [{}], "quote": {heights}}}],
                    "di": ["ghiaia"], "muro": "old_brick", "muro_capi": "concrete", "erba": 3}}]}}}}"#,
                places(1.0),
                places(-6.0),
            )
        };
        // Ground with a ridge across it: straight only between two lines.
        let heights = (0..13 * 13).map(|index| if index % 13 == 6 { 5.0 } else { 4.0 });
        let town = Terrain::new(Vec2::splat(-60.0), 10.0, 13, heights.collect()).expect("a town");
        let window = Aabb {
            min: Vec2::splat(-50.0),
            max: Vec2::splat(50.0),
        };
        let dug = |heights: &str, report: &mut Report| {
            let quays = parse(written(heights).as_bytes()).expect("corrections");
            quays.dug_in(town.clone(), &projection, window, report)
        };
        let ground = dug("[2.0, null]", &mut Report::default());
        let terrace = &ground.quays()[0];
        for step in 0..=44_u8 {
            let edge = Vec2::new(f32::from(step) - 21.9, 0.995);
            let own = terrace.height_at(edge).expect("on it");
            assert!((own - town.lattice_at(edge)).abs() < 0.02, "{edge}: {own}");
        }
        // At the wall: the height measured, and that of the town at the end
        // where nobody measured any.
        let foot = |x: f32| ground.height_at(Vec2::new(x, -5.99));
        assert!((foot(-21.9) - 2.0).abs() < 0.02 && (foot(22.9) - 4.0).abs() < 0.02);
        let falls = terrace.falls(&ground, &|_, _| Vec::new());
        let ends = |fall: &&rimini_domain::quay::Fall| fall.wall.0 == Masonry::Concrete;
        assert!(falls.iter().any(|fall| ends(&fall)));
        assert!(falls.iter().all(|fall| (fall.growth - 3.0).abs() < 1e-6));
        assert_eq!(terrace.wall().0, Masonry::OldBrick);
        assert!(falls.iter().any(|fall| fall.wall == terrace.wall()));
        // A height for every place, or it is not a measure.
        let mut report = Report::default();
        dug("[2.0]", &mut report);
        assert_eq!(report.left_out[WRONG].len(), 1);
    }

    #[test]
    fn a_quay_is_read_under_its_water_and_a_wrong_one_is_said() {
        let projection = Projection::around(LatLon::RIMINI);
        let places = |list: &[(f32, f32)]| {
            let place = |&(x, y): &(f32, f32)| {
                let place = projection.to_geo(Vec2::new(x, y));
                format!("[{}, {}]", place.lat(), place.lon())
            };
            format!(
                "[{}]",
                list.iter().map(place).collect::<Vec<_>>().join(", ")
            )
        };
        let edge = places(&[(-30.0, 1.0), (0.0, 1.0), (30.0, 1.0)]);
        let foot = places(&[(-30.0, -5.0), (0.0, -5.0), (30.0, -6.0)]);
        let brink = places(&[(-30.0, -5.0), (0.0, -5.0), (30.0, -12.0)]);
        let quay = |rest: &str| {
            format!(
                r#"{{"_nota": "misurata", "linee": [{{"punti": {edge}, "quote": [0.5, 0.5, 0.5]}},
                    {{"punti": {foot}, "quote": [0.6, 0.6, 0.6]}}]{rest}}}"#
            )
        };
        let good = quay(&format!(
            r#", "ciglio": {brink}, "di": ["selciato #93897f", "prato"], "muro": "brick #b1896a""#
        ));
        let afloat = quay(r#", "di": ["assito"], "galleggia": true"#);
        let wrong = [
            quay(r#", "di": ["selciato"]"#).replacen("[0.5, 0.5, 0.5]", "\"tetto\"", 1),
            quay(r#", "di": ["velluto"]"#),
            quay(r#", "di": ["selciato", "prato"]"#),
            quay(r#", "di": ["selciato"], "muro": "ghiaccio""#),
            r#"{"linee": 3}"#.to_owned(),
        ];
        let written = format!(
            r#"{{"way/1": {{"banchine": [{good}, {afloat}, {}]}}, "way/2": {{"width": 3}}}}"#,
            wrong.join(", ")
        );
        let quays = parse(written.as_bytes()).expect("corrections");
        assert_eq!(
            quays.plans(&projection).len(),
            2,
            "on land, and with an outline"
        );
        let mut heights = vec![4.0; 13 * 13];
        heights[0] = 4.2;
        let town = Terrain::new(Vec2::splat(-60.0), 10.0, 13, heights).expect("a town");
        let window = Aabb {
            min: Vec2::splat(-50.0),
            max: Vec2::splat(50.0),
        };
        let mut report = Report::default();
        let ground = quays.dug_in(town.clone(), &projection, window, &mut report);
        assert_eq!((ground.quays().len(), report.quays), (2, 2));
        assert_eq!(report.left_out[WRONG].len(), 5);
        assert!((ground.height_at(Vec2::new(-10.0, -2.0)) - 0.55).abs() < 0.02);
        let first = &ground.quays()[0];
        assert_eq!(
            first.wall(),
            (Masonry::Brick, Some(Colour([0xb1, 0x89, 0x6a])))
        );
        // Pebbles set one by one have a word of their own.
        let mortar = Colour([0xcd, 0xbf, 0xa6]);
        assert_eq!(laid("acciottolato #cdbfa6"), Some(Laid::Set(Some(mortar))));
        assert_eq!(laid("acciottolato"), Some(Laid::Set(None)));
        let stone = Laid::Paved(Paving::Sett, Some(Colour([0x93, 0x89, 0x7f])));
        assert_eq!(first.facets()[0].laid(), stone);
        assert!(ground.quays()[1].is_afloat() && !first.is_afloat());
        // One far from the extract is not of it, and no one is dug where
        // nobody surveyed the ground.
        let elsewhere = Aabb {
            min: Vec2::splat(400.0),
            max: Vec2::splat(500.0),
        };
        let mut report = Report::default();
        let ground = quays.dug_in(town, &projection, elsewhere, &mut report);
        assert_eq!((ground.quays().len(), report.quays), (0, 0));
        let flat = quays.dug_in(Terrain::flat(), &projection, window, &mut report);
        assert_eq!(flat, Terrain::flat());
        assert!(parse(b"[").is_err());
    }

    #[test]
    fn a_basin_in_a_square_goes_over_into_the_ground_where_it_has_no_wall() {
        let projection = Projection::around(LatLon::RIMINI);
        let place = |x: f32, y: f32| {
            let place = projection.to_geo(Vec2::new(x, y));
            format!("[{}, {}]", place.lat(), place.lon())
        };
        let (rim, foot) = ([-20.0, 0.0, 20.0], [-20.0, 0.0, 20.0]);
        let written = format!(
            r#"{{"way/1": {{"banchine": [{{
                "linee": [{{"punti": [{}], "quote": "suolo"}},
                          {{"punti": [{}], "quote": [3.5, 3.5, 3.5]}}],
                "di": ["lastre_segate"], "muro": "marble #bd8672", "muro_capi": "stone"}}]}}}}"#,
            rim.map(|x| place(x, 1.0)).join(", "),
            foot.map(|x| place(x, -5.0)).join(", "),
        );
        let quays = parse(written.as_bytes()).expect("corrections");
        let mut heights = vec![4.0; 13 * 13];
        heights[0] = 4.2;
        let town = Terrain::new(Vec2::splat(-60.0), 10.0, 13, heights).expect("a town");
        let window = Aabb {
            min: Vec2::splat(-50.0),
            max: Vec2::splat(50.0),
        };
        let ground = quays.dug_in(town, &projection, window, &mut Report::default());
        let height = |y: f32| ground.height_at(Vec2::new(-10.0, y));
        assert!((height(0.99) - 4.0).abs() < 0.01 && (height(-4.95) - 3.5).abs() < 0.01);
        assert_eq!(height(-5.2), 4.0);
        let basin = &ground.quays()[0];
        assert_eq!(basin.wall().0, Masonry::Marble);
        let dry = |_: Vec2, _: Vec2| Vec::new();
        let falls = basin.falls(&ground, &dry);
        assert!(falls.iter().any(|fall| fall.wall == (Masonry::Stone, None)));
        assert!(falls.iter().any(|fall| fall.wall == basin.wall()));
    }
}
