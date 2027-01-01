//! Ready-made palaces on arcades and a square to stand them on: for the
//! tests of walking, here and in the crates that draw and check the world.
//!
//! The palace has the measures of Palazzo Garampi (seven round arches,
//! steps between the piers), the loggia those of the Arengo (six pointed
//! arches, steps as long as the front). Both look south from the line
//! `y = 0`, as their tests expect.

use glam::Vec2;

use crate::canopy::{CanopySpec, Make};
use crate::city::{
    Area, AreaKind, Building, BuildingKind, BuildingSpec, CityParts, Colour, ElementError,
    ElementId, Paving, Place, PlaceKind, RoofShape, Street, StreetKind, WallFinish,
};
use crate::front::{
    ArcadeFrontSpec, ArchShape, Arched, CornerColumn, Filling, Order, Relief, Respond, SideWall,
    Sides, Stair, WindowRow,
};
use crate::geo::LatLon;
use crate::railway::{Platform, Track};
use crate::terrain::Terrain;

fn rectangle(west: f32, south: f32, width: f32, depth: f32) -> Vec<Vec2> {
    vec![
        Vec2::new(west, south),
        Vec2::new(west + width, south),
        Vec2::new(west + width, south + depth),
        Vec2::new(west, south + depth),
    ]
}

/// A palace 41.7 m long with its west corner at the origin.
pub fn palace() -> Result<Building, ElementError> {
    palace_at(Vec2::ZERO, Relief::default())
}

/// The same palace with a column on its pedestal against each end pier.
pub fn columned_palace() -> Result<Building, ElementError> {
    let column = CornerColumn {
        diameter: 0.87,
        foot: 1.5,
        head: 7.2,
    };
    palace_at(
        Vec2::ZERO,
        Relief {
            column: Some(column),
            ..Relief::default()
        },
    )
}

/// The same palace with its floor one step of 78 cm above the square: a
/// step nobody climbs without jumping.
pub fn high_stepped_palace() -> Result<Building, ElementError> {
    palace_with(Vec2::ZERO, Relief::default(), 1)
}

fn palace_at(corner: Vec2, relief: Relief) -> Result<Building, ElementError> {
    palace_with(corner, relief, 4)
}

fn palace_with(corner: Vec2, relief: Relief, steps: u8) -> Result<Building, ElementError> {
    let spec = BuildingSpec {
        height: Some(24.3),
        roof_height: Some(4.9),
        finish: Some(WallFinish::Brick),
        wall_colour: Some(Colour([224, 209, 183])),
        front: Some(ArcadeFrontSpec {
            towards: Vec2::new(0.0, -1.0),
            bays: 7,
            floor: 0.78,
            steps,
            springing: 5.56,
            pier: 1.77,
            stair: Stair::Between,
            arch: ArchShape::Round,
            corners: (1.97, 1.97),
            order: Order::Pilasters,
            polifore: Vec::new(),
            thick: 1.4,
            depth: 6.0,
            cornice: 8.58,
            rows: vec![WindowRow {
                sill: 9.79,
                lintel: 12.89,
                width: 1.46,
                hooded: true,
                recess: 0.2,
            }],
            course: None,
            stone: Colour([240, 240, 230]),
            blinds: Colour([172, 60, 76]),
            relief,
        }),
        ..BuildingSpec::new(
            ElementId(9001),
            rectangle(corner.x, corner.y, 41.7, 20.0),
            BuildingKind::Civic,
        )
    };
    Building::new(spec)
}

/// A loggia 39 m long with its west corner at the origin.
pub fn loggia() -> Result<Building, ElementError> {
    loggia_at(Vec2::ZERO)
}

fn loggia_at(corner: Vec2) -> Result<Building, ElementError> {
    let spec = BuildingSpec {
        height: Some(23.9),
        roof_height: Some(2.0),
        finish: Some(WallFinish::Brick),
        wall_colour: Some(Colour([220, 198, 173])),
        front: Some(ArcadeFrontSpec {
            towards: Vec2::new(0.0, -1.0),
            bays: 6,
            floor: 1.0,
            steps: 4,
            stair: Stair::Along { tread: 0.45 },
            arch: ArchShape::Pointed { rise: 2.6 },
            springing: 3.55,
            pier: 1.49,
            corners: (2.55, 2.9),
            order: Order::Responds(Respond {
                diameter: 0.55,
                plinth: 0.39,
                capital: 0.18,
            }),
            thick: 1.0,
            depth: 7.0,
            cornice: 10.37,
            rows: Vec::new(),
            polifore: Vec::new(),
            course: None,
            stone: Colour([244, 241, 234]),
            blinds: Colour::WHITE,
            relief: Relief {
                archivolt: Some(0.45),
                ..Relief::default()
            },
        }),
        ..BuildingSpec::new(
            ElementId(9002),
            rectangle(corner.x, corner.y, 39.0, 16.9),
            BuildingKind::Civic,
        )
    };
    Building::new(spec)
}

/// A theatre whose portico looks south, the middle of its front at `foot`:
/// along its flanks, blind arches with doors, windows or nothing in them.
pub fn theatre_at(foot: Vec2) -> Result<Building, ElementError> {
    let mut measures = crate::fixtures::small_theatre();
    measures.foot = foot;
    Building::new(BuildingSpec {
        wall_colour: Some(Colour([185, 139, 112])),
        playhouse: Some(measures),
        ..BuildingSpec::new(
            ElementId(9005),
            rectangle(foot.x - 8.0, foot.y, 16.0, 40.0),
            BuildingKind::Civic,
        )
    })
}

/// A tower of brick, 4 m by 5, its west corner at `corner`: a doorway two
/// metres wide at the foot of its south wall, another in its east wall at
/// `sill`, and no arcade.
pub fn tower_at(corner: Vec2, sill: f32) -> Result<Building, ElementError> {
    let doorway = |axis: f32, sill: f32| Arched {
        axis,
        sill,
        head: sill + 3.5,
        width: 2.0,
        filling: Filling::Doorway,
    };
    let wall = |towards: Vec2, opening: Arched| SideWall {
        towards,
        polifore: Vec::new(),
        arched: vec![opening],
        stair: None,
    };
    let south = Vec2::new(0.0, -1.0);
    Building::new(BuildingSpec {
        height: Some(18.0),
        roof: Some(RoofShape::Flat),
        finish: Some(WallFinish::Brick),
        wall_colour: Some(Colour([220, 198, 173])),
        front: Some(ArcadeFrontSpec {
            towards: south,
            bays: 0,
            floor: 0.0,
            steps: 0,
            springing: 0.0,
            pier: 0.0,
            stair: Stair::Between,
            arch: ArchShape::Round,
            corners: (0.0, 0.0),
            order: Order::Pilasters,
            polifore: Vec::new(),
            thick: 0.0,
            depth: 0.0,
            cornice: 0.0,
            rows: Vec::new(),
            course: None,
            stone: Colour([244, 241, 234]),
            blinds: Colour::WHITE,
            relief: Relief {
                sides: Sides::Like(Vec::new()),
                walls: vec![
                    wall(south, doorway(2.0, 0.0)),
                    wall(Vec2::X, doorway(2.5, sill)),
                ],
                ..Relief::default()
            },
        }),
        ..BuildingSpec::new(
            ElementId(9006),
            rectangle(corner.x, corner.y, 4.0, 5.0),
            BuildingKind::Tower,
        )
    })
}

/// A shed 12 m by 8 whose walls are lower than a door: a tiled roof comes
/// down on them at the height of a head.
pub fn shed_at(corner: Vec2, roof: RoofShape) -> Result<Building, ElementError> {
    Building::new(BuildingSpec {
        eaves: Some(2.25),
        roof: Some(roof),
        ..BuildingSpec::new(
            ElementId(9007),
            rectangle(corner.x, corner.y, 12.0, 8.0),
            BuildingKind::Utility,
        )
    })
}

/// Where the palace and the loggia of the square stand: their west corners.
pub const PALACE: Vec2 = Vec2::new(0.0, 0.0);
/// See [`PALACE`].
pub const LOGGIA: Vec2 = Vec2::new(48.0, 0.0);

/// A square with a palace and a loggia on its north side, a street along
/// its south side, flat at the height of the sea.
pub fn square_parts() -> CityParts {
    let column = CornerColumn {
        diameter: 0.87,
        foot: 1.5,
        head: 7.2,
    };
    let relief = Relief {
        column: Some(column),
        ..Relief::default()
    };
    square_with(
        palace_at(PALACE, relief)
            .into_iter()
            .chain(loggia_at(LOGGIA))
            .collect(),
    )
}

/// The square of [`square_parts`] with these buildings on it.
pub fn square_with(buildings: Vec<Building>) -> CityParts {
    let street = Street::new(
        ElementId(9003),
        vec![Vec2::new(-30.0, -40.0), Vec2::new(120.0, -40.0)],
        StreetKind::Local,
        Some(7.0),
        Some(Paving::Asphalt),
        Some("Via di prova".to_owned()),
        false,
    );
    let square = Area::new(
        ElementId(9004),
        AreaKind::Square(Paving::Slabs),
        rectangle(-20.0, -36.0, 130.0, 36.0),
        Vec::new(),
        Some("Piazza di prova".to_owned()),
    );
    CityParts {
        name: "Piazza di prova".to_owned(),
        origin: LatLon::RIMINI,
        buildings,
        streets: street.into_iter().collect(),
        areas: square.into_iter().collect(),
        barriers: Vec::new(),
        shrubs: Vec::new(),
        props: Vec::new(),
        places: vec![Place {
            name: "Piazza di prova".to_owned(),
            kind: PlaceKind::Square,
            at: Vec2::new(45.0, -18.0),
        }],
        monuments: Vec::new(),
        marks: Vec::new(),
        inlays: Vec::new(),
        beds: Vec::new(),
        murals: Vec::new(),
        walkways: Vec::new(),
        tracks: Vec::new(),
        platforms: Vec::new(),
        banks: Vec::new(),
        covers: Vec::new(),
        lights: Vec::new(),
        cables: Vec::new(),
        signs: Vec::new(),
        terrain: Terrain::flat(),
        patinas: Vec::new(),
    }
}

/// The same square on ground that slopes: a metre and a half from one end
/// of the palaces to the other.
pub fn sloping_square_parts() -> CityParts {
    const NODES: usize = 41;
    let heights = (0..NODES * NODES)
        .map(|index| {
            let at = Vec2::new((index % NODES) as f32, (index / NODES) as f32) * 6.0 - 80.0;
            5.0 + 0.015 * at.x + 0.004 * at.y
        })
        .collect();
    CityParts {
        terrain: Terrain::new(Vec2::splat(-80.0), 6.0, NODES, heights).unwrap_or_default(),
        ..square_parts()
    }
}

/// The sloping square with a railway south of it: two tracks, a platform
/// between them seventy centimetres over the ground, over half of it a
/// roof on piers, and a way across the tracks beyond it.
pub fn station_parts() -> CityParts {
    let track = |id, y| {
        Track::new(
            ElementId(id),
            [
                Vec2::new(-60.0, y),
                Vec2::new(40.0, y),
                Vec2::new(150.0, y - 1.0),
            ],
        )
    };
    let platform = Platform::new(ElementId(9012), rectangle(0.0, -66.2, 60.0, 8.4), Some(0.7));
    let roof = BuildingSpec {
        eaves: Some(4.6),
        canopy: Some(CanopySpec {
            pier: Some((1.0, 0.45)),
            pitch: 4.8,
            slab: 0.4,
            beam: Some((0.6, 0.45)),
            aside: Vec2::ZERO,
            arm: None,
            fall: Vec2::ZERO,
            make: Make::Stone,
            colour: None,
            edge: None,
        }),
        ..BuildingSpec::new(
            ElementId(9013),
            rectangle(20.0, -65.7, 34.0, 7.4),
            BuildingKind::Canopy,
        )
    };
    let mut parts = sloping_square_parts();
    parts.buildings.extend(Building::new(roof));
    parts.tracks = track(9010, -68.0)
        .into_iter()
        .chain(track(9011, -56.0))
        .collect();
    // A way across both of them, at the far end of the platform.
    let across = [Vec2::new(70.0, -72.0), Vec2::new(70.0, -52.0)];
    let crossing = Platform::crossing(ElementId(9014), &across, 3.4);
    parts.platforms = platform.into_iter().chain(crossing).collect();
    parts
}
