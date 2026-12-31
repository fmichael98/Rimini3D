//! What hangs on a wall besides its openings, as it is written in its list:
//!
//! - `pluviale@axes #colour`, a downpipe from the edge of the roof to the
//!   ground (`pluviale@axes:foot #colour` if it ends higher), or
//!   `pluviale@axes:foot-head` where it comes out lower than that;
//! - `zona@axis:bottom-top x width mattoni #colour`, a piece of wall of
//!   another stuff (`mattoni`, `intonaco`, `pietra`) or another paint;
//! - `arcone@axis:bottom-top x width fascia=0.48 ghiera=0.3 #colour`, a great
//!   blind arch of stone: how wide its band is, and the ring around a round
//!   window in it if there is one;
//!   With `sporge=0.25 fondo=0.35` it was measured in depth: its band stands
//!   that far out of the wall and what is within it goes that far back;
//! - `blocco@axis:bottom-top x width x out travertino #colour`, a block set
//!   against the wall (`travertino`, `ruvido`, `metallo`, `legno`, or what a
//!   zone can be of); `-0.35/0.05` instead of `out` is from how far to how
//!   far, for one that stands in a recess;
//! - `bugnato@axis:bottom-top x width corsi=0.4 conci=0.9 ruvido #colour`, a
//!   piece of wall of blocks with a groove around each;
//! - `tenda@axis:top x width x out giu=0.5 mantovana=0.2 #colour`, an awning:
//!   how much lower its edge is, how high the strip that hangs from it;
//!   `chiusa` if it is rolled up, `cappottina` if it is a bonnet on hoops,
//!   `botte` if it is a barrel whose arch looks at the street;
//! - `filo@from-to:height`, a cable along the wall (`filo@0-9:6.2-6.4
//!   pende=0.05 #colour`);
//! - `cassetta@axis:foot x width #flowers`, a box of flowers; the axis may
//!   be several, `1.2+2.5*3`.

use rimini_domain::city::WallFinish;
use rimini_domain::hung::{
    Awning, AwningShape, BlindArch, Block, Downpipe, Facing, FlowerBox, Hung, Patch, Rustic, Wire,
};

use super::{number, places, range};
use crate::tags;

const PIPE: &str = "pluviale@";
const PATCH: &str = "zona@";
const FLOWERS: &str = "cassetta@";
const ARCH: &str = "arcone@";
const BLOCK: &str = "blocco@";
const RUSTIC: &str = "bugnato@";
const AWNING: &str = "tenda@";
const WIRE: &str = "filo@";

/// Whether a piece of the list of a wall is one of these.
pub(super) fn is_one(piece: &str) -> bool {
    [PIPE, PATCH, FLOWERS, ARCH, BLOCK, RUSTIC, AWNING, WIRE]
        .iter()
        .any(|word| piece.starts_with(word))
}

fn pipes(text: &str) -> Option<Vec<Hung>> {
    let mut words = text.split_whitespace();
    let place = words.next()?;
    let colour = match words.next() {
        Some(colour) => Some(tags::colour(colour)?),
        None => None,
    };
    let (axes, foot, head) = match place.split_once(':') {
        Some((axes, heights)) if heights.contains('-') => {
            let (foot, head) = range(heights)?;
            (axes, foot, Some(head))
        }
        Some((axes, foot)) => (axes, number(foot)?, None),
        // A place alone says too little: at least its colour was seen.
        None => (place, colour.map(|_| 0.0)?, None),
    };
    let row = |axis| {
        Hung::Pipe(Downpipe {
            axis,
            foot,
            head,
            colour,
        })
    };
    (words.next().is_none()).then_some(places(axes)?.into_iter().map(row).collect())
}

/// What a piece of wall is faced with.
fn facing(word: &str) -> Option<Facing> {
    Some(match word {
        "mattoni" => Facing::Wall(WallFinish::Brick),
        "intonaco" => Facing::Wall(WallFinish::Plaster),
        "pietra" => Facing::Wall(WallFinish::Stone),
        "travertino" => Facing::Travertine,
        "ruvido" => Facing::Roughcast,
        "metallo" => Facing::Metal,
        "legno" => Facing::Timber,
        _ => return None,
    })
}

fn patch(text: &str) -> Option<Hung> {
    let (axis, rest) = text.split_once(':')?;
    let (heights, rest) = rest.split_once('x')?;
    let mut words = rest.split_whitespace();
    let width = number(words.next()?)?;
    let Facing::Wall(finish) = facing(words.next()?)? else {
        return None;
    };
    let colour = tags::colour(words.next()?)?;
    words.next().is_none().then_some(Hung::Patch(Patch {
        axis: number(axis)?,
        heights: range(heights)?,
        width,
        finish,
        colour,
    }))
}

fn flowers(text: &str) -> Option<Vec<Hung>> {
    let (axes, rest) = text.split_once(':')?;
    let (foot, rest) = rest.split_once('x')?;
    let mut words = rest.split_whitespace();
    let (foot, width) = (number(foot)?, number(words.next()?)?);
    let flowers = match words.next() {
        Some(colour) => Some(tags::colour(colour)?),
        None => None,
    };
    let row = |axis| {
        Hung::Flowers(FlowerBox {
            axis,
            foot,
            width,
            flowers,
        })
    };
    Some(places(axes)?.into_iter().map(row).collect())
}

fn arch(text: &str) -> Option<Hung> {
    let (axis, rest) = text.split_once(':')?;
    let (heights, rest) = rest.split_once('x')?;
    let mut words = rest.split_whitespace();
    let mut arch = BlindArch {
        axis: number(axis)?,
        heights: range(heights)?,
        width: number(words.next()?)?,
        band: number(words.next()?.strip_prefix("fascia=")?)?,
        ring: 0.0,
        deep: None,
        colour: tags::colour(words.next_back()?)?,
    };
    let (mut out, mut within) = (None, None);
    for word in words {
        let (what, measure) = word.split_once('=')?;
        let measure = number(measure)?;
        match what {
            "ghiera" => arch.ring = measure,
            "sporge" => out = Some(measure),
            "fondo" => within = Some(measure),
            _ => return None,
        }
    }
    arch.deep = match (out, within) {
        (None, None) => None,
        // One without the other says half of it.
        (out, within) => Some((out?, within?)),
    };
    Some(Hung::Arch(arch))
}

/// From how far out of the wall to how far: `0.2`, or `-0.3/0.05`.
fn outwards(text: &str) -> Option<(f32, f32)> {
    match text.split_once('/') {
        Some((from, to)) => Some((number(from)?, number(to)?)),
        None => Some((0.0, number(text)?)),
    }
}

fn block(text: &str) -> Option<Vec<Hung>> {
    let (axes, rest) = text.split_once(':')?;
    let mut sizes = rest.splitn(3, 'x');
    let (heights, width) = (range(sizes.next()?)?, number(sizes.next()?)?);
    let mut words = sizes.next()?.split_whitespace();
    let out = outwards(words.next()?)?;
    let facing = facing(words.next()?)?;
    let colour = tags::colour(words.next()?)?;
    let one = |axis| {
        Hung::Block(Block {
            axis,
            heights,
            width,
            out,
            facing,
            colour,
        })
    };
    (words.next().is_none()).then_some(places(axes)?.into_iter().map(one).collect())
}

fn rustic(text: &str) -> Option<Hung> {
    let (axis, rest) = text.split_once(':')?;
    let (heights, rest) = rest.split_once('x')?;
    let mut words = rest.split_whitespace();
    let wall = Rustic {
        axis: number(axis)?,
        heights: range(heights)?,
        width: number(words.next()?)?,
        course: number(words.next()?.strip_prefix("corsi=")?)?,
        block: number(words.next()?.strip_prefix("conci=")?)?,
        facing: facing(words.next()?)?,
        colour: tags::colour(words.next()?)?,
    };
    words.next().is_none().then_some(Hung::Rustic(wall))
}

fn awning(text: &str) -> Option<Vec<Hung>> {
    let (axes, rest) = text.split_once(':')?;
    let mut sizes = rest.splitn(3, 'x');
    let (top, width) = (number(sizes.next()?)?, number(sizes.next()?)?);
    let mut words = sizes.next()?.split_whitespace();
    let mut one = Awning {
        axis: 0.0,
        top,
        width,
        out: number(words.next()?)?,
        drop: 0.0,
        valance: 0.0,
        shape: AwningShape::Sloped,
        colour: tags::colour(words.next_back()?)?,
    };
    for word in words {
        match word.split_once('=') {
            Some(("giu", measure)) => one.drop = number(measure)?,
            Some(("mantovana", measure)) => one.valance = number(measure)?,
            None if word == "chiusa" => one.shape = AwningShape::Rolled,
            None if word == "cappottina" => one.shape = AwningShape::Bonnet,
            None if word == "botte" => one.shape = AwningShape::Barrel,
            _ => return None,
        }
    }
    let of = |axis| Hung::Awning(Awning { axis, ..one });
    Some(places(axes)?.into_iter().map(of).collect())
}

fn wire(text: &str) -> Option<Hung> {
    let mut words = text.split_whitespace();
    let (along, heights) = words.next()?.split_once(':')?;
    let mut wire = Wire {
        along: range(along)?,
        heights: match range(heights) {
            Some(heights) => heights,
            None => (number(heights)?, number(heights)?),
        },
        sag: 0.0,
        colour: None,
    };
    for word in words {
        match word.strip_prefix("pende=") {
            Some(sag) => wire.sag = number(sag)?,
            None => wire.colour = Some(tags::colour(word)?),
        }
    }
    Some(Hung::Wire(wire))
}

/// Reads one of them; nothing if it cannot be read.
pub(super) fn read(piece: &str) -> Option<Vec<Hung>> {
    if let Some(text) = piece.strip_prefix(PIPE) {
        return pipes(text);
    }
    if let Some(text) = piece.strip_prefix(PATCH) {
        return patch(text).map(|thing| vec![thing]);
    }
    let one = |thing: Option<Hung>| thing.map(|thing| vec![thing]);
    if let Some(text) = piece.strip_prefix(ARCH) {
        return one(arch(text));
    }
    if let Some(text) = piece.strip_prefix(BLOCK) {
        return block(text);
    }
    if let Some(text) = piece.strip_prefix(RUSTIC) {
        return one(rustic(text));
    }
    if let Some(text) = piece.strip_prefix(AWNING) {
        return awning(text);
    }
    if let Some(text) = piece.strip_prefix(WIRE) {
        return one(wire(text));
    }
    flowers(piece.strip_prefix(FLOWERS)?)
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::Colour;

    use super::*;

    #[test]
    fn pipes_patches_and_flowers_are_read_with_their_measures() {
        let brown = Colour([0x5a, 0x3a, 0x32]);
        let pipe = |axis, foot, head, colour| {
            Hung::Pipe(Downpipe {
                axis,
                foot,
                head,
                colour,
            })
        };
        for (text, pipes) in [
            (
                "pluviale@0.1 #5a3a32",
                vec![pipe(0.1, 0.0, None, Some(brown))],
            ),
            ("pluviale@2:0.4", vec![pipe(2.0, 0.4, None, None)]),
            (
                "pluviale@1+9*2:0.2-12",
                vec![
                    pipe(1.0, 0.2, Some(12.0), None),
                    pipe(10.0, 0.2, Some(12.0), None),
                ],
            ),
        ] {
            assert_eq!(read(text), Some(pipes), "{text}");
        }
        assert_eq!(
            read("zona@2.4:0-1x4.8 mattoni #5a3a32"),
            Some(vec![Hung::Patch(Patch {
                axis: 2.4,
                heights: (0.0, 1.0),
                width: 4.8,
                finish: WallFinish::Brick,
                colour: brown
            })])
        );
        let rows = read("cassetta@1+1.6*2:3.6x1.1 #5a3a32").expect("two boxes");
        assert_eq!(rows.len(), 2);
        let (from, to) = rows[1].span();
        assert!((from - 2.05).abs() < 1e-3 && (to - 3.15).abs() < 1e-3);
        let great = |ring| {
            Hung::Arch(BlindArch {
                axis: 6.1,
                heights: (0.0, 12.3),
                width: 5.9,
                band: 0.5,
                ring,
                deep: None,
                colour: brown,
            })
        };
        for (text, ring) in [
            ("arcone@6.1:0-12.3x5.9 fascia=0.5 #5a3a32", 0.0),
            ("arcone@6.1:0-12.3x5.9 fascia=0.5 ghiera=0.4 #5a3a32", 0.4),
        ] {
            assert_eq!(read(text), Some(vec![great(ring)]), "{text}");
        }
        for wrong in [
            "arcone@6.1:0-12.3x5.9 fascia=0.5 sporge=0.2 #5a3a32",
            "arcone@6.1:0-12.3x5.9 fascia=0.5 larga=0.2 #5a3a32",
            "arcone@6.1:0-12.3x5.9 #5a3a32",
            "arcone@6.1:0-12.3x5.9 fascia=0.5",
            "pluviale@0.1",
            "pluviale@qui #5a3a32",
            "zona@2:0-1x4 paglia #5a3a32",
            "zona@2:0-1x4 mattoni",
            "cassetta@1:3.6",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        assert!(is_one("zona@2") && !is_one("porta@2:0-2x1"));
    }

    #[test]
    fn blocks_awnings_and_wires_are_read_with_their_measures() {
        let brown = Colour([0x5a, 0x3a, 0x32]);
        let arch = read("arcone@6:0-13.6x6.1 fascia=0.5 ghiera=0.4 sporge=0.25 fondo=0.35 #5a3a32");
        let Some([Hung::Arch(arch)]) = arch.as_deref() else {
            panic!("an arch: {arch:?}");
        };
        assert_eq!((arch.ring, arch.deep), (0.4, Some((0.25, 0.35))));
        let block = |out, facing| Block {
            axis: 2.0,
            heights: (4.1, 5.2),
            width: 3.4,
            out,
            facing,
            colour: brown,
        };
        for (text, wanted) in [
            (
                "blocco@2:4.1-5.2x3.4x0.2 metallo #5a3a32",
                block((0.0, 0.2), Facing::Metal),
            ),
            (
                "blocco@2:4.1-5.2x3.4x-0.35/0.05 travertino #5a3a32",
                block((-0.35, 0.05), Facing::Travertine),
            ),
        ] {
            assert_eq!(read(text), Some(vec![Hung::Block(wanted)]), "{text}");
        }
        assert_eq!(
            read("blocco@2+3*3:0-1x0.4x0.2 pietra #5a3a32").map(|row| row.len()),
            Some(3)
        );
        let rough = Rustic {
            axis: 1.2,
            heights: (0.6, 3.4),
            width: 1.6,
            course: 0.4,
            block: 0.9,
            facing: Facing::Roughcast,
            colour: brown,
        };
        assert_eq!(
            read("bugnato@1.2:0.6-3.4x1.6 corsi=0.4 conci=0.9 ruvido #5a3a32"),
            Some(vec![Hung::Rustic(rough)])
        );
        let cloth = Awning {
            axis: 9.0,
            top: 3.3,
            width: 3.2,
            out: 1.3,
            drop: 0.6,
            valance: 0.1,
            shape: AwningShape::Sloped,
            colour: brown,
        };
        for (text, shape) in [
            (
                "tenda@9:3.3x3.2x1.3 giu=0.6 mantovana=0.1 #5a3a32",
                cloth.shape,
            ),
            (
                "tenda@9:3.3x3.2x1.3 giu=0.6 mantovana=0.1 cappottina #5a3a32",
                AwningShape::Bonnet,
            ),
            (
                "tenda@9:3.3x3.2x1.3 giu=0.6 mantovana=0.1 botte #5a3a32",
                AwningShape::Barrel,
            ),
            (
                "tenda@9:3.3x3.2x1.3 chiusa giu=0.6 mantovana=0.1 #5a3a32",
                AwningShape::Rolled,
            ),
        ] {
            let wanted = Hung::Awning(Awning { shape, ..cloth });
            assert_eq!(read(text), Some(vec![wanted]), "{text}");
        }
        let wire = |heights, sag, colour| Wire {
            along: (0.0, 9.5),
            heights,
            sag,
            colour,
        };
        for (text, wanted) in [
            ("filo@0-9.5:6.2", wire((6.2, 6.2), 0.0, None)),
            (
                "filo@0-9.5:6.2-6.5 pende=0.05 #5a3a32",
                wire((6.2, 6.5), 0.05, Some(brown)),
            ),
        ] {
            assert_eq!(read(text), Some(vec![Hung::Wire(wanted)]), "{text}");
        }
        for wrong in [
            "blocco@2:4.1-5.2x3.4 metallo #5a3a32",
            "blocco@2:4.1-5.2x3.4x0.2 paglia #5a3a32",
            "bugnato@1.2:0.6-3.4x1.6 corsi=0.4 ruvido #5a3a32",
            "tenda@9:3.3x3.2x1.3 rotta #5a3a32",
            "tenda@9:3.3x3.2 #5a3a32",
            "filo@0:6.2",
            "zona@2:0-1x4 travertino #5a3a32",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
