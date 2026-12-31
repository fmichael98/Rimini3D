//! Two small things of a lived-in street, in the words of the map as far as
//! it has them: a pot with something growing in it, a cable from one house
//! to the one across the street.
//!
//! | tag | what it says |
//! | --- | --- |
//! | `man_made=planter` | a pot; `planter:shape` = `round` or `box` |
//! | `width`, `height`, `colour` | of the pot |
//! | `planter:growth` | `bush`, `standard` (a stem and a crown), `climber` |
//! | `planter:over` | how far over its rim that goes, in metres |
//! | `planter:leaves` | the colour of the leaves |
//! | `power=minor_line` on a line of two points | a cable |
//! | `height`, `height:end` | how high its two ends are above the ground |
//! | `cable:sag`, `cable:thick` | how far it hangs in the middle; how thick it is |

use glam::Vec2;
use rimini_domain::cable::Cable;
use rimini_domain::city::Colour;
use rimini_domain::planter::{Growth, Planter, PotShape};

use crate::raw::Tags;
use crate::report::Report;
use crate::tags::{self, get, is, length};

/// Baked clay.
const CLAY: Colour = Colour([176, 98, 70]);
const SENSELESS: &str = "cavo dalle misure senza senso";

/// The pot a point is, if somebody measured it: a pot of any size would be
/// made up.
pub(crate) fn planter(tags: &Tags) -> Option<Planter> {
    if !is(tags, "man_made", &["planter"]) {
        return None;
    }
    let shape = match get(tags, "planter:shape") {
        Some("box") => PotShape::Box,
        Some("round") | None => PotShape::Round,
        Some(_) => return None,
    };
    let growth = match get(tags, "planter:growth") {
        Some("standard") => Growth::Standard,
        Some("climber") => Growth::Climber,
        Some("bush") | None => Growth::Bush,
        Some(_) => return None,
    };
    let colour = |key| get(tags, key).and_then(tags::colour);
    Planter::new(
        (shape, colour("colour").unwrap_or(CLAY)),
        (length(tags, "width")?, length(tags, "height")?),
        (growth, length(tags, "planter:over")?),
        colour("planter:leaves"),
    )
}

/// The cables among some lines of the map (their label, their points, their
/// tags): those whose ends somebody measured.
pub(crate) fn cables<'a>(
    lines: impl Iterator<Item = (&'a str, &'a [Vec2], &'a Tags)>,
    report: &mut Report,
) -> Vec<Cable> {
    let hung = lines.filter(|(_, _, tags)| {
        is(tags, "power", &["minor_line"]) && tags.contains_key("cable:sag")
    });
    hung.filter_map(|(label, points, tags)| {
        let cable = cable(points, tags);
        if cable.is_none() {
            report.leave_out(SENSELESS, label);
        }
        cable
    })
    .collect()
}

fn cable(points: &[Vec2], tags: &Tags) -> Option<Cable> {
    let height = length(tags, "height")?;
    let end = length(tags, "height:end").unwrap_or(height);
    Cable::new(
        [(*points.first()?, height), (*points.last()?, end)],
        length(tags, "cable:sag")?,
        length(tags, "cable:thick").unwrap_or(0.018),
    )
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

    #[test]
    fn a_pot_is_read_with_its_measures_and_none_is_made_up() {
        let olive = [
            ("man_made", "planter"),
            ("width", "0.95"),
            ("height", "0.7"),
            ("planter:growth", "standard"),
            ("planter:over", "2.1"),
        ];
        let pot = planter(&tags(&olive)).expect("a pot");
        assert_eq!((pot.growth(), pot.colour()), (Growth::Standard, CLAY));
        assert!((pot.width() - 0.95).abs() < 1e-6 && (pot.over() - 2.1).abs() < 1e-6);
        // A pot nobody measured, and something else.
        assert_eq!(planter(&tags(&olive[..1])), None);
        assert_eq!(planter(&tags(&olive[1..])), None);
    }

    #[test]
    fn a_cable_is_a_line_with_the_height_of_its_ends() {
        let (there, wire) = (
            [Vec2::ZERO, Vec2::new(4.0, 0.0)],
            tags(&[
                ("power", "minor_line"),
                ("height", "5.2"),
                ("cable:sag", "0.2"),
            ]),
        );
        let low = tags(&[
            ("power", "minor_line"),
            ("height", "1.2"),
            ("cable:sag", "0.2"),
        ]);
        // One of the map, whose ends nobody measured.
        let plain = tags(&[("power", "minor_line")]);
        let mut report = Report::default();
        let lines = [("a", &wire), ("b", &low), ("c", &plain)];
        let made = cables(
            lines
                .iter()
                .map(|(label, tags)| (*label, &there[..], *tags)),
            &mut report,
        );
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].ends()[1], (there[1], 5.2));
        assert_eq!(report.left_out_count(), 1);
    }
}
