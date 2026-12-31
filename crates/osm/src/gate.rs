//! What somebody measured on a gate and wrote in the corrections: where it
//! really stands, when the map draws something else as its footprint (the
//! remains around the Arch of Augustus, at Rimini), and what is carved on
//! it.

use glam::Vec2;
use rimini_domain::city::Arch;
use rimini_domain::gate::{
    ArchSurveySpec, BlindArch, Columns, Crown, Entablature, Face, Order, Podium, Remain, Shields,
    Slab, Stump, Surround,
};
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::math::sin_cos;

use crate::blocks;
use crate::raw::Tags;
use crate::ruin::ruin_of;
use crate::tags::{get, has};

/// Where a gate stands and which way its wall runs, if somebody measured
/// both: `arch:position` is the middle of its opening on the ground
/// (`latitude;longitude`, in degrees) and `direction` is where its outer
/// face looks, in degrees from north turning east. The wall runs to the
/// right of who looks at the outer face, so that `Arch::through` points
/// into town and what is told "from outside" reads from left to right.
pub(crate) fn placed(tags: &Tags, projection: &Projection) -> Option<(Vec2, Vec2)> {
    let (lat, lon) = get(tags, "arch:position")?.split_once(';')?;
    let place = LatLon::new(lat.trim().parse().ok()?, lon.trim().parse().ok()?).ok()?;
    let bearing: f32 = get(tags, "direction")?.parse().ok()?;
    if !bearing.is_finite() {
        return None;
    }
    let (east, north) = sin_cos(bearing.to_radians());
    Some((projection.to_plan(place), Vec2::new(-north, east)))
}

/// Numbers written one after the other with a separator between them; if
/// one of them is not a number, nothing.
pub(crate) fn numbers(text: &str, separator: char) -> Option<Vec<f32>> {
    text.split(separator)
        .map(|number| number.trim().parse::<f32>().ok())
        .collect()
}

/// The numbers of a tag, if they are as many as expected.
fn listed<const N: usize>(tags: &Tags, key: &str) -> Option<[f32; N]> {
    numbers(get(tags, key)?, ':')?.try_into().ok()
}

/// A count written as a number: whole, and small.
fn count(number: f32) -> Option<u8> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be a whole number from 0 to 255 just before"
    )]
    (number.fract() == 0.0 && (0.0..=255.0).contains(&number)).then_some(number as u8)
}

/// What is left of a face: `stone:whole`, or `stone:` and the height its
/// shafts are broken at; with its slabs (`x0:x1:y0:y1`, separated by `;`).
fn face_of(tags: &Tags, key: &str) -> Option<Face> {
    let (stone, order) = get(tags, key)?.split_once(':')?;
    let order = match order.trim() {
        "whole" => Order::Whole,
        broken => Order::Broken(broken.parse().ok()?),
    };
    let slabs = match get(tags, &format!("{key}:slabs")) {
        None => Vec::new(),
        Some(text) => text
            .split(';')
            .map(|slab| match numbers(slab, ':')?[..] {
                [x0, x1, y0, y1] => Some(Slab {
                    across: (x0, x1),
                    up: (y0, y1),
                }),
                _ => None,
            })
            .collect::<Option<Vec<Slab>>>()?,
    };
    Some(Face {
        stone: stone.trim().parse().ok()?,
        order,
        slabs,
    })
}

/// The stump of the town wall at one end: `back:thick:` and the stretches
/// of its top from the gate outwards, `length@height` separated by commas;
/// `…:arch` is the blind arch in it (`from:to:springing:crown`) and
/// `…:ruin` the rubble beyond its end (`length:height`).
fn stump_of(tags: &Tags, key: &str, on_the_right: bool) -> Option<Stump> {
    let mut parts = get(tags, key)?.splitn(3, ':');
    let back = parts.next()?.trim().parse().ok()?;
    let thick = parts.next()?.trim().parse().ok()?;
    let steps = parts
        .next()?
        .split(',')
        .map(|step| {
            let (long, high) = step.split_once('@')?;
            Some((long.trim().parse().ok()?, high.trim().parse().ok()?))
        })
        .collect::<Option<Vec<(f32, f32)>>>()?;
    let (arch, ruin) = (format!("{key}:arch"), format!("{key}:ruin"));
    let arch = if get(tags, &arch).is_some() {
        let [from, to, springing, crown] = listed(tags, &arch)?;
        Some(BlindArch {
            along: (from, to),
            springing,
            crown,
        })
    } else {
        None
    };
    let ruin = if get(tags, &ruin).is_some() {
        let [long, high] = listed(tags, &ruin)?;
        Some((long, high))
    } else {
        None
    };
    Some(Stump {
        on_the_right,
        back,
        thick,
        steps,
        arch,
        ruin,
    })
}

/// What was measured on a gate, if the corrections say (`arch:columns`
/// turns it on): see `docs/DATI.md`, «Porte romane misurate». A piece that
/// cannot be read leaves the gate without any of it.
pub(crate) fn survey_of(tags: &Tags) -> Option<ArchSurveySpec> {
    let [axis, diameter, base, capital, flutes] = listed(tags, "arch:columns")?;
    let [height, cap, reach] = listed(tags, "arch:podium")?;
    let [foot, architrave, frieze, top, out] = listed(tags, "arch:entablature")?;
    let [pediment, apex] = listed(tags, "arch:pediment")?;
    let shields = if get(tags, "arch:shields").is_some() {
        let [axis, height, radius] = listed(tags, "arch:shields")?;
        Some(Shields {
            axis,
            height,
            radius,
        })
    } else {
        None
    };
    let [archivolt] = listed(tags, "arch:archivolt")?;
    let [key_wide, key_high] = listed(tags, "arch:keystone")?;
    let [impost, impost_thick] = listed(tags, "arch:impost")?;
    let [lean_from, top_width, outer_back, inner_back] = listed(tags, "arch:crown")?;
    let [merlons, merlon_top, merlon, notch] = listed(tags, "arch:battlements")?;
    let mut stumps = Vec::new();
    for (key, on_the_right) in [("arch:wall:left", false), ("arch:wall:right", true)] {
        if get(tags, key).is_some() {
            stumps.push(stump_of(tags, key, on_the_right)?);
        }
    }
    // The low remains in front of it: `left:right:from:to:height`, the
    // middle two from the outer face outwards, separated by `;`.
    let remains = match get(tags, "arch:remains") {
        None => Vec::new(),
        Some(text) => text
            .split(';')
            .map(|remain| match numbers(remain, ':')?[..] {
                [x0, x1, from, to, height] => Some(Remain {
                    across: (x0, x1),
                    front: (from, to),
                    height,
                }),
                _ => None,
            })
            .collect::<Option<Vec<Remain>>>()?,
    };
    Some(ArchSurveySpec {
        podium: Podium { height, cap, reach },
        columns: Columns {
            axis,
            diameter,
            base,
            capital,
            flutes: count(flutes)?,
        },
        entablature: Entablature {
            foot,
            architrave,
            frieze,
            top,
            reach: out,
            pediment,
            apex,
        },
        shields,
        surround: Surround {
            archivolt,
            keystone: (key_wide, key_high),
            impost: (impost, impost_thick),
        },
        crown: Crown {
            lean_from,
            top_width,
            outer_back,
            inner_back,
            merlons: count(merlons)?,
            merlon,
            top: merlon_top,
            notch,
        },
        outer: face_of(tags, "arch:outer")?,
        inner: face_of(tags, "arch:inner")?,
        stumps,
        remains,
        ruin: ruin_of(tags)?.map(Box::new),
    })
}

/// An arch with what somebody measured on it: its blocks one by one, or
/// what is carved on it. Measures that do not fit the arch do not take it
/// away: it stays a plain wall with its opening.
pub(crate) fn dressed(plain: Arch, tags: &Tags) -> Arch {
    if let Some(spec) = blocks::blocks_of(tags) {
        return plain.clone().of_blocks(&spec).unwrap_or(plain);
    }
    match survey_of(tags) {
        Some(spec) => plain.clone().surveyed(&spec).unwrap_or(plain),
        None => plain,
    }
}

/// Whether measures were written for an arch that did not fit it.
pub(crate) fn misfit(arch: &Arch, tags: &Tags) -> bool {
    (has(tags, "arch:columns") && arch.survey().is_none())
        || (has(tags, blocks::OUTER) && arch.blocks().is_none())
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
    fn a_gate_stands_where_somebody_measured_it_with_its_outer_face_where_the_bearing_says() {
        let origin = LatLon::new(44.06, 12.57).expect("a place");
        let projection = Projection::around(origin);
        // A hundred metres north of the origin, looking south-east.
        let written = tags(&[("arch:position", "44.0609;12.57"), ("direction", "135")]);
        let (centre, across) = placed(&written, &projection).expect("placed");
        assert!(
            centre.x.abs() < 0.01 && (centre.y - 100.0).abs() < 0.2,
            "{centre}"
        );
        // The way through (the left of the wall) points into town, away
        // from where the outer face looks; the wall runs to the right of
        // who looks at that face (north-east, looking north-west).
        let through = Vec2::new(-across.y, across.x);
        let north_west = Vec2::new(-1.0, 1.0).normalize();
        assert!(through.distance(north_west) < 1e-4, "{through}");
        assert!(
            across.distance(Vec2::new(1.0, 1.0).normalize()) < 1e-4,
            "{across}"
        );
        // Half of it is nothing: a place with no bearing, a bearing with no place.
        assert!(placed(&tags(&[("arch:position", "44.0609;12.57")]), &projection).is_none());
        assert!(placed(&tags(&[("direction", "135")]), &projection).is_none());
        // Nor is a place nobody can read, or one that is not on Earth.
        for position in ["44.0609", "nord;est", "144.0;12.57"] {
            let written = tags(&[("arch:position", position), ("direction", "135")]);
            assert!(placed(&written, &projection).is_none(), "{position}");
        }
    }
}
