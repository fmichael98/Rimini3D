//! What stands on the roofs, thing by thing: where it is, how large, and
//! whether somebody saw it there or it was put where one usually is. The
//! geometry is in the city like any other; this table is for whoever must
//! tell a fact of the town from a guess.

use rimini_domain::city::{Building, City};
use rimini_domain::on_roof::{Known, OnRoof};
use serde_json::{Value, json};

/// The fields of a row, in order.
const FIELDS: [&str; 8] = [
    "cosa", "x", "y", "largo", "profondo", "alto", "bussola", "da",
];

/// A number to the centimetre.
fn centimetres(length: f32) -> f64 {
    (f64::from(length) * 100.0).round() / 100.0
}

fn row(thing: &OnRoof) -> Value {
    let towards = thing.towards();
    let bearing = towards.x.atan2(towards.y).to_degrees().rem_euclid(360.0);
    json!([
        thing.kind().slug(),
        centimetres(thing.at().x),
        centimetres(thing.at().y),
        centimetres(thing.wide()),
        centimetres(thing.deep()),
        centimetres(thing.kind().rises()),
        f64::from(bearing.round()),
        match thing.known() {
            Known::Seen => "visto",
            Known::Estimated => "stimato",
        },
    ])
}

/// The table, as one JSON document.
pub(super) fn table(city: &City, format: u32) -> Value {
    let things = || city.buildings().iter().flat_map(Building::on_roof);
    let seen = things()
        .filter(|thing| thing.known() == Known::Seen)
        .count();
    let rows: Vec<Value> = things().map(row).collect();
    json!({
        "formato": format,
        "visti": seen,
        "stimati": rows.len() - seen,
        "campi": FIELDS,
        "valori": rows,
    })
}
