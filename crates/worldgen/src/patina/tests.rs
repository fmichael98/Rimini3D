use rimini_domain::city::CityParts;
use rimini_domain::fixtures;
use rimini_domain::on_roof::Known;
use rimini_domain::patina::{Ledges, MarkSpec, Subject};

use super::*;
use crate::mesh::PLAIN;

fn patina(marks: impl IntoIterator<Item = MarkSpec>) -> Patina {
    Patina::new(marks).expect("a patina")
}

fn seen(wear: Wear, strength: f32) -> MarkSpec {
    MarkSpec::new(wear, strength, Known::Seen)
}

/// An upright rectangle that looks south, `out` metres out.
fn wall(chunk: &mut Chunk, surface: Surface, x: (f32, f32), y: (f32, f32), out: f32) {
    let corners =
        [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)].map(|(x, y)| Vec3::new(x, y, out));
    let tile = surface.tile_metres();
    chunk
        .surface(surface)
        .quad_mapped(corners, Vec3::X, -Vec3::Y, tile, PLAIN);
}

/// A wall ten metres wide and eight high with a window (its panes are glass)
/// from 4 to 5 m and from 3 to 5 m up, a sill under it and a cornice.
fn front() -> Chunk {
    let mut chunk = Chunk::default();
    let plaster = Surface::Plaster;
    wall(&mut chunk, plaster, (0.0, 4.0), (0.0, 8.0), 0.0);
    wall(&mut chunk, plaster, (5.0, 10.0), (0.0, 8.0), 0.0);
    wall(&mut chunk, plaster, (4.0, 5.0), (0.0, 3.0), 0.0);
    wall(&mut chunk, plaster, (4.0, 5.0), (5.0, 8.0), 0.0);
    wall(&mut chunk, Surface::Window, (4.0, 5.0), (3.0, 5.0), -0.1);
    // The sill and the cornice, each its front and its top.
    wall(&mut chunk, plaster, (3.9, 5.1), (2.9, 3.0), 0.08);
    wall(&mut chunk, plaster, (0.0, 10.0), (7.5, 8.0), 0.4);
    let top = [(0.0, 0.4), (10.0, 0.4), (10.0, 0.0), (0.0, 0.0)].map(|(x, z)| Vec3::new(x, 8.0, z));
    chunk
        .surface(plaster)
        .quad_mapped(top, Vec3::X, Vec3::Z, 3.0, PLAIN);
    chunk
}

/// Lays a patina over all of a chunk on level ground; returns its films.
fn dirty(chunk: &mut Chunk, patina: &Patina) -> MeshBuffer {
    let all = chunk.mark();
    lay(
        patina,
        7,
        (&Mark::default(), &all),
        &|_| 0.0,
        &|_| true,
        chunk,
    );
    stains(chunk)
}

fn stains(chunk: &Chunk) -> MeshBuffer {
    let mut all = MeshBuffer::default();
    for (_, mesh) in chunk
        .surfaces()
        .filter(|(surface, _)| *surface == Surface::Stains)
    {
        all.append(mesh);
    }
    all
}

/// The box around the corners of some films, and whether a point of the wall
/// is under one of them.
fn covers(mesh: &MeshBuffer, x: f32, y: f32) -> bool {
    mesh.indices.as_chunks::<3>().0.iter().any(|corners| {
        let [a, b, c] = corners.map(|at| Vec3::from_array(mesh.positions[at as usize]));
        [(a, b), (b, c), (c, a)]
            .iter()
            .all(|(a, b)| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x) >= 0.0)
    })
}

#[test]
fn streaks_hang_from_the_ledges_on_the_wall_behind_and_not_on_the_window() {
    let mut chunk = front();
    let built = chunk.clone();
    let films = dirty(&mut chunk, &patina([seen(Wear::Runs { down: 0.9 }, 0.6)]));
    // Under the sill and under the cornice.
    assert!(covers(&films, 4.5, 2.5) && covers(&films, 4.5, 7.0) && covers(&films, 1.0, 7.0));
    // Not beside the sill, nor lower than they run, nor on the panes.
    assert!(!covers(&films, 2.0, 2.5) && !covers(&films, 4.5, 1.5));
    assert!(!covers(&films, 1.0, 5.0) && !covers(&films, 4.5, 4.5));
    for (position, tint) in films.positions.iter().zip(&films.colours) {
        // A hair off the wall, darkest in the middle and nothing at the ends.
        assert!((position[2] - LIFTED).abs() < 1e-4, "{position:?}");
        assert!(tint[3] <= 0.6 + 1e-6);
        if (position[0] - 3.9).abs() < 1e-3 && position[1] < 3.0 {
            assert!(tint[3] < 1e-3);
        }
    }
    // What was built is as it was: only films were added.
    for (surface, matter, mesh) in built.pieces() {
        assert!(chunk.pieces().any(|piece| piece == (surface, matter, mesh)));
    }
    assert!(films.triangle_count() < 40, "{}", films.triangle_count());
}

#[test]
fn the_water_of_a_ledge_stops_at_the_next_one_below() {
    let mut chunk = Chunk::default();
    wall(&mut chunk, Surface::Plaster, (0.0, 4.0), (0.0, 6.0), 0.0);
    wall(&mut chunk, Surface::Plaster, (0.0, 4.0), (5.0, 5.2), 0.1);
    wall(&mut chunk, Surface::Plaster, (0.0, 4.0), (4.0, 4.2), 0.1);
    let films = dirty(&mut chunk, &patina([seen(Wear::Runs { down: 2.5 }, 1.0)]));
    let lowest = |at: f32| {
        films
            .positions
            .iter()
            .filter(|p| p[1] < at)
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min)
    };
    assert!((lowest(6.0) - 1.5).abs() < 1e-3);
    // Nothing of the upper one goes on past the lower: at 3 m there is one
    // film, not two.
    let over = films.indices.as_chunks::<3>().0.iter().filter(|corners| {
        let [a, b, c] = corners.map(|at| Vec3::from_array(films.positions[at as usize]));
        let (x, y) = (2.0, 3.0);
        [(a, b), (b, c), (c, a)]
            .iter()
            .all(|(a, b)| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x) >= 0.0)
    });
    assert_eq!(over.count(), 1);
}

#[test]
fn damp_stands_on_the_ground_even_where_it_slopes_and_the_crust_darkens_the_ledges() {
    let mut chunk = front();
    let all = chunk.mark();
    let slope = |at: Vec2| 0.1 * at.x;
    let marks = [
        seen(Wear::Damp { up: 1.0 }, 0.5),
        seen(Wear::Crust { down: 0.2 }, 1.0),
    ];
    lay(
        &patina(marks),
        7,
        (&Mark::default(), &all),
        &slope,
        &|_| true,
        &mut chunk,
    );
    let films = stains(&chunk);
    let damp = films.positions.iter().filter(|p| p[1] < 2.5);
    for [x, y, _] in damp {
        let over = y - 0.1 * x;
        assert!((-ROOTED - 1e-3..=1.0 + 1e-3).contains(&over), "{over}");
    }
    assert!(covers(&films, 1.0, 1.0) && covers(&films, 9.0, 1.8) && !covers(&films, 1.0, 1.2));
    // The top of the cornice is dark now, the wall under it as it was.
    let (.., plaster) = chunk
        .pieces()
        .find(|(surface, ..)| *surface == Surface::Plaster)
        .expect("plaster");
    for (normal, colour) in plaster.normals.iter().zip(&plaster.colours) {
        assert_eq!(colour[0] < 0.7, normal[1] > 0.9);
    }
}

#[test]
fn a_mark_keeps_to_its_heights_to_its_wall_and_to_what_dirt_sticks_to() {
    let between = |heights| MarkSpec {
        heights,
        ..seen(Wear::Blotches, 1.0)
    };
    let films = dirty(&mut front(), &patina([between((2.0, 4.0))]));
    assert!(films.triangle_count() > 0);
    assert!(
        films
            .positions
            .iter()
            .all(|p| (2.0 - 1e-3..=4.0 + 1e-3).contains(&p[1]))
    );
    // The wall looks south: what is on the north side is not here.
    let north = MarkSpec {
        looks: Some(0.0),
        ..seen(Wear::Damp { up: 1.0 }, 1.0)
    };
    assert_eq!(dirty(&mut front(), &patina([north])).triangle_count(), 0);
    let mut glass = Chunk::default();
    wall(&mut glass, Surface::Glass, (0.0, 4.0), (0.0, 4.0), 0.0);
    assert_eq!(
        dirty(&mut glass, &patina([between((0.0, 4.0))])).triangle_count(),
        0
    );
}

#[test]
fn bricks_are_mended_in_their_own_courses() {
    let mut chunk = Chunk::default();
    wall(&mut chunk, Surface::PaleBrick, (0.3, 7.1), (0.0, 5.0), 0.0);
    let films = dirty(&mut chunk, &patina([seen(Wear::Mended, 0.8)]));
    assert!(films.triangle_count() > 20);
    let tile = Surface::PaleBrick.tile_metres();
    let (_, high) = Stain::Bricks.frame();
    for corners in films.indices.as_chunks::<3>().0 {
        // The joints of the sheet are those of the wall: between two corners
        // of a film it goes as far as the texture of the wall does.
        let [a, b, c] = corners.map(|at| at as usize);
        for (from, to) in [(a, b), (b, c)] {
            let way =
                Vec3::from_array(films.positions[to]) - Vec3::from_array(films.positions[from]);
            let of_wall = Vec2::new(way.x, -way.y) / tile;
            let sheet = Vec2::from_array(films.uvs[to]) - Vec2::from_array(films.uvs[from]);
            let of_sheet = Vec2::new(sheet.x * f32::from(BRICKS_ACROSS), sheet.y / high);
            assert!((of_wall - of_sheet).length() < 1e-3, "{of_wall} {of_sheet}");
        }
        // And a course starts where one starts.
        let [x, y, _] = films.positions[a];
        let [u, v] = films.uvs[a];
        let off = |value: f32| (value - value.round()).abs();
        assert!(off(u * f32::from(BRICKS_ACROSS) - x / tile) < 1e-3);
        assert!(off(v / high + y / tile) < 1e-3);
    }
    // Plaster has no courses to mend.
    let mut plaster = front();
    assert_eq!(
        dirty(&mut plaster, &patina([seen(Wear::Mended, 0.8)])).triangle_count(),
        0
    );
}

#[test]
fn only_what_somebody_told_is_dirty_and_always_in_the_same_way() {
    let clean = CityParts {
        patinas: Vec::new(),
        ..fixtures::district_parts()
    };
    let films = |parts: CityParts| {
        let world = crate::build(&City::new(parts).expect("a city"));
        let mut all = MeshBuffer::default();
        for (_, chunk) in world.chunks() {
            all.append(&stains(chunk));
        }
        all
    };
    assert_eq!(films(clean.clone()).triangle_count(), 0);
    let worn = films(fixtures::district_parts());
    assert!(
        (10..4000).contains(&worn.triangle_count()),
        "{}",
        worn.triangle_count()
    );
    assert_eq!(worn, films(fixtures::district_parts()));

    // A monument, a wall and the paving of a square take it as well.
    let bridge = clean.monuments.iter().find_map(|monument| match monument {
        rimini_domain::city::Monument::Bridge(bridge) => Some(bridge.id()),
        _ => None,
    });
    let subjects = [
        Subject::Element(bridge.expect("a bridge")),
        Subject::Element(clean.barriers[0].id()),
    ];
    for subject in subjects {
        let climbs = patina([seen(Wear::Damp { up: 1.0 }, 0.5)]);
        let parts = CityParts {
            patinas: vec![(subject.clone(), climbs)],
            ..clean.clone()
        };
        assert!(films(parts).triangle_count() > 0, "{subject:?}");
    }
    let square = clean
        .areas
        .iter()
        .find(|area| matches!(area.kind(), rimini_domain::city::AreaKind::Square(_)))
        .expect("a square");
    let on_the_floor = MarkSpec {
        faces: Faces::Floors,
        ..seen(Wear::Blotches, 0.8)
    };
    let outline = square.outline().clone();
    let parts = CityParts {
        patinas: vec![(Subject::Within(outline.clone()), patina([on_the_floor]))],
        ..clean
    };
    let stains = films(parts);
    assert!(stains.triangle_count() > 0);
    let inside = |p: &[f32; 3]| outline.contains(Vec2::new(p[0], -p[2]));
    for (position, tint) in stains.positions.iter().zip(&stains.colours) {
        assert!(inside(position) || tint[3] == 0.0);
    }
}

#[test]
fn where_the_plaster_has_fallen_the_bricks_show_and_the_frames_hold() {
    let bricks = |chunk: &Chunk| {
        let mut all = MeshBuffer::default();
        for (_, mesh) in chunk
            .surfaces()
            .filter(|(surface, _)| *surface == Surface::PaleBrick)
        {
            all.append(mesh);
        }
        all
    };
    let beneath = Beneath::Brick;
    let fallen = |strength| patina([seen(Wear::Flaked { beneath }, strength)]);
    let mut chunk = front();
    // A frame of stone in front of the wall.
    let frame =
        [(0.0, 1.0), (10.0, 1.0), (10.0, 1.4), (0.0, 1.4)].map(|(x, y)| Vec3::new(x, y, 0.02));
    chunk.made_of(Surface::Plaster, Matter::Stone).quad_mapped(
        frame,
        Vec3::X,
        -Vec3::Y,
        3.0,
        PLAIN,
    );
    let films = dirty(&mut chunk, &fallen(1.0));
    let bare = bricks(&chunk);
    assert!(bare.triangle_count() > 50 && films.triangle_count() > 50);
    // On the plaster, never on the panes, never on the stone.
    for position in &bare.positions {
        assert!(!(position[2] > 0.0 && position[2] < 0.019 && position[2] != LIFTED));
        let on_the_panes = position[0] > 4.001
            && position[0] < 4.999
            && position[1] > 3.001
            && position[1] < 4.999;
        assert!(!on_the_panes, "{position:?}");
    }
    // From a band between two string courses it falls all along the band,
    // and not beyond it.
    let mut band = front();
    let within = MarkSpec {
        heights: (2.0, 2.8),
        ..seen(Wear::Flaked { beneath }, 1.0)
    };
    dirty(&mut band, &patina([within]));
    let long = bricks(&band);
    let places = || long.positions.iter().filter(|at| at[2] > 0.0);
    assert!(places().all(|at| (1.94..=2.86).contains(&at[1])));
    let (from, to) = places().fold((f32::MAX, f32::MIN), |(from, to), at| {
        (from.min(at[0]), to.max(at[0]))
    });
    assert!(to - from > 7.0, "{from} {to}");
    // The less has fallen, the fewer the bricks.
    let mut little = front();
    dirty(&mut little, &fallen(0.2));
    assert!(bricks(&little).triangle_count() < bare.triangle_count() / 2);
}

#[test]
fn a_mark_may_hang_from_the_sills_only_or_from_the_cornices_only() {
    let hung = |ledges| MarkSpec {
        ledges,
        ..seen(Wear::Runs { down: 0.9 }, 0.6)
    };
    let sills = dirty(&mut front(), &patina([hung(Ledges::Sills)]));
    assert!(covers(&sills, 4.5, 2.5) && !covers(&sills, 1.0, 7.0));
    let cornices = dirty(&mut front(), &patina([hung(Ledges::Cornices)]));
    assert!(!covers(&cornices, 4.5, 2.5) && covers(&cornices, 1.0, 7.0));
}
