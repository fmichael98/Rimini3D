//! The roof of a platform as somebody measured it: a slab of concrete, thin
//! at its edge, on a beam that runs along the heads of a row of piers faced
//! with stone; or a light one on posts of steel, an arm over each.
//!
//! The piers stand where the domain says ([`Canopy::feet`]), so that who
//! walks into one walks into what is drawn. Everything is built from the
//! ground the building stands on; the platform hides their feet.

use glam::{Vec2, Vec3};
use rimini_domain::canopy::{Canopy, Make};
use rimini_domain::city::Building;
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;

use crate::building::WallPlane;
use crate::mesh::{Chunk, Surface, Tint, tint};
use crate::plan;

/// The painted underside of the slab, its edge, and its top where nobody
/// saw it from the air.
const UNDERSIDE: Tint = [0.74, 0.73, 0.7, 1.0];
const EDGE: Tint = [0.5, 0.48, 0.44, 1.0];
const TOP: Tint = [0.6, 0.6, 0.58, 1.0];
/// The beam, in the shade and painted dark.
const BEAM: Tint = [0.2, 0.17, 0.14, 1.0];
/// A light roof, a pale sheet in a white frame: its underside, which the
/// light comes through, and its edge.
const SHEET: Tint = [0.78, 0.83, 0.85, 1.0];
const SHEET_EDGE: Tint = [0.62, 0.63, 0.63, 1.0];
/// A pier goes this far into what is over it.
const INTO: f32 = 0.02;

/// A bar under the slab from one place to another: how wide, how deep.
/// `underside` is how high the slab is over each end.
fn bar(
    (from, to): (Vec2, Vec2),
    underside: (f32, f32),
    (wide, deep): (f32, f32),
    (surface, colour): (Surface, Tint),
    chunk: &mut Chunk,
) {
    let ends = (
        to_world(from, underside.0 - deep),
        to_world(to, underside.1 - deep),
    );
    let mesh = match surface {
        Surface::Metal => chunk.surface(surface),
        _ => chunk.made_of(surface, Matter::Stone),
    };
    mesh.slab(
        ends.0.midpoint(ends.1),
        ends.1 - ends.0,
        Vec3::new(ends.0.distance(ends.1), deep + INTO, wide),
        surface.tile_metres(),
        colour,
    );
}

/// Builds a canopy on its piers, on level ground.
pub(crate) fn canopy(building: &Building, measured: &Canopy, chunk: &mut Chunk) {
    let along = measured.along();
    let run = Vec3::new(along.x, 0.0, -along.y);
    let underside = building.eaves();
    // What is over the head of a pier: the beam, or its arm.
    let deep = measured
        .beam()
        .or(measured.arm())
        .map_or(0.0, |(_, deep)| deep);
    let steel = measured.make() == Make::Steel;
    let faced = if steel {
        Surface::Metal
    } else {
        Surface::Marble
    };
    let colour = tint(measured.colour());

    let height = underside - deep - building.base() + INTO;
    if let Some((long, thick)) = measured.pier() {
        let piers = chunk.surface(faced);
        for foot in measured.feet() {
            piers.block(
                to_world(*foot, building.base()),
                run,
                Vec3::new(long, height - measured.drop_at(*foot), thick),
                faced.tile_metres(),
                colour,
            );
        }
    }
    let over = |(from, to): (Vec2, Vec2)| {
        (
            underside - measured.drop_at(from),
            underside - measured.drop_at(to),
        )
    };
    let bars = if steel {
        (faced, colour)
    } else {
        (Surface::Plaster, BEAM)
    };
    if let Some(size) = measured.arm() {
        for arm in measured.arms() {
            bar(*arm, over(*arm), size, bars, chunk);
        }
    }
    if let Some(size) = measured.beam() {
        // From pier to pier, and half a distance beyond the first and the last.
        let feet = measured.feet();
        let beyond = |end: Option<&Vec2>, next: Option<&Vec2>| {
            let (end, next) = (*end?, *next?);
            Some(end + (end - next) * 0.5)
        };
        let ends = (
            beyond(feet.first(), feet.get(1)),
            beyond(feet.last(), feet.iter().rev().nth(1)),
        );
        let line: Vec<Vec2> = ends
            .0
            .into_iter()
            .chain(feet.iter().copied())
            .chain(ends.1)
            .collect();
        for pair in line.windows(2) {
            let ends = (pair[0], pair[1]);
            bar(ends, over(ends), size, bars, chunk);
        }
    }
    slab(building, measured, chunk);
}

/// The slab: what one sees of it from below, its edge, and its top.
fn slab(building: &Building, measured: &Canopy, chunk: &mut Chunk) {
    let (surface, matter, below, edge) = match measured.make() {
        Make::Stone => (Surface::Plaster, Matter::Stone, UNDERSIDE, EDGE),
        Make::Steel => (Surface::Metal, Matter::Glass, SHEET, SHEET_EDGE),
    };
    let (underside, thick) = (building.eaves(), measured.slab());
    let region = plan::region_of(building.outline(), &[]);
    let (points, indices) = plan::triangles(std::slice::from_ref(&region));
    let edge = measured.edge().map_or(edge, tint);
    let tile = surface.tile_metres();
    let mesh = chunk.made_of(surface, matter);
    let above = building.roof_colour().map_or(TOP, tint);
    for corner in indices.as_chunks::<3>().0 {
        let corners = corner.map(|index| points.get(index as usize).copied());
        let [Some(a), Some(b), Some(c)] = corners else {
            continue;
        };
        let at =
            |height: f32| [a, b, c].map(|point| to_world(point, height - measured.drop_at(point)));
        mesh.triangle_mapped(at(underside + thick), Vec3::X, Vec3::Z, tile, above);
        let [a, b, c] = at(underside);
        mesh.triangle_mapped([a, c, b], Vec3::X, Vec3::Z, tile, below);
    }
    let mut offset = 0.0;
    for (from, to) in building.outline().edges() {
        let Some(way) = (to - from).try_normalize() else {
            continue;
        };
        let length = from.distance(to);
        let ends = (
            underside - measured.drop_at(from),
            underside - measured.drop_at(to),
        );
        WallPlane::new(from, way, offset).sloped(
            mesh,
            tile,
            (0.0, length),
            ends,
            (ends.0 + thick, ends.1 + thick),
            edge,
        );
        offset += length;
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::canopy::CanopySpec;
    use rimini_domain::city::{BuildingKind, BuildingSpec, Colour, ElementId};

    use super::*;

    #[test]
    fn the_eaves_of_a_warehouse_slope_away_from_its_wall_on_their_arms() {
        let ring = [(0.0, 0.0), (40.0, 0.0), (40.0, 3.0), (0.0, 3.0)];
        let mut roof = BuildingSpec::new(
            ElementId(1),
            ring.map(|(x, y)| Vec2::new(x, y)).to_vec(),
            BuildingKind::Canopy,
        );
        roof.eaves = Some(6.0);
        roof.canopy = Some(CanopySpec {
            pier: None,
            pitch: 5.0,
            slab: 0.2,
            beam: None,
            aside: Vec2::ZERO,
            arm: Some((0.3, 0.4)),
            fall: Vec2::new(0.0, -0.4),
            make: Make::Stone,
            colour: None,
            edge: None,
        });
        let building = Building::new(roof).expect("a roof");
        let measured = building.canopy().expect("arms").clone();
        let mut chunk = Chunk::default();
        canopy(&building, &measured, &mut chunk);
        let mut heights = [(f32::INFINITY, f32::NEG_INFINITY); 2];
        for (surface, mesh) in chunk.surfaces() {
            assert_ne!(surface, Surface::Marble, "no piers");
            for [_, up, out] in &mesh.positions {
                // On the plan the wall is at three, the edge at nought.
                let side = usize::from(-out > 1.5);
                heights[side] = (heights[side].0.min(*up), heights[side].1.max(*up));
            }
        }
        let [edge, wall] = heights;
        assert!(
            (edge.0 - 5.0).abs() < 1e-3 && (edge.1 - 5.6).abs() < 1e-3,
            "{edge:?}"
        );
        assert!(
            (wall.0 - 6.2).abs() < 1e-3 && (wall.1 - 6.8).abs() < 1e-3,
            "{wall:?}"
        );
    }

    /// A flashing of brown metal along the edge.
    const DARK: Colour = Colour([90, 74, 66]);

    #[test]
    fn a_canopy_is_a_slab_over_a_beam_over_its_piers() {
        let ring = [(0.0, 0.0), (48.0, 0.0), (48.0, 8.0), (0.0, 8.0)];
        let mut roof = BuildingSpec::new(
            ElementId(1),
            ring.map(|(x, y)| Vec2::new(x, y)).to_vec(),
            BuildingKind::Canopy,
        );
        roof.eaves = Some(5.0);
        roof.canopy = Some(CanopySpec {
            pier: Some((1.0, 0.45)),
            pitch: 4.8,
            slab: 0.4,
            beam: Some((0.6, 0.5)),
            aside: Vec2::ZERO,
            arm: None,
            fall: Vec2::ZERO,
            make: Make::Stone,
            colour: None,
            edge: Some(DARK),
        });
        let building = Building::new(roof).expect("a roof");
        let measured = building.canopy().expect("piers").clone();
        let mut chunk = Chunk::default();
        canopy(&building, &measured, &mut chunk);
        let heights = |surface: Surface| {
            let found = chunk.surfaces().find(|(kind, _)| *kind == surface);
            let mesh = found.expect("something of it").1;
            let ups = mesh.positions.iter().map(|point| point[1]);
            ups.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), up| {
                (low.min(up), high.max(up))
            })
        };
        assert!(
            chunk
                .surfaces()
                .any(|(_, mesh)| mesh.colours.contains(&tint(DARK)))
        );
        // The piers from the ground into the beam; beam and slab over them.
        let (foot, head) = heights(Surface::Marble);
        assert!(foot.abs() < 1e-6 && (head - 4.52).abs() < 1e-4, "{head}");
        let (low, high) = heights(Surface::Plaster);
        assert!((low - 4.5).abs() < 1e-4 && (high - 5.4).abs() < 1e-4);
        // Ten piers and eleven stretches of beam, five faces and more each;
        // nothing near what a building costs.
        assert!(chunk.triangle_count() < 300, "{}", chunk.triangle_count());
    }
}
