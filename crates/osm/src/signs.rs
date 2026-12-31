//! The signs of the shops, the plates of the streets and the numbers of the
//! doors, as somebody read them ([`crate::SIGNS_FILE`]).
//!
//! They are not written with the walls of a house but in a file of their own,
//! hung on a front: `fronti` is a list of stretches of wall, each from `da`
//! to `a` (`[latitude, longitude]`, left and right for who looks at it) with
//! the signs on it, `insegne`. A sign finds by itself the wall nearest to the
//! place it is told at, so it stays up when somebody measures its house again
//! and moves a wall by a metre.
//!
//! `dove` says what a sign is and where, in the words the openings of a wall
//! are told with: `cassonetto@4.2:3-3.6x3.4x0.2`, the middle along the front,
//! the foot and the top above the ground, the width, the depth of what is
//! deep; then words: `fuori=0.1` how far out of the wall its back is,
//! `dietro=4.4` how far behind it (the back of a portico), `braccio=0.2` how
//! far from the wall a flag begins, `luminosa`, `verticale` (letter under
//! letter), `coricata` (it is read from the foot up), `tonda`, `arcuata=0.8`
//! (round above, the arch so high). `testo` is what it
//! says: a line, or a list of lines, each a text or `{testo, alta, larga,
//! posto, carattere, colore}`. `carattere`, `lettere`, `fondo`, `cornice` are
//! the hand and the colours; `rilievo` how thick the letters are; `campi`
//! the parts of the face in another colour, `{posto, largo, alto, colore}`.

use glam::Vec2;
use rimini_domain::city::{Building, Colour};
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::shape::{Aabb, closest_on_segment};
use rimini_domain::sign::{
    Field, Hand, LineSpec, Outline, Reading, Sign, SignError, SignKind, SignSpec,
};
use serde::Deserialize;

use crate::ImportError;
use crate::report::Report;
use crate::seen::{number, places, range};
use crate::tags;

const UNREADABLE: &str = "insegna scritta in un modo che non si legge";
const NO_WALL: &str = "insegna dove non c'è un muro";
const SENSELESS: &str = "insegna dalle misure senza senso";
const LOW: &str = "insegna che sporge più in basso di 2,2 m";
const UNSAYABLE: &str = "insegna con un testo che non si può scrivere";
const PRIVATE: &str = "insegna con un telefono o un indirizzo web";

/// How far from the place it is told at the wall of a sign may be, in
/// metres: the map is out by a metre, a front measured again moves by as much.
const NEAR: f32 = 2.5;
/// How nearly a wall must look the way of the front it is told on: the
/// cosine of a third of a right angle.
const THE_SAME_WAY: f32 = 0.87;
/// How far a wall may end before the middle of its sign, in metres.
const PAST_THE_END: f32 = 0.3;
/// How far from a sign there must be no building for it to be off the
/// extract.
const AROUND: f32 = 60.0;
/// The glass of a shop window is this far behind its wall, in metres (as
/// `rimini-worldgen` draws it), and the letters on it a little before it.
const ON_THE_GLASS: f32 = -0.225;

/// The file, as it is written. What begins with `_` is for who reads it.
#[derive(Debug, Clone, Default, Deserialize)]
struct File {
    #[serde(default, rename = "fronti")]
    fronts: Vec<WrittenFront>,
}

#[derive(Debug, Clone, Deserialize)]
struct WrittenFront {
    /// Which element it is on, for who reads: the wall is found by its place.
    #[serde(default, rename = "edificio")]
    building: String,
    #[serde(rename = "da")]
    from: [f64; 2],
    #[serde(rename = "a")]
    to: [f64; 2],
    #[serde(default, rename = "insegne")]
    signs: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    #[serde(default, rename = "_nota")]
    _note: Option<String>,
    #[serde(rename = "dove")]
    place: String,
    #[serde(default, rename = "testo")]
    text: Text,
    #[serde(default, rename = "carattere")]
    hand: Option<String>,
    #[serde(default, rename = "lettere")]
    letters: Option<String>,
    #[serde(default, rename = "fondo")]
    board: Option<String>,
    #[serde(default, rename = "cornice")]
    frame: Option<String>,
    #[serde(default, rename = "rilievo")]
    relief: Option<f32>,
    #[serde(default, rename = "campi")]
    fields: Vec<WrittenField>,
}

/// A part of the face in another colour.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenField {
    #[serde(rename = "posto")]
    middle: [f32; 2],
    #[serde(rename = "largo")]
    wide: f32,
    #[serde(rename = "alto")]
    high: f32,
    #[serde(rename = "colore")]
    colour: String,
}

/// What a sign says: nothing anybody could read, a line, some lines.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(untagged)]
enum Text {
    #[default]
    Nothing,
    One(WrittenLine),
    Many(Vec<WrittenLine>),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum WrittenLine {
    Plain(String),
    Told(ToldLine),
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToldLine {
    #[serde(rename = "testo")]
    text: String,
    #[serde(default, rename = "alta")]
    high: Option<f32>,
    #[serde(default, rename = "larga")]
    wide: Option<f32>,
    #[serde(default, rename = "posto")]
    at: Option<[f32; 2]>,
    #[serde(default, rename = "carattere")]
    hand: Option<String>,
    #[serde(default, rename = "colore")]
    colour: Option<String>,
}

/// What a sign of a kind is like where nobody said otherwise.
struct Usual {
    kind: SignKind,
    off: f32,
    relief: f32,
    board: Option<Colour>,
    letters: Option<Colour>,
    hand: Hand,
}

/// A sign as it was read: where its middle is along the front, and the rest
/// of it (its place on the plan is not known until the walls are there).
#[derive(Debug, Clone, PartialEq)]
struct Told {
    axis: f32,
    spec: SignSpec,
}

/// A front with what was read of its signs, or was not.
#[derive(Debug, Clone)]
struct Front {
    building: String,
    ends: (LatLon, LatLon),
    signs: Vec<Option<Vec<Told>>>,
}

/// What the file says.
#[derive(Debug, Clone, Default)]
pub(crate) struct Signs(Vec<Front>);

/// How many signs there are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SignCount {
    /// Those that hang.
    pub hung: usize,
    /// Those of them nobody could read: they hang with nothing on them.
    pub blank: usize,
    /// Those that shine by night.
    pub lit: usize,
}

/// A hand, and whether it leans: `grazie corsivo`.
fn hand(text: &str) -> Option<(Hand, bool)> {
    let mut words = text.split_whitespace();
    let hand = match words.next()? {
        "lineare" => Hand::Plain,
        "grassetto" => Hand::Bold,
        "grazie" => Hand::Serif,
        _ => return None,
    };
    match words.next() {
        None => Some((hand, false)),
        Some("corsivo") if words.next().is_none() => Some((hand, true)),
        Some(_) => None,
    }
}

/// A colour that may be left out, and what it is then: nothing only if it is
/// written in a way that cannot be read.
fn colour_or(
    written: Option<&String>,
    usual: Option<Colour>,
) -> Result<Option<Colour>, Unreadable> {
    match written {
        None => Ok(usual),
        Some(text) => tags::colour(text).map(Some).ok_or(Unreadable),
    }
}

/// Something of a sign is written in a way that cannot be read.
struct Unreadable;

impl Usual {
    fn of(word: &str, deep: Option<f32>, arm: Option<f32>) -> Option<Self> {
        let white = Colour([0xf4, 0xf3, 0xee]);
        let bare = |kind: SignKind| Self {
            kind,
            off: 0.0,
            relief: 0.0,
            board: None,
            letters: None,
            hand: Hand::Bold,
        };
        Some(match word {
            "cassonetto" => bare(SignKind::Box {
                deep: deep.unwrap_or(0.15),
            }),
            "lettere" => Self {
                relief: deep.unwrap_or(0.03),
                ..bare(SignKind::Letters)
            },
            "dipinta" => bare(SignKind::Letters),
            "vetrofania" => Self {
                off: ON_THE_GLASS,
                ..bare(SignKind::Decal)
            },
            "volant" => bare(SignKind::Valance),
            "bandiera" => bare(SignKind::Flag {
                deep: deep.unwrap_or(0.12),
                arm: arm.unwrap_or(0.15),
            }),
            "croce" => Self {
                board: Some(Colour([0x10, 0x9a, 0x4a])),
                ..bare(SignKind::Cross {
                    deep: deep.unwrap_or(0.14),
                    arm: arm.unwrap_or(0.25),
                })
            },
            "totem" => bare(SignKind::Totem {
                deep: deep.unwrap_or(0.2),
            }),
            // The plates of the streets of Rimini: white stone, capitals cut
            // in it with small serifs and painted grey.
            "targa" => Self {
                board: Some(Colour([0xe8, 0xe6, 0xe0])),
                letters: Some(Colour([0x4a, 0x4a, 0x48])),
                hand: Hand::Serif,
                ..bare(SignKind::Plate { stone: true })
            },
            "civico" => Self {
                board: Some(white),
                letters: Some(Colour([0x22, 0x2c, 0x52])),
                ..bare(SignKind::Plate { stone: false })
            },
            _ => return None,
        })
    }
}

impl Written {
    fn lines(&self, usual: &Usual, letters: Option<Colour>) -> Option<Vec<LineSpec>> {
        let written: &[WrittenLine] = match &self.text {
            Text::Nothing => &[],
            Text::One(line) => std::slice::from_ref(line),
            Text::Many(lines) => lines,
        };
        let own = match &self.hand {
            Some(text) => hand(text)?,
            None => (usual.hand, false),
        };
        written
            .iter()
            .map(|line| {
                let told = match line {
                    WrittenLine::Plain(text) => &ToldLine {
                        text: text.clone(),
                        ..ToldLine::default()
                    },
                    WrittenLine::Told(told) => told,
                };
                let (hand, slanted) = match &told.hand {
                    Some(text) => hand(text)?,
                    None => own,
                };
                Some(LineSpec {
                    text: told.text.clone(),
                    hand,
                    slanted,
                    // Letters nobody said the colour of cannot be drawn.
                    colour: colour_or(told.colour.as_ref(), letters).ok()??,
                    high: told.high,
                    wide: told.wide,
                    at: told.at.map(Vec2::from_array),
                })
            })
            .collect()
    }

    fn fields(&self) -> Option<Vec<Field>> {
        let read = |field: &WrittenField| {
            Some(Field {
                middle: Vec2::from_array(field.middle),
                size: Vec2::new(field.wide, field.high),
                colour: tags::colour(&field.colour)?,
            })
        };
        self.fields.iter().map(read).collect()
    }

    /// The sign, once for each place it is at; nothing if it cannot be read.
    fn read(&self) -> Option<Vec<Told>> {
        let mut words = self.place.split_whitespace();
        let (kind, measures) = words.next()?.split_once('@')?;
        let (axes, rest) = measures.split_once(':')?;
        let mut sizes = rest.split('x');
        let (heights, width) = (range(sizes.next()?)?, number(sizes.next()?)?);
        let deep = match sizes.next() {
            Some(deep) => Some(number(deep)?),
            None => None,
        };
        if sizes.next().is_some() {
            return None;
        }
        let (mut off, mut arm, mut lit) = (None, None, false);
        let (mut reading, mut outline) = (Reading::Across, Outline::Square);
        for word in words {
            match word.split_once('=') {
                Some(("fuori", metres)) => off = Some(number(metres)?),
                Some(("dietro", metres)) => off = Some(-number(metres)?),
                Some(("braccio", metres)) => arm = Some(number(metres)?),
                Some(("arcuata", metres)) => outline = Outline::Arched(number(metres)?),
                None if word == "tonda" => outline = Outline::Round,
                None if word == "luminosa" => lit = true,
                None if word == "verticale" => reading = Reading::Down,
                None if word == "coricata" => reading = Reading::Up,
                _ => return None,
            }
        }
        let usual = Usual::of(kind, deep, arm)?;
        let letters = colour_or(self.letters.as_ref(), usual.letters).ok()?;
        let spec = SignSpec {
            kind: usual.kind,
            at: Vec2::ZERO,
            out: Vec2::NEG_Y,
            heights,
            width,
            off: off.unwrap_or(usual.off),
            relief: self.relief.unwrap_or(usual.relief),
            outline,
            board: colour_or(self.board.as_ref(), usual.board).ok()?,
            frame: colour_or(self.frame.as_ref(), None).ok()?,
            fields: self.fields()?,
            lines: self.lines(&usual, letters)?,
            reading,
            lit,
        };
        // Neither a face nor a letter: nothing one could see.
        if spec.board.is_none() && spec.lines.is_empty() {
            return None;
        }
        let at = |axis| Told {
            axis,
            spec: spec.clone(),
        };
        Some(places(axes)?.into_iter().map(at).collect())
    }
}

/// Reads the file. A sign that cannot be read is kept as such, to be left
/// out and said.
pub(crate) fn parse(bytes: &[u8]) -> Result<Signs, ImportError> {
    let file: File =
        serde_json::from_slice(bytes).map_err(|source| ImportError::Signs(source.to_string()))?;
    let read = |entry: serde_json::Value| {
        let written = serde_json::from_value::<Written>(entry).ok()?;
        written.read()
    };
    let place = |[lat, lon]: [f64; 2]| {
        LatLon::new(lat, lon).map_err(|source| ImportError::Signs(source.to_string()))
    };
    file.fronts
        .into_iter()
        .map(|front| {
            Ok(Front {
                ends: (place(front.from)?, place(front.to)?),
                building: front.building,
                signs: front.signs.into_iter().map(read).collect(),
            })
        })
        .collect::<Result<_, _>>()
        .map(Signs)
}

/// The wall a sign told at a place hangs on: the nearest that looks its way
/// and goes as high. Where on it, and the way it looks.
fn wall_at(buildings: &[Building], at: Vec2, out: Vec2, foot: f32) -> Option<(Vec2, Vec2)> {
    buildings
        .iter()
        .filter(|one| one.outline().bounds().grown(NEAR).contains(at))
        .filter(|one| one.base() <= foot + 0.5 && one.eaves() > foot)
        .flat_map(|one| one.outline().edges())
        .filter_map(|(a, b)| {
            let along = (b - a).try_normalize()?;
            let looks = Vec2::new(along.y, -along.x);
            let on_it = closest_on_segment(at, a, b);
            let past = (at - on_it).dot(along).abs();
            (looks.dot(out) >= THE_SAME_WAY && past <= PAST_THE_END).then_some((on_it, looks))
        })
        .filter(|(on_it, _)| on_it.distance(at) <= NEAR)
        .min_by(|(one, _), (other, _)| one.distance(at).total_cmp(&other.distance(at)))
}

fn reason(error: SignError) -> &'static str {
    match error {
        SignError::Nowhere | SignError::Measures => SENSELESS,
        SignError::InTheWay => LOW,
        SignError::Lines | SignError::Character(_) => UNSAYABLE,
        SignError::Address => PRIVATE,
    }
}

impl Signs {
    /// Hangs every sign on its wall.
    pub(crate) fn hang(
        &self,
        buildings: &[Building],
        projection: &Projection,
        report: &mut Report,
    ) -> Vec<Sign> {
        let mut hung = Vec::new();
        for (index, front) in self.0.iter().enumerate() {
            let (from, to) = (
                projection.to_plan(front.ends.0),
                projection.to_plan(front.ends.1),
            );
            let nearby = Aabb::around([from, to]).map(|around| around.grown(AROUND));
            let here = |one: &Building| {
                nearby.is_some_and(|nearby| one.outline().bounds().overlaps(&nearby))
            };
            // A cutting of the map takes only what lies on it.
            if !buildings.iter().any(here) {
                continue;
            }
            let along = (to - from).normalize_or_zero();
            let out = Vec2::new(along.y, -along.x);
            for (number, signs) in front.signs.iter().enumerate() {
                let label = format!(
                    "fronte {} insegna {} {}",
                    index + 1,
                    number + 1,
                    front.building
                );
                let Some(signs) = signs else {
                    report.leave_out(UNREADABLE, &label);
                    continue;
                };
                for told in signs {
                    let at = from + along * told.axis;
                    let wall = wall_at(buildings, at, out, told.spec.heights.0);
                    let Some((at, out)) = wall else {
                        report.leave_out(NO_WALL, &label);
                        continue;
                    };
                    let spec = SignSpec {
                        at,
                        out,
                        ..told.spec.clone()
                    };
                    match Sign::new(spec) {
                        Ok(sign) => {
                            report.signs.hung += 1;
                            report.signs.blank += usize::from(sign.lines().is_empty());
                            report.signs.lit += usize::from(sign.is_lit());
                            hung.push(sign);
                        }
                        Err(error) => report.leave_out(reason(error), &label),
                    }
                }
            }
        }
        hung
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingKind, BuildingSpec, ElementId};

    use super::*;

    /// A house twelve metres wide whose front looks south, on the line of
    /// the east.
    fn house() -> Building {
        let ring = [(0.0, 0.0), (12.0, 0.0), (12.0, 10.0), (0.0, 10.0)];
        let ring = ring.map(|(x, y)| Vec2::new(x, y)).to_vec();
        let mut spec = BuildingSpec::new(ElementId(1), ring, BuildingKind::House);
        spec.height = Some(9.0);
        Building::new(spec).expect("a house")
    }

    fn place(x: f32, y: f32) -> String {
        let at = Projection::around(LatLon::RIMINI).to_geo(Vec2::new(x, y));
        format!("[{}, {}]", at.lat(), at.lon())
    }

    /// The signs told on the front of the house, whose wall the map has
    /// `off` metres to the south.
    fn hung(signs: &str, off: f32) -> (Vec<Sign>, Report) {
        let text = format!(
            r#"{{"_": "prova", "fronti": [{{"_nota": "di fronte", "edificio": "way/1",
                "da": {}, "a": {}, "insegne": [{signs}]}}]}}"#,
            place(0.0, -off),
            place(12.0, -off)
        );
        let mut report = Report::default();
        let signs = parse(text.as_bytes()).expect("a file").hang(
            &[house()],
            &Projection::around(LatLon::RIMINI),
            &mut report,
        );
        (signs, report)
    }

    #[test]
    fn a_sign_hangs_on_the_wall_nearest_to_where_it_was_told() {
        let told = r##"{"dove": "cassonetto@4:3-3.5x3x0.2 luminosa", "testo": "CAFFÈ", "fondo": "#104030", "lettere": "#ffffff"}"##;
        for off in [0.0, 1.2] {
            let (signs, report) = hung(told, off);
            let [sign] = &signs[..] else {
                panic!("{report}")
            };
            assert!(
                sign.at().distance(Vec2::new(4.0, 0.0)) < 0.02,
                "{}",
                sign.at()
            );
            assert!(sign.out().distance(Vec2::NEG_Y) < 1e-3);
            assert_eq!(sign.lines()[0].text(), "CAFFÈ");
            assert_eq!(sign.kind(), SignKind::Box { deep: 0.2 });
            assert_eq!(
                report.signs,
                SignCount {
                    hung: 1,
                    blank: 0,
                    lit: 1
                }
            );
        }
        // A street away there is no wall for it.
        let (signs, report) = hung(told, 8.0);
        assert_eq!((signs.len(), report.left_out[NO_WALL].len()), (0, 1));
    }

    #[test]
    fn lines_have_their_own_measures_hand_and_colour() {
        let told = r##"{"dove": "lettere@2+3*2:3-4x3 fuori=0.05", "lettere": "#aa0000", "carattere": "grazie",
            "testo": ["FORNO", {"testo": "dal 1925", "alta": 0.1, "larga": 0.8, "posto": [0.5, 0.1],
                                "carattere": "lineare corsivo", "colore": "#00aa00"}]}"##;
        let (signs, report) = hung(told, 0.0);
        assert_eq!(signs.len(), 2, "{report}");
        assert!((signs[1].at().x - 5.0).abs() < 0.02 && (signs[0].off() - 0.05).abs() < 1e-6);
        let [first, second] = signs[0].lines() else {
            panic!()
        };
        assert_eq!((first.hand(), first.is_slanted()), (Hand::Serif, false));
        assert_eq!((second.hand(), second.is_slanted()), (Hand::Plain, true));
        assert_eq!(second.colour(), Colour([0, 0xaa, 0]));
        assert_eq!((second.high(), second.wide()), (Some(0.1), Some(0.8)));
        assert_eq!(second.at(), Some(Vec2::new(0.5, 0.1)));
    }

    #[test]
    fn plates_flags_glass_and_posts_are_as_they_usually_are() {
        let told = r##"{"dove": "targa@1:3-3.3x0.6", "testo": ["VIA", "MONVISO"]},
            {"dove": "civico@2:2-2.15x0.15", "testo": "14"},
            {"dove": "bandiera@3:3-3.6x0.6 braccio=0.3 verticale", "testo": "T", "fondo": "#101010", "lettere": "#ffffff"},
            {"dove": "vetrofania@5:1-1.4x1.5", "testo": "sconti", "lettere": "#ffffff"},
            {"dove": "croce@7:3-3.8x0.8 luminosa"},
            {"dove": "cassonetto@5:3-4.2x2 arcuata=0.8", "fondo": "#ffffff"},
            {"dove": "cassonetto@5:3-3.8x0.8 tonda", "fondo": "#ffffff"},
            {"dove": "bandiera@8:3-4.5x1", "fondo": "#ffffff", "testo": "T", "lettere": "#ffffff",
             "campi": [{"posto": [0, 1], "largo": 0.9, "alto": 0.8, "colore": "#1b1f4a"}]},
            {"dove": "totem@9:0-2.4x0.8x0.2 fuori=2", "fondo": "#204080"},
            {"dove": "volant@10:2.4-2.6x3 fuori=1.2", "testo": "BAR", "lettere": "#303030"}"##;
        let (signs, report) = hung(told, 0.0);
        assert_eq!(signs.len(), 10, "{report}");
        assert_eq!(signs[5].outline(), Outline::Arched(0.8));
        assert_eq!(signs[6].outline(), Outline::Round);
        assert_eq!(signs[7].fields()[0].size, Vec2::new(0.9, 0.8));
        assert_eq!(signs[0].kind(), SignKind::Plate { stone: true });
        assert_eq!(signs[1].kind(), SignKind::Plate { stone: false });
        assert!(matches!(signs[2].kind(), SignKind::Flag { arm, .. } if arm == 0.3));
        assert_eq!(signs[2].reading(), Reading::Down);
        assert!(signs[3].off() < -0.2);
        assert!(signs[8].stands().is_some());
        // The cross, the post and the two bare boxes say nothing.
        assert_eq!(
            report.signs,
            SignCount {
                hung: 10,
                blank: 4,
                lit: 1
            }
        );
    }

    #[test]
    fn what_cannot_be_read_or_written_is_left_out_and_said() {
        let told = r##"{"dove": "cartellone@4:3-3.5x3", "testo": "BAR"},
            {"dove": "cassonetto@4:3-3.5", "fondo": "#ffffff"},
            {"dove": "cassonetto@4:3-3.5x3", "testo": "BAR", "fondo": "#ffffff"},
            {"dove": "cassonetto@4:3-3.5x3", "fondo": "bluastro"},
            {"dove": "cassonetto@4:3-3.5x3", "fondo": "#ffffff", "scritta": "BAR"},
            {"dove": "lettere@4:3-3.5x3"},
            {"dove": "lettere@4:3-3.5x3", "testo": "\u4e2d", "lettere": "#000000"},
            {"dove": "lettere@4:3-3.5x3", "testo": "0541 123456", "lettere": "#000000"},
            {"dove": "bandiera@4:2-2.5x1", "fondo": "#000000"},
            {"dove": "cassonetto@4:3-3.5x90", "fondo": "#ffffff"}"##;
        let (signs, report) = hung(told, 0.0);
        assert_eq!(signs, []);
        let count = |reason: &str| report.left_out.get(reason).map_or(0, Vec::len);
        let found = [UNREADABLE, UNSAYABLE, PRIVATE, LOW, SENSELESS].map(count);
        assert_eq!(found, [6, 1, 1, 1, 1], "{report}");
        assert!(report.left_out[UNREADABLE][0].contains("way/1"));
        // A file that is no such file is an error.
        assert!(parse(b"[]").is_err());
    }
}
