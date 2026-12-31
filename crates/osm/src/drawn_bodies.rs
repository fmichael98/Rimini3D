//! The bodies of a building as somebody drew them on the picture from the air.
//!
//! The heights measured over a building tell its bodies apart (see
//! [`crate::volumes`]), but they come in cells a metre or two wide: a floor
//! set back from every edge, or the head of a staircase on top of it, comes
//! out as a rougher shape, or drowns in what is around it. On the picture
//! their edges are plain. Such a body is drawn with the corrections, under
//! the element it is part of, in a list called `corpi`: `pianta` is its
//! outline, `[[latitude, longitude], …]`.
//!
//! Only its shape is written. How high it stands is what the survey measured
//! over it, today's or a better one tomorrow; and whatever of the building
//! nobody drew is one more body. A body drawn where no building stands, or
//! where nothing was measured, changes nothing. Whatever starts with `_` is
//! a note for people.

use std::collections::BTreeMap;

use glam::Vec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::shape::Polygon;

use crate::ImportError;
use crate::heights::Sample;
use crate::volumes::{self, Body};

/// The word of the corrections under which bodies are listed.
pub(crate) const LIST: &str = "corpi";
/// The outline of one.
const PLAN: &str = "pianta";
/// Less than this, in m², is a sliver left between two lines that were
/// meant to be one, not a body.
const SLIVER: f32 = 4.0;

type Shape = Vec<Vec<[f32; 2]>>;

/// The bodies somebody drew, wherever they are.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct DrawnBodies(Vec<Vec<LatLon>>);

/// Reads the bodies written with the corrections. A slip of the pen in a
/// file of ours stops the import and is said.
pub(crate) fn parse(bytes: &[u8]) -> Result<DrawnBodies, ImportError> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_slice(bytes)
        .map_err(|source| ImportError::Corrections(source.to_string()))?;
    let place = |pair: &serde_json::Value| {
        let pair = pair.as_array().filter(|pair| pair.len() == 2)?;
        LatLon::new(pair[0].as_f64()?, pair[1].as_f64()?).ok()
    };
    let plan = |entry: &serde_json::Value| -> Option<Vec<LatLon>> {
        let ring: Vec<LatLon> = entry
            .get(PLAN)?
            .as_array()?
            .iter()
            .map(place)
            .collect::<Option<_>>()?;
        (ring.len() >= 3).then_some(ring)
    };
    let mut bodies = Vec::new();
    for (element, known) in &all {
        let Some(list) = known.get(LIST) else {
            continue;
        };
        let read: Option<Vec<Vec<LatLon>>> = list
            .as_array()
            .and_then(|list| list.iter().map(plan).collect());
        bodies.extend(read.ok_or_else(|| {
            ImportError::Corrections(format!("{element}: {LIST}: not a list of {PLAN}"))
        })?);
    }
    Ok(DrawnBodies(bodies))
}

/// A ring as the overlay wants it.
fn raw(ring: &[Vec2]) -> Vec<[f32; 2]> {
    ring.iter().map(Vec2::to_array).collect()
}

/// A shape as an outline and its yards, if it is the ground of a body.
fn ground(shape: &Shape) -> Option<(Polygon, Vec<Polygon>)> {
    let mut rings = shape.iter().map(|ring| volumes::tidy(ring));
    let outline = Polygon::new(rings.next()?).ok()?;
    let yards: Vec<Polygon> = rings.filter_map(|ring| Polygon::new(ring).ok()).collect();
    let size = outline.area() - yards.iter().map(Polygon::area).sum::<f32>();
    (size >= SLIVER).then_some((outline, yards))
}

impl DrawnBodies {
    /// The bodies of the building on a footprint, if somebody drew any: each
    /// as high as what was measured over it, and what is left as one more.
    /// Nothing if nobody did, or if over one of them nothing was measured.
    pub(crate) fn on(
        &self,
        outline: &Polygon,
        yards: &[Polygon],
        measured: &dyn Fn(Vec2) -> Option<Sample>,
        projection: &Projection,
    ) -> Option<Vec<Body>> {
        let drawn: Vec<Vec<Vec2>> = self
            .0
            .iter()
            .map(|ring| ring.iter().map(|at| projection.to_plan(*at)).collect())
            .filter(|ring: &Vec<Vec2>| {
                Polygon::new(ring.iter().copied())
                    .is_ok_and(|body| outline.contains(body.interior_point()))
            })
            .collect();
        if drawn.is_empty() {
            return None;
        }
        let holes = yards.iter().map(|yard| {
            let mut ring = raw(yard.points());
            ring.reverse();
            ring
        });
        let mut left: Vec<Shape> = vec![
            std::iter::once(raw(outline.points()))
                .chain(holes)
                .collect(),
        ];
        let mut shapes: Vec<Shape> = Vec::new();
        for ring in &drawn {
            let body: Vec<Shape> = vec![vec![raw(ring)]];
            shapes.extend(left.overlay(&body, OverlayRule::Intersect, FillRule::NonZero));
            left = left.overlay(&body, OverlayRule::Difference, FillRule::NonZero);
        }
        shapes.extend(left);
        shapes
            .iter()
            .filter_map(ground)
            .map(|(outline, yards)| {
                let top = volumes::top(&outline, &yards, measured)?;
                Some(Body {
                    ring: outline.points().to_vec(),
                    holes: yards.iter().map(|yard| yard.points().to_vec()).collect(),
                    height: top.height,
                    level: top.level,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around() -> Projection {
        Projection::around(LatLon::new(44.06, 12.56).expect("on Earth"))
    }

    fn rectangle(from: (f32, f32), to: (f32, f32)) -> Vec<Vec2> {
        [
            (from.0, from.1),
            (to.0, from.1),
            (to.0, to.1),
            (from.0, to.1),
        ]
        .map(|(x, y)| Vec2::new(x, y))
        .to_vec()
    }

    /// The file with a body drawn on each of these rectangles.
    fn file(bodies: &[Vec<Vec2>]) -> String {
        let projection = around();
        let plans: Vec<String> = bodies
            .iter()
            .map(|ring| {
                let places: Vec<String> = ring
                    .iter()
                    .map(|at| {
                        let at = projection.to_geo(*at);
                        format!("[{:.8}, {:.8}]", at.lat(), at.lon())
                    })
                    .collect();
                format!(r#"{{"_nota": "x", "pianta": [{}]}}"#, places.join(","))
            })
            .collect();
        format!(r#"{{"way/7": {{"corpi": [{}]}}}}"#, plans.join(","))
    }

    /// A terrace at 16 m, a floor set back on it at 19, a stair at 22.
    fn measured(at: Vec2) -> Sample {
        let within = |ring: Vec<Vec2>| Polygon::new(ring).is_ok_and(|body| body.contains(at));
        let height = if within(rectangle((8.0, 6.0), (12.0, 11.0))) {
            22.0
        } else if within(rectangle((3.0, 3.0), (17.0, 13.0))) {
            19.0
        } else {
            16.0
        };
        Sample { height, fine: true }
    }

    #[test]
    fn what_somebody_drew_stands_as_high_as_it_was_measured_and_the_rest_around_it() {
        let block = Polygon::new(rectangle((0.0, 0.0), (20.0, 16.0))).expect("a block");
        let drawn = file(&[
            rectangle((8.0, 6.0), (12.0, 11.0)),
            rectangle((3.0, 3.0), (17.0, 13.0)),
        ]);
        let bodies = parse(drawn.as_bytes())
            .expect("two bodies")
            .on(&block, &[], &|at| Some(measured(at)), &around())
            .expect("cut");
        let facts: Vec<(f32, usize)> = bodies
            .iter()
            .map(|body| (body.height.round(), body.holes.len()))
            .collect();
        // The stair, the floor with the stair taken out, the terrace.
        assert_eq!(facts, [(22.0, 0), (19.0, 1), (16.0, 1)]);
        let built: f32 = bodies
            .iter()
            .map(|body| {
                volumes::area(&body.ring)
                    - body
                        .holes
                        .iter()
                        .map(|hole| volumes::area(hole))
                        .sum::<f32>()
            })
            .sum();
        assert!((built - 320.0).abs() < 0.5, "{built}");
    }

    #[test]
    fn where_nobody_drew_or_nothing_was_measured_the_heights_have_their_say() {
        let block = Polygon::new(rectangle((0.0, 0.0), (20.0, 16.0))).expect("a block");
        let elsewhere = file(&[rectangle((108.0, 6.0), (112.0, 11.0))]);
        let elsewhere = parse(elsewhere.as_bytes()).expect("a body");
        assert_eq!(
            elsewhere.on(&block, &[], &|at| Some(measured(at)), &around()),
            None
        );
        let here = file(&[rectangle((8.0, 6.0), (12.0, 11.0))]);
        let here = parse(here.as_bytes()).expect("a body");
        assert_eq!(here.on(&block, &[], &|_| None, &around()), None);
        assert_eq!(
            DrawnBodies::default().on(&block, &[], &|at| Some(measured(at)), &around()),
            None
        );
    }

    #[test]
    fn a_slip_of_the_pen_is_said() {
        for text in [
            r#"{"way/7": {"corpi": 3}}"#,
            r#"{"way/7": {"corpi": [{"piante": []}]}}"#,
            r#"{"way/7": {"corpi": [{"pianta": [[44.0, 12.5], [44.0, 12.6]]}]}}"#,
            r#"{"way/7": {"corpi": [{"pianta": [[44.0], [44.0, 12.6], [44.1, 12.6]]}]}}"#,
        ] {
            let problem = parse(text.as_bytes()).expect_err(text).to_string();
            assert!(problem.contains("way/7"), "{problem}");
        }
        assert_eq!(parse(b"{}").expect("empty"), DrawnBodies::default());
    }
}
