//! A castle somebody measured work by work and wrote in the corrections
//! (`castle:*`): Castel Sismondo at Rimini.
//!
//! See `docs/DATI.md`, «Castelli misurati». Points are metres east and north
//! of `castle:position`, heights metres above the sea. One piece that
//! cannot be read, or measures that do not hold together, leave the block
//! the map draws, and the report says so.

use glam::Vec2;
use rimini_domain::castle::{
    Castle, CastleSpec, Closure, Corbelled, Cover, Crown, Feature, Head, Loggia, Passage, Skin,
    Slope, Span, Tear, Work, WorkSpec,
};
use rimini_domain::city::{Colour, ElementId};
use rimini_domain::geo::{LatLon, Projection};

use crate::raw::Tags;
use crate::tags::{self, get};

/// The key that turns a building into a castle.
pub(crate) const POSITION: &str = "castle:position";
const WORK: &str = "castle:work:";
const SIDE: &str = "castle:side:";
const PASSAGE: &str = "castle:passage:";
const ROOF: &str = "castle:roof:";
const TEAR: &str = "castle:tear:";
/// Bricks nobody told the colour of, over the belt and under it.
const BRICK: (Colour, Colour) = (Colour([176, 140, 116]), Colour([128, 94, 74]));

fn number(text: &str) -> Option<f32> {
    text.trim().parse::<f32>().ok().filter(|n| n.is_finite())
}

fn numbers(text: &str) -> Option<Vec<f32>> {
    text.split_whitespace().map(number).collect()
}

/// `from:to`.
fn span(text: &str) -> Option<Span> {
    let (from, to) = text.split_once(':')?;
    Some((number(from)?, number(to)?))
}

/// `east,north` from the place the castle is told from.
fn point(text: &str, origin: Vec2) -> Option<Vec2> {
    let (east, north) = text.split_once(',')?;
    Some(origin + Vec2::new(number(east)?, number(north)?))
}

/// `east,north,height`.
fn corner(text: &str, origin: Vec2) -> Option<(Vec2, f32)> {
    let (plan, height) = text.rsplit_once(',')?;
    Some((point(plan, origin)?, number(height)?))
}

/// The pieces of a line `word=what; word=what`, looked up by their word.
struct Words<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Words<'a> {
    fn of(text: &'a str) -> Self {
        let split = |piece: &'a str| {
            let (word, what) = piece.split_once('=').unwrap_or((piece, ""));
            (word.trim(), what.trim())
        };
        Self(text.split(';').map(split).collect())
    }

    fn get(&self, word: &str) -> Option<&'a str> {
        let found = self.0.iter().find(|(key, _)| *key == word);
        found.map(|(_, what)| *what)
    }

    /// Only these words may be there: one nobody knows is a mistake.
    fn only(&self, known: &[&str]) -> Option<()> {
        self.0
            .iter()
            .all(|(word, _)| known.contains(word))
            .then_some(())
    }

    fn number(&self, word: &str) -> Option<f32> {
        number(self.get(word)?)
    }

    fn span(&self, word: &str) -> Option<Span> {
        span(self.get(word)?)
    }

    /// As many numbers as asked for: one written alone is for all of them,
    /// and nothing written is `usual`.
    fn each(&self, word: &str, count: usize, usual: f32) -> Option<Vec<f32>> {
        let Some(text) = self.get(word) else {
            return Some(vec![usual; count]);
        };
        match numbers(text)?[..] {
            [alone] => Some(vec![alone; count]),
            ref all if all.len() == count => Some(all.to_vec()),
            _ => None,
        }
    }

    fn colour(&self, word: &str, usual: Colour) -> Option<Colour> {
        self.get(word).map_or(Some(usual), tags::colour)
    }
}

const WORK_WORDS: [&str; 15] = [
    "pianta",
    "scarpa",
    "rotta",
    "cordone",
    "piede",
    "cima",
    "loggia",
    "terrazza",
    "beccatelli",
    "varco",
    "coperto",
    "vetri",
    "intonaco",
    "mattone",
    "mattone_scarpa",
];

fn crown_of(words: &Words) -> Option<Crown> {
    if words.get("coperto").is_some() {
        return Some(Crown::Covered);
    }
    if let Some(text) = words.get("terrazza") {
        let [floor, thick] = numbers(text)?[..] else {
            return None;
        };
        return Some(Crown::Terrace { floor, thick });
    }
    if let Some(text) = words.get("loggia") {
        let [back, foot, sill, pier, beam, eaves, ridge, over] = numbers(text)?[..] else {
            return None;
        };
        return Some(Crown::Loggia(Loggia {
            back,
            foot,
            sill,
            pier,
            beam,
            eaves,
            ridge,
            over,
        }));
    }
    let Some(text) = words.get("beccatelli") else {
        return Some(Crown::Bare);
    };
    let [foot, springing, out, pitch, wide, tip, slope] = numbers(text)?[..] else {
        return None;
    };
    Some(Crown::Corbelled(Corbelled {
        foot,
        springing,
        out,
        arches: (pitch, wide),
        tip,
        slope,
        gap: words.span("varco")?,
    }))
}

fn skin_of(words: &Words) -> Option<Skin> {
    let wall = words.colour("mattone", BRICK.0)?;
    if let Some(text) = words.get("vetri") {
        return Some(Skin::Glazed(wall, span(text)?));
    }
    if let Some(text) = words.get("intonaco") {
        return Some(Skin::Plaster(tags::colour(text)?));
    }
    Some(Skin::Brick(wall, words.colour("mattone_scarpa", BRICK.1)?))
}

fn work_of(name: &str, text: &str, origin: Vec2, tags: &Tags) -> Option<WorkSpec> {
    let words = Words::of(text);
    words.only(&WORK_WORDS)?;
    let plan: Vec<Vec2> = words
        .get("pianta")?
        .split_whitespace()
        .map(|at| point(at, origin))
        .collect::<Option<_>>()?;
    let count = plan.len();
    let top = words.get("cima")?;
    let mut features = Vec::new();
    for (key, told) in tags {
        let Some((of, side)) = key
            .strip_prefix(SIDE)
            .and_then(|rest| rest.rsplit_once(':'))
        else {
            continue;
        };
        if of != name {
            continue;
        }
        // Counted from one, as one counts the sides of a thing.
        let side = side.parse::<usize>().ok()?.checked_sub(1)?;
        for one in told.split(';') {
            features.push((side, feature_of(one)?));
        }
    }
    Some(WorkSpec {
        name: name.to_owned(),
        lean: words.each("scarpa", count, 0.0)?,
        broken: words.each("rotta", count, 0.0)?,
        belt: match words.get("cordone") {
            Some(text) => Some(number(text)?),
            None => None,
        },
        foot: words.number("piede")?,
        tops: match numbers(top)?[..] {
            [alone] => vec![alone; count],
            ref all => all.to_vec(),
        },
        crown: crown_of(&words)?,
        skin: skin_of(&words)?,
        features,
        plan,
    })
}

/// One thing in a side: a word, what it is as wide and as high as, and what
/// else is known of it.
fn feature_of(text: &str) -> Option<Feature> {
    let mut pieces = text.split_whitespace();
    let word = pieces.next()?;
    let rest: Vec<&str> = pieces.collect();
    let boxed = || Some((span(rest.first()?)?, span(rest.get(1)?)?));
    let all = |from: usize| -> Option<Vec<f32>> {
        rest.get(from..)?.iter().map(|text| number(text)).collect()
    };
    match word {
        "finestra" | "porta" => {
            let (x, y) = boxed()?;
            let mut head = Head::Flat;
            let mut closure = if word == "porta" {
                Closure::Door
            } else {
                Closure::Grate
            };
            for how in rest.get(2..)? {
                match *how {
                    "tonda" => head = Head::Round,
                    "acuta" => head = Head::Pointed,
                    "buia" => closure = Closure::Dark,
                    "vetro" => closure = Closure::Glass,
                    "murata" => closure = Closure::Lattice,
                    _ => return None,
                }
            }
            Some(Feature::Opening {
                x,
                y,
                head,
                closure,
            })
        }
        "lastra" | "rilievo" => {
            let (x, y) = boxed()?;
            rest.get(2).is_none().then_some(Feature::Slab {
                x,
                y,
                carved: word == "rilievo",
            })
        }
        "arco_murato" => {
            let [middle, springing, half, ring] = all(0)?[..] else {
                return None;
            };
            Some(Feature::Walled {
                middle,
                springing,
                half,
                ring,
            })
        }
        "buche" => {
            let list = all(0)?;
            let [y, side, ref at @ ..] = list[..] else {
                return None;
            };
            (!at.is_empty()).then(|| Feature::Putlogs {
                y,
                side,
                at: at.to_vec(),
            })
        }
        "mensole" => {
            let (x, y) = boxed()?;
            let [pitch, wide, out] = all(2)?[..] else {
                return None;
            };
            Some(Feature::Stumps {
                x,
                y,
                pitch: (pitch, wide),
                out,
            })
        }
        "erba" => {
            let (x, y) = boxed()?;
            let [count, size] = all(2)?[..] else {
                return None;
            };
            Some(Feature::Weeds {
                x,
                y,
                count: crate::playhouse::count(count)?,
                size,
            })
        }
        "intonaco" => boxed().map(|(x, y)| Feature::Patch { x, y }),
        "maioliche" => Some(Feature::Tiles {
            x: span(rest.first()?)?,
            y: number(rest.get(1)?)?,
        }),
        _ => None,
    }
}

fn passage_of(text: &str, origin: Vec2) -> Option<Passage> {
    let words = Words::of(text);
    words.only(&["da", "a", "larga", "arco", "tondo", "acuto", "pietra"])?;
    Some(Passage {
        from: point(words.get("da")?, origin)?,
        to: point(words.get("a")?, origin)?,
        width: words.number("larga")?,
        arch: words.span("arco")?,
        head: if words.get("acuto").is_some() {
            Head::Pointed
        } else if words.get("tondo").is_some() {
            Head::Round
        } else {
            Head::Flat
        },
        framed: words.get("pietra").is_some(),
    })
}

fn slopes_of(text: &str, origin: Vec2) -> Option<Vec<Slope>> {
    let (cover, text) = text
        .strip_prefix("lamiera")
        .map_or((Cover::Tiles, text), |rest| (Cover::Sheet, rest));
    text.split('|')
        .map(|slope| {
            let corners = slope
                .split_whitespace()
                .map(|at| corner(at, origin))
                .collect::<Option<Vec<_>>>()?;
            Slope::new(corners, cover).ok()
        })
        .collect()
}

fn tear_of(text: &str, origin: Vec2) -> Option<Tear> {
    let words = Words::of(text);
    words.only(&["da", "a", "verso", "larga", "sporge"])?;
    let towards = words.number("verso")?.to_radians();
    let (east, north) = rimini_domain::math::sin_cos(towards);
    Some(Tear {
        from: corner(words.get("da")?, origin)?,
        to: corner(words.get("a")?, origin)?,
        towards: Vec2::new(east, north),
        size: (words.number("larga")?, words.number("sporge")?),
    })
}

/// What the corrections write of a castle, if all of it can be read.
fn read(tags: &Tags, id: ElementId, projection: &Projection) -> Option<CastleSpec> {
    let (lat, lon) = get(tags, POSITION)?.split_once(';')?;
    let place = LatLon::new(lat.trim().parse().ok()?, lon.trim().parse().ok()?).ok()?;
    let origin = projection.to_plan(place);
    let under = |key: &'static str| {
        tags.iter()
            .filter_map(move |(name, text)| Some((name.strip_prefix(key)?, text.as_str())))
    };
    let works = under(WORK)
        .map(|(name, text)| work_of(name, text, origin, tags))
        .collect::<Option<Vec<_>>>()?;
    // A side of a work nobody told is a name written wrong.
    let known = |name: &str| works.iter().any(|work| work.name == name);
    let told = under(SIDE).all(|(rest, _)| rest.rsplit_once(':').is_some_and(|(of, _)| known(of)));
    if !told {
        return None;
    }
    Some(CastleSpec {
        id,
        name: get(tags, "name").map(str::to_owned),
        ground: number(get(tags, "castle:ground")?)?,
        works,
        passages: under(PASSAGE)
            .map(|(_, text)| passage_of(text, origin))
            .collect::<Option<_>>()?,
        roofs: under(ROOF)
            .map(|(_, text)| slopes_of(text, origin))
            .collect::<Option<Vec<_>>>()?
            .concat(),
        tears: under(TEAR)
            .map(|(_, text)| tear_of(text, origin))
            .collect::<Option<_>>()?,
    })
}

/// The castle a building is, if somebody told its works; an error when what
/// is written cannot be read or does not hold together.
pub(crate) fn castle_of(
    tags: &Tags,
    id: ElementId,
    projection: &Projection,
) -> Option<Result<Castle, String>> {
    get(tags, POSITION)?;
    let Some(spec) = read(tags, id, projection) else {
        return Some(Err("una parola che non si legge".to_owned()));
    };
    // Which of its works is wrong, so that whoever wrote it finds it.
    let wrong = spec.works.iter().find_map(|work| {
        let problem = Work::new(work.clone()).err()?;
        Some(format!("{}: {problem}", work.name))
    });
    Some(Castle::new(spec).map_err(|problem| wrong.unwrap_or_else(|| problem.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WRITTEN: [(&str, &str); 9] = [
        ("name", "Rocca di prova"),
        ("castle:position", "44.0600;12.5650"),
        ("castle:ground", "7.5"),
        (
            "castle:work:torre",
            "pianta=0,0 9,0 9,8 0,8; scarpa=.3 .3 0 .3; cordone=14; piede=6.5; cima=19.5; \
             loggia=.1 19.5 19.5 1 20.3 20.9 22.9 .6; mattone=#b09078",
        ),
        (
            "castle:side:torre:1",
            "finestra 4:4.8 15:16.2 tonda; rilievo 3:5 17:18; buche 14.6 .12 1 2.5 6; erba 0:9 8:13 25 .6",
        ),
        (
            "castle:work:porta",
            "pianta=9.5,1 15.5,1 15.5,4 9.5,4; piede=6.5; cima=19.4; \
             beccatelli=16.8 18.4 .4 .97 .5 20.4 1.2; varco=2.7:3.3",
        ),
        (
            "castle:passage:portale",
            "da=12.5,.5; a=12.5,4.5; larga=2.1; arco=9.3:10.7; acuto; pietra",
        ),
        (
            "castle:roof:sala",
            "0,10,12 9,10,12 9,14,14 0,14,14 | 9,18,12 0,18,12 0,14,14 9,14,14",
        ),
        (
            "castle:tear:becco",
            "da=20,0,8; a=20,1,14; verso=90; larga=.5; sporge=.3",
        ),
    ];

    fn told(change: Option<(&str, &str)>) -> Option<Result<Castle, String>> {
        let mut tags: Tags = WRITTEN
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        if let Some((key, value)) = change {
            tags.insert(key.to_owned(), value.to_owned());
        }
        let projection = Projection::around(LatLon::new(44.06, 12.565).expect("a place"));
        castle_of(&tags, ElementId(7), &projection)
    }

    #[test]
    fn a_castle_is_read_work_by_work() {
        let castle = told(None).expect("a castle").expect("whole");
        assert_eq!(castle.name(), Some("Rocca di prova"));
        assert_eq!((castle.works().len(), castle.roofs().len()), (2, 2));
        let tower = castle
            .works()
            .iter()
            .find(|work| work.measures().name == "torre")
            .expect("the tower");
        let measures = tower.measures();
        assert_eq!(measures.features.len(), 4);
        assert!(matches!(
            measures.features[3].1,
            Feature::Weeds { count: 25, .. }
        ));
        assert_eq!(measures.belt, Some(14.0));
        assert_eq!(measures.lean, [0.3, 0.3, 0.0, 0.3]);
        assert!(matches!(measures.crown, Crown::Loggia(made) if made.eaves == 20.9));
        assert!(matches!(
            measures.features[0],
            (
                0,
                Feature::Opening {
                    head: Head::Round,
                    closure: Closure::Grate,
                    ..
                }
            )
        ));
        assert!(castle.passages()[0].framed);
        assert!((castle.tears()[0].towards - Vec2::X).length() < 1e-5);
    }

    #[test]
    fn a_word_nobody_knows_or_a_measure_that_does_not_fit_leaves_it_out() {
        for (key, value) in [
            ("castle:position", "44.06"),
            ("castle:ground", "alto"),
            ("castle:side:torre:1", "balcone 1:2 15:16"),
            ("castle:side:torre:0", "finestra 1:2 15:16"),
            ("castle:side:tore:1", "finestra 1:2 15:16"),
            ("castle:side:torre:2", "finestra 1:2 15:16 storta"),
            ("castle:side:torre:1", "erba 1:8 8:13 2.5 .6"),
            ("castle:side:torre:1", "erba 1:8 8:13 300 .6"),
            (
                "castle:work:torre",
                "pianta=0,0 9,0 9,8 0,8; piede=6; cima=19 19",
            ),
            (
                "castle:work:torre",
                "pianta=0,0 9,0 9,8 0,8; piede=6; cima=19; merli=3",
            ),
            (
                "castle:work:torre",
                "pianta=0,0 0,8 9,8 9,0; piede=6; cima=19",
            ),
            ("castle:side:torre:3", "finestra 8:12 15:16"),
            ("castle:passage:portale", "da=12,0; a=12,5; larga=2; arco=9"),
            ("castle:roof:sala", "0,10,12 9,10,12"),
        ] {
            assert!(
                matches!(told(Some((key, value))), Some(Err(_))),
                "{key}={value}"
            );
        }
        let projection = Projection::around(LatLon::new(44.06, 12.565).expect("a place"));
        assert!(castle_of(&Tags::new(), ElementId(7), &projection).is_none());
    }
}
