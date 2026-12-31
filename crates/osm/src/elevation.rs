//! Buildings whose elevation somebody measured: what is written in the
//! corrections (`elevation:*`) becomes the bodies of the building, each with
//! its height and its part of the openings.
//!
//! The map draws a long building (a railway station) as one outline. Who
//! measured it wrote where each body begins and ends **along the main front,
//! from its left end for who looks at it**, how high it is, and every
//! opening at its distance along the same line. Here the outline is cut
//! across at those distances, and every body gets the openings, the
//! pilasters and the clock that fall within it.

use glam::Vec2;
use rimini_domain::city::{Building, BuildingSpec, Colour, ElementId, RoofShape};
use rimini_domain::elevation::{Bay, BayKind, Clock, ElevationSpec, Parapet, Pilaster};
use rimini_domain::math::sin_cos;
use rimini_domain::shape::Aabb;

use crate::geometry::clip_ring;
use crate::raw::Tags;
use crate::tags::{self, get};

/// The dressed stone and the plinth of an elevation nobody gave a colour to.
const COLOURS: (Colour, Colour) = (Colour([236, 234, 224]), Colour([150, 146, 140]));
/// How high an entablature is when nobody measured it, in metres.
const ENTABLATURE: f32 = 0.6;
/// The distance between the piers of a parapet when nobody measured it.
const PITCH: f32 = 3.0;
/// The most bodies a building is cut into, and the most openings a
/// repetition can write.
const MOST: (usize, usize) = (64, 80);
/// Farther than any building reaches, in metres.
const FAR: f32 = 1.0e4;

/// A body as it is written: from where to where, its floors, and its
/// heights above the ground: the top of the cornice, the top of what
/// stands on it, the roof; and how high its entablature is.
struct Written {
    span: (f32, f32),
    levels: u8,
    cornice: f32,
    top: f32,
    roof: f32,
    entablature: f32,
    /// The banded pilaster at its corners: `None` where nobody wrote of it.
    quoins: Option<f32>,
}

/// `a-b` as two numbers.
fn span(text: &str) -> Option<(f32, f32)> {
    let (from, to) = text.trim().split_once('-')?;
    let pair = (
        from.trim().parse::<f32>().ok()?,
        to.trim().parse::<f32>().ok()?,
    );
    (pair.0.is_finite() && pair.1.is_finite()).then_some(pair)
}

fn number(text: &str) -> Option<f32> {
    text.trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
}

/// `from-to:levels:cornice:top[:roof[:entablature[:quoins]]]`: without a
/// roof, it lies where the cornice ends; quoins of `0` are none.
fn body(text: &str) -> Option<Written> {
    let mut fields = text.split(':');
    let span = span(fields.next()?)?;
    let levels = tags::levels(fields.next()?.trim())?;
    let cornice = number(fields.next()?)?;
    let top = number(fields.next()?)?;
    let roof = fields.next().map_or(Some(cornice), number)?;
    let entablature = fields.next().map_or(Some(ENTABLATURE), number)?;
    let quoins = match fields.next() {
        Some(text) => Some(number(text)?),
        None => None,
    };
    let stands = span.1 > span.0 && roof >= cornice && top >= roof && fields.next().is_none();
    stands.then_some(Written {
        span,
        levels,
        cornice,
        top,
        roof,
        entablature,
        quoins,
    })
}

/// `axis` or `first+step*count`: the middles of things that repeat.
fn axes(text: &str) -> Option<Vec<f32>> {
    let Some((first, rest)) = text.split_once('+') else {
        return Some(vec![number(text)?]);
    };
    let (step, count) = rest.split_once('*')?;
    let (first, step) = (number(first)?, number(step)?);
    let count = count
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|count| (1..=MOST.1).contains(count))?;
    Some(
        (0..count)
            .map(|index| first + step * index as f32)
            .collect(),
    )
}

/// `kind@axes:sill-head x width`: one opening, or several alike.
fn bays(text: &str) -> Option<Vec<Bay>> {
    let (kind, rest) = text.split_once('@')?;
    let kind = match kind.trim() {
        "arch" => BayKind::Arch,
        "portal" => BayKind::Portal,
        "door" => BayKind::Door,
        "window" => BayKind::Window,
        _ => return None,
    };
    let (middles, opening) = rest.split_once(':')?;
    let (heights, width) = opening.split_once('x')?;
    let ((sill, head), width) = (span(heights)?, number(width)?);
    let made = |axis: f32| Bay {
        kind,
        axis,
        sill,
        head,
        width,
    };
    Some(axes(middles)?.into_iter().map(made).collect())
}

/// `axes x width`: one pilaster, or several alike.
fn pilasters(text: &str) -> Option<Vec<Pilaster>> {
    let (middles, width) = text.split_once('x')?;
    let width = number(width)?;
    Some(
        axes(middles)?
            .into_iter()
            .map(|axis| Pilaster { axis, width })
            .collect(),
    )
}

/// `axis:width x height:dial`.
fn clock(text: &str) -> Option<Clock> {
    let mut fields = text.split(':');
    let axis = number(fields.next()?)?;
    let (width, height) = fields.next()?.split_once('x')?;
    Some(Clock {
        axis,
        width: number(width)?,
        height: number(height)?,
        dial: number(fields.next()?)?,
    })
}

/// The pieces of a tag written as a list, each read on its own: one nobody
/// can read is left out, the others stay.
fn listed<T>(tags: &Tags, key: &str, read: impl Fn(&str) -> Option<Vec<T>>) -> Vec<T> {
    get(tags, key)
        .into_iter()
        .flat_map(|text| text.split(';'))
        .filter(|piece| !piece.trim().is_empty())
        .filter_map(read)
        .flatten()
        .collect()
}

/// Everything written of an elevation but its bodies, for the whole building.
struct Whole {
    origin: Vec2,
    towards: Vec2,
    front: Vec<Bay>,
    back: Vec<Bay>,
    pilasters: Vec<Pilaster>,
    quoins: Option<f32>,
    plinth: f32,
    pitch: f32,
    clock: Option<Clock>,
    stone: Colour,
    base: Colour,
}

impl Whole {
    /// What of it falls within a body.
    fn within(&self, body: &Written) -> ElevationSpec {
        let inside = |axis: f32| axis >= body.span.0 && axis < body.span.1;
        let of = |bays: &[Bay]| {
            bays.iter()
                .copied()
                .filter(|bay| inside(bay.axis))
                .collect()
        };
        ElevationSpec {
            origin: self.origin,
            towards: self.towards,
            front: of(&self.front),
            back: of(&self.back),
            pilasters: self
                .pilasters
                .iter()
                .copied()
                .filter(|pilaster| inside(pilaster.axis))
                .collect(),
            quoins: body.quoins.or(self.quoins).filter(|width| *width > 0.0),
            plinth: self.plinth,
            entablature: body.entablature,
            attic: body.roof - body.cornice,
            parapet: (body.top - body.roof > 0.05).then_some(Parapet {
                height: body.top - body.roof,
                pitch: self.pitch,
            }),
            clock: self.clock.filter(|clock| inside(clock.axis)),
            stone: self.stone,
            base: self.base,
        }
    }
}

/// A step of less than this in a front is the map's, not the building's.
const STEP: f32 = 0.5;

/// A body as the front sees it (along it, and towards where it looks),
/// with its front and its back made straight where the map draws a small
/// step in them, and no corner left in the middle of a straight wall: an
/// opening can then stand anywhere along it.
fn levelled(mut ring: Vec<Vec2>) -> Vec<Vec2> {
    let reach = |(front, back): (f32, f32), point: &Vec2| (front.max(point.y), back.min(point.y));
    let (front, back) = ring.iter().fold((f32::NEG_INFINITY, f32::INFINITY), reach);
    if front - back > 4.0 * STEP {
        for point in &mut ring {
            if point.y > front - STEP {
                point.y = front;
            } else if point.y < back + STEP {
                point.y = back;
            }
        }
    }
    ring.dedup_by(|a, b| a.distance(*b) < 0.01);
    let closed = |ring: &[Vec2]| {
        ring.first()
            .zip(ring.last())
            .is_some_and(|(a, b)| a.distance(*b) < 0.01)
    };
    while ring.len() > 3 && closed(&ring) {
        ring.pop();
    }
    // Drop the corners that turn nowhere.
    let mut index = 0;
    while ring.len() > 3 && index < ring.len() {
        let count = ring.len();
        let (before, here) = (ring[(index + count - 1) % count], ring[index]);
        let after = ring[(index + 1) % count];
        let turn = (here - before).perp_dot(after - here).abs();
        if turn < 1e-3 * (here - before).length().max(1.0) {
            ring.remove(index);
        } else {
            index += 1;
        }
    }
    ring
}

/// What is left of a measured elevation on a piece of its building, after
/// a passage was cut through it: on the ground, the openings that still
/// have their wall; over the passage, the bare wall with what goes round
/// it. Nothing, if even that does not fit the piece.
pub(crate) fn on_a_piece(piece: &mut BuildingSpec) {
    let Some(elevation) = piece.elevation.as_mut() else {
        return;
    };
    let along = Vec2::new(-elevation.towards.y, elevation.towards.x);
    let at = |point: &Vec2| (*point - elevation.origin).dot(along);
    let reach = |(low, high): (f32, f32), point: &Vec2| (low.min(at(point)), high.max(at(point)));
    let (low, high) = piece
        .outline
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), reach);
    let margin = rimini_domain::elevation::BETWEEN + 0.05;
    let stands = |axis: f32, width: f32| {
        piece.base <= 0.0 && axis - width * 0.5 > low + margin && axis + width * 0.5 < high - margin
    };
    elevation.front.retain(|bay| stands(bay.axis, bay.width));
    elevation.back.retain(|bay| stands(bay.axis, bay.width));
    elevation
        .pilasters
        .retain(|pilaster| stands(pilaster.axis, pilaster.width));
    elevation.clock = elevation
        .clock
        .filter(|clock| stands(clock.axis, clock.width));
    if piece.base > 0.0 {
        elevation.plinth = 0.0;
        elevation.quoins = None;
    }
    if Building::new(piece.clone()).is_err() {
        piece.elevation = None;
    }
}

/// The bodies of a building whose elevation is written in its tags, each a
/// building of its own (`id_of` names them). Nothing if nobody wrote any;
/// an error if what is written cannot be read or does not fit the outline:
/// then the building stays as the map draws it.
pub(crate) fn bodies(
    spec: &BuildingSpec,
    tags: &Tags,
    id_of: &dyn Fn(usize) -> ElementId,
) -> Option<Result<Vec<BuildingSpec>, ()>> {
    let written = get(tags, "elevation:bodies")?;
    Some(read(spec, tags, written, id_of).ok_or(()))
}

fn read(
    spec: &BuildingSpec,
    tags: &Tags,
    written: &str,
    id_of: &dyn Fn(usize) -> ElementId,
) -> Option<Vec<BuildingSpec>> {
    let bodies: Vec<Written> = written
        .split(';')
        .filter(|piece| !piece.trim().is_empty())
        .map(body)
        .collect::<Option<_>>()?;
    if bodies.is_empty() || bodies.len() > MOST.0 {
        return None;
    }
    let bearing = get(tags, "elevation:direction").and_then(number)?;
    let (east, north) = sin_cos(bearing.to_radians());
    let towards = Vec2::new(east, north);
    // Along the front from left to right, for who looks at it; distances
    // start where the outline begins on that line.
    let along = Vec2::new(-towards.y, towards.x);
    let start = spec
        .outline
        .iter()
        .map(|point| point.dot(along))
        .fold(f32::INFINITY, f32::min);
    let origin = along * start;
    let colour = |key: &str| get(tags, key).and_then(tags::colour);
    let whole = Whole {
        origin,
        towards,
        front: listed(tags, "elevation:front", bays),
        back: listed(tags, "elevation:back", bays),
        pilasters: listed(tags, "elevation:pilasters", pilasters),
        quoins: get(tags, "elevation:quoins").and_then(number),
        plinth: get(tags, "elevation:plinth")
            .and_then(number)
            .unwrap_or(0.0),
        pitch: get(tags, "elevation:parapet:pitch")
            .and_then(number)
            .unwrap_or(PITCH),
        clock: get(tags, "elevation:clock").and_then(clock),
        stone: colour("elevation:stone").unwrap_or(COLOURS.0),
        base: colour("elevation:plinth:colour").unwrap_or(COLOURS.1),
    };
    // The outline as the front sees it: along it, and away from it.
    let seen: Vec<Vec2> = spec
        .outline
        .iter()
        .map(|point| Vec2::new((*point - origin).dot(along), (*point - origin).dot(towards)))
        .collect();
    bodies
        .iter()
        .enumerate()
        .map(|(index, body)| {
            let strip = Aabb {
                min: Vec2::new(body.span.0, -FAR),
                max: Vec2::new(body.span.1, FAR),
            };
            let ring: Vec<Vec2> = levelled(clip_ring(&seen, strip))
                .into_iter()
                .map(|point| origin + along * point.x + towards * point.y)
                .collect();
            let mut part = BuildingSpec::new(id_of(index), ring, spec.kind);
            part.name.clone_from(&spec.name);
            part.height = Some(body.roof);
            part.levels = Some(body.levels);
            part.roof = Some(RoofShape::Flat);
            part.finish = spec.finish;
            part.wall_colour = spec.wall_colour;
            part.roof_colour = spec.roof_colour;
            part.elevation = Some(whole.within(body));
            Building::new(part.clone()).is_ok().then_some(part)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingKind, ElementSource};
    use rimini_domain::elevation::Face;

    use super::*;

    /// A hall 40 m long and 10 m deep whose front looks south.
    fn hall() -> BuildingSpec {
        let outline = [(0.0, 0.0), (40.0, 0.0), (40.0, 10.0), (0.0, 10.0)];
        let outline = outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
        BuildingSpec::new(ElementId(9), outline, BuildingKind::Civic)
    }

    fn tagged(pairs: &[(&str, &str)]) -> Tags {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    fn id_of(index: usize) -> ElementId {
        ElementId::of(ElementSource::Derived, 100 + index as u64)
    }

    fn written() -> Vec<(&'static str, &'static str)> {
        vec![
            ("elevation:direction", "180"),
            (
                "elevation:bodies",
                "0-12:1:5.6:6.5:5.6; 12-28:2:10:12:11.5:1.8; 28-40:1:6.5:6.5",
            ),
            (
                "elevation:front",
                "portal@16+4*3:0-7x2.8; door@3:0-3x1.4; nonsense; arch@34:1-4.5x2",
            ),
            ("elevation:back", "arch@4+4*2:1-4.5x2"),
            ("elevation:pilasters", "14x0.9; 26 x 0.9"),
            ("elevation:quoins", "0.8"),
            ("elevation:plinth", "1.0"),
            ("elevation:clock", "20:3x2.6:1.4"),
            ("elevation:stone", "#f0ece0"),
        ]
    }

    #[test]
    fn a_building_is_cut_into_the_bodies_somebody_wrote_each_with_its_openings() {
        let parts = bodies(&hall(), &tagged(&written()), &id_of)
            .expect("written")
            .expect("it fits");
        assert_eq!(parts.len(), 3);
        let built: Vec<Building> = parts
            .into_iter()
            .map(|part| Building::new(part).expect("a body"))
            .collect();
        // The front looks south: for who looks at it, its left end is the west one.
        let lengths: Vec<f32> = built
            .iter()
            .map(|body| body.outline().area() / 10.0)
            .collect();
        assert!((lengths[0] - 12.0).abs() < 1e-3 && (lengths[1] - 16.0).abs() < 1e-3);
        assert!(built[0].outline().centroid().x < built[2].outline().centroid().x);
        assert_eq!(
            built.iter().map(Building::id).collect::<Vec<_>>(),
            (0..3).map(id_of).collect::<Vec<_>>()
        );
        assert_eq!(
            built.iter().map(Building::levels).collect::<Vec<_>>(),
            [1, 2, 1]
        );
        // The roof of the middle body lies above its cornice, behind an attic; the parapet ends higher.
        assert!((built[1].eaves() - 11.5).abs() < 1e-5 && (built[0].eaves() - 5.6).abs() < 1e-5);
        let (side, middle) = (
            built[0].elevation().expect("measured"),
            built[1].elevation().expect("measured"),
        );
        // The piece nobody can read is left out; three doorways in the middle, the door on the left.
        assert_eq!(middle.bays(Face::Front).len(), 3);
        assert_eq!(side.bays(Face::Front).len(), 1);
        assert_eq!(side.bays(Face::Back).len(), 2);
        assert_eq!(middle.pilasters().len(), 2);
        assert!(middle.clock().is_some() && side.clock().is_none());
        assert!((middle.entablature() - 1.8).abs() < 1e-6 && (middle.attic() - 1.5).abs() < 1e-6);
        assert!((middle.parapet().expect("a parapet").height - 0.5).abs() < 1e-6);
        assert!((side.parapet().expect("a parapet").height - 0.9).abs() < 1e-6);
        assert!(side.attic().abs() < 1e-6);
        assert!((side.entablature() - ENTABLATURE).abs() < 1e-6);
        assert!(built[2].elevation().expect("measured").parapet().is_none());
        assert_eq!(middle.stone(), Colour([240, 236, 224]));
        // Distances run the same way on every body.
        assert!(middle.abscissa(Vec2::ZERO).abs() < 1e-3);
        assert!((side.abscissa(Vec2::new(40.0, 5.0)) - 40.0).abs() < 1e-3);
    }

    #[test]
    fn a_piece_cut_by_a_passage_keeps_the_openings_that_still_have_their_wall() {
        let parts = bodies(&hall(), &tagged(&written()), &id_of)
            .expect("written")
            .expect("it fits");
        // The middle body loses its first two metres to a passage: the piece on the ground...
        let mut ground = parts[1].clone();
        for point in &mut ground.outline {
            point.x = point.x.max(14.6);
        }
        on_a_piece(&mut ground);
        let left = ground.elevation.as_ref().expect("still measured");
        // ...keeps the doorways at 20 and 24 m, not the one at 16 m nor the pilaster at 14 m.
        assert_eq!(
            left.front.iter().map(|bay| bay.axis).collect::<Vec<_>>(),
            [20.0, 24.0]
        );
        assert_eq!(left.pilasters.len(), 1);
        assert!(left.clock.is_some() && left.plinth > 0.0);
        assert!(Building::new(ground).is_ok());
        // ...and the piece over the passage is a bare wall under the same cornice.
        let mut over = parts[1].clone();
        for point in &mut over.outline {
            point.x = point.x.min(14.6);
        }
        over.base = 3.0;
        on_a_piece(&mut over);
        let bare = over.elevation.as_ref().expect("still measured");
        assert!(bare.front.is_empty() && bare.pilasters.is_empty() && bare.clock.is_none());
        assert!(bare.plinth == 0.0 && bare.quoins.is_none());
        assert!((bare.entablature - 1.8).abs() < 1e-6);
        assert!(Building::new(over).is_ok());
    }

    #[test]
    fn what_cannot_be_read_or_does_not_fit_leaves_the_building_whole() {
        assert!(bodies(&hall(), &tagged(&[("building", "yes")]), &id_of).is_none());
        let broken = |key: &str, value: &'static str| {
            let mut pairs = written();
            pairs.retain(|(found, _)| *found != key);
            pairs.push((Box::leak(key.to_owned().into_boxed_str()), value));
            bodies(&hall(), &tagged(&pairs), &id_of).expect("written")
        };
        // A body nobody can read, no direction, an opening taller than its wall, a body off the building.
        assert!(broken("elevation:bodies", "0-12:1; 12-40:x:2").is_err());
        // A roof below the cornice, a top below the roof.
        assert!(broken("elevation:bodies", "0-40:1:6.5:6.5:5").is_err());
        assert!(broken("elevation:bodies", "0-40:1:6.5:6:6.5").is_err());
        assert!(broken("elevation:direction", "south").is_err());
        assert!(broken("elevation:front", "arch@34:1-9x2").is_err());
        assert!(broken("elevation:bodies", "0-12:1:6.5:6.5; 50-60:1:6.5:6.5").is_err());
        assert!(broken("elevation:front", "arch@34:1-4.5x2").is_ok());
    }
}

#[cfg(test)]
mod steps {
    use super::*;

    #[test]
    fn a_small_step_of_the_map_is_levelled_and_a_straight_wall_has_no_corner_in_it() {
        // Along the front, and towards where it looks: a step of 40 cm in
        // the front, a point in the middle of the back.
        let drawn = [
            (0.0, 0.0),
            (9.0, 0.0),
            (18.0, 0.0),
            (18.0, 12.9),
            (6.0, 12.9),
            (6.0, 12.5),
            (0.0, 12.5),
        ];
        let ring = levelled(drawn.iter().map(|&(x, y)| Vec2::new(x, y)).collect());
        assert_eq!(ring.len(), 4);
        assert!(ring.iter().all(|point| point.y == 0.0 || point.y == 12.9));
        // A step a building does have stays.
        let stepped = [
            (0.0, 0.0),
            (18.0, 0.0),
            (18.0, 13.4),
            (6.0, 13.4),
            (6.0, 12.5),
            (0.0, 12.5),
        ];
        let ring = levelled(stepped.iter().map(|&(x, y)| Vec2::new(x, y)).collect());
        assert_eq!(ring.len(), 6);
    }
}
