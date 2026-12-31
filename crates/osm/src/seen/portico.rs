//! The portico on piers under a house, as it is written.
//!
//! Under `muri`, the word `portico` holds the measures of a ground floor open
//! on piers with a flat beam: `altezza` (where the beam starts), `trave`
//! (where it ends and the walls start), `profondo` (from the line of the
//! walls to the wall at the back), `pilastri` (`width x depth #colour`),
//! `tondi` after them for round columns; `imposta` (where the arches from
//! pier to pier spring: then `altezza` is their crown);
//! `dietro` (how far behind the walls they stand), the colours of the beam
//! (`colore_trave`) and of the wall at the back (`colore_fondo`); then, side
//! by side, what is along it: `pilastro@0.4+4.5*8`, `ringhiera@5-9.2`,
//! `gradini@15.8-18.8`, `pavimento@0.6`, `tratto@0-36`, how it ends
//! (`aperto@inizio`, `ringhiera@fine`, `muro@fine`; unsaid, one
//! walks out where nothing stands beyond), and the openings of the
//! wall at the back.

use rimini_domain::colonnade::{ArmSpec, ColonnadeSpec, End, PierShape, Span};

use super::{SIDES, number, openings, pieces, places, range};
use crate::tags;

/// What closes one of the two ends of a side: `inizio`, `fine`.
fn end(arm: &mut ArmSpec, which: &str, closed: End) -> bool {
    match which.trim() {
        "inizio" => arm.ends.0 = closed,
        "fine" => arm.ends.1 = closed,
        _ => return false,
    }
    true
}

/// What a side of the portico is written with, besides openings.
fn piece(arm: &mut ArmSpec, word: &str, text: &str) -> Option<bool> {
    let stretch = |stretches: &mut Vec<Span>| {
        let read = range(text);
        stretches.extend(read);
        read.is_some()
    };
    Some(match word {
        "pilastro" => {
            let read = places(text);
            let found = read.is_some();
            arm.piers.extend(read.unwrap_or_default());
            arm.piers.sort_by(f32::total_cmp);
            found
        }
        // A square pier in a row of columns.
        "pilastrino" => {
            let read = places(text);
            let found = read.is_some();
            let read = read.unwrap_or_default();
            arm.square.extend(&read);
            arm.piers.extend(read);
            arm.piers.sort_by(f32::total_cmp);
            found
        }
        "ringhiera" => end(arm, text, End::Railed) || stretch(&mut arm.rails),
        // Somebody saw a wall there.
        "muro" => end(arm, text, End::Walled),
        "gradini" => stretch(&mut arm.steps),
        "tratto" => {
            arm.extent = range(text);
            arm.extent.is_some()
        }
        "pavimento" => {
            arm.floor = number(text);
            arm.floor.is_some()
        }
        // `fine:2.8` is a way out lower than the portico.
        "aperto" => match text.split_once(':') {
            None => end(arm, text, End::Open),
            Some((which, way)) => {
                let way = number(way);
                match which.trim() {
                    "inizio" => arm.ways.0 = way,
                    _ => arm.ways.1 = way,
                }
                way.is_some() && end(arm, which, End::Open)
            }
        },
        _ => return None,
    })
}

/// One side of the portico.
fn arm(arm: &mut ArmSpec, text: &str) -> Result<(), String> {
    let mut back = Vec::new();
    for written in pieces(text) {
        let known = written
            .split_once('@')
            .and_then(|(word, rest)| piece(arm, word.trim(), rest));
        match known {
            Some(true) => {}
            Some(false) => return Err(format!("«{written}» cannot be read")),
            None => back.push(written),
        }
    }
    arm.back = openings(back.into_iter())?;
    Ok(())
}

/// Reads what is written of the portico of a house.
pub(super) fn read(value: &serde_json::Value) -> Result<ColonnadeSpec, String> {
    let written = value.as_object().ok_or("portico: braces are expected")?;
    let mut spec = ColonnadeSpec {
        height: f32::NAN,
        beam: f32::NAN,
        depth: f32::NAN,
        pier: (f32::NAN, f32::NAN),
        shape: PierShape::Square,
        springing: None,
        set_back: 0.0,
        stone: None,
        lintel: None,
        inside: None,
        arms: Vec::new(),
    };
    for (word, value) in written {
        if word.starts_with('_') {
            continue;
        }
        let text = match value {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Number(number) => number.to_string(),
            _ => return Err(format!("portico: {word}: {value} cannot be read")),
        };
        if let Some((_, side)) = SIDES.iter().find(|(name, _)| name == word) {
            let mut along = ArmSpec::along(*side);
            arm(&mut along, &text).map_err(|what| format!("portico: {word}: {what}"))?;
            spec.arms.push(along);
            continue;
        }
        let read = |into: &mut f32| {
            *into = number(&text).unwrap_or(f32::NAN);
            into.is_finite()
        };
        let sound = match word.as_str() {
            "altezza" => read(&mut spec.height),
            "trave" => read(&mut spec.beam),
            "profondo" => read(&mut spec.depth),
            "dietro" => read(&mut spec.set_back),
            "imposta" => {
                spec.springing = number(&text);
                spec.springing.is_some()
            }
            "pilastri" => {
                let mut words = text.split_whitespace();
                let size = words.next().and_then(|size| size.split_once('x'));
                spec.pier = size
                    .and_then(|(along, across)| Some((number(along)?, number(across)?)))
                    .unwrap_or(spec.pier);
                let mut sound = spec.pier.0.is_finite();
                for word in words {
                    if word == "tondi" {
                        spec.shape = PierShape::Round;
                    } else {
                        spec.stone = tags::colour(word);
                        sound &= spec.stone.is_some();
                    }
                }
                sound
            }
            "colore_trave" => {
                spec.lintel = tags::colour(text.trim());
                spec.lintel.is_some()
            }
            "colore_fondo" => {
                spec.inside = tags::colour(text.trim());
                spec.inside.is_some()
            }
            _ => {
                return Err(format!(
                    "portico: {word}: not a word a portico is described with"
                ));
            }
        };
        if !sound {
            return Err(format!("portico: {word}: {text} cannot be read"));
        }
    }
    // With no beam of its own the walls start on the piers.
    if spec.beam.is_nan() {
        spec.beam = spec.height;
    }
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::Colour;
    use rimini_domain::seen::{OpeningKind, Side};

    use super::*;

    fn written(text: &str) -> Result<ColonnadeSpec, String> {
        read(&serde_json::from_str(text).expect("JSON"))
    }

    #[test]
    fn a_portico_is_read_side_by_side_with_what_is_along_it() {
        let spec = written(
            r##"{"_nota": "misurato", "altezza": 4.75, "trave": "5,26", "profondo": 4,
                "pilastri": "0.75x0.7 #b9b3a8", "dietro": 0.24, "colore_fondo": "#8b837a",
                "fronte": "pilastro@0.4; pilastro@5+4.5*3; ringhiera@5.3-9.1; gradini@10-13; pavimento@0.6; aperto@inizio; vetrina@7:0.6-3.6x3",
                "destra": "tratto@0-12; pilastro@5; ringhiera@fine"}"##,
        )
        .expect("valid");
        assert_eq!((spec.height, spec.beam, spec.depth), (4.75, 5.26, 4.0));
        assert_eq!((spec.pier, spec.set_back), ((0.75, 0.7), 0.24));
        assert_eq!(spec.stone, Some(Colour([0xb9, 0xb3, 0xa8])));
        assert_eq!(spec.inside, Some(Colour([0x8b, 0x83, 0x7a])));
        let on = |side: Side| spec.arms.iter().find(|arm| arm.side == side);
        let front = on(Side::Front).expect("the front");
        let right = on(Side::Right).expect("the right side");
        assert_eq!(front.piers, [0.4, 5.0, 9.5, 14.0]);
        assert_eq!(
            (&front.rails[..], &front.steps[..]),
            (&[(5.3, 9.1)][..], &[(10.0, 13.0)][..])
        );
        let ends = (End::Open, End::Unsaid);
        assert_eq!((front.floor, front.ends), (Some(0.6), ends));
        assert_eq!(front.back[0].kind, OpeningKind::Shop);
        let ends = (End::Unsaid, End::Railed);
        assert_eq!((right.extent, right.ends), (Some((0.0, 12.0)), ends));
    }

    #[test]
    fn a_slip_of_the_pen_in_a_portico_says_where_it_is() {
        for (text, said) in [
            (r#"{"altezza": "alto"}"#, "altezza"),
            (r#"{"altezza": 4, "pilastri": "0.6"}"#, "pilastri"),
            (r#"{"altezza": 4, "archi": 3}"#, "archi"),
            (r#"{"fronte": "pilastro@due"}"#, "pilastro"),
            (r#"{"fronte": "aperto@sempre"}"#, "aperto"),
            (r#"{"destra": "oblò@3:1-2x1"}"#, "oblò"),
            (r#"{"colore_trave": "grigino"}"#, "colore_trave"),
            (r#"{"fronte": 3.5}"#, "fronte"),
        ] {
            let problem = written(text).expect_err(text);
            assert!(problem.contains(said), "{text}: {problem}");
        }
        assert!(read(&serde_json::Value::Null).is_err());
    }
}
