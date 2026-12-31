//! The town photographed from the air: what colour its roofs are.
//!
//! `scripts/istantanea_regione.py` keeps an orthophoto of the Region (see
//! `docs/DATI.md`): a JPEG and, beside it, the frame that says where on the
//! Earth its corners lie. The picture runs along meridians and parallels,
//! first point at the north-west corner, like the grid of the heights.
//!
//! Nothing of the picture is shown in the game. It is looked at, roof by
//! roof, to learn two things the map does not say: the colour of the roof,
//! and whether it is fired clay or something else (see [`roof`] and
//! `docs/adr/0007`).

use glam::Vec2;
use jpeg_decoder::{Decoder, PixelFormat};
use rimini_domain::city::Colour;
use rimini_domain::geo::LatLon;
use rimini_domain::shape::Polygon;
use serde::Deserialize;

use crate::ImportError;

/// A picture larger than this is not the one the script keeps.
const MOST_POINTS: usize = 64_000_000;
/// The darkest points of the picture, this many in a thousand, are taken for
/// black: what light they still show is the haze between the aeroplane and
/// the town, and it is taken off every point.
const HAZE: usize = 5;
/// The lightest points, this many in a thousand, are taken for white.
const GLARE: usize = 1;

/// Where the corners of the picture lie.
#[derive(Debug, Deserialize)]
struct Frame {
    #[serde(rename = "ovest")]
    west: f64,
    #[serde(rename = "nord")]
    north: f64,
    #[serde(rename = "est")]
    east: f64,
    #[serde(rename = "sud")]
    south: f64,
}

/// The town from above, point by point, with the haze taken off.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Photo {
    west: f64,
    north: f64,
    /// Points per degree, going east and going south.
    per_degree: (f64, f64),
    columns: usize,
    rows: usize,
    points: Vec<[u8; 3]>,
}

impl Photo {
    /// Reads the picture (a colour JPEG) and its frame (JSON).
    pub(crate) fn parse(picture: &[u8], frame: &[u8]) -> Result<Self, ImportError> {
        let wrong = |what: &str| ImportError::Photo(what.to_owned());
        let frame: Frame =
            serde_json::from_slice(frame).map_err(|problem| wrong(&problem.to_string()))?;
        let mut decoder = Decoder::new(picture);
        let bytes = decoder
            .decode()
            .map_err(|problem| wrong(&problem.to_string()))?;
        let info = decoder
            .info()
            .ok_or_else(|| wrong("the picture does not say its size"))?;
        if info.pixel_format != PixelFormat::RGB24 {
            return Err(wrong("a picture in colour is expected"));
        }
        let points = bytes
            .as_chunks::<3>()
            .0
            .iter()
            .map(|point| [point[0], point[1], point[2]])
            .collect();
        Self::framed(
            &frame,
            usize::from(info.width),
            usize::from(info.height),
            points,
        )
    }

    /// A picture of so many columns and rows between the corners of a frame.
    fn framed(
        frame: &Frame,
        columns: usize,
        rows: usize,
        mut points: Vec<[u8; 3]>,
    ) -> Result<Self, ImportError> {
        let wrong = |what: &str| ImportError::Photo(what.to_owned());
        let count = columns
            .checked_mul(rows)
            .filter(|count| (1..=MOST_POINTS).contains(count))
            .ok_or_else(|| wrong("a picture of no points, or of too many"))?;
        if points.len() != count {
            return Err(wrong("as many points as columns by rows are expected"));
        }
        let corners = [frame.west, frame.north, frame.east, frame.south];
        if corners.iter().any(|value| !value.is_finite())
            || frame.east <= frame.west
            || frame.north <= frame.south
        {
            return Err(wrong("the corners of the picture are not an area"));
        }
        without_haze(&mut points);
        Ok(Self {
            west: frame.west,
            north: frame.north,
            per_degree: (
                columns as f64 / (frame.east - frame.west),
                rows as f64 / (frame.north - frame.south),
            ),
            columns,
            rows,
            points,
        })
    }

    /// The colour seen at a place: nothing outside the picture.
    pub(crate) fn at(&self, place: LatLon) -> Option<[u8; 3]> {
        let across = ((place.lon() - self.west) * self.per_degree.0).floor();
        let down = ((self.north - place.lat()) * self.per_degree.1).floor();
        if !(across >= 0.0 && down >= 0.0) {
            return None;
        }
        let (across, down) = (across as usize, down as usize);
        if across >= self.columns || down >= self.rows {
            return None;
        }
        self.points.get(down * self.columns + across).copied()
    }
}

#[cfg(test)]
impl Photo {
    /// A picture made by hand, for the tests: its sides (west, north, east,
    /// south) and its points, row after row.
    pub(crate) fn painted(sides: [f64; 4], columns: usize, points: Vec<[u8; 3]>) -> Self {
        let [west, north, east, south] = sides;
        let frame = Frame {
            west,
            north,
            east,
            south,
        };
        Self::framed(&frame, columns, points.len() / columns, points).expect("a picture")
    }
}

/// Takes the haze off a picture: channel by channel, what the darkest points
/// show becomes black and what the lightest show becomes white. Whole
/// numbers only: the same picture gives the same colours on every machine.
fn without_haze(points: &mut [[u8; 3]]) {
    for channel in 0..3 {
        let mut counts = [0_usize; 256];
        for point in points.iter() {
            counts[usize::from(point[channel])] += 1;
        }
        let black = level(&counts, points.len() * HAZE / 1000, 0..256);
        let white = level(&counts, points.len() * GLARE / 1000, (0..256).rev());
        if white <= black {
            // One flat colour: there is nothing to stretch.
            continue;
        }
        let mut cleared = [0_u8; 256];
        for (value, clear) in cleared.iter_mut().enumerate() {
            let stretched = value.saturating_sub(black) * 255 / (white - black);
            *clear = u8::try_from(stretched).unwrap_or(u8::MAX);
        }
        for point in points.iter_mut() {
            point[channel] = cleared[usize::from(point[channel])];
        }
    }
}

/// The first of some levels of light by which more than `enough` points
/// have been counted.
fn level(counts: &[usize; 256], enough: usize, levels: impl Iterator<Item = usize>) -> usize {
    let mut passed = 0;
    for level in levels {
        passed += counts[level];
        if passed > enough {
            return level;
        }
    }
    0
}

/// What covers a roof, as far as its colour from above tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Covering {
    /// Fired clay: the reds and browns of tiles.
    Tiles,
    /// Grey, white or black: a terrace, a membrane, sheet metal.
    Other,
}

/// A roof as it is seen from above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Seen {
    /// Its colour.
    pub colour: Colour,
    /// What it is covered with.
    pub covering: Covering,
}

/// A large roof is looked at in about this many places, a small one every metre.
const MOST_LOOKS: f32 = 1500.0;
/// How far inside the outline a place must be to count, in metres, and how
/// many such places are enough to go by: the walls lean in a photo, and the
/// street shows along the edge. Each next pair is for roofs too small for
/// the one before; a shed is believed on four places anywhere inside it.
const LOOKS: [(f32, usize); 3] = [(1.5, 10), (0.6, 10), (0.0, 4)];
/// Darker than this (of 255) is a shadow: it has no colour to tell.
const SHADOW: i32 = 32;
/// Greener than blue by this much, and as green as red: leaves over the roof.
const LEAFY: i32 = 8;
/// Fired clay is redder than blue by at least one part in this many.
const CLAY: i32 = 10;

/// What a point of the picture shows of a roof: nothing in a shadow or
/// under a tree.
fn covering(point: [u8; 3]) -> Option<Covering> {
    let [red, green, blue] = point.map(i32::from);
    let light = (299 * red + 587 * green + 114 * blue) / 1000;
    if light < SHADOW || (green >= red && green > blue + LEAFY) {
        return None;
    }
    Some(if (red - blue) * CLAY >= red {
        Covering::Tiles
    } else {
        Covering::Other
    })
}

/// Dimmer than this (of 255) and bluer than red by [`BLUISH`], a point of a
/// roof is in the shade: the pitch of a tiled roof turned away from the sun
/// shows the blue of the sky, not the grey of a terrace. Measured on the
/// picture of Rimini: what is not clay has two humps, one dim and bluish
/// (the shade) and one bright and grey (terraces, sheet metal), with the
/// valley between them here.
const SHADE: i32 = 96;
/// See [`SHADE`].
const BLUISH: i32 = 4;

/// Whether a point that is not clay says nothing of what covers a roof:
/// it is in the shade of a pitch, a chimney, a taller neighbour.
fn in_the_shade(point: [u8; 3]) -> bool {
    let [red, green, blue] = point.map(i32::from);
    let light = (299 * red + 587 * green + 114 * blue) / 1000;
    light < SHADE && blue >= red + BLUISH
}

/// Lighter than this (of 255) is glare, or an awning: it has no colour to tell.
const GLARE_ON_THE_GROUND: i32 = 238;
/// The fewest places of open ground a colour is believed on.
const FEWEST_ON_THE_GROUND: usize = 30;

/// The colour of the open ground inside an outline, as the picture shows
/// it where the sun reaches: shadows, leaves and awnings left out, then the
/// lighter half of what is left (a square is half in the shade of its
/// houses), and of that the middle colour. `open` says whether a place is
/// open ground at all (not a hole of the outline, not under a roof).
/// Nothing if too little of the ground can be seen.
pub(crate) fn ground(
    outline: &Polygon,
    open: &dyn Fn(Vec2) -> bool,
    colour_at: &dyn Fn(Vec2) -> Option<[u8; 3]>,
) -> Option<Colour> {
    let bounds = outline.bounds();
    let step = (outline.area() / MOST_LOOKS).sqrt().max(1.0);
    let first = (bounds.min / step).floor();
    let count = ((bounds.max - bounds.min) / step).ceil();
    let (across, up) = (count.x as usize + 1, count.y as usize + 1);
    let light = |[red, green, blue]: [u8; 3]| {
        (299 * i32::from(red) + 587 * i32::from(green) + 114 * i32::from(blue)) / 1000
    };
    let mut seen: Vec<[u8; 3]> = (0..across * up)
        .map(|cell| {
            (first + Vec2::new((cell % across) as f32, (cell / across) as f32) + 0.5) * step
        })
        .filter(|at| outline.contains(*at) && outline.distance_to_edge(*at) >= 1.5 && open(*at))
        .filter_map(colour_at)
        .filter(|colour| covering(*colour).is_some() && light(*colour) < GLARE_ON_THE_GROUND)
        .collect();
    if seen.len() < FEWEST_ON_THE_GROUND {
        return None;
    }
    seen.sort_unstable_by_key(|colour| light(*colour));
    Some(middle(&seen[seen.len() / 2..]))
}

/// The middle value of each channel.
fn middle(points: &[[u8; 3]]) -> Colour {
    let mut colour = [0; 3];
    for (channel, value) in colour.iter_mut().enumerate() {
        let mut values: Vec<u8> = points.iter().map(|point| point[channel]).collect();
        values.sort_unstable();
        *value = values.get(values.len() / 2).copied().unwrap_or(0);
    }
    Colour(colour)
}

/// The roof of a footprint as the picture shows it: what most of it is
/// covered with, and the colour of that. `colour_at` gives the colour seen
/// at a place of the plan. Nothing where the picture does not reach, or
/// where too little of the roof shows.
pub(crate) fn roof(
    outline: &Polygon,
    yards: &[Polygon],
    colour_at: &dyn Fn(Vec2) -> Option<[u8; 3]>,
) -> Option<Seen> {
    let bounds = outline.bounds();
    let step = (outline.area() / MOST_LOOKS).sqrt().max(1.0);
    let first = (bounds.min / step).floor();
    let count = ((bounds.max - bounds.min) / step).ceil();
    let (across, up) = (count.x as usize + 1, count.y as usize + 1);
    for (inset, fewest) in LOOKS {
        let (mut tiles, mut other) = (Vec::new(), Vec::new());
        for cell in 0..across * up {
            let at =
                (first + Vec2::new((cell % across) as f32, (cell / across) as f32) + 0.5) * step;
            let well_inside = outline.contains(at)
                && outline.distance_to_edge(at) >= inset
                && yards
                    .iter()
                    .all(|yard| !yard.contains(at) && yard.distance_to_edge(at) >= inset);
            if !well_inside {
                continue;
            }
            let Some(colour) = colour_at(at) else {
                continue;
            };
            match covering(colour) {
                Some(Covering::Tiles) => tiles.push(colour),
                // The shade has no say: a house with its roof half in the
                // shade is not a terrace for that.
                Some(Covering::Other) if in_the_shade(colour) => {}
                Some(Covering::Other) => other.push(colour),
                None => {}
            }
        }
        if tiles.len() + other.len() >= fewest {
            // The colour is that of the covering alone: mixed with the rest
            // it would be a mud no roof has.
            return Some(if tiles.len() >= other.len() {
                Seen {
                    colour: middle(&tiles),
                    covering: Covering::Tiles,
                }
            } else {
                Seen {
                    colour: middle(&other),
                    covering: Covering::Other,
                }
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Frame = Frame {
        west: 12.0,
        north: 44.2,
        east: 12.3,
        south: 44.0,
    };
    const CLAY_RED: [u8; 3] = [170, 120, 95];
    const GREY: [u8; 3] = [150, 150, 148];
    const LEAVES: [u8; 3] = [60, 110, 50];
    const DARK: [u8; 3] = [20, 18, 24];

    fn place(lat: f64, lon: f64) -> LatLon {
        LatLon::new(lat, lon).expect("a place on Earth")
    }

    fn square(side: f32) -> Polygon {
        Polygon::rectangle(Vec2::ZERO, Vec2::X, side * 0.5, side * 0.5).expect("a square")
    }

    #[test]
    fn a_place_is_looked_up_from_the_north_west_corner() {
        // Three columns by two rows; black and white at the ends keep the
        // colours as they are.
        let points = vec![[0; 3], [10; 3], [20; 3], [30; 3], [40; 3], [255; 3]];
        let photo = Photo::framed(&FRAME, 3, 2, points).expect("a picture");
        assert_eq!(photo.at(place(44.15, 12.05)), Some([0; 3]));
        assert_eq!(photo.at(place(44.15, 12.25)), Some([20; 3]));
        assert_eq!(photo.at(place(44.05, 12.15)), Some([40; 3]));
        // Outside, on every side.
        for (lat, lon) in [(44.25, 12.1), (43.95, 12.1), (44.1, 11.95), (44.1, 12.35)] {
            assert_eq!(photo.at(place(lat, lon)), None);
        }
    }

    #[test]
    fn the_haze_is_taken_off_channel_by_channel() {
        // A bluish veil over everything: the darkest point is not black.
        let mut points = vec![[40, 38, 52]; 500];
        points.extend(vec![[140, 139, 146]; 400]);
        points.extend(vec![[240, 240, 240]; 100]);
        without_haze(&mut points);
        assert_eq!(points[0], [0, 0, 0]);
        assert_eq!(points[999], [255, 255, 255]);
        // What was grey under the veil is grey again.
        let [red, green, blue] = points[600];
        assert!(red.abs_diff(green) <= 1 && green.abs_diff(blue) <= 1);
        assert!((120..=135).contains(&red));
    }

    #[test]
    fn a_picture_that_is_not_one_is_refused() {
        let frame = br#"{"ovest": 12.0, "nord": 44.2, "est": 12.3, "sud": 44.0}"#;
        assert!(matches!(
            Photo::parse(b"not a picture", frame),
            Err(ImportError::Photo(_))
        ));
        assert!(Photo::framed(&FRAME, 3, 2, vec![[0; 3]; 5]).is_err());
        let upside_down = Frame {
            north: 43.0,
            ..FRAME
        };
        assert!(Photo::framed(&upside_down, 1, 1, vec![[0; 3]]).is_err());
    }

    #[test]
    fn a_roof_is_what_most_of_it_shows_and_has_that_colour_alone() {
        // Two thirds tiles, one third a grey terrace.
        let mostly_tiles = |at: Vec2| Some(if at.x < 3.0 { CLAY_RED } else { GREY });
        assert_eq!(
            roof(&square(20.0), &[], &mostly_tiles),
            Some(Seen {
                colour: Colour(CLAY_RED),
                covering: Covering::Tiles
            })
        );
        let mostly_grey = |at: Vec2| Some(if at.x < -3.0 { CLAY_RED } else { GREY });
        assert_eq!(
            roof(&square(20.0), &[], &mostly_grey),
            Some(Seen {
                colour: Colour(GREY),
                covering: Covering::Other
            })
        );
    }

    #[test]
    fn the_pitch_of_a_tiled_roof_in_the_shade_is_not_a_terrace() {
        // A narrow house under a ridge: a third of its roof in the sun, the
        // rest turned away from it, dim and blue as the picture shows it.
        const SHADED: [u8; 3] = [60, 57, 70];
        let half_shaded = |at: Vec2| Some(if at.x < -3.0 { CLAY_RED } else { SHADED });
        assert_eq!(
            roof(&square(20.0), &[], &half_shaded),
            Some(Seen {
                colour: Colour(CLAY_RED),
                covering: Covering::Tiles
            })
        );
        // All of it in the shade: nothing is known, not even its colour.
        assert_eq!(roof(&square(20.0), &[], &|_| Some(SHADED)), None);
        // A grey terrace in the sun is still a terrace, and so is a dark
        // one that is not blue.
        assert!(!in_the_shade(GREY));
        assert!(!in_the_shade([70, 70, 70]));
        assert!(in_the_shade(SHADED));
    }

    #[test]
    fn shadows_trees_and_what_lies_around_do_not_count() {
        // A tree over one corner, a shadow over another, the street all around.
        let seen = |at: Vec2| {
            Some(if at.x.abs() > 9.0 || at.y.abs() > 9.0 {
                GREY
            } else if at.x > 4.0 && at.y > 4.0 {
                LEAVES
            } else if at.x < -4.0 && at.y < -4.0 {
                DARK
            } else {
                CLAY_RED
            })
        };
        assert_eq!(
            roof(&square(20.0), &[], &seen),
            Some(Seen {
                colour: Colour(CLAY_RED),
                covering: Covering::Tiles
            })
        );
        // A courtyard is not roof either.
        let yard = square(8.0);
        let around_a_yard = |at: Vec2| {
            Some(if yard.contains(at) || yard.distance_to_edge(at) < 1.0 {
                GREY
            } else {
                CLAY_RED
            })
        };
        assert_eq!(
            roof(&square(20.0), std::slice::from_ref(&yard), &around_a_yard)
                .map(|seen| seen.covering),
            Some(Covering::Tiles)
        );
    }

    #[test]
    fn too_little_of_a_roof_says_nothing() {
        let nowhere = |_: Vec2| None;
        assert_eq!(roof(&square(20.0), &[], &nowhere), None);
        let all_shadow = |_: Vec2| Some(DARK);
        assert_eq!(roof(&square(20.0), &[], &all_shadow), None);
        // A kennel: not even four places inside it.
        let clay = |_: Vec2| Some(CLAY_RED);
        assert_eq!(roof(&square(0.9), &[], &clay), None);
        // A shed has few, but enough.
        assert!(roof(&square(3.0), &[], &clay).is_some());
    }

    #[test]
    fn a_large_roof_is_not_looked_at_metre_by_metre() {
        let looks = std::cell::Cell::new(0_usize);
        let counted = |_: Vec2| {
            looks.set(looks.get() + 1);
            Some(CLAY_RED)
        };
        assert!(roof(&square(200.0), &[], &counted).is_some());
        // Twice for each place that counts, and not one for each square metre.
        assert!(looks.get() < 4000, "{} looks", looks.get());
    }

    #[test]
    fn open_ground_has_the_colour_it_shows_where_the_sun_reaches() {
        let square =
            Polygon::new([(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)].map(Vec2::from))
                .expect("a square");
        // The west third in the shade of the houses, a tree in a corner, a
        // white awning along the north side, a roof over the south-east corner.
        let colour_at = |at: Vec2| {
            Some(if at.x < 13.0 {
                [70, 72, 80]
            } else if at.x > 30.0 && at.y > 30.0 {
                [60, 110, 50]
            } else if at.y > 34.0 {
                [250, 250, 248]
            } else if at.x > 30.0 && at.y < 8.0 {
                [190, 90, 60]
            } else {
                [168, 166, 160]
            })
        };
        let open = |at: Vec2| !(at.x > 30.0 && at.y < 8.0);
        assert_eq!(
            ground(&square, &open, &colour_at),
            Some(Colour([168, 166, 160]))
        );
        // Too little to go by: a yard of a few metres, or no picture over the place.
        let yard = Polygon::new([(0.0, 0.0), (6.0, 0.0), (6.0, 6.0), (0.0, 6.0)].map(Vec2::from))
            .expect("a yard");
        assert_eq!(ground(&yard, &open, &colour_at), None);
        assert_eq!(ground(&square, &open, &|_| None), None);
    }
}
