//! What is drawn into the pavings: the stripes, rings and suns somebody
//! measured on a picture from the air and wrote down, place by place.
//!
//! The file is JSON: a name for each place, and under it `fasce` (stripes:
//! `da` and `a` as `[latitude, longitude]`, `larga` in metres), `anelli`
//! (rings: `centro`, `raggio` to the middle of the band, `larga`, and `arco`,
//! two bearings it goes between clockwise, if it does not close) and `soli`
//! (suns: `centro`, the radius of the `disco`, how far the `punte` reach,
//! how many `raggi`, and the bearing in degrees one of them points, `verso`).
//! A stripe or a ring is of pale limestone unless it says `"pietra":
//! "avorio"` (a warmer white) or `"grigia"` (the grey stone of the kerbs: the edge of a pavement, the ring
//! around a fountain), `"scura"` (the dark guide the blind follow),
//! `"listello"` (a slip of the same stone as the slabs around it, between two
//! joints), `"cubetti"` (rows of grey and pale cubes) or `"vernice"` (white
//! road paint, `"vernice gialla"` that of the buses).
//!
//! How cubes are laid is written there too, part by part of a square, each
//! an outline (`contorno`, `[latitude, longitude]` corner by corner): `posa`
//! says which way the arcs face there (`verso`, the bearing in degrees their
//! crowns point), `malta` that their joints are filled with mortar.
//! `ventagli` are fans around a place: the `centro`, the `raggio` they reach,
//! how many `archi` go round, and the bearing the crown of one of them points.
//! `quadri` are floors of slabs whose courses go round a `centro` in squares
//! that have a corner in the direction `verso`, in `corsi` that are `larghi`
//! (47 cm) or `stretti` (37.5 cm); `cerchi` are cubes in rows round a
//! `centro`, out to a `raggio`.
//!
//! `crepe` are the cracks of an asphalt, corner after corner, filled with tar;
//! `"asfalto nuovo"` and `"asfalto vecchio"` are the stones of its patches.
//! `chiusini` are round lids (`centro`, `largo` the diameter in metres) and
//! `caditoie` the grates of the drains (`centro`, `lunga` along the bearing
//! `verso`, `larga` across it).
//!
//! What lies beside the carriageway of a street is under `strade`: see
//! [`crate::sections`].
//!
//! Whatever starts with `_` is a note for people. A piece whose numbers make
//! no sense, or that lies outside the map, is left out and counted.

use std::collections::BTreeMap;

use glam::Vec2;
use rimini_domain::bed::{Bed, Courses};
use rimini_domain::cover::Cover;
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::inlay::{Inlay, Stone};
use rimini_domain::math::sin_cos;
use rimini_domain::shape::Aabb;
use serde::Deserialize;

use crate::ImportError;
use crate::report::Report;
use crate::sections::{Section, Sections};

/// The stone of a band, as it is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
enum Written {
    #[default]
    #[serde(rename = "chiara")]
    Pale,
    #[serde(rename = "avorio")]
    Ivory,
    #[serde(rename = "grigia")]
    Grey,
    #[serde(rename = "scura")]
    Dark,
    #[serde(rename = "ghiaietto")]
    Cast,
    #[serde(rename = "listello")]
    Slip,
    #[serde(rename = "cubetti")]
    Cubes,
    #[serde(rename = "vernice")]
    Paint,
    #[serde(rename = "vernice gialla")]
    YellowPaint,
    #[serde(rename = "vernice rossa")]
    RedPaint,
    #[serde(rename = "bitume")]
    Tar,
    #[serde(rename = "asfalto nuovo")]
    FreshAsphalt,
    #[serde(rename = "asfalto vecchio")]
    WornAsphalt,
}

impl From<Written> for Stone {
    fn from(written: Written) -> Self {
        match written {
            Written::Pale => Self::Pale,
            Written::Ivory => Self::Ivory,
            Written::Grey => Self::Grey,
            Written::Cast => Self::Cast,
            Written::Dark => Self::Dark,
            Written::Slip => Self::Slip,
            Written::Cubes => Self::Cubes,
            Written::Paint => Self::Paint,
            Written::YellowPaint => Self::YellowPaint,
            Written::RedPaint => Self::RedPaint,
            Written::Tar => Self::Tar,
            Written::FreshAsphalt => Self::FreshAsphalt,
            Written::WornAsphalt => Self::WornAsphalt,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct Stripe {
    da: [f64; 2],
    a: [f64; 2],
    larga: f32,
    #[serde(default)]
    pietra: Written,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct Ring {
    centro: [f64; 2],
    raggio: f32,
    larga: f32,
    /// From which bearing to which, clockwise, if it does not close.
    #[serde(default)]
    arco: Option<[f32; 2]>,
    #[serde(default)]
    pietra: Written,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct Sun {
    centro: [f64; 2],
    disco: f32,
    punte: f32,
    raggi: u16,
    verso: f32,
}

/// A part of a square whose arcs face their own way.
#[derive(Debug, Clone, Deserialize)]
struct Facing {
    contorno: Vec<[f64; 2]>,
    verso: f32,
}

/// Fans around a place.
#[derive(Debug, Clone, Copy, Deserialize)]
struct Fans {
    centro: [f64; 2],
    raggio: f32,
    archi: u16,
    verso: f32,
}

/// How wide the courses of some slabs are, as it is written.
#[derive(Debug, Clone, Copy, Deserialize)]
enum Wide {
    #[serde(rename = "larghi")]
    Wide,
    #[serde(rename = "stretti")]
    Narrow,
}

/// A floor of slabs whose courses go round a place in squares.
#[derive(Debug, Clone, Deserialize)]
struct Squares {
    contorno: Vec<[f64; 2]>,
    centro: [f64; 2],
    verso: f32,
    corsi: Wide,
}

/// Rows of cubes round a place.
#[derive(Debug, Clone, Copy, Deserialize)]
struct Rounds {
    centro: [f64; 2],
    raggio: f32,
}

/// A part of a square with mortar in its joints.
#[derive(Debug, Clone, Deserialize)]
struct Mortar {
    contorno: Vec<[f64; 2]>,
}

/// A round lid in the ground.
#[derive(Debug, Clone, Copy, Deserialize)]
struct Lid {
    centro: [f64; 2],
    largo: f32,
}

/// The grate of a drain: `lunga` along the bearing `verso`, `larga` across.
#[derive(Debug, Clone, Copy, Deserialize)]
struct Grate {
    centro: [f64; 2],
    lunga: f32,
    larga: f32,
    verso: f32,
}

/// A crack in the asphalt: where it goes, corner after corner, and how wide
/// it gapes, in metres.
#[derive(Debug, Clone, Deserialize)]
struct Crack {
    punti: Vec<[f64; 2]>,
    larga: f32,
}

/// The design of one place.
#[derive(Debug, Clone, Default, Deserialize)]
struct Drawing {
    #[serde(default)]
    fasce: Vec<Stripe>,
    #[serde(default)]
    crepe: Vec<Crack>,
    #[serde(default)]
    anelli: Vec<Ring>,
    #[serde(default)]
    soli: Vec<Sun>,
    #[serde(default)]
    posa: Vec<Facing>,
    #[serde(default)]
    ventagli: Vec<Fans>,
    #[serde(default)]
    quadri: Vec<Squares>,
    #[serde(default)]
    cerchi: Vec<Rounds>,
    #[serde(default)]
    malta: Vec<Mortar>,
    #[serde(default)]
    strade: Vec<Section>,
    #[serde(default)]
    chiusini: Vec<Lid>,
    #[serde(default)]
    caditoie: Vec<Grate>,
}

/// The designs of the pavings, as they are written.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pavings(Vec<Drawing>);

/// Reads the designs. Keys starting with `_` are notes for people.
pub(crate) fn parse_pavings(bytes: &[u8]) -> Result<Pavings, ImportError> {
    let all: BTreeMap<String, serde_json::Value> =
        serde_json::from_slice(bytes).map_err(|source| ImportError::Pavings(source.to_string()))?;
    all.into_iter()
        .filter(|(place, _)| !place.starts_with('_'))
        .map(|(place, drawing)| {
            serde_json::from_value(drawing)
                .map_err(|source| ImportError::Pavings(format!("{place}: {source}")))
        })
        .collect::<Result<_, _>>()
        .map(Pavings)
}

impl Pavings {
    /// What somebody measured beside the streets, with what was left out
    /// told to the report.
    pub(crate) fn sections(&self, report: &mut Report) -> Sections {
        let written = self.0.iter().flat_map(|drawing| &drawing.strade);
        let (sections, left_out) = Sections::of(written);
        report.sections = (sections.len(), left_out);
        sections
    }

    /// What is drawn into the pavings and how their cubes are laid, with
    /// what was left out told to the report.
    pub(crate) fn laid(
        &self,
        projection: &Projection,
        window: Aabb,
        report: &mut Report,
    ) -> (Vec<Inlay>, Vec<Bed>) {
        let (inlays, not_laid) = self.inlays(projection, window);
        let (beds, not_bedded) = self.beds(projection, window);
        report.inlays = (inlays.len(), not_laid);
        report.beds = (beds.len(), not_bedded);
        (inlays, beds)
    }

    /// The designs on the plan: the pieces that make sense and lie inside
    /// the window, and how many were left out.
    fn inlays(&self, projection: &Projection, window: Aabb) -> (Vec<Inlay>, usize) {
        let plan = |[latitude, longitude]: [f64; 2]| {
            LatLon::new(latitude, longitude)
                .ok()
                .map(|place| projection.to_plan(place))
        };
        let mut pieces: Vec<Option<Inlay>> = Vec::new();
        for drawing in &self.0 {
            pieces.extend(drawing.fasce.iter().map(|stripe| {
                let laid = Inlay::stripe(plan(stripe.da)?, plan(stripe.a)?, stripe.larga).ok()?;
                Some(laid.in_stone(stripe.pietra.into()))
            }));
            for crack in &drawing.crepe {
                pieces.extend(crack.punti.windows(2).map(|ends| {
                    let laid = Inlay::stripe(plan(ends[0])?, plan(ends[1])?, crack.larga).ok()?;
                    Some(laid.in_stone(Stone::Tar))
                }));
            }
            pieces.extend(drawing.anelli.iter().map(|ring| {
                let whole = Inlay::ring(plan(ring.centro)?, ring.raggio, ring.larga).ok()?;
                let laid = match ring.arco {
                    Some([from, to]) => whole.from_to(from, to).ok()?,
                    None => whole,
                };
                Some(laid.in_stone(ring.pietra.into()))
            }));
            pieces.extend(drawing.soli.iter().map(|sun| {
                // A bearing: degrees from north, turning towards east.
                let (east, north) = sin_cos(sun.verso.to_radians());
                let towards = Vec2::new(east, north);
                Inlay::sun(plan(sun.centro)?, sun.disco, sun.punte, sun.raggi, towards).ok()
            }));
        }
        let written = pieces.len();
        let kept: Vec<Inlay> = pieces
            .into_iter()
            .flatten()
            .filter(|inlay| window.contains(inlay.middle()))
            .collect();
        let left_out = written - kept.len();
        (kept, left_out)
    }

    /// The lids and the grates that make sense and lie inside the window,
    /// with how many were left out told to the report.
    pub(crate) fn covers(
        &self,
        projection: &Projection,
        window: Aabb,
        report: &mut Report,
    ) -> Vec<Cover> {
        let plan = |[latitude, longitude]: [f64; 2]| {
            let place = LatLon::new(latitude, longitude).ok()?;
            Some(projection.to_plan(place))
        };
        let lid = |lid: &Lid| Cover::round(plan(lid.centro)?, lid.largo).ok();
        let grate = |grate: &Grate| {
            let (east, north) = sin_cos(grate.verso.to_radians());
            let size = (grate.lunga, grate.larga);
            Cover::grate(plan(grate.centro)?, Vec2::new(east, north), size).ok()
        };
        let pieces: Vec<Option<Cover>> = self
            .0
            .iter()
            .flat_map(|drawing| {
                let lids = drawing.chiusini.iter().map(lid);
                lids.chain(drawing.caditoie.iter().map(grate))
            })
            .collect();
        let written = pieces.len();
        let kept: Vec<Cover> = pieces
            .into_iter()
            .flatten()
            .filter(|cover| window.contains(cover.centre()))
            .collect();
        report.covers = (kept.len(), written - kept.len());
        kept
    }

    /// The parts of the squares laid their own way: those that make sense
    /// and touch the window, and how many were left out.
    fn beds(&self, projection: &Projection, window: Aabb) -> (Vec<Bed>, usize) {
        let plan = |corners: &[[f64; 2]]| -> Option<Vec<Vec2>> {
            corners
                .iter()
                .map(|[latitude, longitude]| {
                    let place = LatLon::new(*latitude, *longitude).ok()?;
                    Some(projection.to_plan(place))
                })
                .collect()
        };
        // A bearing: degrees from north, turning towards east.
        let bearing = |degrees: f32| {
            let (east, north) = sin_cos(degrees.to_radians());
            Vec2::new(east, north)
        };
        let facing = |part: &Facing| Bed::turned(plan(&part.contorno)?, bearing(part.verso)).ok();
        let fans = |part: &Fans| {
            let centre = plan(&[part.centro])?.first().copied()?;
            Bed::fans(centre, part.raggio, part.archi, bearing(part.verso)).ok()
        };
        let squares = |part: &Squares| {
            let centre = plan(&[part.centro])?.first().copied()?;
            let courses = match part.corsi {
                Wide::Wide => Courses::Wide,
                Wide::Narrow => Courses::Narrow,
            };
            Bed::squares(plan(&part.contorno)?, centre, bearing(part.verso), courses).ok()
        };
        let rounds = |part: &Rounds| {
            let centre = plan(&[part.centro])?.first().copied()?;
            Bed::rounds(centre, part.raggio).ok()
        };
        let mortar = |part: &Mortar| Bed::pointed(plan(&part.contorno)?).ok();
        let parts: Vec<Option<Bed>> = self
            .0
            .iter()
            .flat_map(|drawing| {
                // Fans around a fountain are inside a part laid one way: the
                // smaller and more precise comes first.
                let round = drawing.ventagli.iter().map(fans);
                let turned = drawing.posa.iter().map(facing);
                let mended = drawing.malta.iter().map(mortar);
                let slabs = drawing.quadri.iter().map(squares);
                let circles = drawing.cerchi.iter().map(rounds);
                let ways = round.chain(turned).chain(slabs).chain(circles);
                ways.chain(mended)
            })
            .collect();
        let written = parts.len();
        let kept: Vec<Bed> = parts
            .into_iter()
            .flatten()
            .filter(|bed| window.overlaps(&bed.outline().bounds()))
            .collect();
        let left_out = written - kept.len();
        (kept, left_out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rimini() -> (Projection, Aabb) {
        let window = Aabb::around([Vec2::splat(-500.0), Vec2::splat(500.0)]).expect("a box");
        (Projection::around(LatLon::RIMINI), window)
    }

    #[test]
    fn a_design_is_read_place_by_place_and_put_on_the_plan() {
        let (projection, window) = rimini();
        let here = LatLon::RIMINI;
        let (lat, lon) = (here.lat(), here.lon());
        // A hundred metres north of the middle: 0.0009 degrees, near enough.
        let text = format!(
            r#"{{"_cosa_e": "prova",
                "piazza": {{"_fonte": "a mano",
                    "fasce": [{{"da": [{lat}, {lon}], "a": [{}, {lon}], "larga": 0.4}}],
                    "anelli": [{{"centro": [{lat}, {lon}], "raggio": 9, "larga": 0.4}}],
                    "soli": [{{"centro": [{lat}, {lon}], "disco": 2.6, "punte": 8.2, "raggi": 16, "verso": 90}}]}}}}"#,
            lat + 0.0009
        );
        let pavings = parse_pavings(text.as_bytes()).expect("valid");
        let (inlays, left_out) = pavings.inlays(&projection, window);
        assert_eq!((inlays.len(), left_out), (3, 0));
        let Inlay::Stripe {
            from,
            to,
            width,
            stone,
        } = inlays[0]
        else {
            panic!("the stripe comes first");
        };
        assert_eq!(stone, Stone::Pale);
        assert!(from.length() < 0.01, "{from}");
        assert!(to.x.abs() < 0.01 && (to.y - 100.0).abs() < 0.5, "{to}");
        assert!((width - 0.4).abs() < 1e-6);
        assert!(matches!(inlays[1], Inlay::Ring { radius, .. } if (radius - 9.0).abs() < 1e-6));
        // Bearing 90: the ray points east.
        let Inlay::Sun { towards, rays, .. } = inlays[2] else {
            panic!("the sun comes last");
        };
        assert!(towards.distance(Vec2::X) < 1e-5, "{towards}");
        assert_eq!(rays, 16);
    }

    #[test]
    fn a_band_says_which_stone_it_is_of() {
        let (projection, window) = rimini();
        let here = LatLon::RIMINI;
        let (lat, lon) = (here.lat(), here.lon());
        let text = format!(
            r#"{{"piazza": {{
                "fasce": [{{"da": [{lat}, {lon}], "a": [{}, {lon}], "larga": 0.3, "pietra": "grigia"}},
                          {{"da": [{lat}, {lon}], "a": [{}, {lon}], "larga": 0.4, "pietra": "chiara"}}],
                "anelli": [{{"centro": [{lat}, {lon}], "raggio": 4.4, "larga": 0.35, "arco": [312, 139], "pietra": "grigia"}}]}}}}"#,
            lat + 0.0002,
            lat + 0.0002
        );
        let pavings = parse_pavings(text.as_bytes()).expect("valid");
        let (inlays, left_out) = pavings.inlays(&projection, window);
        assert_eq!(left_out, 0);
        let stones: Vec<Stone> = inlays.iter().map(Inlay::stone).collect();
        assert_eq!(stones, [Stone::Grey, Stone::Pale, Stone::Grey]);
        // A stone nobody knows is a mistake in the file, not a pale band.
        assert!(
            parse_pavings(br#"{"p": {"anelli": [{"centro": [44, 12], "raggio": 4, "larga": 0.3, "pietra": "verde"}]}}"#)
                .is_err()
        );
    }

    #[test]
    fn a_piece_that_makes_no_sense_or_lies_elsewhere_is_left_out_and_counted() {
        let (projection, window) = rimini();
        let here = LatLon::RIMINI;
        let (lat, lon) = (here.lat(), here.lon());
        let text = format!(
            r#"{{"piazza": {{
                "fasce": [{{"da": [{lat}, {lon}], "a": [{lat}, {lon}], "larga": 0.4}},
                          {{"da": [99, {lon}], "a": [{lat}, {lon}], "larga": 0.4}}],
                "anelli": [{{"centro": [{}, {lon}], "raggio": 9, "larga": 0.4}},
                           {{"centro": [{lat}, {lon}], "raggio": 9, "larga": 0.4}}]}}}}"#,
            lat + 1.0
        );
        let pavings = parse_pavings(text.as_bytes()).expect("valid");
        let (inlays, left_out) = pavings.inlays(&projection, window);
        // No length; no such latitude; a hundred kilometres away.
        assert_eq!((inlays.len(), left_out), (1, 3));
    }

    #[test]
    fn slabs_and_cubes_go_round_a_place_as_it_is_written() {
        let (projection, window) = rimini();
        let (lat, lon) = (LatLon::RIMINI.lat(), LatLon::RIMINI.lon());
        let (north, east) = (lat + 0.0003, lon + 0.0004);
        let text = format!(
            r#"{{"piazza": {{
                "fasce": [{{"da": [{lat}, {lon}], "a": [{north}, {lon}], "larga": 0.18, "pietra": "listello"}},
                          {{"da": [{lat}, {lon}], "a": [{lat}, {east}], "larga": 0.41, "pietra": "cubetti"}}],
                "quadri": [{{"contorno": [[{lat}, {lon}], [{lat}, {east}], [{north}, {east}], [{north}, {lon}]],
                             "centro": [{lat}, {lon}], "verso": 180, "corsi": "larghi"}},
                           {{"contorno": [[{lat}, {lon}]], "centro": [{lat}, {lon}], "verso": 0, "corsi": "stretti"}}],
                "cerchi": [{{"centro": [{lat}, {lon}], "raggio": 8.8}}]}}}}"#
        );
        let pavings = parse_pavings(text.as_bytes()).expect("valid");
        let (inlays, _) = pavings.inlays(&projection, window);
        let stones: Vec<Stone> = inlays.iter().map(Inlay::stone).collect();
        assert_eq!(stones, [Stone::Slip, Stone::Cubes]);
        // The second floor of slabs has a single corner.
        let (beds, left_out) = pavings.beds(&projection, window);
        assert_eq!(left_out, 1);
        assert!(matches!(
            beds[..],
            [
                Bed::Squares { towards, courses: Courses::Wide, .. },
                Bed::Rounds { reach, .. },
            ] if towards.distance(Vec2::NEG_Y) < 1e-5 && (reach - 8.8).abs() < 1e-6
        ));
        // Courses nobody lays are a mistake in the file.
        let wrong = text.replace("larghi", "storti");
        assert!(parse_pavings(wrong.as_bytes()).is_err());
    }

    #[test]
    fn a_square_is_laid_part_by_part_as_it_is_written() {
        let (projection, window) = rimini();
        let here = LatLon::RIMINI;
        let (lat, lon) = (here.lat(), here.lon());
        let yard = |south: f64| {
            format!(
                "[[{south}, {lon}], [{south}, {}], [{}, {}], [{}, {lon}]]",
                lon + 0.0002,
                south + 0.0001,
                lon + 0.0002,
                south + 0.0001,
            )
        };
        let text = format!(
            r#"{{"piazza": {{
                "ventagli": [{{"centro": [{lat}, {lon}], "raggio": 4.2, "archi": 15, "verso": 180}},
                             {{"centro": [{lat}, {lon}], "raggio": 4.2, "archi": 1, "verso": 180}}],
                "posa": [{{"_cosa": "verso est", "contorno": {}, "verso": 90}},
                         {{"contorno": {}, "verso": 0}}],
                "malta": [{{"contorno": {}}}, {{"contorno": [[{lat}, {lon}]]}}]}}}}"#,
            yard(lat),
            yard(lat + 1.0),
            yard(lat),
        );
        let pavings = parse_pavings(text.as_bytes()).expect("valid");
        // One in fans, one facing east, one with mortar; one is a hundred km
        // away, one is a point, and one fan does not go round anything.
        let (beds, left_out) = pavings.beds(&projection, window);
        assert_eq!((beds.len(), left_out), (3, 3));
        // The fans count before what they are laid in the middle of.
        assert!(
            matches!(beds[0], Bed::Fans { count: 15, towards, .. } if towards.distance(Vec2::NEG_Y) < 1e-5)
        );
        let Bed::Turned { towards, outline } = &beds[1] else {
            panic!("then the way it faces");
        };
        assert!(towards.distance(Vec2::X) < 1e-5, "{towards}");
        assert!((outline.area() - 16.0 * 11.1).abs() < 3.0);
        assert!(matches!(beds[2], Bed::Pointed { .. }));
        // They are not something drawn into the paving.
        assert_eq!(pavings.inlays(&projection, window), (Vec::new(), 0));
        // Arcs that do not say where they face are a mistake in the file.
        let mute = format!(r#"{{"p": {{"posa": [{{"contorno": {}}}]}}}}"#, yard(lat));
        assert!(parse_pavings(mute.as_bytes()).is_err());
    }

    #[test]
    fn lids_and_grates_are_put_where_they_were_found() {
        let (projection, window) = rimini();
        let here = LatLon::RIMINI;
        let (lat, lon) = (here.lat(), here.lon());
        let text = format!(
            r#"{{"piazza": {{
                "chiusini": [{{"centro": [{lat}, {lon}], "largo": 0.6}},
                             {{"centro": [{lat}, {lon}], "largo": 6}}],
                "caditoie": [{{"centro": [{lat}, {lon}], "lunga": 0.5, "larga": 0.4, "verso": 90}},
                             {{"centro": [{}, {lon}], "lunga": 0.5, "larga": 0.4, "verso": 90}}]}}}}"#,
            lat + 1.0
        );
        let mut report = Report::default();
        let covers =
            parse_pavings(text.as_bytes())
                .expect("valid")
                .covers(&projection, window, &mut report);
        // One is as large as a room, one a hundred kilometres away.
        assert_eq!(report.covers, (2, 2));
        assert!(matches!(covers[0], Cover::Round { diameter, .. } if diameter == 0.6));
        assert!(matches!(covers[1], Cover::Grate { along, .. } if along.distance(Vec2::X) < 1e-5));
    }

    #[test]
    fn a_crack_is_tar_from_corner_to_corner_and_a_patch_is_asphalt() {
        let (projection, window) = rimini();
        let (lat, lon) = (LatLon::RIMINI.lat(), LatLon::RIMINI.lon());
        let (north, east) = (lat + 0.00002, lon + 0.00003);
        let text = format!(
            r#"{{"viale": {{
                "crepe": [{{"punti": [[{lat}, {lon}], [{north}, {lon}], [{north}, {east}]], "larga": 0.03}}],
                "fasce": [{{"da": [{lat}, {lon}], "a": [{north}, {east}], "larga": 0.8, "pietra": "asfalto nuovo"}},
                          {{"da": [{lat}, {lon}], "a": [{north}, {east}], "larga": 2, "pietra": "asfalto vecchio"}}]}}}}"#
        );
        let pavings = parse_pavings(text.as_bytes()).expect("valid");
        let (pieces, left_out) = pavings.inlays(&projection, window);
        assert_eq!(left_out, 0);
        let stones: Vec<Stone> = pieces.iter().map(Inlay::stone).collect();
        let expected = [
            Stone::FreshAsphalt,
            Stone::WornAsphalt,
            Stone::Tar,
            Stone::Tar,
        ];
        assert_eq!(stones, expected);
    }

    #[test]
    fn a_file_that_is_not_a_list_of_designs_is_refused() {
        assert!(parse_pavings(b"[]").is_err());
        assert!(parse_pavings(br#"{"piazza": {"fasce": [{"da": 1}]}}"#).is_err());
        assert!(parse_pavings(br#"{"_nota": "vuoto"}"#).is_ok_and(|pavings| pavings.0.is_empty()));
    }
}
