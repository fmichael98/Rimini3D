//! The plan of the city as an SVG drawing: north up, one unit per metre.

use std::fmt::Write as _;

use glam::Vec2;
use rimini_domain::city::{AreaKind, BarrierKind, City, Monument, Paving, PropKind, WallFinish};
use rimini_domain::shape::Polygon;

fn ring(polygon: &Polygon) -> String {
    let mut path = String::new();
    for (index, point) in polygon.points().iter().enumerate() {
        let _ = write!(
            path,
            "{}{:.2} {:.2} ",
            if index == 0 { "M" } else { "L" },
            point.x,
            -point.y
        );
    }
    path.push('Z');
    path
}

fn line(points: &[Vec2]) -> String {
    points
        .iter()
        .map(|point| format!("{:.2},{:.2}", point.x, -point.y))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Draws the plan.
#[expect(
    clippy::too_many_lines,
    reason = "one layer of the drawing after the other, in the order they are painted"
)]
pub fn draw(city: &City) -> String {
    let bounds = city.bounds();
    let size = bounds.size();
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{:.1} {:.1} {:.1} {:.1}" font-family="sans-serif">"#,
        bounds.min.x, -bounds.max.y, size.x, size.y
    );
    let _ = writeln!(
        svg,
        r##"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="#e9e4d8"/>"##,
        bounds.min.x, -bounds.max.y, size.x, size.y
    );
    for area in city.areas() {
        let fill = match area.kind() {
            AreaKind::Water => "#9cc3d6",
            AreaKind::Green => "#b9d3a0",
            AreaKind::Square(Paving::Asphalt) => "#b4b4b4",
            AreaKind::Square(_) => "#d9cfba",
        };
        let holes: String = area.holes().iter().map(ring).collect();
        let _ = writeln!(
            svg,
            r#"<path d="{}{holes}" fill="{fill}" fill-rule="evenodd"/>"#,
            ring(area.outline())
        );
    }
    for street in city.streets() {
        let colour = match street.paving() {
            Paving::Asphalt => "#a8a8a8",
            Paving::Sett => "#c9b9a0",
            Paving::Cubes => "#c4b8aa",
            Paving::Porphyry => "#bfa99c",
            Paving::Slabs => "#d6ccb6",
            Paving::Flagstone => "#cfcdc6",
            Paving::Chevron => "#a39d96",
            Paving::Granite => "#dddbd4",
            Paving::SawnSlabs => "#d3d2cd",
            Paving::SplitSlabs => "#bdbdbb",
            Paving::TwoToneCubes => "#cbc5ba",
            Paving::Planks => "#c4ab86",
            Paving::Concrete => "#d4d0c6",
            Paving::Bricks => "#c78a6c",
            Paving::Grating => "#a08472",
            Paving::Pebbles => "#d2c7ae",
            Paving::Gravel => "#d8c9a0",
            Paving::Earth => "#c9c79a",
        };
        let _ = writeln!(
            svg,
            r#"<polyline points="{}" fill="none" stroke="{colour}" stroke-width="{:.1}" stroke-linecap="round" stroke-linejoin="round"/>"#,
            line(street.line().points()),
            street.width()
        );
    }
    for building in city.buildings() {
        let [r, g, b] = match building.finish() {
            WallFinish::Plaster => building.wall_colour().0,
            WallFinish::Brick => [181, 105, 74],
            WallFinish::Stone => [216, 212, 200],
        };
        let yards: String = building.courtyards().iter().map(ring).collect();
        let _ = writeln!(
            svg,
            r##"<path d="{}{yards}" fill="rgb({r},{g},{b})" fill-rule="evenodd" stroke="#5a4a3a" stroke-width="0.3"/>"##,
            ring(building.outline())
        );
    }
    for barrier in city.barriers() {
        let (colour, width) = match barrier.kind() {
            BarrierKind::CityWall => ("#8a4b32", 1.6),
            BarrierKind::Wall => ("#7a6a5a", 0.5),
            BarrierKind::Fence => ("#333333", 0.2),
            BarrierKind::Hedge => ("#5d8a4a", 0.7),
            BarrierKind::Chain => ("#333333", 0.1),
        };
        let _ = writeln!(
            svg,
            r#"<polyline points="{}" fill="none" stroke="{colour}" stroke-width="{width}"/>"#,
            line(barrier.line().points())
        );
    }
    for monument in city.monuments() {
        // A castle is as many outlines as it has works.
        if let Monument::Castle(castle) = monument {
            for work in castle.works() {
                let _ = writeln!(
                    svg,
                    r##"<polygon points="{}" fill="#c98f6a" stroke="#6b4029" stroke-width="0.3"/>"##,
                    line(&work.measures().plan)
                );
            }
            continue;
        }
        let (a, b, width) = match monument {
            Monument::Castle(_) => continue,
            Monument::Arch(arch) => (
                arch.centre() - arch.across() * arch.width() * 0.5,
                arch.centre() + arch.across() * arch.width() * 0.5,
                arch.depth(),
            ),
            Monument::Bridge(bridge) => (bridge.from(), bridge.to(), bridge.width() + 0.9),
            Monument::ClockTower(tower) => (
                tower.centre() - tower.towards() * tower.side() * 0.5,
                tower.centre() + tower.towards() * tower.side() * 0.5,
                tower.side(),
            ),
            // Strokes as long as they are wide: near enough dots.
            Monument::Fountain(fountain) => {
                let radius = fountain.basins().first().map_or(1.0, |basin| basin.radius);
                (
                    fountain.centre() - fountain.towards() * radius,
                    fountain.centre() + fountain.towards() * radius,
                    radius * 2.0,
                )
            }
            Monument::OldWall(wall) => {
                let ((left, right), (front, back)) = wall.extent();
                let middle = front.midpoint(back);
                (
                    wall.place(left, middle),
                    wall.place(right, middle),
                    front - back,
                )
            }
            Monument::Statue(statue) => (
                statue.centre() - statue.towards() * statue.plinth().0 * 0.5,
                statue.centre() + statue.towards() * statue.plinth().0 * 0.5,
                statue.plinth().0,
            ),
            // A stroke as long and as wide as the temple: near enough a dot.
            Monument::Temple(temple) => (
                temple.centre() - temple.towards() * temple.radius(),
                temple.centre() + temple.towards() * temple.radius(),
                temple.radius() * 2.0,
            ),
        };
        let _ = writeln!(
            svg,
            r##"<polyline points="{}" fill="none" stroke="#f4f0e6" stroke-width="{width:.1}"/>"##,
            line(&[a, b])
        );
    }
    for prop in city.props() {
        let (colour, radius) = match prop.kind {
            // As wide as its crown, darker if it keeps its leaves.
            PropKind::Tree(tree) if tree.evergreen() => ("#3d6b3a", tree.crown() * 0.5),
            PropKind::Tree(tree) => ("#6a9a4a", tree.crown() * 0.5),
            PropKind::Lamp
            | PropKind::Mast(_)
            | PropKind::Pole(_)
            | PropKind::LightTower(_)
            | PropKind::TwinLamp(..)
            | PropKind::Lantern(_)
            | PropKind::CarriageLamp(_) => ("#222222", 0.3),
            PropKind::Fountain => ("#6fa8c8", 2.5),
            PropKind::Bench => ("#7a5230", 0.6),
            PropKind::StoneBench(_) => ("#cfc8b8", 0.6),
            PropKind::Basket => ("#222222", 0.25),
            PropKind::Pillar(_) => ("#8a8378", 0.6),
            PropKind::Planter(pot) => ("#8a5a3c", pot.radius()),
            PropKind::Bollard(made) => ("#222222", made.radius().max(0.15)),
        };
        let _ = writeln!(
            svg,
            r#"<circle cx="{:.2}" cy="{:.2}" r="{radius:.1}" fill="{colour}" fill-opacity="0.85"/>"#,
            prop.at.x, -prop.at.y
        );
    }
    for place in city.places() {
        let _ = writeln!(
            svg,
            r##"<text x="{:.1}" y="{:.1}" font-size="7" text-anchor="middle" fill="#202020" stroke="#ffffff" stroke-width="0.25" paint-order="stroke">{}</text>"##,
            place.at.x,
            -place.at.y,
            place.name.replace('&', "&amp;").replace('<', "&lt;")
        );
    }
    svg.push_str("</svg>\n");
    svg
}
