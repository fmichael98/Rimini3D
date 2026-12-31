//! What the tags of the map say of a mass of shrubs.
//!
//! A hedge drawn as an area (`barrier=hedge` with `area=yes`) and
//! `natural=shrubbery` are leaves over a piece of ground. `height` and
//! `colour` are words of the map; how they grow (`habit`: `clipped`, `loose`,
//! `tufts`, `algae` on the water, `climbing` on a wall) is a word of ours, for what somebody saw.

use glam::Vec2;
use rimini_domain::city::ElementId;
use rimini_domain::shrubs::{ShrubHabit, Shrubs, ShrubsError, ShrubsSpec};

use crate::raw::Tags;
use crate::tags::{colour, get, is, length};

/// How the shrubs of an outline grow, if it is an outline of shrubs.
pub(crate) fn habit(tags: &Tags) -> Option<ShrubHabit> {
    let usual = if is(tags, "barrier", &["hedge"]) && is(tags, "area", &["yes"]) {
        ShrubHabit::Clipped
    } else if is(tags, "natural", &["shrubbery"]) {
        ShrubHabit::Loose
    } else {
        return None;
    };
    Some(match get(tags, "habit") {
        Some("clipped") => ShrubHabit::Clipped,
        Some("loose") => ShrubHabit::Loose,
        Some("tufts") => ShrubHabit::Tufts,
        Some("algae") => ShrubHabit::Algae,
        Some("climbing") => ShrubHabit::Climbing,
        _ => usual,
    })
}

/// The mass of shrubs on some ground, as high and as green as it is said.
pub(crate) fn mass(
    id: ElementId,
    outline: Vec<Vec2>,
    habit: ShrubHabit,
    tags: &Tags,
) -> Result<Shrubs, ShrubsError> {
    Shrubs::new(ShrubsSpec {
        id,
        outline,
        habit,
        height: length(tags, "height"),
        colour: get(tags, "colour").and_then(colour),
    })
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
    fn a_hedge_as_an_area_and_a_shrubbery_are_shrubs_and_nothing_else_is() {
        let found = |pairs: &[(&str, &str)]| habit(&tags(pairs));
        assert_eq!(
            found(&[("barrier", "hedge"), ("area", "yes")]),
            Some(ShrubHabit::Clipped)
        );
        assert_eq!(found(&[("natural", "shrubbery")]), Some(ShrubHabit::Loose));
        assert_eq!(
            found(&[("natural", "shrubbery"), ("habit", "tufts")]),
            Some(ShrubHabit::Tufts)
        );
        assert_eq!(
            found(&[("natural", "shrubbery"), ("habit", "algae")]),
            Some(ShrubHabit::Algae)
        );
        assert_eq!(
            found(&[("natural", "shrubbery"), ("habit", "climbing")]),
            Some(ShrubHabit::Climbing)
        );
        // A hedge along a line is a barrier.
        assert_eq!(found(&[("barrier", "hedge")]), None);
        assert_eq!(found(&[("landuse", "grass"), ("habit", "tufts")]), None);
    }

    #[test]
    fn their_height_and_their_green_are_those_of_the_tags() {
        let square = || vec![Vec2::ZERO, Vec2::X * 3.0, Vec2::splat(3.0), Vec2::Y * 3.0];
        let read = |pairs: &[(&str, &str)]| {
            mass(ElementId(1), square(), ShrubHabit::Clipped, &tags(pairs))
        };
        let seen = read(&[("height", "0.9 m"), ("colour", "#5a6b3c")]).expect("shrubs");
        assert!((seen.height() - 0.9).abs() < 1e-6);
        assert_eq!(
            seen.colour().map(|colour| colour.0),
            Some([0x5a, 0x6b, 0x3c])
        );
        assert!(read(&[]).is_ok());
        assert_eq!(read(&[("height", "30")]), Err(ShrubsError::Height));
    }
}
