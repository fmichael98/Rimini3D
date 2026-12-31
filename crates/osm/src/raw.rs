//! The answer of the Overpass API, as it is written: JSON, with the
//! coordinates inside every element (`out body geom`).

use std::collections::BTreeMap;
use std::io::Read;

use serde::Deserialize;

use crate::ImportError;

/// The tags of an element: `building=yes`, `name=…`.
pub(crate) type Tags = BTreeMap<String, String>;

/// A whole answer.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Document {
    #[serde(default)]
    pub elements: Vec<Element>,
    #[serde(default)]
    pub osm3s: Osm3s,
}

/// What the server says about its data.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Osm3s {
    /// When the data were current, as the server writes it.
    #[serde(default)]
    pub timestamp_osm_base: String,
}

/// One thing of the map.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(crate) enum Element {
    Node(Node),
    Way(Way),
    Relation(Relation),
    /// Anything else a server may add (counts, areas): ignored.
    #[serde(other)]
    Other,
}

/// A point with tags: a tree, a lamp, a gate.
#[derive(Debug, Deserialize)]
pub(crate) struct Node {
    pub id: u64,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub tags: Tags,
}

/// A position on Earth, in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub(crate) struct Point {
    pub lat: f64,
    pub lon: f64,
}

/// A line or an outline.
#[derive(Debug, Deserialize)]
pub(crate) struct Way {
    pub id: u64,
    /// The ids of its points, in step with `geometry`.
    #[serde(default)]
    pub nodes: Vec<u64>,
    /// Where its points are. A server asked to cut at a boundary writes
    /// `null` for the points it leaves out.
    #[serde(default)]
    pub geometry: Vec<Option<Point>>,
    #[serde(default)]
    pub tags: Tags,
    /// The name we gave it, if it is not on the map (see [`crate::added`]).
    #[serde(skip)]
    pub ours: Option<String>,
}

/// A group of ways: a shape with holes.
#[derive(Debug, Deserialize)]
pub(crate) struct Relation {
    pub id: u64,
    #[serde(default)]
    pub members: Vec<Member>,
    #[serde(default)]
    pub tags: Tags,
}

/// One way of a relation, with its part in it (`outer`, `inner`).
#[derive(Debug, Deserialize)]
pub(crate) struct Member {
    /// The number of the way it is.
    #[serde(rename = "ref", default)]
    pub way: u64,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub geometry: Vec<Option<Point>>,
}

/// Nobody's old town is bigger than this once opened: a file that claims to
/// be is refused instead of filling the memory.
const LARGEST: u64 = 768 * 1024 * 1024;

/// The bytes of a file, unpacked first if it is gzipped.
pub(crate) fn opened(bytes: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>, ImportError> {
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Ok(bytes.into());
    }
    let mut buffer = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .take(LARGEST)
        .read_to_end(&mut buffer)
        .map_err(|source| ImportError::Packed(source.to_string()))?;
    Ok(buffer.into())
}

/// Reads an answer, opening it first if it is gzipped.
pub(crate) fn parse(bytes: &[u8]) -> Result<Document, ImportError> {
    serde_json::from_slice(&opened(bytes)?)
        .map_err(|source| ImportError::Format(source.to_string()))
}

/// Tags to add to (or to replace in) some elements, keyed `way/123`,
/// `relation/45`, `node/6`: what is known about a place and is not in the map
/// yet, written with the map's own words.
pub(crate) type Corrections = BTreeMap<String, Tags>;

/// Reads the corrections. Keys starting with `_` are notes for people.
pub(crate) fn parse_corrections(bytes: &[u8]) -> Result<Corrections, ImportError> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_slice(bytes)
        .map_err(|source| ImportError::Corrections(source.to_string()))?;
    let mut corrections = Corrections::new();
    for (key, value) in all {
        // What is not on the map is read on its own (`added`).
        if key.starts_with('_') || key.starts_with(crate::added::NEW) {
            continue;
        }
        let tags = tags_of(&key, value)?;
        corrections.insert(key, tags);
    }
    Ok(corrections)
}

/// The tags written under an element, without the notes for people and what
/// is read on its own: its houses, the places it goes through.
pub(crate) fn tags_of(key: &str, value: serde_json::Value) -> Result<Tags, ImportError> {
    let written: BTreeMap<String, serde_json::Value> = serde_json::from_value(value)
        .map_err(|source| ImportError::Corrections(format!("{key}: {source}")))?;
    let mut tags = Tags::new();
    for (tag, value) in written {
        if tag.starts_with('_') || tag == crate::houses::LIST || tag == crate::added::PLACES {
            continue;
        }
        // Steps, platforms, roofs and bodies seen from above, natural shores,
        // quays and terraces are read on their own.
        let apart = [
            crate::seen_roofs::LIST,
            crate::shores::LIST,
            crate::quays::LIST,
            crate::quays::TERRACES,
            crate::quays::LANDINGS,
            crate::drawn_bodies::LIST,
            crate::old_walls::LIST,
        ];
        if crate::walkways::LISTS.contains(&tag.as_str()) || apart.contains(&tag.as_str()) {
            continue;
        }
        // Numbers are welcome too: `"height": 17.5`.
        let text = match value {
            serde_json::Value::String(text) => text,
            serde_json::Value::Number(number) => number.to_string(),
            serde_json::Value::Bool(flag) => if flag { "yes" } else { "no" }.to_owned(),
            other => {
                return Err(ImportError::Corrections(format!(
                    "{tag}: {other} is not a tag value"
                )));
            }
        };
        tags.insert(tag, text);
    }
    Ok(tags)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    const SMALL: &str = r#"{"version":0.6,"osm3s":{"timestamp_osm_base":"2026-12-28T09:11:06Z"},"elements":[
        {"type":"node","id":1,"lat":44.06,"lon":12.56,"tags":{"natural":"tree"}},
        {"type":"way","id":2,"bounds":{"minlat":1},"nodes":[5,6],"geometry":[{"lat":44.0,"lon":12.5},null],"tags":{"highway":"path"}},
        {"type":"relation","id":3,"members":[{"type":"way","ref":2,"role":"outer","geometry":[{"lat":44.0,"lon":12.5}]}],"tags":{"type":"multipolygon"}},
        {"type":"count","id":0}
    ]}"#;

    #[test]
    fn an_answer_is_read_with_everything_in_it() {
        let document = parse(SMALL.as_bytes()).expect("valid");
        assert_eq!(document.osm3s.timestamp_osm_base, "2026-12-28T09:11:06Z");
        assert_eq!(document.elements.len(), 4);
        assert!(
            matches!(&document.elements[0], Element::Node(node) if node.tags["natural"] == "tree")
        );
        assert!(
            matches!(&document.elements[1], Element::Way(way) if way.geometry == [Some(Point { lat: 44.0, lon: 12.5 }), None])
        );
        assert!(
            matches!(&document.elements[2], Element::Relation(relation) if relation.members[0].role == "outer")
        );
        assert!(matches!(document.elements[3], Element::Other));
    }

    #[test]
    fn a_gzipped_answer_is_opened_first() {
        let mut packer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        packer.write_all(SMALL.as_bytes()).expect("in memory");
        let packed = packer.finish().expect("in memory");
        assert_eq!(parse(&packed).expect("valid").elements.len(), 4);
    }

    #[test]
    fn rubbish_is_an_error_not_a_crash() {
        assert!(matches!(parse(b"<osm/>"), Err(ImportError::Format(_))));
        assert!(matches!(
            parse(&[0x1f, 0x8b, 1, 2, 3]),
            Err(ImportError::Packed(_))
        ));
        assert!(parse(b"{}").expect("empty but valid").elements.is_empty());
    }

    #[test]
    fn corrections_are_tags_by_element_and_notes_are_skipped() {
        let text = br#"{"_nota": "x", "way/7": {"height": 17.5, "building:material": "stone", "_fonte": "y", "covered": true}}"#;
        let corrections = parse_corrections(text).expect("valid");
        assert_eq!(corrections.len(), 1);
        let tags = &corrections["way/7"];
        assert_eq!(tags["height"], "17.5");
        assert_eq!(tags["building:material"], "stone");
        assert_eq!(tags["covered"], "yes");
        assert!(!tags.contains_key("_fonte"));
        assert!(parse_corrections(br#"{"way/7": {"height": [1]}}"#).is_err());
        assert!(parse_corrections(b"[]").is_err());
    }

    #[test]
    fn the_houses_of_a_block_are_not_one_of_its_tags() {
        let text = br##"{"way/7": {"building:colour": "#e7cf9d",
            "case": [{"da": [44.06, 12.56], "a": [44.0601, 12.56], "building:levels": 3}]}}"##;
        let corrections = parse_corrections(text).expect("valid");
        let tags = &corrections["way/7"];
        assert_eq!(tags.len(), 1);
        assert_eq!(tags["building:colour"], "#e7cf9d");
    }
}
