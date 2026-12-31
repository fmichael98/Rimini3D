//! Trees: what the map says of each one, and what was measured from the air.
//!
//! The map knows where some trees stand and, of a few, what they are
//! (`species`, `genus`, `leaf_type`, `leaf_cycle`, `height`,
//! `diameter_crown`, `circumference`). The rest comes from a file of the
//! repository ([`crate::TREES_FILE`], written by `scripts/alberi_regione.py`
//! from the surveys of the Region): the measures of the trees and rows of
//! the map, by element, in the same words; and the trees the map does not
//! have, each where it was seen on the photograph from the air.
//!
//! What the map says wins over what was measured; what nobody says is left
//! to the domain, which draws it from the usual sizes of the form and marks
//! it as a guess. A measure that cannot be (a tree a hundred metres tall)
//! is left out and counted, and the tree stays.

use std::collections::BTreeMap;

use glam::Vec2;
use rimini_domain::city::Prop;
use rimini_domain::math::{TAU, sin_cos};
use rimini_domain::quay::Laid;
use rimini_domain::terrain::Terrain;
use rimini_domain::tree::{Source, Tree, TreeError, TreeForm, TreeSpec};

use crate::ImportError;
use crate::raw::{Corrections, Tags};
use crate::tags::{get, is, metres};

/// What the file of the trees holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Survey {
    /// Measures of trees and rows of the map, by element (`node/123`).
    measures: Corrections,
    /// Trees the map does not have.
    seen: Vec<Seen>,
    /// Entries of the list that are not a tree at a place.
    unread: usize,
}

/// A tree seen from the air, where the map has none.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Seen {
    /// Where it stands.
    pub lat: f64,
    /// Where it stands.
    pub lon: f64,
    /// What was measured of it, in the words of the map.
    pub tags: Tags,
}

impl Seen {
    /// A number that names it: the same for the same place, whatever else
    /// the list holds, so that a tree added later changes no other.
    pub(crate) fn number(&self) -> u64 {
        let millionths = |degrees: f64| (degrees * 1e6).round() as i64 as u64;
        millionths(self.lat)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(29)
            ^ millionths(self.lon).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
    }
}

/// How many trees were planted and from where, for the report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TreeCount {
    /// Trees the map draws one by one.
    pub mapped: usize,
    /// Trees along the rows of the map.
    pub in_rows: usize,
    /// Trees the map does not have, seen from the air.
    pub seen: usize,
    /// Trees whose height was measured (or written on the map).
    pub with_height: usize,
    /// Trees whose habit is known, from the map or from the survey.
    pub with_form: usize,
    /// Trees of the survey left out: under a building, on a tree of the
    /// map, listed twice, or not a place at all.
    pub left_out: usize,
    /// Measures that cannot be, left out one by one (the tree stays).
    pub bad_measures: usize,
}

impl TreeCount {
    /// All the trees there are.
    pub fn all(&self) -> usize {
        self.mapped + self.in_rows + self.seen
    }

    /// Counts a tree that was planted.
    pub(crate) fn planted(&mut self, tree: &Tree) {
        self.with_height += usize::from(tree.height_source() != Source::Guess);
        self.with_form += usize::from(tree.form_source() != Source::Guess);
    }
}

/// Reads the file of the trees.
pub(crate) fn parse_trees(bytes: &[u8]) -> Result<Survey, ImportError> {
    let wrong = |what: String| ImportError::Trees(what);
    let all: BTreeMap<String, serde_json::Value> =
        serde_json::from_slice(bytes).map_err(|source| wrong(source.to_string()))?;
    let mut survey = Survey::default();
    for (key, value) in all {
        match key.as_str() {
            "misure" => {
                let text =
                    serde_json::to_vec(&value).map_err(|source| wrong(source.to_string()))?;
                survey.measures = crate::raw::parse_corrections(&text)
                    .map_err(|source| wrong(source.to_string()))?;
            }
            "alberi" => {
                let list: Vec<BTreeMap<String, serde_json::Value>> = serde_json::from_value(value)
                    .map_err(|source| wrong(format!("alberi: {source}")))?;
                for entry in list {
                    match seen(&entry) {
                        Some(tree) => survey.seen.push(tree),
                        None => survey.unread += 1,
                    }
                }
            }
            // Notes for who reads the file, and whatever comes later.
            _ => {}
        }
    }
    Ok(survey)
}

/// One entry of the list: a place, and what was measured there.
fn seen(entry: &BTreeMap<String, serde_json::Value>) -> Option<Seen> {
    let place = |key: &str| entry.get(key)?.as_f64().filter(|value| value.is_finite());
    let (lat, lon) = (place("lat")?, place("lon")?);
    let mut tags = Tags::new();
    for (key, value) in entry {
        if key.starts_with('_') || key == "lat" || key == "lon" {
            continue;
        }
        let text = match value {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Number(number) => number.to_string(),
            _ => continue,
        };
        tags.insert(key.clone(), text);
    }
    Some(Seen { lat, lon, tags })
}

impl Survey {
    /// The trees the map does not have.
    pub(crate) fn seen(&self) -> &[Seen] {
        &self.seen
    }

    /// Entries of the list that could not be read.
    pub(crate) fn unread(&self) -> usize {
        self.unread
    }

    /// What was measured of an element of the map (`node/123`).
    pub(crate) fn measured(&self, label: &str) -> Option<&Tags> {
        self.measures.get(label)
    }

    /// A tree of the map: what the map says of it first, then what was
    /// measured, the rest a guess.
    pub(crate) fn tree(&self, map: &Tags, label: &str, seed: u64, count: &mut TreeCount) -> Tree {
        tree_of(Some(map), self.measured(label), seed, count)
    }
}

/// A tree from what the map says of it and what was measured of it.
pub(crate) fn tree_of(
    map: Option<&Tags>,
    measured: Option<&Tags>,
    seed: u64,
    count: &mut TreeCount,
) -> Tree {
    // The map first: what somebody wrote wins over what was measured.
    let said = [
        map.map(|tags| (tags, Source::Map)),
        measured.map(|tags| (tags, Source::Survey)),
    ];
    let first = |read: &dyn Fn(&Tags) -> Option<f32>| {
        said.iter()
            .flatten()
            .find_map(|(tags, source)| Some((read(tags)?, *source)))
    };
    // A name, whoever gives it, says more than the kind of leaves.
    let told = |read: &dyn Fn(&Tags) -> Option<TreeForm>| {
        said.iter()
            .flatten()
            .find_map(|(tags, source)| Some((read(tags)?, *source)))
    };
    let mut spec = TreeSpec {
        form: told(&named_form).or_else(|| told(&leaf_form)),
        evergreen: said.iter().flatten().find_map(|(tags, _)| evergreen(tags)),
        height: first(&|tags| get(tags, "height").and_then(metres)),
        crown: first(&|tags| get(tags, "diameter_crown").and_then(metres)),
        trunk: first(&trunk),
    };
    // A measure that cannot be goes, one at a time, and the tree stays.
    for _ in 0..3 {
        match Tree::new(spec, seed) {
            Ok(tree) => {
                count.planted(&tree);
                return tree;
            }
            Err(TreeError::Height(_)) => spec.height = None,
            Err(TreeError::Crown(_)) => spec.crown = None,
            Err(TreeError::Trunk(_)) => spec.trunk = None,
        }
        count.bad_measures += 1;
    }
    let tree = Tree::guessed(seed);
    count.planted(&tree);
    tree
}

/// How thick the trunk is, in metres across: the map gives the way round
/// it (`circumference`, in metres unless it says centimetres).
fn trunk(tags: &Tags) -> Option<f32> {
    let text = get(tags, "circumference")?.to_ascii_lowercase();
    let round = match text.strip_suffix("cm") {
        Some(centimetres) => metres(centimetres)? / 100.0,
        None => metres(&text)?,
    };
    Some(round / core::f32::consts::PI)
}

/// Whether the tags say it keeps its leaves in winter.
fn evergreen(tags: &Tags) -> Option<bool> {
    match get(tags, "leaf_cycle")? {
        "evergreen" | "semi_evergreen" => Some(true),
        "deciduous" | "semi_deciduous" => Some(false),
        _ => None,
    }
}

/// The habit the tags tell: a name first, then the leaves.
#[cfg(test)]
fn form(tags: &Tags) -> Option<TreeForm> {
    named_form(tags).or_else(|| leaf_form(tags))
}

/// The habit of a tree somebody named: the survey writes it outright
/// (`form`), the map names the tree (`species`, `genus`, `taxon`, in Latin,
/// Italian or English).
fn named_form(tags: &Tags) -> Option<TreeForm> {
    if let Some(form) = get(tags, "form").and_then(TreeForm::from_slug) {
        return Some(form);
    }
    [
        "species",
        "taxon",
        "genus",
        "species:it",
        "taxon:it",
        "genus:it",
        "species:en",
        "genus:en",
    ]
    .iter()
    .filter_map(|key| get(tags, key))
    .find_map(|name| named(&name.to_lowercase()))
}

/// The habit of a tree of which only the leaves are known (`leaf_type`,
/// `leaf_cycle`).
fn leaf_form(tags: &Tags) -> Option<TreeForm> {
    if is(tags, "leaf_type", &["palm"]) {
        return Some(TreeForm::Palm);
    }
    if is(tags, "leaf_type", &["needleleaved"]) {
        return Some(TreeForm::Conifer);
    }
    // A broadleaf that keeps its leaves is a dark dome, like a holm oak.
    match (get(tags, "leaf_type"), evergreen(tags)) {
        (Some("broadleaved") | None, Some(true)) => Some(TreeForm::HolmOak),
        (Some("broadleaved"), _) => Some(TreeForm::Broadleaf),
        _ => None,
    }
}

/// The habit of a tree from its name, in lower case. Names are matched by
/// whole words or by their beginning: a hornbeam (*Carpinus*) is no pine.
fn named(name: &str) -> Option<TreeForm> {
    let words: Vec<&str> = name
        .split(|letter: char| !letter.is_alphabetic())
        .filter(|word| !word.is_empty())
        .collect();
    let whole = |names: &[&str]| words.iter().any(|word| names.contains(word));
    let begins = |stems: &[&str]| {
        words
            .iter()
            .any(|word| stems.iter().any(|stem| word.starts_with(stem)))
    };
    Some(if begins(&["platan"]) || whole(&["plane"]) {
        TreeForm::Plane
    } else if begins(&["tilia", "tigli"]) || whole(&["linden", "lime"]) {
        TreeForm::Linden
    } else if name.contains("quercus ilex")
        || name.contains("magnolia grandiflora")
        || begins(&["lecci", "ligustr"])
        || whole(&["holm", "laurus", "alloro"])
    {
        TreeForm::HolmOak
    } else if whole(&["olea", "olivo", "olive"]) {
        TreeForm::Olive
    } else if begins(&["nerium", "oleandr", "oleander"]) {
        TreeForm::Oleander
    } else if begins(&["carpin"]) && begins(&["fastigiat", "piramidal"]) {
        // The upright kind only: a plain hornbeam is as round as any tree.
        TreeForm::Hornbeam
    } else if begins(&["cupress", "cipress"]) || whole(&["cypress", "thuja", "tuia"]) {
        TreeForm::Cypress
    } else if whole(&["pinus", "pino", "pine"]) {
        TreeForm::StonePine
    } else if begins(&["populus", "piopp"]) || whole(&["poplar"]) {
        TreeForm::Poplar
    } else if begins(&["phoenix", "washingtonia", "trachycarpus", "chamaerops"])
        || whole(&["palma", "palm"])
    {
        TreeForm::Palm
    } else if begins(&["cedrus", "sequoia"])
        || whole(&[
            "cedro", "cedar", "abies", "abete", "picea", "taxus", "tasso",
        ])
        || whole(&["fir", "spruce"])
    {
        TreeForm::Conifer
    } else if words.is_empty() {
        return None;
    } else {
        // A tree somebody named, and none of those above.
        TreeForm::Broadleaf
    })
}

/// How the trees of a row of the map stand along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Row {
    /// Its trees are in the list of the survey one by one: none is planted
    /// along the line.
    Listed,
    /// So many trees, the first this far from the start, each this far
    /// from the one before.
    Spaced {
        /// How many.
        count: u64,
        /// From the start of the line to the first, in metres.
        start: f32,
        /// From one to the next, in metres.
        spacing: f32,
    },
}

/// Where the trees of a row stand: as many as were counted on the
/// photograph (`count`), end to end; or one every `usual` metres.
pub(crate) fn row(measured: Option<&Tags>, length: f32, usual: f32) -> Row {
    if measured.is_some_and(|tags| is(tags, "trees", &["listed"])) {
        return Row::Listed;
    }
    let counted = measured
        .and_then(|tags| get(tags, "count"))
        .and_then(|count| count.parse::<u64>().ok())
        .filter(|count| (1..=2000).contains(count) && *count as f32 <= length / 1.5 + 1.0);
    match counted {
        Some(1) => Row::Spaced {
            count: 1,
            start: length * 0.5,
            spacing: 0.0,
        },
        Some(count) => Row::Spaced {
            count,
            start: 0.0,
            spacing: length / (count - 1) as f32,
        },
        None => {
            // A few centimetres short of a whole spacing still take the last tree.
            let count = ((length + 0.05) / usual).floor() as u64 + 1;
            Row::Spaced {
                count,
                start: ((length - (count - 1) as f32 * usual) * 0.5).max(0.0),
                spacing: usual,
            }
        }
    }
}

/// Trees as they were seen or drawn, each where it stands
/// ([`above_the_wall`]).
pub(crate) fn above_the_walls(trees: Vec<Prop>, terrain: &Terrain) -> impl Iterator<Item = Prop> {
    trees.into_iter().map(|tree| Prop {
        at: above_the_wall(tree.at, terrain),
        ..tree
    })
}

/// Where a tree stands, given where its crown was seen or drawn. A place
/// read from above is off by a metre or two, and a crown hides the wall it
/// hangs over: a tree that would stand on the paving of a low quay, right
/// against the foot of its wall, is one of those of the street above it. In
/// the grass at the foot of a wall trees do grow.
fn above_the_wall(at: Vec2, terrain: &Terrain) -> Vec2 {
    /// How near to the wall, in metres, looked for in steps so long, in so
    /// many directions.
    const NEAR: f32 = 2.0;
    const STEP: f32 = 0.05;
    const WAYS: u8 = 16;
    /// How high a wall is that one does not take for a step, in metres.
    const HIGH: f32 = 0.8;
    /// How far behind it the tree stands, in metres.
    const BEHIND: f32 = 0.8;
    let low = terrain
        .quays()
        .iter()
        .find_map(|quay| quay.facets().iter().find(|facet| facet.holds(at)));
    if !low.is_some_and(|facet| matches!(facet.laid(), Laid::Paved(..))) {
        return at;
    }
    let ways = (0..WAYS).map(|way| {
        let (sin, cos) = sin_cos(TAU * f32::from(way) / f32::from(WAYS));
        Vec2::new(cos, sin)
    });
    let wall = ways.filter_map(|way| {
        let steps = (1..=(NEAR / STEP) as u8).map(|step| f32::from(step) * STEP);
        let up = |away: &f32| {
            let (here, there) = (at + way * (away - STEP), at + way * *away);
            terrain.height_at(there) - terrain.height_at(here) > HIGH
        };
        steps.into_iter().find(up).map(|away| (away, way))
    });
    wall.min_by(|one, other| one.0.total_cmp(&other.0))
        .map_or(at, |(away, way)| at + way * (away + BEHIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(pairs: &[(&str, &str)]) -> Tags {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn a_tree_against_the_foot_of_a_wall_is_one_of_the_street_above() {
        use rimini_domain::quay::Quay;
        use rimini_domain::quay::fixtures::{quay_spec, town};

        let quay = Quay::new(&quay_spec(), &town()).expect("a quay");
        let bank = town().with_quays(vec![quay]);
        // A metre and a half from the wall, on the low quay.
        let moved = above_the_wall(Vec2::new(0.0, -4.5), &bank);
        assert!(
            (-7.3..-6.5).contains(&moved.y) && moved.x.abs() < 0.8,
            "{moved}"
        );
        assert!(bank.height_at(moved) > 3.9);
        // Farther from it one can stand on the quay, and where behind it
        // there is a slope there is no wall; on the street all is as it was.
        for (x, y) in [(0.0, -3.0), (32.0, -5.5), (0.0, -7.0), (0.0, -30.0)] {
            let at = Vec2::new(x, y);
            assert_eq!(above_the_wall(at, &bank), at);
        }
    }

    #[test]
    fn the_name_of_a_tree_tells_its_habit() {
        for (key, name, wanted) in [
            ("species", "Platanus orientalis", TreeForm::Plane),
            ("species", "Platanus × acerifolia", TreeForm::Plane),
            ("genus", "Tilia", TreeForm::Linden),
            ("species:it", "Tiglio selvatico", TreeForm::Linden),
            ("species", "Quercus ilex", TreeForm::HolmOak),
            ("taxon", "Olea europaea", TreeForm::Olive),
            ("species", "Nerium oleander", TreeForm::Oleander),
            ("species", "Pinus pinea", TreeForm::StonePine),
            ("genus:it", "Pino", TreeForm::StonePine),
            ("species", "Cupressus sempervirens", TreeForm::Cypress),
            ("genus", "Populus", TreeForm::Poplar),
            ("species", "Phoenix canariensis", TreeForm::Palm),
            ("species", "Cedrus libani", TreeForm::Conifer),
            ("species", "Quercus robur", TreeForm::Broadleaf),
            ("species", "Celtis australis", TreeForm::Broadleaf),
            ("species", "Aesculus hippocastanum", TreeForm::Broadleaf),
            // Names that only look like others.
            ("species", "Carpinus betulus", TreeForm::Broadleaf),
            ("taxon", "Carpinus betulus 'Fastigiata'", TreeForm::Hornbeam),
            ("species:it", "Carpino bianco", TreeForm::Broadleaf),
            ("species", "Firmiana simplex", TreeForm::Broadleaf),
            ("species:it", "Olivagno", TreeForm::Broadleaf),
            ("species:en", "Stone pine", TreeForm::StonePine),
        ] {
            assert_eq!(form(&tags(&[(key, name)])), Some(wanted), "{name}");
        }
        // Without a name, the leaves.
        let leaves = |pairs: &[(&str, &str)]| form(&tags(pairs));
        assert_eq!(
            leaves(&[("leaf_type", "needleleaved")]),
            Some(TreeForm::Conifer)
        );
        assert_eq!(leaves(&[("leaf_type", "palm")]), Some(TreeForm::Palm));
        assert_eq!(
            leaves(&[("leaf_type", "broadleaved")]),
            Some(TreeForm::Broadleaf)
        );
        assert_eq!(
            leaves(&[("leaf_type", "broadleaved"), ("leaf_cycle", "evergreen")]),
            Some(TreeForm::HolmOak)
        );
        assert_eq!(
            leaves(&[("leaf_cycle", "evergreen")]),
            Some(TreeForm::HolmOak)
        );
        assert_eq!(leaves(&[("leaf_cycle", "deciduous")]), None);
        assert_eq!(leaves(&[("natural", "tree")]), None);
        // The survey says the habit outright, and that wins over a name.
        assert_eq!(
            leaves(&[("form", "stone_pine"), ("genus", "Tilia")]),
            Some(TreeForm::StonePine)
        );
    }

    #[test]
    fn the_map_wins_over_the_survey_and_each_measure_says_where_it_is_from() {
        let map = tags(&[
            ("natural", "tree"),
            ("species", "Platanus orientalis"),
            ("height", "20"),
            ("circumference", "400 cm"),
        ]);
        let measured = tags(&[
            ("height", "17.4"),
            ("diameter_crown", "14.5"),
            ("form", "broadleaf"),
        ]);
        let mut count = TreeCount::default();
        let tree = tree_of(Some(&map), Some(&measured), 1, &mut count);
        assert_eq!(tree.form(), TreeForm::Plane);
        assert!((tree.height() - 20.0).abs() < 0.01);
        assert!((tree.crown() - 14.5).abs() < 0.01);
        assert!((tree.trunk() - 1.27).abs() < 0.01, "{}", tree.trunk());
        assert_eq!(
            (
                tree.form_source(),
                tree.height_source(),
                tree.crown_source(),
                tree.trunk_source()
            ),
            (Source::Map, Source::Map, Source::Survey, Source::Map)
        );
        assert_eq!(
            (count.with_height, count.with_form, count.bad_measures),
            (1, 1, 0)
        );
        // The map knows the leaves, the survey the name: the name tells the habit.
        let needles = tags(&[("natural", "tree_row"), ("leaf_type", "needleleaved")]);
        let pines = tags(&[("species", "Pinus pinea")]);
        let pine = tree_of(Some(&needles), Some(&pines), 1, &mut TreeCount::default());
        assert_eq!(
            (pine.form(), pine.form_source()),
            (TreeForm::StonePine, Source::Survey)
        );
        // Nothing said, nothing measured: a guess, and it says so.
        let plain = tree_of(Some(&tags(&[("natural", "tree")])), None, 1, &mut count);
        assert_eq!(plain.height_source(), Source::Guess);
        assert_eq!((count.with_height, count.with_form), (1, 1));
    }

    #[test]
    fn a_measure_that_cannot_be_is_left_out_and_the_tree_stays() {
        let measured = tags(&[
            ("height", "140"),
            ("diameter_crown", "9"),
            ("form", "linden"),
        ]);
        let mut count = TreeCount::default();
        let tree = tree_of(None, Some(&measured), 4, &mut count);
        assert_eq!(count.bad_measures, 1);
        assert_eq!(tree.form(), TreeForm::Linden);
        assert_eq!(tree.height_source(), Source::Guess);
        assert!((tree.crown() - 9.0).abs() < 0.01);
        // All three wrong: still a tree.
        let wrong = tags(&[
            ("height", "0.2"),
            ("diameter_crown", "90"),
            ("circumference", "40"),
        ]);
        let mut count = TreeCount::default();
        let tree = tree_of(None, Some(&wrong), 4, &mut count);
        assert_eq!(count.bad_measures, 3);
        assert_eq!(tree.height_source(), Source::Guess);
    }

    #[test]
    fn the_file_holds_measures_by_element_and_trees_by_place() {
        let file = br#"{
            "_nota": "prova",
            "misure": {
                "node/7": {"height": 12.5, "form": "holm_oak", "_come": "a vista"},
                "way/9": {"count": 5, "height": "11"}
            },
            "alberi": [
                {"lat": 44.06, "lon": 12.56, "height": 14.2, "diameter_crown": 8, "form": "stone_pine", "_zona": "x"},
                {"lat": 44.061, "lon": 12.561},
                {"lat": "qui", "lon": 12.5},
                {"height": 3}
            ]
        }"#;
        let survey = parse_trees(file).expect("a file of trees");
        assert_eq!(survey.seen().len(), 2);
        assert_eq!(survey.unread(), 2);
        assert_eq!(
            survey.seen()[0].tags.get("form").map(String::as_str),
            Some("stone_pine")
        );
        assert!(!survey.seen()[0].tags.contains_key("_zona"));
        assert_ne!(survey.seen()[0].number(), survey.seen()[1].number());
        assert_eq!(
            survey
                .measured("node/7")
                .and_then(|tags| get(tags, "height")),
            Some("12.5")
        );
        assert!(survey.measured("node/8").is_none());
        let mut count = TreeCount::default();
        let tree = survey.tree(&tags(&[("natural", "tree")]), "node/7", 7, &mut count);
        assert_eq!(
            (tree.form(), tree.form_source()),
            (TreeForm::HolmOak, Source::Survey)
        );
        assert!(parse_trees(b"[1, 2]").is_err());
        assert!(parse_trees(br#"{"alberi": 3}"#).is_err());
    }

    #[test]
    fn a_row_has_the_trees_that_were_counted_or_one_every_few_metres() {
        let counted = tags(&[("count", "5")]);
        assert_eq!(
            row(Some(&counted), 40.0, 8.0),
            Row::Spaced {
                count: 5,
                start: 0.0,
                spacing: 10.0
            }
        );
        // Nobody counted: one every eight metres, the row in the middle.
        assert_eq!(
            row(None, 36.0, 8.0),
            Row::Spaced {
                count: 5,
                start: 2.0,
                spacing: 8.0
            }
        );
        // More trees than there is room for is a slip of the pen.
        let crowded = tags(&[("count", "500")]);
        assert!(matches!(
            row(Some(&crowded), 40.0, 8.0),
            Row::Spaced { count: 6, .. }
        ));
        assert_eq!(
            row(Some(&tags(&[("trees", "listed")])), 40.0, 8.0),
            Row::Listed
        );
        assert!(matches!(
            row(Some(&tags(&[("count", "1")])), 40.0, 8.0),
            Row::Spaced { count: 1, start, .. } if (start - 20.0).abs() < 1e-3
        ));
    }
}
