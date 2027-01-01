//! The lights of the town as a table: for the page, which draws the night
//! with them, and for the package of the map, whose engine will.

use rimini_domain::city::{City, Colour};
use rimini_domain::light::{Known, Light, LightKind};
use serde_json::{Value, json};

/// The fields of a row, in order.
const FIELDS: [&str; 11] = [
    "tipo", "x", "y", "alto", "quota", "bussola", "alzo", "apertura", "colore", "portata", "da",
];

/// A number to the centimetre.
fn centimetres(length: f32) -> f64 {
    (f64::from(length) * 100.0).round() / 100.0
}

/// The bearing of a way of the plan, in whole degrees from north turning east.
fn bearing(way: glam::Vec2) -> f64 {
    f64::from(way.x.atan2(way.y).to_degrees().round().rem_euclid(360.0))
}

fn row(city: &City, light: &Light) -> Value {
    let (at, Colour([red, green, blue])) = (light.at(), light.colour());
    let (kind, towards, rise, spread) = match light.kind() {
        LightKind::Post => ("lampione", Value::Null, Value::Null, Value::Null),
        LightKind::Wall { out, .. } => ("lanterna", json!(bearing(out)), Value::Null, Value::Null),
        LightKind::Sign { out } => ("insegna", json!(bearing(out)), Value::Null, Value::Null),
        LightKind::Flood {
            towards,
            rise,
            spread,
        } => ("faro", json!(bearing(towards)), json!(rise), json!(spread)),
    };
    json!([
        kind,
        centimetres(at.x),
        centimetres(at.y),
        centimetres(light.height()),
        centimetres(city.ground(at) + light.height()),
        towards,
        rise,
        spread,
        format!("#{red:02x}{green:02x}{blue:02x}"),
        centimetres(light.reach()),
        match light.known() {
            Known::OnTheMap => "mappa",
            Known::Seen => "visto",
            Known::Estimated => "stimato",
        },
    ])
}

/// The table: how many lights of each witness, the names of the fields, a
/// row for each light.
pub(crate) fn table(city: &City, lights: &[Light]) -> Value {
    let of = |known: Known| lights.iter().filter(|light| light.known() == known).count();
    json!({
        "dalla_mappa": of(Known::OnTheMap),
        "viste": of(Known::Seen),
        "stimate": of(Known::Estimated),
        "campi": FIELDS,
        "valori": lights.iter().map(|light| row(city, light)).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use rimini_domain::fixtures;
    use rimini_domain::light::{LightSpec, of_the_town};

    use super::*;

    #[test]
    fn every_light_has_a_row_that_says_what_it_is_and_who_says_so() {
        let mut parts = fixtures::district_parts();
        parts.lights.push(
            Light::new(LightSpec {
                kind: LightKind::Flood {
                    towards: -Vec2::X,
                    rise: 60.0,
                    spread: 45.0,
                },
                at: Vec2::new(3.0, 4.0),
                height: 0.25,
                colour: Colour([255, 215, 188]),
                reach: 22.0,
                known: Known::Seen,
            })
            .expect("a floodlight"),
        );
        let city = City::new(parts).expect("a city");
        let lights = of_the_town(&city);
        let table = table(&city, &lights);
        let rows = table["valori"].as_array().expect("rows");
        assert_eq!(rows.len(), lights.len());
        assert!(
            rows.iter()
                .all(|row| row.as_array().map(Vec::len) == Some(FIELDS.len()))
        );
        assert_eq!(table["viste"], json!(1));
        assert!(table["stimate"].as_u64() > Some(0) && table["dalla_mappa"].as_u64() > Some(0));
        let quota = centimetres(city.ground(Vec2::new(3.0, 4.0)) + 0.25);
        assert_eq!(
            rows[0],
            json!([
                "faro", 3.0, 4.0, 0.25, quota, 270.0, 60.0, 45.0, "#ffd7bc", 22.0, "visto"
            ])
        );
        // A lamp on its post looks nowhere, a lantern the way of its wall.
        let kinds =
            |kind: &str| -> Vec<&Value> { rows.iter().filter(|row| row[0] == kind).collect() };
        assert!(kinds("lampione").iter().all(|row| row[5].is_null()));
        assert_ne!(kinds("lanterna").len(), 0);
        assert!(kinds("lanterna").iter().all(|row| row[5].is_number()));
    }
}
