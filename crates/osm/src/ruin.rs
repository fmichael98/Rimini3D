//! What is left of a gate piece by piece, as somebody read it on
//! photographs and wrote it in the corrections: see `docs/DATI.md`, «Una
//! porta pietra per pietra».

use glam::Vec2;
use rimini_domain::ruin::{
    Drum, FaceRuin, Make, Piece, RuinSpec, Sample, Shade, Stretch, Tuft, Voussoir,
};

use crate::gate::numbers;
use crate::raw::Tags;
use crate::tags::get;

/// The key that turns it on: the pieces of the outer face.
const OUTER: &str = "arch:outer:pieces";

/// Every entry of a list separated by `;`: nothing if one cannot be read, an
/// empty list if nobody wrote it.
fn list<T>(tags: &Tags, key: &str, read: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    match get(tags, key) {
        None => Some(Vec::new()),
        Some(text) => text.split(';').map(|entry| read(entry.trim())).collect(),
    }
}

fn make_of(word: &str) -> Option<Make> {
    Some(match word {
        "stone" => Make::Stone,
        "broken" => Make::Broken,
        "mortar" => Make::Mortar,
        "brick" => Make::Brick,
        "core" => Make::Core,
        "ring" => Make::Ring,
        "rubble" => Make::Rubble,
        "sandstone" => Make::Sandstone,
        "turf" => Make::Turf,
        "hole" => Make::Hole,
        _ => return None,
    })
}

/// `make:front:back:tone:warm@x:y,x:y,…`.
fn piece(text: &str) -> Option<Piece> {
    let (what, corners) = text.split_once('@')?;
    let (make, rest) = what.split_once(':')?;
    let [front, back, tone, warm] = numbers(rest, ':')?[..] else {
        return None;
    };
    let outline = corners
        .split(',')
        .map(|corner| match numbers(corner, ':')?[..] {
            [x, y] => Some(Vec2::new(x, y)),
            _ => None,
        })
        .collect::<Option<Vec<Vec2>>>()?;
    Some(Piece {
        make: make_of(make)?,
        outline,
        depth: (front, back),
        shade: Shade { tone, warm },
    })
}

/// `from:to`, or `from:to:proud`.
fn stretch(text: &str) -> Option<Stretch> {
    match numbers(text, ':')?[..] {
        [from, to] => Some(Stretch {
            along: (from, to),
            proud: 0.0,
        }),
        [from, to, proud] => Some(Stretch {
            along: (from, to),
            proud,
        }),
        _ => None,
    }
}

/// `until:carved:tone:warm`, or `worn` for a stone without its mouldings.
fn voussoir(text: &str) -> Option<Voussoir> {
    let mut parts = text.splitn(3, ':');
    let until = parts.next()?.parse().ok()?;
    let carved = match parts.next()? {
        "carved" => true,
        "worn" => false,
        _ => return None,
    };
    let [tone, warm] = numbers(parts.next()?, ':')?[..] else {
        return None;
    };
    Some(Voussoir {
        until,
        carved,
        shade: Shade { tone, warm },
    })
}

/// `top:state`.
fn drum(text: &str) -> Option<(f32, Drum)> {
    let (top, state) = text.split_once(':')?;
    let state = match state {
        "base" => Drum::Base,
        "stump" => Drum::Stump,
        "fluted" => Drum::Fluted,
        "worn" => Drum::Worn,
        "rough" => Drum::Rough,
        "capital" => Drum::Capital,
        "worn_capital" => Drum::WornCapital,
        _ => return None,
    };
    Some((top.parse().ok()?, state))
}

/// `x:y:tone:warm`.
fn sample(text: &str) -> Option<Sample> {
    let [x, y, tone, warm] = numbers(text, ':')?[..] else {
        return None;
    };
    Some(Sample {
        at: Vec2::new(x, y),
        shade: Shade { tone, warm },
    })
}

/// `x:y:out:wide`, with `:dry` for one that is dry.
fn tuft(text: &str) -> Option<Tuft> {
    let (text, dry) = text
        .strip_suffix(":dry")
        .map_or((text, false), |text| (text, true));
    let [x, y, out, wide] = numbers(text, ':')?[..] else {
        return None;
    };
    Some(Tuft {
        at: Vec2::new(x, y),
        out,
        wide,
        dry,
    })
}

fn face(tags: &Tags, side: &str) -> Option<FaceRuin> {
    let key = |what: &str| format!("arch:{side}:{what}");
    let bare = match get(tags, &key("bare")) {
        None => [false, false],
        Some("left") => [true, false],
        Some("right") => [false, true],
        Some("both") => [true, true],
        Some(_) => return None,
    };
    Some(FaceRuin {
        pieces: list(tags, &key("pieces"), piece)?,
        ring: list(tags, &key("ring"), voussoir)?,
        architrave: list(tags, &key("architrave"), stretch)?,
        cornice: list(tags, &key("cornice"), stretch)?,
        raking: list(tags, &key("raking"), stretch)?,
        drums: [
            list(tags, &key("column:left"), drum)?,
            list(tags, &key("column:right"), drum)?,
        ],
        bricks: list(tags, &key("bricks"), sample)?,
        tufts: list(tags, &key("tufts"), tuft)?,
        bare,
    })
}

/// What is left of a gate piece by piece, if somebody wrote it: nothing
/// inside when nobody did, nothing at all when a piece cannot be read.
#[expect(
    clippy::option_option,
    reason = "nobody wrote it, or nobody can read it: two different answers"
)]
pub(crate) fn ruin_of(tags: &Tags) -> Option<Option<RuinSpec>> {
    if get(tags, OUTER).is_none() {
        return Some(None);
    }
    Some(Some(RuinSpec {
        outer: face(tags, "outer")?,
        inner: face(tags, "inner")?,
        masses: list(tags, "arch:masses", piece)?,
    }))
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

    const STONE: &str = "stone:0:-0.7:0.9:1.05@-7.6:1.7,-6.4:1.7,-6.4:2.3,-7.6:2.3";

    #[test]
    fn a_gate_is_read_stone_by_stone() {
        let written = tags(&[
            (
                OUTER,
                "stone:0:-0.7:0.9:1.05@-7.6:1.7,-6.4:1.7,-6.4:2.3;hole:0:-0.4:0.5:1@4.8:6,5:6,5:6.5",
            ),
            ("arch:outer:ring", "90:carved:1:1;180:worn:0.8:1.1"),
            ("arch:outer:cornice", "-7.1:-5:0.46;-4.9:4.9"),
            (
                "arch:outer:column:right",
                "2.1:base;8:fluted;10:worn_capital",
            ),
            ("arch:inner:bricks", "-7:12:0.8:1.2"),
            ("arch:inner:tufts", "1:15:0.1:0.4;2:15:0.1:0.3:dry"),
            ("arch:inner:bare", "right"),
            ("arch:masses", "rubble:-0.2:-1.2:1:1@8:0,10:0,9:5"),
        ]);
        let ruin = ruin_of(&written).expect("readable").expect("written");
        let outer = &ruin.outer;
        assert_eq!(outer.pieces.len(), 2);
        assert_eq!(
            (outer.pieces[0].make, outer.pieces[1].make),
            (Make::Stone, Make::Hole)
        );
        assert_eq!(outer.pieces[0].outline.len(), 3);
        assert!((outer.pieces[0].shade.warm - 1.05).abs() < 1e-6);
        assert!(outer.ring[0].carved && !outer.ring[1].carved);
        assert!((outer.cornice[0].proud - 0.46).abs() < 1e-6 && outer.cornice[1].proud == 0.0);
        assert_eq!(outer.drums[0].len(), 0);
        assert_eq!(outer.drums[1][2], (10.0, Drum::WornCapital));
        assert!(!ruin.inner.tufts[0].dry && ruin.inner.tufts[1].dry);
        assert_eq!(ruin.inner.bare, [false, true]);
        assert_eq!(ruin.masses[0].make, Make::Rubble);
    }

    #[test]
    fn a_piece_nobody_can_read_leaves_nothing() {
        assert_eq!(ruin_of(&tags(&[])), Some(None));
        for (key, value) in [
            (OUTER, "sasso:0:-0.7:1:1@0:0,1:0,1:1"),
            (OUTER, "stone:0:-0.7:1@0:0,1:0,1:1"),
            (OUTER, "stone:0:-0.7:1:1@0:0,1:0:2,1:1"),
            ("arch:outer:ring", "90:intero:1:1"),
            ("arch:inner:cornice", "1"),
            ("arch:inner:column:left", "2.1"),
            ("arch:inner:bare", "sopra"),
            ("arch:masses", "brick"),
        ] {
            // Of two values for the same key the last one counts.
            let written = tags(&[(OUTER, STONE), (key, value)]);
            assert_eq!(ruin_of(&written), None, "{key} = {value}");
        }
    }
}
