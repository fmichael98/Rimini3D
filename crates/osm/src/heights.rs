//! Heights measured from the air, cell by cell.
//!
//! `scripts/istantanea_regione.py` writes, on a grid of one-metre cells over
//! the town, how high above the ground the first thing an aeroplane sees is:
//! a roof, a tree, a wall (the elevation models of the Region; see
//! `docs/DATI.md`). The grid runs along meridians and parallels, first cell at
//! the north-west corner. Where a building stands, those heights tell its
//! bodies apart: see [`crate::volumes`].

use rimini_domain::geo::LatLon;
use rimini_domain::math::sin_cos;
use serde::Deserialize;

use crate::ImportError;
use crate::raw::opened;

/// Cells narrower than this, in metres, see a roof as it is: a terrace can be
/// told from a pitched roof.
const FINE_CELL: f32 = 1.5;
/// Stands for "nothing measured here" among the decimetres.
const NOTHING: u16 = u16::MAX;
/// A grid larger than this is not the file the script writes.
const MOST_CELLS: usize = 64_000_000;

/// Metres in a degree of latitude.
const METRES_PER_DEGREE: f64 = 111_100.0;
/// How far around a tower the heights are its own, in metres: a laser sees
/// half of its wall in the cells beside it.
const AROUND: f64 = 1.5;

/// Whether a point is inside a ring, or no further than [`AROUND`] from it.
fn is_near(ring: &[(f64, f64)], (x, y): (f64, f64)) -> bool {
    let mut inside = false;
    for (index, a) in ring.iter().enumerate() {
        let b = ring[(index + 1) % ring.len()];
        if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1) {
            inside = !inside;
        }
        let (along, across) = (b.0 - a.0, b.1 - a.1);
        let length = (along * along + across * across).max(1e-9);
        let part = (((x - a.0) * along + (y - a.1) * across) / length).clamp(0.0, 1.0);
        if (x - a.0 - part * along).hypot(y - a.1 - part * across) <= AROUND {
            return true;
        }
    }
    inside
}

#[derive(Debug, Deserialize)]
struct File {
    #[serde(rename = "ovest")]
    west: f64,
    #[serde(rename = "nord")]
    north: f64,
    #[serde(rename = "est")]
    east: f64,
    #[serde(rename = "sud")]
    south: f64,
    #[serde(rename = "colonne")]
    columns: usize,
    #[serde(rename = "righe")]
    rows: usize,
    /// Decimetres above the ground, row after row; `null` where nothing was measured.
    #[serde(rename = "altezze_dm")]
    decimetres: Vec<Option<u16>>,
    /// The surface models the heights come from, finest first.
    #[serde(default, rename = "modelli")]
    models: Vec<Model>,
    /// Which model gave each cell: its place in `modelli`, how many cells in a
    /// row it goes on for, and so on. Missing in the older files.
    #[serde(default, rename = "modello_a_tratti")]
    stretches: Vec<i64>,
}

#[derive(Debug, Deserialize)]
struct Model {
    #[serde(default, rename = "cella_m")]
    cell: Option<f32>,
}

/// What was measured at a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sample {
    /// Height above the ground, in metres.
    pub height: f32,
    /// Whether the survey is fine enough to tell a terrace from a roof.
    pub fine: bool,
}

/// Heights above the ground over an area, one per cell.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Heights {
    west: f64,
    north: f64,
    /// The north-west and the south-east corner.
    corners: (LatLon, LatLon),
    /// Cells per degree, going east and going south.
    per_degree: (f64, f64),
    columns: usize,
    rows: usize,
    decimetres: Vec<u16>,
    fine: Vec<bool>,
}

impl Heights {
    /// Reads the file the script writes, gzipped or not.
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, ImportError> {
        let wrong = |what: &str| ImportError::Measures(format!("heights: {what}"));
        let text = opened(bytes)?;
        let file: File =
            serde_json::from_slice(&text).map_err(|problem| wrong(&problem.to_string()))?;
        let cells = file
            .columns
            .checked_mul(file.rows)
            .filter(|cells| (1..=MOST_CELLS).contains(cells))
            .ok_or_else(|| wrong("a grid of no cells, or of too many"))?;
        if file.decimetres.len() != cells {
            return Err(wrong("as many heights as cells are expected"));
        }
        let corners = [file.west, file.north, file.east, file.south];
        if corners.iter().any(|value| !value.is_finite())
            || file.east <= file.west
            || file.north <= file.south
        {
            return Err(wrong("the corners of the grid are not an area"));
        }
        let corner = |lat: f64, lon: f64| {
            LatLon::new(lat, lon).map_err(|_| wrong("the corners of the grid are not on Earth"))
        };
        let corners = (
            corner(file.north, file.west)?,
            corner(file.south, file.east)?,
        );
        let fine_model: Vec<bool> = file
            .models
            .iter()
            .map(|model| model.cell.is_some_and(|cell| cell < FINE_CELL))
            .collect();
        let mut fine = Vec::with_capacity(cells);
        for stretch in file.stretches.as_chunks::<2>().0 {
            let [model, length] = *stretch;
            let length = usize::try_from(length).map_err(|_| wrong("a stretch of no length"))?;
            let is_fine = usize::try_from(model)
                .ok()
                .and_then(|model| fine_model.get(model).copied())
                .unwrap_or(false);
            if fine.len() + length > cells {
                return Err(wrong("more stretches than cells"));
            }
            fine.resize(fine.len() + length, is_fine);
        }
        // An older file does not say: a single model speaks for every cell.
        let everywhere = fine_model.len() == 1 && fine_model[0];
        fine.resize(cells, everywhere);
        Ok(Self {
            west: file.west,
            north: file.north,
            corners,
            per_degree: (
                file.columns as f64 / (file.east - file.west),
                file.rows as f64 / (file.north - file.south),
            ),
            columns: file.columns,
            rows: file.rows,
            decimetres: file
                .decimetres
                .into_iter()
                .map(|value| value.map_or(NOTHING, |value| value.min(NOTHING - 1)))
                .collect(),
            fine,
        })
    }

    /// Forgets what was measured over an outline and up to a couple of metres
    /// around it: a tower somebody drew on its own is not the top of the
    /// block it rises from.
    pub(crate) fn forget(&mut self, ring: &[LatLon]) {
        let metres = (
            METRES_PER_DEGREE * f64::from(sin_cos(self.north.to_radians() as f32).1),
            METRES_PER_DEGREE,
        );
        let on_the_grid = |place: &LatLon| {
            (
                (place.lon() - self.west) * metres.0,
                (self.north - place.lat()) * metres.1,
            )
        };
        let corners: Vec<(f64, f64)> = ring.iter().map(on_the_grid).collect();
        let step = (metres.0 / self.per_degree.0, metres.1 / self.per_degree.1);
        let span = |along: fn(&(f64, f64)) -> f64, step: f64, most: usize| {
            let low = corners.iter().map(along).fold(f64::INFINITY, f64::min) - AROUND;
            let high = corners.iter().map(along).fold(f64::NEG_INFINITY, f64::max) + AROUND;
            (low / step).max(0.0) as usize..((high / step).max(0.0).ceil() as usize).min(most)
        };
        for row in span(|corner| corner.1, step.1, self.rows) {
            for column in span(|corner| corner.0, step.0, self.columns) {
                let cell = ((column as f64 + 0.5) * step.0, (row as f64 + 0.5) * step.1);
                if is_near(&corners, cell) {
                    self.decimetres[row * self.columns + column] = NOTHING;
                }
            }
        }
    }

    /// What was measured at a place: nothing outside the grid, or where the
    /// surveys have a hole.
    pub(crate) fn at(&self, place: LatLon) -> Option<Sample> {
        let across = ((place.lon() - self.west) * self.per_degree.0).floor();
        let down = ((self.north - place.lat()) * self.per_degree.1).floor();
        if !(across >= 0.0 && down >= 0.0) {
            return None;
        }
        let (across, down) = (across as usize, down as usize);
        if across >= self.columns || down >= self.rows {
            return None;
        }
        self.cell(down * self.columns + across)
    }

    /// How many columns and rows the grid has.
    pub(crate) fn size(&self) -> (usize, usize) {
        (self.columns, self.rows)
    }

    /// The north-west and the south-east corner of the grid.
    pub(crate) fn corners(&self) -> (LatLon, LatLon) {
        self.corners
    }

    /// What was measured on a cell, counted row after row from the
    /// north-west corner.
    pub(crate) fn cell(&self, cell: usize) -> Option<Sample> {
        let decimetres = *self.decimetres.get(cell)?;
        (decimetres != NOTHING).then(|| Sample {
            height: f32::from(decimetres) * 0.1,
            fine: self.fine.get(cell).copied().unwrap_or(false),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(lat: f64, lon: f64) -> LatLon {
        LatLon::new(lat, lon).expect("a place on Earth")
    }

    /// Three columns by two rows: the first row is the northern one.
    const GRID: &str = r#"{"ovest": 12.0, "nord": 44.2, "est": 12.3, "sud": 44.0,
        "colonne": 3, "righe": 2, "passo_m": 1.0,
        "modelli": [{"cella_m": 1.0}, {"cella_m": 2}],
        "modello_a_tratti": [0, 2, 1, 3, -1, 1],
        "altezze_dm": [10, 20, 30, 40, null, 60]}"#;

    #[test]
    fn each_place_gets_the_height_of_its_own_cell() {
        let heights = Heights::parse(GRID.as_bytes()).expect("a grid");
        // North-west corner, then east along the row; then the southern row.
        let north_west = heights.at(place(44.19, 12.01)).expect("measured");
        assert!((north_west.height - 1.0).abs() < 1e-6 && north_west.fine);
        let north_east = heights.at(place(44.11, 12.29)).expect("measured");
        assert!((north_east.height - 3.0).abs() < 1e-6 && !north_east.fine);
        let south_west = heights.at(place(44.01, 12.05)).expect("measured");
        assert!((south_west.height - 4.0).abs() < 1e-6 && !south_west.fine);
        let south_east = heights.at(place(44.05, 12.25)).expect("measured");
        assert!((south_east.height - 6.0).abs() < 1e-6);
    }

    #[test]
    fn holes_and_places_outside_the_grid_have_no_height() {
        let heights = Heights::parse(GRID.as_bytes()).expect("a grid");
        assert_eq!(
            heights.at(place(44.05, 12.15)),
            None,
            "a hole of the survey"
        );
        for (lat, lon) in [(44.21, 12.1), (43.99, 12.1), (44.1, 11.99), (44.1, 12.31)] {
            assert_eq!(heights.at(place(lat, lon)), None, "{lat}, {lon}");
        }
    }

    #[test]
    fn what_was_measured_over_a_tower_on_its_own_is_forgotten() {
        // A sheet of 40 by 40 cells of a metre, all at 30 m.
        let (lat, lon) = (44.06, 12.56);
        let (down, across) = (40.0 / 111_100.0, 40.0 / (111_100.0 * 0.718_6));
        let file = format!(
            r#"{{"ovest": {lon}, "nord": {lat}, "est": {}, "sud": {}, "colonne": 40, "righe": 40,
                "modelli": [{{"cella_m": 1.0}}], "altezze_dm": [{}]}}"#,
            lon + across,
            lat - down,
            vec!["300"; 1600].join(",")
        );
        let mut heights = Heights::parse(file.as_bytes()).expect("a grid");
        let at =
            |east: f64, south: f64| place(lat - down * south / 40.0, lon + across * east / 40.0);
        // A tower five metres wide in the middle of it.
        heights.forget(&[
            at(18.0, 18.0),
            at(23.0, 18.0),
            at(23.0, 23.0),
            at(18.0, 23.0),
        ]);
        assert_eq!(heights.at(at(20.5, 20.5)), None);
        assert_eq!(heights.at(at(24.0, 20.5)), None, "its wall");
        for (east, south) in [(26.0, 20.5), (20.5, 15.0), (2.0, 2.0)] {
            assert!(heights.at(at(east, south)).is_some(), "{east}, {south}");
        }
        // One that is not on the sheet takes nothing away.
        let before = heights.clone();
        heights.forget(&[at(90.0, 90.0), at(95.0, 90.0), at(95.0, 95.0)]);
        assert_eq!(heights, before);
    }

    #[test]
    fn a_file_that_does_not_add_up_is_refused() {
        let short = GRID.replace("[10, 20, 30, 40, null, 60]", "[10, 20, 30]");
        assert!(matches!(
            Heights::parse(short.as_bytes()),
            Err(ImportError::Measures(_))
        ));
        let upside_down = GRID.replace("\"nord\": 44.2", "\"nord\": 43.0");
        assert!(matches!(
            Heights::parse(upside_down.as_bytes()),
            Err(ImportError::Measures(_))
        ));
        assert!(matches!(
            Heights::parse(b"not a grid"),
            Err(ImportError::Measures(_) | ImportError::Format(_))
        ));
    }

    #[test]
    fn an_older_file_with_one_fine_model_is_fine_everywhere() {
        let older = GRID
            .replace("\"modello_a_tratti\": [0, 2, 1, 3, -1, 1],", "")
            .replace(", {\"cella_m\": 2}", "");
        let heights = Heights::parse(older.as_bytes()).expect("a grid");
        assert!(heights.at(place(44.01, 12.05)).expect("measured").fine);
    }
}
