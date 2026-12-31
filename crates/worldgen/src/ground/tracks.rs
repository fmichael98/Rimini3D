//! The ground of the railway: the bed of every track, sleepers in crushed
//! stone, and the footprint of the platforms, which the ground leaves to them.

use rimini_domain::city::City;
use rimini_domain::railway::{BED_WIDTH, Platform, Use};

use super::run::{Run, Sides};
use super::{GRAVEL, Laying, Skin};
use crate::mesh::Surface;
use crate::plan::{Region, band, difference, grown, ring_of, union};

/// How far beside the way across the tracks its road would still show, in
/// metres: its kerb, and what it is wider.
const BESIDE_A_CROSSING: f32 = 0.5;

/// The footprints of some platforms.
fn footprints<'a>(platforms: impl Iterator<Item = &'a Platform>) -> Vec<Region> {
    let outlines: Vec<Region> = platforms
        .map(|platform| vec![ring_of(platform.outline())])
        .collect();
    union(&outlines)
}

/// Leaves the ground under the platforms to them. Where a road is raised to
/// the rails it crosses there is ballast beside it: the road itself, lower
/// than the ground between its kerbs, begins again where it comes down.
pub(super) fn platforms(city: &City, skin: &mut Skin) {
    skin.taken.take(&footprints(city.platforms().iter()));
    let all = city.platforms().iter();
    let crossings = footprints(all.filter(|one| one.used() == Use::Crossing));
    if crossings.is_empty() {
        return;
    }
    let beside = difference(&grown(&crossings, BESIDE_A_CROSSING), &crossings);
    skin.claim(
        &beside,
        Laying {
            height: 0.0,
            surface: Surface::Gravel,
            tint: GRAVEL,
            grain: glam::Vec2::X,
            walked: true,
        },
    );
}

/// The bed of every track, laid along its line. The roads that cross the
/// tracks are there already and run through; where two tracks meet, the
/// first keeps its sleepers whole.
pub(super) fn beds(city: &City, skin: &mut Skin) {
    for track in city.tracks() {
        let line = track.line().points();
        let along = Sides::along(line, BED_WIDTH);
        let grain = track.line().point_at(0.0).1;
        let compass = Run::by_the_compass(grain);
        skin.claim_along(
            &band(line, BED_WIDTH),
            Laying {
                height: 0.0,
                surface: Surface::Track,
                tint: [1.0, 1.0, 1.0, 1.0],
                grain,
                walked: true,
            },
            &|at| along.nearest(at).unwrap_or(compass),
        );
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use rimini_domain::city::{City, CityParts, ElementId};
    use rimini_domain::fixtures;
    use rimini_domain::railway::{Platform, Track};

    use super::super::ground;
    use super::*;
    use crate::mesh::World;

    #[test]
    fn a_track_has_its_sleepers_down_its_middle_and_a_platform_no_ground_under_it() {
        // Along the north of the district, a hundred and twenty metres.
        let track = Track::new(
            ElementId(900),
            [Vec2::new(-60.0, 300.0), Vec2::new(60.0, 300.0)],
        )
        .expect("a track");
        let drawn = [(-40.0, 302.0), (40.0, 302.0), (40.0, 308.0), (-40.0, 308.0)];
        let platform = Platform::new(ElementId(901), drawn.map(|(x, y)| Vec2::new(x, y)), None)
            .expect("a platform");
        let laid = |parts: CityParts| {
            let city = City::new(parts).expect("a city");
            let mut world = World::default();
            ground(&city, &mut world);
            world
        };
        let world = laid(CityParts {
            tracks: vec![track],
            platforms: vec![platform],
            ..fixtures::district_parts()
        });
        let mut size = 0.0;
        for (_, chunk) in world.chunks() {
            for (surface, mesh) in chunk.surfaces() {
                for corners in mesh.indices.as_chunks::<3>().0 {
                    let at = corners.map(|index| {
                        let [x, _, z] = mesh.positions[index as usize];
                        Vec2::new(x, -z)
                    });
                    let area = (at[1] - at[0]).perp_dot(at[2] - at[0]) * 0.5;
                    let middle = (at[0] + at[1] + at[2]) / 3.0;
                    let under = middle.x.abs() < 40.0 && (302.0..308.0).contains(&middle.y);
                    assert!(
                        !under || area.abs() < 1e-3,
                        "{surface:?} under the platform"
                    );
                    if surface == Surface::Track {
                        size += area;
                        // Across the picture, metres from the line of the track.
                        for (corner, index) in at.iter().zip(corners) {
                            let across = mesh.uvs[*index as usize][1] * 3.0;
                            assert!((across - (300.0 - corner.y)).abs() < 1e-3);
                        }
                    }
                }
            }
        }
        // A bed three metres wide, round at its ends.
        assert!((size - 367.0).abs() < 1.0, "{size}");
    }
}
