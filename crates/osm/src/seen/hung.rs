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
//! - `cassetta@axis:foot x width #flowers`, a box of flowers; the axis may
//!   be several, `1.2+2.5*3`.

use rimini_domain::city::WallFinish;
use rimini_domain::hung::{BlindArch, Downpipe, FlowerBox, Hung, Patch};

use super::{number, places, range};
use crate::tags;

const PIPE: &str = "pluviale@";
const PATCH: &str = "zona@";
const FLOWERS: &str = "cassetta@";
const ARCH: &str = "arcone@";

/// Whether a piece of the list of a wall is one of these.
pub(super) fn is_one(piece: &str) -> bool {
    [PIPE, PATCH, FLOWERS, ARCH]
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

fn patch(text: &str) -> Option<Hung> {
    let (axis, rest) = text.split_once(':')?;
    let (heights, rest) = rest.split_once('x')?;
    let mut words = rest.split_whitespace();
    let width = number(words.next()?)?;
    let finish = match words.next()? {
        "mattoni" => WallFinish::Brick,
        "intonaco" => WallFinish::Plaster,
        "pietra" => WallFinish::Stone,
        _ => return None,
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
    let width = number(words.next()?)?;
    let band = number(words.next()?.strip_prefix("fascia=")?)?;
    let mut last = words.next()?;
    let mut ring = 0.0;
    if let Some(wide) = last.strip_prefix("ghiera=") {
        ring = number(wide)?;
        last = words.next()?;
    }
    let colour = tags::colour(last)?;
    words.next().is_none().then_some(Hung::Arch(BlindArch {
        axis: number(axis)?,
        heights: range(heights)?,
        width,
        band,
        ring,
        colour,
    }))
}

/// Reads one of them; nothing if it cannot be read.
pub(super) fn read(piece: &str) -> Option<Vec<Hung>> {
    if let Some(text) = piece.strip_prefix(PIPE) {
        return pipes(text);
    }
    if let Some(text) = piece.strip_prefix(PATCH) {
        return patch(text).map(|thing| vec![thing]);
    }
    if let Some(text) = piece.strip_prefix(ARCH) {
        return arch(text).map(|thing| vec![thing]);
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
}
