//! The roof of a palace that ends in merlons on every side. It does not
//! reach over the walls as other roofs do: it lies behind the parapet,
//! from a gutter a little below it up to the ridge, and from the square
//! nobody sees it.

use glam::{Vec2, Vec3};
use rimini_domain::city::{Building, RoofShape};

use super::{lifted, tile_tint, tiled};
use crate::building::{Fronts, Style, WallPlane};
use crate::mesh::{Chunk, Surface, Tint, shade};
use crate::plan::{Region, difference, grown, intersection, region_of, signed_area};

/// How far below the top of the parapet the gutter of a pitched roof lies.
const GUTTER: f32 = 0.7;
/// How far below the top of the parapet the walk of a terrace lies.
const WALK: f32 = 1.0;
/// The lowest ridge, above its gutter.
const LOWEST_RIDGE: f32 = 0.3;

/// Builds the roof of a building whose walls all end in a parapet with
/// merlons, behind that parapet. `None` for any other building.
pub(super) fn parapet(
    building: &Building,
    fronts: Fronts,
    style: &Style,
    chunk: &mut Chunk,
) -> Option<()> {
    let front = building.front()?;
    let battlements = front.battlements()?;
    front.sides()?;
    let footprint = region_of(building.outline(), building.courtyards());
    let inner = grown(std::slice::from_ref(&footprint), 0.02 - battlements.thick);
    if inner.is_empty() {
        return None;
    }
    let sill = building.base() + front.floor() + battlements.sill;
    let tiles = tile_tint(building);
    let low = if building.roof() == Some(RoofShape::Flat) {
        let walk = sill - WALK;
        let covering = Surface::Slabs;
        let (mesh, tile) = (chunk.surface(covering), covering.tile_metres());
        let grey = shade(style.trim_tint, 0.8);
        lifted(
            &inner,
            |_| walk,
            |corners| mesh.triangle_mapped(corners, Vec3::X, Vec3::Z, tile, grey),
        );
        walk
    } else {
        let gutter = sill - GUTTER;
        let ridge = fronts
            .longest_free
            .unwrap_or(building.outline().oriented_box().axis);
        let top = building.eaves() + building.roof_height().unwrap_or(0.0);
        pitched(&inner, ridge, (gutter, top), style, chunk, tiles)?;
        gutter
    };
    // Under the parapet, and where a taller neighbour stands in its place.
    let mesh = chunk.surface(Surface::RoofTiles);
    lifted(
        &difference(std::slice::from_ref(&footprint), &inner),
        |_| low,
        |corners| tiled(mesh, corners, shade(tiles, 0.8)),
    );
    Some(())
}

/// Two slopes over `inner`, from the gutter at `heights.0` up to a ridge
/// at `heights.1` that runs along `ridge`, and the two gables that close
/// them behind the parapet.
fn pitched(
    inner: &[Region],
    ridge: Vec2,
    (gutter, top): (f32, f32),
    style: &Style,
    chunk: &mut Chunk,
    tiles: Tint,
) -> Option<()> {
    let ridge = ridge.try_normalize()?;
    let across = Vec2::new(-ridge.y, ridge.x);
    let corners: Vec<Vec2> = inner
        .iter()
        .flatten()
        .flatten()
        .map(|point| Vec2::from_array(*point))
        .collect();
    let (low, high) = corners
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), p| {
            (low.min(p.dot(across)), high.max(p.dot(across)))
        });
    let (middle, half) = (f32::midpoint(low, high), (high - low) * 0.5);
    if !half.is_finite() || half < 0.6 {
        return None;
    }
    let rise = (top - gutter).max(LOWEST_RIDGE);
    let height = |point: Vec2| gutter + rise * (1.0 - (point.dot(across) - middle).abs() / half);
    let centre = *corners.first()?;
    let on_ridge = centre + across * (middle - centre.dot(across));
    let far = 4000.0;
    let mesh = chunk.surface(Surface::RoofTiles);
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
        lifted(
            &intersection(inner, &[vec![half_plane]]),
            height,
            |corners| tiled(mesh, corners, tiles),
        );
    }
    gables(inner, across, middle, (gutter, rise), &height, style, chunk);
    Some(())
}

/// The gables: behind the merlons the wall goes on up to the roof.
fn gables(
    inner: &[Region],
    across: Vec2,
    middle: f32,
    (gutter, rise): (f32, f32),
    height: &dyn Fn(Vec2) -> f32,
    style: &Style,
    chunk: &mut Chunk,
) {
    let (mesh, tile) = (chunk.surface(style.wall), style.wall.tile_metres());
    for ring in inner.iter().flatten() {
        for index in 0..ring.len() {
            let (a, b) = (
                Vec2::from_array(ring[index]),
                Vec2::from_array(ring[(index + 1) % ring.len()]),
            );
            let length = a.distance(b);
            let Some(direction) = (b - a).try_normalize() else {
                continue;
            };
            let plane = WallPlane::new(a, direction, 0.0);
            let (side_a, side_b) = (a.dot(across) - middle, b.dot(across) - middle);
            let mut outline = vec![(0.0, gutter), (length, gutter), (length, height(b))];
            if side_a * side_b < 0.0 {
                // The wall passes under the ridge: its top has a peak.
                outline.push((
                    length * side_a.abs() / (side_a.abs() + side_b.abs()),
                    gutter + rise,
                ));
            }
            outline.push((0.0, height(a)));
            if outline.iter().all(|&(_, y)| y - gutter < 0.03) {
                continue;
            }
            let corner =
                |&(s, y): &(f32, f32)| (plane.at(s, y, 0.0), Vec2::new(s / tile, -y / tile));
            for third in 2..outline.len() {
                let [(p0, uv0), (p1, uv1), (p2, uv2)] =
                    [&outline[0], &outline[third - 1], &outline[third]].map(corner);
                mesh.triangle([p0, p1, p2], [uv0, uv1, uv2], shade(style.wall_tint, 0.9));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingKind, BuildingSpec, Colour, ElementId, WallFinish};
    use rimini_domain::front::{
        ArcadeFrontSpec, ArchShape, Battlements, Crown, Merlon, Order, Relief, Sides, Stair,
    };

    use super::*;

    /// A palace 20 m by 10 m with merlons, its front to the south; its
    /// parapet is 0.6 m thick and ends 10 m above the ground.
    fn palace(sides: Sides, roof: Option<RoofShape>) -> Building {
        let outline = [(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)];
        let outline = outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
        Building::new(BuildingSpec {
            height: Some(12.0),
            roof_height: Some(2.0),
            roof,
            finish: Some(WallFinish::Brick),
            wall_colour: Some(Colour([220, 198, 173])),
            front: Some(ArcadeFrontSpec {
                towards: Vec2::new(0.0, -1.0),
                bays: 3,
                floor: 0.0,
                steps: 0,
                stair: Stair::Between,
                arch: ArchShape::Round,
                springing: 3.0,
                pier: 1.2,
                corners: (1.5, 1.5),
                order: Order::Pilasters,
                thick: 0.8,
                depth: 3.0,
                cornice: 6.5,
                rows: Vec::new(),
                polifore: Vec::new(),
                course: None,
                stone: Colour::WHITE,
                blinds: Colour::WHITE,
                relief: Relief {
                    sides,
                    crown: Crown::Battlements(Battlements {
                        merlons: 8,
                        sill: 10.0,
                        top: 11.4,
                        width: 1.2,
                        shape: Merlon::Square,
                        thick: 0.6,
                        dentils: None,
                    }),
                    ..Relief::default()
                },
            }),
            ..BuildingSpec::new(ElementId(21), outline, BuildingKind::Civic)
        })
        .expect("a palace with merlons")
    }

    const FRONTS: Fronts = Fronts {
        longest_free: Some(Vec2::X),
        built_against: 0.0,
    };

    fn tiles(chunk: &Chunk) -> Vec<Vec3> {
        chunk
            .surfaces()
            .filter(|(surface, _)| *surface == Surface::RoofTiles)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
            .collect()
    }

    #[test]
    fn a_roof_behind_merlons_stays_inside_the_parapet_and_under_its_ridge() {
        let building = palace(Sides::Like(Vec::new()), Some(RoofShape::Gabled));
        let mut chunk = Chunk::default();
        super::super::roof(&building, FRONTS, &Style::of(&building), &mut chunk);
        let tiles = tiles(&chunk);
        assert_ne!(tiles.len(), 0);
        // Nothing reaches over the walls (north is -z), nothing is above the
        // ridge the map gives, and the ridge is there, along the front.
        for point in &tiles {
            assert!((-0.01..=20.01).contains(&point.x), "{point}");
            assert!((-10.01..=0.01).contains(&point.z), "{point}");
            assert!(point.y <= 12.001, "{point}");
        }
        let ridge: Vec<&Vec3> = tiles.iter().filter(|p| p.y > 11.99).collect();
        assert!(ridge.iter().all(|p| (p.z + 5.0).abs() < 0.01));
        assert!(ridge.iter().any(|p| p.x < 1.0) && ridge.iter().any(|p| p.x > 19.0));
        // The slopes start at the gutter, behind the parapet and below its top.
        let slopes: Vec<&Vec3> = tiles
            .iter()
            .filter(|p| p.z < -0.5 && p.z > -9.5 && p.x > 0.5 && p.x < 19.5)
            .collect();
        let lowest = slopes.iter().fold(f32::MAX, |low, p| low.min(p.y));
        assert!((lowest - 9.3).abs() < 0.01, "{lowest}");
        // No boxed eaves: there is no overhang to box.
        assert!(
            chunk
                .surfaces()
                .all(|(surface, _)| surface != Surface::Wood)
        );
    }

    #[test]
    fn a_terrace_behind_merlons_is_a_walk_below_the_parapet() {
        let building = palace(Sides::Like(Vec::new()), Some(RoofShape::Flat));
        let mut chunk = Chunk::default();
        super::super::roof(&building, FRONTS, &Style::of(&building), &mut chunk);
        let walk: Vec<Vec3> = chunk
            .surfaces()
            .filter(|(surface, _)| *surface == Surface::Slabs)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
            .collect();
        assert_ne!(walk.len(), 0);
        assert!(walk.iter().all(|p| (p.y - 9.0).abs() < 1e-3));
        assert!(walk.iter().all(|p| p.x > 0.5 && p.x < 19.5));
    }

    #[test]
    fn a_palace_with_merlons_on_its_front_only_keeps_the_roof_of_any_building() {
        let building = palace(Sides::Unmeasured, Some(RoofShape::Gabled));
        let mut chunk = Chunk::default();
        super::super::roof(&building, FRONTS, &Style::of(&building), &mut chunk);
        // The usual roof reaches over the walls.
        assert!(tiles(&chunk).iter().any(|p| p.x < -0.3));
    }
}
