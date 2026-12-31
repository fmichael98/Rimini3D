//! The height of the ground.
//!
//! A lattice of triangles laid over the plan: square cells with a height at
//! every corner, each cell cut in two along the diagonal that runs from its
//! south-east corner to its north-west one. Inside a triangle the ground is
//! the plane through its three corners, so the ground is one surface without
//! steps, and whoever cuts a shape along the lines of the lattice gets pieces
//! that lie flat on it (see `rimini-worldgen`).
//!
//! Heights are metres above the sea. Beyond the lattice the ground goes on
//! at the height of its nearest edge.
//!
//! What is too narrow for the lattice, the quays at the foot of the walls
//! along the water, is told apart ([`crate::quay`]) and takes its place
//! where it is: [`Terrain::height_at`] is the ground one stands on,
//! [`Terrain::lattice_at`] the lattice alone, which the town is laid on.

use glam::Vec2;

use crate::quay::Quay;
use crate::shape::Aabb;

/// No ground on Earth is this far from the level of the sea, in metres.
const HIGHEST: f32 = 9000.0;
/// A lattice of more corners than this is not a town.
const MOST_NODES: usize = 16_000_000;
/// Two crossings closer than this along a stretch, in metres, are one.
const SAME_CROSSING: f32 = 2e-3;

/// Why some numbers are not a terrain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TerrainError {
    /// The cells have no size.
    #[error("the cells of the terrain must be some metres wide")]
    Step,
    /// The corners do not fill a rectangle.
    #[error("the heights of the terrain must fill its columns and rows")]
    Nodes,
    /// A height is not a number, or not one of this planet.
    #[error("a height of the terrain is not a height")]
    Height,
}

/// The ground of a place: how high it is, everywhere.
#[derive(Debug, Clone, PartialEq)]
pub struct Terrain {
    origin: Vec2,
    step: f32,
    columns: usize,
    heights: Vec<f32>,
    quays: Vec<Quay>,
    /// The box around all the quays: most of a town is outside it.
    wharf: Option<Aabb>,
}

impl Default for Terrain {
    fn default() -> Self {
        Self::flat()
    }
}

impl Terrain {
    /// Ground at the level of the sea everywhere.
    pub fn flat() -> Self {
        Self {
            origin: Vec2::ZERO,
            step: 1.0,
            columns: 1,
            heights: vec![0.0],
            quays: Vec::new(),
            wharf: None,
        }
    }

    /// A lattice whose south-west corner is at `origin`, with cells `step`
    /// metres wide and the heights of its corners row after row, from south
    /// to north, each row from west to east.
    pub fn new(
        origin: Vec2,
        step: f32,
        columns: usize,
        heights: Vec<f32>,
    ) -> Result<Self, TerrainError> {
        if !origin.is_finite() || !step.is_finite() || step < 0.1 {
            return Err(TerrainError::Step);
        }
        let whole = columns > 0
            && !heights.is_empty()
            && heights.len() <= MOST_NODES
            && heights.len().is_multiple_of(columns);
        if !whole {
            return Err(TerrainError::Nodes);
        }
        if heights
            .iter()
            .any(|height| !height.is_finite() || height.abs() > HIGHEST)
        {
            return Err(TerrainError::Height);
        }
        Ok(Self {
            origin,
            step,
            columns,
            heights,
            quays: Vec::new(),
            wharf: None,
        })
    }

    /// The same ground with these quays along its water: where two of them
    /// overlap the earlier one counts.
    #[must_use]
    pub fn with_quays(self, quays: Vec<Quay>) -> Self {
        let boxes = quays.iter().map(|quay| quay.outline().bounds());
        let wharf = Aabb::around(boxes.flat_map(|one| [one.min, one.max]));
        Self {
            quays,
            wharf: wharf.map(|wharf| wharf.grown(0.1)),
            ..self
        }
    }

    /// The quays: the ground there is theirs, not the lattice.
    pub fn quays(&self) -> &[Quay] {
        &self.quays
    }

    /// The south-west corner of the lattice.
    pub fn origin(&self) -> Vec2 {
        self.origin
    }

    /// How wide a cell is, in metres.
    pub fn step(&self) -> f32 {
        self.step
    }

    /// Corners from west to east.
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// Corners from south to north.
    pub fn rows(&self) -> usize {
        self.heights.len() / self.columns
    }

    /// The heights of the corners, row after row from the south, each row
    /// from the west.
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// Whether the ground is at one height everywhere.
    pub fn is_flat(&self) -> bool {
        self.heights
            .first()
            .is_none_or(|first| self.heights.iter().all(|height| height == first))
    }

    /// The height of the ground at a point of the plan.
    pub fn height_at(&self, at: Vec2) -> f32 {
        if !self.wharf.is_some_and(|wharf| wharf.contains(at)) {
            return self.lattice_at(at);
        }
        let quay = self.quays.iter().find_map(|quay| quay.height_at(at));
        quay.unwrap_or_else(|| self.lattice_at(at))
    }

    /// A stretch from one point to another, cut where it crosses the lines
    /// of the lattice: the points in order, both ends included. On flat
    /// ground, the two ends alone.
    pub fn along(&self, from: Vec2, to: Vec2) -> Vec<Vec2> {
        let length = from.distance(to);
        if self.is_flat() || !length.is_finite() || length < SAME_CROSSING {
            return vec![from, to];
        }
        let cells = |corners: usize| i32::try_from(corners.saturating_sub(1)).unwrap_or(i32::MAX);
        let (columns, rows) = (cells(self.columns), cells(self.rows()));
        let mut parts: Vec<f32> = Vec::new();
        // Where a quantity that grows evenly along the stretch reaches the
        // lines `origin + index × step`, for the indices the lattice has.
        let mut crossings = |start: f32, end: f32, origin: f32, indices: (i32, i32)| {
            if (end - start).abs() < 1e-6 {
                return;
            }
            let (low, high) = (start.min(end), start.max(end));
            let first = (((low - origin) / self.step).ceil() as i32).max(indices.0);
            let last = (((high - origin) / self.step).floor() as i32).min(indices.1);
            for index in first..=last {
                let line = origin + index as f32 * self.step;
                parts.push((line - start) / (end - start));
            }
        };
        crossings(from.x, to.x, self.origin.x, (0, columns));
        crossings(from.y, to.y, self.origin.y, (0, rows));
        crossings(
            from.x + from.y,
            to.x + to.y,
            self.origin.x + self.origin.y,
            (1, columns.saturating_add(rows) - 1),
        );
        parts.retain(|part| part.is_finite());
        parts.sort_by(f32::total_cmp);
        let mut points = vec![from];
        let mut reached = 0.0;
        for part in parts {
            if (part - reached) * length > SAME_CROSSING && (1.0 - part) * length > SAME_CROSSING {
                points.push(from + (to - from) * part);
                reached = part;
            }
        }
        points.push(to);
        points
    }

    /// The height of the lattice at a point of the plan: the ground of the
    /// town, over the quays as if there were none.
    pub fn lattice_at(&self, at: Vec2) -> f32 {
        let node = |column: usize, row: usize| {
            let column = column.min(self.columns - 1);
            let row = row.min(self.rows() - 1);
            self.heights
                .get(row * self.columns + column)
                .copied()
                .unwrap_or(0.0)
        };
        if !at.is_finite() {
            return node(0, 0);
        }
        let local = (at - self.origin) / self.step;
        let east = local.x.clamp(0.0, (self.columns - 1) as f32);
        let north = local.y.clamp(0.0, (self.rows() - 1) as f32);
        // The last column and row belong to the cell before them.
        let column = (east as usize).min(self.columns.saturating_sub(2));
        let row = (north as usize).min(self.rows().saturating_sub(2));
        let (u, v) = (east - column as f32, north - row as f32);
        let (south_west, south_east) = (node(column, row), node(column + 1, row));
        let (north_west, north_east) = (node(column, row + 1), node(column + 1, row + 1));
        if u + v <= 1.0 {
            south_west + (south_east - south_west) * u + (north_west - south_west) * v
        } else {
            north_east
                + (north_west - north_east) * (1.0 - u)
                + (south_east - north_east) * (1.0 - v)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three columns by two rows, cells of ten metres from (100, 200).
    fn slope() -> Terrain {
        Terrain::new(
            Vec2::new(100.0, 200.0),
            10.0,
            3,
            vec![0.0, 1.0, 2.0, 4.0, 5.0, 9.0],
        )
        .expect("a terrain")
    }

    #[test]
    fn the_ground_passes_through_every_corner() {
        let terrain = slope();
        assert_eq!((terrain.columns(), terrain.rows()), (3, 2));
        for (index, height) in terrain.heights().iter().enumerate() {
            let corner =
                Vec2::new(100.0, 200.0) + Vec2::new((index % 3) as f32, (index / 3) as f32) * 10.0;
            assert!((terrain.height_at(corner) - height).abs() < 1e-5);
        }
    }

    #[test]
    fn each_half_of_a_cell_is_a_plane_and_they_meet_on_the_diagonal() {
        let terrain = slope();
        // The second cell: corners 1, 2 (south) and 5, 9 (north).
        let at = |u: f32, v: f32| terrain.height_at(Vec2::new(110.0 + u * 10.0, 200.0 + v * 10.0));
        // South-west half: the plane through 1, 2 and 5.
        assert!((at(0.25, 0.25) - (1.0 + 0.25 + 1.0)).abs() < 1e-5);
        // North-east half: the plane through 9, 5 and 2.
        assert!((at(0.75, 0.75) - (9.0 - 0.25 * 4.0 - 0.25 * 7.0)).abs() < 1e-5);
        // On the diagonal both say the same: half way between 2 and 5.
        assert!((at(0.5, 0.5) - 3.5).abs() < 1e-5);
        let just = 1e-4;
        assert!((at(0.5 - just, 0.5 - just) - at(0.5 + just, 0.5 + just)).abs() < 1e-2);
        // Along a side of a cell the ground runs straight from corner to corner.
        assert!((at(1.0, 0.5) - 5.5).abs() < 1e-5);
    }

    #[test]
    fn beyond_the_lattice_the_ground_goes_on_level() {
        let terrain = slope();
        assert_eq!(terrain.height_at(Vec2::new(-5000.0, -5000.0)), 0.0);
        assert_eq!(terrain.height_at(Vec2::new(5000.0, 5000.0)), 9.0);
        assert_eq!(terrain.height_at(Vec2::new(5000.0, 200.0)), 2.0);
        assert_eq!(terrain.height_at(Vec2::new(f32::NAN, 0.0)), 0.0);
    }

    #[test]
    fn flat_ground_is_at_the_level_of_the_sea() {
        let flat = Terrain::flat();
        assert!(flat.is_flat() && !slope().is_flat());
        assert_eq!(flat, Terrain::default());
        for at in [Vec2::ZERO, Vec2::new(-300.0, 4.0), Vec2::new(1e6, 1e6)] {
            assert_eq!(flat.height_at(at), 0.0);
        }
    }

    #[test]
    fn numbers_that_are_not_a_terrain_are_refused() {
        let new = |step: f32, columns: usize, heights: Vec<f32>| {
            Terrain::new(Vec2::ZERO, step, columns, heights)
        };
        assert_eq!(new(0.0, 1, vec![0.0]), Err(TerrainError::Step));
        assert_eq!(new(f32::NAN, 1, vec![0.0]), Err(TerrainError::Step));
        assert_eq!(new(5.0, 0, vec![0.0]), Err(TerrainError::Nodes));
        assert_eq!(new(5.0, 2, vec![0.0; 3]), Err(TerrainError::Nodes));
        assert_eq!(new(5.0, 1, Vec::new()), Err(TerrainError::Nodes));
        assert_eq!(new(5.0, 1, vec![f32::INFINITY]), Err(TerrainError::Height));
        assert_eq!(new(5.0, 1, vec![20_000.0]), Err(TerrainError::Height));
        assert!(new(5.0, 2, vec![1.0; 6]).is_ok());
    }
}
