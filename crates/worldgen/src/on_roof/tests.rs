//! What stands on the roofs of a house of 20 x 10 m with its ridge from
//! west to east: it touches the tiles, stands upright, costs little.

use rimini_domain::city::{Building, BuildingKind, BuildingSpec, Colour, ElementId, RoofShape};
use rimini_domain::on_roof::{Cap, DormerRoof, Edge, Known, OnRoofSpec};

use super::*;
use crate::building::Fronts;

const PITCH: f32 = 0.4;

/// The house: eaves at 8 m, ridge at 10 m over y = 5.
fn house(roof: RoofShape) -> Building {
    let outline = [(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)];
    Building::new(BuildingSpec {
        roof: Some(roof),
        eaves: Some(8.0),
        roof_height: Some(5.0 * PITCH),
        ..BuildingSpec::new(
            ElementId(7),
            outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
            BuildingKind::House,
        )
    })
    .expect("a house")
}

fn spec(kind: OnRoofKind, (x, y): (f32, f32), (wide, deep): (f32, f32)) -> OnRoofSpec {
    OnRoofSpec {
        kind,
        at: Vec2::new(x, y),
        // Down the southern slope.
        towards: Vec2::NEG_Y,
        wide,
        deep,
        colour: None,
        known: Known::Seen,
    }
}

/// Only what a thing adds to its house, on the ground of level zero.
fn drawn(roof: RoofShape, spec: OnRoofSpec) -> Chunk {
    let mut building = house(roof);
    let fronts = Fronts {
        longest_free: Some(Vec2::X),
        built_against: 0.4,
    };
    let style = Style::of(&building);
    let mut bare = Chunk::default();
    crate::roof::roof(&building, fronts, &style, &mut bare);
    building.put_on_roof(spec).expect("it stands on the roof");
    let mut whole = Chunk::default();
    let mark = whole.mark();
    crate::roof::roof(&building, fronts, &style, &mut whole);
    let roof_only = whole.mark();
    things(&building, &style, &mark, &mut whole);
    let mut added = Chunk::default();
    for corners in whole.triangles_since(&roof_only) {
        added
            .surface(Surface::Plaster)
            .triangle(corners, [Vec2::ZERO, Vec2::X, Vec2::Y], [1.0; 4]);
    }
    added
}

fn points(chunk: &Chunk) -> Vec<Vec3> {
    let faces: Vec<[Vec3; 3]> = chunk.triangles_since(&Mark::default()).collect();
    faces.into_iter().flatten().collect()
}

fn span(chunk: &Chunk) -> (f32, f32) {
    points(chunk)
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), p| {
            (low.min(p.y), high.max(p.y))
        })
}

const CHIMNEY: OnRoofKind = OnRoofKind::Chimney {
    rises: 1.2,
    cap: Cap::Slab,
};

#[test]
fn a_chimney_stands_upright_with_its_foot_in_the_slope() {
    // Three metres from the southern eaves: the tiles are 1.2 m above them.
    for cap in [Cap::Slab, Cap::Tiles, Cap::Open] {
        let kind = OnRoofKind::Chimney { rises: 1.2, cap };
        let chimney = drawn(RoofShape::Gabled, spec(kind, (6.0, 3.0), (0.8, 0.5)));
        let (low, high) = span(&chimney);
        let tiles = 8.0 + 3.0 * PITCH;
        assert!(
            (high - (tiles + 1.2)).abs() < 0.02,
            "{cap:?}: top at {high}"
        );
        // The lowest corner is a quarter of a metre down the slope.
        let foot = tiles - 0.25 * PITCH - SUNK;
        assert!((low - foot).abs() < 0.01, "{cap:?}: foot at {low}");
        // The stack is a box: its foot has the measures it was given.
        for point in points(&chimney).iter().filter(|p| p.y < tiles) {
            assert!((point.x - 6.0).abs() <= 0.401 && (point.z + 3.0).abs() <= 0.251);
        }
        assert!(
            chimney.triangle_count() <= 40,
            "{}",
            chimney.triangle_count()
        );
    }
}

#[test]
fn what_straddles_the_ridge_reaches_down_to_both_slopes() {
    let chimney = drawn(RoofShape::Gabled, spec(CHIMNEY, (6.0, 5.0), (0.8, 1.0)));
    let (low, high) = span(&chimney);
    assert!((low - (10.0 - 0.5 * PITCH - SUNK)).abs() < 0.01, "{low}");
    assert!((high - 11.2).abs() < 0.02, "{high}");
}

#[test]
fn on_a_terrace_and_on_a_hipped_roof_it_stands_at_their_height() {
    let on = |roof, at| span(&drawn(roof, spec(CHIMNEY, at, (0.6, 0.6))));
    let (low, high) = on(RoofShape::Flat, (10.0, 5.0));
    assert!(
        (low - 7.92).abs() < 0.02 && (high - 9.18).abs() < 0.02,
        "{low} {high}"
    );
    // Two metres from the short side of a hipped roof, on its slope.
    let (_, high) = on(RoofShape::Hipped, (2.0, 5.0));
    let expected = 8.0 + 2.0 * rimini_domain::city::ROOF_PITCH + 1.2;
    assert!((high - expected).abs() < 0.05, "{high}, not {expected}");
}

#[test]
fn a_dormer_shows_its_window_and_dies_into_the_slope() {
    for roof in [DormerRoof::Gabled, DormerRoof::Lean] {
        let kind = OnRoofKind::Dormer { rises: 1.3, roof };
        let dormer = drawn(RoofShape::Gabled, spec(kind, (6.0, 2.5), (1.4, 2.4)));
        let (low, high) = span(&dormer);
        // Its front is 1.3 m from the eaves, its foot in the tiles there.
        assert!(
            (low - (8.0 + 1.3 * PITCH - SUNK)).abs() < 0.02,
            "{roof:?} {low}"
        );
        let top = 8.0 + 2.5 * PITCH + 1.3;
        assert!((high - top).abs() < 0.12, "{roof:?}: {high}, not {top}");
        assert!(dormer.triangle_count() <= 80, "{}", dormer.triangle_count());
        // Something looks down the slope: the wall with the window.
        let nothing = Mark::default();
        let faces = dormer.triangles_since(&nothing);
        assert!(
            faces
                .map(|[a, b, c]| (b - a).cross(c - a).normalize_or_zero())
                .any(|normal| normal.z > 0.99)
        );
    }
}

#[test]
fn a_skylight_lies_in_the_slope() {
    let pane = drawn(
        RoofShape::Gabled,
        spec(OnRoofKind::Skylight, (6.0, 3.0), (0.8, 1.2)),
    );
    for point in points(&pane) {
        let tiles = 8.0 - point.z * PITCH;
        assert!(
            (-SUNK - 0.001..=FRAME.0 + 0.02).contains(&(point.y - tiles)),
            "{point}"
        );
    }
    assert!(pane.triangle_count() <= 80);
    // A long one is a row of panes, and still costs little.
    let row = drawn(
        RoofShape::Gabled,
        spec(OnRoofKind::Skylight, (10.0, 2.5), (10.8, 1.9)),
    );
    assert!(row.triangle_count() > pane.triangle_count());
    assert!(row.triangle_count() <= 80, "{}", row.triangle_count());
}

#[test]
fn solar_panels_lie_in_the_slope_row_by_row() {
    // Three rows of ten, on the slope towards the south.
    let array = drawn(
        RoofShape::Gabled,
        spec(OnRoofKind::Panels, (6.0, 2.5), (10.0, 4.95)),
    );
    for point in points(&array) {
        let tiles = 8.0 - point.z * PITCH;
        assert!(
            (-SUNK - 0.001..=FRAME.0 + 0.02).contains(&(point.y - tiles)),
            "{point}"
        );
    }
    // A pane is two triangles, the frame under all of them ten.
    assert_eq!(array.triangle_count(), 3 * 10 * 2 + 10);
    // Dark, and not the glass of a window.
    let brightest = |kind: OnRoofKind| {
        let mut building = house(RoofShape::Gabled);
        building
            .put_on_roof(spec(kind, (6.0, 2.5), (3.0, 3.3)))
            .expect("there is room");
        let (style, mut chunk) = (Style::of(&building), Chunk::default());
        let mark = chunk.mark();
        let fronts = Fronts {
            longest_free: Some(Vec2::X),
            built_against: 0.4,
        };
        crate::roof::roof(&building, fronts, &style, &mut chunk);
        things(&building, &style, &mark, &mut chunk);
        chunk
            .surfaces()
            .filter(|(surface, _)| *surface == Surface::Glass)
            .flat_map(|(_, mesh)| mesh.colours.iter().map(|colour| colour[1]))
            .fold(0.0, f32::max)
    };
    assert!(brightest(OnRoofKind::Panels) < 0.1);
    assert!(brightest(OnRoofKind::Skylight) > 0.4);
}

#[test]
fn a_terrace_let_into_the_tiles_takes_them_away() {
    let mut building = house(RoofShape::Gabled);
    building
        .put_on_roof(spec(OnRoofKind::Pocket, (6.0, 2.5), (3.0, 2.0)))
        .expect("there is room");
    let style = Style::of(&building);
    let (mut chunk, fronts) = (
        Chunk::default(),
        Fronts {
            longest_free: Some(Vec2::X),
            built_against: 0.4,
        },
    );
    let mark = chunk.mark();
    crate::roof::roof(&building, fronts, &style, &mut chunk);
    things(&building, &style, &mark, &mut chunk);
    let lie = Lie(chunk.triangles_since(&mark).collect());
    // Its floor is a parapet below the tiles in front of it, 1.5 m from the
    // eaves; beside it the tiles are where they were.
    let height = |x: f32, y: f32| lie.at(Vec2::new(x, y)).expect("a roof").height;
    assert!((height(6.0, 2.5) - (8.0 + 1.5 * PITCH - terrace::LET_IN)).abs() < 0.01);
    assert!((height(3.0, 2.5) - (8.0 + 2.5 * PITCH)).abs() < 0.01);
    assert!((height(6.0, 4.0) - (8.0 + 4.0 * PITCH)).abs() < 0.01);
}

#[test]
fn a_raised_terrace_is_clear_of_the_tiles_and_a_hut_is_a_room() {
    for (kind, most) in [
        (
            OnRoofKind::Deck {
                rises: 0.2,
                edge: Edge::Railing,
            },
            200,
        ),
        (
            OnRoofKind::Deck {
                rises: 1.5,
                edge: Edge::Parapet,
            },
            200,
        ),
        (OnRoofKind::Hut { rises: 2.6 }, 40),
        (OnRoofKind::Plant { rises: 0.9 }, 40),
        (OnRoofKind::Flue { rises: 0.9 }, 40),
    ] {
        let size = if matches!(kind, OnRoofKind::Flue { .. }) {
            (0.3, 0.3)
        } else {
            (3.0, 2.4)
        };
        let thing = drawn(RoofShape::Gabled, spec(kind, (6.0, 2.5), size));
        assert!(
            thing.triangle_count() <= most,
            "{kind:?} {}",
            thing.triangle_count()
        );
        let (_, high) = span(&thing);
        // Never lower than the tiles where they are highest under it.
        assert!(high > 8.0 + 3.7 * PITCH, "{kind:?} {high}");
    }
}

#[test]
fn the_colour_somebody_saw_is_the_colour_it_has() {
    let mut building = house(RoofShape::Gabled);
    let white = Colour([240, 240, 236]);
    building
        .put_on_roof(OnRoofSpec {
            colour: Some(white),
            ..spec(CHIMNEY, (6.0, 3.0), (0.8, 0.5))
        })
        .expect("there is room");
    let style = Style::of(&building);
    let mut chunk = Chunk::default();
    let mark = chunk.mark();
    let fronts = Fronts {
        longest_free: Some(Vec2::X),
        built_against: 0.4,
    };
    crate::roof::roof(&building, fronts, &style, &mut chunk);
    things(&building, &style, &mark, &mut chunk);
    let plaster = chunk
        .surfaces()
        .find(|(surface, _)| *surface == Surface::Plaster)
        .map(|(_, mesh)| mesh.colours.clone())
        .unwrap_or_default();
    assert!(plaster.contains(&shade(tint(white), 0.93)));
}

#[test]
fn two_runs_give_the_same_things() {
    let build = || drawn(RoofShape::Gabled, spec(CHIMNEY, (6.0, 3.0), (0.8, 0.5)));
    assert_eq!(build(), build());
}
