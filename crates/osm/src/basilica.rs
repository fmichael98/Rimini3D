//! A church of brick wrapped in marble somebody measured and wrote in the
//! corrections (`basilica:*`): its front with its columns and its arches,
//! its flanks, the old church in it, its heights, what stands unfinished
//! over the front, its bell tower.
//!
//! See `docs/DATI.md`, «Una chiesa rivestita e rimasta a metà». One that
//! cannot be read leaves the building as the map draws it.

use rimini_domain::basilica::{
    BasilicaSpec, Bell, Flank, Front, Heights, Old, Round, Shell, Unfinished,
};
use rimini_domain::city::{Building, BuildingSpec, Colour};
use rimini_domain::geo::{LatLon, Projection};

use crate::loggia::{listed, way};
use crate::raw::Tags;
use crate::report::Report;
use crate::tags::{self, get};

/// Stone and brick nobody gave a colour to.
const STONE: Colour = Colour([226, 219, 205]);
const BRICK: Colour = Colour([188, 148, 118]);

/// The three arches of the front, written `axis:radius:band:springing` one
/// after the other with a `;` between them.
fn arches(text: &str) -> Option<[Round; 3]> {
    let arch = |piece: &str| {
        let numbers: Option<Vec<f32>> = piece
            .split(':')
            .map(|one| one.trim().parse().ok())
            .collect();
        let [axis, radius, band, springing] = numbers?.try_into().ok()?;
        Some(Round {
            axis,
            radius,
            band,
            springing,
        })
    };
    let all: Option<Vec<Round>> = text.split(';').map(arch).collect();
    all?.try_into().ok()
}

/// How many arches a flank has, written among other numbers.
fn count(number: f32) -> Option<u8> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be a whole number from 0 to 255 just before"
    )]
    (number.fract() == 0.0 && (0.0..=255.0).contains(&number)).then_some(number as u8)
}

fn read(tags: &Tags, projection: &Projection) -> Option<BasilicaSpec> {
    let (lat, lon) = get(tags, "basilica:position")?.split_once(';')?;
    let place = LatLon::new(lat.trim().parse().ok()?, lon.trim().parse().ok()?).ok()?;
    let [towards] = listed(tags, "basilica:direction")?;
    let [half, deep, plinth, ledge, way_in, recess] = listed(tags, "basilica:shell")?;
    let [c0, c1, c2, c3, column] = listed(tags, "basilica:columns")?;
    let [first, wide, step, many, pier, band, springing] = listed(tags, "basilica:flank")?;
    let [old_half, high, old_deep, apse] = listed(tags, "basilica:old")?;
    let [base, impost, e0, e1, e2, e3, eaves, ridge, l0, l1, l2] =
        listed(tags, "basilica:heights")?;
    let [low, high_x, high_y, left, right, back, top, fall] = listed(tags, "basilica:unfinished")?;
    let [x, z, side, b0, b1, b2, b3, b4, b5, b6, b7] = listed(tags, "basilica:bell")?;
    let colour = |key: &str, usual: Colour| get(tags, key).and_then(tags::colour).unwrap_or(usual);
    Some(BasilicaSpec {
        foot: projection.to_plan(place),
        towards: way(towards),
        shell: Shell {
            half,
            deep,
            plinth,
            ledge,
            way_in,
            recess,
        },
        front: Front {
            columns: [c0, c1, c2, c3],
            column,
            arches: arches(get(tags, "basilica:arches")?)?,
        },
        flank: Flank {
            first,
            wide,
            step,
            count: count(many)?,
            pier,
            arch: (band, springing),
        },
        old: Old {
            half: old_half,
            high,
            deep: old_deep,
            apse,
        },
        heights: Heights {
            plinth: base,
            impost,
            entablature: [e0, e1, e2, e3],
            roof: (eaves, ridge),
            low: [l0, l1, l2],
        },
        unfinished: Unfinished {
            low,
            high: (high_x, high_y),
            stumps: (left, right),
            gable: (back, top, fall),
        },
        bell: Bell {
            at: (x, z),
            side,
            heights: [b0, b1, b2, b3, b4, b5, b6, b7],
        },
        stone: colour("basilica:stone", STONE),
        brick: colour("basilica:brick", BRICK),
    })
}

/// The church somebody measured in place of what the map draws
/// (`basilica:shell` turns it on); one that cannot be read or does not hold
/// together is left out, and the building stays.
pub(crate) fn measured(
    spec: BuildingSpec,
    (tags, label): (&Tags, &str),
    projection: &Projection,
    report: &mut Report,
) -> BuildingSpec {
    if get(tags, "basilica:shell").is_none() {
        return spec;
    }
    if let Some(measures) = read(tags, projection) {
        let mut church = spec.clone();
        church.basilica = Some(measures);
        if let Ok(building) = Building::new(church.clone()) {
            // Whoever looks at its footprint from now on looks at the real one.
            church.outline = building.outline().points().to_vec();
            church.courtyards.clear();
            church.eaves = Some(building.eaves());
            return church;
        }
    }
    report.leave_out("chiesa rivestita con misure che non stanno insieme", label);
    spec
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use rimini_domain::city::{BuildingKind, ElementId};

    const WRITTEN: [(&str, &str); 10] = [
        ("basilica:position", "44.0600;12.5650"),
        ("basilica:direction", "322.7"),
        ("basilica:shell", "15.17:42.3:0.78:0.08:3.42:1.27"),
        ("basilica:columns", "-13.5:-5.2:5.13:13.5:0.5"),
        (
            "basilica:arches",
            "-9.33:2.42:0.6:8.2; -0.04:3.42:0.6:8.24; 9.28:2.42:0.6:8.2",
        ),
        ("basilica:flank", "3.48:3.43:5.28:7:1.5:0.52:8.3"),
        ("basilica:old", "12.6:55.5:62.3:6.4"),
        (
            "basilica:heights",
            "2.5:7.95:12.4:13.02:13.55:14.33:14.4:20.2:13:15.5:17.7",
        ),
        (
            "basilica:unfinished",
            "15.45:6.8:19.3:20.2:22.65:1.75:20.66:0.35",
        ),
        (
            "basilica:bell",
            "-11:-41:6:23.7:25.8:29.2:31.4:33.9:37.3:39.8:42.5",
        ),
    ];

    fn taken(change: Option<(&str, &str)>) -> (BuildingSpec, Report) {
        let mut tags: Tags = WRITTEN
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        if let Some((key, value)) = change {
            tags.insert(key.to_owned(), value.to_owned());
        }
        let projection = Projection::around(LatLon::new(44.06, 12.565).expect("a place"));
        let square = [Vec2::ZERO, Vec2::X * 9.0, Vec2::splat(9.0), Vec2::Y * 9.0];
        let spec = BuildingSpec::new(ElementId(7), square.to_vec(), BuildingKind::Church);
        let mut report = Report::default();
        let spec = measured(spec, (&tags, "way/7"), &projection, &mut report);
        (spec, report)
    }

    #[test]
    fn a_church_is_read_from_what_is_written_and_takes_its_own_footprint() {
        let (spec, report) = taken(None);
        assert!(report.left_out.is_empty());
        let measures = spec.basilica.expect("the church");
        assert_eq!((measures.flank.count, measures.stone), (7, STONE));
        assert!(measures.towards.x < -0.6 && measures.towards.y > 0.79);
        assert!(spec.outline.len() > 20 && spec.eaves == Some(14.33));
    }

    #[test]
    fn a_piece_nobody_can_read_leaves_the_block_of_the_map() {
        for (key, value) in [
            ("basilica:position", "44.06"),
            ("basilica:arches", "-9.33:2.42:0.6:8.2; 9.28:2.42:0.6:8.2"),
            ("basilica:flank", "3.48:3.43:5.28:7.5:1.5:0.52:8.3"),
            ("basilica:heights", "2.5:7.95"),
            ("basilica:columns", "-13.5:-9:5.13:13.5:0.5"),
        ] {
            let (spec, report) = taken(Some((key, value)));
            assert!(spec.basilica.is_none() && spec.outline.len() == 4, "{key}");
            assert_eq!(report.left_out.len(), 1, "{key}={value}");
        }
    }
}
