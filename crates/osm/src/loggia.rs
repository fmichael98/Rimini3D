//! A market hall somebody measured and wrote in the corrections
//! (`loggia:*`): where its front stands, where the hall goes behind it, its
//! arches, its heights, its counters. The map draws a closed block; here it
//! is replaced by what was measured.
//!
//! See `docs/DATI.md`, «Logge e mercati coperti misurati». A piece that
//! cannot be read leaves the building as the map draws it.

use glam::Vec2;
use rimini_domain::city::{Building, BuildingSpec, Colour};
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::loggia::{Arch, Counters, Front, Hall, Heights, LoggiaSpec};
use rimini_domain::math::sin_cos;

use crate::raw::Tags;
use crate::report::Report;
use crate::tags::{self, get};

/// Stone nobody gave a colour to.
const STONE: Colour = Colour([214, 204, 186]);

/// The numbers of a tag written `a:b:c`, if they are as many as expected.
pub(crate) fn listed<const N: usize>(tags: &Tags, key: &str) -> Option<[f32; N]> {
    let read = |number: &str| number.trim().parse::<f32>().ok().filter(|n| n.is_finite());
    let all: Option<Vec<f32>> = get(tags, key)?.split(':').map(read).collect();
    all?.try_into().ok()
}

/// The way a bearing points, in degrees from north towards east.
pub(crate) fn way(bearing: f32) -> Vec2 {
    let (east, north) = sin_cos(bearing.to_radians());
    Vec2::new(east, north)
}

/// A small whole number written among others.
fn count(number: f32) -> Option<u8> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be a whole number from 0 to 255 just before"
    )]
    (number.fract() == 0.0 && (0.0..=255.0).contains(&number)).then_some(number as u8)
}

fn front(tags: &Tags) -> Option<Front> {
    let [half, thick, wide, forward] = listed(tags, "loggia:front")?;
    let [from, to, proud] = listed(tags, "loggia:order")?;
    let [radius, springing] = listed(tags, "loggia:arch")?;
    let [axis, side, side_springing] = listed(tags, "loggia:arch:sides")?;
    Some(Front {
        half,
        thick,
        forward: (wide, forward),
        order: ((from, to), proud),
        middle: Arch { radius, springing },
        side: (
            axis,
            Arch {
                radius: side,
                springing: side_springing,
            },
        ),
    })
}

fn heights(tags: &Tags) -> Option<Heights> {
    let [impost, foot, head, low, cornice, ridge] = listed(tags, "loggia:heights")?;
    // The hall may be lower than its front.
    let eaves = match get(tags, "loggia:eaves") {
        Some(_) => listed::<2>(tags, "loggia:eaves").map(|[from, to]| (from, to))?,
        None => (low, cornice),
    };
    let [attic, over, top] = listed(tags, "loggia:attic")?;
    Some(Heights {
        impost,
        capital: (foot, head),
        cornice: (low, cornice),
        eaves,
        ridge,
        attic: (attic, over),
        top,
    })
}

fn read(tags: &Tags, projection: &Projection) -> Option<LoggiaSpec> {
    let (lat, lon) = get(tags, "loggia:position")?.split_once(';')?;
    let place = LatLon::new(lat.trim().parse().ok()?, lon.trim().parse().ok()?).ok()?;
    let [towards, axis] = listed(tags, "loggia:direction")?;
    let [length, half, wall, bays, pier, end] = listed(tags, "loggia:hall")?;
    let [radius, springing, thick] = listed(tags, "loggia:rear")?;
    let counters = if get(tags, "loggia:counters").is_none() {
        None
    } else {
        let [near, far, wall, aisle, ends, gap] = listed(tags, "loggia:counters")?;
        Some(Counters {
            across: (near, far),
            height: (wall, aisle),
            ends,
            gap,
        })
    };
    Some(LoggiaSpec {
        foot: projection.to_plan(place),
        towards: way(towards),
        axis: way(axis),
        length,
        front: front(tags)?,
        hall: Hall {
            half,
            wall,
            bays: count(bays)?,
            pier,
            end,
        },
        rear: (Arch { radius, springing }, thick),
        heights: heights(tags)?,
        counters,
        stone: get(tags, "loggia:stone")
            .and_then(tags::colour)
            .unwrap_or(STONE),
        bricks: get(tags, "loggia:bricks").and_then(tags::colour),
    })
}

/// The hall somebody measured in place of what the map draws
/// (`loggia:hall` turns it on); one that cannot be read or does not hold
/// together is left out, and the building stays.
pub(crate) fn measured(
    spec: BuildingSpec,
    (tags, label): (&Tags, &str),
    projection: &Projection,
    report: &mut Report,
) -> BuildingSpec {
    if get(tags, "loggia:hall").is_none() {
        return spec;
    }
    if let Some(measures) = read(tags, projection) {
        let mut hall = spec.clone();
        hall.loggia = Some(measures);
        if let Ok(building) = Building::new(hall.clone()) {
            // Whoever looks at its footprint from now on looks at the real one.
            hall.outline = building.outline().points().to_vec();
            hall.courtyards.clear();
            hall.eaves = Some(building.eaves());
            return hall;
        }
    }
    report.leave_out("loggia con misure che non stanno insieme", label);
    spec
}

#[cfg(test)]
mod tests {
    use super::*;
    use rimini_domain::city::{BuildingKind, ElementId};

    const WRITTEN: [(&str, &str); 10] = [
        ("loggia:position", "44.0600;12.5650"),
        ("loggia:direction", "180:3"),
        ("loggia:hall", "21:3.05:0.75:4:1.3:2.17"),
        ("loggia:front", "6.5:0.65:3.2:0.22"),
        ("loggia:order", "1.91:2.94:0.14"),
        ("loggia:arch", "1.5:4.8"),
        ("loggia:arch:sides", "4.91:1.33:4.95"),
        ("loggia:rear", "1.6:4.8:0.85"),
        ("loggia:heights", "4.87:6.48:6.78:7.55:8.12:10.2"),
        ("loggia:attic", "11:11.3:12.05"),
    ];

    fn taken(change: Option<(&str, &str)>) -> (BuildingSpec, Report) {
        let mut tags: Tags = WRITTEN
            .iter()
            .chain(&[("loggia:counters", "1.15:1.85:0.78:0.72:3.2:0")])
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        if let Some((key, value)) = change {
            tags.insert(key.to_owned(), value.to_owned());
        }
        let projection = Projection::around(LatLon::new(44.06, 12.565).expect("a place"));
        let square = [Vec2::ZERO, Vec2::X * 9.0, Vec2::splat(9.0), Vec2::Y * 9.0];
        let spec = BuildingSpec::new(ElementId(7), square.to_vec(), BuildingKind::Civic);
        let mut report = Report::default();
        let spec = measured(spec, (&tags, "way/7"), &projection, &mut report);
        (spec, report)
    }

    #[test]
    fn a_hall_is_read_from_what_is_written_and_takes_its_own_footprint() {
        let (spec, report) = taken(None);
        assert!(report.left_out.is_empty());
        let measures = spec.loggia.expect("the hall");
        assert_eq!((measures.hall.bays, measures.counters.is_some()), (4, true));
        assert!((measures.towards + Vec2::Y).length() < 1e-5);
        assert_eq!(measures.stone, STONE);
        assert!(spec.outline.len() > 4 && spec.eaves == Some(8.12));
    }

    #[test]
    fn a_piece_nobody_can_read_leaves_the_block_of_the_map() {
        for (key, value) in [
            ("loggia:position", "44.06"),
            ("loggia:hall", "21:3.05:0.75:four:1.3:2.17"),
            ("loggia:hall", "21:3.05:0.75:40:1.3:2.17"),
            ("loggia:heights", "4.87:6.48"),
            ("loggia:counters", "wide"),
        ] {
            let (spec, report) = taken(Some((key, value)));
            assert!(spec.loggia.is_none() && spec.outline.len() == 4, "{key}");
            assert_eq!(report.left_out.len(), 1, "{key}={value}");
        }
    }
}
