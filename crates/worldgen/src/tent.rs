//! The tents over the tables of a café: cloth on thin legs, that goes up to a
//! point in the middle, with a strip that hangs all around.
//!
//! A roof on posts that somebody saw rise to a point is one of these: tiles
//! are never laid that way on four poles.

use glam::{Vec2, Vec3};
use rimini_domain::city::{Building, BuildingKind, Colour, RoofShape};
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::stops;

use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};

/// How far its point is over its hem, where nobody measured it, in metres.
const RISE: f32 = 0.8;
/// The strip that hangs from its hem, in metres.
const STRIP: f32 = 0.22;
/// How much of the rise the cloth has lost half way up: it hangs a little.
const SLACK: f32 = 0.09;
/// The cloth nobody saw the colour of: cream.
const CREAM: Colour = Colour([232, 226, 210]);
/// Its legs: painted aluminium.
const LEGS: Tint = [0.2, 0.2, 0.21, 1.0];

/// Whether a building is a tent.
pub(crate) fn is_one(building: &Building) -> bool {
    building.kind() == BuildingKind::Canopy
        && building.canopy().is_none()
        && building.roof() == Some(RoofShape::Pyramidal)
}

/// Builds a tent from the ground it stands on.
pub(crate) fn tent(building: &Building, chunk: &mut Chunk) {
    let (base, hem) = (building.base(), building.eaves());
    let rise = building.roof_height().unwrap_or(RISE);
    let colour = tint(building.roof_colour().unwrap_or(CREAM));
    let metal = chunk.surface(Surface::Metal);
    for foot in stops::posts(building) {
        let tile = Surface::Metal.tile_metres();
        metal.post(
            to_world(foot, base),
            (0.035, 0.035),
            hem - base,
            6,
            tile,
            LEGS,
        );
    }
    let middle = building.outline().centroid();
    let peak = to_world(middle, hem + rise);
    let mesh = chunk.made_of(Surface::Plaster, Matter::Foliage);
    for (from, to) in building.outline().edges() {
        // Half way up each seam, a little lower than straight.
        let half = |corner: Vec2| to_world(corner.midpoint(middle), hem + rise * (0.5 - SLACK));
        let (a, b) = (to_world(from, hem), to_world(to, hem));
        sheet(mesh, &[a, b, half(to), half(from)], colour);
        sheet(mesh, &[half(from), half(to), peak], colour);
        let down = Vec3::Y * STRIP;
        sheet(mesh, &[a - down, b - down, b, a], shade(colour, 0.96));
    }
}

/// A piece of cloth, its corners in order as seen from outside: seen from
/// inside too, where the light comes through it.
fn sheet(mesh: &mut MeshBuffer, corners: &[Vec3], colour: Tint) {
    let tile = Surface::Plaster.tile_metres();
    let along = (corners[1] - corners[0]).normalize_or(Vec3::X);
    let down = along
        .cross(corners[corners.len() - 1] - corners[0])
        .cross(along)
        .normalize_or(Vec3::Y);
    for pair in corners[1..].windows(2) {
        let face = [corners[0], pair[0], pair[1]];
        mesh.triangle_mapped(face, along, -down, tile, colour);
        let inside = [face[0], face[2], face[1]];
        mesh.triangle_mapped(inside, along, -down, tile, shade(colour, 0.84));
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingSpec, ElementId};

    use super::*;

    #[test]
    fn a_tent_goes_up_to_a_point_on_four_legs_and_shelters_from_above_and_below() {
        let ring = [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)];
        let outline = ring.map(|(x, y)| Vec2::new(x, y)).to_vec();
        let mut spec = BuildingSpec::new(ElementId(1), outline, BuildingKind::Canopy);
        spec.eaves = Some(2.4);
        spec.roof = Some(RoofShape::Pyramidal);
        spec.roof_height = Some(0.8);
        let flat = Building::new(BuildingSpec {
            roof: Some(RoofShape::Flat),
            ..spec.clone()
        });
        assert!(!is_one(&flat.expect("a roof")));
        let building = Building::new(spec).expect("a tent");
        assert!(is_one(&building));
        let mut chunk = Chunk::default();
        tent(&building, &mut chunk);
        let found = chunk
            .surfaces()
            .find(|(surface, _)| *surface == Surface::Plaster);
        let cloth = found.expect("cloth").1;
        let top = cloth.positions.iter().map(|at| at[1]).fold(0.0, f32::max);
        let low = cloth.positions.iter().map(|at| at[1]).fold(9.0, f32::min);
        assert!(
            (top - 3.2).abs() < 1e-4 && (low - 2.18).abs() < 1e-4,
            "{low} {top}"
        );
        // As much of it looks up as looks down.
        let up = cloth
            .normals
            .iter()
            .filter(|normal| normal[1] > 0.1)
            .count();
        let down = cloth
            .normals
            .iter()
            .filter(|normal| normal[1] < -0.1)
            .count();
        assert_eq!(up, down);
        assert!(chunk.triangle_count() < 130, "{}", chunk.triangle_count());
    }
}
