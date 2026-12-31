//! The walls of a palace that are not its front on the arcade, when they
//! are made like it: the same wall, pierced by rows of windows at an even
//! pitch, the same string course, the same crown going round.

use glam::Vec3;
use rimini_domain::floor::portico::DOORWAY;
use rimini_domain::front::{Arched, Filling, Openings, SideRow};

use super::wall::{Hole, pierced};
use super::{Parts, Site, Wall, boxed, crown, flank, flight, polifora, rect, wall};
use crate::mesh::{Tint, shade, tint};
use crate::monuments::Frame;

/// How far behind the face of the wall the glass is.
const GLASS: f32 = 0.25;
/// The dark of a room seen through a window.
const DARK: Tint = [0.11, 0.12, 0.14, 1.0];
/// The sill of stone under a window: how far it runs past each jamb, how
/// high it is, how far it stands out.
const SILL: (f32, f32, f32) = (0.08, 0.12, 0.06);

/// A blind: how far behind the face of the wall it hangs, how far over the
/// sill it ends.
const BLIND: (f32, f32) = (0.18, 0.12);

/// The windows of a row that show on a wall seen from `bottom` up.
fn holes(site: &Site, rows: &[SideRow], bottom: f32) -> Vec<Hole> {
    rows.iter()
        .filter(|row| site.floor + row.sill >= bottom + 0.3)
        .filter(|row| site.floor + row.lintel <= site.eaves - 0.2)
        .flat_map(|row| {
            let (half, y) = (
                row.width * 0.5,
                (site.floor + row.sill, site.floor + row.lintel),
            );
            row.middles(site.length)
                .into_iter()
                .map(move |middle| Hole {
                    x: (middle - half, middle + half),
                    y,
                    round: row.round,
                })
        })
        .collect()
}

/// A single opening somebody saw in this wall, as a hole in it.
pub(super) fn hole_of(site: &Site, opening: &Arched) -> Hole {
    Hole {
        x: opening.span(),
        y: (site.floor + opening.sill, site.floor + opening.head),
        round: true,
    }
}

/// What one sees through a doorway: its jambs through the wall and the
/// dark beyond, wider and higher than the opening so that nobody looks
/// past it from below or from one side.
fn doorway(site: &Site, hole: &Hole, parts: &mut Parts) {
    let frame = &site.frame;
    let dark = rect(
        (hole.x.0 - DOORWAY, hole.x.1 + DOORWAY),
        (hole.y.0, hole.y.1 + DOORWAY),
    );
    frame.upright(&mut parts.glass, -1.0, DOORWAY, &dark, DARK);
    let jambs_end = hole.y.1 - (hole.x.1 - hole.x.0) * 0.5;
    let inside = shade(site.brick, 0.7);
    for (jamb, inwards) in [(hole.x.0, frame.x), (hole.x.1, -frame.x)] {
        let side = [
            frame.at(jamb, hole.y.0, 0.0),
            frame.at(jamb, hole.y.0, DOORWAY),
            frame.at(jamb, jambs_end, DOORWAY),
            frame.at(jamb, jambs_end, 0.0),
        ];
        Frame::panel(&mut parts.wall, side, inwards, frame.z, inside);
    }
    let threshold = [
        frame.at(hole.x.0, hole.y.0, 0.0),
        frame.at(hole.x.1, hole.y.0, 0.0),
        frame.at(hole.x.1, hole.y.0, DOORWAY),
        frame.at(hole.x.0, hole.y.0, DOORWAY),
    ];
    Frame::panel(
        &mut parts.stone,
        threshold,
        Vec3::Y,
        frame.x,
        shade(site.stone, 0.8),
    );
}

/// What one sees through a window: its jambs and its sill through the
/// wall, the dark glass, a sill of stone under it.
fn window(site: &Site, hole: &Hole, parts: &mut Parts) {
    let frame = &site.frame;
    // Under a round head the glass goes on behind the wall: from below
    // nobody looks over it.
    let over = if hole.round { GLASS } else { 0.0 };
    let glass = rect(hole.x, (hole.y.0, hole.y.1 + over));
    frame.upright(&mut parts.glass, -1.0, GLASS, &glass, DARK);
    // Where a round head starts the jambs end: the wall closes above them.
    let jambs_end = if hole.round {
        hole.y.1 - (hole.x.1 - hole.x.0) * 0.5
    } else {
        hole.y.1
    };
    let inside = shade(site.brick, 0.8);
    for (jamb, inwards) in [(hole.x.0, frame.x), (hole.x.1, -frame.x)] {
        let side = [
            frame.at(jamb, hole.y.0, 0.0),
            frame.at(jamb, hole.y.0, GLASS),
            frame.at(jamb, jambs_end, GLASS),
            frame.at(jamb, jambs_end, 0.0),
        ];
        Frame::panel(&mut parts.wall, side, inwards, frame.z, inside);
    }
    let levels = [(hole.y.0, Vec3::Y, true), (hole.y.1, -Vec3::Y, !hole.round)];
    for (level, inwards, flat) in levels {
        if flat {
            let side = [
                frame.at(hole.x.0, level, 0.0),
                frame.at(hole.x.1, level, 0.0),
                frame.at(hole.x.1, level, GLASS),
                frame.at(hole.x.0, level, GLASS),
            ];
            Frame::panel(&mut parts.wall, side, inwards, frame.x, inside);
        }
    }
    let (past, high, out) = SILL;
    let sill = [
        (hole.x.0 - past, hole.x.1 + past),
        (hole.y.0 - high, hole.y.0),
        (-out, 0.0),
    ];
    boxed(&mut parts.stone, frame, sill, true, site.stone);
}

/// What stands in a single opening: the dark of a doorway, or a window
/// with its jambs, its glass and its sill.
pub(super) fn single(site: &Site, opening: &Arched, parts: &mut Parts) {
    let hole = hole_of(site, opening);
    match opening.filling {
        Filling::Doorway => doorway(site, &hole, parts),
        Filling::Glass => window(site, &hole, parts),
        Filling::Blind => {
            window(site, &hole, parts);
            blind(site, &hole, parts);
        }
    }
}

/// A blind drawn down in front of the glass of a window, down to a hand
/// over its sill; the wall hides what of it is beyond the round head.
fn blind(site: &Site, hole: &Hole, parts: &mut Parts) {
    let cloth = rect(hole.x, (hole.y.0 + BLIND.1, hole.y.1 + GLASS));
    let colour = tint(site.front.blinds());
    site.frame
        .upright(&mut parts.blinds, -1.0, BLIND.0, &cloth, colour);
}

/// Whether two boxes on the wall keep clear of each other.
fn clear(hole: &Hole, (x, y): ((f32, f32), (f32, f32))) -> bool {
    hole.x.1 + 0.2 <= x.0 || x.1 + 0.2 <= hole.x.0 || hole.y.1 <= y.0 || y.1 <= hole.y.0
}

/// What a wall like the front meets at its foot and at its top.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ends {
    /// Where it shows from: the ground, or the top of what stands against it.
    pub(super) bottom: f32,
    /// Where an arm of the portico opens through it.
    pub(super) exit: Option<(f32, f32)>,
    /// The gable it is part of: where on it it starts, how long the whole
    /// of it is, how much its parapet climbs.
    pub(super) gable: Option<(f32, f32, f32)>,
}

/// Builds a wall like the front from `bottom` up (the ground, or the top
/// of the building that stands against it): the wall with its windows,
/// the string course, the cornice or the merlons, the stones under them.
/// `seen` is what somebody saw open in this very wall: the windows of the
/// rows give way to it, and what `ends.bottom` hides is not opened.
pub(super) fn build(
    site: &Site,
    rows: &[SideRow],
    seen: &Openings,
    Ends {
        bottom,
        exit,
        gable,
    }: Ends,
    parts: &mut Parts,
) {
    let (front, frame) = (site.front, &site.frame);
    if site.eaves - bottom < 0.2 {
        return;
    }
    let shows = |sill: f32| site.floor + sill >= bottom - 0.01;
    let polifore: Vec<_> = seen
        .polifore
        .iter()
        .filter(|window| shows(window.sill))
        .collect();
    let arched: Vec<_> = seen
        .arched
        .iter()
        .filter(|opening| shows(opening.sill))
        .collect();
    let taken: Vec<_> = seen
        .boxes()
        .map(|(x, y)| (x, (site.floor + y.0, site.floor + y.1)))
        .collect();
    let mut holes = holes(site, rows, bottom);
    holes.retain(|hole| taken.iter().all(|taken| clear(hole, *taken)));
    let of_rows = holes.len();
    holes.extend(
        polifore
            .iter()
            .flat_map(|window| polifora::holes(site, window)),
    );
    holes.extend(arched.iter().map(|opening| hole_of(site, opening)));
    let exit = exit.map(|span| flank::way_out(site, span));
    holes.extend(exit);
    // A wall that stands on the ground goes down to where the ground is.
    let foot = if bottom <= site.ground + 0.1 {
        site.under_the_wall()
    } else {
        bottom
    };
    let face = ((0.0, site.length), (foot, site.eaves));
    pierced(
        &mut parts.wall,
        frame,
        (-1.0, 0.0),
        face,
        &holes,
        site.brick,
    );
    for hole in &holes[..of_rows] {
        window(site, hole, parts);
    }
    for window in polifore {
        polifora::build(site, window, parts);
    }
    for opening in arched {
        single(site, opening, parts);
    }
    if let Some(exit) = &exit {
        flank::out(site, exit, parts);
    }
    // A flight of steps stands on the ground: not where a neighbour does.
    if let Some(stair) = seen.stair.filter(|_| bottom <= site.ground + 0.1) {
        flight::build(site, &stair, parts);
    }
    // Along a flank they were run with those of the front.
    if site.wall != Wall::Flank {
        let path = [(0.0, 0.0), (site.length, 0.0)];
        wall::courses(site, &path, bottom, &mut parts.stone);
    }
    let stones: Vec<_> = front
        .stones()
        .iter()
        .filter(|row| site.floor + row.foot >= bottom)
        .filter_map(|row| row.along(site.length))
        .collect();
    if let (Some(gable), Some(merlons)) = (gable, front.battlements()) {
        // A gable has its merlons, and nothing that runs level under them.
        if let Some(merlons) = merlons.along(front.length(), gable.1) {
            crown::gabled(site, &merlons, gable, parts);
        }
        return;
    }
    crown::putlogs(site, bottom, &taken, &mut parts.wall);
    let merlons = front
        .battlements()
        .and_then(|merlons| merlons.along(front.length(), site.length));
    crown::along(site, &stones, merlons, parts);
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use rimini_domain::city::{
        Building, BuildingKind, BuildingSpec, Colour, ElementId, RoofShape, WallFinish,
    };
    use rimini_domain::front::{
        ArcadeFrontSpec, ArchShape, Battlements, Crown, Flight, Merlon, Order, Polifora, Relief,
        SideWall, Sides, Stair,
    };

    use super::super::{Stretch, front, side};
    use super::*;
    use crate::building::Style;
    use crate::mesh::{Chunk, Surface};

    const SOUTH: Vec2 = Vec2::new(0.0, -1.0);

    fn bifora(axis: f32) -> Polifora {
        Polifora {
            axis,
            lights: 2,
            pitch: 0.68,
            sill: 26.4,
            springing: 27.5,
            head: 27.78,
            blind: None,
        }
    }

    fn arched(sill: f32, head: f32, width: f32, door: bool) -> Arched {
        Arched {
            axis: 1.55,
            sill,
            head,
            width,
            filling: if door {
                Filling::Doorway
            } else {
                Filling::Glass
            },
        }
    }

    /// What dresses a building of brick with merlons: `bays` arches on the
    /// wall that looks south (none: no arcade at all).
    fn dressed(
        bays: u8,
        merlons: Battlements,
        sides: Sides,
        walls: Vec<SideWall>,
    ) -> ArcadeFrontSpec {
        ArcadeFrontSpec {
            towards: SOUTH,
            bays,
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
            polifore: if bays == 0 {
                vec![bifora(1.55)]
            } else {
                Vec::new()
            },
            course: None,
            stone: Colour::WHITE,
            blinds: Colour::WHITE,
            relief: Relief {
                sides,
                walls,
                crown: Crown::Battlements(merlons),
                ..Relief::default()
            },
        }
    }

    /// The bell tower of the Arengo as the map draws it: 3.1 m by 4.9 m,
    /// its short face to the south, three merlons on it.
    fn tower() -> Building {
        let merlons = Battlements {
            merlons: 3,
            sill: 30.2,
            top: 31.5,
            width: 0.8,
            shape: Merlon::Swallowtail { notch: 0.55 },
            thick: 0.4,
            dentils: None,
        };
        let walls = vec![
            SideWall {
                towards: SOUTH,
                polifore: Vec::new(),
                arched: vec![arched(0.0, 3.6, 2.0, true), arched(24.4, 25.0, 0.3, false)],
                stair: None,
            },
            SideWall {
                towards: Vec2::X,
                polifore: vec![bifora(2.45)],
                arched: Vec::new(),
                stair: None,
            },
        ];
        let outline = [(0.0, 0.0), (3.1, 0.0), (3.1, 4.9), (0.0, 4.9)];
        Building::new(BuildingSpec {
            height: Some(30.2),
            roof: Some(RoofShape::Flat),
            finish: Some(WallFinish::Brick),
            wall_colour: Some(Colour([220, 198, 173])),
            front: Some(dressed(0, merlons, Sides::Like(Vec::new()), walls)),
            ..BuildingSpec::new(
                ElementId(31),
                outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
                BuildingKind::Tower,
            )
        })
        .expect("a tower")
    }

    /// The triangles of the wall that stand on the plane through `from`
    /// along `along`, as (distance along, height).
    fn face(chunk: &Chunk, surface: Surface, from: Vec2, along: Vec2) -> Vec<[(f32, f32); 3]> {
        let out = Vec2::new(along.y, -along.x);
        chunk
            .surfaces()
            .filter(|(found, _)| *found == surface)
            .flat_map(|(_, mesh)| {
                mesh.indices.chunks(3).map(|corners| {
                    [0, 1, 2].map(|at| Vec3::from_array(mesh.positions[corners[at] as usize]))
                })
            })
            .filter(|corners| {
                corners
                    .iter()
                    .all(|corner| (Vec2::new(corner.x, -corner.z) - from).dot(out).abs() < 1e-3)
            })
            .map(|corners| {
                corners.map(|corner| ((Vec2::new(corner.x, -corner.z) - from).dot(along), corner.y))
            })
            .collect()
    }

    fn points_of(chunk: &Chunk, surface: Surface) -> Vec<Vec3> {
        chunk
            .surfaces()
            .filter(|(found, _)| *found == surface)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
            .collect()
    }

    fn covers(triangle: &[(f32, f32); 3], x: f32, y: f32) -> bool {
        let side = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
        let turns = [
            side(triangle[0], triangle[1]),
            side(triangle[1], triangle[2]),
            side(triangle[2], triangle[0]),
        ];
        turns.iter().all(|turn| *turn >= 0.0) || turns.iter().all(|turn| *turn <= 0.0)
    }

    fn built(building: &Building, from: Vec2, along: Vec2, length: f32) -> Chunk {
        let mut chunk = Chunk::default();
        let stretch = Stretch {
            from,
            along,
            length,
            bottom: 0.0,
        };
        let its_front = building.front().expect("its front");
        side(
            building,
            its_front,
            &Style::of(building),
            &stretch,
            &mut chunk,
        );
        chunk
    }

    #[test]
    fn a_tower_with_no_arcade_is_walled_from_the_ground_and_opens_where_somebody_saw() {
        let tower = tower();
        let style = Style::of(&tower);
        // No arcade is built in place of the wall that looks south.
        let mut nothing = Chunk::default();
        front(
            &tower,
            tower.front().expect("its front"),
            &style,
            &mut nothing,
        );
        assert_eq!(nothing.triangle_count(), 0);
        let south = built(&tower, Vec2::ZERO, Vec2::X, 3.1);
        let wall = face(&south, style.wall, Vec2::ZERO, Vec2::X);
        let wall_at = |x: f32, y: f32| wall.iter().any(|triangle| covers(triangle, x, y));
        // The doorway at its foot, under a round head 2 m wide.
        assert!(!wall_at(1.55, 1.0) && !wall_at(1.55, 3.5) && wall_at(1.55, 3.7));
        assert!(wall_at(0.3, 1.0) && wall_at(0.65, 3.5));
        // The slit, the two lights of the bifora with the stone between them.
        assert!(!wall_at(1.55, 24.6) && wall_at(1.9, 24.6) && wall_at(1.55, 25.2));
        assert!(!wall_at(1.21, 27.0) && !wall_at(1.89, 27.0) && wall_at(1.55, 27.0));
        assert!(wall_at(1.55, 15.0) && wall_at(1.55, 29.0));
        // Three merlons with a gap after each, the first flush with the corner.
        assert!(wall_at(0.2, 31.0) && !wall_at(0.975, 31.0) && wall_at(1.35, 31.0));
        assert!(!wall_at(2.125, 31.0) && wall_at(2.9, 31.0));
        // The long face has the merlons that fit it at the same pitch, and its own bifora.
        let east = built(&tower, Vec2::new(3.1, 0.0), Vec2::Y, 4.9);
        let wall = face(&east, style.wall, Vec2::new(3.1, 0.0), Vec2::Y);
        let wall_at = |x: f32, y: f32| wall.iter().any(|triangle| covers(triangle, x, y));
        assert!(!wall_at(2.11, 27.0) && !wall_at(2.79, 27.0) && wall_at(2.45, 27.0));
        assert!(wall_at(2.45, 1.0), "no doorway on this face");
        assert!(wall_at(0.2, 31.0) && wall_at(4.7, 31.0));
    }

    #[test]
    fn the_windows_of_a_row_give_way_to_what_somebody_saw_in_that_wall() {
        let merlons = Battlements {
            merlons: 8,
            sill: 20.9,
            top: 22.42,
            width: 1.43,
            shape: Merlon::Square,
            thick: 0.6,
            dentils: None,
        };
        let row = SideRow {
            sill: 10.5,
            lintel: 12.4,
            width: 1.2,
            pitch: 4.0,
            round: true,
        };
        let quadrifora = Polifora {
            axis: 8.6,
            lights: 4,
            pitch: 1.15,
            sill: 10.51,
            springing: 11.87,
            head: 12.37,
            blind: Some(0.12),
        };
        let stair = Flight {
            from: 0.5,
            to: 11.5,
            top: 5.0,
            width: 3.0,
            corner: None,
            trim: rimini_domain::front::Trim::default(),
        };
        let flank = SideWall {
            towards: Vec2::X,
            polifore: vec![quadrifora],
            arched: Vec::new(),
            stair: Some(stair),
        };
        let outline = [(0.0, 0.0), (20.0, 0.0), (20.0, 12.0), (0.0, 12.0)];
        let palace = Building::new(BuildingSpec {
            height: Some(23.9),
            roof_height: Some(3.0),
            finish: Some(WallFinish::Brick),
            wall_colour: Some(Colour([220, 198, 173])),
            front: Some(dressed(3, merlons, Sides::Like(vec![row]), vec![flank])),
            ..BuildingSpec::new(
                ElementId(32),
                outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
                BuildingKind::Civic,
            )
        })
        .expect("a palace");
        let style = Style::of(&palace);
        // The east flank, 12 m: the row alone would have three windows, at
        // 2, 6 and 10 m. The polifora takes the place of the last two.
        assert_eq!(row.middles(12.0), vec![2.0, 6.0, 10.0]);
        let east = built(&palace, Vec2::new(20.0, 0.0), Vec2::Y, 12.0);
        let wall = face(&east, style.wall, Vec2::new(20.0, 0.0), Vec2::Y);
        let wall_at = |x: f32, y: f32| wall.iter().any(|triangle| covers(triangle, x, y));
        assert!(!wall_at(2.0, 11.0), "the window of the row");
        assert!(wall_at(5.7, 11.0) && wall_at(10.95, 11.5));
        let lights: Vec<f32> = quadrifora.lights().collect();
        for &light in &lights {
            assert!(!wall_at(light, 11.0), "light at {light}");
        }
        assert!(wall_at(f32::midpoint(lights[0], lights[1]), 11.0));
        // The flight against it: steps of stone out of the wall (east is +x),
        // none higher than the landing, which is where it was said to be
        // and reaches the end of the flight; the parapet stands a metre over it.
        let steps: Vec<Vec3> = east
            .surfaces()
            .filter(|(found, _)| *found == Surface::Slabs)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
            .collect();
        let highest = steps.iter().fold(0.0_f32, |high, p| high.max(p.y));
        assert!((highest - 5.0).abs() < 1e-3, "{highest}");
        assert!(
            steps
                .iter()
                .all(|p| p.x >= 20.0 - 1e-3 && p.x <= 23.0 + 1e-3)
        );
        assert!(
            steps
                .iter()
                .all(|p| -p.z >= 0.5 - 1e-3 && -p.z <= 11.5 + 1e-3)
        );
        // Low at its foot, at the landing at its end.
        let at = |north: f32| {
            steps
                .iter()
                .filter(|p| (-p.z - north).abs() < 0.2)
                .fold(0.0_f32, |high, p| high.max(p.y))
        };
        assert!(at(0.6) < 0.4 && (at(11.4) - 5.0).abs() < 1e-3);
        // The last step is as wide as a threshold, not a landing.
        assert!((at(10.9) - 5.0).abs() < 1e-3 && at(10.3) < 4.95);
        assert!(at(5.0) > 2.0 && at(5.0) < 3.0, "{}", at(5.0));
        let parapet = points_of(&east, style.wall)
            .into_iter()
            .filter(|p| (p.x - 23.0).abs() < 1e-3)
            .fold(0.0_f32, |high, p| high.max(p.y));
        assert!((parapet - 6.0).abs() < 1e-3, "{parapet}");
        // The west flank has nothing of its own: the row keeps its three windows.
        let west = built(&palace, Vec2::new(0.0, 12.0), -Vec2::Y, 12.0);
        let wall = face(&west, style.wall, Vec2::new(0.0, 12.0), -Vec2::Y);
        let wall_at = |x: f32, y: f32| wall.iter().any(|triangle| covers(triangle, x, y));
        assert!(!wall_at(2.0, 11.0) && !wall_at(6.0, 11.0) && !wall_at(10.0, 11.0));
    }
}
