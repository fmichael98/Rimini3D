//! The floors that stand on their own: flights of steps, platforms, podia
//! somebody wrote down ([`City::walkways`]).
//!
//! They are drawn here from the very floors somebody on foot stands on,
//! each a slab of stone with its outline and its height: what carries and
//! what is seen cannot come apart. The floors of a portico belong to the
//! building that has it and are drawn with it (`arcade`, `playhouse`); those
//! of a portico on piers are drawn here too, once the building stands where
//! it stands ([`under_a_house`]).

use glam::{Vec2, Vec3};
use rimini_domain::city::{Building, City};
use rimini_domain::floor::{Floor, Rail, Top, Under};
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;
use rimini_domain::shape::Polygon;

use crate::bridges::{IRON, RAILING};
use crate::building::WallPlane;
use crate::mesh::{Chunk, PLAIN, Surface, Tint, World, shade, tint};
use crate::{DUG_IN, plan, relief};

/// How much darker than its top the sides of a floor are drawn: risers in
/// the shade of their own treads.
const RISER: f32 = 0.9;
/// How much darker the underside of a floor with air below is.
const BELOW: f32 = 0.7;

/// Draws every step and every platform on the ground where it stands.
pub(crate) fn walkways(city: &City, world: &mut World) {
    for walkway in city.walkways() {
        let level = city.ground(walkway.at());
        for floor in walkway.floors() {
            let floor = floor.clone().lifted(level);
            let chunk = world.chunk_at(floor.outline().centroid());
            // Iron that rusted does not shine: it has a surface of its own,
            // whose colour is its own too where the tone is of its mesh.
            let (surface, colour) = match floor.top() {
                Top::Whole => (surface_of(floor.matter()), tint(floor.tone())),
                Top::Rusted => (Surface::Corten, tint(floor.tone())),
                Top::Grated => (Surface::Corten, PLAIN),
            };
            draw(city, &floor, (surface, surface), colour, chunk);
            if floor.top() == Top::Grated {
                grating(&floor, chunk);
            }
        }
        for rail in walkway.rails() {
            railing(rail, level, world);
        }
    }
}

/// The grating in the frame of a floor of iron: a hair over the sheet the
/// floor is drawn as, a hand inside its edge, its bars along its first side.
/// No two boards have rusted the same.
fn grating(floor: &Floor, chunk: &mut Chunk) {
    /// How wide the frame is, and how far over it the grating lies.
    const FRAME: f32 = 0.045;
    const OVER: f32 = 0.004;
    let Some((from, along)) = floor.outline().edges().find_map(|(from, to)| {
        let along = (to - from).try_normalize()?;
        Some((from, along))
    }) else {
        return;
    };
    let whole = plan::region_of(floor.outline(), &[]);
    let inside = plan::grown(&[whole], -FRAME);
    let (points, indices) = plan::triangles(&inside);
    let seed = u64::from(from.x.to_bits()) << 32 | u64::from(from.y.to_bits());
    let light = DetRng::new(seed ^ 0x4752_4154_4544).range(0.92, 1.12);
    let tile = Surface::Grating.tile_metres();
    let mesh = chunk.surface(Surface::Grating);
    for corner in indices.as_chunks::<3>().0 {
        let corners = [0, 1, 2].map(|index| points.get(corner[index] as usize).copied());
        let [Some(a), Some(b), Some(c)] = corners else {
            continue;
        };
        mesh.triangle(
            [a, b, c].map(|point| to_world(point, floor.height() + OVER)),
            [a, b, c].map(|point| {
                let off = point - from;
                Vec2::new(off.dot(along), off.perp_dot(along)) / tile
            }),
            shade(tint(floor.tone()), light),
        );
    }
}

/// A railing on steps or on a floor: its posts, a handrail over them and a
/// rail half way up, which climb with the steps. One that somebody looked at
/// has its colour, and wires in place of the lower rail.
fn railing(rail: &Rail, level: f32, world: &mut World) {
    /// How thick a wire is, and the lowest and the highest of them, as parts
    /// of the height of the railing.
    const WIRE: f32 = 0.006;
    const WIRES: (f32, f32) = (0.16, 0.84);
    const STEEL: Tint = [0.62, 0.63, 0.64, 1.0];
    let tile = Surface::Metal.tile_metres();
    let (height, thick) = RAILING;
    let posts = &rail.posts;
    let colour = rail.look.map_or(IRON, |look| tint(look.colour));
    let mut bar = |at: Vec2, base: Vec3, along: Vec3, size: Vec3, colour: Tint| {
        let mesh = world.chunk_at(at).made_of(Surface::Metal, Matter::Iron);
        mesh.slab(base, along, size, tile, colour);
    };
    for (at, foot) in posts {
        let size = Vec3::new(0.05, height, thick);
        bar(*at, to_world(*at, level + foot), Vec3::X, size, colour);
    }
    for pair in posts.windows(2) {
        let [a, b] = [pair[0], pair[1]].map(|(at, foot)| to_world(at, level + foot));
        let middle = pair[0].0.midpoint(pair[1].0);
        let mut across = |up: f32, (deep, wide): (f32, f32), colour: Tint| {
            let size = Vec3::new(a.distance(b), deep, wide);
            let foot = a.midpoint(b) + Vec3::Y * (up - deep);
            bar(middle, foot, b - a, size, colour);
        };
        across(height, (0.05, thick), colour);
        let Some(look) = rail.look else {
            across(height * 0.55, (0.03, thick), colour);
            continue;
        };
        for wire in 0..look.wires {
            let share = f32::from(wire) / f32::from(look.wires.max(2) - 1);
            let up = height * (WIRES.0 + (WIRES.1 - WIRES.0) * share);
            across(up, (WIRE, WIRE), STEEL);
        }
    }
}

/// How a floor of its own is drawn: slabs of stone, unless it is of iron, of
/// brick (the pale one, which takes the colour that was seen) or of marble,
/// smooth and pale.
fn surface_of(matter: Matter) -> Surface {
    match matter {
        Matter::Iron => Surface::Metal,
        Matter::Brick => Surface::PaleBrick,
        Matter::Wood => Surface::Wood,
        Matter::Marble => Surface::Marble,
        _ => Surface::Slabs,
    }
}

/// The floor and the steps of the portico on piers a house stands on, if it
/// has one; `level` is the height the house stands at.
pub(crate) fn under_a_house(city: &City, building: &Building, level: f32, chunk: &mut Chunk) {
    let Some(portico) = building.seen().and_then(|(_, seen)| seen.portico()) else {
        return;
    };
    let ground = |point: Vec2| city.ground(point) - level;
    for floor in portico.floors(&ground) {
        // Paved like a pavement, faced towards the street like its piers.
        let floor = floor.lifted(level);
        let colour = tint(floor.tone());
        draw(
            city,
            &floor,
            (Surface::Slabs, Surface::Marble),
            colour,
            chunk,
        );
    }
}

/// The direction of the longest side of an outline.
fn longest(outline: &Polygon) -> Vec2 {
    outline
        .edges()
        .max_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1)))
        .and_then(|(from, to)| (to - from).try_normalize())
        .unwrap_or(Vec2::X)
}

/// A floor: its top, its sides down into the ground (or to its underside)
/// in the stone they are faced with, and its underside when there is air
/// below.
fn draw(
    city: &City,
    floor: &Floor,
    (paved, facing): (Surface, Surface),
    colour: Tint,
    chunk: &mut Chunk,
) {
    let mesh = chunk.made_of(paved, floor.matter());
    let tile = paved.tile_metres();
    let height = floor.height();
    let region = plan::region_of(floor.outline(), &[]);
    let (points, indices) = plan::triangles(std::slice::from_ref(&region));
    // Its slabs run along its longest side, not by the compass.
    let along = longest(floor.outline());
    let laid = |point: Vec2| Vec2::new(point.dot(along), point.perp_dot(along)) / tile;
    let below = match floor.under() {
        Under::Solid => None,
        Under::Open(below) => Some(below),
    };
    // Boards run along the first side somebody told; stone lies by the compass.
    let first = floor.outline().edges().next();
    let run = first
        .filter(|_| floor.matter() == Matter::Wood)
        .and_then(|(from, to)| (to - from).try_normalize())
        .unwrap_or(Vec2::X);
    let turned = |point: Vec2| Vec2::new(point.dot(run), run.perp_dot(point));
    for corner in indices.as_chunks::<3>().0 {
        let corners = [0, 1, 2].map(|index| points.get(corner[index] as usize).copied());
        let [Some(a), Some(b), Some(c)] = corners else {
            continue;
        };
        mesh.triangle(
            [a, b, c].map(|point| to_world(point, height)),
            [a, b, c].map(laid),
            colour,
        );
        if let Some(below) = below {
            mesh.triangle(
                [a, c, b].map(|point| to_world(point, below)),
                [a, c, b].map(laid),
                shade(colour, BELOW),
            );
        }
    }
    // The outline has the floor on its left: its sides look outwards.
    let mesh = chunk.made_of(facing, floor.matter());
    let tile = facing.tile_metres();
    let terrain = city.terrain();
    let mut offset = 0.0;
    for (from, to) in floor.outline().edges() {
        let Some(direction) = (to - from).try_normalize() else {
            continue;
        };
        let wall = WallPlane::new(from, direction, offset);
        // Stretch by stretch, down to where the ground is under each.
        // Of the ground, the lowest a hand before it counts too: at the edge
        // of a quay a floor stands on the street, and its side goes down to
        // the quay.
        let before = Vec2::new(direction.y, -direction.x) * 0.1;
        for pair in relief::along(terrain, from, to).windows(2) {
            let lowest = [0.02, 0.5, 0.98]
                .map(|share| pair[0].lerp(pair[1], share))
                .into_iter()
                .flat_map(|point| [point, point + before])
                .map(|point| terrain.height_at(point))
                .fold(f32::INFINITY, f32::min);
            let foot = |point: Vec2| {
                below.unwrap_or_else(|| terrain.height_at(point).min(lowest) - DUG_IN)
            };
            wall.sloped(
                mesh,
                tile,
                (from.distance(pair[0]), from.distance(pair[1])),
                (foot(pair[0]).min(height), foot(pair[1]).min(height)),
                (height, height),
                shade(colour, RISER),
            );
        }
        offset += from.distance(to);
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::floor::{PALE_STONE, Walkway, fixtures};

    use super::*;

    /// The highest level triangle over a point of the plan, if any.
    fn top_at(world: &World, point: Vec2) -> Option<f32> {
        let mut top: Option<f32> = None;
        for (_, chunk) in world.chunks() {
            for (_, _, mesh) in chunk.pieces() {
                for corners in mesh.indices.chunks(3) {
                    let corners =
                        [0, 1, 2].map(|at| Vec3::from_array(mesh.positions[corners[at] as usize]));
                    let level = (corners[0].y - corners[1].y).abs() < 1e-4
                        && (corners[0].y - corners[2].y).abs() < 1e-4;
                    let plan = corners.map(|corner| Vec2::new(corner.x, -corner.z));
                    let side = |a: Vec2, b: Vec2| (b - a).perp_dot(point - a);
                    let turns = [
                        side(plan[0], plan[1]),
                        side(plan[1], plan[2]),
                        side(plan[2], plan[0]),
                    ];
                    let over = turns.iter().all(|turn| *turn >= 0.0)
                        || turns.iter().all(|turn| *turn <= 0.0);
                    if level && over {
                        top = Some(top.map_or(corners[0].y, |top| top.max(corners[0].y)));
                    }
                }
            }
        }
        top
    }

    #[test]
    fn steps_somebody_wrote_down_are_drawn_where_one_stands_on_them() {
        let mut parts = fixtures::sloping_square_parts();
        let foot = (Vec2::new(40.0, -20.0), Vec2::new(44.0, -20.0));
        let slab = [(60.0, -20.0), (64.0, -20.0), (64.0, -16.0), (60.0, -16.0)]
            .map(|(x, y)| Vec2::new(x, y));
        let slab = Floor::new(slab, 3.0, Under::Open(2.8), Matter::Paving).expect("a slab");
        parts.walkways = vec![
            Walkway::steps(foot, 5, (0.32, 0.16), PALE_STONE).expect("steps"),
            Walkway::platform(slab),
        ];
        let porticoes = City::new(fixtures::sloping_square_parts()).expect("a square");
        let city = City::new(parts).expect("a square");
        let mut world = World::default();
        walkways(&city, &mut world);
        let own = &city.floors()[porticoes.floors().len()..];
        assert_eq!(own.len(), 6);
        for (index, floor) in own.iter().enumerate() {
            // Near its riser, where the next step does not cover it yet.
            let on_it = floor.outline().points()[0] + Vec2::new(0.5, 0.1);
            let top = top_at(&world, on_it).expect("something drawn");
            assert!((top - floor.height()).abs() < 1e-4, "{index}: {top}");
            if floor.under() == Under::Solid {
                assert!((city.standing(on_it).height() - top).abs() < 1e-4);
            }
        }
        // Risers go down into the ground: nothing hangs in the air but the
        // slab somebody said has air below, which shows its underside.
        let mut lowest = [f32::INFINITY; 2];
        for (_, chunk) in world.chunks() {
            for (_, mesh) in chunk.surfaces() {
                for [x, y, _] in &mesh.positions {
                    let slab = usize::from(*x > 50.0);
                    lowest[slab] = lowest[slab].min(*y);
                }
            }
        }
        assert!(lowest[0] < city.ground(foot.0) - DUG_IN + 0.1);
        assert!((lowest[1] - city.ground(Vec2::new(62.0, -18.0)) - 2.8).abs() < 0.01);
    }

    #[test]
    fn a_grated_floor_has_its_grating_inside_its_frame_and_the_bars_along_it() {
        use rimini_domain::floor::ascent::Ascent;
        use rimini_domain::shape::Polyline;

        let mut parts = fixtures::sloping_square_parts();
        let line = Polyline::new([Vec2::new(30.0, -30.0), Vec2::new(70.0, -30.0)]).expect("a line");
        let terrain = parts.terrain.clone();
        let ascent = Ascent {
            line: &line,
            width: 1.4,
            count: None,
            gap: 0.1,
            matter: Matter::Iron,
            tone: PALE_STONE,
        };
        let steps = Walkway::climbing(&ascent, &|at| terrain.height_at(at)).expect("a stair");
        let count = steps.floors().len();
        parts.walkways = vec![steps.looking(PALE_STONE, Top::Grated)];
        let city = City::new(parts).expect("a square");
        let mut world = World::default();
        walkways(&city, &mut world);
        let of = |surface: Surface| -> Vec<Vec2> {
            world
                .chunks()
                .flat_map(|(_, chunk)| chunk.surfaces())
                .filter(|(found, _)| *found == surface)
                .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec2::new(p[0], -p[2])))
                .collect()
        };
        let grated = of(Surface::Grating);
        assert_eq!(grated.len(), count * 6, "two triangles each");
        for at in grated {
            // Of a step 1.4 m wide the grating is 1.31 m.
            assert!((line.distance_to(at) - 0.655).abs() < 1e-3, "{at}");
            let feet = city.standing(at).height();
            assert!(feet > city.ground(at), "a step is over the ground");
        }
        // Rust does not shine: none of it is painted as bare metal.
        assert_eq!(of(Surface::Metal), Vec::new());
    }

    #[test]
    fn a_stair_of_the_map_is_drawn_step_by_step_in_what_it_is_made_of() {
        use rimini_domain::floor::ascent::Ascent;
        use rimini_domain::shape::Polyline;

        let mut parts = fixtures::sloping_square_parts();
        let line = Polyline::new([Vec2::new(30.0, -30.0), Vec2::new(70.0, -30.0)]).expect("a line");
        let ascent = |matter| Ascent {
            line: &line,
            width: 2.0,
            count: None,
            gap: 0.0,
            matter,
            tone: PALE_STONE,
        };
        let terrain = parts.terrain.clone();
        for (matter, surface) in [
            (Matter::Iron, Surface::Metal),
            (Matter::Brick, Surface::PaleBrick),
            (Matter::Wood, Surface::Wood),
            (Matter::Marble, Surface::Marble),
            (Matter::Paving, Surface::Slabs),
        ] {
            let stair = Walkway::climbing(&ascent(matter), &|at| terrain.height_at(at));
            parts.walkways = vec![stair.expect("the square slopes")];
            let city = City::new(parts.clone()).expect("a square");
            let mut world = World::default();
            walkways(&city, &mut world);
            let drawn: Vec<_> = world
                .chunks()
                .flat_map(|(_, chunk)| chunk.pieces().map(|(on, of, _)| (on, of)))
                .collect();
            assert!(drawn.iter().all(|it| *it == (surface, matter)), "{drawn:?}");
            // Wherever one is on it, the step one stands on is drawn there.
            for step in 0..34_u8 {
                let at = Vec2::new(31.0 + f32::from(step), -30.3);
                let (top, feet) = (top_at(&world, at), city.standing(at).height());
                assert!(top.is_some_and(|top| (top - feet).abs() < 1e-3), "{at}");
            }
        }
    }
}
