//! The bridges of today that a map draws whole: an outline
//! (`man_made=bridge`) with several ways on it, a road and the cycle paths
//! beside it, each a bridge of its own to whoever reads them one by one.
//!
//! Such a bridge is one deck ([`Deck`]): as long and as wide as its
//! outline. The widest road on it carries it; the other ways on it are laid
//! on the deck like streets on the ground. `bridge:roadway:ele` says how
//! high it is from one end to the other, as for the old bridges, and
//! `bridge:spans` how many spans somebody counted. An outline without a
//! road that is a bridge changes nothing.

use glam::Vec2;
use rimini_domain::city::{Deck, Street, StreetKind};
use rimini_domain::shape::Polygon;

use crate::raw::Tags;
use crate::tags;
use crate::terrain::Roadway;

/// A deck as the map tells it, with the outline it comes from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Drawn {
    outline: Polygon,
    deck: Deck,
}

/// The deck an outline draws, and its roadway if somebody measured how high
/// it is.
pub(crate) fn drawn(ring: &[Vec2], written: &Tags) -> Option<(Drawn, Option<Roadway>)> {
    let outline = Polygon::new(ring.iter().copied()).ok()?;
    let around = outline.oriented_box();
    let half = around.axis * around.half_length;
    let (mut from, mut to) = (around.centre - half, around.centre + half);
    // Read from the end that is farther south, and from the west of two.
    if (to.y, to.x) < (from.y, from.x) {
        (from, to) = (to, from);
    }
    let spans = tags::whole(written, "bridge:spans").and_then(|spans| u8::try_from(spans).ok());
    let wide = around.half_width * 2.0;
    let deck = Deck::new(from, to, wide, spans)?;
    let heights: Option<Vec<f32>> = tags::get(written, "bridge:roadway:ele").and_then(|text| {
        let heights = text.split(';').map(|height| height.trim().parse().ok());
        heights.collect()
    });
    let roadway = heights.and_then(|heights| Roadway::new(from, to, heights));
    let roadway = roadway.map(|roadway| roadway.wide(wide));
    Some((Drawn { outline, deck }, roadway))
}

/// The streets, those on a bridge drawn whole each on its deck: the widest
/// road carries it, the others lie on it.
pub(crate) fn carried(streets: &[Street], decks: &[Drawn]) -> Vec<Street> {
    let middle = |street: &Street| street.line().point_at(street.line().length() * 0.5).0;
    let on =
        |deck: &Drawn, street: &Street| street.is_bridge() && deck.outline.contains(middle(street));
    // The longest of the widest roads.
    let first = |deck: &Drawn| {
        let mut widest: Option<(usize, f32, f32)> = None;
        for (index, street) in streets.iter().enumerate() {
            let road = matches!(
                street.kind(),
                StreetKind::Main | StreetKind::Local | StreetKind::Service
            );
            let (width, length) = (street.width(), street.line().length());
            if road
                && on(deck, street)
                && widest.is_none_or(|(_, wide, long)| (width, length) > (wide, long))
            {
                widest = Some((index, width, length));
            }
        }
        widest.map(|(index, ..)| index)
    };
    let carrying: Vec<(usize, &Drawn)> = decks
        .iter()
        .filter_map(|deck| Some((first(deck)?, deck)))
        .collect();
    let laid = streets.iter().enumerate().map(|(index, street)| {
        let deck = carrying
            .iter()
            .find(|(first, deck)| *first == index || on(deck, street));
        match deck {
            Some((first, deck)) if *first == index => street.clone().with_deck(deck.deck),
            Some(_) => street.clone().on_a_deck(),
            None => street.clone(),
        }
    });
    laid.collect()
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{ElementId, Paving};

    use super::*;

    fn way(id: u64, kind: StreetKind, y: f32, width: f32, bridge: bool) -> Street {
        let line = vec![Vec2::new(-15.0, y), Vec2::new(15.0, y)];
        let paving = Some(Paving::Asphalt);
        Street::new(ElementId(id), line, kind, Some(width), paving, None, bridge).expect("a street")
    }

    #[test]
    fn a_bridge_drawn_whole_is_one_deck_with_everything_on_it() {
        let ring = [(-22.0, -8.0), (22.0, -8.0), (22.0, 9.0), (-22.0, 9.0)];
        let ring = ring.map(|(x, y)| Vec2::new(x, y));
        let words = |pairs: &[(&str, &str)]| -> Tags {
            let owned = pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()));
            owned.collect()
        };
        let written = words(&[("bridge:spans", "3"), ("bridge:roadway:ele", "3.7;4.5;3.9")]);
        let (bridge, roadway) = drawn(&ring, &written).expect("a bridge");
        assert!(roadway.is_some() && drawn(&ring, &Tags::new()).expect("a bridge").1.is_none());
        let streets = vec![
            way(1, StreetKind::Cycleway, -6.0, 2.5, true),
            way(2, StreetKind::Main, 0.0, 8.0, true),
            way(3, StreetKind::Main, 5.0, 4.0, true),
            way(4, StreetKind::Main, 40.0, 9.0, true),
            way(5, StreetKind::Main, 0.0, 12.0, false),
        ];
        let laid = carried(&streets, &[bridge]);
        let bridges: Vec<bool> = laid.iter().map(Street::is_bridge).collect();
        assert_eq!(bridges, [false, true, false, true, false]);
        let deck = laid[1].deck().expect("its deck");
        assert_eq!(deck.spans(), Some(3));
        assert!((deck.width() - 17.0).abs() < 1e-3);
        assert!((deck.from().distance(deck.to()) - 44.0).abs() < 1e-3);
        assert!((deck.from().y - 0.5).abs() < 1e-3);
        // Far from the outline, and without one, everything is as it was.
        assert_eq!(laid[3], streets[3]);
        assert_eq!(carried(&streets, &[]), streets);
    }
}
