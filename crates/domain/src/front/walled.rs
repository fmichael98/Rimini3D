//! A front with no arcade (no arches, and sides made like it): a tower, a low wing between two
//! palaces. Its walls stand on the ground on every side and are all made
//! as its sides say: the same brick, the same crown going round, and what
//! somebody saw open in each. The wall that looks where the front looks
//! gives the pitch of the merlons, and the windows written for the front
//! are its windows.

use glam::Vec2;

use super::{
    ArcadeFront, ArcadeFrontSpec, ArchShape, Ceiling, FACING, FrontError, HIGHEST_FLOOR, Order,
    SideWall, Stair, depth_behind, turns_square, wall_looking, walls,
};
use crate::math::right_of;
use crate::shape::Polygon;

/// Whether the spec says anything of a portico: with no arcade there is
/// none to vault, to dress or to walk into.
fn says_of_a_portico(spec: &ArcadeFrontSpec) -> bool {
    let relief = &spec.relief;
    !spec.rows.is_empty()
        || relief.archivolt.is_some()
        || relief.ceiling != Ceiling::Flat
        || relief.rustic.is_some()
        || relief.column.is_some()
        || relief.niche.is_some()
        || !relief.downpipes.is_empty()
        || !relief.back.is_empty()
        || relief.terrace.is_some()
        || relief.common_foot.is_some()
        || relief.flanks.iter().any(Option::is_some)
}

/// Checks a spec with no arcade and fits it to the wall of `outline` that
/// looks its way. The measures of the arcade it has not are set to what
/// they are for any such front, whatever was written.
pub(super) fn fit(mut spec: ArcadeFrontSpec, outline: &Polygon) -> Result<ArcadeFront, FrontError> {
    if says_of_a_portico(&spec) {
        return Err(FrontError::Walled);
    }
    if !spec.floor.is_finite() {
        return Err(FrontError::Measure);
    }
    if !(0.0..=HIGHEST_FLOOR).contains(&spec.floor) {
        return Err(FrontError::Floor);
    }
    spec.towards = spec.towards.try_normalize().ok_or(FrontError::NoWall)?;
    let (from, to) = wall_looking(outline, spec.towards).ok_or(FrontError::NoWall)?;
    let along = (to - from).normalize_or(Vec2::X);
    spec.towards = right_of(along);
    // The windows written for the front are those of the wall that looks its way.
    let towards = spec.towards;
    let polifore = std::mem::take(&mut spec.polifore);
    let facing = |wall: &&mut SideWall| {
        wall.towards
            .try_normalize()
            .is_some_and(|looks| looks.dot(towards) > FACING)
    };
    match spec.relief.walls.iter_mut().find(facing) {
        Some(wall) => wall.polifore.extend(polifore),
        None if polifore.is_empty() => {}
        None => spec.relief.walls.push(SideWall {
            towards,
            polifore,
            arched: Vec::new(),
            stair: None,
        }),
    }
    let spec = ArcadeFrontSpec {
        steps: 0,
        stair: Stair::Between,
        arch: ArchShape::Round,
        springing: 1.0,
        pier: 1.0,
        corners: (1.0, 1.0),
        order: Order::Pilasters,
        thick: 0.5,
        depth: 2.0,
        cornice: 0.0,
        ..spec
    };
    let mut front = ArcadeFront {
        square: (
            turns_square(outline, from, along, towards),
            turns_square(outline, to, -along, towards),
        ),
        spacing: from.distance(to),
        spec,
        from,
        to,
        walls: Vec::new(),
        flanks: [None, None],
        behind: depth_behind(outline, from, towards),
    };
    front.crown_fits()?;
    front.walls = walls::fit(
        &front.spec.relief.walls,
        outline,
        None,
        (walls::LOWEST, front.top_of_the_wall()),
        front.spec.floor,
    )?;
    Ok(front)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::Colour;
    use crate::front::{
        Arched, Battlements, Crown, Filling, Merlon, Polifora, Relief, Sides, WindowRow,
    };

    /// A tower 3.1 m by 4.9 m whose short face looks south.
    fn tower() -> Polygon {
        Polygon::new([
            Vec2::new(0.0, 0.0),
            Vec2::new(3.1, 0.0),
            Vec2::new(3.1, 4.9),
            Vec2::new(0.0, 4.9),
        ])
        .expect("a rectangle is a polygon")
    }

    fn bifora() -> Polifora {
        Polifora {
            axis: 1.55,
            lights: 2,
            pitch: 0.68,
            sill: 26.4,
            springing: 27.5,
            head: 27.78,
            blind: None,
        }
    }

    fn spec() -> ArcadeFrontSpec {
        ArcadeFrontSpec {
            towards: Vec2::new(0.0, -1.0),
            bays: 0,
            floor: 0.0,
            steps: 3,
            stair: Stair::Along { tread: 9.0 },
            arch: ArchShape::Pointed { rise: -4.0 },
            springing: f32::NAN,
            pier: -1.0,
            corners: (0.0, 99.0),
            order: Order::Pilasters,
            thick: 0.0,
            depth: 0.0,
            cornice: 77.0,
            rows: Vec::new(),
            polifore: vec![bifora()],
            course: None,
            stone: Colour::WHITE,
            blinds: Colour::WHITE,
            relief: Relief {
                sides: Sides::Like(Vec::new()),
                crown: Crown::Battlements(Battlements {
                    merlons: 3,
                    sill: 30.2,
                    top: 31.5,
                    width: 0.8,
                    shape: Merlon::Swallowtail { notch: 0.55 },
                    thick: 0.4,
                    dentils: None,
                }),
                walls: vec![SideWall {
                    towards: Vec2::X,
                    polifore: vec![Polifora {
                        axis: 2.45,
                        ..bifora()
                    }],
                    arched: Vec::new(),
                    stair: None,
                }],
                ..Relief::default()
            },
        }
    }

    #[test]
    fn a_front_with_no_arcade_is_a_wall_like_the_others_with_its_own_windows() {
        let front = ArcadeFront::new(spec(), &tower()).expect("a tower");
        assert!(front.is_walled());
        assert_eq!(front.axes().count(), 0);
        assert!((front.length() - 3.1).abs() < 1e-4);
        // What was written of an arcade it has not is forgotten.
        assert!(front.springing().is_finite() && front.cornice().abs() < 1e-6);
        assert_eq!((front.steps(), front.stair()), (0, Stair::Between));
        assert_eq!(front.polifore().len(), 0);
        // The bifora written for the front is in the wall that looks south,
        // the other one in the wall that looks east.
        let south = front.openings_along(Vec2::ZERO, Vec2::X, 3.1);
        assert_eq!(south.polifore.len(), 1);
        assert!((south.polifore[0].axis - 1.55).abs() < 1e-4);
        let east = front.openings_along(Vec2::new(3.1, 0.0), Vec2::Y, 4.9);
        assert!((east.polifore[0].axis - 2.45).abs() < 1e-4);
        assert!(
            front
                .openings_along(Vec2::new(3.1, 4.9), -Vec2::X, 3.1)
                .is_empty()
        );
        // A door at the foot of the south face goes with the bifora above it.
        let mut with_door = spec();
        with_door.relief.walls.push(SideWall {
            towards: Vec2::new(0.0, -1.0),
            polifore: Vec::new(),
            arched: vec![Arched {
                axis: 1.55,
                sill: 0.0,
                head: 3.6,
                width: 2.0,
                filling: Filling::Doorway,
            }],
            stair: None,
        });
        let front = ArcadeFront::new(with_door, &tower()).expect("a tower with its door");
        let south = front.openings_along(Vec2::ZERO, Vec2::X, 3.1);
        assert_eq!((south.polifore.len(), south.arched.len()), (1, 1));
    }

    #[test]
    fn a_front_with_no_arcade_says_how_its_walls_are_made_and_nothing_of_a_portico() {
        let refused = |change: &dyn Fn(&mut ArcadeFrontSpec)| {
            let mut spec = spec();
            change(&mut spec);
            ArcadeFront::new(spec, &tower()).err()
        };
        assert_eq!(refused(&|_| {}), None);
        // Nothing said of the walls: it is then a front on an arcade like
        // any other, and with no arches no front at all.
        assert_eq!(
            refused(&|spec| {
                spec.relief.sides = Sides::Unmeasured;
                (spec.springing, spec.pier, spec.corners) = (3.0, 1.0, (1.0, 1.0));
                (spec.thick, spec.depth, spec.cornice) = (0.5, 2.0, 8.0);
            }),
            Some(FrontError::Bays)
        );
        let row = WindowRow {
            sill: 5.0,
            lintel: 6.0,
            width: 1.0,
            hooded: false,
            recess: 0.1,
        };
        assert_eq!(
            refused(&|spec| spec.rows = vec![row]),
            Some(FrontError::Walled)
        );
        assert_eq!(
            refused(&|spec| spec.relief.ceiling = Ceiling::Vaults { tied: false }),
            Some(FrontError::Walled)
        );
        assert_eq!(refused(&|spec| spec.floor = 9.0), Some(FrontError::Floor));
        assert_eq!(
            refused(&|spec| spec.towards = Vec2::new(1.0, 1.0)),
            Some(FrontError::NoWall)
        );
        // Merlons that do not fit the face, a window above the parapet.
        assert_eq!(
            refused(&|spec| {
                if let Crown::Battlements(merlons) = &mut spec.relief.crown {
                    merlons.merlons = 9;
                }
            }),
            Some(FrontError::Battlements)
        );
        assert_eq!(
            refused(&|spec| spec.polifore[0].sill = 29.5),
            Some(FrontError::Walls)
        );
    }
}
