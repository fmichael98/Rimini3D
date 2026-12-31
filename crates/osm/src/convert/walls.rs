//! What is written of the walls of a palace one by one, and of a front
//! with no arcade.
//!
//! `front:wall:<bearing>`: what somebody saw open in the wall that looks
//! that way (degrees from north), with `;` between the pieces. A piece is a
//! polifora, written as on the front (`axis:lights:pitch:sill:springing:head`
//! and `:field` under a blind arch), or a single opening with a round head,
//! `window@axis:sill-head x width` (`blind@…` for one with its blind down,
//! `door@…` for one that is walked through), or the flight of steps built against the wall,
//! `stair@from-to:top x width` (it climbs from `from` to a landing that ends
//! at `to`, `top` above the floor of the portico, and stands `width` out
//! of the wall), and after another `:` the flight below it, that climbs
//! along the front to a landing at the corner: `length x landing x width`.
//! What that stair has besides is a piece each: `lion@height` (a beast on
//! the pier at its foot), `slab@front:from-to:low-high` and `slab@side:…` (a
//! slab in the face of the landing that looks where the front looks, or
//! where this wall looks; from the corner of the building outwards),
//! `under@from-to:crown@at:radius` (the arch under the upper flight).
//! Distances from the left end of the wall for who looks at
//! it, heights from the floor of the portico.
//!
//! `front:arcade=0` with `front:sides=like`: no arcade at all. Every wall of
//! the building stands on the ground and is made as the sides say.

use glam::Vec2;
use rimini_domain::front::{
    ArcadeFrontSpec, ArchShape, Arched, Archetti, CornerFlight, Filling, Flight, Gothic, Grate,
    HighMerlon, Hood, Order, Polifora, Portal, Putlogs, Ramps, Rosette, SideWall, Stair, Tablet,
    Trim, UnderArch,
};
use rimini_domain::math::sin_cos;

use super::{FRONT_COLOURS, figures, get, length, opening, relief_of, span, whole};
use crate::raw::Tags;
use crate::tags;

/// The start of the keys that describe one wall each.
const WALL: &str = "front:wall:";

/// A polifora written as its figures.
pub(super) fn polifora(text: &str) -> Option<Polifora> {
    match figures(text)[..] {
        [axis, lights, pitch, sill, springing, head, ref blind @ ..] => Some(Polifora {
            axis,
            lights: whole(lights)?,
            pitch,
            sill,
            springing,
            head,
            blind: blind.first().copied(),
        }),
        _ => None,
    }
}

/// A single opening: `window@axis:sill-head x width`, `blind@…` when its
/// blind is down, or `door@…`.
fn arched(text: &str) -> Option<Arched> {
    let (kind, rest) = text.split_once('@')?;
    let filling = match kind.trim() {
        "window" => Filling::Glass,
        "blind" => Filling::Blind,
        "door" => Filling::Doorway,
        _ => return None,
    };
    let (axis, shape) = rest.split_once(':')?;
    let (sill, head, width) = opening(shape)?;
    Some(Arched {
        axis: axis.trim().parse().ok()?,
        sill,
        head,
        width,
        filling,
    })
}

/// A flight of steps against the wall: `stair@from-to:top x width`.
fn flight(text: &str) -> Option<Flight> {
    let (kind, rest) = text.split_once('@')?;
    if kind.trim() != "stair" {
        return None;
    }
    let (along, shape) = rest.split_once(':')?;
    let (from, to) = span(along)?;
    let (upper, lower) = match shape.split_once(':') {
        Some((upper, lower)) => (upper, Some(lower)),
        None => (shape, None),
    };
    let (top, width) = upper.split_once('x')?;
    // The flight below it: `length x landing x width`.
    let corner = match lower {
        Some(text) => {
            let measures: Option<Vec<f32>> =
                text.split('x').map(|one| one.trim().parse().ok()).collect();
            let [run, top, width] = measures?[..] else {
                return None;
            };
            Some(CornerFlight { run, top, width })
        }
        None => None,
    };
    Some(Flight {
        from,
        to,
        top: top.trim().parse().ok()?,
        width: width.trim().parse().ok()?,
        corner,
        trim: Trim::default(),
    })
}

/// A slab in a face of the landing: `from-to:low-high`.
fn tablet(text: &str) -> Option<Tablet> {
    let (along, heights) = text.split_once(':')?;
    Some(Tablet {
        along: span(along)?,
        heights: span(heights)?,
    })
}

/// The arch under a flight: `from-to:crown@at:radius`.
fn under(text: &str) -> Option<UnderArch> {
    let (along, circle) = text.split_once(':')?;
    let (from, to) = span(along)?;
    let (crown, place) = circle.split_once('@')?;
    let (at, radius) = place.split_once(':')?;
    let number = |text: &str| text.trim().parse::<f32>().ok();
    Some(UnderArch {
        from,
        to,
        crown: number(crown)?,
        at: number(at)?,
        radius: number(radius)?,
    })
}

/// What the stair of a wall has besides its steps, from the pieces written
/// for that wall. One nobody can read is left out.
fn trim_of<'a>(pieces: impl Iterator<Item = &'a str>) -> Trim {
    let mut trim = Trim::default();
    for (kind, rest) in pieces.filter_map(|piece| piece.split_once('@')) {
        match kind.trim() {
            "lion" => trim.beast = rest.trim().parse().ok(),
            "under" => trim.arch = under(rest),
            "slab" => match rest.split_once(':') {
                Some(("front", text)) => trim.before = tablet(text),
                Some(("side", text)) => trim.beside = tablet(text),
                _ => {}
            },
            _ => {}
        }
    }
    trim
}

/// The walls somebody described one by one. A wall whose bearing is not a
/// number is left out, and so is a piece nobody can read; whether the rest
/// fits the building is for the front to say.
pub(super) fn walls_of(tags: &Tags) -> Vec<SideWall> {
    tags.iter()
        .filter_map(|(key, text)| {
            let bearing = key.strip_prefix(WALL)?.trim().parse::<f32>().ok()?;
            if !bearing.is_finite() {
                return None;
            }
            let (east, north) = sin_cos(bearing.to_radians());
            let pieces = || text.split(';').map(str::trim);
            Some(SideWall {
                towards: Vec2::new(east, north),
                polifore: pieces().filter_map(polifora).collect(),
                arched: pieces().filter_map(arched).collect(),
                stair: pieces().find_map(flight).map(|stair| Flight {
                    trim: trim_of(pieces()),
                    ..stair
                }),
            })
        })
        .collect()
}

/// What a medieval front has besides: `front:battlements:middle` =
/// `width:top` of the merlon in the middle, wider and higher than the
/// others; `front:battlements:gable` = how much the parapet climbs on the
/// two walls beside the front; `front:archetti` = `from-to x pitch` of the
/// cornice of little arches on corbels; `front:grate` = how high the low
/// wall is on which the grates that close the arches stand, and
/// `front:grate:gate` = the arch (from 1) whose grate is a gate;
/// `front:putlogs` = `first:pitch@height;height…` of the holes of the
/// scaffolding; `front:archivolt:colour` = the brick of the bands around
/// the arches, when they are not of stone, and `front:battlements:caps`
/// the colour of the caps of the merlons; `front:grate:rosette` =
/// `middle x side` of the ornament in each grate; `front:imposts=carved` =
/// leaves on the stones the arches spring from; `front:portal` =
/// `jambs:band:stones` of the doorway of a front of one arch, with
/// `front:portal:hood` = `foot-crown x width` of the flat arch over it and
/// `front:portal:gate` = how high its gate is.
pub(super) fn gothic_of(tags: &Tags) -> Gothic {
    let number = |key: &str| get(tags, key).and_then(|text| text.trim().parse::<f32>().ok());
    let high_merlon = match figures(get(tags, "front:battlements:middle").unwrap_or_default())[..] {
        [width, top] => Some(HighMerlon { width, top }),
        _ => None,
    };
    let archetti = get(tags, "front:archetti")
        .and_then(opening)
        .map(|(from, to, pitch)| Archetti { from, to, pitch });
    let gate = get(tags, "front:grate:gate")
        .and_then(|arch| arch.trim().parse::<u8>().ok())
        .and_then(|arch| arch.checked_sub(1));
    let putlogs = get(tags, "front:putlogs").and_then(|text| {
        let (along, rows) = text.split_once('@')?;
        let [first, pitch] = figures(along)[..] else {
            return None;
        };
        let rows: Option<Vec<f32>> = rows.split(';').map(|row| row.trim().parse().ok()).collect();
        Some(Putlogs {
            first,
            pitch,
            rows: rows?,
        })
    });
    Gothic {
        high_merlon,
        gable: number("front:battlements:gable"),
        archetti,
        grate: number("front:grate").map(|sill| Grate {
            sill,
            gate,
            rosette: get(tags, "front:grate:rosette").and_then(rosette),
        }),
        putlogs,
        brick_bands: get(tags, "front:archivolt:colour").and_then(tags::colour),
        caps: get(tags, "front:battlements:caps").and_then(tags::colour),
        carved: get(tags, "front:imposts") == Some("carved"),
        portal: portal_of(tags),
    }
}

/// The ornament of a grate: `middle x side`.
fn rosette(text: &str) -> Option<Rosette> {
    let (at, side) = text.split_once('x')?;
    Some(Rosette {
        at: at.trim().parse().ok()?,
        side: side.trim().parse().ok()?,
    })
}

/// What dresses the doorway of a front of one arch.
fn portal_of(tags: &Tags) -> Option<Portal> {
    let [jambs, band, stones] = figures(get(tags, "front:portal")?)[..] else {
        return None;
    };
    Some(Portal {
        jambs,
        band,
        stones,
        hood: get(tags, "front:portal:hood")
            .and_then(opening)
            .map(|(foot, crown, width)| Hood { foot, crown, width }),
        gate: get(tags, "front:portal:gate").and_then(|text| text.trim().parse().ok()),
    })
}

/// A stair of two flights along the front: `front:stair:ramps` =
/// `rise:run:depth:beyond:up`.
pub(super) fn ramps_of(tags: &Tags) -> Option<Ramps> {
    match figures(get(tags, "front:stair:ramps")?)[..] {
        [rise, run, depth, beyond, up] => Some(Ramps {
            rise,
            run,
            depth,
            beyond,
            up,
        }),
        _ => None,
    }
}

/// A front with no arcade, looking `towards`: its floor, its colours, its
/// string course, the windows of the wall that looks that way and what
/// crowns and dresses every wall. The measures of an arcade are not read.
pub(super) fn walled(tags: &Tags, towards: Vec2) -> ArcadeFrontSpec {
    let colour = |key: &str| get(tags, key).and_then(tags::colour);
    ArcadeFrontSpec {
        towards,
        bays: 0,
        floor: length(tags, "front:floor").unwrap_or(0.0),
        steps: 0,
        stair: Stair::Between,
        arch: ArchShape::Round,
        springing: 1.0,
        pier: 1.0,
        corners: (1.0, 1.0),
        order: Order::Pilasters,
        thick: 0.5,
        depth: 2.0,
        cornice: 0.0,
        rows: Vec::new(),
        polifore: get(tags, "front:polifore")
            .into_iter()
            .flat_map(|text| text.split(';'))
            .filter_map(polifora)
            .collect(),
        course: get(tags, "front:course").and_then(span),
        stone: colour("front:stone").unwrap_or(FRONT_COLOURS.0),
        blinds: colour("front:blinds").unwrap_or(FRONT_COLOURS.1),
        relief: relief_of(tags),
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::front::Sides;

    use super::*;

    fn tags(pairs: &[(&str, &str)]) -> Tags {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn each_wall_is_read_from_its_own_key_and_a_piece_nobody_can_read_is_left_out() {
        let written = tags(&[
            (
                "front:wall:53",
                "8.6:4:1.15:10.51:11.87:12.37:0.12; stair@0-12:5.2x3.1",
            ),
            (
                "front:wall:143",
                "window@1.55:24.4-25.0x0.3; door@1.55:6-9.7x2.0; 1.55:2:0.68:26.4:27.5:27.78; un buco; gate@1:2-3x1",
            ),
            ("front:wall:nord", "window@1:2-3x1"),
            ("front:walls", "window@1:2-3x1"),
        ]);
        let walls = walls_of(&written);
        assert_eq!(walls.len(), 2);
        // Keys come in the order of their letters: 143 before 53.
        let (tower, flank) = (&walls[0], &walls[1]);
        assert!(flank.towards.distance(Vec2::new(0.7986, 0.6018)) < 1e-3);
        assert_eq!((flank.polifore.len(), flank.arched.len()), (1, 0));
        assert_eq!(flank.polifore[0].lights, 4);
        assert_eq!(flank.polifore[0].blind, Some(0.12));
        let stair = Flight {
            from: 0.0,
            to: 12.0,
            top: 5.2,
            width: 3.1,
            corner: None,
            trim: Trim::default(),
        };
        assert_eq!((flank.stair, tower.stair), (Some(stair), None));
        // One that turns the corner, with the measures of its lower flight.
        let turned = flight("stair@0-12:5.2x3.1:3.3x1.7x2.7");
        let corner = CornerFlight {
            run: 3.3,
            top: 1.7,
            width: 2.7,
        };
        assert_eq!(
            turned,
            Some(Flight {
                corner: Some(corner),
                ..stair
            })
        );
        assert_eq!(flight("stair@0-12:5.2x3.1:3.3x1.7"), None);
        assert_eq!((tower.polifore.len(), tower.arched.len()), (1, 2));
        assert_eq!(tower.polifore[0].blind, None);
        assert_eq!(
            tower.arched[1],
            Arched {
                axis: 1.55,
                sill: 6.0,
                head: 9.7,
                width: 2.0,
                filling: Filling::Doorway
            }
        );
        assert_eq!(tower.arched[0].filling, Filling::Glass);
        assert_eq!(walls_of(&tags(&[("front:sides", "like")])).len(), 0);
    }

    #[test]
    fn what_a_stair_has_besides_its_steps_is_read_piece_by_piece() {
        let written = tags(&[(
            "front:wall:53",
            "stair@0-11.9:7.2x3.1:2.6x1.5x2.8; lion@0.9; slab@front:0.1-2.05:0.95-2.17; \
             slab@side:0.2-2.64:0.6-2.1; under@2-8.4:3.58@7.8:6.8",
        )]);
        let trim = walls_of(&written)[0].stair.expect("the stair").trim;
        assert_eq!(trim.beast, Some(0.9));
        let (before, beside) = (trim.before.expect("one"), trim.beside.expect("the other"));
        assert_eq!((before.along, before.heights), ((0.1, 2.05), (0.95, 2.17)));
        assert_eq!((beside.along, beside.heights), ((0.2, 2.64), (0.6, 2.1)));
        let arch = trim.arch.expect("the arch");
        assert_eq!((arch.from, arch.to, arch.crown), (2.0, 8.4, 3.58));
        assert_eq!((arch.at, arch.radius), (7.8, 6.8));
        // What nobody can read is not there, and the stair is.
        let unread = tags(&[(
            "front:wall:53",
            "stair@0-12:5.2x3.1; lion@alto; slab@back:0-1:0-1; slab@side:0-1; under@2-8:3",
        )]);
        let stair = walls_of(&unread)[0].stair.expect("the stair");
        assert_eq!(stair.trim, Trim::default());
    }

    #[test]
    fn a_high_merlon_gables_little_arches_grates_and_a_stair_of_two_flights_are_read() {
        let written = tags(&[
            ("front:battlements:middle", "2.75:19.05"),
            ("front:battlements:gable", "2.7"),
            ("front:archetti", "15.05-15.78x0.24"),
            ("front:grate", "1.0"),
            ("front:grate:gate", "2"),
            ("front:grate:rosette", "4.29x0.8"),
            ("front:imposts", "carved"),
            ("front:portal", "0.3:0.75:0.24"),
            ("front:portal:hood", "4.37-4.85x0.28"),
            ("front:portal:gate", "1.85"),
            ("front:putlogs", "0.5:2.01@7.25; 8.45"),
            ("front:archivolt:colour", "#c79a82"),
            ("front:stair:ramps", "1.5:2.65:2.6:0.3:0.5"),
        ]);
        let gothic = gothic_of(&written);
        assert_eq!(
            gothic.high_merlon,
            Some(HighMerlon {
                width: 2.75,
                top: 19.05
            })
        );
        assert_eq!(gothic.gable, Some(2.7));
        let arches = gothic.archetti.expect("the little arches");
        assert!((arches.from - 15.05).abs() < 1e-6 && (arches.pitch - 0.24).abs() < 1e-6);
        let grate = gothic.grate.expect("the grates");
        assert_eq!((grate.sill, grate.gate), (1.0, Some(1)));
        let rosette = grate.rosette.expect("the rosette");
        assert_eq!((rosette.at, rosette.side), (4.29, 0.8));
        assert!(gothic.carved);
        let portal = gothic.portal.expect("the doorway");
        assert_eq!((portal.jambs, portal.band), (0.3, 0.75));
        assert_eq!((portal.stones, portal.gate), (0.24, Some(1.85)));
        let hood = portal.hood.expect("the flat arch over it");
        assert_eq!((hood.foot, hood.crown, hood.width), (4.37, 4.85, 0.28));
        assert_eq!(gothic.putlogs.expect("the holes").rows, vec![7.25, 8.45]);
        assert!(gothic.brick_bands.is_some());
        let ramps = ramps_of(&written).expect("the two flights");
        assert!((ramps.run - 2.65).abs() < 1e-6 && (ramps.up - 0.5).abs() < 1e-6);
        // What nobody can read is not there.
        let unread = tags(&[
            ("front:battlements:middle", "grande"),
            ("front:archetti", "15-16"),
            ("front:grate:gate", "0"),
            ("front:putlogs", "0.5@7;otto"),
            ("front:portal", "0.3:largo"),
            ("front:portal:gate", "1.85"),
            ("front:stair:ramps", "1.3:2.9"),
        ]);
        assert_eq!(gothic_of(&unread), Gothic::default());
        assert_eq!(ramps_of(&unread), None);
    }

    #[test]
    fn a_front_with_no_arcade_keeps_its_floor_its_windows_and_what_dresses_its_walls() {
        let written = tags(&[
            ("front:arcade", "0"),
            ("front:floor", "0.5"),
            ("front:springing", "9"),
            ("front:polifore", "1.55:2:0.68:26.4:27.5:27.78"),
            ("front:sides", "like"),
            ("front:battlements", "3:30.2:31.5:0.8:0.4:0.55"),
            ("front:stone", "#f4f1ea"),
        ]);
        let spec = walled(&written, Vec2::new(0.0, -1.0));
        assert_eq!(spec.bays, 0);
        assert!((spec.floor - 0.5).abs() < 1e-6 && (spec.springing - 1.0).abs() < 1e-6);
        assert_eq!(spec.polifore.len(), 1);
        assert_eq!(spec.relief.sides, Sides::Like(Vec::new()));
        assert_ne!(spec.relief.crown, rimini_domain::front::Crown::Unmeasured);
    }
}
