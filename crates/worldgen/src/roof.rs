//! Roofs: flat terraces, gables, single slopes and hipped roofs over
//! footprints of any shape.
//!
//! Where somebody measured the roof from above (`Building::roof_survey`) the
//! ridge runs the way it was measured, sits where it was measured across the
//! roof, and the slopes have the measured pitch; elsewhere the walls decide
//! (a ridge along the longest free front) and the pitch is the usual one.
//!
//! A hipped roof is the surface that rises at the same pitch from every side
//! of the footprint. It is built the way the definition says: the outline is
//! shrunk step by step and each shrunk outline is lifted in proportion; the
//! bands between consecutive outlines are the roof. Where the outline keeps
//! its shape the bands are exactly flat faces, so the steps can be long;
//! where a side vanishes or the outline splits (a ridge, a valley) the steps
//! shorten until the change happens inside a few centimetres.

mod behind;
pub(crate) mod edge;
mod shared;
mod verge;

use glam::{Vec2, Vec3};
use rimini_domain::city::{Building, BuildingKind, Colour, HEADROOM, ROOF_PITCH, RoofShape};
use rimini_domain::lot::Feature;
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;
use rimini_domain::roof::{RoofForm, Run};
use rimini_domain::shape::distance_to_segment;

use self::shared::Shared;
use crate::building::{Fronts, Style, WallPlane};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};
use crate::plan::{
    Region, difference, grown, intersection, overhung, region_of, signed_area, triangles,
};

/// How far tiled roofs stick out beyond the walls.
const OVERHANG: f32 = 0.45;
/// How far a roof that lies on a cornice of stone goes past it.
const GUTTER: f32 = 0.07;
/// Under a roof so low that such an overhang would hang before the faces of
/// those who walk by (a shed, a garage), it is a hand wide: nobody comes
/// that near its wall.
const LOW_OVERHANG: f32 = 0.15;
/// Thickness of the boxed eaves under the edge of the roof.
pub(crate) const EAVES_BOX: f32 = 0.13;
/// Pitch of the spires of towers.
const SPIRE_PITCH: f32 = 0.9;
/// Shrinking the outline of a hipped roof: the step from one outline to the
/// next, and how finely the place where the slopes meet is looked for (both
/// in metres on plan). Between two outlines the roof is as flat as the tiles
/// allow, so a step of a metre is not seen; a top a hand wide is not either.
const STEPS: (f32, f32) = (1.2, 0.1);
/// Colours tiles have, each with how often it is seen (in parts): every roof
/// weathers in its own way. Weathered terracotta, newer and more orange,
/// browned by the years, old and dark, bleached by the sun, yellowed and
/// greyed by lichen. A painter's guess, for the roofs nobody saw from above.
const TILE_COLOURS: [(Colour, u8); 8] = [
    (Colour([186, 124, 96]), 4),
    (Colour([200, 126, 88]), 2),
    (Colour([170, 114, 90]), 3),
    (Colour([146, 102, 84]), 2),
    (Colour([198, 152, 122]), 2),
    (Colour([182, 142, 102]), 1),
    (Colour([150, 128, 112]), 1),
    (Colour([124, 96, 86]), 1),
];
/// On top of its colour, each roof is a little lighter or darker than the next.
const TILE_SHADES: (f32, f32) = (0.9, 1.0);
/// What covers a flat roof: pale gravel, concrete, dark felt, red terrace tiles.
const TERRACE_TINTS: [[f32; 3]; 5] = [
    [0.66, 0.65, 0.62],
    [0.58, 0.58, 0.57],
    [0.74, 0.72, 0.68],
    [0.36, 0.36, 0.38],
    [0.62, 0.44, 0.37],
];

/// The colour of the tiles of a building: the one somebody saw from above,
/// or one of those tiles have (the same building, the same colour).
pub(crate) fn tile_tint(building: &Building) -> Tint {
    if let Some(seen) = building.roof_colour() {
        return tint(seen);
    }
    let mut rng = DetRng::new(building.look_id().0 ^ 0x54_49_4C_45_53);
    let total: u32 = TILE_COLOURS
        .iter()
        .map(|(_, parts)| u32::from(*parts))
        .sum();
    let mut roll = rng.below(total);
    let mut picked = TILE_COLOURS[0].0;
    for (colour, parts) in TILE_COLOURS {
        if roll < u32::from(parts) {
            picked = colour;
            break;
        }
        roll -= u32::from(parts);
    }
    shade(tint(picked), rng.range(TILE_SHADES.0, TILE_SHADES.1))
}

/// The way the ridge runs on a house whose front somebody saw to be a gable
/// end, or to be under the eaves; none where nobody said.
fn gable_ridge(building: &Building) -> Option<Vec2> {
    let lot = building.lot()?;
    match lot.look().gable {
        Feature::Present => Some(lot.inwards()),
        Feature::Absent => Some(lot.along()),
        Feature::Unknown => None,
    }
}

/// Builds the roof of a building into its chunk.
pub(crate) fn roof(building: &Building, fronts: Fronts, style: &Style, chunk: &mut Chunk) {
    // Behind a parapet that goes round the building the roof is another thing.
    if behind::parapet(building, fronts, style, chunk).is_some() {
        return;
    }
    let shared = Shared::of(building);
    let shape = building.roof().unwrap_or_else(|| {
        if shared.is_some() {
            // Every piece must come to the same roof: from every side.
            return RoofShape::Hipped;
        }
        let around = building.outline().oriented_box();
        let filled = building.outline().area() / (4.0 * around.half_length * around.half_width);
        // Houses in a row carry a ridge parallel to the street; anything
        // free-standing, bent or with a courtyard is hipped.
        let in_a_row =
            building.courtyards().is_empty() && fronts.built_against > 0.2 && filled > 0.8;
        if in_a_row && fronts.longest_free.is_some() {
            RoofShape::Gabled
        } else {
            RoofShape::Hipped
        }
    });
    let tiles = tile_tint(building);
    let footprint = region_of(building.outline(), building.courtyards());
    let survey = building.roof_survey();
    let done = match shape {
        RoofShape::Flat => None,
        RoofShape::Gabled | RoofShape::Lean => run_of(building, shape, fronts).and_then(|run| {
            ridged(
                building,
                &footprint,
                shared.as_ref(),
                run,
                style,
                tiles,
                chunk,
            )
        }),
        RoofShape::Hipped => {
            let pitch = match survey.map(|survey| survey.form()) {
                Some(RoofForm::Hipped { pitch }) => pitch,
                _ => ROOF_PITCH,
            };
            from_every_side(
                building,
                &footprint,
                shared.as_ref(),
                pitch,
                style,
                tiles,
                chunk,
            )
        }
        RoofShape::Pyramidal => hipped(building, &footprint, SPIRE_PITCH, style, tiles, chunk),
    };
    if done.is_none() {
        flat(building, &footprint, style, chunk);
    }
}

/// Where the ridge of a gable (or the top edge of a single slope) runs over
/// a building and how steep its slopes are: as it was measured from above,
/// else along the longest free front (the box of the outline, for a house
/// that stands alone) at the usual pitch. A rise somebody wrote
/// (`roof:height`) wins over any pitch.
fn run_of(building: &Building, shape: RoofShape, fronts: Fronts) -> Option<Run> {
    // The pieces a passage leaves of a building are under its one roof.
    let (outline, longest) = match building.part_of() {
        Some(whole) => (whole.outline(), None),
        None => (building.outline(), fronts.longest_free),
    };
    let mut run = building
        .roof_survey()
        .and_then(|survey| survey.run_over(outline))
        .or_else(|| {
            let ridge = gable_ridge(building)
                .or(longest)
                .unwrap_or(outline.oriented_box().axis)
                .try_normalize()?;
            Some(match shape {
                // One slope nobody measured: high at the back of the longest
                // front (the inside of an outline is on the left of its
                // walls), down towards the street, and half as steep.
                RoofShape::Lean => Run::over(outline, ridge, 1.0, ROOF_PITCH * 0.5),
                _ => Run::over(outline, ridge, 0.0, ROOF_PITCH),
            })
        })?;
    if let Some(rise) = building.roof_height()
        && run.longer > 0.0
    {
        run.pitch = (rise / run.longer).clamp(0.05, 2.0);
    }
    Some(run)
}

/// A triangle of roof, facing up, with the tiles running down the slope.
pub(crate) fn tiled(mesh: &mut MeshBuffer, mut corners: [Vec3; 3], tint: Tint) {
    let mut normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
    if normal.y < 0.0 {
        corners.swap(1, 2);
        normal = -normal;
    }
    let Some(normal) = normal.try_normalize() else {
        return;
    };
    let tile = Surface::RoofTiles.tile_metres();
    match Vec3::Y.cross(normal).try_normalize() {
        // `along` runs level with the eaves, `down` towards them.
        Some(along) if normal.y < 0.9995 => {
            mesh.triangle_mapped(corners, along, along.cross(normal), tile, tint);
        }
        _ => mesh.triangle_mapped(corners, Vec3::X, Vec3::Z, tile, tint),
    }
}

/// Lifts the triangles covering some regions to a height given per point.
fn lifted(regions: &[Region], height: impl Fn(Vec2) -> f32, mut emit: impl FnMut([Vec3; 3])) {
    let (points, indices) = triangles(regions);
    for corner in indices.as_chunks::<3>().0 {
        let corners = [0, 1, 2].map(|index| points.get(corner[index] as usize).copied());
        if let [Some(a), Some(b), Some(c)] = corners {
            emit([a, b, c].map(|point| to_world(point, height(point))));
        }
    }
}

/// The boxed eaves: the underside of the overhang and the board at its edge.
fn eaves(
    footprint: &Region,
    outer: &[Region],
    underside: f32,
    edge_height: impl Fn(Vec2) -> f32,
    (surface, tint): (Surface, Tint),
    chunk: &mut Chunk,
) {
    let mesh = chunk.made_of(surface, Matter::Wood);
    let tile = surface.tile_metres();
    // An empty footprint (a canopy) leaves the whole underside.
    let walls: Vec<Region> = if footprint.is_empty() {
        Vec::new()
    } else {
        vec![footprint.clone()]
    };
    lifted(
        &difference(outer, &walls),
        |_| underside,
        |corners| {
            // Seen from below.
            mesh.triangle_mapped(
                [corners[0], corners[2], corners[1]],
                Vec3::X,
                Vec3::Z,
                tile,
                tint,
            );
        },
    );
    for ring in outer.iter().flatten() {
        // Outer rings run counter-clockwise, holes clockwise: either way the
        // open air is on the right.
        for index in 0..ring.len() {
            let (a, b) = (
                Vec2::from_array(ring[index]),
                Vec2::from_array(ring[(index + 1) % ring.len()]),
            );
            let Some(direction) = (b - a).try_normalize() else {
                continue;
            };
            let plane = WallPlane::new(a, direction, 0.0);
            let (top_a, top_b) = (edge_height(a), edge_height(b));
            let length = a.distance(b);
            let corners = [
                plane.at(0.0, underside, 0.0),
                plane.at(length, underside, 0.0),
                plane.at(length, top_b, 0.0),
                plane.at(0.0, top_a, 0.0),
            ];
            mesh.quad_mapped(
                corners,
                Vec3::new(direction.x, 0.0, -direction.y),
                -Vec3::Y,
                tile,
                shade(tint, 0.8),
            );
        }
    }
}

/// A terrace with a parapet (battlements on fortifications).
fn flat(building: &Building, footprint: &Region, style: &Style, chunk: &mut Chunk) {
    let top = building.eaves();
    let canopy = building.kind() == BuildingKind::Canopy;
    let deck = if canopy { top + 0.12 } else { top - 0.02 };
    // A terrace somebody saw from above has the colour it was seen in, on a
    // smooth screed; any other is gravel of one of the usual greys.
    let (covering, grey) = if let Some(seen) = building.roof_colour() {
        (Surface::Plaster, tint(seen))
    } else {
        let picked = TERRACE_TINTS[(building.look_id().0.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33)
            as usize
            % TERRACE_TINTS.len()];
        (Surface::Gravel, [picked[0], picked[1], picked[2], 1.0])
    };
    let mesh = chunk.surface(covering);
    let tile = covering.tile_metres();
    lifted(
        std::slice::from_ref(footprint),
        |_| deck,
        |corners| mesh.triangle_mapped(corners, Vec3::X, Vec3::Z, tile, grey),
    );
    if canopy {
        // A slab: its underside and its edge.
        eaves(
            &Region::new(),
            std::slice::from_ref(footprint),
            top,
            |_| deck,
            (Surface::Wood, [0.5, 0.5, 0.5, 1.0]),
            chunk,
        );
        return;
    }
    if building.elevation().is_some() {
        // A measured elevation has its own parapet, or none.
        return;
    }
    if building
        .seen()
        .is_some_and(|(_, seen)| seen.crown().is_some())
    {
        // The great cornice is the edge of the roof: no parapet stands on
        // it, only the railing somebody saw.
        edge::railing(building, top, edge::ON_A_CORNICE, chunk);
        return;
    }
    edge::railing(building, top, edge::ON_A_PARAPET, chunk);
    let fortified = building.kind() == BuildingKind::Fortification;
    let (height, thickness) = if fortified { (1.0, 0.55) } else { (0.45, 0.3) };
    let (mesh, tile) = (chunk.surface(style.wall), style.wall.tile_metres());
    for ring in footprint {
        for index in 0..ring.len() {
            let (a, b) = (
                Vec2::from_array(ring[index]),
                Vec2::from_array(ring[(index + 1) % ring.len()]),
            );
            let length = a.distance(b);
            let Some(direction) = (b - a).try_normalize() else {
                continue;
            };
            // Between two pieces of one building there is no parapet.
            if shared::is_seam(building, (a + b) * 0.5) {
                continue;
            }
            let inward = Vec2::new(-direction.y, direction.x) * (thickness * 0.5);
            let along = Vec3::new(direction.x, 0.0, -direction.y);
            mesh.block(
                to_world((a + b) * 0.5 + inward, top),
                along,
                Vec3::new(length, height, thickness),
                tile,
                style.wall_tint,
            );
            if fortified {
                // Merlons: one every 2.3 m, a little more than a metre wide.
                let count = (length / 2.3).floor() as usize;
                for merlon in 0..count {
                    let at =
                        a + direction * ((merlon as f32 + 0.5) * length / count as f32) + inward;
                    mesh.block(
                        to_world(at, top + height),
                        along,
                        Vec3::new(1.15, 0.95, thickness),
                        tile,
                        style.wall_tint,
                    );
                }
            }
        }
    }
}

/// Two slopes meeting at a ridge: where the run says, as steep as it says.
/// A ridge on the very edge of the footprint leaves one slope.
fn ridged(
    building: &Building,
    footprint: &Region,
    shared: Option<&Shared>,
    run: Run,
    style: &Style,
    tiles: Tint,
    chunk: &mut Chunk,
) -> Option<()> {
    let (ridge, across) = (run.ridge, run.across);
    // The longer slope comes down to the eaves of the building; the other
    // one ends higher, on a wall that goes up to meet it.
    let (middle, half, pitch) = (run.at, run.longer, run.pitch);
    if half < 0.6 {
        return None;
    }
    let eaves_height = building.eaves();
    let height = |point: Vec2| eaves_height + run.above_eaves(point);

    // As far as somebody saw it reach, or as far as roofs do.
    let mut outer = edge::outer(building, footprint).unwrap_or_else(|| {
        overhung(
            std::slice::from_ref(footprint),
            overhang(building, run.pitch),
        )
    });
    if let Some(shared) = shared {
        outer = difference(&outer, &shared.others);
    }
    if outer.is_empty() {
        return None;
    }
    // Each side of the ridge is one flat face: cut the roof along the ridge.
    let centre = building.outline().centroid();
    let on_ridge = centre + across * (middle - centre.dot(across));
    let far = 4000.0;
    let mesh = chunk.surface(Surface::RoofTiles);
    let mut covered = false;
    let mut slopes = Vec::with_capacity(2);
    for side in [-1.0, 1.0] {
        let (p, q) = (on_ridge - ridge * far, on_ridge + ridge * far);
        let mut half_plane = vec![
            p.to_array(),
            q.to_array(),
            (q + across * (side * far)).to_array(),
            (p + across * (side * far)).to_array(),
        ];
        if signed_area(&half_plane) < 0.0 {
            half_plane.reverse();
        }
        let slope = intersection(&outer, &[vec![half_plane]]);
        lifted(&slope, height, |corners| {
            covered = true;
            tiled(mesh, corners, tiles);
        });
        slopes.push(slope);
    }
    if !covered {
        return None;
    }

    // The walls go on up to the roof: the gables.
    let (mesh, tile) = (chunk.surface(style.wall), style.wall.tile_metres());
    for ring in footprint {
        let mut offset = 0.0;
        for index in 0..ring.len() {
            let (a, b) = (
                Vec2::from_array(ring[index]),
                Vec2::from_array(ring[(index + 1) % ring.len()]),
            );
            let length = a.distance(b);
            let Some(direction) = (b - a).try_normalize() else {
                continue;
            };
            let plane = WallPlane::new(a, direction, offset);
            offset += length;
            let (side_a, side_b) = (a.dot(across) - middle, b.dot(across) - middle);
            let mut outline = vec![
                (0.0, eaves_height),
                (length, eaves_height),
                (length, height(b)),
            ];
            if side_a * side_b < 0.0 {
                // The wall passes under the ridge: its top has a peak.
                outline.push((
                    length * side_a.abs() / (side_a.abs() + side_b.abs()),
                    eaves_height + pitch * half,
                ));
            }
            outline.push((0.0, height(a)));
            if outline.iter().all(|&(_, y)| y - eaves_height < 0.03) {
                continue;
            }
            let corner = |&(s, y): &(f32, f32)| {
                (
                    plane.at(s, y, 0.0),
                    Vec2::new((offset - length + s) / tile, -y / tile),
                )
            };
            for third in 2..outline.len() {
                let [(p0, uv0), (p1, uv1), (p2, uv2)] =
                    [&outline[0], &outline[third - 1], &outline[third]].map(corner);
                mesh.triangle([p0, p1, p2], [uv0, uv1, uv2], style.wall_tint);
            }
        }
    }
    verge::closed(
        footprint,
        &slopes,
        height,
        |point| (point.dot(across) - middle).abs(),
        (edge::surface(building), soffit_tint(building, style)),
        chunk,
    );
    edge::dress(building, &height, chunk);
    Some(())
}

/// Lays the band of roof between an outline and the outlines inside it:
/// corners on the outer one stay low, the others are high.
fn band(
    mesh: &mut MeshBuffer,
    outer: &Region,
    inner: &[Region],
    (low, high): (f32, f32),
    tiles: Tint,
) {
    let on_outer = |point: Vec2| {
        outer.iter().any(|ring| {
            (0..ring.len()).any(|index| {
                let (a, b) = (
                    Vec2::from_array(ring[index]),
                    Vec2::from_array(ring[(index + 1) % ring.len()]),
                );
                distance_to_segment(point, a, b) < 0.02
            })
        })
    };
    lifted(
        &difference(core::slice::from_ref(outer), inner),
        |point| if on_outer(point) { low } else { high },
        |corners| tiled(mesh, corners, tiles),
    );
}

/// How far the edge of a roof is out of the walls, and how high it is. On a
/// cornice somebody measured the roof lies on top of it and a little past
/// it, for the gutter; otherwise it slopes down past the wall from the eaves.
fn edge_of(building: &Building, pitch: f32) -> (f32, f32) {
    let cornice = building
        .front()
        .filter(|front| front.sides().is_some())
        .and_then(rimini_domain::front::ArcadeFront::eaves);
    if let Some(cornice) = cornice {
        return (cornice.reach + GUTTER, building.eaves() + EAVES_BOX);
    }
    let overhang = overhang(building, pitch);
    (overhang, building.eaves() - pitch * overhang)
}

/// The colour of the eaves from below: the one somebody saw, or wood in the
/// shade in the colour of what is painted pale.
fn soffit_tint(building: &Building, style: &Style) -> Tint {
    edge::colour(building).unwrap_or_else(|| shade(style.trim_tint, 0.75))
}

/// How far a roof of this pitch reaches past the walls of a building where
/// nobody measured a cornice.
fn overhang(building: &Building, pitch: f32) -> f32 {
    if let Some((_, seen)) = edge::of(building) {
        return seen.reach();
    }
    let underside = building.eaves() - pitch * OVERHANG - EAVES_BOX;
    if underside < HEADROOM {
        LOW_OVERHANG
    } else {
        OVERHANG
    }
}

/// The roof that rises from every side of a building, or the part of it over
/// a piece of the building a passage was cut through.
fn from_every_side(
    building: &Building,
    footprint: &Region,
    shared: Option<&Shared>,
    pitch: f32,
    style: &Style,
    tiles: Tint,
    chunk: &mut Chunk,
) -> Option<()> {
    match shared {
        Some(shared) => shared.hipped(building, footprint, pitch, style, tiles, chunk),
        None => hipped(building, footprint, pitch, style, tiles, chunk),
    }
}

/// A slope rising from every side (see the module docs).
fn hipped(
    building: &Building,
    footprint: &Region,
    pitch: f32,
    style: &Style,
    tiles: Tint,
    chunk: &mut Chunk,
) -> Option<()> {
    let (overhang, edge) = edge_of(building, pitch);
    let outer = overhung(core::slice::from_ref(footprint), overhang);
    if outer.is_empty() {
        return None;
    }
    // A roof height from the map data cuts the top off at that height.
    let deepest = building
        .roof_height()
        .map_or(f32::INFINITY, |rise| rise.max(0.3) / pitch + overhang);
    let mesh = chunk.surface(Surface::RoofTiles);
    // Every piece of roof rises on its own from where the last outline left
    // it: a wing that closes early does not wait for the rest.
    let mut rising: Vec<(Region, f32)> = outer.iter().cloned().map(|piece| (piece, 0.0)).collect();
    // Far more rounds than any real roof needs: a guard, not a limit.
    for _ in 0..20_000 {
        let Some((piece, depth)) = rising.pop() else {
            break;
        };
        let low = edge + pitch * depth;
        let step = STEPS.0.min(deepest - depth);
        let next = grown(core::slice::from_ref(&piece), -step);
        if next.is_empty() {
            // The slopes meet within this step: find how far they get.
            let (mut near, mut far, mut last) = (0.0, step, vec![piece.clone()]);
            while far - near > STEPS.1 {
                let middle = f32::midpoint(near, far);
                let inner = grown(core::slice::from_ref(&piece), -middle);
                if inner.is_empty() {
                    far = middle;
                } else {
                    (near, last) = (middle, inner);
                }
            }
            let high = low + pitch * near;
            if near > 0.0 {
                band(mesh, &piece, &last, (low, high), tiles);
            }
            // The last sliver, where the slopes meet.
            lifted(&last, |_| high, |corners| tiled(mesh, corners, tiles));
            continue;
        }
        let high = low + pitch * step;
        band(mesh, &piece, &next, (low, high), tiles);
        if depth + step >= deepest - 1e-3 {
            // Cut off at the height the map data gives: a flat top.
            lifted(&next, |_| high, |corners| tiled(mesh, corners, tiles));
        } else {
            rising.extend(next.into_iter().map(|piece| (piece, depth + step)));
        }
    }
    eaves(
        footprint,
        &outer,
        edge - EAVES_BOX,
        |_| edge,
        (edge::surface(building), soffit_tint(building, style)),
        chunk,
    );
    Some(())
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingSpec, City, ElementId};
    use rimini_domain::fixtures;

    use super::*;

    fn building(outline: &[(f32, f32)], kind: BuildingKind, roof: Option<RoofShape>) -> Building {
        let outline = outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
        Building::new(BuildingSpec {
            roof,
            levels: Some(2),
            ..BuildingSpec::new(ElementId(7), outline, kind)
        })
        .expect("valid")
    }

    fn roofed(building: &Building, fronts: Fronts) -> Chunk {
        let mut chunk = Chunk::default();
        roof(building, fronts, &Style::of(building), &mut chunk);
        chunk
    }

    const ALONE: Fronts = Fronts {
        longest_free: None,
        built_against: 0.0,
    };

    fn tiles(chunk: &Chunk) -> &MeshBuffer {
        chunk
            .surfaces()
            .find(|(surface, _)| *surface == Surface::RoofTiles)
            .map(|(_, mesh)| mesh)
            .expect("tiles")
    }

    /// Area of the roof seen from above.
    fn plan_area(mesh: &MeshBuffer) -> f32 {
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(mesh.positions[t[i] as usize]));
                ((b - a).cross(c - a).y * 0.5).abs()
            })
            .sum()
    }

    #[test]
    fn a_roof_at_the_height_of_a_head_hangs_a_hand_over_its_walls_and_no_more() {
        for shape in [RoofShape::Hipped, RoofShape::Gabled] {
            for (eaves, reach) in [(2.25, LOW_OVERHANG), (3.4, OVERHANG)] {
                let outline = [(0.0, 0.0), (14.0, 0.0), (14.0, 8.0), (0.0, 8.0)];
                let house = Building::new(BuildingSpec {
                    roof: Some(shape),
                    eaves: Some(eaves),
                    ..BuildingSpec::new(
                        ElementId(7),
                        outline.map(|(x, y)| Vec2::new(x, y)).to_vec(),
                        BuildingKind::House,
                    )
                })
                .expect("a house");
                let chunk = roofed(&house, ALONE);
                let out = tiles(&chunk)
                    .positions
                    .iter()
                    .map(|p| p[2])
                    .fold(f32::NEG_INFINITY, f32::max);
                assert!((out - reach).abs() < 1e-3, "{shape:?} at {eaves}: {out}");
            }
        }
    }

    #[test]
    fn a_hipped_roof_on_a_rectangle_has_the_classic_shape() {
        // 8 x 14 m: four faces, a ridge 6 m long, 4 m above... the pitch.
        let house = building(
            &[(0.0, 0.0), (14.0, 0.0), (14.0, 8.0), (0.0, 8.0)],
            BuildingKind::House,
            Some(RoofShape::Hipped),
        );
        let chunk = roofed(&house, ALONE);
        let mesh = tiles(&chunk);
        let top = mesh
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            (top - (house.eaves() + 4.0 * ROOF_PITCH)).abs() < 0.04,
            "ridge at {top}"
        );
        let bottom = mesh
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        assert!(
            (bottom - (house.eaves() - OVERHANG * ROOF_PITCH)).abs() < 1e-3,
            "eaves at {bottom}"
        );
        // It covers the footprint and the overhang, exactly once.
        let expected = (14.0 + 2.0 * OVERHANG) * (8.0 + 2.0 * OVERHANG);
        assert!(
            (plan_area(mesh) - expected).abs() < 0.3,
            "{} vs {expected}",
            plan_area(mesh)
        );
        // Every face slopes at the pitch (the sliver on the ridge is flat).
        for normal in &mesh.normals {
            let slope = (normal[0] * normal[0] + normal[2] * normal[2]).sqrt() / normal[1];
            assert!(
                normal[1] > 0.0 && (slope < 0.02 || (slope - ROOF_PITCH).abs() < 0.03),
                "slope {slope}"
            );
        }
        // Few steps were needed: the faces are large.
        assert!(mesh.triangle_count() < 120, "{}", mesh.triangle_count());
    }

    #[test]
    fn bent_footprints_and_courtyards_get_valleys_not_holes() {
        let bent = building(
            &[
                (0.0, 0.0),
                (16.0, 0.0),
                (16.0, 7.0),
                (7.0, 7.0),
                (7.0, 15.0),
                (0.0, 15.0),
            ],
            BuildingKind::House,
            Some(RoofShape::Hipped),
        );
        let chunk = roofed(&bent, ALONE);
        let covered = plan_area(tiles(&chunk));
        let grown_area = crate::plan::area(&grown(&[region_of(bent.outline(), &[])], OVERHANG));
        assert!(
            (covered - grown_area).abs() < 0.5,
            "{covered} vs {grown_area}"
        );

        let city = City::new(fixtures::district_parts()).expect("a city");
        let palace = city
            .buildings()
            .iter()
            .find(|b| !b.courtyards().is_empty())
            .expect("the palace");
        let chunk = roofed(palace, ALONE);
        let mesh = tiles(&chunk);
        // Nothing over the middle of the courtyard.
        let yard = palace.courtyards()[0].centroid();
        assert!(
            mesh.positions
                .iter()
                .all(|p| Vec2::new(p[0], -p[2]).distance(yard) > 5.0)
        );
        assert!(mesh.triangle_count() > 16);
    }

    /// A house of 6 x 10 m with the roof somebody measured from above.
    fn surveyed(form: RoofForm, roof: Option<RoofShape>) -> Building {
        let outline = [(0.0, 0.0), (6.0, 0.0), (6.0, 10.0), (0.0, 10.0)];
        Building::new(BuildingSpec {
            roof,
            levels: Some(2),
            roof_survey: Some(rimini_domain::roof::RoofSurvey::new(form).expect("a roof")),
            ..BuildingSpec::new(
                ElementId(7),
                outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
                BuildingKind::House,
            )
        })
        .expect("valid")
    }

    fn heights(mesh: &MeshBuffer) -> (f32, f32) {
        let ys = mesh.positions.iter().map(|p| p[1]);
        ys.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), y| {
            (low.min(y), high.max(y))
        })
    }

    #[test]
    fn a_measured_ridge_runs_the_way_it_was_measured_whatever_the_walls_say() {
        // The street runs east-west, and so would the ridge; but from above
        // it was seen running north, a little steeper than usual.
        let fronts = Fronts {
            longest_free: Some(Vec2::X),
            built_against: 0.6,
        };
        let form = RoofForm::Ridged {
            ridge: Vec2::Y,
            offset: 0.0,
            pitch: 0.5,
        };
        let house = surveyed(form, None);
        let chunk = roofed(&house, fronts);
        let mesh = tiles(&chunk);
        let (_, top) = heights(mesh);
        // Half of 6 m at the measured pitch.
        assert!(
            (top - (house.eaves() + 3.0 * 0.5)).abs() < 1e-3,
            "ridge at {top}"
        );
        // The two faces slope east and west.
        assert!(
            mesh.normals
                .iter()
                .all(|n| n[2].abs() < 1e-4 && n[0].abs() > 0.1)
        );
        // A rise somebody wrote wins over the measured pitch.
        let written = Building::new(BuildingSpec {
            roof_height: Some(0.9),
            levels: Some(2),
            roof_survey: house.roof_survey(),
            ..BuildingSpec::new(
                ElementId(7),
                house.outline().points().to_vec(),
                BuildingKind::House,
            )
        })
        .expect("valid");
        let chunk = roofed(&written, fronts);
        let (_, top) = heights(tiles(&chunk));
        assert!(
            (top - (written.eaves() + 0.9)).abs() < 1e-3,
            "ridge at {top}"
        );
    }

    #[test]
    fn a_ridge_off_the_middle_leaves_a_long_slope_and_a_short_one() {
        let form = RoofForm::Ridged {
            ridge: Vec2::Y,
            offset: 0.5,
            pitch: 0.4,
        };
        let house = surveyed(form, None);
        let chunk = roofed(&house, ALONE);
        let mesh = tiles(&chunk);
        // The ridge is half way from the middle to the west wall: 1.5 m from
        // it, 4.5 m from the east one.
        let (_, top) = heights(mesh);
        assert!((top - (house.eaves() + 4.5 * 0.4)).abs() < 1e-3);
        let ridge = mesh
            .positions
            .iter()
            .filter(|p| (p[1] - top).abs() < 1e-3)
            .map(|p| p[0]);
        assert!(ridge.clone().count() > 0 && ridge.into_iter().all(|x| (x - 1.5).abs() < 1e-3));
        // The whole footprint is covered, once.
        let expected = (6.0 + 2.0 * OVERHANG) * (10.0 + 2.0 * OVERHANG);
        assert!((plan_area(mesh) - expected).abs() < 0.3);
        // The west wall goes up to the eaves of the short slope: 3 m of run
        // higher than the east one.
        let wall = Style::of(&house).wall;
        let walls = chunk
            .surfaces()
            .filter(|(surface, _)| *surface == wall)
            .flat_map(|(_, mesh)| mesh.positions.iter())
            .filter(|p| p[0].abs() < 1e-3)
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            (walls - (house.eaves() + 3.0 * 0.4)).abs() < 1e-3,
            "west wall up to {walls}"
        );
    }

    #[test]
    fn one_slope_comes_down_the_way_it_was_measured() {
        let form = RoofForm::Lean {
            down: Vec2::X,
            pitch: 0.2,
        };
        let shed = surveyed(form, None);
        assert_eq!(shed.roof(), Some(RoofShape::Lean));
        let chunk = roofed(&shed, ALONE);
        let mesh = tiles(&chunk);
        // High along the west wall, 6 m of run above the east eaves.
        let (bottom, top) = heights(mesh);
        assert!(
            (top - (shed.eaves() + 6.0 * 0.2)).abs() < 1e-3,
            "top at {top}"
        );
        assert!((bottom - (shed.eaves() - OVERHANG * 0.2)).abs() < 1e-3);
        for p in &mesh.positions {
            if (p[1] - top).abs() < 1e-3 {
                assert!(p[0].abs() < 1e-3, "the top is over the west wall: {p:?}");
            }
        }
        // Over the footprint every face comes down towards the east.
        let over_the_house = mesh
            .positions
            .iter()
            .zip(&mesh.normals)
            .filter(|(p, _)| p[0] > 0.01);
        assert!(
            over_the_house
                .into_iter()
                .all(|(_, n)| n[0] > 0.1 && n[2].abs() < 1e-4)
        );
        // One slope nobody measured still stands: down towards the street.
        let plain = building(
            &[(0.0, 0.0), (6.0, 0.0), (6.0, 10.0), (0.0, 10.0)],
            BuildingKind::House,
            Some(RoofShape::Lean),
        );
        let fronts = Fronts {
            longest_free: Some(Vec2::X),
            built_against: 0.6,
        };
        let chunk = roofed(&plain, fronts);
        let mesh = tiles(&chunk);
        let (_, top) = heights(mesh);
        // The south wall runs east: the inside is to its left, north, and
        // the roof is high there.
        for p in &mesh.positions {
            if (p[1] - top).abs() < 1e-3 {
                assert!((-p[2] - 10.0).abs() < 1e-3, "high at the back: {p:?}");
            }
        }
    }

    #[test]
    fn a_hipped_roof_has_the_pitch_that_was_measured() {
        let house = surveyed(RoofForm::Hipped { pitch: 0.25 }, None);
        let chunk = roofed(&house, ALONE);
        let mesh = tiles(&chunk);
        let (_, top) = heights(mesh);
        // The slopes meet 3 m in from the long walls.
        assert!(
            (top - (house.eaves() + 3.0 * 0.25)).abs() < 0.04,
            "top at {top}"
        );
        for normal in &mesh.normals {
            let slope = (normal[0] * normal[0] + normal[2] * normal[2]).sqrt() / normal[1];
            assert!(slope < 0.02 || (slope - 0.25).abs() < 0.03, "slope {slope}");
        }
    }

    #[test]
    fn a_house_in_a_row_gets_a_ridge_along_the_street() {
        let house = building(
            &[(0.0, 0.0), (6.0, 0.0), (6.0, 10.0), (0.0, 10.0)],
            BuildingKind::House,
            None,
        );
        // The street runs east-west past the short side.
        let fronts = Fronts {
            longest_free: Some(Vec2::X),
            built_against: 0.6,
        };
        let chunk = roofed(&house, fronts);
        let mesh = tiles(&chunk);
        let top = mesh
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            (top - (house.eaves() + 5.0 * ROOF_PITCH)).abs() < 1e-3,
            "ridge at {top}"
        );
        // Two faces only: they slope north and south, never east or west.
        assert!(
            mesh.normals
                .iter()
                .all(|n| n[0].abs() < 1e-4 && n[2].abs() > 0.1)
        );
        // The side walls rise to the ridge as gables.
        let wall = Style::of(&house).wall;
        let gables = chunk
            .surfaces()
            .find(|(surface, _)| *surface == wall)
            .map(|(_, mesh)| mesh)
            .expect("gables");
        assert!(gables.positions.iter().any(|p| (p[1] - top).abs() < 1e-3));
        // Alone and unbent, the same house would be hipped.
        let alone = roofed(&house, ALONE);
        assert!(tiles(&alone).normals.iter().any(|n| n[0].abs() > 0.1));
    }

    #[test]
    fn a_front_somebody_saw_to_be_a_gable_end_goes_up_to_the_ridge() {
        use rimini_domain::lot::{HouseLook, Lot, LotSpec};
        use rimini_domain::shape::Polygon;

        // Wider than deep, its front to the south: left to itself the ridge
        // runs along the front.
        let outline = [(0.0, 0.0), (12.0, 0.0), (12.0, 9.0), (0.0, 9.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        let block = Polygon::new(outline.clone()).expect("a block");
        let ridge = |gable: Feature| {
            let look = HouseLook {
                gable,
                ..HouseLook::default()
            };
            let front = LotSpec {
                from: Vec2::ZERO,
                to: Vec2::new(12.0, 0.0),
                depth: Some(9.0),
                look,
            };
            let house = Building::new(BuildingSpec {
                roof: Some(RoofShape::Gabled),
                levels: Some(2),
                lot: Some(Lot::new(front, &block, &[]).expect("a house")),
                ..BuildingSpec::new(ElementId(7), outline.clone(), BuildingKind::House)
            })
            .expect("valid");
            let fronts = Fronts {
                longest_free: Some(Vec2::X),
                built_against: 0.4,
            };
            let chunk = roofed(&house, fronts);
            // The slopes look east and west, or north and south.
            let sideways = tiles(&chunk).normals.iter().all(|n| n[2].abs() < 1e-4);
            let along = tiles(&chunk).normals.iter().all(|n| n[0].abs() < 1e-4);
            (sideways, along)
        };
        assert_eq!(ridge(Feature::Present), (true, false));
        assert_eq!(ridge(Feature::Absent), (false, true));
        assert_eq!(ridge(Feature::Unknown), (false, true));
    }

    #[test]
    fn the_soffit_follows_the_slopes_up_to_the_ridge_on_the_gable_ends() {
        let house = building(
            &[(0.0, 0.0), (6.0, 0.0), (6.0, 10.0), (0.0, 10.0)],
            BuildingKind::House,
            None,
        );
        let fronts = Fronts {
            longest_free: Some(Vec2::X),
            built_against: 0.6,
        };
        let chunk = roofed(&house, fronts);
        let boards = chunk
            .surfaces()
            .find(|(surface, _)| *surface == Surface::Wood)
            .map(|(_, mesh)| mesh)
            .expect("the edge of the roof");
        // Wherever wood is, it is within its own thickness of the tiles
        // over it: nothing hangs level across a gable.
        for p in &boards.positions {
            let tiles = house.eaves() + ROOF_PITCH * (5.0 - (-p[2] - 5.0).abs());
            assert!(
                p[1] < tiles + 1e-3 && p[1] > tiles - EAVES_BOX - 1e-3,
                "{p:?} under {tiles}"
            );
        }
        // And it goes up to the ridge.
        let top = house.eaves() + ROOF_PITCH * 5.0;
        assert!(boards.positions.iter().any(|p| (p[1] - top).abs() < 1e-3));
    }

    #[test]
    fn castles_get_battlements_and_sheds_a_plain_terrace() {
        let keep = building(
            &[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)],
            BuildingKind::Fortification,
            None,
        );
        let chunk = roofed(&keep, ALONE);
        assert!(
            chunk
                .surfaces()
                .all(|(surface, _)| surface != Surface::RoofTiles)
        );
        let wall = Style::of(&keep).wall;
        let stones = chunk
            .surfaces()
            .find(|(surface, _)| *surface == wall)
            .map(|(_, mesh)| mesh)
            .expect("battlements");
        let top = stones
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((top - (keep.eaves() + 1.95)).abs() < 1e-3, "{top}");
        // 4 parapets + 8 merlons per side, 10 triangles each.
        assert_eq!(stones.triangle_count(), (4 + 4 * 8) * 10);
        let shed = building(
            &[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)],
            BuildingKind::Utility,
            None,
        );
        let chunk = roofed(&shed, ALONE);
        assert!(
            chunk
                .surfaces()
                .any(|(surface, _)| surface == Surface::Gravel)
        );
    }

    #[test]
    fn a_roof_somebody_saw_from_above_has_the_colour_it_was_seen_in() {
        use rimini_domain::city::Colour;

        let seen = Colour([150, 150, 148]);
        let house = |roof, roof_colour| {
            let outline = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];
            Building::new(BuildingSpec {
                roof,
                roof_colour,
                levels: Some(2),
                ..BuildingSpec::new(
                    ElementId(7),
                    outline.map(|(x, y)| Vec2::new(x, y)).to_vec(),
                    BuildingKind::House,
                )
            })
            .expect("valid")
        };
        let of = |chunk: &Chunk, wanted: Surface| {
            chunk
                .surfaces()
                .find(|(surface, _)| *surface == wanted)
                .map(|(_, mesh)| mesh.colours.clone())
        };

        // Tiles: every one of them.
        let pitched = roofed(&house(Some(RoofShape::Hipped), Some(seen)), ALONE);
        let tiles = of(&pitched, Surface::RoofTiles).expect("tiles");
        assert!(tiles.iter().all(|colour| *colour == tint(seen)));
        // A terrace: its deck, on a screed that takes the colour as it is.
        let terrace = roofed(&house(Some(RoofShape::Flat), Some(seen)), ALONE);
        assert!(of(&terrace, Surface::Gravel).is_none());
        let deck = of(&terrace, Surface::Plaster).expect("a deck");
        assert!(deck.contains(&tint(seen)));
        // Nobody saw it: gravel, of one of the usual greys.
        let unseen = roofed(&house(Some(RoofShape::Flat), None), ALONE);
        let gravel = of(&unseen, Surface::Gravel).expect("gravel");
        assert!(
            gravel
                .iter()
                .all(|colour| TERRACE_TINTS.iter().any(|grey| colour[..3] == grey[..]))
        );
    }

    #[test]
    fn every_building_of_the_district_gets_a_roof_without_gaps() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        for building in city.buildings() {
            let mut chunk = Chunk::default();
            let fronts = crate::building::walls(&city, building, &Style::of(building), &mut chunk);
            let mut top = Chunk::default();
            roof(building, fronts, &Style::of(building), &mut top);
            let footprint =
                crate::plan::area(&[region_of(building.outline(), building.courtyards())]);
            let covered: f32 = top
                .surfaces()
                .filter(|(surface, _)| matches!(surface, Surface::RoofTiles | Surface::Gravel))
                .map(|(_, mesh)| plan_area(mesh))
                .sum();
            assert!(
                covered >= footprint - 0.3,
                "{:?}: roof {covered} m² over {footprint} m²",
                building.id()
            );
            for (_, mesh) in top.surfaces() {
                assert!(
                    mesh.positions
                        .iter()
                        .flatten()
                        .all(|value| value.is_finite())
                );
            }
        }
    }
}
