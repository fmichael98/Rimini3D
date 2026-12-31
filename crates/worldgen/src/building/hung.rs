//! What hangs on the walls of a house besides its openings: the pipes that
//! take the rain down, the patches of another stuff or another paint, the
//! boxes of flowers.

use glam::Vec3;
use rimini_domain::city::{Building, WallFinish};
use rimini_domain::hung::{FlowerBox, Hung, Patch, RoofEdge};
use rimini_domain::matter::Matter;

use super::blind_arch::blind_arch;
use super::seen::Placed;
use super::{Run, WallPlane, fittings};
use crate::mesh::{Chunk, Surface, Tint, shade, tint};
use crate::roof::edge::MOUTH;
use crate::shrubs;
use crate::tube::tube;

/// How thick a downpipe is and how far its middle stands out of the wall.
const PIPE: (f32, f32) = (0.045, 0.075);
/// How far down from its head the pipe comes back to the wall.
const BEND: f32 = 0.31;
/// How far out of the wall the gutter is where nobody saw the edge of the
/// roof, and the dark brown of a pipe nobody saw the colour of.
const GUTTER: f32 = 0.6;
const IRON: Tint = [0.04, 0.028, 0.024, 1.0];
/// How far a patch stands out of the wall: paint, and bricks or stone.
const PATCH: (f32, f32) = (0.008, 0.03);
/// A box of flowers: how high and how deep.
const BOX: (f32, f32) = (0.19, 0.2);
const CLAY: Tint = [0.36, 0.14, 0.09, 1.0];
/// How far from the corner a pipe nobody saw comes down.
const FROM_THE_CORNER: f32 = 0.14;

/// The edge of the roof over the walls of a building.
fn edge_of(building: &Building) -> Option<RoofEdge> {
    building.lot()?.look().edge
}

/// Where a pipe starts: how high, and how far out of the wall, under the
/// edge of a roof that starts at `eaves` and reaches `reach` past it.
fn mouth(eaves: f32, reach: f32) -> (f32, f32) {
    (eaves - MOUTH.1 - 0.05 - reach * 0.3, reach + MOUTH.0)
}

/// A pipe down a wall: `at` along the plane, from its head (how high, how
/// far out of the wall) to `foot`.
fn pipe(
    plane: &WallPlane,
    at: f32,
    (foot, head): (f32, (f32, f32)),
    colour: Tint,
    chunk: &mut Chunk,
) {
    let (radius, out) = PIPE;
    let from = plane.at(at, head.0, head.1);
    let end = plane.at(at, foot + 0.1, out);
    let line = [
        from,
        from - Vec3::Y * 0.06,
        plane.at(at, head.0 - BEND, out),
        end,
        // At the foot it turns out onto the paving.
        end + plane.normal * 0.08 - Vec3::Y * 0.07,
    ];
    let mesh = chunk.made_of(Surface::Metal, Matter::Iron);
    tube(mesh, &line, radius, 5, Surface::Metal, colour);
}

/// The pipe of a house with a gutter whose walls nobody measured: at the
/// left end of its front, for who looks at it.
pub(super) fn usual_pipe(run: &Run, building: &Building, chunk: &mut Chunk) {
    let Some((lot, edge)) = building.lot().zip(edge_of(building)) else {
        return;
    };
    let Some(colour) = edge.gutter() else { return };
    let long = run.length();
    if !run.is_front_of(lot) || long < FROM_THE_CORNER * 3.0 {
        return;
    }
    let base = building.base();
    pipe(
        &run.plane,
        run.from + FROM_THE_CORNER,
        (base, mouth(building.eaves(), edge.reach())),
        tint(colour),
        chunk,
    );
}

/// A patch of a wall, around its openings.
fn patch(
    plane: &WallPlane,
    x: (f32, f32),
    base: f32,
    seen: &Patch,
    openings: &[Placed],
    chunk: &mut Chunk,
) {
    let (surface, out) = match seen.finish {
        WallFinish::Plaster => (Surface::Plaster, PATCH.0),
        WallFinish::Brick => (Surface::PaleBrick, PATCH.1),
        WallFinish::Stone => (Surface::Stone, PATCH.1),
    };
    let (low, high) = (base + seen.heights.0, base + seen.heights.1);
    let mut cuts = vec![x.0, x.1];
    let inside = |at: &f32| (x.0..x.1).contains(at);
    cuts.extend(
        openings
            .iter()
            .flat_map(|hole| [hole.x.0, hole.x.1])
            .filter(inside),
    );
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let (mesh, tile, colour) = (
        chunk.surface(surface),
        surface.tile_metres(),
        tint(seen.colour),
    );
    for column in cuts.windows(2) {
        let (across, middle) = ((column[0], column[1]), f32::midpoint(column[0], column[1]));
        let mut from = low;
        for hole in openings
            .iter()
            .filter(|hole| (hole.x.0..hole.x.1).contains(&middle))
        {
            let top = hole.y.0.min(high);
            if top > from {
                plane.rect(mesh, tile, across, (from, top), out, colour);
            }
            from = from.max(hole.y.1);
        }
        if high > from {
            plane.rect(mesh, tile, across, (from, high), out, colour);
        }
    }
    // The ledge on top of bricks that stand out.
    if out > PATCH.0 {
        let q = |at: f32, far: f32| plane.at(at, high, far);
        mesh.quad_mapped(
            [q(x.0, out), q(x.1, out), q(x.1, 0.0), q(x.0, 0.0)],
            plane.along,
            plane.normal,
            tile,
            shade(colour, 1.05),
        );
    }
}

fn flowers(plane: &WallPlane, x: (f32, f32), base: f32, seen: &FlowerBox, chunk: &mut Chunk) {
    let (high, deep) = BOX;
    let middle = plane.at(f32::midpoint(x.0, x.1), base + seen.foot, 0.03 + deep * 0.5);
    let size = Vec3::new(x.1 - x.0, high, deep);
    let surface = Surface::Plaster;
    chunk.made_of(surface, Matter::Terracotta).slab(
        middle,
        plane.along,
        size,
        surface.tile_metres(),
        CLAY,
    );
    let seed = (middle.x * 100.0).to_bits() ^ (middle.z * 100.0).to_bits().rotate_left(9);
    shrubs::in_a_box(
        middle + Vec3::Y * high,
        (plane.along, plane.normal),
        x.1 - x.0,
        seen.flowers,
        u64::from(seed),
        chunk,
    );
}

/// Hangs a thing on its wall: `x` is where it starts and ends along the
/// plane, `openings` those of the wall, from the lowest up.
pub(super) fn hang(
    building: &Building,
    plane: &WallPlane,
    x: (f32, f32),
    thing: &Hung,
    openings: &[Placed],
    chunk: &mut Chunk,
) {
    let base = building.base();
    match thing {
        Hung::Pipe(seen) => {
            let head = match (seen.head, edge_of(building)) {
                (Some(head), _) => (base + head, GUTTER),
                (None, Some(edge)) => mouth(building.eaves(), edge.reach()),
                (None, None) => mouth(building.eaves(), 0.12),
            };
            let colour = seen.colour.map_or(IRON, tint);
            pipe(plane, x.0, (base + seen.foot, head), colour, chunk);
        }
        Hung::Patch(seen) => patch(plane, x, base, seen, openings, chunk),
        Hung::Flowers(seen) => flowers(plane, x, base, seen, chunk),
        // A deep one opens the wall: whoever builds the wall builds it.
        Hung::Arch(seen) if seen.deep.is_some() => {}
        Hung::Arch(seen) => blind_arch(plane, x, base, seen, openings, chunk),
        Hung::Block(seen) => fittings::block(plane, x, base, seen, chunk),
        Hung::Awning(seen) => fittings::awning(plane, x, base, seen, chunk),
        Hung::Wire(seen) => fittings::wire(plane, x, base, seen, chunk),
        Hung::Rustic(seen) => fittings::rustic(plane, x, base, seen, openings, chunk),
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use rimini_domain::city::{BuildingKind, BuildingSpec, City, Colour, ElementId};
    use rimini_domain::fixtures;
    use rimini_domain::hung::{Downpipe, Soffit};
    use rimini_domain::lot::{HouseLook, Lot, LotSpec};
    use rimini_domain::seen::{OpeningKind, OpeningSpec, SeenWallsSpec, Side};
    use rimini_domain::shape::Polygon;

    use super::super::{Style, walls};
    use super::*;

    const RED: Colour = Colour([150, 60, 50]);

    /// The walls of a house 12 m wide and 8 deep, six metres high, its front
    /// to the south, its roof half a metre over it with a gutter.
    fn built(seen: Option<SeenWallsSpec>, gutter: bool) -> Chunk {
        let corners = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        let block = Polygon::new(corners.clone()).expect("a block");
        let edge = RoofEdge::new(0.5, (0.1, 0.1), Soffit::Smooth, RED).expect("an edge");
        let look = HouseLook {
            edge: Some(edge.guttered(gutter.then_some(RED))),
            ..HouseLook::default()
        };
        let front = LotSpec {
            from: Vec2::ZERO,
            to: Vec2::new(12.0, 0.0),
            depth: Some(8.0),
            look,
        };
        let mut spec = BuildingSpec::new(ElementId(5), corners, BuildingKind::House);
        spec.eaves = Some(6.0);
        spec.lot = Some(Lot::new(front, &block, &[]).expect("a house"));
        spec.seen = seen;
        let mut parts = fixtures::district_parts();
        parts.buildings = vec![Building::new(spec).expect("a building")];
        parts.barriers.clear();
        parts.props.clear();
        parts.monuments.clear();
        let city = City::new(parts).expect("a city");
        let house = &city.buildings()[0];
        let mut chunk = Chunk::default();
        walls(&city, house, &Style::of(house), &mut chunk);
        chunk
    }

    fn with(thing: Hung, openings: Vec<OpeningSpec>) -> Chunk {
        let seen = SeenWallsSpec {
            walls: vec![(Side::Front, openings)],
            hung: vec![(Side::Front, thing)],
            ..SeenWallsSpec::default()
        };
        built(Some(seen), false)
    }

    /// The triangles of a surface: their corners, east, up, south.
    fn faces(chunk: &Chunk, wanted: Surface) -> Vec<[Vec3; 3]> {
        chunk
            .surfaces()
            .filter(|(surface, _)| *surface == wanted)
            .flat_map(|(_, mesh)| {
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|face| face.map(|index| Vec3::from(mesh.positions[index as usize])))
            })
            .collect()
    }

    #[test]
    fn a_pipe_comes_down_from_the_gutter_along_its_wall_to_its_foot() {
        let pipe = Hung::Pipe(Downpipe {
            axis: 3.0,
            foot: 0.4,
            head: None,
            colour: Some(RED),
        });
        let points: Vec<Vec3> = faces(&with(pipe, Vec::new()), Surface::Metal).concat();
        assert_ne!(points, []);
        for point in &points {
            assert!((point.x - 3.0).abs() < 0.06, "{point}");
            // Out of the wall, never in it, and no farther than the gutter.
            assert!(point.z > 0.02 && point.z < 0.65, "{point}");
            assert!(point.y > 0.4 && point.y < 6.0, "{point}");
            if (1.0..4.5).contains(&point.y) {
                assert!(point.z < 0.13, "{point}");
            }
        }
        assert!(points.iter().any(|p| p.y > 5.6 && p.z > 0.45));
        assert!(points.iter().any(|p| p.y < 0.5));
    }

    #[test]
    fn a_house_nobody_measured_has_one_pipe_if_it_has_a_gutter() {
        let pipes = |gutter: bool| faces(&built(None, gutter), Surface::Metal).concat();
        assert!(pipes(false).iter().all(|p| p.y < 5.0));
        let down: Vec<Vec3> = pipes(true).into_iter().filter(|p| p.y > 5.5).collect();
        assert_ne!(down, []);
        // At the left end of the front, for who looks at it.
        assert!(down.iter().all(|p| p.x < 0.3 && p.z > 0.0), "{down:?}");
    }

    #[test]
    fn a_patch_covers_its_piece_of_the_wall_and_leaves_the_openings_free() {
        let door = OpeningSpec::plain(OpeningKind::Door, 4.0, (0.0, 2.2), 1.0);
        let window = OpeningSpec::plain(OpeningKind::Window, 6.0, (1.0, 2.0), 1.0);
        let patch = Hung::Patch(Patch {
            axis: 5.0,
            heights: (0.0, 1.5),
            width: 4.0,
            finish: WallFinish::Brick,
            colour: RED,
        });
        let chunk = with(patch, vec![door, window]);
        let mut area = 0.0;
        for [a, b, c] in faces(&chunk, Surface::PaleBrick) {
            let across = (b - a).cross(c - a) * 0.5;
            let upright = across.y.abs() < 1e-5;
            if !upright {
                continue;
            }
            area += across.length();
            let middle = (a + b + c) / 3.0;
            assert!((middle.z - PATCH.1).abs() < 1e-3, "{middle}");
            assert!((3.0..7.0).contains(&middle.x) && middle.y < 1.5, "{middle}");
            assert!(!(3.5..4.5).contains(&middle.x), "over the door: {middle}");
            let window = (5.5..6.5).contains(&middle.x) && middle.y > 1.0;
            assert!(!window, "over the window: {middle}");
        }
        // Four by one and a half, less what the door and the window take.
        assert!((area - (6.0 - 1.5 - 0.5)).abs() < 1e-3, "{area}");
    }

    #[test]
    fn a_box_of_flowers_hangs_at_its_height_and_is_in_flower() {
        let lilac = Colour([130, 140, 220]);
        let box_ = |flowers: Option<Colour>| {
            Hung::Flowers(FlowerBox {
                axis: 5.0,
                foot: 3.0,
                width: 1.2,
                flowers,
            })
        };
        let bare = built(Some(SeenWallsSpec::default()), false);
        let green = with(box_(None), Vec::new());
        let blooming = with(box_(Some(lilac)), Vec::new());
        assert!(green.triangle_count() > bare.triangle_count() + 30);
        assert!(blooming.triangle_count() < bare.triangle_count() + 400);
        for chunk in [&green, &blooming] {
            for point in faces(chunk, Surface::Fronds).concat() {
                assert!((point.x - 5.0).abs() < 1.0, "{point}");
                assert!((2.2..3.8).contains(&point.y) && point.z < 0.7, "{point}");
            }
        }
        // Always the same one.
        let again = with(box_(Some(lilac)), Vec::new());
        assert_eq!(
            faces(&again, Surface::Fronds),
            faces(&blooming, Surface::Fronds)
        );
    }
}
