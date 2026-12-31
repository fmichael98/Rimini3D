//! A church with a lantern somebody measured and wrote in the corrections
//! (`church:*`): where its front stands, the corners of its hall, its
//! heights, its lantern, its round window, its porch, its wings.
//!
//! See `docs/DATI.md`, «Chiese a pianta centrale misurate». One that cannot
//! be read leaves the building as the map draws it.

use rimini_domain::church::{ChurchSpec, Heights, Lantern, Porch, Rose, Wings};
use rimini_domain::city::{Building, BuildingSpec, Colour};
use rimini_domain::geo::{LatLon, Projection};

use crate::loggia::{listed, way};
use crate::raw::Tags;
use crate::report::Report;
use crate::tags::{self, get};

/// Stone and copper nobody gave a colour to.
const STONE: Colour = Colour([224, 219, 208]);
const COPPER: Colour = Colour([127, 176, 156]);

/// The corners of the hall, written `x,z; x,z; …`.
fn corners(text: &str) -> Option<Vec<(f32, f32)>> {
    text.split(';')
        .map(|corner| {
            let (x, z) = corner.split_once(',')?;
            Some((x.trim().parse().ok()?, z.trim().parse().ok()?))
        })
        .collect()
}

fn heights(tags: &Tags) -> Option<Heights> {
    let [frieze, eaves, roof, floor, glass, crown, tip, cross] = listed(tags, "church:heights")?;
    Some(Heights {
        frieze,
        eaves,
        roof,
        floor,
        glass,
        crown,
        tip,
        cross,
    })
}

fn read(tags: &Tags, projection: &Projection) -> Option<ChurchSpec> {
    let (lat, lon) = get(tags, "church:position")?.split_once(';')?;
    let place = LatLon::new(lat.trim().parse().ok()?, lon.trim().parse().ok()?).ok()?;
    let [towards] = listed(tags, "church:direction")?;
    let [x, z, panes, platform] = listed(tags, "church:lantern")?;
    let [across, up, glass, rim] = listed(tags, "church:rose")?;
    let [from, to, out, high] = listed(tags, "church:porch")?;
    let [left, right, wall, roof] = listed(tags, "church:wings")?;
    let colour = |key: &str, usual: Colour| get(tags, key).and_then(tags::colour).unwrap_or(usual);
    Some(ChurchSpec {
        foot: projection.to_plan(place),
        towards: way(towards),
        walls: corners(get(tags, "church:walls")?)?,
        heights: heights(tags)?,
        lantern: Lantern {
            at: (x, z),
            glass: panes,
            platform,
        },
        rose: Rose {
            at: (across, up),
            glass,
            rim,
        },
        porch: Porch {
            across: (from, to),
            out,
            high,
        },
        wings: Wings {
            ends: (left, right),
            high: wall,
            roof,
        },
        stone: colour("church:stone", STONE),
        copper: colour("church:copper", COPPER),
    })
}

/// The church somebody measured in place of what the map draws
/// (`church:walls` turns it on); one that cannot be read or does not hold
/// together is left out, and the building stays.
pub(crate) fn measured(
    spec: BuildingSpec,
    (tags, label): (&Tags, &str),
    projection: &Projection,
    report: &mut Report,
) -> BuildingSpec {
    if get(tags, "church:walls").is_none() {
        return spec;
    }
    if let Some(measures) = read(tags, projection) {
        let mut church = spec.clone();
        church.church = Some(measures);
        if let Ok(building) = Building::new(church.clone()) {
            // Whoever looks at its footprint from now on looks at the real one.
            church.outline = building.outline().points().to_vec();
            church.courtyards.clear();
            church.eaves = Some(building.eaves());
            return church;
        }
    }
    report.leave_out("chiesa con misure che non stanno insieme", label);
    spec
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use rimini_domain::city::{BuildingKind, ElementId};

    const WRITTEN: [(&str, &str); 8] = [
        ("church:position", "44.0600;12.5650"),
        ("church:direction", "180"),
        (
            "church:walls",
            "-3.8,0; -8,-4.5; -8.4,-10.7; -4.5,-15.6; 3.5,-15.8; 8.1,-10.8; 7.9,-4.8; 3.8,0",
        ),
        ("church:heights", "19.8:20.4:25.4:26.8:30.6:31.3:33.6:36.2"),
        ("church:lantern", "0:-7.9:1.65:2.5"),
        ("church:rose", "-0.1:13.5:1.5:1.9"),
        ("church:porch", "-3.1:2.7:2.4:6.2"),
        ("church:wings", "-7.8:8.5:6:6.7"),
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
        let measures = spec.church.expect("the church");
        assert_eq!((measures.walls.len(), measures.stone), (8, STONE));
        assert!((measures.towards + Vec2::Y).length() < 1e-5);
        assert!(spec.outline.len() == 12 && spec.eaves == Some(20.4));
    }

    #[test]
    fn a_piece_nobody_can_read_leaves_the_block_of_the_map() {
        for (key, value) in [
            ("church:position", "44.06"),
            ("church:walls", "-3.8,0; -8"),
            ("church:walls", "-3.8,0; 3.8,0"),
            ("church:heights", "19.8:20.4"),
            ("church:rose", "0:13.5:1.5:9"),
        ] {
            let (spec, report) = taken(Some((key, value)));
            assert!(spec.church.is_none() && spec.outline.len() == 4, "{key}");
            assert_eq!(report.left_out.len(), 1, "{key}={value}");
        }
    }
}
