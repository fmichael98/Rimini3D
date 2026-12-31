//! One roof over the pieces a passage leaves of a building.
//!
//! An arcade or a gateway cuts the ground floor; the roof goes on over it.
//! Each piece is built on its own, so each lays its own part of the roof of
//! the whole: the same slopes, cut where the piece ends.

use glam::Vec2;
use rimini_domain::city::Building;
use rimini_domain::shape::distance_to_segment;

use super::{EAVES_BOX, OVERHANG, STEPS, eaves, lifted, tiled};
use crate::building::Style;
use crate::mesh::{Chunk, Surface, Tint, shade};
use crate::plan::{Region, difference, grown, intersection, overhung, region_of};

/// A point this far inside the whole, in metres, is not on its walls.
const INSIDE: f32 = 0.3;

/// What a piece shares its roof with.
pub(super) struct Shared {
    /// The footprint of the whole building.
    whole: Region,
    /// What of it the other pieces cover.
    pub(super) others: Vec<Region>,
}

/// Whether a point of the walls of a piece is where it was cut from the rest.
pub(super) fn is_seam(building: &Building, point: Vec2) -> bool {
    building.part_of().is_some_and(|whole| {
        whole.outline().contains(point)
            && whole.outline().distance_to_edge(point) > INSIDE
            && whole
                .yards()
                .iter()
                .all(|yard| !yard.contains(point) && yard.distance_to_edge(point) > INSIDE)
    })
}

impl Shared {
    /// What a building shares its roof with, if a passage was cut through it.
    pub(super) fn of(building: &Building) -> Option<Self> {
        let whole = building.part_of()?;
        let whole = region_of(whole.outline(), whole.yards());
        let own = region_of(building.outline(), building.courtyards());
        let others = difference(core::slice::from_ref(&whole), &[own]);
        Some(Self { whole, others })
    }

    /// The slopes that rise from every side of the whole, as far as they are
    /// over the piece.
    pub(super) fn hipped(
        &self,
        building: &Building,
        footprint: &Region,
        pitch: f32,
        style: &Style,
        tiles: Tint,
        chunk: &mut Chunk,
    ) -> Option<()> {
        let own = difference(
            &overhung(core::slice::from_ref(footprint), OVERHANG),
            &self.others,
        );
        let edge = building.eaves() - pitch * OVERHANG;
        let mut outer = overhung(core::slice::from_ref(&self.whole), OVERHANG);
        let around = intersection(&outer, &own);
        if around.is_empty() {
            return None;
        }
        let deepest = building
            .roof_height()
            .map_or(f32::INFINITY, |rise| rise.max(0.3) / pitch + OVERHANG);
        let mesh = chunk.surface(Surface::RoofTiles);
        let mut depth = 0.0;
        while !outer.is_empty() && depth < deepest {
            // Finer steps than a whole roof has: here nothing looks for the
            // place where the slopes meet, the last step just stops short.
            let step = (STEPS.0 * 0.5).min(deepest - depth);
            let inner = grown(&outer, -step);
            let low = edge + pitch * depth;
            // A corner made by the cut is neither low nor high: it is as
            // high as it is far from the edge the slope rises from.
            let height = |point: Vec2| low + pitch * from_the_edge(&outer, point).min(step);
            lifted(
                &intersection(&difference(&outer, &inner), &own),
                height,
                |corners| tiled(mesh, corners, tiles),
            );
            depth += step;
            outer = inner;
        }
        let top = edge + pitch * depth;
        lifted(
            &intersection(&outer, &own),
            |_| top,
            |corners| tiled(mesh, corners, tiles),
        );
        eaves(
            footprint,
            &around,
            edge - EAVES_BOX,
            |_| edge,
            (Surface::Wood, shade(style.trim_tint, 0.75)),
            chunk,
        );
        Some(())
    }
}

/// How far a point is from the nearest side of some regions.
fn from_the_edge(regions: &[Region], point: Vec2) -> f32 {
    let mut nearest = f32::INFINITY;
    for ring in regions.iter().flatten() {
        for (index, a) in ring.iter().enumerate() {
            let b = ring[(index + 1) % ring.len()];
            nearest = nearest.min(distance_to_segment(
                point,
                Vec2::from_array(*a),
                Vec2::from_array(b),
            ));
        }
    }
    nearest
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingKind, BuildingSpec, ElementId, ROOF_PITCH, RoofShape};
    use rimini_domain::shape::Polygon;
    use rimini_domain::whole::Whole;

    use super::*;
    use crate::building::Fronts;

    fn rectangle(west: f32, south: f32, east: f32, north: f32) -> Vec<Vec2> {
        [(west, south), (east, south), (east, north), (west, north)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec()
    }

    /// The tiles over a building 20 x 10 m cut lengthwise by an arcade 3 m
    /// deep: (plan, height) of every corner, piece by piece.
    fn cut(shape: Option<RoofShape>) -> [Vec<Vec<(Vec2, f32)>>; 2] {
        let whole = Polygon::new(rectangle(0.0, 0.0, 20.0, 10.0)).expect("a palace");
        [(0.0, 3.0), (3.0, 10.0)].map(|(south, north)| {
            let mut spec = BuildingSpec::new(
                ElementId(7),
                rectangle(0.0, south, 20.0, north),
                BuildingKind::House,
            );
            spec.eaves = Some(9.0);
            spec.roof = shape;
            spec.part_of = Some(Whole::new(ElementId(1), whole.clone()));
            let piece = Building::new(spec).expect("a piece");
            let fronts = Fronts {
                longest_free: Some(Vec2::Y),
                built_against: 0.4,
            };
            let mut chunk = Chunk::default();
            super::super::roof(&piece, fronts, &Style::of(&piece), &mut chunk);
            chunk
                .surfaces()
                .filter(|(surface, _)| *surface == Surface::RoofTiles)
                .flat_map(|(_, mesh)| {
                    mesh.indices.as_chunks::<3>().0.iter().map(|triangle| {
                        triangle
                            .map(|index| mesh.positions[index as usize])
                            .map(|[x, up, south]| (Vec2::new(x, -south), up))
                            .to_vec()
                    })
                })
                .collect()
        })
    }

    #[test]
    fn the_pieces_a_passage_leaves_are_under_one_roof() {
        for shape in [None, Some(RoofShape::Gabled)] {
            let mut covered = 0.0;
            for triangles in cut(shape) {
                for triangle in &triangles {
                    let [a, b, c] = [triangle[0], triangle[1], triangle[2]];
                    covered += (b.0 - a.0).perp_dot(c.0 - a.0).abs() * 0.5;
                    for (point, up) in triangle {
                        // The slope from the long wall, or from the short
                        // one where that is nearer and the roof is hipped.
                        let across = point.y.min(10.0 - point.y);
                        let along = point.x.min(20.0 - point.x);
                        let from_the_wall = if shape.is_none() {
                            across.min(along)
                        } else {
                            across
                        };
                        let expected = 9.0 + ROOF_PITCH * from_the_wall;
                        assert!(
                            (up - expected).abs() < 0.25,
                            "{shape:?} at {point}: {up}, not {expected}"
                        );
                    }
                }
            }
            // Once over everything, overhang and all (but for the hand of
            // overhang each piece has round the corner of the other).
            let whole = (20.0 + 2.0 * OVERHANG) * (10.0 + 2.0 * OVERHANG);
            assert!((covered - whole).abs() < 0.9, "{covered} of {whole}");
        }
    }
}
