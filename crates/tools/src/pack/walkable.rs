//! What it takes to walk the city and to bump into it without reading a
//! single triangle: the ground, what stops a body, what carries one above
//! the ground, the water, where one can stand.
//!
//! The contract of these data (what each means, what is promised of them) is
//! `docs/CAMMINABILITA.md`; here it is written as plain JSON, numbers in
//! metres, for any engine to read. Two things are said in the words of
//! JSON: a height without end is `null`, and the map of where one can stand
//! is made of rows of characters. The fields are in `docs/PACCHETTO.md`.

use glam::Vec2;
use rimini_domain::city::{AreaKind, City, RESCUE_DEPTH};
use rimini_domain::floor::{Against, Datum, Floor, Obstacle, Under};
use rimini_domain::matter::Matter;
use rimini_domain::walk;
use serde_json::{Value, json};

use crate::web::quays;

/// Side of the cells of the map of where one can stand, in metres.
const STANDING_CELL: f32 = 2.0;

/// Bit of an obstacle: one can stand on both of its sides.
const BOTH_SIDES: u8 = 1;
/// Bit of an obstacle: it is the side of a floor, and stops the feet only.
const FEET_ONLY: u8 = 2;
/// Bit of an obstacle: its foot and its top are above the sea, and not
/// above the ground under whoever comes against it.
const ABOVE_THE_SEA: u8 = 4;

/// The names of the numbers of an obstacle, in the order they are written.
const OBSTACLE_FIELDS: [&str; 10] = [
    "ax", "ay", "bx", "by", "nx", "ny", "piede", "cima", "bit", "materia",
];

/// A length in metres, to a tenth of a millimetre: short to write, and more
/// than the map knows. What has no end is `null`.
fn metres(length: f32) -> Value {
    if length.is_finite() {
        json!((f64::from(length) * 10_000.0).round() / 10_000.0)
    } else {
        Value::Null
    }
}

/// The points of an outline as `[east, north, east, north, …]`, to the
/// centimetre.
fn outline(points: &[Vec2]) -> Vec<f64> {
    points
        .iter()
        .flat_map(|point| [point.x, point.y])
        .map(|length| (f64::from(length) * 100.0).round() / 100.0)
        .collect()
}

/// The lattice of the terrain, as the nucleus has it: the heights of its
/// corners row after row from the south-west.
fn terrain(city: &City) -> Value {
    let terrain = city.terrain();
    json!({
        "x": terrain.origin().x,
        "y": terrain.origin().y,
        "lato": terrain.step(),
        "colonne": terrain.columns(),
        "righe": terrain.rows(),
        "quote": terrain.heights().iter().copied().map(metres).collect::<Vec<_>>(),
        "banchine": quays(terrain).into_iter().map(|quay| {
            quay.into_iter().map(metres).collect::<Vec<_>>()
        }).collect::<Vec<_>>(),
    })
}

/// One obstacle as its row of numbers ([`OBSTACLE_FIELDS`]). A foot of
/// `null` is "from the ground down", a top of `null` "nobody gets over it".
fn obstacle(wall: &Obstacle) -> Value {
    let mut bits = 0;
    if wall.two_sided {
        bits |= BOTH_SIDES;
    }
    if wall.against == Against::Feet {
        bits |= FEET_ONLY;
    }
    if wall.datum == Datum::Sea {
        bits |= ABOVE_THE_SEA;
    }
    let matter = Matter::ALL.iter().position(|known| *known == wall.matter);
    json!([
        metres(wall.a.x),
        metres(wall.a.y),
        metres(wall.b.x),
        metres(wall.b.y),
        metres(wall.normal.x),
        metres(wall.normal.y),
        metres(wall.reach.foot()),
        metres(wall.reach.top()),
        bits,
        matter,
    ])
}

/// A floor: what carries a body and is not the ground (a step, a landing,
/// the pavement of a portico).
fn floor(floor: &Floor) -> Value {
    let under = match floor.under() {
        Under::Solid => Value::Null,
        Under::Open(below) => metres(below),
    };
    json!({
        "contorno": outline(floor.outline().points()),
        "quota": metres(floor.height()),
        "sotto": under,
        "materia": floor.matter().slug(),
    })
}

/// The stretches of water: outline, islands, and the level of the surface
/// above the sea where somebody measured it.
fn water(city: &City) -> Vec<Value> {
    city.areas()
        .iter()
        .filter(|area| area.kind() == AreaKind::Water)
        .map(|area| {
            let islands: Vec<Vec<f64>> = area
                .holes()
                .iter()
                .map(|hole| outline(hole.points()))
                .collect();
            json!({
                "nome": area.name(),
                "contorno": outline(area.outline().points()),
                "isole": islands,
                "livello": area.level().map(metres),
            })
        })
        .collect()
}

/// Where a body can stand, asked to the city cell by cell: one row of
/// characters for every row of cells from the south, `1` where the middle
/// of the cell is free.
fn standing(city: &City) -> Value {
    let bounds = city.bounds();
    let cells = |metres: f32| (metres / STANDING_CELL).ceil().max(1.0) as usize;
    let (columns, rows) = (
        cells(bounds.max.x - bounds.min.x),
        cells(bounds.max.y - bounds.min.y),
    );
    let free: Vec<String> = (0..rows)
        .map(|row| {
            (0..columns)
                .map(|column| {
                    let middle = Vec2::new(column as f32 + 0.5, row as f32 + 0.5);
                    let here = bounds.min + middle * STANDING_CELL;
                    if city.is_free(here, walk::BODY_RADIUS) {
                        '1'
                    } else {
                        '0'
                    }
                })
                .collect()
        })
        .collect();
    json!({
        "x": bounds.min.x,
        "y": bounds.min.y,
        "lato": STANDING_CELL,
        "colonne": columns,
        "righe": rows,
        "raggio": walk::BODY_RADIUS,
        "celle": free,
    })
}

/// Everything about walking, as one JSON document.
pub(crate) fn walkable(city: &City, format: u32) -> Value {
    let walls: Vec<Value> = city.obstacles().iter().map(obstacle).collect();
    json!({
        "formato": format,
        "nome": city.name(),
        "terreno": terrain(city),
        "materie": Matter::ALL.map(Matter::slug),
        "ostacoli": {
            "campi": OBSTACLE_FIELDS,
            "quanti": walls.len(),
            "soccorso": RESCUE_DEPTH,
            "valori": walls,
        },
        "pavimenti": city.floors().iter().map(floor).collect::<Vec<_>>(),
        "acqua": water(city),
        "liberi": standing(city),
        "passo": crate::web::walking(),
    })
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures;

    use super::*;

    #[test]
    fn the_ground_the_walls_and_the_standing_room_are_those_of_the_city() {
        let city = City::new(fixtures::hilly_district_parts()).expect("a city");
        let json = walkable(&city, 7);
        assert_eq!(json["formato"], 7);

        // The lattice of the terrain, corner for corner, to the millimetre.
        let terrain = city.terrain();
        let lattice = &json["terreno"];
        assert_eq!(lattice["colonne"], terrain.columns());
        assert_eq!(lattice["righe"], terrain.rows());
        assert_eq!(lattice["lato"], json!(terrain.step()));
        let heights = lattice["quote"].as_array().expect("heights");
        assert_eq!(heights.len(), terrain.heights().len());
        assert!(!terrain.is_flat());
        for (written, height) in heights.iter().zip(terrain.heights()) {
            let written = written.as_f64().expect("a number");
            assert!(
                (written - f64::from(*height)).abs() <= 0.000_051,
                "{height}"
            );
        }

        // The matters an obstacle or a floor may name, by their place.
        let matters = json["materie"].as_array().expect("matters");
        assert_eq!(matters.len(), Matter::ALL.len());
        assert_eq!(matters[2], "stone");

        // Where one can stand is what the city says, cell by cell.
        let free = &json["liberi"];
        let rows = free["celle"].as_array().expect("rows");
        assert_eq!(free["righe"], rows.len());
        let (mut open, mut closed) = (0, 0);
        for (row, cells) in rows.iter().enumerate() {
            let cells = cells.as_str().expect("a row");
            assert_eq!(free["colonne"], cells.len());
            for (column, cell) in cells.chars().enumerate() {
                let middle = Vec2::new(column as f32 + 0.5, row as f32 + 0.5);
                let here = city.bounds().min + middle * STANDING_CELL;
                assert_eq!(cell == '1', city.is_free(here, walk::BODY_RADIUS));
                open += usize::from(cell == '1');
                closed += usize::from(cell == '0');
            }
        }
        assert!(open > 0 && closed > 0);
        assert_eq!(json["passo"]["raggio"], json!(walk::BODY_RADIUS));
    }

    #[test]
    fn every_obstacle_and_every_floor_is_written_as_the_contract_says() {
        // The town with porticoes, steps, a bridge: feet, tops and floors of every kind.
        let mut kinds = std::collections::BTreeSet::new();
        for parts in [fixtures::hilly_district_parts(), fixtures::district_parts()] {
            let city = City::new(parts).expect("a city");
            let json = walkable(&city, 1);
            let walls = json["ostacoli"]["valori"].as_array().expect("walls");
            assert_eq!(json["ostacoli"]["campi"], json!(OBSTACLE_FIELDS));
            assert_eq!(walls.len(), city.obstacles().len());
            assert_eq!(json["ostacoli"]["quanti"], walls.len());
            assert_eq!(json["ostacoli"]["soccorso"], json!(RESCUE_DEPTH));
            assert!(walls.len() > 20);
            for (row, wall) in walls.iter().zip(city.obstacles()) {
                let row = row.as_array().expect("a row");
                assert_eq!(row.len(), OBSTACLE_FIELDS.len());
                let number = |field: usize| row[field].as_f64().expect("a number") as f32;
                let near = |field: usize, value: f32| (number(field) - value).abs() < 1e-3;
                assert!(near(0, wall.a.x) && near(1, wall.a.y));
                assert!(near(2, wall.b.x) && near(3, wall.b.y));
                assert!(near(4, wall.normal.x) && near(5, wall.normal.y));
                // Without end is `null`, and nothing else is.
                for (field, height) in [(6, wall.reach.foot()), (7, wall.reach.top())] {
                    assert_eq!(row[field].is_null(), height.is_infinite());
                    assert!(row[field].is_null() || near(field, height));
                }
                let bits = row[8].as_u64().expect("bits");
                assert_eq!(bits & 1 != 0, wall.two_sided);
                assert_eq!(bits & 2 != 0, wall.against == Against::Feet);
                assert_eq!(bits & 4 != 0, wall.datum == Datum::Sea);
                assert!(bits < 8);
                let matter = row[9].as_u64().expect("a matter") as usize;
                assert_eq!(json["materie"][matter], wall.matter.slug());
                kinds.insert(bits);
            }
            let floors = json["pavimenti"].as_array().expect("floors");
            assert_eq!(floors.len(), city.floors().len());
            for (written, floor) in floors.iter().zip(city.floors()) {
                let height = written["quota"].as_f64().expect("a height") as f32;
                assert!((height - floor.height()).abs() < 1e-3);
                assert_eq!(
                    written["sotto"].is_null(),
                    matches!(floor.under(), Under::Solid)
                );
                assert_eq!(written["materia"], floor.matter().slug());
                let points = written["contorno"].as_array().expect("an outline");
                assert_eq!(points.len(), floor.outline().points().len() * 2);
            }
        }
        // Walls on the ground seen from one side and from two, and what is built level.
        assert!(kinds.contains(&0) || kinds.contains(&4), "{kinds:?}");
        assert!(kinds.contains(&1) || kinds.contains(&5), "{kinds:?}");
    }

    #[test]
    fn water_comes_with_its_outline_and_what_is_not_a_number_is_left_blank() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        let json = walkable(&city, 1);
        let wet = city
            .areas()
            .iter()
            .filter(|area| area.kind() == AreaKind::Water)
            .count();
        let water = json["acqua"].as_array().expect("water");
        assert_eq!(water.len(), wet);
        for stretch in water {
            let points = stretch["contorno"].as_array().expect("an outline");
            assert!(points.len() >= 6 && points.len().is_multiple_of(2));
        }
        // Flat ground is a lattice of one corner at the level of the sea.
        assert_eq!(json["terreno"]["quote"], json!([0.0]));
        assert_eq!(metres(f32::INFINITY), Value::Null);
        assert_eq!(metres(1.234_56), json!(1.2346));
        assert_eq!(outline(&[Vec2::new(1.004, -2.006)]), vec![1.0, -2.01]);
    }
}
