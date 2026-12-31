//! What the map does not have, and what it draws in the wrong place.
//!
//! Corrections say more about an element of the map; here are the two
//! things they cannot say with tags alone, written in the same file:
//!
//! * an element that is **not on the map yet**: a wall, a railing, a lamp, a
//!   house. Its key is `nuovo/` and a name of ours, and besides its tags, in
//!   the words of the map, it has the places it goes through, `punti`:
//!   `[[latitude, longitude], …]` (one place: a point; the first again at
//!   the end: an outline);
//! * a line the map draws **somewhere else** (`way/123` with `punti`): the
//!   places measured take the place of those of the map. A place that is
//!   still where it was is the same point: crossings and junctions hold.
//!   A way that is a ring of a relation is drawn again in the relation too.
//!
//! Both are what one would draw on the map itself, and are to be brought
//! there: what is written here is for the meantime. What cannot be read
//! stops the import, as any slip in a file of ours; an addition outside the
//! extract is left out without a word: a cutting of the map takes only what
//! lies on it.

use std::collections::BTreeMap;

use rimini_domain::city::ElementId;
use rimini_domain::geo::LatLon;

use crate::ImportError;
use crate::raw::{Node, Point, Relation, Tags, Way, tags_of};
use crate::tags::is;

/// How the key of an element that is not on the map starts.
pub(crate) const NEW: &str = "nuovo/";
/// The word under which the places of an element are written.
pub(crate) const PLACES: &str = "punti";
/// Two places closer than this, in degrees, are the same (a hand).
const SAME: f64 = 2e-6;

/// What people drew beside the map.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Drawn {
    /// Elements that are not on the map: name, places, tags.
    new: Vec<(String, Vec<Point>, Tags)>,
    /// Ways whose line was measured again, by their number.
    again: BTreeMap<u64, Vec<Point>>,
}

/// The number of an element of ours: from its name, always the same, and
/// higher than any the map has given out or will.
fn number(name: &str) -> u64 {
    // The usual hash of Fowler, Noll and Vo.
    let hash = name.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    });
    ElementId::OURS | (hash >> 8)
}

/// The places written under an element.
fn places(key: &str, value: &serde_json::Value) -> Result<Vec<Point>, ImportError> {
    let wrong = || ImportError::Corrections(format!("{key}: {PLACES}: {value} are not places"));
    let place = |pair: &serde_json::Value| {
        let pair = pair.as_array().filter(|pair| pair.len() == 2)?;
        Some(Point {
            lat: pair[0].as_f64()?,
            lon: pair[1].as_f64()?,
        })
    };
    let places: Vec<Point> = value
        .as_array()
        .and_then(|list| list.iter().map(place).collect())
        .ok_or_else(wrong)?;
    if places.is_empty() {
        return Err(wrong());
    }
    Ok(places)
}

/// Reads what is drawn in the file of the corrections.
pub(crate) fn parse_drawn(bytes: &[u8]) -> Result<Drawn, ImportError> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_slice(bytes)
        .map_err(|source| ImportError::Corrections(source.to_string()))?;
    let mut drawn = Drawn::default();
    for (key, value) in all {
        let line = value.get(PLACES);
        if let Some(name) = key.strip_prefix(NEW) {
            let line = line.ok_or_else(|| {
                ImportError::Corrections(format!("{key}: where it is ({PLACES}) is missing"))
            })?;
            let line = places(&key, line)?;
            drawn
                .new
                .push((name.to_owned(), line, tags_of(&key, value)?));
        } else if let Some(line) = line {
            let way = key
                .strip_prefix("way/")
                .and_then(|number| number.parse().ok())
                .ok_or_else(|| {
                    ImportError::Corrections(format!("{key}: only a way has a line to draw again"))
                })?;
            drawn.again.insert(way, places(&key, line)?);
        }
    }
    Ok(drawn)
}

impl Drawn {
    /// The outlines of the towers that are not on the map: each stands on
    /// its own, whatever block it rises from.
    pub(crate) fn towers(&self) -> impl Iterator<Item = Vec<LatLon>> {
        self.new
            .iter()
            .filter(|(_, line, tags)| line.len() > 3 && is(tags, "man_made", &["tower"]))
            .map(|(_, line, _)| {
                line.iter()
                    .filter_map(|place| LatLon::new(place.lat, place.lon).ok())
                    .collect()
            })
    }

    /// Draws again the rings of the relations whose line was measured.
    /// Returns how many. (The ways themselves the map lists on their own
    /// only where they have tags of their own.)
    pub(crate) fn redraw_rings(&self, relations: &mut [Relation]) -> usize {
        let mut redrawn = 0;
        for member in relations.iter_mut().flat_map(|all| &mut all.members) {
            if let Some(line) = self.again.get(&member.way) {
                member.geometry = line.iter().copied().map(Some).collect();
                redrawn += 1;
            }
        }
        redrawn
    }

    /// Draws again the ways whose line was measured. Returns how many.
    pub(crate) fn redraw(&self, ways: &mut [Way]) -> usize {
        let mut redrawn = 0;
        for way in ways {
            let Some(line) = self.again.get(&way.id) else {
                continue;
            };
            let known: Vec<(Point, u64)> = way
                .geometry
                .iter()
                .zip(&way.nodes)
                .filter_map(|(point, node)| Some(((*point)?, *node)))
                .collect();
            let near =
                |a: Point, b: Point| (a.lat - b.lat).abs() < SAME && (a.lon - b.lon).abs() < SAME;
            way.nodes = line
                .iter()
                .enumerate()
                .map(|(index, place)| {
                    known
                        .iter()
                        .find(|(point, _)| near(*point, *place))
                        .map_or_else(|| number(&format!("{}:{index}", way.id)), |(_, node)| *node)
                })
                .collect();
            way.geometry = line.iter().copied().map(Some).collect();
            redrawn += 1;
        }
        redrawn
    }

    /// Adds what the map does not have, as far as `inside` says it lies on
    /// this extract. Returns how many elements.
    pub(crate) fn add(
        &self,
        nodes: &mut Vec<Node>,
        ways: &mut Vec<Way>,
        inside: &dyn Fn(Point) -> bool,
    ) -> usize {
        let mut added = 0;
        for (name, line, tags) in &self.new {
            if !line.iter().all(|place| inside(*place)) {
                continue;
            }
            added += 1;
            let id = number(name);
            if let [place] = line[..] {
                nodes.push(Node {
                    id,
                    lat: place.lat,
                    lon: place.lon,
                    tags: tags.clone(),
                });
            } else {
                ways.push(Way {
                    id,
                    nodes: Vec::new(),
                    geometry: line.iter().copied().map(Some).collect(),
                    tags: tags.clone(),
                    ours: Some(name.clone()),
                });
            }
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"{
        "_nota": "prova",
        "nuovo/lampione": {"_fonte": "vista", "highway": "street_lamp", "punti": [[44.06, 12.56]]},
        "nuovo/muretto": {"barrier": "wall", "height": 1.2, "punti": [[44.06, 12.56], [44.0601, 12.56]]},
        "way/7": {"width": 3.7, "punti": [[44.06, 12.56], [44.0601, 12.5601], [44.0602, 12.56]]},
        "way/8": {"height": 9}
    }"#;

    fn way(id: u64, line: &[(f64, f64)]) -> Way {
        Way {
            id,
            nodes: (1..=line.len() as u64).collect(),
            geometry: line
                .iter()
                .map(|(lat, lon)| {
                    Some(Point {
                        lat: *lat,
                        lon: *lon,
                    })
                })
                .collect(),
            tags: Tags::new(),
            ours: None,
        }
    }

    #[test]
    fn what_the_map_does_not_have_is_added_in_its_words() {
        let drawn = parse_drawn(FILE.as_bytes()).expect("valid");
        let (mut nodes, mut ways) = (Vec::new(), Vec::new());
        assert_eq!(drawn.add(&mut nodes, &mut ways, &|_| true), 2);
        assert_eq!((nodes.len(), ways.len()), (1, 1));
        assert_eq!(nodes[0].tags["highway"], "street_lamp");
        assert!(!nodes[0].tags.contains_key("_fonte"));
        assert_eq!(ways[0].tags["height"], "1.2");
        assert!(!ways[0].tags.contains_key(PLACES));
        assert_eq!(ways[0].geometry.len(), 2);
        // The same name, the same number; no two alike, none of the map's.
        assert_eq!(nodes[0].id, number("lampione"));
        assert!(nodes[0].id != ways[0].id && nodes[0].id > 1 << 59);
        // What lies outside the extract is not there.
        let (mut nodes, mut ways) = (Vec::new(), Vec::new());
        assert_eq!(
            drawn.add(&mut nodes, &mut ways, &|place| place.lat < 44.060_05),
            1
        );
        assert!(ways.is_empty());
    }

    #[test]
    fn a_line_measured_again_keeps_the_points_that_did_not_move() {
        let drawn = parse_drawn(FILE.as_bytes()).expect("valid");
        let mut ways = vec![
            way(7, &[(44.06, 12.56), (44.0601, 12.5605), (44.0602, 12.56)]),
            way(8, &[(44.06, 12.56), (44.0601, 12.56)]),
        ];
        assert_eq!(drawn.redraw(&mut ways), 1);
        assert_eq!(ways[0].geometry.len(), 3);
        assert_eq!(
            ways[0].geometry[1],
            Some(Point {
                lat: 44.0601,
                lon: 12.5601
            })
        );
        // The junctions at its ends hold; the point that moved is another.
        assert_eq!((ways[0].nodes[0], ways[0].nodes[2]), (1, 3));
        assert!(ways[0].nodes[1] > 1 << 59);
        assert_eq!(ways[1].nodes, [1, 2]);
    }

    #[test]
    fn a_ring_of_a_relation_is_drawn_again_with_its_way() {
        let drawn = parse_drawn(FILE.as_bytes()).expect("valid");
        let relation = r#"{"id": 3, "members": [
            {"type": "way", "ref": 7, "role": "outer", "geometry": [{"lat": 44.0, "lon": 12.0}]},
            {"type": "way", "ref": 9, "role": "inner", "geometry": [{"lat": 44.0, "lon": 12.0}]}]}"#;
        let mut relations: Vec<Relation> = vec![serde_json::from_str(relation).expect("JSON")];
        assert_eq!(drawn.redraw_rings(&mut relations), 1);
        let [outer, inner] = &relations[0].members[..] else {
            panic!("two rings")
        };
        assert_eq!((outer.geometry.len(), inner.geometry.len()), (3, 1));
    }

    #[test]
    fn a_slip_of_the_pen_is_said() {
        for (text, said) in [
            (r#"{"nuovo/muro": {"barrier": "wall"}}"#, "punti"),
            (r#"{"nuovo/muro": {"punti": []}}"#, "nuovo/muro"),
            (r#"{"nuovo/muro": {"punti": [[44.0]]}}"#, "nuovo/muro"),
            (r#"{"node/3": {"punti": [[44.0, 12.0]]}}"#, "node/3"),
        ] {
            let problem = parse_drawn(text.as_bytes()).expect_err(text).to_string();
            assert!(problem.contains(said), "{problem}");
        }
        assert_eq!(parse_drawn(b"{}").expect("empty"), Drawn::default());
    }
}
