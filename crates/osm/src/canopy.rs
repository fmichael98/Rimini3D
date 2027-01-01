//! The roof of a platform on its row of piers, as somebody measured it and
//! wrote it on a `building=roof` in the corrections (see `docs/DATI.md`):
//! `canopy:pier` (how long along the roof x how thick), `canopy:pier:pitch`,
//! `canopy:slab`, `canopy:beam` (how wide x how deep), `canopy:pier:colour`,
//! `canopy:edge:colour`.
//! Where the row does not stand in the middle, `canopy:pier:aside` says how
//! far from it and towards which bearing (`1.7@32`); `canopy:arm` is the bar
//! over each pier from edge to edge (how wide x how deep);
//! `canopy:pier:material=steel` that posts, beam and arms are of steel. A
//! roof that hangs from a wall is `canopy:pier=no` with its arms;
//! `canopy:slope` is how much it goes down for each metre, and towards which
//! bearing (`0.34@212`): `height` is then that of its middle.

use glam::Vec2;
use rimini_domain::canopy::{CanopySpec, Make};
use rimini_domain::city::{Building, BuildingSpec, ElementError};

use rimini_domain::math::sin_cos;

use crate::raw::Tags;
use crate::report::Report;
use crate::tags::{colour, get, is, length, metres};

/// Two measures written as `first x second`: `1.0x0.45`.
fn pair(tags: &Tags, key: &str) -> Option<(f32, f32)> {
    let (first, second) = get(tags, key)?.split_once('x')?;
    Some((metres(first)?, metres(second)?))
}

/// A distance and the bearing it is measured towards: `1.7@32`.
fn aside(text: &str) -> Option<Vec2> {
    let (far, bearing) = text.split_once('@')?;
    let bearing: f32 = bearing.trim().parse().ok()?;
    let (east, north) = sin_cos(bearing.to_radians());
    Some(Vec2::new(east, north) * metres(far)?)
}

/// The piers written on a roof, if any are.
fn written(tags: &Tags) -> Option<CanopySpec> {
    Some(CanopySpec {
        pier: match get(tags, "canopy:pier") {
            Some("no") => None,
            _ => Some(pair(tags, "canopy:pier")?),
        },
        pitch: length(tags, "canopy:pier:pitch")?,
        slab: length(tags, "canopy:slab")?,
        beam: pair(tags, "canopy:beam"),
        aside: get(tags, "canopy:pier:aside").map_or(Some(Vec2::ZERO), aside)?,
        arm: pair(tags, "canopy:arm"),
        fall: get(tags, "canopy:slope").map_or(Some(Vec2::ZERO), aside)?,
        make: if is(tags, "canopy:pier:material", &["steel"]) {
            Make::Steel
        } else {
            Make::Stone
        },
        colour: get(tags, "canopy:pier:colour").and_then(colour),
        edge: get(tags, "canopy:edge:colour").and_then(colour),
    })
}

/// Puts a roof on the piers written on it: `height` is then the top of its
/// slab. Piers that do not fit it are left out and said, and it stays on
/// posts at its corners.
pub(crate) fn on_piers(spec: &mut BuildingSpec, tags: &Tags, label: &str, report: &mut Report) {
    let Some(canopy) = written(tags) else { return };
    let mut standing = spec.clone();
    standing.eaves = spec.height.map(|height| height - canopy.slab);
    standing.canopy = Some(canopy);
    match Building::new(standing.clone()) {
        Err(ElementError::Canopy { .. }) => {
            report.leave_out("pensilina con pilastri che non stanno insieme", label);
        }
        _ => *spec = standing,
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingKind, ElementId};

    use super::*;

    fn tagged(pairs: &[(&str, &str)]) -> Tags {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn the_piers_written_on_a_roof_carry_it_and_those_that_do_not_fit_are_said() {
        let ring = [(0.0, 0.0), (48.0, 0.0), (48.0, 8.0), (0.0, 8.0)];
        let mut roof = BuildingSpec::new(
            ElementId(1),
            ring.map(|(x, y)| Vec2::new(x, y)).to_vec(),
            BuildingKind::Canopy,
        );
        roof.height = Some(5.4);
        let mut tags = tagged(&[
            ("canopy:pier", "1.0x0.45"),
            ("canopy:pier:pitch", "4.8"),
            ("canopy:slab", "0.4"),
            ("canopy:beam", "0.6 x 0.45"),
        ]);
        let mut report = Report::default();
        let mut standing = roof.clone();
        on_piers(&mut standing, &tags, "way/1", &mut report);
        let built = Building::new(standing).expect("a roof");
        assert!((built.eaves() - 5.0).abs() < 1e-5);
        assert_eq!(built.canopy().expect("piers").feet().len(), 10);
        assert!(report.left_out.is_empty());
        // Posts of steel along the back, each with its arm.
        let mut behind = tags.clone();
        for (key, value) in [
            ("canopy:pier:aside", "2.5@0"),
            ("canopy:arm", "0.1x0.25"),
            ("canopy:pier:material", "steel"),
            ("canopy:edge:colour", "#5a4a42"),
        ] {
            behind.insert(key.to_owned(), value.to_owned());
        }
        let mut standing = roof.clone();
        on_piers(&mut standing, &behind, "way/1", &mut report);
        let built = Building::new(standing).expect("a roof");
        let canopy = built.canopy().expect("posts");
        assert_eq!(canopy.make(), Make::Steel);
        assert_eq!(canopy.edge(), colour("#5a4a42"));
        assert!(canopy.feet().iter().all(|foot| (foot.y - 6.5).abs() < 1e-3));
        assert_eq!(canopy.arms().len(), canopy.feet().len());
        // Piers one against the other: the roof stays on its posts.
        tags.insert("canopy:pier:pitch".to_owned(), "1.1".to_owned());
        let mut standing = roof.clone();
        on_piers(&mut standing, &tags, "way/1", &mut report);
        assert_eq!(standing, roof);
        assert_eq!(report.left_out_count(), 1);
        // A roof nobody wrote on is left as it is.
        on_piers(&mut standing, &tagged(&[]), "way/2", &mut report);
        assert_eq!((standing, report.left_out_count()), (roof, 1));
    }
}
