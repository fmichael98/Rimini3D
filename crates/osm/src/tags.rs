//! Reading what the tags of the map say: measures, floors, colours.

use rimini_domain::city::Colour;

use crate::raw::Tags;

/// The value of a tag, if it is there and says something.
pub(crate) fn get<'a>(tags: &'a Tags, key: &str) -> Option<&'a str> {
    tags.get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
}

/// Whether a tag has one of some values.
pub(crate) fn is(tags: &Tags, key: &str, values: &[&str]) -> bool {
    get(tags, key).is_some_and(|value| values.contains(&value))
}

/// Whether a tag is there and does not say "no".
pub(crate) fn has(tags: &Tags, key: &str) -> bool {
    get(tags, key).is_some_and(|value| value != "no")
}

/// A length in metres: `12`, `12.5 m`, `3,2m`. Feet and anything else: nothing.
pub(crate) fn metres(text: &str) -> Option<f32> {
    let text = text.trim().to_ascii_lowercase().replace(',', ".");
    let number = ["metres", "meters", "metri", "mt", "m"]
        .iter()
        .find_map(|unit| text.strip_suffix(unit))
        .unwrap_or(&text)
        .trim();
    let value: f32 = number.parse().ok()?;
    (value.is_finite() && value > 0.0).then_some(value)
}

/// A length tag in metres.
pub(crate) fn length(tags: &Tags, key: &str) -> Option<f32> {
    get(tags, key).and_then(metres)
}

/// Floors above ground: `3`, and `2.5` counts as three.
pub(crate) fn levels(text: &str) -> Option<u8> {
    let value: f32 = text.trim().replace(',', ".").parse().ok()?;
    (value.is_finite() && value > 0.0 && value <= 200.0).then(|| value.ceil() as u8)
}

/// A whole number tag: `layer=-1`.
pub(crate) fn whole(tags: &Tags, key: &str) -> Option<i32> {
    get(tags, key).and_then(|value| value.parse().ok())
}

/// A colour: `#c8b090`, `#fff`, or one of the usual names.
pub(crate) fn colour(text: &str) -> Option<Colour> {
    let text = text.trim().to_ascii_lowercase();
    if let Some(hex) = text.strip_prefix('#') {
        let digit = |index: usize| {
            hex.get(index..=index)
                .and_then(|d| u8::from_str_radix(d, 16).ok())
        };
        return match hex.len() {
            3 => Some(Colour([digit(0)? * 17, digit(1)? * 17, digit(2)? * 17])),
            6 => Some(Colour([
                digit(0)? * 16 + digit(1)?,
                digit(2)? * 16 + digit(3)?,
                digit(4)? * 16 + digit(5)?,
            ])),
            _ => None,
        };
    }
    let named = match text.as_str() {
        "white" => [245, 243, 238],
        "black" => [40, 40, 42],
        "grey" | "gray" => [150, 150, 148],
        "lightgrey" | "lightgray" | "silver" => [200, 200, 198],
        "darkgrey" | "darkgray" => [95, 95, 95],
        "red" => [170, 70, 55],
        "brown" => [130, 95, 70],
        "yellow" => [225, 195, 110],
        "beige" | "cream" => [225, 210, 180],
        "orange" => [215, 140, 80],
        "pink" => [225, 170, 160],
        "green" => [120, 150, 110],
        "blue" => [110, 140, 175],
        _ => return None,
    };
    Some(Colour(named))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_are_read_in_metres() {
        assert_eq!(metres("12"), Some(12.0));
        assert_eq!(metres(" 12.5 m"), Some(12.5));
        assert_eq!(metres("3,2m"), Some(3.2));
        assert_eq!(metres("17 metri"), Some(17.0));
        assert_eq!(metres("40'"), None);
        assert_eq!(metres("alto"), None);
        assert_eq!(metres("-3"), None);
        assert_eq!(metres("0"), None);
    }

    #[test]
    fn floors_are_whole_and_half_a_floor_counts() {
        assert_eq!(levels("3"), Some(3));
        assert_eq!(levels("2.5"), Some(3));
        assert_eq!(levels("0"), None);
        assert_eq!(levels("tanti"), None);
    }

    #[test]
    fn colours_are_hex_or_named() {
        assert_eq!(colour("#C8B090"), Some(Colour([200, 176, 144])));
        assert_eq!(colour("#fff"), Some(Colour([255, 255, 255])));
        assert_eq!(colour("Beige"), Some(Colour([225, 210, 180])));
        assert_eq!(colour("#12"), None);
        assert_eq!(colour("#gggggg"), None);
        assert_eq!(colour("color of the sea"), None);
    }

    #[test]
    fn a_tag_that_says_no_is_not_there() {
        let tags: Tags = [("bridge", "no"), ("tunnel", " yes "), ("name", "  ")]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        assert!(!has(&tags, "bridge"));
        assert!(has(&tags, "tunnel"));
        assert!(is(&tags, "tunnel", &["yes"]));
        assert_eq!(get(&tags, "name"), None);
        assert_eq!(whole(&tags, "layer"), None);
    }
}
