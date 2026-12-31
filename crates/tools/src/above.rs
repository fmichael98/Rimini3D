//! The city seen from above, for the scripts that compare it with what the
//! Region measured from the air:
//!
//! * `edifici.json`: every building as it is built (the bodies of a block
//!   one by one), with its outline in latitude and longitude, its eaves and
//!   the shape of its roof. `scripts/tetti_dal_laser.py` measures a roof on
//!   each of them.
//! * `modello.json.gz`: how high the top of the generated world is over each
//!   square metre, and how high the ground under it. `scripts/controllo_modello.py`
//!   compares it with the surface model of the Region, building by building.

use std::io::Write as _;
use std::path::Path;

use flate2::Compression;
use flate2::write::GzEncoder;
use glam::Vec2;
use rimini_domain::city::{Building, City, HeightSource, RoofShape};
use rimini_domain::matter::Matter;
use rimini_materials::Surface;
use rimini_worldgen::World;

/// Side of a cell of the grid, in metres.
const STEP: f32 = 1.0;
/// Stands for "nothing here" among the decimetres.
const NOTHING: i32 = i32::MIN;

/// The highest thing the world has over the middle of each cell of a grid
/// laid over the city, in metres above the sea; `None` where there is
/// nothing. Rows go south from the north side, columns east from the west.
pub(crate) struct Tops {
    /// Columns of the grid.
    pub columns: usize,
    /// Rows of the grid.
    pub rows: usize,
    /// The north-west corner, on the plan.
    pub corner: Vec2,
    /// One height per cell, row after row.
    pub heights: Vec<Option<f32>>,
}

impl Tops {
    /// Looks at the world from above. Leaves and water are not looked at: a
    /// tree over a roof would pass for the roof.
    pub(crate) fn of(city: &City, world: &World) -> Self {
        let bounds = city.bounds();
        let size = bounds.size();
        let columns = (size.x / STEP).ceil().max(1.0) as usize;
        let rows = (size.y / STEP).ceil().max(1.0) as usize;
        let corner = Vec2::new(bounds.min.x, bounds.max.y);
        let mut heights = vec![None; columns * rows];
        for (_, chunk) in world.chunks() {
            for (surface, matter, mesh) in chunk.pieces() {
                if matches!(matter, Matter::Foliage | Matter::Water)
                    || matches!(
                        surface,
                        Surface::Bark
                            | Surface::PaleBark
                            | Surface::Stains
                            | Surface::Shallows
                            | Surface::Lettering
                            | Surface::LitLettering
                    )
                {
                    continue;
                }
                for corners in mesh.indices.as_chunks::<3>().0 {
                    let triangle = corners.map(|index| mesh.positions.get(index as usize).copied());
                    if let [Some(a), Some(b), Some(c)] = triangle {
                        cover(&mut heights, (columns, rows), corner, [a, b, c]);
                    }
                }
            }
        }
        Self {
            columns,
            rows,
            corner,
            heights,
        }
    }
}

/// Raises the cells whose middle is under a triangle to the height of the
/// triangle there.
fn cover(
    heights: &mut [Option<f32>],
    (columns, rows): (usize, usize),
    corner: Vec2,
    triangle: [[f32; 3]; 3],
) {
    // On the grid: x east from the corner, y south from it, in cells.
    let [a, b, c] = triangle.map(|[x, up, south]| {
        (
            Vec2::new((x - corner.x) / STEP, (south + corner.y) / STEP),
            up,
        )
    });
    let area = (b.0 - a.0).perp_dot(c.0 - a.0);
    if area.abs() < 1e-9 {
        // Seen from above it is a line: a wall.
        return;
    }
    let low = a.0.min(b.0).min(c.0);
    let high = a.0.max(b.0).max(c.0);
    // The cells whose middle may be under it, along one side of the grid.
    let span = |low: f32, high: f32, most: usize| {
        let first = (low - 0.5).ceil().max(0.0);
        let last = (high - 0.5).floor().min(most as f32 - 1.0);
        (last >= first).then_some(first as usize..=last as usize)
    };
    let (Some(across), Some(down)) = (span(low.x, high.x, columns), span(low.y, high.y, rows))
    else {
        return;
    };
    for row in down {
        for column in across.clone() {
            let point = Vec2::new(column as f32 + 0.5, row as f32 + 0.5);
            // How much of each corner the point is made of.
            let wa = (b.0 - point).perp_dot(c.0 - point) / area;
            let wb = (c.0 - point).perp_dot(a.0 - point) / area;
            let wc = 1.0 - wa - wb;
            if wa < -1e-4 || wb < -1e-4 || wc < -1e-4 {
                continue;
            }
            let up = wa * a.1 + wb * b.1 + wc * c.1;
            if let Some(cell) = heights.get_mut(row * columns + column)
                && cell.is_none_or(|known| up > known)
            {
                *cell = Some(up);
            }
        }
    }
}

fn shape_name(shape: Option<RoofShape>) -> &'static str {
    match shape {
        None => "",
        Some(RoofShape::Flat) => "flat",
        Some(RoofShape::Lean) => "skillion",
        Some(RoofShape::Gabled) => "gabled",
        Some(RoofShape::Hipped) => "hipped",
        Some(RoofShape::Pyramidal) => "pyramidal",
    }
}

/// One building, as the scripts read it.
fn told(city: &City, building: &Building) -> serde_json::Value {
    let geo = |ring: &[Vec2]| -> Vec<[f64; 2]> {
        ring.iter()
            .map(|point| {
                let place = city.projection().to_geo(*point);
                // To the centimetre.
                [
                    (place.lat() * 1e7).round() / 1e7,
                    (place.lon() * 1e7).round() / 1e7,
                ]
            })
            .collect()
    };
    let ground = city.ground(building.outline().centroid());
    serde_json::json!({
        "id": building.id().to_string().replace(' ', "/"),
        "nome": building.name().unwrap_or(""),
        "contorno": geo(building.outline().points()),
        "cortili": building.courtyards().iter().map(|yard| geo(yard.points())).collect::<Vec<_>>(),
        "gronda": (f64::from(building.eaves()) * 100.0).round() / 100.0,
        "suolo": (f64::from(ground) * 100.0).round() / 100.0,
        "piani": building.levels(),
        "tetto": shape_name(building.roof()),
        "tetto_misurato": building.roof_survey().is_some(),
        "altezza": match building.height_source() {
            HeightSource::Measured => "misurata",
            HeightSource::FromLevels => "dai piani",
            HeightSource::Estimated => "stimata",
        },
    })
}

/// Writes the two files into a folder (created if missing).
pub(crate) fn write(city: &City, output: &Path) -> Result<(), String> {
    let wrong = |path: &Path, error: &dyn core::fmt::Display| {
        format!("cannot write {}: {error}", path.display())
    };
    std::fs::create_dir_all(output).map_err(|error| wrong(output, &error))?;
    let buildings = output.join("edifici.json");
    let listed: Vec<serde_json::Value> = city
        .buildings()
        .iter()
        .map(|building| told(city, building))
        .collect();
    let text = serde_json::to_string(&serde_json::json!({ "edifici": listed }))
        .map_err(|error| wrong(&buildings, &error))?;
    std::fs::write(&buildings, text).map_err(|error| wrong(&buildings, &error))?;

    let world = rimini_worldgen::build(city);
    let tops = Tops::of(city, &world);
    let north_west = city.projection().to_geo(tops.corner);
    let south_east = city
        .projection()
        .to_geo(tops.corner + Vec2::new(tops.columns as f32, -(tops.rows as f32)) * STEP);
    let decimetres =
        |height: Option<f32>| height.map_or(NOTHING, |height| (height * 10.0).round() as i32);
    let mut top = Vec::with_capacity(tops.heights.len());
    let mut ground = Vec::with_capacity(tops.heights.len());
    for (cell, height) in tops.heights.iter().enumerate() {
        let middle = tops.corner
            + Vec2::new(
                (cell % tops.columns) as f32 + 0.5,
                -((cell / tops.columns) as f32 + 0.5),
            ) * STEP;
        top.push(decimetres(*height));
        ground.push(decimetres(Some(city.ground(middle))));
    }
    let numbers = |values: &[i32]| -> String {
        let mut text = String::with_capacity(values.len() * 4);
        for (index, value) in values.iter().enumerate() {
            if index > 0 {
                text.push(',');
            }
            if *value == NOTHING {
                text.push_str("null");
            } else {
                text.push_str(&value.to_string());
            }
        }
        text
    };
    let body = format!(
        "{{\"prodotto\":\"il mondo generato visto dall'alto: quota sul mare di ciò che sta più in alto sopra ogni cella (senza chiome né acqua) e del suolo del gioco\",\"nord\":{},\"ovest\":{},\"sud\":{},\"est\":{},\"colonne\":{},\"righe\":{},\"passo_m\":{STEP},\"cima_dm\":[{}],\"suolo_dm\":[{}]}}",
        north_west.lat(),
        north_west.lon(),
        south_east.lat(),
        south_east.lon(),
        tops.columns,
        tops.rows,
        numbers(&top),
        numbers(&ground),
    );
    let model = output.join("modello.json.gz");
    let file = std::fs::File::create(&model).map_err(|error| wrong(&model, &error))?;
    let mut packed = GzEncoder::new(file, Compression::default());
    packed
        .write_all(body.as_bytes())
        .map_err(|error| wrong(&model, &error))?;
    packed.finish().map_err(|error| wrong(&model, &error))?;
    println!(
        "{}: {} edifici in {}, {} x {} celle in {}",
        city.name(),
        city.buildings().len(),
        buildings.display(),
        tops.columns,
        tops.rows,
        model.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures;

    use super::*;

    #[test]
    fn a_cell_under_a_roof_is_as_high_as_the_roof_and_a_wall_covers_nothing() {
        let mut heights = vec![None; 16];
        // A slope over the whole grid: 10 m along its west side, 14 m along the east one.
        let corner = Vec2::new(100.0, 50.0);
        let at = |east: f32, south: f32, up: f32| [corner.x + east, up, -corner.y + south];
        cover(
            &mut heights,
            (4, 4),
            corner,
            [at(0.0, 0.0, 10.0), at(4.0, 0.0, 14.0), at(4.0, 4.0, 14.0)],
        );
        cover(
            &mut heights,
            (4, 4),
            corner,
            [at(0.0, 0.0, 10.0), at(4.0, 4.0, 14.0), at(0.0, 4.0, 10.0)],
        );
        for (cell, height) in heights.iter().enumerate() {
            let expected = 10.0 + (cell % 4) as f32 + 0.5;
            assert!(
                height.is_some_and(|height| (height - expected).abs() < 1e-3),
                "cell {cell}: {height:?}"
            );
        }
        // Something lower under it changes nothing; a wall, seen from above, is a line.
        cover(
            &mut heights,
            (4, 4),
            corner,
            [at(0.0, 0.0, 3.0), at(4.0, 0.0, 3.0), at(4.0, 4.0, 3.0)],
        );
        cover(
            &mut heights,
            (4, 4),
            corner,
            [at(1.0, 0.0, 0.0), at(1.0, 4.0, 0.0), at(1.0, 4.0, 30.0)],
        );
        assert!(heights[0].is_some_and(|height| (height - 10.5).abs() < 1e-3));
        // A triangle off the grid is no trouble.
        cover(
            &mut heights,
            (4, 4),
            corner,
            [
                at(-9.0, -9.0, 99.0),
                at(-7.0, -9.0, 99.0),
                at(-7.0, -7.0, 99.0),
            ],
        );
        assert!(heights.iter().flatten().all(|height| *height < 15.0));
    }

    #[test]
    fn over_every_building_of_the_test_district_the_world_is_as_high_as_its_roof() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        let world = rimini_worldgen::build(&city);
        let tops = Tops::of(&city, &world);
        let mut looked_at = 0;
        for building in city.buildings() {
            let middle = building.outline().interior_point();
            if !building.covers(middle) || building.base() > 0.0 {
                continue;
            }
            let column = ((middle.x - tops.corner.x) / STEP) as usize;
            let row = ((tops.corner.y - middle.y) / STEP) as usize;
            let Some(Some(top)) = tops.heights.get(row * tops.columns + column) else {
                continue;
            };
            let above = top - city.ground(middle);
            // Never below the eaves (less a terrace's sunk deck), never a spire above them.
            assert!(
                above > building.eaves() - 0.5 && above < building.eaves() + 40.0,
                "{}: {above} vs eaves {}",
                building.id(),
                building.eaves()
            );
            looked_at += 1;
        }
        assert!(looked_at > 10, "{looked_at}");
    }
}
