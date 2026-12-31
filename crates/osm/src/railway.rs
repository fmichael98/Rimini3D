//! The railway of the map: `railway=rail` are tracks, `railway=platform`
//! the platforms beside them, drawn as an area or as a line. A platform
//! drawn as a line is `width` wide about it, or reaches `platform:left` and
//! `platform:right` of it. Where a road crosses the tracks (its nodes
//! `railway=level_crossing`) it is raised to their rails from the first of
//! them to the last.
//!
//! How high a platform is the map never says; the survey of the ground
//! does, because from the air a platform is ground: [`measured`] reads it
//! along each of them, wherever no roof hides it.
//!
//! What runs under the ground (underpasses, tracks in a tunnel) stays out,
//! as the streets down there do, and so do the tracks on a bridge.

use glam::Vec2;
use rimini_domain::city::ElementId;
use rimini_domain::railway::{Platform, Track, Use};
use rimini_domain::shape::{Aabb, Polygon};

use crate::geometry::{clip_line, clip_ring};
use crate::raw::Tags;
use crate::report::Report;
use crate::tags::{self, is, length};

/// How wide a platform drawn as a line is when the map does not say, in metres.
const WIDTH: f32 = 3.0;
/// How wide the way across the tracks is, in metres, when the map does not
/// say: the one of the yard of Rimini, between its white lines (measured on
/// the picture of the Region).
const CROSSING: f32 = 3.4;
/// It begins this far before the first track, and ends as far after the last.
const BEFORE: f32 = 2.2;
/// The survey is read along a platform every so many metres: a cell of it.
const EVERY: f32 = 2.0;
/// And so far across it, as shares of its width: away from its edges, where
/// a cell of the survey is half platform and half track.
const ACROSS: [f32; 3] = [0.35, 0.5, 0.65];
/// This near a roof, in metres, the survey is no longer what is on the
/// ground: under it nobody sees, and the cells beside it lean towards the
/// guess that fills the hole.
const HIDDEN: f32 = 3.0;
/// A height is the middle one of so many, one behind the other.
const TOGETHER: usize = 5;
/// The heights kept describe those read to within this, in metres.
const CLOSE: f32 = 0.02;

/// Something of the map, as far as the railway cares.
pub(crate) struct Drawn<'a> {
    /// Its id.
    pub(crate) id: ElementId,
    /// How the report names it.
    pub(crate) label: &'a str,
    /// Its points on the plan: a line, or the outline of an area.
    pub(crate) points: &'a [Vec2],
    /// What the map says of it.
    pub(crate) tags: &'a Tags,
    /// Which of its points are level crossings, in order.
    pub(crate) crossings: Vec<usize>,
}

/// The tracks and the platforms of a map.
#[derive(Debug, Default)]
pub(crate) struct Railway {
    /// The tracks.
    pub(crate) tracks: Vec<Track>,
    /// The platforms.
    pub(crate) platforms: Vec<Platform>,
}

/// Whether something lies under the ground, or indoors.
fn hidden(tags: &Tags) -> bool {
    is(tags, "tunnel", &["yes", "culvert"])
        || is(tags, "location", &["underground"])
        || tags::whole(tags, "layer").is_some_and(|layer| layer < 0)
        || tags::has(tags, "indoor")
}

/// The railway among the areas and the lines of the map, as far as the
/// window reaches. What makes no track or no platform is left out, and the
/// report says so.
pub(crate) fn read<'a>(
    areas: impl Iterator<Item = Drawn<'a>>,
    lines: impl Iterator<Item = Drawn<'a>>,
    window: Aabb,
    report: &mut Report,
) -> Railway {
    let mut found = Railway::default();
    let kept = |made: Result<Platform, _>, label: &str, report: &mut Report| {
        if made.is_err() {
            report.leave_out("marciapiede dei binari dalla forma non valida", label);
        }
        made.ok()
    };
    // Where a road crosses the tracks.
    let across = |line: &Drawn| -> Option<Platform> {
        let (first, last) = (*line.crossings.first()?, *line.crossings.last()?);
        let way = stretch(line.points, first, last);
        let inside = way.iter().all(|point| window.contains(*point));
        let width = length(line.tags, "width").unwrap_or(CROSSING);
        inside
            .then(|| Platform::crossing(line.id, &way, width).ok())
            .flatten()
    };
    let platform = |drawn: &Drawn| is(drawn.tags, "railway", &["platform"]) && !hidden(drawn.tags);
    for area in areas.filter(platform) {
        let ring = clip_ring(area.points, window);
        if ring.is_empty() {
            continue;
        }
        let made = Platform::new(area.id, ring, length(area.tags, "height"));
        found.platforms.extend(kept(made, area.label, report));
    }
    for line in lines {
        if platform(&line) {
            // The line is the middle of the platform, unless somebody wrote
            // how far it reaches on either side of it.
            let tags = line.tags;
            let sides = length(tags, "platform:left").zip(length(tags, "platform:right"));
            let half = length(tags, "width").unwrap_or(WIDTH) * 0.5;
            let height = length(tags, "height");
            let sides = sides.unwrap_or((half, half));
            for piece in clip_line(line.points, window) {
                let made = Platform::beside(line.id, &piece, sides, height);
                found.platforms.extend(kept(made, line.label, report));
            }
        } else if is(line.tags, "railway", &["rail"]) && !hidden(line.tags) {
            // Nobody builds the bridge yet: without it the rails would run down
            // one bank of the water and up the other. They stop at its ends.
            if tags::has(line.tags, "bridge") {
                report.leave_out("binario su un ponte (non ancora costruito)", line.label);
                continue;
            }
            for piece in clip_line(line.points, window) {
                match Track::new(line.id, piece) {
                    Ok(track) => found.tracks.push(track),
                    Err(_) => report.leave_out("binario troppo corto", line.label),
                }
            }
        } else if tags::has(line.tags, "highway") && !hidden(line.tags) {
            found.platforms.extend(across(&line));
        }
    }
    found
}

/// The part of a line between two of its points, and [`BEFORE`] metres of it
/// beyond them (straight on, where the line ends sooner).
fn stretch(points: &[Vec2], first: usize, last: usize) -> Vec<Vec2> {
    let beyond = |inside: Vec2, rest: &mut dyn Iterator<Item = Vec2>, back: Vec2| {
        let mut from = inside;
        let mut left = BEFORE;
        let mut way = (inside - back).normalize_or(Vec2::X);
        for next in rest {
            let long = from.distance(next);
            way = (next - from).normalize_or(way);
            if long >= left {
                break;
            }
            left -= long;
            from = next;
        }
        from + way * left
    };
    let (Some(start), Some(end)) = (points.get(first), points.get(last)) else {
        return Vec::new();
    };
    let after = points.get(first + 1).copied().unwrap_or(*start);
    let before = last.checked_sub(1).map_or(*end, |index| points[index]);
    let near = beyond(*start, &mut points[..first].iter().rev().copied(), after);
    let far = beyond(*end, &mut points[last + 1..].iter().copied(), before);
    std::iter::once(near)
        .chain(points[first..=last].iter().copied())
        .chain(std::iter::once(far))
        .collect()
}

/// The platforms with the heights the survey of the ground has of them.
/// Under a roof, and between two roofs, a platform goes on straight from
/// the last height seen to the next. One nobody saw keeps the height it has.
pub(crate) fn measured(
    platforms: Vec<Platform>,
    ground: &dyn Fn(Vec2) -> Option<f32>,
    roofs: &[&Polygon],
) -> Vec<Platform> {
    let seen = |at: Vec2| {
        let under = roofs.iter().any(|roof| {
            roof.bounds().grown(HIDDEN).contains(at)
                && (roof.contains(at) || roof.distance_to_edge(at) < HIDDEN)
        });
        (!under).then(|| ground(at)).flatten()
    };
    platforms
        .into_iter()
        .map(|platform| {
            // The way across the tracks follows their rails, whatever was seen.
            if platform.used() == Use::Crossing {
                return platform;
            }
            let looks = (platform.length() / EVERY).ceil();
            let read: Vec<(f32, f32)> = (0..=looks as usize)
                .filter_map(|look| {
                    let at = platform.length() * (look as f32 / looks);
                    let (right, left) = platform.edges_at(at)?;
                    // The highest: a cell that is part track is lower than the pavement.
                    let height = ACROSS
                        .into_iter()
                        .filter_map(|share| seen(right.lerp(left, share)))
                        .reduce(f32::max)?;
                    Some((at, height))
                })
                .collect();
            let calm = middle_of_each(&read);
            let mut heights = Vec::new();
            simplified(&calm, &mut heights);
            platform.clone().surveyed(heights).unwrap_or(platform)
        })
        .collect()
}

/// Each height replaced by the middle one of those around it: a trolley, a
/// bench, a cell gone wrong do not count.
fn middle_of_each(read: &[(f32, f32)]) -> Vec<(f32, f32)> {
    (0..read.len())
        .map(|index| {
            // As many before it as after it: on a ramp the middle one is its own.
            let reach = (TOGETHER / 2).min(index).min(read.len() - 1 - index);
            let around = &read[index - reach..=index + reach];
            let mut near: Vec<f32> = around.iter().map(|(_, height)| *height).collect();
            near.sort_by(f32::total_cmp);
            (read[index].0, near[near.len() / 2])
        })
        .collect()
}

/// The fewest of some points that still describe them all to within
/// [`CLOSE`]: the two ends, and in between only where the height bends.
fn simplified(points: &[(f32, f32)], into: &mut Vec<(f32, f32)>) {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return;
    };
    if into.last() != Some(&first) {
        into.push(first);
    }
    let run = (last.0 - first.0).max(1e-3);
    let off = |&(at, height): &(f32, f32)| {
        (first.1 + (last.1 - first.1) * ((at - first.0) / run) - height).abs()
    };
    let farthest = (0..points.len()).max_by(|a, b| off(&points[*a]).total_cmp(&off(&points[*b])));
    match farthest.filter(|index| off(&points[*index]) > CLOSE) {
        Some(index) => {
            simplified(&points[..=index], into);
            simplified(&points[index..], into);
        }
        None if points.len() > 1 => into.push(last),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::terrain::Terrain;

    use super::*;

    fn tagged(pairs: &[(&str, &str)]) -> Tags {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    fn points(drawn: &[(f32, f32)]) -> Vec<Vec2> {
        drawn.iter().map(|&(x, y)| Vec2::new(x, y)).collect()
    }

    fn drawn<'a>(id: u64, points: &'a [Vec2], tags: &'a Tags) -> Drawn<'a> {
        Drawn {
            id: ElementId(id),
            label: "way/98",
            points,
            tags,
            crossings: Vec::new(),
        }
    }

    const WINDOW: Aabb = Aabb {
        min: Vec2::new(-10.0, -100.0),
        max: Vec2::new(120.0, 100.0),
    };

    #[test]
    fn tracks_and_platforms_are_read_however_the_map_draws_them() {
        let rail = tagged(&[("railway", "rail")]);
        let tunnel = tagged(&[("railway", "rail"), ("tunnel", "yes")]);
        let bridge = tagged(&[("railway", "rail"), ("bridge", "yes")]);
        let platform = tagged(&[("railway", "platform")]);
        let wide = tagged(&[("railway", "platform"), ("width", "5")]);
        let aside = tagged(&[
            ("railway", "platform"),
            ("platform:left", "1"),
            ("platform:right", "6"),
        ]);
        let long = points(&[(-50.0, 0.0), (150.0, 0.0)]);
        let scrap = points(&[(119.0, 50.0), (130.0, 50.0)]);
        let ring = points(&[(0.0, 4.0), (100.0, 4.0), (100.0, 10.0), (0.0, 10.0)]);
        let line = points(&[(0.0, -6.0), (100.0, -6.0)]);
        let mut report = Report::default();
        let found = read(
            [drawn(1, &ring, &platform)].into_iter(),
            [
                drawn(2, &long, &rail),
                drawn(3, &long, &tunnel),
                drawn(9, &long, &bridge),
                drawn(4, &scrap, &rail),
                drawn(5, &line, &wide),
                drawn(6, &line, &aside),
            ]
            .into_iter(),
            WINDOW,
            &mut report,
        );
        // A scrap of track at the edge of the window is left out and said.
        assert_eq!(report.left_out["binario troppo corto"], ["way/98"]);
        assert_eq!(report.left_out_count(), 2, "and the one on the bridge");
        // One track, cut where the window ends; those in the tunnel and on the bridge stay out.
        assert_eq!(found.tracks.len(), 1);
        assert!((found.tracks[0].line().length() - 130.0).abs() < 1e-3);
        let areas = found.platforms.iter().map(|one| one.outline().area());
        for (area, wanted) in areas.zip([600.0, 500.0, 700.0]) {
            assert!((area - wanted).abs() < 0.1, "{area} for {wanted}");
        }
        assert_eq!(found.platforms.len(), 3);
        // The line that is not the middle: one metre to its left, six to its right.
        let outline = found.platforms[2].outline();
        assert!(outline.contains(Vec2::new(50.0, -11.5)));
        assert!(!outline.contains(Vec2::new(50.0, -4.5)));
    }

    #[test]
    fn a_road_is_raised_from_the_first_track_it_crosses_to_the_last() {
        let road = tagged(&[("highway", "service")]);
        let line = points(&[
            (50.0, -60.0),
            (50.0, -1.0),
            (50.0, 0.0),
            (50.0, 5.0),
            (52.0, 9.0),
            (52.0, 9.5),
        ]);
        let crossing = Drawn {
            crossings: vec![2, 3, 4],
            ..drawn(7, &line, &road)
        };
        let plain = drawn(8, &line, &road);
        let mut report = Report::default();
        let lines = [crossing, plain].into_iter();
        let found = read(std::iter::empty(), lines, WINDOW, &mut report);
        assert_eq!(found.platforms.len(), 1);
        let way = &found.platforms[0];
        assert_eq!(way.used(), Use::Crossing);
        // It begins a couple of metres before the first track, and goes on
        // as far beyond the last, though the line ends sooner.
        let outline = way.outline();
        assert!(outline.contains(Vec2::new(50.0, -2.1)));
        assert!(!outline.contains(Vec2::new(50.0, -2.4)));
        assert!(outline.contains(Vec2::new(52.0, 11.1)));
        assert!(!outline.contains(Vec2::new(52.0, 11.4)));
        assert!(outline.contains(Vec2::new(51.6, 2.0)));
    }

    #[test]
    fn a_platform_is_as_high_as_it_was_seen_and_goes_on_straight_under_a_roof() {
        let ring = points(&[(0.0, 0.0), (200.0, 0.0), (200.0, 6.0), (0.0, 6.0)]);
        let made = Platform::new(ElementId(1), ring, None).expect("a platform");
        let roof = Polygon::new(points(&[
            (60.0, -1.0),
            (150.0, -1.0),
            (150.0, 7.0),
            (60.0, 7.0),
        ]))
        .expect("a roof");
        // A ramp from 3.1 to 3.4 over twelve metres, then level; under the
        // roof the survey guesses the ground of the tracks; a bench at x = 30.
        let ground = |at: Vec2| {
            let under = (59.0..151.0).contains(&at.x);
            let bench = (29.5..31.5).contains(&at.x);
            Some(match at.x {
                _ if !(0.0..=6.0).contains(&at.y) || under => 2.7,
                _ if bench => 4.0,
                x => 3.1 + 0.3 * (x / 12.0).min(1.0),
            })
        };
        let known = measured(vec![made.clone()], &ground, &[&roof]);
        assert!(known[0].is_surveyed());
        let flat = Terrain::flat();
        let slices = known[0].slices(&flat);
        for slice in &slices {
            let middle = slice.right[0].midpoint(slice.left[1]);
            let wanted = 3.1 + 0.3 * (middle.x / 12.0).min(1.0);
            assert!((slice.level() - wanted).abs() < 0.04, "{middle}: {slice:?}");
        }
        // Nobody saw it: it keeps the height platforms have.
        let whole = Polygon::new(points(&[
            (-9.0, -9.0),
            (209.0, -9.0),
            (209.0, 15.0),
            (-9.0, 15.0),
        ]))
        .expect("a roof");
        let unknown = measured(vec![made], &ground, &[&whole]);
        assert!(!unknown[0].is_surveyed());
    }

    #[test]
    fn heights_in_line_are_told_by_their_ends() {
        let mut kept = Vec::new();
        let read: Vec<(f32, f32)> = (0..50_u8)
            .map(|look| {
                let at = f32::from(look) * 2.0;
                (at, 3.0 + 0.3 * (at / 20.0).min(1.0))
            })
            .collect();
        simplified(&read, &mut kept);
        assert_eq!(kept.len(), 3, "{kept:?}");
        assert_eq!((kept[0].0, kept[1].0, kept[2].0), (0.0, 20.0, 98.0));
    }
}
