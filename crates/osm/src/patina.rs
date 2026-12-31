//! What the years left on a wall, as it is written in the corrections.
//!
//! On an element, or on one of the houses of a block, `patina` says what
//! somebody **saw** on a photograph, `patina:stima` what is an estimate; each
//! is a list of marks, one after the other from the first laid to the last:
//!
//! ```text
//! colature 0.6 giu=0.9 da=0-5.2 verso=fronte; umido 0.5 alto=1.1; scrostato 0.2 #d8d0bc
//! ```
//!
//! First what it is, then how much of it there is (from 0 to 1), then what
//! else is known: how far it runs down (`giu`) or climbs (`alto`), between
//! which heights it is (`da`), what it hangs from (`sotto=davanzali`,
//! `sotto=cornici`) or, where the coat has come off, what shows
//! (`sotto=mattone`: the bricks; else an older coat), what it sticks to
//! (`su=mattone`, `intonaco`, `pietra`, `marmo`), on which wall (`verso`: a bearing, or for a
//! house `fronte`, `destra`, `sinistra`, `retro`), its colour, `terra` for
//! what is on the floor. See `docs/DATI.md`, «Superfici vissute».
//!
//! An outline of the map that is no building, wall or monument is a piece of
//! ground: its marks are on whatever stands or lies within it.

use std::collections::BTreeSet;

use glam::Vec2;
use rimini_domain::city::{Barrier, Building, ElementId, Monument};
use rimini_domain::matter::Matter;
use rimini_domain::on_roof::Known;
use rimini_domain::patina::{Beneath, Faces, Ledges, MarkSpec, Patina, Subject, Wear};
use rimini_domain::shape::Polygon;

use crate::raw::Tags;
use crate::report::Report;
use crate::tags::{self, get};

/// The words the marks are written under: what was seen, what is estimated.
pub(crate) const WORDS: [(&str, Known); 2] =
    [("patina", Known::Seen), ("patina:stima", Known::Estimated)];
const UNREADABLE: &str = "superficie vissuta scritta in un modo che non si legge";
const ON_NOTHING: &str = "superficie vissuta su qualcosa che non c'è";

/// How far a mark goes where nobody said, in metres: the usual, by eye.
const USUAL: [(&str, f32); 5] = [
    ("colature", 0.8),
    ("nero", 0.25),
    ("umido", 1.0),
    ("verde", 0.4),
    ("sale", 1.5),
];

/// What a mark is, by its name.
fn wear(name: &str, reach: Option<f32>) -> Option<Wear> {
    let usual = USUAL.iter().find(|(known, _)| *known == name);
    let far = reach.or(usual.map(|(_, far)| *far));
    Some(match (name, far) {
        ("colature", Some(down)) => Wear::Runs { down },
        ("nero", Some(down)) => Wear::Crust { down },
        ("umido", Some(up)) => Wear::Damp { up },
        ("verde", Some(up)) => Wear::Moss { up },
        ("sale", Some(up)) => Wear::Salt { up },
        // What lies all over runs nowhere.
        ("macchie", None) => Wear::Blotches,
        ("scrostato", None) => Wear::Flaked {
            beneath: Beneath::Coat,
        },
        ("riprese", None) => Wear::Mended,
        _ => return None,
    })
}

fn number(text: &str) -> Option<f32> {
    text.trim()
        .parse()
        .ok()
        .filter(|value: &f32| value.is_finite())
}

/// What a mark sticks to, by its name.
fn matter(name: &str) -> Option<Matter> {
    Some(match name {
        "mattone" => Matter::Brick,
        "intonaco" => Matter::Plaster,
        "pietra" => Matter::Stone,
        "marmo" => Matter::Marble,
        _ => return None,
    })
}

/// Two heights written `from-to`; the first may be below zero.
fn heights(text: &str) -> Option<(f32, f32)> {
    let dash = text
        .char_indices()
        .skip(1)
        .find(|(_, sign)| *sign == '-')?
        .0;
    Some((number(text.get(..dash)?)?, number(text.get(dash + 1..)?)?))
}

/// One mark. `side` says where the walls of a house look, by their name.
fn mark(text: &str, known: Known, side: &dyn Fn(&str) -> Option<f32>) -> Option<MarkSpec> {
    let mut words = text.split_whitespace();
    let (name, strength) = (words.next()?, number(words.next()?)?);
    let (mut reach, mut bare) = (None, false);
    let mut spec = MarkSpec::new(Wear::Blotches, strength, known);
    for word in words {
        match word.split_once('=') {
            Some(("giu" | "alto", far)) => reach = Some(number(far)?),
            Some(("da", between)) => spec.heights = heights(between)?,
            Some(("su", what)) => spec.matter = Some(matter(what)?),
            Some(("sotto", "davanzali")) => spec.ledges = Ledges::Sills,
            Some(("sotto", "cornici")) => spec.ledges = Ledges::Cornices,
            Some(("sotto", "mattone")) => bare = true,
            Some(("verso", way)) => spec.looks = Some(side(way).or_else(|| number(way))?),
            None if word == "terra" => spec.faces = Faces::Floors,
            None if word.starts_with('#') => spec.colour = Some(tags::colour(word)?),
            _ => return None,
        }
    }
    spec.wear = wear(name, reach)?;
    match (&mut spec.wear, bare) {
        (_, false) => {}
        (Wear::Flaked { beneath }, true) => *beneath = Beneath::Brick,
        // Nothing else lays the bricks bare.
        (_, true) => return None,
    }
    Some(spec)
}

/// The patina written under some words, or what is wrong with it; nothing
/// where none is written. `side` says where the walls of a house look.
pub(crate) fn written(
    said: &dyn Fn(&str) -> Option<String>,
    side: &dyn Fn(&str) -> Option<f32>,
) -> Option<Result<Patina, String>> {
    let mut marks = Vec::new();
    let mut any = false;
    for (word, known) in WORDS {
        let Some(text) = said(word) else { continue };
        any = true;
        for one in text.split(';').filter(|one| !one.trim().is_empty()) {
            match mark(one, known, side) {
                Some(spec) => marks.push(spec),
                None => return Some(Err(format!("{word}: «{}» cannot be read", one.trim()))),
            }
        }
    }
    any.then(|| Patina::new(marks).map_err(|error| error.to_string()))
}

/// Where the four walls of a house look, in degrees from north towards
/// east, by their name for who looks at its front, which goes from its left
/// end to its right one (`latitude, longitude`).
pub(crate) fn walls_of(from: [f64; 2], to: [f64; 2]) -> impl Fn(&str) -> Option<f32> {
    let north = to[0] - from[0];
    let east = (to[1] - from[1]) * from[0].to_radians().cos();
    let right = east.atan2(north).to_degrees() as f32;
    move |name| {
        let turned = match name {
            "destra" => 0.0,
            "fronte" => 90.0,
            "sinistra" => 180.0,
            "retro" => 270.0,
            _ => return None,
        };
        Some(right + turned)
    }
}

/// An element of the map as far as its patina is concerned: a line has no
/// ring.
pub(crate) struct Worn<'a> {
    pub(crate) id: ElementId,
    pub(crate) label: &'a str,
    pub(crate) ring: &'a [Vec2],
    pub(crate) tags: &'a Tags,
}

/// Everything in the city that has walls of its own, by its id.
pub(crate) fn standing(
    buildings: &[Building],
    barriers: &[Barrier],
    monuments: &[Monument],
) -> BTreeSet<ElementId> {
    let of_buildings = buildings
        .iter()
        .flat_map(|building| [building.id(), building.look_id()]);
    let of_monuments = monuments.iter().map(|monument| match monument {
        Monument::Arch(arch) => arch.id(),
        Monument::Bridge(bridge) => bridge.id(),
        Monument::Temple(temple) => temple.id(),
        Monument::ClockTower(tower) => tower.id(),
        Monument::Fountain(fountain) => fountain.id(),
        Monument::Statue(statue) => statue.id(),
        Monument::OldWall(wall) => wall.id(),
        Monument::Castle(castle) => castle.id(),
    });
    of_buildings
        .chain(barriers.iter().map(Barrier::id))
        .chain(of_monuments)
        .collect()
}

/// The patinas of the elements of the map and of the houses told from their
/// blocks (`houses`: their ids and what is written of them). What cannot be
/// read, or is on nothing, is said in the report.
pub(crate) fn gathered<'a>(
    elements: impl Iterator<Item = Worn<'a>>,
    houses: Vec<(ElementId, Patina)>,
    standing: &BTreeSet<ElementId>,
    report: &mut Report,
) -> Vec<(Subject, Patina)> {
    let mut all: Vec<(Subject, Patina)> = houses
        .into_iter()
        .filter(|(id, _)| standing.contains(id))
        .map(|(id, patina)| (Subject::Element(id), patina))
        .collect();
    let mut told = BTreeSet::new();
    for element in elements {
        let said = |word: &str| get(element.tags, word).map(str::to_owned);
        let Some(patina) = written(&said, &|_| None) else {
            continue;
        };
        // The same way may come as an outline and then as a line.
        if !told.insert(element.id) {
            continue;
        }
        let patina = match patina {
            Ok(patina) => patina,
            Err(problem) => {
                report.leave_out(UNREADABLE, &format!("{} ({problem})", element.label));
                continue;
            }
        };
        if standing.contains(&element.id) {
            let subject = Subject::Element(element.id);
            if !all.iter().any(|(known, _)| *known == subject) {
                all.push((subject, patina));
            }
        } else if let Ok(outline) = Polygon::new(element.ring.iter().copied()) {
            all.push((Subject::Within(outline), patina));
        } else {
            report.leave_out(ON_NOTHING, element.label);
        }
    }
    for (_, patina) in &all {
        let seen = |mark: &&rimini_domain::patina::Mark| mark.known() == Known::Seen;
        let count = patina.marks().iter().filter(seen).count();
        report.patinas.0 += 1;
        report.patinas.1 += count;
        report.patinas.2 += patina.marks().len() - count;
    }
    all
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::Colour;

    use super::*;

    fn read(text: &str) -> Option<Result<Patina, String>> {
        let said = |word: &str| (word == "patina").then(|| text.to_owned());
        written(&said, &walls_of([44.0, 12.0], [44.0, 12.1]))
    }

    #[test]
    fn marks_are_read_with_all_that_is_said_of_them() {
        let patina = read(
            "colature 0.6 giu=0.9 da=0-5.2 verso=fronte; umido 0.5; nero 0.7 #2a2826;
             macchie 0.3 terra; verde 0.4 da=-1.5-0.4 alto=0.6; scrostato .2 #d8d0bc verso=30",
        )
        .expect("some")
        .expect("a patina");
        let marks = patina.marks();
        assert_eq!(marks.len(), 6);
        assert_eq!(marks[0].wear(), Wear::Runs { down: 0.9 });
        assert_eq!((marks[0].strength(), marks[0].heights()), (0.6, (0.0, 5.2)));
        // The front goes east: it looks south.
        assert!(marks[0].is_on(-Vec2::Y) && !marks[0].is_on(Vec2::Y));
        assert_eq!(marks[1].wear(), Wear::Damp { up: 1.0 });
        assert_eq!(marks[2].colour(), Some(Colour([0x2a, 0x28, 0x26])));
        assert_eq!(marks[3].faces(), Faces::Floors);
        assert_eq!(marks[4].wear(), Wear::Moss { up: 0.6 });
        assert_eq!(marks[4].heights(), (-1.5, 0.4));
        let beneath = Beneath::Coat;
        assert_eq!(marks[5].wear(), Wear::Flaked { beneath });
        assert!(marks.iter().all(|mark| mark.known() == Known::Seen));
    }

    #[test]
    fn a_mark_says_what_it_hangs_from_and_what_shows_under_a_fallen_coat() {
        let patina = read(
            "colature 0.6 sotto=davanzali; nero 0.5 sotto=cornici su=pietra; scrostato 0.3 sotto=mattone",
        )
        .expect("some")
        .expect("a patina");
        let marks = patina.marks();
        assert_eq!(marks[0].ledges(), Ledges::Sills);
        assert_eq!(marks[1].ledges(), Ledges::Cornices);
        assert!(marks[1].sticks_to(Matter::Stone) && !marks[1].sticks_to(Matter::Brick));
        let beneath = Beneath::Brick;
        assert_eq!(marks[2].wear(), Wear::Flaked { beneath });
    }

    #[test]
    fn the_four_walls_of_a_house_look_four_ways() {
        // The front goes north: it looks east.
        let side = walls_of([44.0, 12.0], [44.1, 12.0]);
        for (name, way) in [("fronte", 90.0), ("destra", 0.0), ("retro", 270.0)] {
            let bearing = side(name).expect("a wall");
            assert!((bearing - way).abs() < 0.01, "{name}: {bearing}");
        }
        assert_eq!(side("sopra"), None);
    }

    #[test]
    fn a_slip_of_the_pen_is_said_and_nothing_is_made_of_it() {
        for wrong in [
            "colature",
            "colature tanto",
            "muffa 0.5",
            "macchie 0.5 giu=1",
            "umido 0.5 da=2",
            "umido 0.5 verso=sopra",
            "umido 1.5",
            "nero 0.5 terra",
            "macchie 0.3 #zz",
            "macchie 0.3 sotto=mattone",
            "umido 0.3 sotto=cornici",
            "umido 0.3 su=tutto",
            "",
        ] {
            assert!(read(wrong).expect("some").is_err(), "{wrong}");
        }
        assert!(written(&|_| None, &|_| None).is_none());
    }

    #[test]
    fn an_outline_that_is_no_building_is_a_piece_of_ground() {
        let tags = |text: &str| Tags::from([("patina".to_owned(), text.to_owned())]);
        let ring = [Vec2::ZERO, Vec2::X * 5.0, Vec2::splat(5.0)];
        let (good, bad) = (tags("macchie 0.4"), tags("macchie molte"));
        let one = |id, ring, tags| Worn {
            id: ElementId(id),
            label: "way/1",
            ring,
            tags,
        };
        let mut report = Report::default();
        let elements = [
            one(1, &ring[..], &good),
            one(2, &ring[..], &good),
            one(3, &[][..], &good),
            one(4, &ring[..], &bad),
        ];
        let standing = BTreeSet::from([ElementId(1)]);
        let all = gathered(elements.into_iter(), Vec::new(), &standing, &mut report);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].0, Subject::Element(ElementId(1)));
        assert!(matches!(&all[1].0, Subject::Within(outline) if outline.points().len() == 3));
        assert_eq!(report.patinas, (2, 2, 0));
        assert_eq!(report.left_out_count(), 2);
    }
}
