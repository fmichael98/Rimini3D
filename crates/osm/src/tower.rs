//! The measures of a clock tower over its loggia, as they are written.
//!
//! Beside the words every tower has (`height`, `tower:base:height`…), a tower
//! somebody measured part by part says them with `tower:survey:*`, heights
//! from the ground at its middle: see `docs/DATI.md`.

use rimini_domain::city::Colour;
use rimini_domain::clock_tower::{BellTowerLook, TowerSurvey};
use rimini_domain::temple::TempleSurvey;

use crate::raw::Tags;
use crate::tags::{self, get};

/// Two numbers with a word between them: `2.5x3.35`, `18.2@1.3`.
fn pair(text: &str, between: char) -> Option<(f32, f32)> {
    let (first, second) = text.split_once(between)?;
    Some((number(first)?, number(second)?))
}

fn number(text: &str) -> Option<f32> {
    text.trim().replace(',', ".").parse().ok()
}

/// What is written of a tower part by part; `None` if nothing is, or a part
/// of it is missing or cannot be read: the tower is then drawn from its
/// proportions, as if nobody had measured it.
pub(crate) fn survey(tags: &Tags) -> Option<TowerSurvey> {
    let said = |word: &str| get(tags, word);
    let (arches, apart) = said("tower:survey:arches")?.split_once('@')?;
    let (arch, springing) = pair(arches, 'x')?;
    let dials = said("tower:survey:dials")?
        .split(';')
        .map(|dial| pair(dial, 'x'))
        .collect::<Option<Vec<_>>>()?;
    Some(TowerSurvey {
        arch,
        apart: number(apart)?,
        springing,
        thick: number(said("tower:survey:thick")?)?,
        plinth: number(said("tower:survey:plinth")?)?,
        parapet: number(said("tower:survey:parapet")?)?,
        pedestal: pair(said("tower:survey:pedestal")?, 'x')?,
        brick: number(said("tower:survey:brick")?)?,
        belt: number(said("tower:survey:belt")?)?,
        dials,
        bells: pair(said("tower:survey:bells")?, 'x')?,
        tip: pair(said("tower:survey:tip")?, 'x')?,
    })
}

/// The brick of a tower nobody saw the colour of.
const BRICK: Colour = Colour([150, 108, 88]);

/// What somebody saw of a plain tower for bells, `tower:look:*`: the arch of
/// its cell (`width x crown`), the dial of its clock (`height x radius`),
/// the slits under it (`height x width x tall`, with `;` between them), how
/// wide the block on top is, how high its cross. `None` if nobody wrote how
/// its arches are, or a word cannot be read.
pub(crate) fn look(tags: &Tags) -> Option<BellTowerLook> {
    let said = |word: &str| get(tags, word);
    let slit = |text: &str| {
        let (at, size) = text.split_once('x')?;
        let (wide, tall) = pair(size, 'x')?;
        Some((number(at)?, wide, tall))
    };
    Some(BellTowerLook {
        arch: pair(said("tower:look:arch")?, 'x')?,
        dial: match said("tower:look:dial") {
            Some(dial) => Some(pair(dial, 'x')?),
            None => None,
        },
        slits: match said("tower:look:slits") {
            Some(slits) => slits.split(';').map(slit).collect::<Option<_>>()?,
            None => Vec::new(),
        },
        cap: number(said("tower:look:cap")?)?,
        cross: match said("tower:look:cross") {
            Some(cross) => number(cross)?,
            None => 0.0,
        },
        colour: get(tags, "building:colour")
            .and_then(tags::colour)
            .unwrap_or(BRICK),
    })
}

/// What is written over the cornice of a temple, `temple:survey`: the heights
/// at which drum, dome, lantern, its small dome, its tip and the gable over
/// the door end, and how thick its columns are (the radius), with `;` between
/// them.
pub(crate) fn temple(tags: &Tags) -> Option<TempleSurvey> {
    let heights = get(tags, "temple:survey")?
        .split(';')
        .map(number)
        .collect::<Option<Vec<_>>>()?;
    let [drum, dome, lantern, cap, tip, gable, column] = heights[..] else {
        return None;
    };
    Some(TempleSurvey {
        drum,
        dome,
        lantern,
        cap,
        tip,
        gable,
        column,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bell_tower_is_read_as_it_was_seen() {
        let read = |words: &[(&str, &str)]| {
            let tags: Tags = words
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect();
            look(&tags)
        };
        let arch = ("tower:look:arch", "1.82x22.56");
        let cap = ("tower:look:cap", "3.16");
        let plain = read(&[arch, cap]).expect("a tower");
        assert_eq!((plain.arch, plain.cap), ((1.82, 22.56), 3.16));
        assert_eq!((plain.dial, plain.cross), (None, 0.0));
        assert_eq!((plain.slits.len(), plain.colour), (0, BRICK));
        let whole = read(&[
            arch,
            cap,
            ("tower:look:dial", "16.67x0.73"),
            ("tower:look:slits", "14.5x0.37x0.82; 10x0.37x0.88"),
            ("tower:look:cross", "2.7"),
            ("building:colour", "#8f6f62"),
        ])
        .expect("a tower");
        assert_eq!(whole.dial, Some((16.67, 0.73)));
        assert_eq!(whole.slits, [(14.5, 0.37, 0.82), (10.0, 0.37, 0.88)]);
        assert_eq!(whole.colour, Colour([0x8f, 0x6f, 0x62]));
        assert_eq!(read(&[cap]), None);
        assert_eq!(read(&[arch, cap, ("tower:look:dial", "in alto")]), None);
        assert_eq!(read(&[arch, cap, ("tower:look:slits", "14x2")]), None);
    }

    fn tags(change: Option<(&str, &str)>) -> Tags {
        let mut tags: Tags = [
            ("arches", "2.5x3.7@3.33"),
            ("thick", "0,55"),
            ("plinth", "1.3"),
            ("parapet", "7.4"),
            ("pedestal", "4.3x7.95"),
            ("brick", "8.4"),
            ("belt", "13.2"),
            ("dials", "10.6x1.3; 15.4x1.3"),
            ("bells", "1.4x21.3"),
            ("tip", "1.7x27"),
        ]
        .into_iter()
        .map(|(word, value)| (format!("tower:survey:{word}"), value.to_owned()))
        .collect();
        if let Some((word, value)) = change {
            tags.insert(format!("tower:survey:{word}"), value.to_owned());
        }
        tags
    }

    #[test]
    fn a_temple_is_read_from_six_heights_and_the_thickness_of_its_columns() {
        let of = |text: &str| temple(&Tags::from([("temple:survey".to_owned(), text.to_owned())]));
        let survey = of("4.5; 6,2;7.25;7.8;8.25;5.7;0.12").expect("a survey");
        assert_eq!((survey.dome, survey.gable, survey.column), (6.2, 5.7, 0.12));
        assert!(of("4.5;6.2").is_none() && of("4.5;6.2;7;8;alta;5;0.1").is_none());
    }

    #[test]
    fn a_tower_is_read_part_by_part_or_not_at_all() {
        let survey = survey(&tags(None)).expect("a survey");
        assert_eq!(
            (survey.arch, survey.springing, survey.apart),
            (2.5, 3.7, 3.33)
        );
        assert_eq!(survey.dials, [(10.6, 1.3), (15.4, 1.3)]);
        assert_eq!((survey.thick, survey.tip), (0.55, (1.7, 27.0)));
        for (word, wrong) in [
            ("arches", "2.5x3.7"),
            ("dials", "10.6x1.3; alto"),
            ("tip", "27"),
        ] {
            assert!(
                super::survey(&tags(Some((word, wrong)))).is_none(),
                "{word}"
            );
        }
        assert!(super::survey(&Tags::default()).is_none());
    }
}
