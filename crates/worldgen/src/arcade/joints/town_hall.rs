//! Tests on a town hall like the Podestà and the narrow wing beside it:
//! what closes their arches, what ends them at the top, and that nothing of
//! them hangs in the air over a square that slopes.

use glam::{Vec2, Vec3};
use rimini_domain::city::{Building, BuildingKind, BuildingSpec, Colour, ElementId, WallFinish};
use rimini_domain::front::{
    ArcadeFrontSpec, ArchShape, Arched, Archetti, Battlements, CommonFoot, Crown, Filling, Gothic,
    Grate, HighMerlon, Hood, Merlon, Order, Portal, Putlogs, Ramps, Relief, Respond, Rosette,
    SideWall, Sides, Stair,
};

use super::{Side, floor_of, hanging, on_the_slope};
use crate::arcade::{Stretch, front, side};
use crate::building::Style;
use crate::mesh::{Chunk, Surface};

const SOUTH: Vec2 = Vec2::new(0.0, -1.0);
/// How deep the building is.
const DEEP: f32 = 16.88;

fn building(id: u64, wide: f32, deep: f32, height: (f32, f32), front: ArcadeFrontSpec) -> Building {
    let outline = [(0.0, 0.0), (wide, 0.0), (wide, deep), (0.0, deep)];
    Building::new(BuildingSpec {
        height: Some(height.0),
        roof_height: Some(height.1),
        finish: Some(WallFinish::Brick),
        wall_colour: Some(Colour([217, 197, 171])),
        front: Some(front),
        ..BuildingSpec::new(
            ElementId(id),
            outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
            BuildingKind::Civic,
        )
    })
    .expect("a building")
}

fn merlons(count: u8, sill: f32, top: f32, width: f32) -> Crown {
    Crown::Battlements(Battlements {
        merlons: count,
        sill,
        top,
        width,
        shape: Merlon::Swallowtail { notch: 0.5 },
        thick: 0.5,
        dentils: None,
    })
}

/// The Podestà as it was measured: three pointed arches closed by grates,
/// five windows that do not stand over them, thirteen merlons, gables.
fn podesta() -> Building {
    let window = |axis: f32| Arched {
        axis,
        sill: 9.4,
        head: 11.65,
        width: 1.22,
        filling: Filling::Blind,
    };
    let spec = ArcadeFrontSpec {
        towards: SOUTH,
        bays: 3,
        floor: 1.0,
        steps: 0,
        stair: Stair::Between,
        arch: ArchShape::Pointed { rise: 3.2 },
        springing: 3.1,
        pier: 2.3,
        corners: (4.125, 3.065),
        order: Order::Responds(Respond {
            diameter: 0.4,
            plinth: 0.2,
            capital: 0.35,
        }),
        thick: 0.9,
        depth: 2.0,
        cornice: 7.15,
        rows: Vec::new(),
        polifore: Vec::new(),
        course: None,
        stone: Colour([239, 233, 220]),
        blinds: Colour([160, 76, 63]),
        relief: Relief {
            sides: Sides::Like(Vec::new()),
            walls: vec![SideWall {
                towards: SOUTH,
                polifore: Vec::new(),
                arched: [4.4, 9.15, 13.17, 17.15, 21.63].map(window).to_vec(),
                stair: None,
            }],
            crown: merlons(13, 16.4, 17.95, 0.93),
            archivolt: Some(0.62),
            common_foot: Some(CommonFoot {
                out: 5.36,
                from: 1.33,
                to: 25.0,
            }),
            gothic: Gothic {
                high_merlon: Some(HighMerlon {
                    width: 2.75,
                    top: 19.05,
                }),
                gable: Some(2.7),
                archetti: Some(Archetti {
                    from: 15.05,
                    to: 15.78,
                    pitch: 0.24,
                }),
                grate: Some(Grate {
                    sill: 1.0,
                    gate: Some(1),
                    rosette: Some(Rosette {
                        at: 4.29,
                        side: 0.8,
                    }),
                }),
                carved: true,
                putlogs: Some(Putlogs {
                    first: 0.5,
                    pitch: 2.01,
                    rows: vec![7.25, 9.7, 14.12],
                }),
                ..Gothic::default()
            },
            ..Relief::default()
        },
    };
    building(41, 25.14, DEEP, (19.95, 2.55), spec)
}

/// The wing beside it: one door at the top of two flights, one merlon as
/// wide as the wing.
fn wing() -> Building {
    let spec = ArcadeFrontSpec {
        towards: SOUTH,
        bays: 1,
        floor: 3.0,
        steps: 0,
        stair: Stair::Ramps(Ramps {
            rise: 1.5,
            run: 2.65,
            depth: 2.6,
            beyond: 0.3,
            up: 0.5,
        }),
        arch: ArchShape::Pointed { rise: 1.45 },
        springing: 2.07,
        pier: 0.5,
        corners: (0.41, 0.41),
        order: Order::Responds(Respond {
            diameter: 0.2,
            plinth: 0.1,
            capital: 0.15,
        }),
        thick: 0.6,
        depth: 3.0,
        cornice: 4.3,
        rows: Vec::new(),
        polifore: Vec::new(),
        course: None,
        stone: Colour([239, 233, 220]),
        blinds: Colour::WHITE,
        relief: Relief {
            sides: Sides::Like(Vec::new()),
            crown: merlons(1, 6.3, 6.85, 2.6),
            archivolt: Some(0.3),
            gothic: Gothic {
                high_merlon: Some(HighMerlon {
                    width: 2.6,
                    top: 7.75,
                }),
                brick_bands: Some(Colour([186, 122, 94])),
                portal: Some(Portal {
                    jambs: 0.3,
                    band: 0.75,
                    stones: 0.24,
                    hood: Some(Hood {
                        foot: 4.37,
                        crown: 4.85,
                        width: 0.28,
                    }),
                    gate: Some(1.85),
                }),
                ..Gothic::default()
            },
            ..Relief::default()
        },
    };
    building(43, 2.69, 11.8, (9.35, 0.0), spec)
}

/// The triangles of a surface on an upright plane: `depth` behind the
/// front (south, z = 0) when `flank` is not said, else on the wall at that
/// distance east. Each as (along, up).
fn on_plane(chunk: &Chunk, surface: Surface, depth: f32, flank: Option<f32>) -> Vec<[Vec2; 3]> {
    chunk
        .surfaces()
        .filter(|(found, _)| *found == surface)
        .flat_map(|(_, mesh)| {
            mesh.indices.chunks(3).map(|corners| {
                [0, 1, 2].map(|at| Vec3::from_array(mesh.positions[corners[at] as usize]))
            })
        })
        .filter(|corners| {
            corners.iter().all(|p| match flank {
                None => (p.z + depth).abs() < 1e-3,
                Some(east) => (p.x - east).abs() < 1e-3,
            })
        })
        .map(|corners| corners.map(|p| Vec2::new(if flank.is_some() { -p.z } else { p.x }, p.y)))
        .collect()
}

fn covers(triangles: &[[Vec2; 3]], x: f32, y: f32) -> bool {
    let point = Vec2::new(x, y);
    triangles.iter().any(|[a, b, c]| {
        let turns = [(a, b), (b, c), (c, a)].map(|(p, q)| (*q - *p).perp_dot(point - *p));
        turns.iter().all(|turn| *turn >= 0.0) || turns.iter().all(|turn| *turn <= 0.0)
    })
}

fn built(building: &Building) -> (Chunk, Surface) {
    let style = Style::of(building);
    let mut chunk = Chunk::default();
    front(
        building,
        building.front().expect("its front"),
        &style,
        &mut chunk,
    );
    (chunk, style.wall)
}

#[test]
fn a_town_hall_has_grated_arches_a_gate_and_its_own_windows() {
    let hall = podesta();
    let its_front = hall.front().expect("its front");
    let (chunk, brick) = built(&hall);
    let floor = 1.0;
    let glass = on_plane(&chunk, Surface::Glass, 0.9 * 0.66, None);
    let bars = on_plane(&chunk, Surface::Metal, 0.45, None);
    for (arch, axis) in its_front.axes().enumerate() {
        // Glass up to the point of the arch and no higher; bars before it.
        assert!(covers(&glass, axis, floor + 3.0) && covers(&glass, axis, floor + 6.2));
        assert!(!covers(&glass, axis, floor + 6.4), "above the point");
        assert!(!covers(&glass, axis + 2.0, floor + 5.6), "beside the point");
        // The gate goes down to the floor, the grates to their low wall.
        assert_eq!(covers(&glass, axis + 0.3, floor + 0.5), arch == 1);
        assert_eq!(covers(&bars, axis - 2.0, floor + 0.5), arch == 1);
        assert!(covers(&bars, axis - 2.0, floor + 2.0));
        // In the middle of each the ornament takes the place of the bars:
        // the upright one on the axis stops below it and goes on above.
        let ornament = on_plane(&chunk, Surface::Metal, 0.435, None);
        assert!(covers(&bars, axis, floor + 3.6) && covers(&bars, axis, floor + 4.9));
        assert!(!covers(&bars, axis, floor + 4.55) && !covers(&bars, axis, floor + 4.0));
        assert!(
            covers(&ornament, axis + 0.18, floor + 4.29 + 0.18),
            "a stem"
        );
        assert!(!covers(&ornament, axis + 0.5, floor + 4.29), "beside it");
    }
    // The stones the arches spring from are carved: something of them stands
    // out of the wall, up to where the arch starts and no higher.
    let carved: Vec<Vec3> = chunk
        .surfaces()
        .filter(|(found, _)| *found == Surface::Plaster)
        .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
        .filter(|p| p.z > 0.06 && p.y > floor + 2.7 && p.y < floor + 3.2)
        .collect();
    assert!(carved.len() > 60, "{}", carved.len());
    assert!(carved.iter().all(|p| p.y <= floor + 3.1 + 1e-3));
    // The five windows are where they were measured, their blinds down to a
    // hand over the sill.
    let wall = on_plane(&chunk, brick, 0.0, None);
    let blinds = on_plane(&chunk, Surface::Shutter, 0.18, None);
    for axis in [4.4, 9.15, 13.17, 17.15, 21.63] {
        assert!(!covers(&wall, axis, floor + 10.5), "window at {axis}");
        assert!(covers(&wall, axis, floor + 11.8) && covers(&wall, axis + 0.8, floor + 10.5));
        assert!(covers(&blinds, axis, floor + 10.5) && !covers(&blinds, axis, floor + 9.45));
    }
    // The holes of the scaffolding: thirteen in a row, but where a window is.
    let holes = on_plane(&chunk, brick, -0.008, None);
    let row = |up: f32| {
        (0..13)
            .filter(|hole| covers(&holes, 0.5 + 2.01 * *hole as f32, up))
            .count()
    };
    assert_eq!((row(floor + 14.12), row(floor + 9.7)), (13, 9));
    assert!(
        chunk.triangle_count() < 20_000,
        "{}",
        chunk.triangle_count()
    );
}

#[test]
fn a_town_hall_ends_in_round_horned_merlons_the_middle_one_in_steps() {
    let (chunk, brick) = built(&podesta());
    let wall = on_plane(&chunk, brick, 0.0, None);
    let floor = 1.0;
    // A horn is level at its tip and comes down round to the notch: half
    // way to it a straight cut would be a quarter of a metre down.
    assert!(covers(&wall, 0.05, floor + 17.9) && !covers(&wall, 0.05, floor + 18.0));
    assert!(covers(&wall, 0.23, floor + 17.8) && !covers(&wall, 0.465, floor + 17.5));
    // The merlon in the middle: shoulders as high as the others, a step,
    // its own horns.
    assert!(covers(&wall, 12.2, floor + 18.95) && !covers(&wall, 12.57, floor + 18.6));
    assert!(covers(&wall, 11.7, floor + 18.4) && !covers(&wall, 11.7, floor + 18.6));
    assert!(covers(&wall, 11.25, floor + 17.8) && !covers(&wall, 11.25, floor + 18.1));
    assert!(
        !covers(&wall, 12.57 - 1.6, floor + 17.5),
        "the gap before it"
    );
    // The little arches stand out of the wall under the parapet.
    let out: Vec<Vec3> = chunk
        .surfaces()
        .filter(|(found, _)| *found == brick)
        .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
        .filter(|p| p.z > 0.1 && p.y > floor + 15.0 && p.y < floor + 15.8)
        .collect();
    assert!(out.len() > 1000, "{}", out.len());
    // One merlon alone is the crest of the wing, in the same steps.
    let (chunk, brick) = built(&wing());
    let crest = on_plane(&chunk, brick, 0.0, None);
    assert!(covers(&crest, 1.0, 10.6) && !covers(&crest, 1.345, 10.4));
    assert!(covers(&crest, 0.1, 9.75) && !covers(&crest, 0.1, 9.9));
}

#[test]
fn the_flanks_of_a_town_hall_are_gables_with_climbing_merlons_and_no_cornice() {
    let hall = podesta();
    let style = Style::of(&hall);
    let its_front = hall.front().expect("its front");
    let flank = |from: Vec2, along: Vec2, length: f32| {
        let mut chunk = Chunk::default();
        let stretch = Stretch {
            from,
            along,
            length,
            bottom: 0.0,
        };
        side(&hall, its_front, &style, &stretch, &mut chunk);
        chunk
    };
    let corner = Vec2::new(25.14, 0.0);
    let whole = flank(corner, Vec2::Y, DEEP);
    let wall = on_plane(&whole, style.wall, 0.0, Some(25.14));
    // The parapet: 16.4 m at the corners, 19.1 in the middle; the merlon
    // there ends 1.55 m over it.
    let floor = 1.0;
    let middle = DEEP * 0.5;
    assert!(covers(&wall, middle - 1.0, floor + 18.7) && covers(&wall, 1.3, floor + 16.7));
    assert!(
        !covers(&wall, 1.3, floor + 17.2),
        "a gap after the first merlon"
    );
    assert!(covers(&wall, middle - 0.4, floor + 20.5) && !covers(&wall, middle, floor + 20.3));
    assert!(covers(&wall, 0.05, floor + 17.9) && covers(&wall, DEEP - 0.05, floor + 17.9));
    // Nothing stands out of it: the cornice of the front stops at the corner.
    let out = whole
        .surfaces()
        .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| p[0]))
        .fold(0.0_f32, f32::max);
    assert!(out < 25.14 + 1e-3, "{out}");
    // Drawn in two stretches, as where a neighbour ends, it is the same gable.
    let (near, far) = (
        flank(corner, Vec2::Y, 6.2),
        flank(corner + Vec2::Y * 6.2, Vec2::Y, DEEP - 6.2),
    );
    let pieces: Vec<_> = [near, far]
        .iter()
        .flat_map(|chunk| on_plane(chunk, style.wall, 0.0, Some(25.14)))
        .collect();
    for at in 0..160_u8 {
        let along = 0.05 + 0.105 * f32::from(at);
        for up in [16.2, 17.1, 18.2, 19.4, 20.4] {
            let both = (
                covers(&wall, along, floor + up),
                covers(&pieces, along, floor + up),
            );
            assert_eq!(both.0, both.1, "{along} m along, {up} m up");
        }
    }
    // The west flank, from the back to the front, mirrors it.
    let west = flank(Vec2::new(0.0, DEEP), -Vec2::Y, DEEP);
    let mirrored = on_plane(&west, style.wall, 0.0, Some(0.0));
    assert!(covers(&mirrored, middle + 0.4, floor + 20.5));
}

fn building_thick(city: &rimini_domain::city::City) -> f32 {
    city.buildings()[0].front().expect("its front").thick()
}

#[test]
fn nothing_of_a_town_hall_or_of_the_stair_beside_it_hangs_in_the_air() {
    for building in [podesta(), wing()] {
        let city = on_the_slope(building);
        let floor = floor_of(&city);
        let world = crate::build(&city);
        // Up to the feet of the half columns: the stair is below them. The
        // level bars of the gate, half way through its wall, are held at
        // their ends and not from below.
        let mut found = hanging(&city, &world, Side::Front, floor + 0.21);
        let half_way = building_thick(&city) * 0.5;
        found.retain(|foot| (foot.z + half_way).abs() > 1e-3);
        assert!(
            found.is_empty(),
            "{} pieces hang in the air, the first at {:?}",
            found.len(),
            found[0]
        );
    }
}

#[test]
fn a_wide_pier_has_its_plinths_only_under_the_arches() {
    let (chunk, brick) = built(&podesta());
    let wall = on_plane(&chunk, brick, 0.0, None);
    // From the corner to the first arch the wall of brick goes down to the
    // ground; the stone is under the jamb.
    assert!(covers(&wall, 1.5, 0.3) && covers(&wall, 3.0, 1.1));
    let plinths = on_plane(&chunk, Surface::Plaster, -0.15, None);
    assert!(!covers(&plinths, 1.5, 1.1) && covers(&plinths, 3.9, 1.1));
    assert!(
        !covers(&plinths, 9.72, 1.1) && covers(&plinths, 8.7, 1.1) && covers(&plinths, 10.7, 1.1)
    );
}

#[test]
fn the_doorway_of_the_wing_has_its_jambs_its_hood_and_a_gate_that_is_shut() {
    let wing = wing();
    let (chunk, brick) = built(&wing);
    let floor = 3.0;
    let axis = wing.front().expect("its front").axes().next().expect("one");
    // Blocks of stone beside the opening, up to the springing.
    let stone = on_plane(&chunk, Surface::Plaster, -0.02, None);
    assert!(covers(&stone, axis - 0.935 - 0.15, floor + 1.0));
    assert!(covers(&stone, axis + 0.935 + 0.15, floor + 1.0));
    assert!(!covers(&stone, axis + 0.935 + 0.15, floor + 2.3));
    // The band: three tenths wide at its foot, three quarters at the point.
    let band = on_plane(&chunk, brick, -0.05, None);
    assert!(covers(&band, axis, floor + 3.6) && covers(&band, axis, floor + 4.2));
    assert!(!covers(&band, axis, floor + 4.35));
    assert!(covers(&band, axis - 0.935 - 0.2, floor + 2.15));
    // The white stone at its point.
    let white = on_plane(&chunk, Surface::Plaster, -0.06, None);
    assert!(covers(&white, axis - 0.05, floor + 4.0) && covers(&white, axis + 0.05, floor + 4.0));
    assert!(!covers(&white, axis - 0.3, floor + 4.0));
    // The flat arch from end to end, lower at the ends.
    let hood = on_plane(&chunk, brick, -0.03, None);
    assert!(covers(&hood, 1.345, floor + 5.0) && !covers(&hood, 1.345, floor + 4.6));
    assert!(covers(&hood, 0.05, floor + 4.55) && !covers(&hood, 0.05, floor + 4.95));
    // The gate: bars one sees between, as high as it is and no higher.
    let bars = on_plane(&chunk, Surface::Metal, 0.3, None);
    let x = axis - 0.935 + 0.02 + 0.13;
    assert!(covers(&bars, x, floor + 1.0) && !covers(&bars, x + 0.06, floor + 1.0));
    assert!(!covers(&bars, x, floor + 2.0));
}
