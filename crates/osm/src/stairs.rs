//! The stairs of the map (`highway=steps`): lines, with a width and a number
//! of steps when somebody wrote them. Here each gets its steps, laid on the
//! ground it climbs ([`Ascent`]); they are floors like any other, drawn and
//! walked on.
//!
//! What the map says is believed: `step_count`, where so many steps climb
//! what the ground climbs, `width`, `surface` (steps of metal are of metal).
//! What it does not say is an estimate: steps of about sixteen centimetres.
//! A stair where the ground of the city does not climb (it goes down under
//! a street, or beside a wall the ground knows nothing of) stays the slope
//! it was, and the report says how many there are.

use rimini_domain::city::{Colour, Paving, Street, StreetKind};
use rimini_domain::floor::ascent::Ascent;
use rimini_domain::floor::{Top, Walkway};
use rimini_domain::inlay::Inlay;
use rimini_domain::matter::Matter;
use rimini_domain::terrain::Terrain;

use crate::raw::Tags;
use crate::report::Report;
use crate::tags;

/// Steps of stone or of concrete nobody saw the colour of, and steps of
/// galvanised sheet: estimates.
const STONE: Colour = Colour([206, 201, 190]);
/// See [`STONE`].
const METAL: Colour = Colour([142, 146, 148]);
/// The mesh of a step of iron left to rust, where nobody saw its colour:
/// red and brown, trodden (by eye, on photographs of piazza sull'Acqua from
/// near by). The frame around it has a surface of its own.
const RUST: Colour = Colour([150, 92, 66]);
/// How much of the ground shows between two steps of iron grating, in
/// metres: by eye, on a photograph of piazza sull'Acqua.
const BETWEEN: f32 = 0.1;
/// Steps of grating as high as this touch one another, in metres: grass
/// grows between lower ones.
const CLOSED: f32 = 0.125;
/// How deep the steps of a stair of grating nobody counted are, in metres.
const TREAD: f32 = 0.45;
/// How long a board of a path of grating is, and from one to the next.
const BOARDS: (f32, f32) = (0.6, 1.0);

/// The steps of every stair among some streets; `written` gives the tags of
/// a street of the map.
pub(crate) fn steps<'a>(
    streets: &[Street],
    written: &dyn Fn(&Street) -> Option<&'a Tags>,
    terrain: &Terrain,
    report: &mut Report,
) -> Vec<Walkway> {
    let mut laid = Vec::new();
    let stairs = streets
        .iter()
        .filter(|street| street.kind() == StreetKind::Steps && !street.is_bridge());
    for street in stairs {
        if let Some(steps) = climbing(street, written(street), terrain) {
            report.stairs.0 += 1;
            laid.push(steps);
        } else {
            report.stairs.1 += 1;
        }
    }
    laid
}

/// The number of steps the map counts on a stair.
fn counted(tags: Option<&Tags>) -> Option<u8> {
    tags.and_then(|tags| tags::whole(tags, "step_count"))
        .and_then(|count| u8::try_from(count).ok())
}

/// The steps of a stair, if the ground of the city climbs under it.
fn climbing(street: &Street, tags: Option<&Tags>, terrain: &Terrain) -> Option<Walkway> {
    let metal = tags.is_some_and(|tags| tags::is(tags, "surface", &["metal", "metal_grid"]));
    let grated = street.paving() == Paving::Grating;
    let (matter, tone) = if metal {
        let usual = if grated { RUST } else { METAL };
        (Matter::Iron, street.tone().unwrap_or(usual))
    } else {
        (Matter::Paving, street.tone().unwrap_or(STONE))
    };
    // How high each step is, if they are as many as somebody counted: where
    // a stair is steep one step begins where the last one ends.
    let ends = [
        street.line().points().first(),
        street.line().points().last(),
    ];
    let [foot, top] = ends.map(|end| end.map_or(0.0, |end| terrain.height_at(*end)));
    let rise = (top - foot).abs() / counted(tags).map_or(1.0, f32::from).max(1.0);
    let ascent = Ascent {
        line: street.line(),
        width: street.width(),
        count: counted(tags),
        gap: if grated && rise < CLOSED {
            BETWEEN
        } else {
            0.0
        },
        matter,
        tone,
    };
    let steps = Walkway::climbing(&ascent, &|at| terrain.height_at(at)).ok()?;
    Some(if grated {
        steps.looking(tone, Top::Grated)
    } else {
        steps
    })
}

/// The boards of every path of iron grating among some streets, let into the
/// ground: `boards=long/every`, in metres along the path, if somebody read
/// them; else as those of piazza sull'Acqua in Rimini. A stair where the
/// ground of the city does not climb is such a path, a board for each step.
pub(crate) fn boards<'a>(
    streets: &[Street],
    written: &dyn Fn(&Street) -> Option<&'a Tags>,
    terrain: &Terrain,
) -> Vec<Inlay> {
    let read = |text: &str| {
        let (long, every) = text.split_once('/')?;
        Some((tags::metres(long)?, tags::metres(every)?))
    };
    let paths = streets
        .iter()
        .filter(|street| street.paving() == Paving::Grating && !street.is_bridge());
    paths
        .filter_map(|path| {
            let tags = written(path);
            let (long, every) = if path.kind() == StreetKind::Steps {
                if climbing(path, tags, terrain).is_some() {
                    return None;
                }
                let length = path.line().length();
                let count = counted(tags).map_or(length / TREAD, f32::from).max(1.0);
                (length / count - BETWEEN, length / count)
            } else {
                tags.and_then(|tags| tags::get(tags, "boards"))
                    .and_then(read)
                    .unwrap_or(BOARDS)
            };
            Inlay::boards(path.line(), (long, path.width()), every).ok()
        })
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use rimini_domain::city::ElementId;

    use rimini_domain::inlay::Stone;

    use super::*;

    fn stair(id: u64, from: (f32, f32), to: (f32, f32)) -> Street {
        let points = [from, to].map(|(x, y)| Vec2::new(x, y)).to_vec();
        Street::new(
            ElementId(id),
            points,
            StreetKind::Steps,
            None,
            None,
            None,
            false,
        )
        .expect("a street")
    }

    /// Ground that climbs three metres in ten to the north, and is level
    /// east of the axis.
    fn slope() -> Terrain {
        let heights = (0..25_u8)
            .map(|index| {
                let (column, row) = (index % 5, index / 5);
                if column < 2 {
                    f32::from(row) * 3.0
                } else {
                    2.0
                }
            })
            .collect();
        Terrain::new(Vec2::splat(-10.0), 10.0, 5, heights).expect("a slope")
    }

    #[test]
    fn a_stair_gets_the_steps_the_map_counts_or_those_the_ground_asks_for() {
        let streets = [
            stair(1, (-8.0, 0.0), (-8.0, 10.0)),
            stair(2, (-5.0, 10.0), (-5.0, 0.0)),
            stair(3, (15.0, 0.0), (15.0, 10.0)),
        ];
        let words = |pairs: &[(&str, &str)]| -> Tags {
            pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect()
        };
        let counted = words(&[("step_count", "20"), ("surface", "metal")]);
        let plain = words(&[("highway", "steps")]);
        let mut report = Report::default();
        let written = |street: &Street| Some(if street.id().0 == 1 { &counted } else { &plain });
        let laid = steps(&streets, &written, &slope(), &mut report);
        // The third goes nowhere: level ground.
        assert_eq!((laid.len(), report.stairs), (2, (2, 1)));
        assert_eq!((laid[0].floors().len(), laid[1].floors().len()), (20, 19));
        assert_eq!(laid[0].floors()[0].matter(), Matter::Iron);
        assert_eq!(laid[1].floors()[0].matter(), Matter::Paving);
        // Drawn downhill or uphill, a stair starts from its lower end.
        let slope = slope();
        for steps in &laid {
            let level = slope.height_at(steps.at());
            let tops: Vec<f32> = steps.floors().iter().map(|f| f.height() + level).collect();
            assert!(tops.windows(2).all(|pair| pair[1] > pair[0]));
        }
    }

    #[test]
    fn a_stair_of_grating_on_level_ground_is_a_board_for_each_step() {
        let on = |id, from: (f32, f32), to: (f32, f32)| {
            let points = [from, to].map(|(x, y)| Vec2::new(x, y)).to_vec();
            let kind = StreetKind::Steps;
            let paving = Some(Paving::Grating);
            Street::new(ElementId(id), points, kind, Some(1.6), paving, None, false)
        };
        let streets = [
            on(1, (-8.0, 0.0), (-8.0, 10.0)).expect("a street"),
            on(2, (15.0, 0.0), (15.0, 3.0)).expect("a street"),
        ];
        let tags: Tags = [("step_count", "6"), ("surface", "metal_grid")]
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .into();
        let written = |_: &Street| Some(&tags);
        // The one that climbs has its steps; the other its boards.
        let laid = steps(&streets, &written, &slope(), &mut Report::default());
        assert_eq!(laid.len(), 1);
        let boards = boards(&streets, &written, &slope());
        assert_eq!(boards.len(), 6);
        assert!(boards.iter().all(|board| board.stone() == Stone::Grate));
        assert!(boards.iter().all(|board| board.middle().x > 14.0));
    }
}
