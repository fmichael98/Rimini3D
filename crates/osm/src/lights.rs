//! The lights somebody saw by night, in the words of the map: points with a
//! `light_source`.
//!
//! | tag | what it says |
//! | --- | --- |
//! | `light_source=floodlight` | a floodlight at the foot of what it lights |
//! | `light_source=lantern` | a lantern on the wall of a house |
//! | `light:height` | how high it is above the ground, in metres |
//! | `light:direction` | the way it is turned (a lantern: the way its wall looks), in degrees from north turning east |
//! | `light:tilt`, `light:beam` | of a floodlight: how far up it looks and how wide its cone opens, in degrees |
//! | `light:range` | how far it reaches, in metres |
//! | `light:colour` | the colour of its light |
//! | `light:arm` | of a lantern: how far out of its wall it hangs on its wrought arm, if somebody saw it by day |
//! | `light:housing` | of a small floodlight, what it is in: `tube #7f5440` (a tube on a bracket) or `block #8b8d8c` (a block on the ground), with its colour |
//! | `light:known=estimated` | nobody saw it: it is put where one must be |
//!
//! A lamp on its post is `highway=street_lamp`, as on the map: it is a
//! thing that stands in the street, and gives light because it does.

use glam::Vec2;
use rimini_domain::light::{Housing, Known, LAMP_REACH, LAMPLIGHT, Light, LightKind, LightSpec};
use rimini_domain::math::sin_cos;

use crate::raw::{Node, Point, Tags};
use crate::report::Report;
use crate::tags::{self, get, is};

const SENSELESS: &str = "luce dalle misure senza senso";

/// A number of degrees or of metres; `None` where it is missing or no number.
fn number(tags: &Tags, key: &str) -> Option<f32> {
    get(tags, key)?.trim().parse().ok()
}

/// The way of the plan a bearing points.
fn way(bearing: f32) -> Vec2 {
    let (sin, cos) = sin_cos(bearing.to_radians());
    Vec2::new(sin, cos)
}

/// What a point says of its light, if it says it all.
fn told(tags: &Tags, at: Vec2) -> Option<LightSpec> {
    let towards = way(number(tags, "light:direction")?);
    let kind = match get(tags, "light_source")? {
        "floodlight" => LightKind::Flood {
            towards,
            rise: number(tags, "light:tilt")?,
            spread: number(tags, "light:beam")?,
        },
        "lantern" => LightKind::Wall {
            out: towards,
            arm: number(tags, "light:arm"),
        },
        _ => return None,
    };
    Some(LightSpec {
        kind,
        at,
        height: number(tags, "light:height")?,
        colour: get(tags, "light:colour")
            .and_then(tags::colour)
            .unwrap_or(LAMPLIGHT),
        reach: number(tags, "light:range").unwrap_or(LAMP_REACH),
        known: if is(tags, "light:known", &["estimated"]) {
            Known::Estimated
        } else {
            Known::Seen
        },
    })
}

/// What a light is in: `tube #7f5440`, `block #8b8d8c`.
fn housing(tags: &Tags) -> Option<Housing> {
    let mut words = get(tags, "light:housing")?.split_whitespace();
    let of: fn(_) -> _ = match words.next()? {
        "tube" => Housing::Tube,
        "block" => Housing::Block,
        _ => return None,
    };
    Some(of(tags::colour(words.next()?)?))
}

/// The lights among the points of the map.
pub(crate) fn read(
    nodes: &[Node],
    plan: &impl Fn(Point) -> Option<Vec2>,
    report: &mut Report,
) -> Vec<Light> {
    let lit = nodes
        .iter()
        .filter(|node| is(&node.tags, "light_source", &["floodlight", "lantern"]));
    lit.filter_map(|node| {
        let at = plan(Point {
            lat: node.lat,
            lon: node.lon,
        })?;
        let light = told(&node.tags, at).and_then(|spec| Light::new(spec).ok());
        if light.is_none() {
            report.leave_out(SENSELESS, &format!("node/{}", node.id));
        }
        match housing(&node.tags) {
            Some(housing) => light.map(|light| light.housed(housing)),
            None => light,
        }
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::Colour;

    use super::*;

    fn node(id: u64, tags: &[(&str, &str)]) -> Node {
        Node {
            id,
            lat: 1.0,
            lon: 2.0,
            tags: tags
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    fn lights(nodes: &[Node]) -> (Vec<Light>, usize) {
        let mut report = Report::default();
        let plan = |point: Point| Some(Vec2::new(point.lon as f32, point.lat as f32));
        let lights = read(nodes, &plan, &mut report);
        (lights, report.left_out_count())
    }

    #[test]
    fn a_floodlight_and_a_lantern_say_where_they_look_and_who_saw_them() {
        let flood = node(
            1,
            &[
                ("light_source", "floodlight"),
                ("light:height", "0.1"),
                ("light:direction", "90"),
                ("light:tilt", "70"),
                ("light:beam", "60"),
                ("light:range", "22"),
                ("light:colour", "#ffd7bc"),
            ],
        );
        let lantern = node(
            2,
            &[
                ("light_source", "lantern"),
                ("light:height", "9"),
                ("light:direction", "180"),
                ("light:known", "estimated"),
            ],
        );
        // A street lamp is not told here: it stands in the street.
        let lamp = node(3, &[("highway", "street_lamp")]);
        let (lights, wrong) = lights(&[flood, lantern, lamp]);
        assert_eq!((lights.len(), wrong), (2, 0));
        let LightKind::Flood {
            towards,
            rise,
            spread,
        } = lights[0].kind()
        else {
            panic!("a floodlight");
        };
        assert!(towards.distance(Vec2::X) < 1e-4, "{towards}");
        assert_eq!((rise, spread, lights[0].reach()), (70.0, 60.0, 22.0));
        assert_eq!(lights[0].colour(), Colour([0xff, 0xd7, 0xbc]));
        assert_eq!(lights[0].at(), Vec2::new(2.0, 1.0));
        assert_eq!(lights[0].known(), Known::Seen);
        assert!(
            matches!(lights[1].kind(), LightKind::Wall { out, .. } if out.distance(-Vec2::Y) < 1e-4)
        );
        assert_eq!(lights[1].known(), Known::Estimated);
        assert_eq!(lights[1].colour(), LAMPLIGHT);
    }

    #[test]
    fn a_light_with_a_measure_missing_or_mad_is_left_out_and_said() {
        let bare = node(1, &[("light_source", "floodlight")]);
        let mad = node(
            2,
            &[
                ("light_source", "lantern"),
                ("light:height", "900"),
                ("light:direction", "0"),
            ],
        );
        let (lights, wrong) = lights(&[bare, mad]);
        assert_eq!((lights.len(), wrong), (0, 2));
    }
}
