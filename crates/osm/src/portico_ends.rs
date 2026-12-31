//! The ends of the porticoes on piers nobody saw: open, where one walks on
//! beyond them ([`rimini_domain::colonnade::ArmEnd`]).
//!
//! What stands beyond an end is another house, or nothing: a street, a
//! square, a lane. A house next door with a portico of its own at that place
//! is no wall either: from one portico one walks into the other. Every end
//! opened by this rule is an estimate, and the report says where it is.

use glam::Vec2;
use rimini_domain::city::Building;
use rimini_domain::colonnade::ArmEnd;
use rimini_domain::shape::Aabb;

use crate::report::Report;

/// Floors that begin higher than this, in metres, are walked under.
const HEADROOM: f32 = 2.2;

/// Opens the ends nobody saw closed and beyond which one walks on.
pub(crate) fn open(buildings: &mut [Building], report: &mut Report) {
    // Only what is near a portico matters.
    let unsaid: Vec<(usize, Vec<Vec2>)> = buildings
        .iter()
        .enumerate()
        .filter_map(|(index, building)| {
            let portico = building.seen()?.1.portico()?;
            let ends = portico.unsaid_ends();
            (!ends.is_empty()).then(|| (index, ends.iter().map(ArmEnd::at).collect()))
        })
        .collect();
    for (index, ends) in unsaid {
        let Some(around) = Aabb::around(ends.iter().copied()) else {
            continue;
        };
        let around = around.grown(8.0);
        let near: Vec<Building> = buildings
            .iter()
            .filter(|building| {
                building.base() < HEADROOM && building.outline().bounds().overlaps(&around)
            })
            .cloned()
            .collect();
        let free = |at: Vec2| {
            near.iter()
                .filter(|building| building.covers(at))
                .all(|building| {
                    let portico = building.seen().and_then(|(_, seen)| seen.portico());
                    portico.is_some_and(|portico| portico.is_over(at))
                })
        };
        let Some(building) = buildings.get_mut(index) else {
            continue;
        };
        let opened = building.open_its_portico(&free);
        report.portico_ends.0 += opened.len();
        report.portico_ends.1 += ends.len() - opened.len();
        let id = building.id();
        report.portico_places.extend(ends.iter().map(|at| {
            let open = opened.iter().any(|end| end.at().distance(*at) < 0.01);
            (format!("{id} a {:.1},{:.1}", at.x, at.y), open)
        }));
    }
}
