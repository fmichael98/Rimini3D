//! A theatre somebody measured and wrote in the corrections (`playhouse:*`):
//! where its front stands, the bodies one behind the other, the nave, the
//! two orders of the front, what is in every bay of the flanks. The map
//! draws one line around it all; here that line is replaced by the walls
//! that were measured.
//!
//! See `docs/DATI.md`, «Teatri misurati». A piece that cannot be read
//! leaves the building as the map draws it: half a theatre is not one.

use glam::Vec2;
use rimini_domain::city::Colour;
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::math::sin_cos;
use rimini_domain::playhouse::rear::{Behind, Pane};
use rimini_domain::playhouse::{
    Above, Arches, Bay, Body, Doors, Facade, Flanks, Gable, Ground, Nave, PlayhouseSpec, Storey,
};

use crate::raw::Tags;
use crate::tags::{self, get};

/// Stone and columns nobody gave a colour to.
const COLOURS: (Colour, Colour) = (Colour([226, 220, 204]), Colour([206, 150, 116]));

/// The numbers of a tag written `a:b:c`, if they are as many as expected.
fn numbers<const N: usize>(text: &str) -> Option<[f32; N]> {
    let read = |number: &str| number.trim().parse::<f32>().ok().filter(|n| n.is_finite());
    let all: Option<Vec<f32>> = text.split(':').map(read).collect();
    all?.try_into().ok()
}

fn listed<const N: usize>(tags: &Tags, key: &str) -> Option<[f32; N]> {
    numbers(get(tags, key)?)
}

/// The pieces of a tag separated by `;`, each read; one that cannot be read
/// and none of them stands.
fn pieces<T>(tags: &Tags, key: &str, read: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    get(tags, key)?
        .split(';')
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .map(read)
        .collect()
}

/// `a x b`.
fn by(text: &str) -> Option<(f32, f32)> {
    let (a, b) = text.split_once('x')?;
    let [a] = numbers(a)?;
    let [b] = numbers(b)?;
    Some((a, b))
}

/// A small whole number written among others.
pub(crate) fn count(number: f32) -> Option<u8> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be a whole number from 0 to 255 just before"
    )]
    (number.fract() == 0.0 && (0.0..=255.0).contains(&number)).then_some(number as u8)
}

/// `to x width[:colour]`: a body, and the colour of its upper walls.
fn body(text: &str) -> Option<Body> {
    let (size, upper) = match text.split_once(':') {
        Some((size, colour)) => (size, Some(tags::colour(colour)?)),
        None => (text, None),
    };
    let (to, width) = by(size)?;
    Some(Body { to, width, upper })
}

/// `from-to x width:eaves:ridge`: a stretch of the nave.
fn nave(text: &str) -> Option<Nave> {
    let (from, rest) = text.split_once('-')?;
    let [from] = numbers(from)?;
    let mut fields = rest.splitn(2, ':');
    let (to, width) = by(fields.next()?)?;
    let [eaves, ridge] = numbers(fields.next()?)?;
    Some(Nave {
        along: (from, to),
        width,
        eaves,
        ridge,
    })
}

/// `depth:ground:above`: a bay of a flank.
fn bay(text: &str) -> Option<Bay> {
    let mut fields = text.split(':');
    let [at] = numbers(fields.next()?)?;
    let ground = match fields.next()?.trim() {
        "open" => Ground::Open,
        "blank" => Ground::Blank,
        "window" => Ground::Window,
        "small" => Ground::Small,
        "door" => Ground::Door,
        "door+small" => Ground::DoorAndSmall,
        _ => return None,
    };
    let above = match fields.next()?.trim() {
        "blank" => Above::Blank,
        "walled" => Above::Walled,
        "window" => Above::Window,
        _ => return None,
    };
    let bay = Bay { at, ground, above };
    fields.next().is_none().then_some(bay)
}

/// A piece of the wall at the back: a word, its measures, then the places
/// (metres from the middle, to the right of who looks at the back).
fn behind(text: &str) -> Option<Behind> {
    let mut words = text.split_whitespace();
    let kind = words.next()?;
    let rest: Vec<&str> = words.collect();
    let one = |at: usize| rest.get(at).and_then(|text| numbers(text)).map(|[one]| one);
    let span = |at: usize| {
        let [from, to] = numbers(rest.get(at)?)?;
        Some((from, to))
    };
    let places =
        |from: usize| -> Option<Vec<f32>> { (from..rest.len().max(from + 1)).map(one).collect() };
    let alone = |count: usize| (rest.len() == count).then_some(());
    let windows = |pane: Pane| {
        Some(Behind::Windows {
            y: span(0)?,
            width: one(1)?,
            pane,
            at: places(2)?,
        })
    };
    match kind {
        "door" => {
            alone(3)?;
            let (at, width, y) = (one(0)?, one(1)?, span(2)?);
            Some(Behind::Door { at, width, y })
        }
        "lunettes" => Some(Behind::Lunettes {
            sill: one(0)?,
            radius: one(1)?,
            at: places(2)?,
        }),
        "gable" => {
            alone(2)?;
            let (sill, radius) = (one(0)?, one(1)?);
            Some(Behind::Gable { sill, radius })
        }
        "windows" => windows(Pane::Glass),
        "grated" => windows(Pane::Grated),
        "walled" => windows(Pane::Walled),
        "band" => alone(1).and_then(|()| one(0)).map(Behind::Band),
        "pipe" => alone(1).and_then(|()| one(0)).map(Behind::Pipe),
        _ => None,
    }
}

/// `diameter:foot:capital:head:beam:cornice:top`: an order of columns.
fn storey(tags: &Tags, key: &str) -> Option<Storey> {
    let [diameter, foot, capital, head, beam, cornice, top] = listed(tags, key)?;
    Some(Storey {
        diameter,
        foot,
        capital,
        head,
        beam,
        cornice,
        top,
    })
}

/// `width:sill:springing`: a row of arches.
fn arches(tags: &Tags, key: &str) -> Option<Arches> {
    let [width, sill, springing] = listed(tags, key)?;
    Some(Arches {
        width,
        sill,
        springing,
    })
}

/// The front, its orders and what opens in it.
fn facade(tags: &Tags) -> Option<Facade> {
    let [bays, margin, wall, thick, back] = listed(tags, "playhouse:front")?;
    let [set, from, to] = listed(tags, "playhouse:attic")?;
    let mut doors = get(tags, "playhouse:doors")?.split(':');
    let (size, middle, light) = (doors.next()?, doors.next()?, doors.next()?);
    Some(Facade {
        bays: count(bays)?,
        margin,
        wall,
        thick,
        back,
        arches: arches(tags, "playhouse:arches")?,
        windows: arches(tags, "playhouse:windows")?,
        doors: Doors {
            size: by(size)?,
            middle: by(middle)?,
            light: by(light)?,
        },
        lower: storey(tags, "playhouse:lower")?,
        upper: storey(tags, "playhouse:upper")?,
        attic: (set, from, to),
    })
}

/// What was measured of a theatre, if the corrections tell one
/// (`playhouse:bodies` turns it on): an error if it cannot be read whole.
pub(crate) fn written(tags: &Tags, projection: &Projection) -> Option<Result<PlayhouseSpec, ()>> {
    get(tags, "playhouse:bodies")?;
    Some(read(tags, projection).ok_or(()))
}

fn read(tags: &Tags, projection: &Projection) -> Option<PlayhouseSpec> {
    let (lat, lon) = get(tags, "playhouse:position")?.split_once(';')?;
    let place = LatLon::new(lat.trim().parse().ok()?, lon.trim().parse().ok()?).ok()?;
    let [bearing] = listed(tags, "playhouse:direction")?;
    let (east, north) = sin_cos(bearing.to_radians());
    let [floor, steps, tread] = listed(tags, "playhouse:floor")?;
    let [lunettes, pitch, radius, crown, dial, middle, figures] = listed(tags, "playhouse:gable")?;
    let [width, impost, sill, upper_impost] = listed(tags, "playhouse:flanks")?;
    let colour = |key: &str, usual: Colour| get(tags, key).and_then(tags::colour).unwrap_or(usual);
    Some(PlayhouseSpec {
        foot: projection.to_plan(place),
        towards: Vec2::new(east, north),
        floor,
        steps: (count(steps)?, tread),
        bodies: pieces(tags, "playhouse:bodies", body)?,
        naves: pieces(tags, "playhouse:naves", nave)?,
        facade: facade(tags)?,
        gable: Gable {
            lunettes: count(lunettes)?,
            pitch,
            radius,
            crown,
            clock: (dial, middle),
            figures,
        },
        flanks: Flanks {
            width,
            impost,
            sill,
            upper_impost,
            left: pieces(tags, "playhouse:left", bay)?,
            right: pieces(tags, "playhouse:right", bay)?,
        },
        rear: match get(tags, "playhouse:rear") {
            Some(_) => pieces(tags, "playhouse:rear", behind)?,
            None => Vec::new(),
        },
        stone: colour("playhouse:stone", COLOURS.0),
        columns: colour("playhouse:columns", COLOURS.1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rimini_domain::playhouse::Playhouse;

    const WRITTEN: [(&str, &str); 16] = [
        ("playhouse:position", "44.0600;12.5650"),
        ("playhouse:direction", "90"),
        ("playhouse:floor", "0.6:4:0.35"),
        ("playhouse:bodies", "16x16; 30x19:#ad5f45; 40x16"),
        ("playhouse:naves", "6-16x9:19:21.4; 16-36x11:18.6:21.4"),
        ("playhouse:front", "3:0.6:1.5:0.7:6"),
        ("playhouse:arches", "3:0:4"),
        ("playhouse:windows", "3:8:11.4"),
        ("playhouse:doors", "1.4x2.8:2x3.2:0.9x3.8"),
        ("playhouse:lower", "0.7:0:5.4:5.8:6:6.6:6.9"),
        ("playhouse:upper", "0.6:8:13:13.8:14:14.6:14.9"),
        ("playhouse:attic", "0.5:15:16"),
        ("playhouse:gable", "1:3:0.8:18.2:1:20:1.2"),
        ("playhouse:flanks", "2.8:4:7.6:11.4"),
        (
            "playhouse:left",
            "4:open:window; 11:blank:blank; 20:door+small:walled",
        ),
        (
            "playhouse:right",
            "4:open:window; 11:window:window; 26:small:window",
        ),
    ];

    fn tagged(change: Option<(&str, &str)>) -> Tags {
        let mut tags: Tags = WRITTEN
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        if let Some((key, value)) = change {
            tags.insert(key.to_owned(), value.to_owned());
        }
        tags
    }

    fn projection() -> Projection {
        Projection::around(LatLon::new(44.06, 12.565).expect("a place"))
    }

    #[test]
    fn a_theatre_is_read_from_what_is_written() {
        let spec = written(&tagged(None), &projection())
            .expect("written")
            .expect("readable");
        // It looks east from the middle of the plan.
        assert!(spec.foot.length() < 1e-2);
        assert!((spec.towards - Vec2::X).length() < 1e-5);
        assert_eq!(spec.bodies.len(), 3);
        assert_eq!(spec.bodies[1].upper, Some(Colour([0xad, 0x5f, 0x45])));
        assert_eq!(spec.bodies[2].upper, None);
        assert_eq!(spec.naves[1].along, (16.0, 36.0));
        assert_eq!(spec.facade.doors.middle, (2.0, 3.2));
        assert_eq!(spec.flanks.left[2].ground, Ground::DoorAndSmall);
        assert_eq!(spec.flanks.left[2].above, Above::Walled);
        assert_eq!(spec.stone, COLOURS.0);
        let house = Playhouse::new(spec).expect("it holds together");
        // Its right flank, for who looks at the front, is to the north.
        assert!(house.at(8.0, 20.0).distance(Vec2::new(-20.0, 8.0)) < 1e-2);
    }

    #[test]
    fn the_wall_at_the_back_is_read_piece_by_piece() {
        let told = "door 0 2.95 .8:2.86; lunettes 11 1.45 -4.5 4.5; gable 16 1.2; \
                    grated 1.6:2.9 1 -5 5; walled 5:6 1 -5; windows 5:6 1 5; band 9; pipe -3";
        let spec = written(&tagged(Some(("playhouse:rear", told))), &projection())
            .expect("written")
            .expect("readable");
        assert_eq!(spec.rear.len(), 8);
        assert!(matches!(&spec.rear[1], Behind::Lunettes { at, .. } if at == &[-4.5, 4.5]));
        assert!(matches!(
            &spec.rear[3],
            Behind::Windows {
                pane: Pane::Grated,
                ..
            }
        ));
        assert!(Playhouse::new(spec).is_ok());
        for wrong in ["door 0 2.95", "gate 0 2 1:2", "windows 5:6 1", "band 9 10"] {
            let read = written(&tagged(Some(("playhouse:rear", wrong))), &projection());
            assert_eq!(read, Some(Err(())), "{wrong}");
        }
    }

    #[test]
    fn a_piece_nobody_can_read_leaves_the_building_as_the_map_draws_it() {
        for (key, value) in [
            ("playhouse:position", "44.06"),
            ("playhouse:bodies", "16x16; thirty"),
            ("playhouse:naves", "6-16:9"),
            ("playhouse:lower", "0.7:0:5.4"),
            ("playhouse:floor", "0.6:4.5:0.35"),
            ("playhouse:right", "4:ajar:window"),
            ("playhouse:right", "4:open:window:3"),
        ] {
            let read = written(&tagged(Some((key, value))), &projection());
            assert_eq!(read, Some(Err(())), "{key}={value}");
        }
        // Nobody wrote of a theatre: nothing to read, nothing to report.
        let mut silent = tagged(None);
        silent.remove("playhouse:bodies");
        assert_eq!(written(&silent, &projection()), None);
    }
}
