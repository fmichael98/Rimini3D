//! A fountain in tiers, from its measures to its stone: basins with plinth,
//! pilasters and coping, the water in each of them, drums with their
//! mouldings and their panels, a pine cone on its neck over a ribbed dome,
//! spouts with their jets, bollards all around.
//!
//! Built around its middle at height zero and lifted to the ground by who
//! calls ([`crate::build_with`]).

use core::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3};
use rimini_domain::fountain::{Basin, Bollards, Drum, Finial, Fountain, Plan};
use rimini_domain::math::{TAU, sin_cos, to_world};
use rimini_domain::matter::Matter;

use crate::mesh::{Chunk, MeshBuffer, PLAIN, Surface, Tint, shade, tint};
use crate::turned::{Level, Shading, around, bar, face, plate, sunk_panel, sweep};

/// What the measures of a fountain do not say: the proportions of its
/// mouldings, taken from photographs of the Fontana della Pigna and kept as
/// parts of the body they belong to.
mod measures {
    /// How far under the water what stands in a basin begins, in metres.
    pub(super) const SUNK: f32 = 0.1;
    /// The plinth of a basin: its height (a part of the wall one sees) and
    /// how far it comes out (a part of the thickness of the wall).
    pub(super) const PLINTH: (f32, f32) = (0.18, 0.14);
    /// The coping of a basin, likewise.
    pub(super) const COPING: (f32, f32) = (0.23, 0.16);
    /// A pilaster at a corner of a basin: its radius as a part of the side
    /// (and no more than this many metres), and the shortest side that has one.
    pub(super) const PILASTER: (f32, f32, f32) = (0.13, 0.1, 0.35);
    /// The foot of a drum: its height (a part of what one sees of the
    /// drum) and how much wider than the drum it is.
    pub(super) const FOOT: (f32, f32) = (0.28, 1.13);
    /// The cornice of a drum, likewise.
    pub(super) const CORNICE: (f32, f32) = (0.19, 1.07);
    /// The narrowest face of a drum that carries a panel, in metres; the
    /// frame around the panel and how deep it is sunk.
    pub(super) const PANEL: (f32, f32, f32) = (0.4, 0.07, 0.035);
    /// How much darker than the basins the stone of the stack is: it is
    /// always wet.
    pub(super) const WEATHERED: f32 = 0.8;
    /// The ribs of the dome under the pine cone, and how deep the grooves
    /// between them are cut (a part of the radius).
    pub(super) const RIBS: (u8, f32) = (14, 0.93);
    /// The scales of the pine cone: rows, scales in a row, and how far the
    /// middle of each stands out.
    pub(super) const SCALES: (u8, u8, f32) = (8, 9, 1.16);
    /// A spout: how far it sticks out and how thick it is, in metres.
    pub(super) const SPOUT: (f32, f32) = (0.2, 0.028);
    /// Dark iron.
    pub(super) const IRON: [f32; 4] = [0.07, 0.075, 0.07, 1.0];
}

/// The directions from the middle to the corners of a plan, and how its
/// faces meet.
fn spokes(fountain: &Fountain, plan: Plan) -> (Vec<Vec2>, Shading) {
    let corners = plan.corners();
    let step = TAU / f32::from(corners);
    let spokes = (0..corners)
        .map(|corner| fountain.direction(step * (f32::from(corner) + 0.5)))
        .collect();
    let shading = match plan {
        Plan::Round => Shading::Round,
        Plan::Sided(_) => Shading::Flat,
    };
    (spokes, shading)
}

/// A direction of the plan, in the world.
fn level(direction: Vec2) -> Vec3 {
    Vec3::new(direction.x, 0.0, -direction.y)
}

/// One basin: plinth, wall, coping, the inside down to under the water,
/// and a pilaster at every corner. `foot` is where its wall begins and
/// `seen_from` the height from which one sees it (the ground, or the water
/// of the basin around it).
fn basin(fountain: &Fountain, basin: Basin, (foot, seen_from): (f32, f32), chunk: &mut Chunk) {
    use measures::{COPING, PILASTER, PLINTH, SUNK};
    let stone = tint(fountain.colour());
    let (spokes, shading) = spokes(fountain, fountain.plan());
    let seen = basin.rim - seen_from;
    let plinth = (seen_from + seen * PLINTH.0, basin.wall * PLINTH.1);
    let coping = (basin.rim - seen * COPING.0, basin.wall * COPING.1);
    let (outer, inner) = (basin.radius, basin.inner());
    let mesh = chunk.surface(Surface::Marble);
    let outside = [
        (outer + plinth.1, foot),
        (outer + plinth.1, (plinth.0 - plinth.1).max(foot)),
        (outer, plinth.0),
        (outer, coping.0),
        (outer + coping.1, coping.0),
        (outer + coping.1, basin.rim),
        (inner - coping.1 * 0.5, basin.rim),
        (inner - coping.1 * 0.5, coping.0),
        (inner, coping.0),
    ];
    sweep(mesh, fountain.centre(), &spokes, &outside, shading, stone);
    // The inside is in its own shadow.
    let inside = [(inner, coping.0), (inner, basin.water() - SUNK)];
    let shadowed = shade(stone, 0.8);
    sweep(mesh, fountain.centre(), &spokes, &inside, shading, shadowed);

    let side = spokes
        .first()
        .zip(spokes.get(1))
        .map_or(0.0, |(a, b)| a.distance(*b) * outer);
    if shading == Shading::Round || side < PILASTER.2 {
        return;
    }
    let tile = Surface::Marble.tile_metres();
    let radius = (side * PILASTER.0).min(PILASTER.1);
    let block = Vec3::new(radius * 2.5, 0.0, radius * 2.5);
    for spoke in &spokes {
        // Half in the wall, half proud of it; its foot and its head are
        // square blocks, the head a finger above the coping.
        let at = fountain.centre() + *spoke * (outer + radius * 0.1);
        let along = level(spoke.perp());
        mesh.post(
            to_world(at, plinth.0),
            (radius, radius * 0.92),
            coping.0 - plinth.0,
            8,
            tile,
            stone,
        );
        let foot_block = block + Vec3::Y * (plinth.0 - foot + 0.02);
        mesh.block(to_world(at, foot), along, foot_block, tile, stone);
        let head = block + Vec3::Y * (basin.rim - coping.0 + 0.05);
        mesh.block(to_world(at, coping.0 - 0.02), along, head, tile, stone);
    }
}

/// The water of a basin: from the inside of its wall to what stands in it.
fn water(fountain: &Fountain, basin: Basin, standing: f32, chunk: &mut Chunk) {
    let (spokes, _) = spokes(fountain, fountain.plan());
    let surface = [
        (basin.inner(), basin.water()),
        (standing * 0.9, basin.water()),
    ];
    let mesh = chunk.surface(Surface::Water);
    sweep(
        mesh,
        fountain.centre(),
        &spokes,
        &surface,
        Shading::Flat,
        PLAIN,
    );
}

/// The raised plate in the middle of a panel of a drum: the outline of a
/// plain shield, as a part of the width and of the height of the panel.
const SHIELD: [(f32, f32); 5] = [
    (-0.2, 0.26),
    (0.2, 0.26),
    (0.2, -0.04),
    (0.0, -0.3),
    (-0.2, -0.04),
];

/// One drum of the stack: a foot wider than the drum, its faces (each with
/// a sunk panel and a plain shield, where they are wide enough), a cornice
/// and a lid. `from` is where it begins and `seen_from` the height from
/// which one sees it.
fn drum(fountain: &Fountain, drum: Drum, (from, seen_from): (f32, f32), chunk: &mut Chunk) {
    use measures::{CORNICE, FOOT, PANEL, WEATHERED};
    let stone = shade(tint(fountain.colour()), WEATHERED);
    let (spokes, shading) = spokes(fountain, drum.plan);
    let (centre, radius) = (fountain.centre(), drum.radius);
    let seen = drum.top - seen_from;
    let foot = seen_from + seen * FOOT.0;
    let cornice = drum.top - seen * CORNICE.0;
    let mesh = chunk.surface(Surface::Marble);
    let low = [
        (radius * FOOT.1, from),
        (radius * FOOT.1, foot - seen * FOOT.0 * 0.45),
        (
            radius * (1.0 + (FOOT.1 - 1.0) * 0.35),
            foot - seen * FOOT.0 * 0.15,
        ),
        (radius, foot),
    ];
    sweep(mesh, centre, &spokes, &low, shading, stone);
    let high = [
        (radius, cornice),
        (radius * CORNICE.1, cornice + (drum.top - cornice) * 0.4),
        (radius * CORNICE.1, drum.top),
        (0.0, drum.top),
    ];
    sweep(mesh, centre, &spokes, &high, shading, stone);

    let side = spokes
        .first()
        .zip(spokes.get(1))
        .map_or(0.0, |(a, b)| a.distance(*b) * radius);
    if shading == Shading::Round || side < PANEL.0 {
        let body = [(radius, foot), (radius, cornice)];
        sweep(mesh, centre, &spokes, &body, shading, stone);
        return;
    }
    let height = cornice - foot;
    for (index, spoke) in spokes.iter().enumerate() {
        let next = spokes[(index + 1) % spokes.len()];
        // Counter-clockwise: seen from outside, the next corner is on the right.
        let (left, right) = (centre + *spoke * radius, centre + next * radius);
        let out = level((*spoke + next).normalize_or(*spoke));
        let face_foot = (to_world(left, foot), to_world(right, foot));
        let middle = sunk_panel(mesh, face_foot, height, (PANEL.1, PANEL.2), out, stone);
        let shield = SHIELD.map(|(across, up)| (across * side, up * height));
        let along = level((right - left).normalize_or(Vec2::X));
        plate(mesh, middle, (along, out), &shield, PANEL.2 * 0.8, stone);
    }
}

/// The scales of a pine cone: rows of points around the axis, each row half
/// a scale aside of the one below, and between them lozenges whose middle
/// stands out. `foot` and `tip` are its heights, `widest` its radius and
/// `neck` the radius it begins with.
fn pine_cone(
    mesh: &mut MeshBuffer,
    fountain: &Fountain,
    (foot, tip): (f32, f32),
    (widest, neck): (f32, f32),
    stone: Tint,
) {
    use measures::SCALES;
    let (rows, scales, proud) = SCALES;
    let axis = |height: f32| to_world(fountain.centre(), height);
    // Widest a good third of the way up, like an egg standing on its blunt end.
    let belly = 0.38;
    let start = (neck / widest).clamp(0.05, 1.0);
    let reach = |part: f32| {
        let off = if part < belly {
            (belly - part) / belly * (1.0 - start * start).sqrt()
        } else {
            (part - belly) / (1.0 - belly)
        };
        widest * (1.0 - off * off).max(0.0).sqrt()
    };
    let point = |row: u8, scale: u8| {
        let part = f32::from(row) / f32::from(rows);
        let turn = (f32::from(scale) + 0.5 * f32::from(row % 2)) * TAU / f32::from(scales);
        let out = level(fountain.direction(turn));
        axis(foot + (tip - foot) * part) + out * reach(part)
    };
    for row in 0..rows {
        for scale in 0..scales {
            let (left, right) = (point(row, scale), point(row, scale + 1));
            // The point of the next row that stands between these two.
            let between = scale + row % 2;
            let above = point(row + 1, between);
            let Some(below) = row.checked_sub(1).map(|row| point(row, between)) else {
                // The first row stands on the neck: half a lozenge.
                let middle = (left + right + above) / 3.0;
                face(mesh, &[left, right, above], middle - axis(middle.y), stone);
                continue;
            };
            let middle = (left + right) * 0.5;
            let away = middle - axis(middle.y);
            let boss = axis(middle.y) + away * proud;
            let toward = away + Vec3::Y * away.length() * 0.3;
            for (a, b) in [(below, right), (right, above), (above, left), (left, below)] {
                // The underside of a scale is in the shadow of the scale itself.
                let lit = if a.y + b.y < 2.0 * boss.y { 0.78 } else { 1.0 };
                face(mesh, &[a, b, boss], toward, shade(stone, lit));
            }
        }
    }
}

/// What stands on the last drum: a ribbed dome, a neck, the pine cone.
fn finial(fountain: &Fountain, chunk: &mut Chunk) {
    use measures::{RIBS, WEATHERED};
    let (
        Finial::PineCone {
            cap,
            neck,
            neck_radius,
            top,
            radius,
        },
        Some(last),
    ) = (fountain.finial(), fountain.drums().last())
    else {
        return;
    };
    let stone = shade(tint(fountain.colour()), WEATHERED);
    let mesh = chunk.surface(Surface::Marble);
    let centre = fountain.centre();
    // The dome: a quarter of an oval from the edge of the drum to the foot
    // of the neck, cut into ribs by grooves.
    let collar = neck_radius * 1.8;
    let ribs: Vec<Vec2> = around(fountain.towards(), RIBS.0 * 2, 0.0)
        .into_iter()
        .enumerate()
        .map(|(index, spoke)| {
            if index % 2 == 0 {
                spoke
            } else {
                spoke * RIBS.1
            }
        })
        .collect();
    let steps = 5_u8;
    let dome: Vec<Level> = (0..=steps)
        .map(|step| {
            let (sin, cos) = sin_cos(FRAC_PI_2 * f32::from(step) / f32::from(steps));
            (
                collar + (last.radius * 0.96 - collar) * cos,
                last.top + (cap - last.top) * sin,
            )
        })
        .collect();
    sweep(mesh, centre, &ribs, &dome, Shading::Flat, stone);
    let rise = neck - cap;
    let turned_neck = [
        (collar, cap),
        (collar, cap + rise * 0.12),
        (neck_radius, cap + rise * 0.3),
        (neck_radius, cap + rise * 0.8),
        (neck_radius * 1.5, cap + rise * 0.88),
        (neck_radius * 1.5, neck),
        (0.0, neck),
    ];
    let round = around(fountain.towards(), 12, 0.0);
    sweep(mesh, centre, &round, &turned_neck, Shading::Round, stone);
    // The cone is the palest stone of the stack: the rain washes it.
    let pale = shade(tint(fountain.colour()), f32::midpoint(1.0, WEATHERED));
    pine_cone(
        mesh,
        fountain,
        (neck, top),
        (radius, neck_radius * 1.5),
        pale,
    );
}

/// The spouts and the water that falls from each into the basin below.
fn spouts(fountain: &Fountain, chunk: &mut Chunk) {
    use measures::{IRON, SPOUT};
    let Some(spouts) = fountain.spouts() else {
        return;
    };
    let basins = fountain.basins();
    // They pour into the basin around the innermost one, or into the only one.
    let Some(below) = basins
        .len()
        .checked_sub(2)
        .and_then(|index| basins.get(index))
        .or(basins.first())
        .map(Basin::water)
    else {
        return;
    };
    for (at, out) in fountain.spout_points() {
        let from = to_world(at - out * 0.03, spouts.height);
        let mouth = to_world(at + out * SPOUT.0, spouts.height - 0.03);
        bar(
            chunk.surface(Surface::Metal),
            from,
            mouth,
            (SPOUT.1 * 1.3, SPOUT.1),
            6,
            IRON,
        );
        // The jet: a thin ribbon seen from every side, a little further
        // out where it meets the water.
        let fall = to_world(at + out * (SPOUT.0 + 0.1), below);
        let water = chunk.surface(Surface::Water);
        for across in [level(out.perp()), level(out)] {
            let half = across * SPOUT.1 * 0.6;
            let ribbon = [mouth - half, mouth + half, fall + half, fall - half];
            let toward = Vec3::Y.cross(across);
            face(water, &ribbon, toward, PLAIN);
            face(water, &ribbon, -toward, PLAIN);
        }
    }
}

/// The bollards around the fountain: turned stone, a groove under a round
/// head. Each is one pale stone like the fountain (photographs of 2026), so
/// its surface has no joints between blocks.
fn bollards(fountain: &Fountain, ring: Bollards, chunk: &mut Chunk) {
    let stone = tint(fountain.colour());
    let (radius, height) = (ring.radius, ring.height);
    let profile = [
        (radius * 1.12, 0.0),
        (radius * 1.12, height * 0.05),
        (radius, height * 0.08),
        (radius, height * 0.74),
        (radius * 0.86, height * 0.77),
        (radius * 0.86, height * 0.81),
        (radius * 1.06, height * 0.84),
        (radius * 1.06, height * 0.94),
        (radius * 0.72, height),
        (0.0, height),
    ];
    let round = around(Vec2::Y, 8, 0.0);
    let mesh = chunk.made_of(Surface::Marble, Matter::Stone);
    for at in fountain.bollard_points() {
        sweep(mesh, at, &round, &profile, Shading::Round, stone);
    }
}

/// A fountain in tiers, built on level ground at height zero.
pub(crate) fn fountain(fountain: &Fountain, chunk: &mut Chunk) {
    use measures::SUNK;
    let basins = fountain.basins();
    let drums = fountain.drums();
    let (mut foot, mut seen_from) = (0.0, 0.0);
    for (index, tier) in basins.iter().enumerate() {
        basin(fountain, *tier, (foot, seen_from), chunk);
        // What stands in its water: the next basin, or the lowest drum.
        let standing = basins
            .get(index + 1)
            .map(|inner| inner.radius)
            .or(drums.first().map(|drum| drum.radius))
            .unwrap_or(0.0);
        water(fountain, *tier, standing, chunk);
        (foot, seen_from) = (tier.water() - SUNK, tier.water());
    }
    // The lowest drum is hidden up to the rim of the basin it stands in.
    let mut seen_from = basins.last().map_or(0.0, |innermost| innermost.rim);
    for tier in drums {
        drum(fountain, *tier, (foot, seen_from.max(foot)), chunk);
        (foot, seen_from) = (tier.top, tier.top);
    }
    finial(fountain, chunk);
    spouts(fountain, chunk);
    if let Some(ring) = fountain.bollards() {
        bollards(fountain, ring, chunk);
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{Colour, ElementId};
    use rimini_domain::fountain::{FountainSpec, Spouts};

    use super::*;
    use crate::turned::tests::{extent, wound_like_its_normals};

    /// The Fontana della Pigna, as its measures are written in the corrections.
    fn pigna() -> FountainSpec {
        FountainSpec {
            id: ElementId(1),
            name: Some("Fontana della Pigna".to_owned()),
            centre: Vec2::new(-132.5, -18.5),
            towards: Vec2::new(0.3, 0.95),
            plan: Plan::Sided(30),
            basins: vec![
                Basin {
                    radius: 3.45,
                    wall: 0.4,
                    rim: 1.0,
                },
                Basin {
                    radius: 2.55,
                    wall: 0.3,
                    rim: 1.9,
                },
            ],
            drums: vec![
                Drum {
                    plan: Plan::Sided(9),
                    radius: 1.02,
                    top: 2.95,
                },
                Drum {
                    plan: Plan::Round,
                    radius: 0.41,
                    top: 3.45,
                },
            ],
            finial: Finial::PineCone {
                cap: 3.75,
                neck: 4.1,
                neck_radius: 0.1,
                top: 4.65,
                radius: 0.21,
            },
            spouts: Some(Spouts {
                count: 15,
                height: 1.4,
            }),
            bollards: Some(Bollards {
                count: 15,
                ring: 4.32,
                height: 0.75,
                radius: 0.12,
            }),
            colour: Colour([232, 229, 220]),
        }
    }

    fn built(spec: FountainSpec) -> (Fountain, Chunk) {
        let made = Fountain::new(spec).expect("a fountain");
        let mut chunk = Chunk::default();
        fountain(&made, &mut chunk);
        (made, chunk)
    }

    #[test]
    fn the_fountain_stands_on_the_ground_as_high_and_as_wide_as_its_measures() {
        let (made, mut chunk) = built(pigna());
        let stone = chunk.surface(Surface::Marble).clone();
        let (low, high, reach) = extent(&stone, made.centre());
        // Marble from the paving to the tip of the cone, a little proud of
        // the outermost basin; around it, bollards of plainer stone.
        assert!(low.abs() < 1e-5, "{low}");
        assert!((high - 4.65).abs() < 1e-3, "{high}");
        assert!((3.45..3.45 + 0.4 * 0.5).contains(&reach), "{reach}");
        let posts = chunk.made_of(Surface::Marble, Matter::Stone).clone();
        let (low, high, reach) = extent(&posts, made.centre());
        assert!(low.abs() < 1e-5 && (high - 0.75).abs() < 1e-3, "{high}");
        assert!(
            (4.32 + 0.12..4.32 + 0.12 * 1.13).contains(&reach),
            "{reach}"
        );
        assert!(wound_like_its_normals(&stone));
        for (_, mesh) in chunk.surfaces() {
            assert!(wound_like_its_normals(mesh));
            let finite = |values: &[f32]| values.iter().all(|value| value.is_finite());
            assert!(mesh.positions.iter().all(|position| finite(position)));
            assert!(mesh.normals.iter().all(|normal| finite(normal)));
        }
        // Detail one can afford: a few thousand triangles, not tens of thousands.
        assert!(
            (3_000..12_000).contains(&chunk.triangle_count()),
            "{}",
            chunk.triangle_count()
        );
        // The same fountain every time.
        assert_eq!(built(pigna()).1, chunk);
    }

    #[test]
    fn each_basin_holds_its_water_below_its_rim_and_the_jets_fall_into_the_lower_one() {
        let (made, mut chunk) = built(pigna());
        let water = chunk.surface(Surface::Water).clone();
        let level_faces: Vec<(f32, f32)> = water
            .positions
            .iter()
            .zip(&water.normals)
            .filter(|(_, normal)| normal[1] > 0.99)
            .map(|(position, _)| {
                let plan = Vec2::new(position[0], -position[2]);
                (plan.distance(made.centre()), position[1])
            })
            .collect();
        for (index, tier) in made.basins().iter().enumerate() {
            let own: Vec<f32> = level_faces
                .iter()
                .filter(|(_, height)| (height - tier.water()).abs() < 1e-4)
                .map(|(reach, _)| *reach)
                .collect();
            assert!(!own.is_empty(), "basin {index} is dry");
            // Inside its wall, and nowhere above its rim.
            assert!(own.iter().all(|reach| *reach <= tier.inner() + 1e-3));
            assert!(tier.water() < tier.rim);
        }
        // The jets: upright ribbons from the spouts down to the lower water.
        let jets: Vec<f32> = water
            .positions
            .iter()
            .zip(&water.normals)
            .filter(|(_, normal)| normal[1].abs() < 0.5)
            .map(|(position, _)| position[1])
            .collect();
        assert_eq!(jets.len(), 15 * 4 * 6);
        let lower = made.basins()[0].water();
        assert!(
            jets.iter()
                .all(|height| (lower - 1e-4..1.4).contains(height))
        );
        // Iron spouts, as many as the measures say: six sides, two triangles each.
        assert_eq!(chunk.surface(Surface::Metal).triangle_count(), 15 * 12);
    }

    #[test]
    fn a_plain_round_basin_needs_no_pilasters_drums_or_jets() {
        let mut plain = pigna();
        plain.plan = Plan::Round;
        plain.basins.truncate(1);
        plain.drums.clear();
        plain.finial = Finial::Bare;
        plain.spouts = None;
        plain.bollards = None;
        let (made, mut chunk) = built(plain);
        let (low, high, reach) = extent(chunk.surface(Surface::Marble), made.centre());
        assert!(low.abs() < 1e-5 && (high - 1.0).abs() < 1e-5);
        assert!(reach < 3.45 + 0.4 * 0.2);
        assert_eq!(chunk.surface(Surface::Metal).triangle_count(), 0);
        // Its water reaches the middle.
        let nearest = chunk
            .surface(Surface::Water)
            .positions
            .iter()
            .map(|p| Vec2::new(p[0], -p[2]).distance(made.centre()))
            .fold(f32::INFINITY, f32::min);
        assert!(nearest < 1e-4);
        assert!(chunk.triangle_count() < 1_000);
    }

    #[test]
    fn a_drum_with_wide_faces_has_a_panel_and_a_shield_on_each() {
        let count = |sides: Plan| {
            let mut spec = pigna();
            spec.drums[0].plan = sides;
            built(spec).1.triangle_count()
        };
        // Nine panels of nine faces and nine shields against nine plain faces.
        let (panelled, plain) = (count(Plan::Sided(9)), count(Plan::Sided(40)));
        let per_face = 18 + 13;
        let rest = |sides: usize| sides * (3 * 2 + 2 * 2 + 1);
        assert_eq!(panelled - rest(9) - 9 * per_face, plain - rest(40) - 40 * 2);
    }
}
