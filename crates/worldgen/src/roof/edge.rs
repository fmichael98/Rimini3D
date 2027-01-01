//! The edge of a roof somebody saw from the street: how far it reaches past
//! the front and past each side, the rafters under it, its gutter.
//!
//! A house in a row has a neighbour a hand away: its roof reaches over the
//! street and over the yard behind it, not over the roof next door. In a
//! lane four metres wide one walks under these edges.

use glam::{Vec2, Vec3};
use rimini_domain::bent::FrontLine;
use rimini_domain::city::Building;
use rimini_domain::hung::{RoofEdge, Soffit};
use rimini_domain::lot::Lot;
use rimini_domain::math::to_world;

use super::EAVES_BOX;
use crate::mesh::{Chunk, Surface, Tint, shade, tint};
use crate::plan::{Region, intersection, overhung, union};

/// The rafters: how far apart, how wide, how deep, in metres, and how much
/// darker than the boards on them.
const RAFTER: (f32, f32, f32, f32) = (0.58, 0.085, 0.1, 0.86);
/// How far short of the edge a rafter ends.
const SHORT: f32 = 0.05;
/// The gutter: the radius of its half round, and in how many pieces it is.
const GUTTER: (f32, u8) = (0.062, 4);
/// A side a roof reaches past by at least this much looks onto open air.
const OPEN: f32 = 0.25;
/// Farther than any roof reaches: the half planes the edge is cut with.
const FAR: f32 = 200.0;

/// The edge somebody saw of the roof of a building, with its house.
pub(super) fn of(building: &Building) -> Option<(&Lot, RoofEdge)> {
    let lot = building.lot()?;
    Some((lot, lot.look().edge?))
}

/// The colour of what one sees from below.
pub(super) fn colour(building: &Building) -> Option<Tint> {
    of(building).map(|(_, edge)| tint(edge.colour()))
}

/// What the soffit is drawn with: boards, or something smooth and painted.
pub(super) fn surface(building: &Building) -> Surface {
    match of(building) {
        Some((_, edge)) if edge.soffit() == Soffit::Smooth => Surface::Plaster,
        _ => Surface::Wood,
    }
}

/// The footprint of the roof: past the front and the back by the reach of
/// the edge, past each side by its own.
pub(super) fn outer(building: &Building, footprint: &Region) -> Option<Vec<Region>> {
    let (lot, edge) = of(building)?;
    if lot.look().curved {
        // A house that goes round looks onto open air all along.
        let whole = overhung(core::slice::from_ref(footprint), edge.reach());
        return (!whole.is_empty()).then_some(whole);
    }
    let (along, inwards) = (lot.along(), lot.inwards());
    let depth = building
        .outline()
        .points()
        .iter()
        .map(|corner| (*corner - lot.from()).dot(inwards))
        .fold(0.0, f32::max);
    let (left, right) = edge.sides();
    // A box in the measures of the house: along the front, then inwards.
    let area = |x: (f32, f32), y: (f32, f32)| -> Region {
        let at = |x: f32, y: f32| (lot.from() + along * x + inwards * y).to_array();
        vec![vec![at(x.0, y.0), at(x.1, y.0), at(x.1, y.1), at(x.0, y.1)]]
    };
    let across = (-left, lot.width() + right);
    let mut where_wide = vec![area(across, (-FAR, 0.3)), area(across, (depth - 0.3, FAR))];
    if left >= OPEN {
        where_wide.push(area((-left, 0.3), (-FAR, FAR)));
    }
    if right >= OPEN {
        where_wide.push(area((lot.width() - 0.3, lot.width() + right), (-FAR, FAR)));
    }
    let own = core::slice::from_ref(footprint);
    let wide = intersection(
        &overhung(own, edge.reach().max(left).max(right)),
        &where_wide,
    );
    let narrow = overhung(own, left.min(right).min(edge.reach()));
    let both: Vec<Region> = narrow.into_iter().chain(wide).collect();
    let whole = union(&both);
    (!whole.is_empty()).then_some(whole)
}

/// The rafters over the front and the gutters along the front and the back,
/// where the roof comes down to them. `height` is how high the tiles are at
/// a point.
pub(super) fn dress(building: &Building, height: &dyn Fn(Vec2) -> f32, chunk: &mut Chunk) {
    let Some((lot, edge)) = of(building) else {
        return;
    };
    if let Some(line) = building.seen().and_then(|(_, seen)| seen.front_line()) {
        round_gutter(line, edge, height, chunk);
        return;
    }
    let (along, inwards) = (lot.along(), lot.inwards());
    let deepest = building
        .outline()
        .points()
        .iter()
        .map(|corner| (*corner - lot.from()).dot(inwards))
        .fold(0.0, f32::max);
    let (left, right) = edge.sides();
    for (start, out) in [
        (lot.from(), -inwards),
        (lot.from() + inwards * deepest, inwards),
    ] {
        let middle = start + along * (lot.width() * 0.5);
        // At a gable end the roof does not come down to the street.
        if height(middle) - height(middle + out * edge.reach()) < 0.02 {
            continue;
        }
        if edge.soffit() == Soffit::Rafters && out == -inwards {
            rafters((lot, edge), start, height, chunk);
        }
        // Behind a house nobody measured one meets no gutter.
        let seen = out == -inwards || building.seen().is_some();
        if let Some(colour) = edge.gutter().filter(|_| seen) {
            let from = start - along * left + out * edge.reach();
            let to = start + along * (lot.width() + right) + out * edge.reach();
            gutter(
                (from, to),
                out,
                height(middle + out * edge.reach()),
                tint(colour),
                chunk,
            );
        }
    }
}

/// The gutter along the edge of a roof that goes round with its front.
fn round_gutter(line: &FrontLine, edge: RoofEdge, height: &dyn Fn(Vec2) -> f32, chunk: &mut Chunk) {
    let Some(colour) = edge.gutter() else { return };
    let breaks: Vec<f32> = line.breaks().collect();
    for pair in breaks.windows(2) {
        let middle = f32::midpoint(pair[0], pair[1]);
        let [from, to] = [pair[0], pair[1]].map(|along| {
            let spot = line.at(along, middle);
            spot.foot + spot.out * edge.reach()
        });
        let out = line.at(middle, middle).faces;
        let top = height(from.midpoint(to));
        gutter(
            (from, to),
            out.normalize_or(Vec2::X),
            top,
            tint(colour),
            chunk,
        );
    }
}

fn rafters(
    (lot, edge): (&Lot, RoofEdge),
    start: Vec2,
    height: &dyn Fn(Vec2) -> f32,
    chunk: &mut Chunk,
) {
    let (apart, wide, deep, darker) = RAFTER;
    let (along, out) = (lot.along(), -lot.inwards());
    let reach = edge.reach() - SHORT;
    let count = (lot.width() / apart).round().max(1.0);
    let step = lot.width() / count;
    let (surface, colour) = (Surface::Wood, shade(tint(edge.colour()), darker));
    let mesh = chunk.surface(surface);
    let tile = surface.tile_metres();
    let mut index = 0.0;
    while index < count {
        let middle = start + along * (step * (index + 0.5));
        let ends = [middle, middle + out * reach];
        let up = ends.map(|end| height(end) - EAVES_BOX);
        let at = |end: usize, side: f32, down: f32| {
            to_world(ends[end] + along * (wide * 0.5 * side), up[end] - down)
        };
        let (way, across) = (to_world(out, 0.0), to_world(along, 0.0));
        // Its two flanks, its underside, its head.
        for side in [-1.0, 1.0] {
            let mut face = [
                at(0, side, deep),
                at(1, side, deep),
                at(1, side, 0.0),
                at(0, side, 0.0),
            ];
            let normal = (face[1] - face[0]).cross(face[2] - face[0]);
            if normal.dot(across * side) < 0.0 {
                face.reverse();
            }
            mesh.quad_mapped(face, way, Vec3::Y, tile, colour);
        }
        let mut under = [
            at(0, -1.0, deep),
            at(1, -1.0, deep),
            at(1, 1.0, deep),
            at(0, 1.0, deep),
        ];
        if (under[1] - under[0]).cross(under[2] - under[0]).y > 0.0 {
            under.reverse();
        }
        mesh.quad_mapped(under, way, across, tile, colour);
        let mut head = [
            at(1, -1.0, deep),
            at(1, 1.0, deep),
            at(1, 1.0, 0.0),
            at(1, -1.0, 0.0),
        ];
        if (head[1] - head[0]).cross(head[2] - head[0]).dot(way) < 0.0 {
            head.reverse();
        }
        mesh.quad_mapped(head, across, Vec3::Y, tile, colour);
        index += 1.0;
    }
}

/// The railing of a terrace on a roof: how far inside the wall it stands, how
/// far apart its bars are and how thick.
const RAILING: (f32, (f32, f32)) = (0.12, (0.15, 0.016));

/// Where such a railing is: how high its foot and its top are over the roof,
/// and how far it goes along the two sides.
#[derive(Debug, Clone, Copy)]
pub(super) struct Railing {
    levels: (f32, f32),
    back: f32,
}

/// On the parapet of a flat roof, round its front.
pub(super) const ON_A_PARAPET: Railing = Railing {
    levels: (0.45, 1.25),
    back: 3.0,
};
/// On the edge of a roof with a great cornice, as far back as the house goes:
/// there is no parapet to end behind.
pub(super) const ON_A_CORNICE: Railing = Railing {
    levels: (0.0, 1.0),
    back: f32::INFINITY,
};

/// The iron railing somebody saw round the terrace of a house: along its
/// front and its sides.
pub(super) fn railing(building: &Building, top: f32, kind: Railing, chunk: &mut Chunk) {
    let Some((lot, colour)) = building
        .lot()
        .and_then(|lot| Some((lot, lot.look().terrace_rail?)))
    else {
        return;
    };
    let ((foot, head), (inside, (apart, thick))) = (kind.levels, RAILING);
    let back = kind.back.min(lot.depth() - inside);
    let (along, inwards) = (lot.along(), lot.inwards());
    let corner = |x: f32, y: f32| lot.from() + along * x + inwards * y;
    let (left, right) = (inside, lot.width() - inside);
    let (surface, colour) = (Surface::Metal, tint(colour));
    let tile = surface.tile_metres();
    let mesh = chunk.surface(surface);
    // Everything upright and flat, seen from both sides.
    let mut both = |from: Vec2, to: Vec2, (low, high): (f32, f32)| {
        let way = (to_world(to, 0.0) - to_world(from, 0.0)).normalize_or(Vec3::X);
        let face = [
            to_world(from, top + low),
            to_world(to, top + low),
            to_world(to, top + high),
            to_world(from, top + high),
        ];
        mesh.quad_mapped(face, way, Vec3::Y, tile, colour);
        let [a, b, c, d] = face;
        mesh.quad_mapped([b, a, d, c], -way, Vec3::Y, tile, colour);
    };
    for (from, to) in [
        (corner(left, back), corner(left, inside)),
        (corner(left, inside), corner(right, inside)),
        (corner(right, inside), corner(right, back)),
    ] {
        let (long, way) = (from.distance(to), (to - from).normalize_or(along));
        let bars = (long / apart).round().max(1.0);
        let mut bar = 0.0;
        while bar <= bars {
            let at = from + way * (long * bar / bars);
            both(
                at - way * (thick * 0.5),
                at + way * (thick * 0.5),
                (foot, head),
            );
            bar += 1.0;
        }
        both(from, to, (head - 0.04, head));
        both(from, to, (foot + 0.08, foot + 0.11));
    }
}

/// How far out of the edge of the roof and how far under its tiles the
/// middle of the gutter is: for the pipe that starts there.
pub(crate) const MOUTH: (f32, f32) = (GUTTER.0 * 0.9, 0.06);

/// A half-round gutter along an edge at height `top`.
fn gutter((from, to): (Vec2, Vec2), out: Vec2, top: f32, colour: Tint, chunk: &mut Chunk) {
    let (radius, pieces) = GUTTER;
    let long = from.distance(to);
    let (surface, tile) = (Surface::Metal, Surface::Metal.tile_metres());
    let mesh = chunk.surface(surface);
    let (away, rim) = (MOUTH.0, top - MOUTH.1 + radius * 0.6);
    let section = |piece: u8| {
        let turn = core::f32::consts::PI * (1.0 + f32::from(piece) / f32::from(pieces));
        let (sin, cos) = turn.sin_cos();
        (Vec2::new(cos, sin), away + radius * cos, rim + radius * sin)
    };
    let (way, over) = (to_world(out, 0.0), long / tile);
    let mut last: Option<[u32; 2]> = None;
    for piece in 0..=pieces {
        let (normal, x, y) = section(piece);
        let normal = way * normal.x + Vec3::Y * normal.y;
        let v = f32::from(piece) * radius / tile;
        let made = [(from, 0.0), (to, over)].map(|(end, u)| {
            mesh.vertex(to_world(end + out * x, y), normal, Vec2::new(u, v), colour)
        });
        if let Some([a, b]) = last {
            let corner = |index: u32| Vec3::from(mesh.positions[index as usize]);
            let faces_out = (corner(b) - corner(a))
                .cross(corner(made[1]) - corner(a))
                .dot(normal);
            if faces_out > 0.0 {
                mesh.face(a, b, made[1]);
                mesh.face(a, made[1], made[0]);
            } else {
                mesh.face(a, made[1], b);
                mesh.face(a, made[0], made[1]);
            }
        }
        last = Some(made);
    }
    // The dark inside, from above, and its two ends.
    let at = |end: Vec2, x: f32| to_world(end + out * x, rim);
    let mut lid = [
        at(from, away - radius),
        at(to, away - radius),
        at(to, away + radius),
        at(from, away + radius),
    ];
    if (lid[1] - lid[0]).cross(lid[2] - lid[0]).y < 0.0 {
        lid.reverse();
    }
    mesh.quad_mapped(
        lid,
        to_world(to - from, 0.0) / long.max(0.1),
        way,
        tile,
        shade(colour, 0.4),
    );
    for (end, looks) in [(from, from - to), (to, to - from)] {
        let looks = to_world(looks, 0.0);
        let points: Vec<Vec3> = (0..=pieces)
            .map(|piece| {
                let (_, x, y) = section(piece);
                to_world(end + out * x, y)
            })
            .collect();
        for index in 1..points.len() - 1 {
            let mut corners = [points[0], points[index], points[index + 1]];
            if (corners[1] - corners[0])
                .cross(corners[2] - corners[0])
                .dot(looks)
                < 0.0
            {
                corners.swap(1, 2);
            }
            mesh.triangle_mapped(corners, way, Vec3::Y, tile, colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingKind, BuildingSpec, Colour, ElementId, RoofShape};
    use rimini_domain::lot::{HouseLook, LotSpec};
    use rimini_domain::seen::SeenWallsSpec;
    use rimini_domain::shape::Polygon;

    use super::*;
    use crate::building::{Fronts, Style};

    const DARK: Colour = Colour([60, 42, 36]);

    /// A house 12 m wide and 8 deep, six metres to its eaves, its front to
    /// the south, with the edge of the roof somebody saw.
    fn house(shape: RoofShape, look: HouseLook, walls: bool) -> Building {
        let corners = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        let block = Polygon::new(corners.clone()).expect("a block");
        let front = LotSpec {
            from: Vec2::ZERO,
            to: Vec2::new(12.0, 0.0),
            depth: Some(8.0),
            look,
        };
        let mut spec = BuildingSpec::new(ElementId(5), corners, BuildingKind::House);
        spec.eaves = Some(6.0);
        spec.roof = Some(shape);
        spec.lot = Some(Lot::new(front, &block, &[]).expect("a house"));
        spec.seen = walls.then(SeenWallsSpec::default);
        Building::new(spec).expect("a building")
    }

    fn edged(soffit: Soffit, gutter: Option<Colour>) -> HouseLook {
        let edge = RoofEdge::new(0.55, (0.08, 0.4), soffit, DARK).expect("an edge");
        HouseLook {
            edge: Some(edge.guttered(gutter)),
            ..HouseLook::default()
        }
    }

    fn roofed(house: &Building) -> Chunk {
        let mut chunk = Chunk::default();
        let alone = Fronts {
            longest_free: None,
            built_against: 0.0,
        };
        super::super::roof(house, alone, &Style::of(house), &mut chunk);
        chunk
    }

    /// The corners of what is drawn with a surface: east, up, south.
    fn points(chunk: &Chunk, wanted: Surface) -> Vec<Vec3> {
        chunk
            .surfaces()
            .filter(|(surface, _)| *surface == wanted)
            .flat_map(|(_, mesh)| mesh.positions.iter().copied().map(Vec3::from))
            .collect()
    }

    /// Lowest and highest of some numbers.
    fn span(numbers: impl Iterator<Item = f32>) -> (f32, f32) {
        numbers.fold((f32::MAX, f32::MIN), |(low, high), number| {
            (low.min(number), high.max(number))
        })
    }

    #[test]
    fn a_roof_reaches_past_each_side_as_far_as_somebody_saw() {
        // One with a ridge goes past each side by its own; a hipped one comes
        // down to all four walls alike.
        for (shape, sides) in [
            (RoofShape::Gabled, (0.08, 0.4)),
            (RoofShape::Hipped, (0.55, 0.55)),
        ] {
            let house = house(shape, edged(Soffit::Smooth, None), false);
            let tiles = points(&roofed(&house), Surface::RoofTiles);
            let (west, east) = span(tiles.iter().map(|p| p.x));
            let (north, south) = span(tiles.iter().map(|p| p.z));
            assert!((west + sides.0).abs() < 0.01, "{shape:?}: {west}");
            assert!((east - 12.0 - sides.1).abs() < 0.01, "{shape:?}: {east}");
            assert!((south - 0.55).abs() < 0.01, "{shape:?}: {south}");
            assert!((north + 8.55).abs() < 0.01, "{shape:?}: {north}");
        }
    }

    #[test]
    fn rafters_are_under_the_boards_over_the_street_and_a_smooth_edge_has_none() {
        let bare = roofed(&house(
            RoofShape::Gabled,
            edged(Soffit::Smooth, None),
            false,
        ));
        assert_eq!(points(&bare, Surface::Wood), []);
        let chunk = roofed(&house(
            RoofShape::Gabled,
            edged(Soffit::Rafters, None),
            false,
        ));
        // Lower than the boards by as much as a rafter is deep, and only
        // over the street: twenty-one of them, eight corners seen each.
        let wood = points(&chunk, Surface::Wood);
        let boards = span(wood.iter().filter(|p| p.z < -8.0).map(|p| p.y)).0;
        let hanging: Vec<&Vec3> = wood.iter().filter(|p| p.y < boards - 0.02).collect();
        assert_ne!(hanging.len(), 0);
        for point in hanging {
            assert!(point.z > 0.0 && point.z < 0.55, "{point}");
            assert!(point.y > boards - RAFTER.2 - 0.01, "{point}");
            assert!((0.0..=12.0).contains(&point.x), "{point}");
        }
    }

    #[test]
    fn a_gutter_runs_along_the_edge_where_the_roof_comes_down_to_it() {
        let grey = Some(Colour([40, 44, 48]));
        let metal = |shape: RoofShape, walls: bool| {
            let chunk = roofed(&house(shape, edged(Soffit::Smooth, grey), walls));
            points(&chunk, Surface::Metal)
        };
        // Along the whole front, just out of the tiles and under them.
        let front = metal(RoofShape::Gabled, false);
        let (west, east) = span(front.iter().map(|p| p.x));
        assert!((west + 0.08).abs() < 0.01 && (east - 12.4).abs() < 0.01);
        let tiles = 6.0 - 0.55 * rimini_domain::city::ROOF_PITCH;
        for point in &front {
            assert!((0.54..0.68).contains(&point.z), "{point}");
            assert!((tiles - 0.15..tiles + 0.05).contains(&point.y), "{point}");
        }
        // Behind it too, where somebody looked at the house.
        let both = metal(RoofShape::Gabled, true);
        assert_eq!(both.len(), front.len() * 2);
        assert!(both.iter().any(|p| p.z < -8.5));
        // A roof with no edge written has none.
        let plain = house(RoofShape::Gabled, HouseLook::default(), false);
        assert_eq!(points(&roofed(&plain), Surface::Metal), []);
    }

    #[test]
    fn a_terrace_has_the_railing_somebody_saw_on_three_of_its_sides() {
        let railed = |colour: Option<Colour>| {
            let look = HouseLook {
                terrace_rail: colour,
                ..HouseLook::default()
            };
            points(
                &roofed(&house(RoofShape::Flat, look, false)),
                Surface::Metal,
            )
        };
        assert_eq!(railed(None), []);
        let rail = railed(Some(DARK));
        let (low, high) = span(rail.iter().map(|p| p.y));
        assert!((low - 6.45).abs() < 0.01 && (high - 7.25).abs() < 0.01);
        // Inside the walls, along the front and the first metres behind it.
        let (west, east) = span(rail.iter().map(|p| p.x));
        assert!(west > 0.1 && east < 11.9 && east - west > 11.7);
        let (back, front) = span(rail.iter().map(|p| p.z));
        assert!((front + 0.12).abs() < 0.02 && (back + 3.0).abs() < 0.02);
        // On a great cornice there is no parapet: from the floor, and as far
        // back as the house goes.
        let look = HouseLook {
            terrace_rail: Some(DARK),
            ..HouseLook::default()
        };
        let tall = house(RoofShape::Flat, look, false);
        let deep = tall.lot().expect("a house").depth();
        let mut chunk = Chunk::default();
        railing(&tall, 6.0, ON_A_CORNICE, &mut chunk);
        let rail = points(&chunk, Surface::Metal);
        let (low, high) = span(rail.iter().map(|p| p.y));
        assert!((low - 6.0).abs() < 0.01 && (high - 7.0).abs() < 0.01);
        let (back, _) = span(rail.iter().map(|p| p.z));
        assert!((back + deep - 0.12).abs() < 0.02, "{back} of {deep}");
    }
}
