//! What lies beside the carriageway of a street, as somebody measured it.
//!
//! The file of the pavings has it under a place as `strade`: which streets
//! (`vie`: their numbers on the map, `way/123`), what lies on each side of
//! them from the edge of the carriageway outwards (`lati`: `di` what it is
//! made of, `larga` in metres), and what goes on from there up to the walls
//! (`fino_alle_case`, and its `colore` as it was seen from the air). How wide the carriageway is and what it is paved with
//! are words of the map (`width`, `surface`) and stay with the street.
//!
//! The map itself says something of the kind, but only of what comes last:
//! `sidewalk:both:surface`. It counts where nobody wrote anything better.

use std::collections::BTreeMap;

use rimini_domain::city::Paving;
use rimini_domain::inlay::Stone;
use rimini_domain::strip::{Beside, Make, Strip};
use serde::Deserialize;

use crate::raw::Tags;
use crate::surface::side_paving;
use crate::tags;

/// What one walks on, as it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
enum Ground {
    #[serde(rename = "cubetti")]
    Cubes,
    #[serde(rename = "selciato")]
    Sett,
    #[serde(rename = "porfido")]
    Porphyry,
    #[serde(rename = "lastre")]
    Slabs,
    #[serde(rename = "lastre grigie")]
    SawnSlabs,
    #[serde(rename = "granito")]
    Granite,
    #[serde(rename = "ciottoli")]
    Pebbles,
    #[serde(rename = "mattonelle")]
    Chevron,
    #[serde(rename = "asfalto")]
    Asphalt,
}

impl From<Ground> for Paving {
    fn from(written: Ground) -> Self {
        match written {
            Ground::Cubes => Self::Cubes,
            Ground::Sett => Self::Sett,
            Ground::Porphyry => Self::Porphyry,
            Ground::Slabs => Self::Slabs,
            Ground::SawnSlabs => Self::SawnSlabs,
            Ground::Granite => Self::Granite,
            Ground::Pebbles => Self::Pebbles,
            Ground::Chevron => Self::Chevron,
            Ground::Asphalt => Self::Asphalt,
        }
    }
}

/// What a strip is made of, as it is written: a course of long stones, or
/// something one could pave a street with.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
enum Written {
    Course(Course),
    Ground(Ground),
}

/// A course of long stones laid end to end.
#[derive(Debug, Clone, Copy, Deserialize)]
enum Course {
    #[serde(rename = "guida grigia")]
    Grey,
    #[serde(rename = "guida chiara")]
    Pale,
    #[serde(rename = "guida bruna")]
    Brown,
    #[serde(rename = "riga bianca")]
    Paint,
}

impl From<Written> for Make {
    fn from(written: Written) -> Self {
        match written {
            Written::Course(Course::Grey) => Self::Course(Stone::Grey),
            Written::Course(Course::Pale) => Self::Course(Stone::Pale),
            Written::Course(Course::Brown) => Self::Course(Stone::Brown),
            Written::Course(Course::Paint) => Self::Course(Stone::Paint),
            Written::Ground(ground) => Self::Paved(ground.into()),
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct Lath {
    di: Written,
    larga: f32,
}

/// Some streets that have the same things on both sides.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Section {
    vie: Vec<String>,
    #[serde(default)]
    lati: Vec<Lath>,
    #[serde(default)]
    fino_alle_case: Option<Ground>,
    #[serde(default)]
    colore: Option<String>,
}

/// What lies beside the streets, by the name of each in the map (`way/123`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Sections(BTreeMap<String, Beside>);

impl Sections {
    /// The sections that make sense, and how many do not.
    pub(crate) fn of<'a>(written: impl Iterator<Item = &'a Section>) -> (Self, usize) {
        let mut known = BTreeMap::new();
        let mut left_out = 0;
        for section in written {
            let strips: Result<Vec<Strip>, _> = section
                .lati
                .iter()
                .map(|strip| Strip::new(strip.di.into(), strip.larga))
                .collect();
            let rest = section.fino_alle_case.map(Paving::from);
            let tone = section.colore.as_deref().and_then(tags::colour);
            match strips.and_then(|strips| Beside::new(strips, rest)) {
                Ok(beside) => {
                    let beside = beside.in_colour(tone);
                    known.extend(section.vie.iter().map(|way| (way.clone(), beside.clone())));
                }
                Err(_) => left_out += 1,
            }
        }
        (Self(known), left_out)
    }

    /// How many streets have one.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// What lies beside a street: what somebody measured, or what the map
    /// says of its sidewalks.
    pub(crate) fn beside(&self, label: &str, tags: &Tags) -> Option<Beside> {
        self.0
            .get(label)
            .cloned()
            .or_else(|| Beside::new(Vec::new(), side_paving(tags)).ok())
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::Colour;

    use super::*;

    fn sections(text: &str) -> (Sections, usize) {
        let written: Vec<Section> = serde_json::from_str(text).expect("valid");
        Sections::of(written.iter())
    }

    #[test]
    fn a_street_has_beside_it_what_somebody_measured() {
        let (known, left_out) = sections(
            r##"[{"_cosa": "prova", "vie": ["way/1", "way/2"],
                 "lati": [{"di": "guida grigia", "larga": 0.42}, {"di": "cubetti", "larga": 0.46}],
                 "fino_alle_case": "lastre grigie", "colore": "#9d9d9a"},
                {"vie": ["way/3"], "fino_alle_case": "asfalto"}]"##,
        );
        assert_eq!((known.len(), left_out), (3, 0));
        let none = Tags::new();
        let corso = known.beside("way/2", &none).expect("the second street");
        let made: Vec<Make> = corso.strips().map(|(strip, _)| strip.make()).collect();
        assert_eq!(
            made,
            [Make::Course(Stone::Grey), Make::Paved(Paving::Cubes)]
        );
        assert!((corso.reach() - 0.88).abs() < 1e-6);
        assert_eq!(corso.rest(), Some(Paving::SawnSlabs));
        assert_eq!(corso.tone(), Some(Colour([157, 157, 154])));
        let road = known.beside("way/3", &none).expect("the road");
        assert_eq!((road.reach(), road.rest()), (0.0, Some(Paving::Asphalt)));
        assert_eq!(known.beside("way/4", &none), None);
    }

    #[test]
    fn the_map_says_it_where_nobody_measured() {
        let (known, _) = sections(r#"[{"vie": ["way/1"], "fino_alle_case": "porfido"}]"#);
        let mut tags = Tags::new();
        tags.insert("sidewalk:both:surface".to_owned(), "sett".to_owned());
        let rest = |label| known.beside(label, &tags).and_then(|beside| beside.rest());
        assert_eq!(rest("way/9"), Some(Paving::Sett));
        assert_eq!(rest("way/1"), Some(Paving::Porphyry));
    }

    #[test]
    fn a_section_that_makes_no_sense_is_left_out_and_counted() {
        let (known, left_out) = sections(
            r#"[{"vie": ["way/1"]},
                {"vie": ["way/2"], "lati": [{"di": "cubetti", "larga": 0}]},
                {"vie": ["way/3"], "lati": [{"di": "asfalto", "larga": 1}]}]"#,
        );
        assert_eq!((known.len(), left_out), (0, 3));
        // A word nobody knows is a mistake in the file.
        assert!(
            serde_json::from_str::<Section>(r#"{"vie": [], "fino_alle_case": "moquette"}"#)
                .is_err()
        );
    }
}
