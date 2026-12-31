//! Houses told from the rest of their block.
//!
//! The map draws many blocks of an old town as one building, and what is
//! written of an element of the map holds for all of it. Somebody who looked
//! at one house writes it down with the corrections, under the element it
//! is part of (`way/123`), in a list called `case`: each house with the two
//! ends of its front on the wall along the street (`da` and `a`, as
//! `[latitude, longitude]`), how deep it goes if that was measured
//! (`profonda`, metres), and what it looks like, in the words of the map
//! where the map has them (`building:levels`, `building:colour`,
//! `building:material`, `roof:shape`, `roof:colour`, `roof:height`,
//! `height`, `building`, `name`, and the front on an arcade, `front:*`) and
//! in ours where it has none (`gronda`: the eaves, metres above the ground;
//! `finestre`: how many window axes the front has; `portone`: which of
//! them has the door, or `no`; `botteghe`: `yes` or `no`; `persiane`: `no`,
//! `yes` or their colour; `marcapiani`, `cornici`, `zoccolo`, `timpano`:
//! `yes` or `no`; `fianchi`: whether its sides are those of the block;
//! `fronte`: `curvo`, where it goes round with its wall;
//! `sporto`: the edge of its roof seen from the street, `grondaia`: the
//! colour of its gutter, `porta`: that of its door, `ringhiera_tetto`: that of
//! the railing round the terrace on its roof;
//! `muri`: its walls opening by opening, see [`crate::seen`]; `patina`: what
//! the years left on them, see [`crate::patina`]). Whatever starts with `_`
//! is a note for people.
//!
//! The block is then cut ([`settle`]): each house takes the ground behind
//! its front, and becomes a building of its own with its floors, its
//! colour, its roof, its back; what is left of the block is told into its
//! bodies by the heights measured over it, as a block nobody described
//! (see [`crate::volumes`] and `docs/adr/0010`). A house that cannot be
//! read or does not fit is left out and said in the report: the block
//! stays as it would have been.

use std::collections::BTreeMap;

use glam::Vec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use rimini_domain::city::{
    Building, BuildingKind, BuildingSpec, Colour, ElementError, ElementId, ElementSource,
};
use rimini_domain::front::ArcadeFrontSpec;
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::hung::{RoofEdge, Soffit};
use rimini_domain::lot::{
    Door, Feature, Flanks, GroundFloor, HouseLook, Lot, LotError, LotSpec, MOST_BAYS, Shutters,
    fitted,
};
use rimini_domain::patina::Patina;
use rimini_domain::seen::SeenWallsSpec;
use rimini_domain::seen::Side;
use rimini_domain::shape::Polygon;

use crate::ImportError;
use crate::convert::{
    RoofsSeen, Survey, bodies_of, building_kind, finish, fit_front, front_of, level_top,
    look_from_above, roof_shape,
};
use crate::eaves::{Said, Standing};
use crate::geometry::inside;
use crate::raw::Tags;
use crate::report::Report;
use crate::tags;
use crate::volumes::{self, area, tidy};

/// A ring of points, and an outline with its holes, as `i_overlay` wants them.
type Ring = Vec<[f32; 2]>;
type Shape = Vec<Ring>;

/// The word of the corrections under which the houses of a block are listed.
pub(crate) const LIST: &str = "case";

/// The smallest ground a house stands on, in m².
const SMALLEST_HOUSE: f32 = 8.0;
/// What is left of a block next to a house, if it is narrower than this (in
/// metres) or smaller than [`CRUMB`], is not a building of its own: where
/// the ends of a front are known to a couple of metres, it is the house.
const SLIVER: f32 = 2.5;
/// See [`SLIVER`]: in m².
const CRUMB: f32 = 12.0;
/// What is left of a block and is smaller than this, in m², is nothing.
const SCRAP: f32 = 3.0;
/// What is left around the houses of a block and is on average thinner than
/// this, in metres, is the difference between two maps, not a building: it
/// may go round corners, so its box says nothing.
const SHELL: f32 = 1.2;
/// How far the map may bend a front on piers that is straight, in metres.
const BENT: f32 = 0.8;
/// How far a roof reaches past a side where the next house stands against
/// it, in metres.
const BESIDE_A_HOUSE: f32 = 0.08;
/// A corner where an outline turns back on itself closer than this, in
/// metres, is a spike left by a cut along a wall, not a corner.
const SPIKE: f32 = 0.12;
/// The lowest and the highest roof a house has over its eaves where both
/// its eaves and its top are known, in metres.
const ROOF_RISE: (f32, f32) = (0.3, 6.0);

/// The words of the map a house may be described with, besides those of a
/// front on an arcade (`front:*`).
const WORDS: [&str; 12] = [
    "building",
    "building:levels",
    "building:colour",
    "building:color",
    "building:material",
    "building:facade:material",
    "roof:shape",
    "roof:colour",
    "roof:color",
    "roof:height",
    "height",
    "name",
];

/// One house, as it is written.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    from: [f64; 2],
    to: [f64; 2],
    depth: Option<f32>,
    kind: Option<BuildingKind>,
    name: Option<String>,
    /// The top of its roof above the ground, where somebody measured it.
    height: Option<f32>,
    /// How much its roof rises over its eaves, where somebody measured it.
    roof_height: Option<f32>,
    /// Its front on an arcade, if it has one.
    front: Option<ArcadeFrontSpec>,
    look: HouseLook,
    /// What somebody saw in its walls, opening by opening.
    seen: Option<SeenWallsSpec>,
    /// Its own plan, where it is not a rectangle behind its front.
    plan: Vec<[f64; 2]>,
    /// The courtyard inside it, where the map draws none.
    yard: Vec<[f64; 2]>,
    /// The colour of its gutter, for the edge of its roof.
    gutter: Option<Colour>,
    /// What the years left on its walls, where somebody said.
    patina: Option<Patina>,
}

/// The houses somebody described, by the element of the map they are part
/// of. One that cannot be read is kept with what is wrong with it: it is
/// left out, and the report says why.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Houses(BTreeMap<String, Vec<Result<Entry, String>>>);

/// A number of the file as a measure in metres.
fn measure(value: &serde_json::Value) -> Option<f32> {
    match value {
        serde_json::Value::Number(number) => number.as_f64().map(|metres| metres as f32),
        serde_json::Value::String(text) => tags::metres(text),
        _ => None,
    }
}

/// A place of the file: `[latitude, longitude]`.
fn place(value: &serde_json::Value) -> Option<[f64; 2]> {
    let pair = value.as_array().filter(|pair| pair.len() == 2)?;
    Some([pair[0].as_f64()?, pair[1].as_f64()?])
}

/// A plan of the file: a list of places, at least three.
fn plan(value: &serde_json::Value) -> Option<Vec<[f64; 2]>> {
    let places: Option<Vec<_>> = value.as_array()?.iter().map(place).collect();
    places.filter(|places| places.len() >= 3)
}

/// A count of the file: a whole number from one up.
fn count(value: &serde_json::Value) -> Option<u8> {
    let number = match value {
        serde_json::Value::Number(number) => number.as_u64(),
        serde_json::Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }?;
    u8::try_from(number).ok().filter(|count| *count >= 1)
}

/// A yes or a no of the file.
fn yes_or_no(value: &serde_json::Value) -> Option<bool> {
    match value {
        serde_json::Value::Bool(flag) => Some(*flag),
        serde_json::Value::String(text) => match text.trim() {
            "no" => Some(false),
            "yes" | "sì" | "si" => Some(true),
            _ => None,
        },
        _ => None,
    }
}

/// Something a front has (`yes`) or has not (`no`).
fn feature(value: &serde_json::Value) -> Option<Feature> {
    yes_or_no(value).map(|has| {
        if has {
            Feature::Present
        } else {
            Feature::Absent
        }
    })
}

/// Where the sides of a house run: `dritti` (square with the front) or
/// `isolato` (along those of its block).
fn flanks(value: &serde_json::Value) -> Option<Flanks> {
    match value.as_str()?.trim() {
        "dritti" => Some(Flanks::Square),
        "isolato" => Some(Flanks::OfTheBlock),
        _ => None,
    }
}

/// The shutters of a house: `no`, `yes`, or the colour they are painted.
fn shutters(value: &serde_json::Value) -> Option<Shutters> {
    match (yes_or_no(value), value) {
        (Some(false), _) => Some(Shutters::Absent),
        (Some(true), _) => Some(Shutters::Present),
        (None, serde_json::Value::String(text)) => tags::colour(text.trim()).map(Shutters::Painted),
        _ => None,
    }
}

/// The street door of a house: `no`, or the window axis it is in.
fn door(value: &serde_json::Value) -> Option<Door> {
    match yes_or_no(value) {
        Some(false) => Some(Door::Absent),
        Some(true) => None,
        None => count(value)
            .filter(|bay| *bay <= MOST_BAYS)
            .map(Door::InBay),
    }
}

/// The edge of the roof seen from the street: `reach legno #colour`, with
/// `liscio` for one without rafters, and `sinistra=`, `destra=` for how far
/// it reaches past the two sides (a hand, if nobody says: a house there).
fn roof_edge(text: &str) -> Option<RoofEdge> {
    let mut words = text.split_whitespace();
    let reach: f32 = words.next()?.replace(',', ".").parse().ok()?;
    let soffit = match words.next()? {
        "legno" => Soffit::Rafters,
        "liscio" => Soffit::Smooth,
        _ => return None,
    };
    let colour = tags::colour(words.next()?)?;
    let mut sides = (BESIDE_A_HOUSE, BESIDE_A_HOUSE);
    for word in words {
        let (side, reach) = word.split_once('=')?;
        let reach = reach.replace(',', ".").parse().ok()?;
        match side {
            "sinistra" => sides.0 = reach,
            "destra" => sides.1 = reach,
            _ => return None,
        }
    }
    RoofEdge::new(reach, sides, soffit, colour)
}

/// The words of ours a house is described with: whether `word` is one, and
/// then what is wrong with its value, if anything.
fn our_word(house: &mut Entry, word: &str, value: &serde_json::Value) -> Option<Result<(), ()>> {
    let read = match word {
        "profonda" => measure(value).map(|depth| house.depth = Some(depth)),
        "gronda" => measure(value).map(|eaves| house.look.eaves = Some(eaves)),
        "finestre" => count(value).map(|bays| house.look.bays = Some(bays)),
        "portone" => door(value).map(|door| house.look.door = door),
        "botteghe" => yes_or_no(value).map(|shops| {
            house.look.ground_floor = if shops {
                GroundFloor::Shops
            } else {
                GroundFloor::Homes
            };
        }),
        "persiane" => shutters(value).map(|shutters| house.look.shutters = shutters),
        "marcapiani" => feature(value).map(|courses| house.look.courses = courses),
        "cornici" => feature(value).map(|surrounds| house.look.surrounds = surrounds),
        "zoccolo" => feature(value).map(|plinth| house.look.plinth = plinth),
        "timpano" => feature(value).map(|gable| house.look.gable = gable),
        "sporto" => value.as_str().and_then(roof_edge).map(|edge| {
            let gutter = house.gutter;
            house.look.edge = Some(edge.guttered(gutter));
        }),
        "grondaia" => value.as_str().and_then(tags::colour).map(|colour| {
            house.gutter = Some(colour);
            house.look.edge = house.look.edge.map(|edge| edge.guttered(Some(colour)));
        }),
        "porta" => value.as_str().and_then(tags::colour).map(|colour| {
            house.look.door_colour = Some(colour);
        }),
        "ringhiera_tetto" => value.as_str().and_then(tags::colour).map(|colour| {
            house.look.terrace_rail = Some(colour);
        }),
        "fianchi" => flanks(value).map(|flanks| house.look.flanks = flanks),
        "fronte" => (value.as_str() == Some("curvo")).then(|| house.look.curved = true),
        "pianta" => plan(value).map(|plan| house.plan = plan),
        "cortile" => plan(value).map(|yard| house.yard = yard),
        _ => return None,
    };
    Some(read.ok_or(()))
}

/// What the words of the map say of a house. Each word that is there must
/// say something.
fn map_words(house: &mut Entry, words: &Tags) -> Result<(), String> {
    let said = |keys: [&str; 2]| keys.iter().any(|key| words.contains_key(*key));
    let colour = |keys: [&str; 2]| keys.iter().find_map(|key| tags::get(words, key));
    house.look.levels = tags::get(words, "building:levels").and_then(tags::levels);
    house.look.finish = finish(words);
    house.look.wall_colour = colour(["building:colour", "building:color"]).and_then(tags::colour);
    house.look.roof = roof_shape(words);
    house.look.roof_colour = colour(["roof:colour", "roof:color"]).and_then(tags::colour);
    house.kind = building_kind(words);
    house.name = tags::get(words, "name").map(str::to_owned);
    house.height = tags::length(words, "height");
    house.roof_height = tags::length(words, "roof:height");
    house.front = front_of(words);
    let understood = [
        (["building:levels"; 2], house.look.levels.is_some()),
        (
            ["building:material", "building:facade:material"],
            house.look.finish.is_some(),
        ),
        (
            ["building:colour", "building:color"],
            house.look.wall_colour.is_some(),
        ),
        (["roof:shape"; 2], house.look.roof.is_some()),
        (
            ["roof:colour", "roof:color"],
            house.look.roof_colour.is_some(),
        ),
        (["building"; 2], house.kind.is_some()),
        (["height"; 2], house.height.is_some()),
        (["roof:height"; 2], house.roof_height.is_some()),
        (["front:arcade"; 2], house.front.is_some()),
    ];
    match understood.iter().find(|(keys, read)| said(*keys) && !read) {
        Some((keys, _)) => Err(format!("{}: its value cannot be read", keys[0])),
        None => Ok(()),
    }
}

/// One house of the file. A word nobody understands is an error: the file
/// is ours, and a slip of the pen there would otherwise say nothing.
fn entry(value: &serde_json::Value) -> Result<Entry, String> {
    let words = value.as_object().ok_or("a house is written in braces")?;
    let mut house = Entry {
        from: [0.0; 2],
        to: [0.0; 2],
        depth: None,
        kind: None,
        name: None,
        height: None,
        roof_height: None,
        front: None,
        look: HouseLook::default(),
        seen: None,
        plan: Vec::new(),
        yard: Vec::new(),
        gutter: None,
        patina: None,
    };
    let (mut ends, mut of_the_map) = (0, Tags::new());
    for (word, value) in words {
        let unreadable = || format!("{word}: {value} cannot be read");
        match word.as_str() {
            note if note.starts_with('_') => {}
            "da" => {
                house.from = place(value).ok_or_else(unreadable)?;
                ends += 1;
            }
            "a" => {
                house.to = place(value).ok_or_else(unreadable)?;
                ends += 1;
            }
            "muri" => house.seen = Some(crate::seen::walls(value)?),
            // Read once it is known where the walls look.
            worn if crate::patina::WORDS.iter().any(|(known, _)| *known == worn) => {}
            known if WORDS.contains(&known) || known.starts_with("front:") => {
                let text = match value {
                    serde_json::Value::String(text) => text.clone(),
                    serde_json::Value::Number(number) => number.to_string(),
                    _ => return Err(unreadable()),
                };
                of_the_map.insert(word.clone(), text);
            }
            other => match our_word(&mut house, other, value) {
                Some(Ok(())) => {}
                Some(Err(())) => return Err(unreadable()),
                None => return Err(format!("{word}: not a word a house is described with")),
            },
        }
    }
    if ends != 2 {
        return Err("the two ends of the front (da, a) are missing".to_owned());
    }
    map_words(&mut house, &of_the_map)?;
    let said = |word: &str| Some(words.get(word)?.as_str().unwrap_or_default().to_owned());
    let walls = crate::patina::walls_of(house.from, house.to);
    house.patina = crate::patina::written(&said, &walls).transpose()?;
    Ok(house)
}

/// Reads the houses written with the corrections: under an element, the
/// list called [`LIST`]. Only a file that is not what corrections are is an
/// error; a house that cannot be read is kept as such, to be left out.
pub(crate) fn parse_houses(bytes: &[u8]) -> Result<Houses, ImportError> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_slice(bytes)
        .map_err(|source| ImportError::Corrections(source.to_string()))?;
    let mut houses = BTreeMap::new();
    for (element, known) in all {
        if element.starts_with('_') {
            continue;
        }
        let Some(list) = known.get(LIST) else {
            continue;
        };
        let of_element = match list.as_array() {
            Some(list) => list.iter().map(entry).collect(),
            None => vec![Err("a list of houses is expected".to_owned())],
        };
        houses.insert(element, of_element);
    }
    Ok(Houses(houses))
}

/// Why a house was left out, as the report says it.
fn reason(error: LotError) -> &'static str {
    match error {
        LotError::Measure => "casa dalle misure senza senso",
        LotError::OffTheWall => "casa che non sta sul muro del suo isolato",
        LotError::TooNarrow => "casa dal fronte troppo stretto",
        LotError::AroundACorner => "casa il cui fronte gira l'angolo",
        LotError::Crowded => "casa con più finestre di quante ne entrano nel suo fronte",
        LotError::Overlap => "casa sul muro di un'altra casa",
    }
}

const UNREADABLE: &str = "casa scritta in un modo che non si legge";
const NOT_A_BUILDING: &str = "casa su un elemento che non è un edificio della mappa";
const ON_AN_ARCADE: &str = "casa su un edificio dalla facciata a portico";
const OFF_ITS_WALLS: &str = "muri descritti che non entrano nella loro casa";
const NO_GROUND: &str = "casa senza posto nel suo isolato";

/// What became of each house of the file, element by element: a relation
/// may draw several blocks, and a house is of the one whose wall it is on.
#[derive(Debug, Default)]
pub(crate) struct Tally(BTreeMap<(String, usize), Result<(), &'static str>>);

impl Tally {
    fn placed(&self, element: &str, index: usize) -> bool {
        matches!(self.0.get(&(element.to_owned(), index)), Some(Ok(())))
    }

    fn place(&mut self, element: &str, index: usize) {
        self.0.insert((element.to_owned(), index), Ok(()));
    }

    /// A house found no place here; unless another outline of its element
    /// takes it, this is why. "Not on the wall" gives way to any better reason.
    fn refuse(&mut self, element: &str, index: usize, why: &'static str) {
        let known = self
            .0
            .entry((element.to_owned(), index))
            .or_insert(Err(why));
        if *known == Err(reason(LotError::OffTheWall)) {
            *known = Err(why);
        }
    }

    /// Writes what became of the houses into the report: how many stand,
    /// and each of those left out with its reason.
    pub(crate) fn close(self, houses: &Houses, report: &mut Report) {
        for (element, list) in &houses.0 {
            for (index, house) in list.iter().enumerate() {
                let label = format!("{element} casa {}", index + 1);
                match (house, self.0.get(&(element.clone(), index))) {
                    (Err(problem), _) => {
                        report.houses.1 += 1;
                        report.leave_out(UNREADABLE, &format!("{label} ({problem})"));
                    }
                    (Ok(_), Some(Ok(()))) => report.houses.0 += 1,
                    (Ok(_), Some(Err(why))) => {
                        report.houses.1 += 1;
                        report.leave_out(why, &label);
                    }
                    (Ok(_), None) => {
                        report.houses.1 += 1;
                        report.leave_out(NOT_A_BUILDING, &label);
                    }
                }
            }
        }
    }
}

/// A house with its place among those written for its element, fitted to
/// the wall of its block.
#[derive(Debug, Clone, Copy)]
struct Placed<'a> {
    index: usize,
    lot: Lot,
    house: &'a Entry,
}

impl Houses {
    /// What the years left on the houses of an element, each with the id its
    /// house has in the city, if it found its place there.
    pub(crate) fn worn(&self, label: &str, block: ElementId) -> Vec<(ElementId, Patina)> {
        let Some(list) = self.0.get(label) else {
            return Vec::new();
        };
        (list.iter().enumerate())
            .filter_map(|(index, house)| {
                let patina = house.as_ref().ok()?.patina.clone()?;
                Some((part_id(block, false, index), patina))
            })
            .collect()
    }

    /// The houses written for an element that stand on the wall of one of
    /// its outlines, fitted to it.
    fn on(
        &self,
        element: &str,
        outline: &Polygon,
        yards: &[Polygon],
        projection: &Projection,
        tally: &mut Tally,
    ) -> Vec<Placed<'_>> {
        let Some(list) = self.0.get(element) else {
            return Vec::new();
        };
        let plan = |[latitude, longitude]: [f64; 2]| {
            LatLon::new(latitude, longitude)
                .ok()
                .map(|place| projection.to_plan(place))
        };
        // Those that can be read and another outline of the element has
        // not taken already.
        let waiting: Vec<(usize, &Entry)> = list
            .iter()
            .enumerate()
            .filter(|(index, _)| !tally.placed(element, *index))
            .filter_map(|(index, house)| Some((index, house.as_ref().ok()?)))
            .collect();
        let specs = waiting.iter().map(|(_, house)| LotSpec {
            // A place that is not on Earth is not on the wall either.
            from: plan(house.from).unwrap_or(Vec2::NAN),
            to: plan(house.to).unwrap_or(Vec2::NAN),
            depth: house.depth,
            look: house.look,
        });
        let mut standing = Vec::new();
        for ((index, house), lot) in waiting.iter().zip(fitted(specs, outline, yards)) {
            match lot {
                Ok(lot) => standing.push(Placed {
                    index: *index,
                    lot,
                    house,
                }),
                Err(error) => tally.refuse(element, *index, reason(error)),
            }
        }
        standing
    }
}

/// The id of a part of a block cut around its houses: house `index` of
/// those written for it, or (`rest`) a piece of what is left. Nothing of
/// the map has it, no body, no piece over a passage.
fn part_id(block: ElementId, rest: bool, index: usize) -> ElementId {
    /// Bits 59 to 61: bodies have the highest, pieces all three, the rings
    /// of a relation the lowest alone.
    const PART: u64 = 0b011 << 59;
    let place = (index as u64) * 2 + u64::from(rest) + 1;
    let mut mixed = block.0 ^ place.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^= mixed >> 31;
    ElementId::of(ElementSource::Derived, PART | (mixed & ((1 << 59) - 1)))
}

/// An outline and its yards as one shape.
fn shape_of(outline: &Polygon, yards: &[Polygon]) -> Shape {
    core::iter::once(outline.points().to_vec())
        .chain(yards.iter().map(|yard| {
            let mut ring = yard.points().to_vec();
            ring.reverse();
            ring
        }))
        .map(|ring| ring.iter().map(Vec2::to_array).collect())
        .collect()
}

/// A ring without the spikes a cut leaves where it runs along a wall of
/// the block: there the two are a hair apart, and what is left between
/// them is a blade with no width.
fn without_spikes(mut ring: Vec<Vec2>) -> Vec<Vec2> {
    let mut index = 0;
    let mut unchanged = 0;
    while ring.len() > 3 && unchanged < ring.len() {
        let count = ring.len();
        let (before, tip, after) = (
            ring[(index + count - 1) % count],
            ring[index % count],
            ring[(index + 1) % count],
        );
        let (back, on) = (before - tip, after - tip);
        // Both sides leave the tip the same way, and the shorter lies
        // along the longer.
        let (short, long) = if back.length() < on.length() {
            (back, on)
        } else {
            (on, back)
        };
        let blade = back.dot(on) > 0.0 && short.perp_dot(long.normalize_or_zero()).abs() < SPIKE;
        if blade {
            ring.remove(index % count);
            index = (index % count).saturating_sub(1);
            unchanged = 0;
        } else {
            index = (index + 1) % count;
            unchanged += 1;
        }
    }
    ring
}

/// A shape as an outline and its yards, if it is a ground one can build on.
fn ground_of(shape: &Shape) -> Option<(Polygon, Vec<Polygon>)> {
    let mut rings = shape.iter().map(|ring| without_spikes(tidy(ring)));
    let outline = Polygon::new(rings.next()?).ok()?;
    let yards = rings.filter_map(|ring| Polygon::new(ring).ok()).collect();
    Some((outline, yards))
}

/// How much ground a shape covers, in m².
fn size(shape: &Shape) -> f32 {
    let ring = |ring: &Ring| {
        area(
            &ring
                .iter()
                .copied()
                .map(Vec2::from_array)
                .collect::<Vec<_>>(),
        )
    };
    let mut rings = shape.iter().map(ring);
    rings.next().unwrap_or(0.0) - rings.sum::<f32>()
}

/// How thick a shape is on average, in metres: its ground shared out along
/// half of its edges, those of its yards too.
fn thickness(shape: &Shape) -> f32 {
    let around = |ring: &Ring| -> f32 {
        let next = ring.iter().cycle().skip(1);
        ring.iter()
            .zip(next)
            .map(|(a, b)| Vec2::from_array(*a).distance(Vec2::from_array(*b)))
            .sum()
    };
    2.0 * size(shape) / shape.iter().map(around).sum::<f32>().max(f32::EPSILON)
}

/// Whether a point is on the ground of a shape.
fn covers(shape: &Shape, point: Vec2) -> bool {
    let within = |ring: &Ring| {
        inside(
            &ring
                .iter()
                .copied()
                .map(Vec2::from_array)
                .collect::<Vec<_>>(),
            point,
        )
    };
    let mut rings = shape.iter();
    rings.next().is_some_and(within) && !rings.any(within)
}

/// A house by its place among those written for its element, and the
/// ground it stands on.
type Grounded = ((usize, Lot), Shape);

/// The ground of a block as its houses share it: each house the ground
/// behind its front, the first to come where two would overlap; then what
/// is left. A house that finds no ground of its own is refused; and all of
/// them, if what they leave of the block is no ground to build on.
fn grounds(
    footprint: &Shape,
    lots: Vec<(usize, Lot)>,
    plan: &dyn Fn(&(usize, Lot)) -> Vec<Vec2>,
    doorstep: &dyn Fn(&Lot) -> Vec2,
    refuse: &mut dyn FnMut(usize),
) -> (Vec<Grounded>, Vec<Shape>) {
    let footprint = vec![footprint.clone()];
    let mut taken: Vec<Shape> = Vec::new();
    let mut houses: Vec<Grounded> = Vec::new();
    for placed in lots {
        let lot = &placed.1;
        let ground: Vec<Shape> = vec![vec![plan(&placed).iter().map(Vec2::to_array).collect()]];
        let mut free = ground.overlay(&footprint, OverlayRule::Intersect, FillRule::NonZero);
        if !taken.is_empty() {
            free = free.overlay(&taken, OverlayRule::Difference, FillRule::NonZero);
        }
        let at_the_door = doorstep(lot);
        let own = free.into_iter().find(|shape| {
            covers(shape, at_the_door)
                && size(shape) >= SMALLEST_HOUSE
                && ground_of(shape).is_some()
        });
        match own {
            Some(shape) => {
                taken.push(shape.clone());
                houses.push((placed, shape));
            }
            None => refuse(placed.0),
        }
    }
    if houses.is_empty() {
        return (houses, Vec::new());
    }
    let mut rest = Vec::new();
    for shape in footprint.overlay(&taken, OverlayRule::Difference, FillRule::NonZero) {
        if thickness(&shape) < SHELL && size(&shape) >= CRUMB {
            continue;
        }
        let ground = ground_of(&shape);
        if ground.is_none() && size(&shape) >= CRUMB {
            // Better the block as it was than a hole in the town.
            for (placed, _) in &houses {
                refuse(placed.0);
            }
            return (Vec::new(), Vec::new());
        }
        let crumb = size(&shape) < CRUMB
            || ground.is_none_or(|(outline, _)| outline.oriented_box().half_width * 2.0 < SLIVER);
        // A crumb goes to the first house it touches.
        let joined = crumb
            && houses.iter_mut().any(|(_, house)| {
                let both = vec![house.clone()].overlay(
                    &vec![shape.clone()],
                    OverlayRule::Union,
                    FillRule::NonZero,
                );
                let one = both.len() == 1 && ground_of(&both[0]).is_some();
                if one {
                    house.clone_from(&both[0]);
                }
                one
            });
        if !joined && size(&shape) >= SCRAP {
            rest.push(shape);
        }
    }
    (houses, rest)
}

/// What a block is like, for the houses cut out of it.
pub(crate) struct Block<'a> {
    /// As the map and the corrections describe it, before anybody looked
    /// at it from the air.
    pub spec: &'a BuildingSpec,
    /// Its name in the map: `way/123`.
    pub label: &'a str,
    /// The building it makes, whole.
    pub whole: &'a Building,
    /// Whether nobody wrote how high it is: then what is left of it is told
    /// into its bodies by the heights measured over it.
    pub silent: bool,
}

impl<'a> Block<'a> {
    /// A block: what is written of it, its name in the map, the building
    /// it makes whole, and whether nobody wrote how high it is.
    pub(crate) fn of(
        spec: &'a BuildingSpec,
        label: &'a str,
        whole: &'a Building,
        silent: bool,
    ) -> Self {
        Self {
            spec,
            label,
            whole,
            silent,
        }
    }
}

/// Places of the file as points of the plan.
fn on_the_plan(places: &[[f64; 2]], projection: &Projection) -> Vec<Vec2> {
    let place = |[latitude, longitude]: &[f64; 2]| LatLon::new(*latitude, *longitude).ok();
    places
        .iter()
        .filter_map(place)
        .map(|place| projection.to_plan(place))
        .collect()
}

/// The house on a piece of ground of its block.
/// Whether the front of a house was seen open on piers.
fn stands_on_piers(house: &Entry) -> bool {
    house.seen.as_ref().is_some_and(|walls| {
        walls
            .portico
            .as_ref()
            .is_some_and(|portico| portico.arms.iter().any(|arm| arm.side == Side::Front))
    })
}

/// An outline whose front goes straight from end to end where the map bends
/// it by less than a step: a beam on piers is straight, and what is measured
/// along it is measured on that line.
fn straightened(outline: &[Vec2], lot: &Lot) -> Vec<Vec2> {
    let within = |corner: &Vec2| {
        let from = *corner - lot.from();
        let along = from.dot(lot.along());
        let off = from.dot(lot.inwards());
        off.abs() < BENT && along > BENT * 0.5 && along < lot.width() - BENT * 0.5
    };
    let kept: Vec<Vec2> = outline
        .iter()
        .filter(|corner| !within(corner))
        .copied()
        .collect();
    if kept.len() < 3 {
        outline.to_vec()
    } else {
        kept
    }
}

fn house_on(
    block: &Block,
    placed: &Placed,
    ground: &Shape,
    survey: &Survey,
    report: &mut Report,
    seen: &mut RoofsSeen,
) -> Option<BuildingSpec> {
    let (outline, yards) = ground_of(ground)?;
    let (index, lot, written) = (placed.index, placed.lot, placed.house);
    let look = lot.look();
    let measured = |at: Vec2| {
        survey
            .air
            .heights
            .and_then(|heights| heights.at(survey.projection.to_geo(at)))
    };
    let top = volumes::top(&outline, &yards, &measured);
    let whole = block.spec;
    let mut house = BuildingSpec::new(
        part_id(whole.id, false, index),
        if stands_on_piers(written) {
            straightened(outline.points(), &lot)
        } else {
            outline.points().to_vec()
        },
        written.kind.unwrap_or(whole.kind),
    );
    house.courtyards = yards.iter().map(|yard| yard.points().to_vec()).collect();
    if !written.yard.is_empty() {
        house
            .courtyards
            .push(on_the_plan(&written.yard, survey.projection));
    }
    house.name = written.name.clone().or_else(|| whole.name.clone());
    // What somebody measured on the house; else what was measured from the
    // air over the house itself, not over its whole block.
    house.height = written
        .height
        .or(top.map(|top| top.height))
        .or(whole.height);
    house.eaves = look.eaves;
    // Eaves somebody saw under a top somebody measured: the roof is what
    // is between the two.
    house.roof_height = written.roof_height.or_else(|| {
        let rise = house.height? - look.eaves?;
        (rise >= ROOF_RISE.0).then_some(rise.min(ROOF_RISE.1))
    });
    house.levels = look.levels.or(whole.levels);
    house.roof = look.roof.or(whole.roof);
    house.finish = look.finish.or(whole.finish);
    house.wall_colour = look.wall_colour.or(whole.wall_colour);
    house.roof_colour = look.roof_colour.or(whole.roof_colour);
    house.lot = Some(lot);
    // A body that starts over something lower keeps doing so.
    house.base = whole.base;
    house.front.clone_from(&written.front);
    let label = format!("{} casa {}", block.label, index + 1);
    fit_front(&mut house, &label, report);
    if house.eaves.is_none() {
        // The roof measured on this house; not on one whose eaves somebody
        // saw, whose roof is what is written of it.
        crate::roofs::lay(
            &mut house,
            survey.air.roofs,
            survey.projection,
            look.roof.or(whole.roof),
            written.height.is_none(),
        );
    }
    let covering = look_from_above(&mut house, survey);
    level_top(&mut house, top.is_some_and(|top| top.level), covering);
    seen.count(covering);
    if let Some(walls) = &written.seen {
        // Openings that do not fit leave the house as it would have been.
        house.seen = Some(walls.clone());
        if let Err(ElementError::Seen { problem, .. }) = Building::new(house.clone()) {
            house.seen = None;
            report.leave_out(OFF_ITS_WALLS, &format!("{label} ({problem})"));
        }
    }
    Building::new(house.clone()).is_ok().then_some(house)
}

/// What is left of a block on a piece of ground: its bodies, where nobody
/// wrote how high the block is and the heights tell them apart; else one
/// building, as high as what was measured over it.
fn rest_on(
    block: &Block,
    index: usize,
    ground: &Shape,
    survey: &Survey,
    report: &mut Report,
    seen: &mut RoofsSeen,
) -> Vec<BuildingSpec> {
    let Some((outline, yards)) = ground_of(ground) else {
        return Vec::new();
    };
    let mut piece = block.spec.clone();
    piece.id = part_id(piece.id, true, index);
    piece.outline = outline.points().to_vec();
    piece.courtyards = yards.iter().map(|yard| yard.points().to_vec()).collect();
    let plain = matches!(piece.kind, BuildingKind::House | BuildingKind::Civic);
    let mut level = false;
    if block.silent && plain {
        if let Some((bodies, roofs)) = bodies_of(&piece, survey) {
            report.split.0 += 1;
            report.split.1 += bodies.len();
            seen.add(roofs);
            return bodies;
        }
        let measured = |at: Vec2| {
            survey
                .air
                .heights
                .and_then(|heights| heights.at(survey.projection.to_geo(at)))
        };
        if let Some(top) = volumes::top(&outline, &yards, &measured) {
            piece.height = Some(top.height);
            level = top.level;
        }
    }
    let covering = look_from_above(&mut piece, survey);
    level_top(&mut piece, level, covering);
    seen.count(covering);
    if Building::new(piece.clone()).is_ok() {
        vec![piece]
    } else {
        Vec::new()
    }
}

/// A block as the houses somebody described leave it: each house a
/// building of its own, and what is left of the block around them. Nothing
/// if no house stands on this block: then it is built as any other.
pub(crate) fn settle(
    block: &Block,
    survey: &Survey,
    tally: &mut Tally,
    report: &mut Report,
) -> Option<Vec<Standing>> {
    let (outline, yards) = (block.whole.outline(), block.whole.courtyards());
    let lots = survey
        .houses
        .on(block.label, outline, yards, survey.projection, tally);
    if lots.is_empty() {
        return None;
    }
    if block.whole.front().is_some() {
        // The front on an arcade is measured on the whole wall.
        for placed in &lots {
            tally.refuse(block.label, placed.index, ON_AN_ARCADE);
        }
        return None;
    }
    let (grounds, rest) = grounds(
        &shape_of(outline, yards),
        lots.iter()
            .map(|placed| (placed.index, placed.lot))
            .collect(),
        &|(index, lot)| {
            // The plan somebody gave it, or a rectangle behind its front.
            let written = lots
                .iter()
                .find(|placed| placed.index == *index)
                .map(|placed| on_the_plan(&placed.house.plan, survey.projection))
                .filter(|plan| Polygon::new(plan.iter().copied()).is_ok());
            written.unwrap_or_else(|| lot.ground().to_vec())
        },
        &|lot| lot.doorstep(outline),
        &mut |index| tally.refuse(block.label, index, NO_GROUND),
    );
    if grounds.is_empty() {
        return None;
    }
    let mut seen = RoofsSeen::default();
    let mut specs = Vec::new();
    for ((index, lot), ground) in grounds {
        // The lot may have been widened by a crumb of wall next to it.
        let Some(placed) = lots.iter().find(|placed| placed.index == index) else {
            continue;
        };
        let placed = Placed { lot, ..*placed };
        match house_on(block, &placed, &ground, survey, report, &mut seen) {
            Some(house) => {
                tally.place(block.label, index);
                let air = block.silent || survey.from_the_air.contains(block.label);
                let height = if air && placed.house.height.is_none() {
                    Said::ByTheAir
                } else {
                    Said::ByHand
                };
                specs.push(Standing {
                    spec: house,
                    height,
                });
            }
            // Its ground stays open: better a gap than a house nobody saw.
            None => tally.refuse(block.label, index, NO_GROUND),
        }
    }
    for (index, ground) in rest.iter().enumerate() {
        let rest = rest_on(block, index, ground, survey, report, &mut seen);
        let height = if block.silent {
            Said::CutByTheAir
        } else {
            Said::ByHand
        };
        specs.extend(rest.into_iter().map(|spec| Standing { spec, height }));
    }
    report.roofs_seen.0 += seen.0;
    report.roofs_seen.1 += seen.1;
    Some(specs)
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{RoofShape, WallFinish};

    use super::*;

    const ONE: &str = r##"{"_cosa_e": "prova",
        "way/6": {"_cosa": "un palazzo", "building:levels": 3},
        "way/7": {"_cosa": "un isolato", "roof:colour": "#806050", "case": [
            {"_nota": "la casa gialla", "da": [44.06, 12.56], "a": [44.0601, 12.56],
             "profonda": 9.5, "gronda": "9,8 m", "persiane": "#1b353c",
             "finestre": 3, "portone": 2, "botteghe": "no",
             "sporto": "0,55 legno #3b2a24 sinistra=0.4", "grondaia": "#23292e", "porta": "#2f5358", "ringhiera_tetto": "#2c3036",
             "marcapiani": "yes", "cornici": false, "zoccolo": "yes", "timpano": "no", "fianchi": "isolato",
             "fronte": "curvo",
             "building:levels": 3, "building:colour": "#e7cf9d",
             "building:material": "plaster", "roof:shape": "hipped", "roof:colour": "#9a6a50"},
            {"da": [44.0601, 12.56], "a": [44.0602, 12.56], "persiane": "no", "building": "church",
             "name": "Santa Maria", "height": 15.5, "roof:height": "2,5", "portone": "no"},
            {"da": [44.0602, 12.56], "a": [44.0603, 12.56], "persiane": true, "botteghe": true}
        ]}}"##;

    fn read(text: &str) -> Vec<Result<Entry, String>> {
        let houses = parse_houses(text.as_bytes()).expect("corrections");
        houses.0.get("way/7").cloned().unwrap_or_default()
    }

    #[test]
    fn houses_are_read_element_by_element_with_what_is_said_of_each() {
        let houses = parse_houses(ONE.as_bytes()).expect("valid");
        // An element with no list of houses has none.
        assert_eq!(houses.0.keys().collect::<Vec<_>>(), ["way/7"]);
        let list: Vec<Entry> = read(ONE)
            .into_iter()
            .collect::<Result<_, _>>()
            .expect("three houses");
        assert_eq!(list.len(), 3);
        let yellow = &list[0];
        assert_eq!((yellow.from, yellow.to), ([44.06, 12.56], [44.0601, 12.56]));
        assert_eq!(yellow.depth, Some(9.5));
        assert_eq!(
            yellow.look,
            HouseLook {
                levels: Some(3),
                eaves: Some(9.8),
                finish: Some(WallFinish::Plaster),
                wall_colour: Some(Colour([0xe7, 0xcf, 0x9d])),
                roof: Some(RoofShape::Hipped),
                roof_colour: Some(Colour([0x9a, 0x6a, 0x50])),
                shutters: Shutters::Painted(Colour([0x1b, 0x35, 0x3c])),
                bays: Some(3),
                door: Door::InBay(2),
                ground_floor: GroundFloor::Homes,
                courses: Feature::Present,
                surrounds: Feature::Absent,
                plinth: Feature::Present,
                gable: Feature::Absent,
                flanks: Flanks::OfTheBlock,
                curved: true,
                edge: RoofEdge::new(
                    0.55,
                    (0.4, BESIDE_A_HOUSE),
                    Soffit::Rafters,
                    Colour([0x3b, 0x2a, 0x24])
                )
                .map(|edge| edge.guttered(Some(Colour([0x23, 0x29, 0x2e])))),
                door_colour: Some(Colour([0x2f, 0x53, 0x58])),
                terrace_rail: Some(Colour([0x2c, 0x30, 0x36])),
            }
        );
        assert_eq!((yellow.kind, yellow.name.as_deref()), (None, None));
        assert_eq!(list[1].look.shutters, Shutters::Absent);
        assert_eq!(list[1].look.door, Door::Absent);
        assert_eq!(list[1].kind, Some(BuildingKind::Church));
        assert_eq!(list[1].name.as_deref(), Some("Santa Maria"));
        assert_eq!(
            (list[1].height, list[1].roof_height),
            (Some(15.5), Some(2.5))
        );
        assert_eq!(list[2].look.shutters, Shutters::Present);
        assert_eq!(list[2].look.ground_floor, GroundFloor::Shops);
        assert_eq!((list[2].look.levels, list[2].look.bays), (None, None));
    }

    #[test]
    fn a_house_may_have_its_front_on_an_arcade() {
        let arcaded = r#"{"way/7": {"case": [{"da": [44.06, 12.56], "a": [44.0601, 12.56],
            "front:arcade": 3, "front:direction": 180, "front:springing": 3.0,
            "front:pier": 0.8, "front:corner": 1.0, "front:thick": 0.8, "front:depth": 3.0,
            "front:cornice": 5.5, "front:windows": "6.5-8.5 x 1.2"}]}}"#;
        let house = read(arcaded).remove(0).expect("a house");
        assert!(house.front.is_some());
        // A front that cannot be read is a slip of the pen like any other.
        let wrong = arcaded.replace("\"front:arcade\": 3", "\"front:arcade\": \"tanti\"");
        assert!(
            read(&wrong)
                .remove(0)
                .is_err_and(|problem| problem.contains("front:arcade"))
        );
    }

    #[test]
    fn a_house_with_a_slip_of_the_pen_is_kept_aside_with_what_is_wrong() {
        let problem = |text: &str, index: usize| match read(text).into_iter().nth(index) {
            Some(Err(problem)) => problem,
            other => panic!("{other:?}"),
        };
        // Only a file that is not corrections at all is an error.
        assert!(parse_houses(b"[]").is_err());
        assert!(problem(r#"{"way/7": {"case": {"da": [1, 2]}}}"#, 0).contains("list"));
        // No ends, an end that is not a place, a word nobody knows, a
        // colour that is not one, floors that are not a number.
        assert!(problem(r#"{"way/7": {"case": [{"da": [44.0, 12.5]}]}}"#, 0).contains("da, a"));
        let short = r#"{"way/7": {"case": [{"da": [44.0], "a": [44.0, 12.5]}]}}"#;
        assert!(problem(short, 0).contains("da"));
        let house = |words: &str| {
            format!(
                r#"{{"way/7": {{"case": [{{"da": [44.0, 12.5], "a": [44.0, 12.6]}}, {{"da": [44.0, 12.5], "a": [44.0, 12.6], {words}}}]}}}}"#
            )
        };
        for (words, said) in [
            (r#""piani": 3"#, "piani"),
            (r#""building:colour": "giallino""#, "building:colour"),
            (r#""building:levels": "tre""#, "building:levels"),
            (r#""persiane": "verdastre""#, "persiane"),
            (r#""gronda": [9]"#, "gronda"),
            (r#""finestre": 0"#, "finestre"),
            (r#""finestre": 2.5"#, "finestre"),
            (r#""portone": "yes""#, "portone"),
            (r#""botteghe": "forse""#, "botteghe"),
            (r#""marcapiani": "bianchi""#, "marcapiani"),
            (r#""zoccolo": 1.2"#, "zoccolo"),
            (r#""timpano": "cieco""#, "timpano"),
            (r#""fianchi": "storti""#, "fianchi"),
            (r#""muri": {"fronte": "oblò@1:2-3x1"}"#, "oblò"),
            (r#""pianta": [[44.0, 12.5], [44.0, 12.6]]"#, "pianta"),
            (r#""cortile": "grande""#, "cortile"),
            (r#""height": "alta""#, "height"),
        ] {
            let text = house(words);
            assert!(problem(&text, 1).contains(said), "{words}");
            // The house written well next to it is read all the same.
            assert!(read(&text)[0].is_ok(), "{words}");
        }
        assert!(parse_houses(br#"{"_nota": "vuoto"}"#).is_ok_and(|houses| houses.0.is_empty()));
    }

    #[test]
    fn what_became_of_every_house_is_in_the_report() {
        let text = r#"{"way/7": {"case": [
            {"da": [44.0, 12.5], "a": [44.0, 12.6]},
            {"da": [44.0, 12.5], "a": [44.0, 12.6], "piani": 3},
            {"da": [44.0, 12.5], "a": [44.0, 12.6]},
            {"da": [44.0, 12.5], "a": [44.0, 12.6]}]}}"#;
        let houses = parse_houses(text.as_bytes()).expect("corrections");
        let mut tally = Tally::default();
        tally.place("way/7", 0);
        tally.refuse("way/7", 2, reason(LotError::OffTheWall));
        tally.refuse("way/7", 2, NO_GROUND);
        let mut report = Report::default();
        tally.close(&houses, &mut report);
        assert_eq!(report.houses, (1, 3));
        let unreadable = &report.left_out[UNREADABLE];
        assert!(
            unreadable[0].starts_with("way/7 casa 2 (piani"),
            "{unreadable:?}"
        );
        // Not on this wall, then no ground on that: the better reason stays.
        assert_eq!(report.left_out[NO_GROUND], ["way/7 casa 3"]);
        // Nobody looked at the fourth: its element is not a building.
        assert_eq!(report.left_out[NOT_A_BUILDING], ["way/7 casa 4"]);
    }

    /// A block 40 m along the street (its south side) and 30 m deep.
    fn block() -> Polygon {
        Polygon::new([
            Vec2::new(0.0, 0.0),
            Vec2::new(40.0, 0.0),
            Vec2::new(40.0, 30.0),
            Vec2::new(0.0, 30.0),
        ])
        .expect("a rectangle")
    }

    fn lot(from: f32, to: f32, depth: Option<f32>) -> Lot {
        Lot::new(
            LotSpec {
                from: Vec2::new(from, 0.0),
                to: Vec2::new(to, 0.0),
                depth,
                look: HouseLook::default(),
            },
            &block(),
            &[],
        )
        .expect("a house of the block")
    }

    fn shared(lots: Vec<Lot>) -> (Vec<Grounded>, Vec<Shape>, Vec<usize>) {
        shared_as(lots, &|(_, lot)| lot.ground().to_vec())
    }

    fn shared_as(
        lots: Vec<Lot>,
        plan: &dyn Fn(&(usize, Lot)) -> Vec<Vec2>,
    ) -> (Vec<Grounded>, Vec<Shape>, Vec<usize>) {
        let block = block();
        let mut refused = Vec::new();
        let lots = lots.into_iter().enumerate().collect();
        let (houses, rest) = grounds(
            &shape_of(&block, &[]),
            lots,
            plan,
            &|lot| lot.doorstep(&block),
            &mut |index| refused.push(index),
        );
        (houses, rest, refused)
    }

    #[test]
    fn a_house_takes_the_ground_behind_its_front_and_the_block_keeps_the_rest() {
        let (houses, rest, refused) = shared(vec![lot(10.0, 18.0, None)]);
        assert_eq!(refused, Vec::<usize>::new());
        assert_eq!((houses.len(), rest.len()), (1, 1));
        // Eight metres of front, twelve deep; its wall on the street is
        // the wall of the block.
        let (outline, _) = ground_of(&houses[0].1).expect("a ground");
        assert!((outline.area() - 96.0).abs() < 0.1, "{}", outline.area());
        let bounds = outline.bounds();
        assert!(
            bounds.min.distance(Vec2::new(10.0, 0.0)) < 1e-3,
            "{bounds:?}"
        );
        assert!(
            bounds.max.distance(Vec2::new(18.0, 12.0)) < 1e-3,
            "{bounds:?}"
        );
        // Nothing is lost and nothing is built twice.
        assert!(
            (size(&rest[0]) + 96.0 - 1200.0).abs() < 0.5,
            "{}",
            size(&rest[0])
        );
        assert!(!covers(&rest[0], Vec2::new(14.0, 6.0)));
        assert!(covers(&rest[0], Vec2::new(14.0, 20.0)) && covers(&rest[0], Vec2::new(30.0, 6.0)));
    }

    #[test]
    fn a_house_with_a_plan_of_its_own_takes_that_and_no_more() {
        // An L: eighteen metres of front ten deep, and a wing behind it.
        let plan = [
            (0.0, 0.0),
            (18.0, 0.0),
            (18.0, 10.0),
            (8.0, 10.0),
            (8.0, 25.0),
            (0.0, 25.0),
        ]
        .map(|(x, y)| Vec2::new(x, y));
        let (houses, _, refused) = shared_as(vec![lot(0.0, 18.0, None)], &|_| plan.to_vec());
        assert_eq!(refused.len(), 0);
        let (outline, _) = ground_of(&houses[0].1).expect("a ground");
        assert!((outline.area() - 300.0).abs() < 0.5, "{}", outline.area());
        assert!(outline.contains(Vec2::new(4.0, 20.0)));
        assert!(!outline.contains(Vec2::new(12.0, 20.0)));
    }

    #[test]
    fn a_front_on_piers_goes_straight_where_the_map_bends_it() {
        let lot = lot(0.0, 12.0, None);
        let (from, to) = (lot.from(), lot.to());
        let behind = lot.inwards() * 8.0;
        let bend = from.midpoint(to);
        let ring = |off: f32| {
            vec![
                from,
                bend + lot.inwards() * off,
                to,
                to + behind,
                from + behind,
            ]
        };
        assert_eq!(straightened(&ring(0.4), &lot).len(), 4);
        // One that goes back a metre is a corner of the house.
        assert_eq!(straightened(&ring(1.0), &lot).len(), 5);
    }

    #[test]
    fn a_crumb_left_behind_the_houses_goes_to_the_first_it_touches() {
        // Two houses fill the street front, 28 m deep in a block of 30:
        // the two metres behind them are nobody's.
        let (houses, rest, _) = shared(vec![
            lot(0.0, 20.0, Some(28.0)),
            lot(20.0, 40.0, Some(28.0)),
        ]);
        assert_eq!((houses.len(), rest.len()), (2, 0));
        assert!(
            (size(&houses[0].1) - (560.0 + 80.0)).abs() < 0.5,
            "{}",
            size(&houses[0].1)
        );
        assert!(
            (size(&houses[1].1) - 560.0).abs() < 0.5,
            "{}",
            size(&houses[1].1)
        );
        assert!(ground_of(&houses[0].1).is_some());
    }

    #[test]
    fn where_two_houses_would_stand_on_the_same_ground_the_first_keeps_it() {
        let block = block();
        // On the corner: one on the street to the south, eight metres
        // wide and twelve deep, one on the street to the west.
        let south = lot(0.0, 8.0, None);
        let west = Lot::new(
            LotSpec {
                from: Vec2::new(0.0, 6.0),
                to: Vec2::new(0.0, 20.0),
                depth: None,
                look: HouseLook::default(),
            },
            &block,
            &[],
        )
        .expect("a house of the block");
        let (houses, _, refused) = shared(vec![south, west]);
        assert_eq!(refused, Vec::<usize>::new());
        assert!((size(&houses[0].1) - 96.0).abs() < 0.1);
        // The second has what the first left: 14 x 12 less 8 x 6.
        assert!(
            (size(&houses[1].1) - (168.0 - 48.0)).abs() < 0.1,
            "{}",
            size(&houses[1].1)
        );
        // A third wholly on the ground of the first has nowhere to stand.
        let inside = Lot::new(
            LotSpec {
                from: Vec2::new(0.0, 1.0),
                to: Vec2::new(0.0, 5.0),
                depth: Some(6.0),
                look: HouseLook::default(),
            },
            &block,
            &[],
        )
        .expect("a house of the block");
        let (houses, _, refused) = shared(vec![south, inside]);
        assert_eq!((houses.len(), refused), (1, vec![1]));
    }

    #[test]
    fn a_cut_along_a_wall_leaves_no_blade() {
        // A square with a blade two centimetres wide sticking out of a
        // corner, as a cut a hair off a wall leaves it.
        let ring = [
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(10.02, 18.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        let clean = without_spikes(tidy(&ring.iter().map(Vec2::to_array).collect::<Vec<_>>()));
        let square = Polygon::new(clean).expect("a ground to build on");
        assert!((square.area() - 100.0).abs() < 0.1, "{}", square.area());
        // A real corner, however sharp, stays.
        let wedge = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 1.0),
        ];
        assert_eq!(without_spikes(wedge.clone()), wedge);
    }

    /// A place of a map written by hand: metres east and north of a
    /// corner of Rimini, as `[latitude, longitude]`.
    fn at(east: f64, north: f64) -> String {
        format!(
            "[{}, {}]",
            44.06 + north / 110_950.0,
            12.56 + east / (111_320.0 * 0.718_7)
        )
    }

    /// A town of one block 40 m along the street to its south and 20 m
    /// deep, with the houses written for it.
    fn town(houses: &str) -> crate::Import {
        town_under(houses, None)
    }

    /// The same town, with the roofs somebody measured from the air.
    fn town_under(houses: &str, roofs: Option<&str>) -> crate::Import {
        let ring: Vec<String> = [
            (0.0, 0.0),
            (40.0, 0.0),
            (40.0, 20.0),
            (0.0, 20.0),
            (0.0, 0.0),
        ]
        .iter()
        .map(|(east, north)| {
            let place = at(*east, *north);
            let (lat, lon) = place[1..place.len() - 1]
                .split_once(", ")
                .expect("two numbers");
            format!(r#"{{"lat": {lat}, "lon": {lon}}}"#)
        })
        .collect();
        let map = format!(
            r#"{{"elements": [{{"type": "way", "id": 7, "nodes": [1, 2, 3, 4, 1],
                "geometry": [{}], "tags": {{"building": "yes"}}}}]}}"#,
            ring.join(", ")
        );
        let corrections = format!(
            r##"{{"way/7": {{"building:colour": "#e7cf9d", "building:material": "plaster",
                "case": [{houses}]}}}}"##
        );
        let known = crate::Known {
            corrections: Some(corrections.as_bytes()),
            roofs: roofs.map(str::as_bytes),
            ..crate::Known::default()
        };
        crate::read_with(map.as_bytes(), known).expect("a town")
    }

    #[test]
    fn a_house_of_a_block_has_the_roof_measured_on_it_unless_somebody_wrote_it() {
        let houses = |first: &str| {
            format!(
                r#"{{"da": {}, "a": {}, "profonda": 10{first}}}, {{"da": {}, "a": {}, "profonda": 10}}"#,
                at(0.0, 0.0),
                at(10.0, 0.0),
                at(20.0, 0.0),
                at(30.0, 0.0),
            )
        };
        // One slope that comes down towards the street, over the first house.
        let roofs = format!(
            r#"{{"tetti": {{"way/7": [{{"centro": {}, "area": 100, "misurato": true,
                "forma": "falda", "pendenza": 0.3, "cima": 9.5, "scende": 180}}]}}}}"#,
            at(5.0, 5.0)
        );
        let shapes = |first: &str| -> Vec<Option<RoofShape>> {
            town_under(&houses(first), Some(&roofs))
                .city
                .buildings()
                .iter()
                .filter(|house| house.lot().is_some())
                .map(|house| house.roof_survey().map(|survey| survey.shape()))
                .collect()
        };
        assert_eq!(shapes(""), [Some(RoofShape::Lean), None]);
        // Eaves or a shape somebody saw: the roof is theirs.
        assert_eq!(shapes(r#", "gronda": 8.0"#), [None, None]);
        assert_eq!(shapes(r#", "roof:shape": "hipped""#), [None, None]);
    }

    #[test]
    fn the_houses_of_a_block_stand_on_their_own_and_the_block_keeps_the_rest() {
        let houses = format!(
            r#"{{"da": {}, "a": {}, "profonda": 10, "gronda": 9.8, "building:levels": 3,
                  "roof:shape": "hipped", "finestre": 3, "portone": 1, "persiane": "no"}},
               {{"da": {}, "a": {}, "building": "church", "building:material": "brick",
                 "name": "Santa Maria"}},
               {{"da": {}, "a": {}}},
               {{"da": {}, "a": {}, "piani": 3}},
               {{"da": {}, "a": {}}}"#,
            at(0.0, 0.0),
            at(10.0, 0.0),
            // Written from right to left, a little off the wall.
            at(28.0, -0.7),
            at(16.0, 0.4),
            // On the wall of the first.
            at(4.0, 0.0),
            at(12.0, 0.0),
            at(30.0, 0.0),
            at(36.0, 0.0),
            // In the middle of the block: not on its wall.
            at(30.0, 8.0),
            at(36.0, 8.0),
        );
        let import = town(&houses);
        let (city, report) = (&import.city, &import.report);
        assert_eq!(report.houses, (2, 3), "{:?}", report.left_out);
        assert_eq!(report.left_out[reason(LotError::Overlap)], ["way/7 casa 3"]);
        assert!(report.left_out[UNREADABLE][0].starts_with("way/7 casa 4 (piani"));
        assert_eq!(
            report.left_out[reason(LotError::OffTheWall)],
            ["way/7 casa 5"]
        );
        // Two houses and what is left of the block: nothing lost, nothing
        // built twice.
        let buildings = city.buildings();
        assert_eq!(buildings.len(), 3, "{buildings:?}");
        let ground: f32 = buildings.iter().map(|part| part.outline().area()).sum();
        let whole = town("").city.buildings()[0].outline().area();
        assert!((whole - 800.0).abs() < 4.0, "{whole}");
        assert!((ground - whole).abs() < 0.5, "{ground} of {whole}");
        let described: Vec<&Building> = buildings.iter().filter(|b| b.lot().is_some()).collect();
        assert_eq!(described.len(), 2);
        // The first: ten metres of front and ten deep, with what was seen
        // of it, and the colour of its block where nothing was.
        let yellow = described
            .iter()
            .find(|house| house.kind() == BuildingKind::House)
            .expect("the yellow house");
        assert!((yellow.outline().area() - 100.0).abs() < 1.0);
        assert_eq!(yellow.levels(), 3);
        assert!((yellow.eaves() - 9.8).abs() < 1e-3, "{}", yellow.eaves());
        assert_eq!(yellow.roof(), Some(RoofShape::Hipped));
        assert_eq!(yellow.wall_colour(), Colour([0xe7, 0xcf, 0x9d]));
        assert_eq!(yellow.finish(), WallFinish::Plaster);
        let look = yellow.lot().expect("its lot").look();
        assert_eq!((look.bays, look.door), (Some(3), Door::InBay(1)));
        // The second is a church of bare brick with a name of its own,
        // twelve metres wide and as deep as houses are.
        let church = described
            .iter()
            .find(|house| house.kind() == BuildingKind::Church)
            .expect("the church");
        assert_eq!(church.name(), Some("Santa Maria"));
        assert_eq!(church.finish(), WallFinish::Brick);
        assert!((church.outline().area() - 144.0).abs() < 1.0);
        // What is left is the block as it was: no lot, its own id.
        let rest = buildings
            .iter()
            .find(|part| part.lot().is_none())
            .expect("the rest");
        assert_eq!(rest.kind(), BuildingKind::House);
        assert_eq!(rest.wall_colour(), Colour([0xe7, 0xcf, 0x9d]));
        let ids: std::collections::BTreeSet<ElementId> =
            buildings.iter().map(Building::id).collect();
        assert_eq!(ids.len(), 3);
        assert!(!ids.contains(&ElementId::of(ElementSource::Way, 7)));
    }

    #[test]
    fn a_shell_left_around_the_houses_of_a_block_is_no_building() {
        // The land register is a hand smaller than the map on two sides:
        // what is left goes round the corner, wide as a box and thin as a
        // wall. It would stand as high as whatever the survey saw next door.
        let house = |west: f64, north: f64| {
            format!(
                r#"{{"da": {}, "a": {}, "pianta": [{}, {}, {}, {}]}}"#,
                at(west, 0.0),
                at(39.9, 0.0),
                at(west, 0.0),
                at(40.0, 0.0),
                at(40.0, north),
                at(west, north),
            )
        };
        let import = town(&house(0.7, 19.3));
        assert_eq!(import.report.houses, (1, 0), "{:?}", import.report.left_out);
        assert_eq!(import.city.buildings().len(), 1);
        // A wing as wide as a room is a building.
        let import = town(&house(3.5, 16.5));
        assert_eq!(import.city.buildings().len(), 2);
    }

    #[test]
    fn a_block_with_no_house_that_fits_stays_as_it_was() {
        let houses = format!(r#"{{"da": {}, "a": {}}}"#, at(10.0, 6.0), at(18.0, 6.0));
        let import = town(&houses);
        assert_eq!(import.report.houses, (0, 1));
        let buildings = import.city.buildings();
        assert_eq!(buildings.len(), 1);
        assert_eq!(buildings[0].id(), ElementId::of(ElementSource::Way, 7));
        assert!(buildings[0].lot().is_none());
        // And a block nobody described has no line in the report at all.
        let plain = town("");
        assert_eq!(plain.report.houses, (0, 0));
        assert!(!plain.report.to_string().contains("case descritte"));
    }

    #[test]
    fn a_house_of_a_block_has_its_front_on_an_arcade_where_it_fits() {
        let arcade = |arches: u8| {
            format!(
                r#"{{"da": {}, "a": {}, "profonda": 12, "height": 14, "roof:height": 2,
                    "front:arcade": {arches}, "front:direction": 180, "front:springing": 3.0,
                    "front:pier": 0.8, "front:corner": 1.0, "front:thick": 0.8,
                    "front:depth": 3.0, "front:cornice": 5.5,
                    "front:windows": "6.5-8.5 x 1.2"}}"#,
                at(10.0, 0.0),
                at(25.0, 0.0),
            )
        };
        let import = town(&arcade(3));
        assert_eq!(import.report.houses, (1, 0), "{:?}", import.report.left_out);
        let house = import
            .city
            .buildings()
            .iter()
            .find(|building| building.lot().is_some())
            .expect("the house");
        let front = house.front().expect("its front on three arches");
        assert!((front.length() - 15.0).abs() < 0.05, "{}", front.length());
        // Arches that do not fit its front: the house stays, without them.
        let import = town(&arcade(30));
        assert_eq!(import.report.houses, (1, 0));
        assert_eq!(
            import.report.left_out["facciata che non entra nel suo edificio"],
            ["way/7 casa 1"]
        );
        assert!(
            import
                .city
                .buildings()
                .iter()
                .all(|building| building.front().is_none())
        );
    }

    #[test]
    fn parts_of_a_block_have_ids_of_their_own() {
        let block = ElementId::of(ElementSource::Way, 223_827_942);
        let mut ids = std::collections::BTreeSet::new();
        for index in 0..40 {
            for rest in [false, true] {
                let id = part_id(block, rest, index);
                assert_eq!(id.source(), ElementSource::Derived);
                assert!(ids.insert(id));
            }
        }
        assert_eq!(part_id(block, false, 3), part_id(block, false, 3));
    }
}
