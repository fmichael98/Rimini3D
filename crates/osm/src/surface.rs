//! What the map says one walks on: the `surface` of a street or of a square,
//! and the tags that say more about it.
//!
//! `surface` alone tells asphalt from cubes from slabs. Which cubes, and
//! laid how, is a second tag, in the words OpenStreetMap has for it where
//! it has them:
//!
//! | tags | paving |
//! | --- | --- |
//! | `surface=sett` | cubes in rows |
//! | `surface=sett` + `sett:pattern=arc` | porphyry cubes in arcs |
//! | `surface=sett` + `sett:pattern=rows` | small cubes of several stones in straight rows |
//! | `surface=sett` + `sett:pattern=herringbone` | small oblong blocks of porphyry in a chevron down the street, across it by the walls |
//! | `surface=sett` + `sett:pattern=two_tone` | larger cubes in rows, grey and pale beige |
//! | `surface=unhewn_cobblestone` | river pebbles |
//! | `surface=paving_stones` | large slabs |
//! | `surface=paving_stones` + `paving_stones:pattern=herringbone` | narrow flagstones laid herringbone down the street |
//! | `surface=paving_stones` + `paving_stones:pattern=running_bond` | grey slabs sawn smooth, in courses |
//! | `surface=paving_stones` + `paving_stones:pattern=split_courses` | grey slabs split by hand, in courses |
//! | `surface=paving_stones` + `paving_stones:material=granite` | large granite slabs |
//! | `surface=wood` | boards along the way |
//! | `surface=bricks` | bricks in courses |
//! | `surface=concrete` | concrete cast smooth |
//! | `surface=metal_grid` | boards of iron grating, the ground between them |
//! | `surface=ground` | a lawn walked bare |
//!
//! The map of Rimini has the first tag nearly everywhere and the second
//! nowhere: it is written in `correzioni.json`, street by street, by whoever
//! has seen the street.

use rimini_domain::city::Paving;
use rimini_domain::tone::Tone;

use crate::raw::Tags;
use crate::tags::{self, get, is};

/// What a surface tag means underfoot.
pub(crate) fn surface_paving(tags: &Tags) -> Option<Paving> {
    Some(match get(tags, "surface")? {
        "asphalt" | "chipseal" => Paving::Asphalt,
        "concrete" | "concrete:plates" | "concrete:lanes" => Paving::Concrete,
        "metal_grid" => Paving::Grating,
        "sett" | "cobblestone" | "cobblestone:flattened" => {
            if is(tags, "sett:pattern", &["arc"]) {
                Paving::Porphyry
            } else if is(tags, "sett:pattern", &["rows"]) {
                Paving::Cubes
            } else if is(tags, "sett:pattern", &["herringbone"]) {
                Paving::Chevron
            } else if is(tags, "sett:pattern", &["two_tone"]) {
                Paving::TwoToneCubes
            } else {
                Paving::Sett
            }
        }
        "unhewn_cobblestone" => Paving::Pebbles,
        "wood" => Paving::Planks,
        "bricks" | "brick" => Paving::Bricks,
        "paving_stones" | "stone" | "metal" | "paved" => {
            if is(tags, "paving_stones:material", &["granite"]) {
                Paving::Granite
            } else if is(tags, "paving_stones:pattern", &["herringbone"]) {
                Paving::Flagstone
            } else if is(tags, "paving_stones:pattern", &["running_bond"]) {
                Paving::SawnSlabs
            } else if is(tags, "paving_stones:pattern", &["split_courses"]) {
                Paving::SplitSlabs
            } else {
                Paving::Slabs
            }
        }
        "ground" => Paving::Earth,
        "gravel" | "fine_gravel" | "compacted" | "dirt" | "earth" | "unpaved" | "grass"
        | "sand" | "pebblestone" | "woodchips" | "mud" => Paving::Gravel,
        _ => return None,
    })
}

/// What lies beside the carriageway of a street, from its edge to the
/// houses, if the map says: `sidewalk:both:surface` (or `sidewalk:surface`),
/// in the same words as `surface`. On a street of the old town these are
/// the bands of cubes beside the flagstones; on a road, its pavements.
pub(crate) fn side_paving(tags: &Tags) -> Option<Paving> {
    let said = get(tags, "sidewalk:both:surface").or_else(|| get(tags, "sidewalk:surface"))?;
    // The second tags (pattern, material) are about the carriageway.
    let mut beside = Tags::new();
    beside.insert("surface".to_owned(), said.to_owned());
    if let Some(pattern) = get(tags, "sidewalk:both:surface:pattern") {
        beside.insert("sett:pattern".to_owned(), pattern.to_owned());
    }
    surface_paving(&beside)
}

/// The colour somebody saw a square in: `surface:colour`. From the air,
/// unless `surface:colour:seen=ground` says that he stood on it: then it is
/// the colour of the stone itself.
pub(crate) fn surface_tone(tags: &Tags) -> Option<Tone> {
    let colour = get(tags, "surface:colour").and_then(tags::colour)?;
    Some(if is(tags, "surface:colour:seen", &["ground"]) {
        Tone::FromTheGround(colour)
    } else {
        Tone::FromTheAir(colour)
    })
}

/// What a street is paved with, if its tags say or its kind lets one guess.
pub(crate) fn street_paving(tags: &Tags) -> Option<Paving> {
    surface_paving(tags).or_else(|| match get(tags, "highway")? {
        // In town a footway with no surface given is a pavement.
        "footway" => Some(Paving::Slabs),
        "cycleway" => Some(Paving::Asphalt),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::Colour;

    use super::*;

    fn tags(pairs: &[(&str, &str)]) -> Tags {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn a_surface_says_what_one_walks_on() {
        let paving = |pairs: &[(&str, &str)]| surface_paving(&tags(pairs));
        assert_eq!(paving(&[("surface", "asphalt")]), Some(Paving::Asphalt));
        assert_eq!(paving(&[("surface", "sett")]), Some(Paving::Sett));
        assert_eq!(paving(&[("surface", "paving_stones")]), Some(Paving::Slabs));
        assert_eq!(paving(&[("surface", "fine_gravel")]), Some(Paving::Gravel));
        assert_eq!(paving(&[("surface", "ground")]), Some(Paving::Earth));
        assert_eq!(
            paving(&[("surface", "sett"), ("sett:pattern", "two_tone")]),
            Some(Paving::TwoToneCubes)
        );
        let split = [
            ("surface", "paving_stones"),
            ("paving_stones:pattern", "split_courses"),
        ];
        assert_eq!(paving(&split), Some(Paving::SplitSlabs));
        // Pebbles nobody cut are not cubes.
        assert_eq!(
            paving(&[("surface", "unhewn_cobblestone")]),
            Some(Paving::Pebbles)
        );
        // Nothing said, or something nobody knows: nothing.
        assert_eq!(paving(&[("highway", "residential")]), None);
        assert_eq!(paving(&[("surface", "trampoline")]), None);
    }

    #[test]
    fn a_colour_is_seen_from_the_air_unless_somebody_stood_there() {
        let tone = |pairs: &[(&str, &str)]| surface_tone(&tags(pairs));
        let (key, stone) = ("surface:colour", Colour([0x9d, 0x87, 0x72]));
        assert_eq!(tone(&[(key, "#9d8772")]), Some(Tone::FromTheAir(stone)));
        assert_eq!(
            tone(&[(key, "#9d8772"), ("surface:colour:seen", "ground")]),
            Some(Tone::FromTheGround(stone))
        );
        // From where, but no colour: nothing. A colour nobody can read: nothing.
        assert_eq!(tone(&[("surface:colour:seen", "ground")]), None);
        assert_eq!(tone(&[(key, "warm")]), None);
    }

    #[test]
    fn a_second_tag_says_which_cubes_and_which_slabs() {
        let paving = |pairs: &[(&str, &str)]| surface_paving(&tags(pairs));
        assert_eq!(
            paving(&[("surface", "sett"), ("sett:pattern", "arc")]),
            Some(Paving::Porphyry)
        );
        assert_eq!(
            paving(&[
                ("surface", "paving_stones"),
                ("paving_stones:pattern", "herringbone")
            ]),
            Some(Paving::Flagstone)
        );
        assert_eq!(
            paving(&[
                ("surface", "paving_stones"),
                ("paving_stones:material", "granite")
            ]),
            Some(Paving::Granite)
        );
        // The second tag says nothing without the first, nor on the wrong one.
        assert_eq!(paving(&[("sett:pattern", "arc")]), None);
        assert_eq!(
            paving(&[("surface", "asphalt"), ("sett:pattern", "arc")]),
            Some(Paving::Asphalt)
        );
        assert_eq!(
            paving(&[("surface", "sett"), ("sett:pattern", "belgian")]),
            Some(Paving::Sett)
        );
    }

    #[test]
    fn the_sides_of_a_street_are_what_the_map_says_of_its_sidewalks() {
        let sides = |pairs: &[(&str, &str)]| side_paving(&tags(pairs));
        assert_eq!(sides(&[("surface", "paving_stones")]), None);
        assert_eq!(
            sides(&[("surface", "asphalt"), ("sidewalk:both:surface", "sett")]),
            Some(Paving::Sett)
        );
        assert_eq!(
            sides(&[("sidewalk:surface", "paving_stones")]),
            Some(Paving::Slabs)
        );
        // The pattern of the carriageway is not that of the sides...
        assert_eq!(
            sides(&[
                ("surface", "paving_stones"),
                ("paving_stones:pattern", "herringbone"),
                ("sidewalk:both:surface", "paving_stones")
            ]),
            Some(Paving::Slabs)
        );
        // ...which have their own.
        assert_eq!(
            sides(&[
                ("sidewalk:both:surface", "sett"),
                ("sidewalk:both:surface:pattern", "arc")
            ]),
            Some(Paving::Porphyry)
        );
        assert_eq!(sides(&[("sidewalk:both:surface", "lava")]), None);
    }

    #[test]
    fn a_street_with_no_surface_is_guessed_from_its_kind() {
        let paving = |pairs: &[(&str, &str)]| street_paving(&tags(pairs));
        assert_eq!(paving(&[("highway", "footway")]), Some(Paving::Slabs));
        assert_eq!(paving(&[("highway", "cycleway")]), Some(Paving::Asphalt));
        assert_eq!(paving(&[("highway", "residential")]), None);
        // What is written wins over the guess.
        assert_eq!(
            paving(&[("highway", "footway"), ("surface", "sett")]),
            Some(Paving::Sett)
        );
    }
}
