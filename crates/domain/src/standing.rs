//! At which height a building stands: one level for the whole of it, while
//! the ground under its walls goes up and down.

use glam::Vec2;

use crate::city::{Building, City};
use crate::shape::Aabb;
use crate::sign::{Sign, SignKind};
use crate::terrain::Terrain;

/// The level a building stands at, in metres above the sea.
///
/// A palace on an arcade was measured from the floor of its portico, some
/// steps above the square: it stands on the ground at the foot of those
/// steps, whatever the ground does behind it. A theatre with a portico
/// does the same, and a house whose walls somebody measured from the street:
/// it stands on the ground before the middle of its front, or at the height
/// above the sea they were measured from, if somebody said it. Any other
/// building stands on the middle height of the ground along its walls:
/// uphill the ground covers their foot, downhill a footing shows, as little
/// as can be.
pub fn level(terrain: &Terrain, building: &Building) -> f32 {
    if let Some(house) = building.playhouse() {
        return terrain.height_at(house.at(0.0, 0.0));
    }
    if let Some(hall) = building.loggia() {
        return terrain.height_at(hall.measures().foot);
    }
    if let Some(church) = building.church() {
        return terrain.height_at(church.measures().foot);
    }
    if let Some(church) = building.basilica() {
        // It was measured from the paving before the doorway.
        return terrain.height_at(church.at((0.0, 4.0)));
    }
    if let Some((lot, seen)) = building.seen() {
        // A town nobody surveyed is flat and knows nothing of the sea.
        if let Some(level) = seen.level().filter(|_| !terrain.is_flat()) {
            return level;
        }
        return terrain.height_at(lot.from().midpoint(lot.to()) - lot.inwards() * 0.3);
    }
    let foot = building
        .front()
        .filter(|front| !front.is_walled())
        .map(crate::front::ArcadeFront::foot);
    let mut heights: Vec<f32> = match foot {
        Some(foot) => foot
            .into_iter()
            .map(|point| terrain.height_at(point))
            .collect(),
        None => building
            .outline()
            .edges()
            .flat_map(|(from, to)| [from, (from + to) * 0.5])
            .map(|point| terrain.height_at(point))
            .collect(),
    };
    heights.sort_by(f32::total_cmp);
    heights.get(heights.len() / 2).copied().unwrap_or(0.0)
}

/// How far behind its wall the building of a sign is looked for, in metres.
const BEHIND: f32 = 0.3;

/// The level the heights of a sign are measured from, in metres above the
/// sea: that of the building it is on, so that it stays over its shop window
/// whatever the ground before it does; that of the ground, for a post that
/// stands on it.
pub fn of_a_sign(city: &City, sign: &Sign) -> f32 {
    if matches!(sign.kind(), SignKind::Totem { .. }) {
        return city.ground(sign.at() + sign.out() * sign.off());
    }
    let behind = sign.at() - sign.out() * BEHIND;
    let around = Aabb::around([behind - Vec2::splat(0.1), behind + Vec2::splat(0.1)]);
    around
        .map(|around| city.buildings_in(around))
        .unwrap_or_default()
        .into_iter()
        .filter(|building| building.base() <= sign.heights().1 && building.covers(behind))
        .max_by(|one, other| one.eaves().total_cmp(&other.eaves()))
        .map_or_else(
            || city.ground(sign.at() + sign.out() * BEHIND),
            |building| level(city.terrain(), building),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{BuildingKind, BuildingSpec, Colour, ElementId};
    use crate::front::{ArcadeFrontSpec, ArchShape, Order, Relief, Stair};

    /// Ground that rises one in ten to the north and falls one in a hundred to the east.
    fn slope() -> Terrain {
        let heights = (0..121)
            .map(|index| {
                let at = Vec2::new((index % 11) as f32, (index / 11) as f32) * 10.0 - 50.0;
                5.0 + 0.1 * at.y - 0.01 * at.x
            })
            .collect();
        Terrain::new(Vec2::splat(-50.0), 10.0, 11, heights).expect("a slope")
    }

    fn building(front: Option<ArcadeFrontSpec>) -> Building {
        let corners = [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)];
        let outline = corners.map(|(x, y)| Vec2::new(x, y)).to_vec();
        Building::new(BuildingSpec {
            height: Some(20.0),
            front,
            ..BuildingSpec::new(ElementId(1), outline, BuildingKind::Civic)
        })
        .expect("a building")
    }

    #[test]
    fn a_palace_stands_on_the_square_at_the_foot_of_its_steps_not_on_the_slope_behind() {
        let front = ArcadeFrontSpec {
            towards: Vec2::new(0.0, -1.0),
            bays: 5,
            floor: 0.8,
            steps: 5,
            stair: Stair::Between,
            arch: ArchShape::Round,
            springing: 4.0,
            pier: 1.5,
            corners: (1.5, 1.5),
            order: Order::Pilasters,
            thick: 1.0,
            depth: 5.0,
            cornice: 7.5,
            rows: Vec::new(),
            polifore: Vec::new(),
            course: None,
            stone: Colour::WHITE,
            blinds: Colour::WHITE,
            relief: Relief::default(),
        };
        let terrain = slope();
        // The middle of the front, a step out of it.
        let palace = level(&terrain, &building(Some(front)));
        assert!((palace - (5.0 - 0.15 - 0.026)).abs() < 1e-3, "{palace}");
        // A building nobody measured: half way between its lowest and its highest wall.
        let plain = level(&terrain, &building(None));
        assert!((5.7..6.2).contains(&plain), "{plain}");
    }

    #[test]
    fn a_house_somebody_measured_stands_before_its_front_or_where_he_said() {
        use crate::lot::{HouseLook, Lot, LotSpec};
        use crate::seen::SeenWallsSpec;
        use crate::shape::Polygon;

        let house = |said: Option<f32>| {
            let corners = [(0.0, 0.0), (12.0, 0.0), (12.0, 9.0), (0.0, 9.0)];
            let outline = corners.map(|(x, y)| Vec2::new(x, y)).to_vec();
            let block = Polygon::new(outline.clone()).expect("a block");
            let front = LotSpec {
                from: Vec2::ZERO,
                to: Vec2::new(12.0, 0.0),
                depth: Some(9.0),
                look: HouseLook::default(),
            };
            Building::new(BuildingSpec {
                eaves: Some(8.0),
                lot: Some(Lot::new(front, &block, &[]).expect("a house")),
                seen: Some(SeenWallsSpec {
                    level: said,
                    ..SeenWallsSpec::default()
                }),
                ..BuildingSpec::new(ElementId(1), outline, BuildingKind::House)
            })
            .expect("a building")
        };
        let terrain = slope();
        // On the ground a step out of the middle of its front.
        assert!((level(&terrain, &house(None)) - (5.0 - 0.03 - 0.06)).abs() < 1e-3);
        assert!((level(&terrain, &house(Some(4.2))) - 4.2).abs() < 1e-6);
        // On a map with no survey of the ground there is no sea to count from.
        let flat = Terrain::default();
        assert!(level(&flat, &house(Some(4.2))).abs() < 1e-6);
    }

    #[test]
    fn a_sign_is_as_high_as_its_house_and_a_post_as_the_ground_under_it() {
        use crate::fixtures;
        use crate::sign::SignSpec;
        use crate::sign::fixtures::over_a_door;

        let mut parts = fixtures::hilly_district_parts();
        // A house on a slope: the ground before its wall is not its level.
        let on_a_slope = parts.buildings.iter().find_map(|building| {
            let (a, b) = building.outline().edges().next()?;
            let own = level(&parts.terrain, building);
            let ground = parts.terrain.height_at(a.midpoint(b));
            ((ground - own).abs() > 0.2 && building.base() == 0.0).then_some((a, b, own))
        });
        let (a, b, own) = on_a_slope.expect("a house on a slope");
        let along = (b - a).normalize();
        let out = Vec2::new(along.y, -along.x);
        let sign = |kind: SignKind, off: f32| {
            let spec = SignSpec {
                kind,
                at: a.midpoint(b),
                out,
                off,
                heights: (3.0, 3.5),
                width: 0.5,
                ..over_a_door("BAR")
            };
            Sign::new(spec).expect("a sign")
        };
        let post = sign(SignKind::Totem { deep: 0.2 }, 1.5);
        let ground = parts.terrain.height_at(a.midpoint(b) + out * 1.5);
        parts.signs = vec![post.clone()];
        let city = City::new(parts).expect("a city");
        let over_the_door = sign(SignKind::Box { deep: 0.15 }, 0.0);
        assert!((of_a_sign(&city, &over_the_door) - own).abs() < 1e-4);
        assert!((of_a_sign(&city, &post) - ground).abs() < 1e-4);
        // The post is in the way, the box is not.
        let foot = a.midpoint(b) + out * 1.5;
        let stopped = city.push_out(foot + out * 0.2, 0.25, 0.0);
        assert!(stopped.distance(foot) > 0.3, "{stopped}");
    }
}
