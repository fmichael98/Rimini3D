//! The walls of a house opening by opening, as they are written.
//!
//! In the description of a house (`case`, see [`crate::houses`]) the word
//! `muri` holds what was measured of its walls: `fronte`, `destra`,
//! `sinistra`, `retro` (as seen by who looks at the front), each a list of
//! openings, and the measures that go round the house: `zoccolo` (height and
//! colour; `zoccolo:fronte` for a wall that has another), `fasce` (the string courses), `cornice` (the band under the
//! eaves), `cornicione` (the great cornice of a church, `out x high`, with
//! `gira=2.3` if it stops on the front after turning the corner), `croce` (the
//! cross on the tip of the front gable), `mensole` (the brackets that carry them: `apart x out x high`),
//! `cantonali` (the blocks at the corners), `finiture` (the colour of
//! what is painted pale), `piano` (the height above the sea of the level the
//! heights are measured from).
//!
//! An opening is `kind@axis:bottom-top x width` and then what else was seen
//! of it: `finestra@2.4:4.5-6.4x1.0 aperte cimasa`. A balcony stands in the
//! same list, `balcone@axis:floor x width x how far out`, with a railing or
//! `vetro`, `muretto` or `balaustra`, and `#colour` for that of its railing;
//! a flat pilaster too, `lesena@axis:bottom-top x width`; and what hangs on
//! the wall, see [`hung`]. Any of
//! them can be there again: `2.4+3.1*5` instead of the axis is five of them
//! along the wall, 3.1 m apart; `… ogni 3.1 per 7` is seven of them, floor
//! over floor. A wall with nothing in it is `cieco`; one that is not there is
//! one nobody saw. `portico` is the ground floor on piers, see [`portico`].
//! See `docs/DATI.md`.

mod hung;
mod portico;

use rimini_domain::city::Colour;
use rimini_domain::seen::{
    BalconySpec, Brackets, Course, Cross, Crown, Frame, Grate, Head, Leaves, Lesene, MOST_OPENINGS,
    OpeningKind, OpeningSpec, Parapet, Quoins, SeenWallsSpec, Side, USUAL_COURSE,
};

use crate::tags;

/// The four sides and their words.
const SIDES: [(&str, Side); 4] = [
    ("fronte", Side::Front),
    ("destra", Side::Right),
    ("sinistra", Side::Left),
    ("retro", Side::Back),
];
/// The word a balcony starts with.
const BALCONY: &str = "balcone";
/// The word a flat pilaster starts with.
const LESENE: &str = "lesena";
/// The word for a wall with nothing in it.
const BLANK: &str = "cieco";

/// A number of a measure, with a point or a comma.
pub(crate) fn number(text: &str) -> Option<f32> {
    text.trim().replace(',', ".").parse().ok()
}

/// Two numbers with a dash between them.
pub(crate) fn range(text: &str) -> Option<(f32, f32)> {
    let (from, to) = text.split_once('-')?;
    Some((number(from)?, number(to)?))
}

/// What the words after the measures of an opening say of it.
fn detail(opening: &mut OpeningSpec, word: &str) -> bool {
    match word {
        "aperte" => opening.leaves = Leaves::Open,
        "chiuse" => opening.leaves = Leaves::Closed,
        "tapparella" => opening.leaves = Leaves::Blind,
        "socchiuse" => opening.leaves = Leaves::Ajar,
        "sporgere" => opening.leaves = Leaves::Awning,
        "raggiera" => opening.rayed = true,
        "grata" => opening.grate = Grate::Bars,
        "inferriata" => opening.grate = Grate::Crested,
        "cornice" => opening.frame = Frame::Moulded,
        "fascia" => opening.banded = true,
        "cimasa" => opening.hooded = true,
        "ringhiera" => opening.grate = Grate::Rail,
        "bugnato" => opening.frame = Frame::Rusticated,
        "mattoni" => opening.frame = Frame::Bricks,
        "arco" => opening.head = Head::LowArch,
        "tondo" => opening.head = Head::Round,
        "oculo" => opening.head = Head::Circle,
        colour if colour.starts_with('#') => {
            opening.colour = tags::colour(colour);
            return opening.colour.is_some();
        }
        _ => {
            if let Some(depth) = word.strip_prefix("fondo=") {
                opening.depth = number(depth);
                return opening.depth.is_some();
            }
            if let Some(wide) = word.strip_prefix("cornice=") {
                (opening.frame, opening.border) = (Frame::Moulded, number(wide));
                return opening.border.is_some();
            }
            if let Some(share) = word.strip_prefix("tapparella=").and_then(number) {
                (opening.leaves, opening.lowered) = (Leaves::Blind, share);
                return true;
            }
            let panel = word.strip_prefix("pannello=").and_then(number);
            opening.panel = panel.unwrap_or_default();
            return panel.is_some();
        }
    }
    true
}

/// The places of one thing, or of several at the same distance one from the
/// other: `2.4`, or `2.4+3.1*5`.
pub(crate) fn places(text: &str) -> Option<Vec<f32>> {
    let Some((first, rest)) = text.split_once('+') else {
        return Some(vec![number(text)?]);
    };
    let (step, count) = rest.split_once('*')?;
    let (first, step) = (number(first)?, number(step)?);
    let count = count.trim().parse::<u8>().ok()?;
    let many = (1..=MOST_OPENINGS).contains(&usize::from(count));
    many.then(|| {
        (0..count)
            .map(|index| first + step * f32::from(index))
            .collect()
    })
}

/// The openings of a piece: `kind@places:bottom-top x width words…`.
fn opening(text: &str) -> Option<Vec<OpeningSpec>> {
    let (kind, rest) = text.split_once('@')?;
    let kind = match kind.trim() {
        "finestra" => OpeningKind::Window,
        "porta" => OpeningKind::Door,
        "vetrina" => OpeningKind::Shop,
        "vano" => OpeningKind::Hatch,
        "vetrata" => OpeningKind::Glazed,
        "loggia" => OpeningKind::Loggia,
        "nicchia" => OpeningKind::Niche,
        "rilievo" => OpeningKind::Relief,
        "serranda" => OpeningKind::Roller,
        _ => return None,
    };
    let (axes, rest) = rest.split_once(':')?;
    let (heights, rest) = rest.split_once('x')?;
    let mut words = rest.split_whitespace();
    let width = number(words.next()?)?;
    let mut one = OpeningSpec::plain(kind, 0.0, range(heights)?, width);
    if !words.all(|word| detail(&mut one, word)) {
        return None;
    }
    let of = |axis| OpeningSpec { axis, ..one };
    Some(places(axes)?.into_iter().map(of).collect())
}

/// The balconies of a piece: `balcone@places:floor x width x out`, then
/// their parapet and the colour of their railing.
fn balcony(text: &str) -> Option<Vec<BalconySpec>> {
    let (axes, rest) = text.split_once('@')?.1.split_once(':')?;
    let mut sizes = rest.splitn(3, 'x');
    let (floor, width) = (number(sizes.next()?)?, number(sizes.next()?)?);
    let mut words = sizes.next()?.split_whitespace();
    let mut one = BalconySpec {
        axis: 0.0,
        floor,
        width,
        out: number(words.next()?)?,
        parapet: Parapet::Railing,
        rail: None,
        bracketed: false,
    };
    for word in words {
        match word {
            "vetro" => one.parapet = Parapet::Glass,
            "muretto" => one.parapet = Parapet::Masonry,
            "balaustra" => one.parapet = Parapet::Balusters,
            "mensole" => one.bracketed = true,
            _ => one.rail = Some(tags::colour(word)?),
        }
    }
    let of = |axis| BalconySpec { axis, ..one };
    Some(places(axes)?.into_iter().map(of).collect())
}

/// The flat pilasters of a piece: `lesena@places:bottom-top x width`, and
/// `muro=0.12` for a strip of the wall itself that stands so far out of it.
fn lesene(text: &str) -> Option<Vec<Lesene>> {
    let (axes, rest) = text.split_once('@')?.1.split_once(':')?;
    let (heights, rest) = rest.split_once('x')?;
    let mut words = rest.split_whitespace();
    let (heights, width) = (range(heights)?, number(words.next()?)?);
    let plain = match words.next() {
        Some(word) => Some(number(word.strip_prefix("muro=")?)?),
        None => None,
    };
    if words.next().is_some() {
        return None;
    }
    let of = |axis| Lesene {
        axis,
        heights,
        width,
        plain,
    };
    Some(places(axes)?.into_iter().map(of).collect())
}

/// The brackets under the eaves: `apart x out x high`.
fn brackets(text: &str) -> Option<Brackets> {
    let mut sizes = text.splitn(3, 'x').map(number);
    let (apart, out, height) = (sizes.next()??, sizes.next()??, sizes.next()??);
    Some(Brackets { apart, out, height })
}

/// The cross on the tip of the front gable: how high, and `doppia` if it has
/// two pairs of arms.
fn cross(text: &str) -> Option<Cross> {
    let mut words = text.split_whitespace();
    let height = number(words.next()?)?;
    let double = match words.next() {
        Some("doppia") => true,
        Some(_) => return None,
        None => false,
    };
    words.next().is_none().then_some(Cross { height, double })
}

/// The great cornice under the eaves: `out x high`, `guscia` where it is a
/// cove, and `gira=2.3` where it stops on a gable end after it turned the
/// corner.
fn crown(text: &str) -> Option<Crown> {
    let mut words = text.split_whitespace();
    let (reach, height) = words.next()?.split_once('x')?;
    let (mut returns, mut cove) = (None, false);
    for word in words {
        match word.strip_prefix("gira=") {
            Some(long) => returns = Some(number(long)?),
            None if word == "guscia" => cove = true,
            None => return None,
        }
    }
    Some(Crown {
        reach: number(reach)?,
        height: number(height)?,
        cove,
        returns,
    })
}

/// The pieces of a list written with `;` between them.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    text.split(';')
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
}

/// The openings of a wall.
fn openings<'a>(texts: impl Iterator<Item = &'a str>) -> Result<Vec<OpeningSpec>, String> {
    let mut found = Vec::new();
    for piece in texts {
        let (what, floors) = again(piece)?;
        let seen = opening(what).ok_or_else(|| format!("«{piece}» is not an opening"))?;
        for up in floors {
            found.extend(seen.iter().map(|opening| opening.raised(up)));
        }
    }
    Ok(found)
}

/// A band: `from-to`, or `from-to x out`.
fn course(text: &str) -> Option<Course> {
    let (heights, out) = match text.split_once('x') {
        Some((heights, out)) => (heights, number(out)?),
        None => (text, USUAL_COURSE),
    };
    Some(Course {
        heights: range(heights)?,
        out,
    })
}

/// What is written before `ogni STEP per TIMES`, and how high above it each
/// of its repetitions is: only itself where nothing of the kind is written.
fn floors(text: &str) -> Option<(&str, Vec<f32>)> {
    let Some((what, again)) = text.split_once(" ogni ") else {
        return Some((text, vec![0.0]));
    };
    let (step, times) = again.split_once(" per ")?;
    let (step, times) = (number(step)?, times.trim().parse::<u8>().ok()?);
    let sound = step > 0.0 && times > 0;
    sound.then(|| {
        (
            what,
            (0..times).map(|floor| f32::from(floor) * step).collect(),
        )
    })
}

/// The same, or what is wrong with it.
fn again(piece: &str) -> Result<(&str, Vec<f32>), String> {
    floors(piece).ok_or_else(|| format!("«{piece}» is not there floor over floor"))
}

/// What is written of a wall, its openings and its balconies.
fn wall(walls: &mut SeenWallsSpec, side: Side, text: &str) -> Result<(), String> {
    if text.trim() == BLANK {
        walls.walls.push((side, Vec::new()));
        return Ok(());
    }
    for piece in pieces(text).filter(|piece| piece.starts_with(BALCONY)) {
        let (what, floors) = again(piece)?;
        let seen = balcony(what).ok_or_else(|| format!("«{piece}» is not a balcony"))?;
        for up in floors {
            let all = seen.iter().map(|hung| (side, hung.raised(up)));
            walls.balconies.extend(all);
        }
    }
    for piece in pieces(text).filter(|piece| piece.starts_with(LESENE)) {
        let strips = lesene(piece).ok_or_else(|| format!("«{piece}» is not a pilaster"))?;
        walls
            .lesenes
            .extend(strips.into_iter().map(|strip| (side, strip)));
    }
    for piece in pieces(text).filter(|piece| hung::is_one(piece)) {
        let (what, floors) = again(piece)?;
        let things = hung::read(what).ok_or_else(|| format!("«{piece}» is nothing a wall has"))?;
        for up in floors {
            let all = things.iter().map(|thing| (side, thing.raised(up)));
            walls.hung.extend(all);
        }
    }
    let others = pieces(text).filter(|piece| {
        !piece.starts_with(BALCONY) && !piece.starts_with(LESENE) && !hung::is_one(piece)
    });
    walls.walls.push((side, openings(others)?));
    Ok(())
}

/// A plinth: how high it is, and its colour if somebody told it.
fn plinth(text: &str) -> Option<(f32, Option<Colour>)> {
    let mut parts = text.split_whitespace();
    let height = parts.next().and_then(number)?;
    let colour = match parts.next() {
        Some(colour) => Some(tags::colour(colour)?),
        None => None,
    };
    parts.next().is_none().then_some((height, colour))
}

/// The measures that go round the house. None for a word that is not one.
fn around(walls: &mut SeenWallsSpec, word: &str, text: &str) -> Option<bool> {
    let read = match word {
        "zoccolo" => {
            walls.plinth = plinth(text);
            walls.plinth.is_some()
        }
        "fasce" => {
            let courses: Option<Vec<_>> = pieces(text).map(course).collect();
            let read = courses.is_some();
            walls.courses = courses.unwrap_or_default();
            read
        }
        "cornice" => {
            walls.cornice = number(text);
            walls.cornice.is_some()
        }
        "cornicione" => {
            walls.crown = crown(text);
            walls.crown.is_some()
        }
        "croce" => {
            walls.cross = cross(text);
            walls.cross.is_some()
        }
        "mensole" => {
            walls.brackets = brackets(text);
            walls.brackets.is_some()
        }
        "cantonali" => {
            walls.quoins = text.split_once('x').and_then(|(heights, width)| {
                let (heights, width) = (range(heights)?, number(width)?);
                Some(Quoins { heights, width })
            });
            walls.quoins.is_some()
        }
        "piano" => {
            walls.level = number(text);
            walls.level.is_some()
        }
        "finiture" => {
            walls.trim = tags::colour(text.trim());
            walls.trim.is_some()
        }
        _ => return None,
    };
    Some(read)
}

/// Reads what is written of the walls of a house (`muri`).
pub(crate) fn walls(value: &serde_json::Value) -> Result<SeenWallsSpec, String> {
    let written = value.as_object().ok_or("muri: braces are expected")?;
    let mut walls = SeenWallsSpec::default();
    for (word, value) in written {
        if word.starts_with('_') {
            continue;
        }
        if word == "portico" {
            walls.portico = Some(portico::read(value).map_err(|what| format!("muri: {what}"))?);
            continue;
        }
        let text = match value {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Number(number) => number.to_string(),
            _ => return Err(format!("muri: {word}: {value} cannot be read")),
        };
        let side_of = |name: &str| SIDES.iter().find(|(known, _)| *known == name);
        if let Some(name) = word.strip_prefix("zoccolo:") {
            let own = side_of(name).zip(plinth(&text));
            let ((_, side), plinth) =
                own.ok_or_else(|| format!("muri: {word}: {text} cannot be read"))?;
            walls.plinths.push((*side, plinth));
            continue;
        }
        if let Some((_, side)) = side_of(word) {
            wall(&mut walls, *side, &text).map_err(|what| format!("muri: {word}: {what}"))?;
            continue;
        }
        match around(&mut walls, word, &text) {
            Some(true) => {}
            Some(false) => return Err(format!("muri: {word}: {text} cannot be read")),
            None => return Err(format!("muri: {word}: not a word walls are described with")),
        }
    }
    Ok(walls)
}

#[cfg(test)]
mod tests {
    use rimini_domain::hung::{Downpipe, Hung};

    use super::*;

    fn read(text: &str) -> Result<SeenWallsSpec, String> {
        walls(&serde_json::from_str(text).expect("JSON"))
    }

    #[test]
    fn a_wall_may_have_a_plinth_of_its_own() {
        let seen = read(r#"{"zoccolo": 0.6, "zoccolo:sinistra": "3.9 #dcd6c9"}"#);
        let seen = seen.expect("walls");
        assert_eq!(seen.plinth, Some((0.6, None)));
        let faced = (3.9, Some(Colour([0xdc, 0xd6, 0xc9])));
        assert_eq!(seen.plinths, vec![(Side::Left, faced)]);
        for wrong in [r#"{"zoccolo:sopra": 1}"#, r#"{"zoccolo:retro": "tanto"}"#] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_walls_of_a_house_are_read_opening_by_opening() {
        let seen = read(
            r##"{"_nota": "misurato", "zoccolo": "0,65 #7d756c", "fasce": "3.4-3.6; 7.7-7.9",
                "cornice": 0.4, "finiture": "#d9d6cf",
                "fronte": "finestra@1.45:4.5-6.35x1.0 aperte fascia cimasa; porta@4.6:0-2.8x1.0 arco",
                "destra": "vetrina@2.9: 0 - 2.4 x 2.3 ; vano@6:0.5-1.1x0.7 grata;",
                "sinistra": "cieco", "retro": "balcone@3:3.4x4.5x1.2; balcone@3: 6.5x2x1 vetro"}"##,
        )
        .expect("valid");
        assert_eq!(seen.plinth, Some((0.65, Some(Colour([0x7d, 0x75, 0x6c])))));
        let usual = |heights| Course { heights, out: 0.05 };
        assert_eq!(seen.courses, [usual((3.4, 3.6)), usual((7.7, 7.9))]);
        assert_eq!(seen.cornice, Some(0.4));
        assert_eq!(seen.trim, Some(Colour([0xd9, 0xd6, 0xcf])));
        let on = |side: Side| {
            seen.walls
                .iter()
                .find(|(of, _)| *of == side)
                .map(|(_, openings)| openings.clone())
        };
        let front = on(Side::Front).expect("the front");
        assert_eq!(
            front[0],
            OpeningSpec {
                leaves: Leaves::Open,
                banded: true,
                hooded: true,
                ..OpeningSpec::plain(OpeningKind::Window, 1.45, (4.5, 6.35), 1.0)
            }
        );
        assert!(front[1].head == Head::LowArch && front[1].kind == OpeningKind::Door);
        let right = on(Side::Right).expect("the right side");
        assert_eq!(right[0].kind, OpeningKind::Shop);
        assert_eq!((right[0].heights, right[0].width), ((0.0, 2.4), 2.3));
        assert_eq!(right[1].grate, Grate::Bars);
        // Blank is not the same as never seen.
        assert_eq!(on(Side::Left), Some(Vec::new()));
        assert_eq!(on(Side::Back), Some(Vec::new()));
        let [(Side::Back, low), (Side::Back, high)] = seen.balconies[..] else {
            panic!("two balconies: {:?}", seen.balconies);
        };
        assert_eq!((low.floor, low.width, low.out), (3.4, 4.5, 1.2));
        assert_eq!(
            (low.parapet, high.parapet),
            (Parapet::Railing, Parapet::Glass)
        );
    }

    #[test]
    fn what_is_there_on_every_floor_is_written_once() {
        let seen = read(
            r#"{"fronte": "finestra@2:4.1-6.7x5.8 pannello=0.9 ogni 3.5 per 3; porta@8:0-2x1",
                "retro": "balcone@3:3.4x4.5x1.2 muretto ogni 3 per 2"}"#,
        )
        .expect("valid");
        let [(Side::Front, front), _] = &seen.walls[..] else {
            panic!("the front and the back: {:?}", seen.walls);
        };
        let sills: Vec<f32> = front.iter().map(|opening| opening.heights.0).collect();
        assert_eq!(sills, [4.1, 7.6, 11.1, 0.0]);
        assert_eq!((front[2].panel, front[3].panel), (0.9, 0.0));
        let floors: Vec<f32> = seen.balconies.iter().map(|(_, hung)| hung.floor).collect();
        assert_eq!(floors, [3.4, 6.4]);
        assert!(read(r#"{"fronte": "finestra@2:4-6x1 ogni 3"}"#).is_err());
        assert!(read(r#"{"fronte": "finestra@2:4-6x1 ogni 0 per 3"}"#).is_err());
        assert!(read(r#"{"fronte": "finestra@2:4-6x1 pannello"}"#).is_err());
    }

    #[test]
    fn blocks_go_up_a_wall_one_over_the_other_and_a_cornice_may_be_a_cove() {
        let seen = read(
            r#"{"cornicione": "0.9x1.1 guscia",
                "fronte": "blocco@2:4.7-5.03x0.2x0.05 intonaco #d9b04e ogni 0.66 per 8"}"#,
        )
        .expect("valid");
        let crown = seen.crown.expect("a cornice");
        assert!(crown.cove && crown.returns.is_none());
        let feet: Vec<f32> = seen.hung.iter().map(|(_, thing)| thing.foot()).collect();
        assert_eq!(feet.len(), 8);
        assert!((feet[7] - (4.7 + 7.0 * 0.66)).abs() < 1e-4, "{feet:?}");
        assert!(read(r#"{"cornicione": "0.9x1.1 tonda"}"#).is_err());
    }

    #[test]
    fn what_repeats_is_written_once_and_balconies_stand_among_the_windows() {
        let seen = read(
            r#"{"fronte": "vetrata@2.0+4.5*3:1-4x1.9; balcone@3+6*2:4.6x5.2x1.3 #d9c9a0; loggia@6:9-10x3",
                "destra": "porta@2:0-3x1.8 bugnato; finestra@5:3-5.4x1.0 ringhiera",
                "fasce": "5.4-5.8x0.3; 9-9.2", "cantonali": "0-14.3x1.4", "piano": 4.9}"#,
        )
        .expect("valid");
        let on = |side: Side| {
            let wall = seen.walls.iter().find(|(of, _)| *of == side);
            &wall.expect("a wall").1
        };
        let front = on(Side::Front);
        let axes: Vec<f32> = front.iter().map(|opening| opening.axis).collect();
        assert_eq!(axes, [2.0, 6.5, 11.0, 6.0]);
        assert_eq!(front[2].kind, OpeningKind::Glazed);
        assert_eq!(front[3].kind, OpeningKind::Loggia);
        let balcony = |axis| BalconySpec {
            axis,
            floor: 4.6,
            width: 5.2,
            out: 1.3,
            parapet: Parapet::Railing,
            rail: Some(Colour([0xd9, 0xc9, 0xa0])),
            bracketed: false,
        };
        assert_eq!(
            seen.balconies,
            [(Side::Front, balcony(3.0)), (Side::Front, balcony(9.0))]
        );
        let side = on(Side::Right);
        assert_eq!(
            (side[0].frame, side[1].grate),
            (Frame::Rusticated, Grate::Rail)
        );
        assert_eq!(
            seen.courses[0],
            Course {
                heights: (5.4, 5.8),
                out: 0.3
            }
        );
        let quoins = Quoins {
            heights: (0.0, 14.3),
            width: 1.4,
        };
        assert_eq!((seen.quoins, seen.level), (Some(quoins), Some(4.9)));
    }

    #[test]
    fn pilasters_brackets_balusters_and_round_heads_have_their_words() {
        let seen = read(
            r#"{"fronte": "lesena@0.5+4*3:5-13x0.6; balcone@3:5x4x0.8 balaustra mensole; porta@2:0-3x1.5 tondo; finestra@6:9-12x3 oculo; pluviale@1+9*2:0.2-12",
                "mensole": "0.65x0.6x0.35"}"#,
        )
        .expect("valid");
        let strips: Vec<f32> = seen.lesenes.iter().map(|(_, strip)| strip.axis).collect();
        assert_eq!(strips, [0.5, 4.5, 8.5]);
        assert_eq!(seen.lesenes[0].1.heights, (5.0, 13.0));
        assert_eq!(seen.balconies[0].1.parapet, Parapet::Balusters);
        assert!(seen.balconies[0].1.bracketed);
        let pipes = [1.0, 10.0].map(|axis| {
            Hung::Pipe(Downpipe {
                axis,
                foot: 0.2,
                head: Some(12.0),
                colour: None,
            })
        });
        assert_eq!(seen.hung, pipes.map(|pipe| (Side::Front, pipe)));
        let heads: Vec<Head> = seen.walls[0].1.iter().map(|opening| opening.head).collect();
        assert_eq!(heads, [Head::Round, Head::Circle]);
        let brackets = seen.brackets.expect("brackets");
        assert_eq!(
            (brackets.apart, brackets.out, brackets.height),
            (0.65, 0.6, 0.35)
        );
        assert!(read(r#"{"fronte": "lesena@2:4-5"}"#).is_err());
        assert!(read(r#"{"fronte": "pluviale@2"}"#).is_err());
        assert!(read(r#"{"mensole": "0.6x0.3"}"#).is_err());
    }

    #[test]
    fn what_a_church_front_has_and_how_windows_stand_ajar_have_their_words() {
        let seen = read(
            r#"{"cornicione": "0.35x0.5 gira=2.3", "croce": "1.8 doppia",
                "fronte": "lesena@1:0-14.3x1.95 muro=0.12; nicchia@5:0-7x2.4 tondo fondo=0.2; rilievo@9:6-7.5x3 tondo; finestra@9:9-11x2 oculo raggiera cornice=0.43; serranda@13:0-2.4x2.2; finestra@16:4-6x1 socchiuse; finestra@18:4-6x1 sporgere; finestra@20:4-6x1 tapparella=0.4"}"#,
        )
        .expect("valid");
        let crown = Crown {
            reach: 0.35,
            height: 0.5,
            cove: false,
            returns: Some(2.3),
        };
        let tall = Cross {
            height: 1.8,
            double: true,
        };
        assert_eq!((seen.crown, seen.cross), (Some(crown), Some(tall)));
        assert_eq!(seen.lesenes[0].1.plain, Some(0.12));
        let front = &seen.walls[0].1;
        let kinds: Vec<OpeningKind> = front.iter().map(|opening| opening.kind).collect();
        assert_eq!(kinds[..2], [OpeningKind::Niche, OpeningKind::Relief]);
        assert_eq!(kinds[3], OpeningKind::Roller);
        assert_eq!((front[0].depth, front[1].depth), (Some(0.2), None));
        assert!(front[2].rayed && !front[1].rayed);
        assert_eq!(
            (front[2].frame, front[2].border),
            (Frame::Moulded, Some(0.43))
        );
        assert_eq!(
            (front[4].leaves, front[5].leaves),
            (Leaves::Ajar, Leaves::Awning)
        );
        assert_eq!((front[6].leaves, front[6].lowered), (Leaves::Blind, 0.4));
        for wrong in [
            r#"{"cornicione": "0.35"}"#,
            r#"{"cornicione": "0.35x0.5 torna=2"}"#,
            r#"{"croce": "alta"}"#,
            r#"{"croce": "1.8 tripla"}"#,
            r#"{"fronte": "lesena@1:0-14x2 fuori=0.1"}"#,
            r#"{"fronte": "nicchia@1:0-1x2 fondo"}"#,
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_slip_of_the_pen_says_where_it_is() {
        for (text, said) in [
            (r#"{"fronte": "finestra@1.4:4.5x1.0"}"#, "fronte"),
            (r#"{"fronte": "oblò@1.4:4.5-5x1.0"}"#, "oblò"),
            (r#"{"fronte": "porta@1:0-2x1 rossa"}"#, "rossa"),
            (r#"{"retro": 3}"#, "retro"),
            (r#"{"zoccolo": "alto"}"#, "zoccolo"),
            (r#"{"zoccolo": "0.6 grigino"}"#, "zoccolo"),
            (r#"{"fasce": "3.4"}"#, "fasce"),
            (r#"{"finiture": "bianche"}"#, "finiture"),
            (r#"{"balconi": 2}"#, "balconi"),
            (r#"{"fronte": "balcone@2:4x3"}"#, "balcone"),
            (r#"{"fronte": "balcone@2:4x3x1x1"}"#, "balcone"),
            (r#"{"fronte": "finestra@2+3:4-5x1"}"#, "2+3"),
            (r#"{"fronte": "finestra@2+3*0:4-5x1"}"#, "*0"),
            (r#"{"cantonali": "alti"}"#, "cantonali"),
            (r#"{"piano": "terra"}"#, "piano"),
            (r#"{"portico": 4}"#, "portico"),
            (r#"{"fronte": ["cieco"]}"#, "fronte"),
        ] {
            let problem = read(text).expect_err(text);
            assert!(problem.contains(said), "{text}: {problem}");
        }
        assert!(walls(&serde_json::Value::Null).is_err());
    }
}
