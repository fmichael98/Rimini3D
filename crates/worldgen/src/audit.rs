//! The check that walking and drawing agree (ADR 0011): only what is drawn
//! stops, and what is drawn stops.
//!
//! The city says what stops and what carries ([`City::obstacles`],
//! [`City::floors`]); the world is what one sees. Here the two are laid one
//! on the other and every place where they part is a [`Finding`]:
//!
//! * an obstacle one can come against, with nothing drawn along it at the
//!   height of a person: an **invisible barrier** ([`Kind::Unseen`]);
//! * something upright drawn at the height of a person, where a body can
//!   stand right in it: a **wall one walks through** ([`Kind::Unfelt`]);
//! * a floor with no surface drawn at its height ([`Kind::Unlaid`]);
//! * a place where the feet are not on the highest thing drawn under them:
//!   one **walks in the air or in the ground** ([`Kind::Adrift`]).
//!
//! It samples: so many points along the obstacles, one wall triangle in so
//! many, a grid of places to stand ([`Sampling`]). One pass over the
//! triangles of the world, whatever its size.

use std::collections::HashMap;

use glam::{Vec2, Vec3};
use rimini_domain::city::{City, KERB};
use rimini_domain::floor::{Against, Datum, Obstacle, Under};
use rimini_domain::matter::Matter;
use rimini_domain::railway::RAIL_HEIGHT;
use rimini_domain::shape::{Aabb, distance_to_segment};
use rimini_domain::shrubs::SINKS;
use rimini_domain::walk::{BODY_HEIGHT, BODY_RADIUS, STEP_RISE};

use crate::mesh::{Chunk, MeshBuffer, World};

mod gaze;
pub mod rests;
pub mod walls;

/// How far from an obstacle what is drawn of it may be, in metres: plinths,
/// cornices and the thickness of a wall stand between the two.
pub const NEAR: f32 = 0.45;
/// How far a drawn floor may be from the height one stands at, in metres.
pub const LEVEL: f32 = 0.03;
/// The least of a drawn wall, in m² at the height of a person, that counts
/// as something one should not walk through.
pub const LEAST_WALL: f32 = 0.03;
/// How much above the reach of a step the height of a person begins.
const CLEAR_OF_STEPS: f32 = 0.05;
/// An obstacle is looked for in the topmost part of what a body meets of
/// it, so many metres: the chest and the head before a wall, the whole of a
/// low parapet. Steps and plinths at its foot do not make a wall of it.
const CHEST: f32 = 0.6;
/// Side of the cells the questions are sorted into, in metres.
const CELL: f32 = 2.0;
/// A body is tried a little smaller than it is where obstacles meet at a
/// corner: the point is whether one comes there at all.
const SLIM: f32 = 0.2;

/// Where walking and drawing part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// An obstacle with nothing drawn along it at the height of a person.
    Unseen,
    /// Something upright drawn at the height of a person, and a body can
    /// stand in it.
    Unfelt,
    /// A floor with no surface drawn at its height.
    Unlaid,
    /// The feet are not on the highest thing drawn under them.
    Adrift,
}

impl Kind {
    /// Every kind, in the order of a report.
    pub const ALL: [Self; 4] = [Self::Unseen, Self::Unfelt, Self::Unlaid, Self::Adrift];
}

/// One place where walking and drawing part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finding {
    /// What is wrong.
    pub kind: Kind,
    /// Where, on the plan.
    pub at: Vec2,
    /// How high the feet of who meets it are, in metres above the sea.
    pub feet: f32,
    /// By how much: for [`Kind::Adrift`], how far above what is drawn the
    /// feet are (negative: below it); for [`Kind::Unfelt`], the m² of wall
    /// the body stands in; nothing for the others.
    pub by: f32,
    /// What the thing is made of: the obstacle, or the wall walked through.
    pub matter: Option<Matter>,
}

/// How closely to look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sampling {
    /// Metres between two looks along an obstacle (at least one each).
    pub along: f32,
    /// One wall triangle in so many is tried for walking through.
    pub walls: usize,
    /// Metres between the places where the feet are compared with the
    /// ground drawn under them; `None` to leave that out.
    pub ground: Option<f32>,
    /// Only what lies in this part of the plan, if any.
    pub window: Option<Aabb>,
}

impl Sampling {
    /// Everything, closely: for a test district.
    pub fn close() -> Self {
        Self {
            along: 1.0,
            walls: 1,
            ground: Some(1.5),
            window: None,
        }
    }

    /// A light look at a whole city: a few seconds for Rimini.
    pub fn light() -> Self {
        Self {
            along: 4.0,
            walls: 7,
            ground: Some(6.0),
            window: None,
        }
    }
}

/// What a check found, and how much it looked at.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    /// Where walking and drawing part.
    pub findings: Vec<Finding>,
    /// How many looks of each kind were taken, in the order of [`Kind::ALL`].
    pub looked: [usize; 4],
    /// Stretches of bank: there it is the water that stops, drawn below.
    pub banks: usize,
    /// Places on the asphalt of a carriageway: it is drawn a kerb lower than
    /// the ground of the city, on purpose, and everywhere by as much.
    pub kerbs: usize,
    /// Places right on a rail: seven centimetres of steel, everywhere as
    /// high over the ballast. One steps over it, nobody stands on it.
    pub rails: usize,
}

impl Report {
    /// The findings of one kind.
    pub fn of(&self, kind: Kind) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(move |finding| finding.kind == kind)
    }

    /// How many findings of one kind.
    pub fn count(&self, kind: Kind) -> usize {
        self.of(kind).count()
    }
}

/// A question asked to the triangles of the world about one point.
#[derive(Debug, Clone, Copy)]
enum Question {
    /// Is anything drawn within [`NEAR`] of here, between these heights?
    Seen {
        low: f32,
        high: f32,
        found: bool,
        feet: f32,
        matter: Matter,
    },
    /// Is a surface drawn here at this height?
    Laid { height: f32, found: bool },
    /// What is the highest surface drawn here, no more than a step above
    /// the feet?
    /// `edge` is what is seen there of a face that ends right there: on
    /// the edge of a step one is on it and beside it.
    Under {
        feet: f32,
        top: f32,
        edge: f32,
        of: Matter,
    },
}

#[derive(Debug, Default)]
struct Questions {
    asked: Vec<(Vec2, Question)>,
    cells: HashMap<(i32, i32), Vec<u32>>,
}

fn cell_of(point: Vec2) -> (i32, i32) {
    (
        (point.x / CELL).floor() as i32,
        (point.y / CELL).floor() as i32,
    )
}

impl Questions {
    fn ask(&mut self, at: Vec2, question: Question) {
        self.cells
            .entry(cell_of(at))
            .or_default()
            .push(self.asked.len() as u32);
        self.asked.push((at, question));
    }

    /// The questions asked inside a box of the plan.
    fn within(&self, low: Vec2, high: Vec2) -> Vec<u32> {
        let (from, to) = (cell_of(low), cell_of(high));
        let mut found = Vec::new();
        for column in from.0..=to.0 {
            for row in from.1..=to.1 {
                if let Some(cell) = self.cells.get(&(column, row)) {
                    found.extend(cell.iter().copied());
                }
            }
        }
        found
    }
}

/// The height of the ground and of what one stands on at a point, and the
/// feet of who stands there above the ground.
fn standing(city: &City, point: Vec2) -> (f32, f32) {
    let ground = city.ground(point);
    let feet = city.standing(point).height();
    (feet, feet - ground)
}

/// Where the questions about one obstacle are asked.
fn along(obstacle: &Obstacle, every: f32) -> impl Iterator<Item = Vec2> + '_ {
    let length = obstacle.a.distance(obstacle.b);
    let looks = ((length / every.max(0.1)).floor() as usize).max(1);
    (0..looks).map(move |look| {
        obstacle
            .a
            .lerp(obstacle.b, (look as f32 + 0.5) / looks as f32)
    })
}

/// Asks, for every obstacle a body can come against, whether it is drawn.
fn ask_obstacles(city: &City, sampling: &Sampling, questions: &mut Questions, report: &mut Report) {
    for obstacle in city.obstacles() {
        if obstacle.matter == Matter::Water {
            report.banks += 1;
            continue;
        }
        // The side of a floor is asked about with its floor.
        if obstacle.against == Against::Feet {
            continue;
        }
        let sides: &[f32] = if obstacle.two_sided {
            &[1.0, -1.0]
        } else {
            &[1.0]
        };
        for at in along(obstacle, sampling.along) {
            if sampling.window.is_some_and(|window| !window.contains(at)) {
                continue;
            }
            let ground = city.ground(at);
            let (foot, top) = match obstacle.datum {
                Datum::Ground => (
                    ground + obstacle.reach.foot(),
                    ground + obstacle.reach.top(),
                ),
                Datum::Sea => (obstacle.reach.foot(), obstacle.reach.top()),
            };
            // From each side one can stand on: the heights a body there
            // would meet the obstacle at.
            let mut band: Option<(f32, f32, f32)> = None;
            for side in sides {
                let beside = at + obstacle.normal * *side * (BODY_RADIUS + 0.03);
                let (feet, above) = standing(city, beside);
                if !city.can_stand(beside, SLIM, above)
                    || !obstacle.stops(above, city.ground(beside))
                {
                    continue;
                }
                let high = (feet + BODY_HEIGHT).min(top);
                let low = (feet + STEP_RISE + CLEAR_OF_STEPS)
                    .max(foot)
                    .max(high - CHEST);
                if high - low > 0.05 {
                    band = Some(band.map_or((low, high, feet), |(l, h, f)| {
                        (l.min(low), h.max(high), f.min(feet))
                    }));
                }
            }
            if let Some((low, high, feet)) = band {
                report.looked[0] += 1;
                questions.ask(
                    at,
                    Question::Seen {
                        low,
                        high,
                        found: false,
                        feet,
                        matter: obstacle.matter,
                    },
                );
            }
        }
    }
}

/// Asks, for every floor one can stand on, whether its surface is drawn.
fn ask_floors(city: &City, sampling: &Sampling, questions: &mut Questions, report: &mut Report) {
    for floor in city.floors() {
        // Just inside one of its sides, where no higher floor covers it (a
        // floor with air below is looked at wherever it is).
        let solid = floor.under() == Under::Solid;
        let shown = floor.outline().edges().find_map(|(a, b)| {
            let inwards = Vec2::new(a.y - b.y, b.x - a.x).normalize_or_zero();
            let at = a.midpoint(b) + inwards * 0.08;
            let on_top = (city.standing(at).height() - floor.height()).abs() < 1e-4;
            (floor.covers(at) && (on_top || !solid)).then_some(at)
        });
        let Some(at) = shown else {
            continue;
        };
        if sampling.window.is_some_and(|window| !window.contains(at)) {
            continue;
        }
        report.looked[2] += 1;
        questions.ask(
            at,
            Question::Laid {
                height: floor.height(),
                found: false,
            },
        );
    }
}

/// Asks, on a grid of places where one can stand, what is drawn under the feet.
fn ask_ground(city: &City, sampling: &Sampling, questions: &mut Questions, report: &mut Report) {
    let Some(every) = sampling.ground else {
        return;
    };
    let bounds = sampling.window.unwrap_or(city.bounds());
    let every = every.max(0.25);
    let (columns, rows) = (
        ((bounds.max.x - bounds.min.x) / every) as usize,
        ((bounds.max.y - bounds.min.y) / every) as usize,
    );
    for row in 0..=rows {
        for column in 0..=columns {
            // Off the lines of the lattice of the ground, where two triangles meet.
            let at = bounds.min + Vec2::new(column as f32 + 0.37, row as f32 + 0.41) * every;
            if !city.is_free(at, BODY_RADIUS) {
                continue;
            }
            report.looked[3] += 1;
            let feet = city.standing(at).height();
            questions.ask(
                at,
                Question::Under {
                    feet,
                    top: f32::NEG_INFINITY,
                    edge: f32::NEG_INFINITY,
                    of: Matter::Paving,
                },
            );
        }
    }
}

/// A triangle of the world on the plan: corners as (east, north) and heights.
#[derive(Debug, Clone, Copy)]
struct Drawn {
    corners: [Vec3; 3],
    /// How much it faces up: 1 a floor, 0 a wall, -1 a ceiling.
    up: f32,
    matter: Matter,
}

impl Drawn {
    /// A triangle of a mesh; nothing, if it has no area.
    fn of(mesh: &MeshBuffer, corners: [u32; 3], matter: Matter) -> Option<Self> {
        let corner = |index: u32| {
            let position = mesh.positions.get(index as usize);
            position.copied().map(Vec3::from_array)
        };
        let corners = [
            corner(corners[0])?,
            corner(corners[1])?,
            corner(corners[2])?,
        ];
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        Some(Self {
            corners,
            up: normal.try_normalize()?.y,
            matter,
        })
    }

    fn plan(&self) -> [Vec2; 3] {
        self.corners.map(|corner| Vec2::new(corner.x, -corner.z))
    }

    /// The height of its plane over a point of the plan, if the point is
    /// under it or a hair outside, where two triangles meet.
    fn height_over(&self, point: Vec2) -> Option<f32> {
        self.over(point).map(|(height, _)| height)
    }

    /// The same, and whether the point is under it for certain.
    fn over(&self, point: Vec2) -> Option<(f32, bool)> {
        let [a, b, c] = self.plan();
        let whole = (b - a).perp_dot(c - a);
        if whole.abs() < 1e-9 {
            return None;
        }
        let (u, v) = (
            (point - a).perp_dot(c - a) / whole,
            (b - a).perp_dot(point - a) / whole,
        );
        let slack = 1e-4;
        (u >= -slack && v >= -slack && u + v <= 1.0 + slack).then(|| {
            let [ha, hb, hc] = self.corners.map(|corner| corner.y);
            let inside = u >= 0.0 && v >= 0.0 && u + v <= 1.0;
            (ha + (hb - ha) * u + (hc - ha) * v, inside)
        })
    }

    /// What is left of it between two heights.
    fn between(&self, low: f32, high: f32) -> Vec<Vec3> {
        let cut = |points: &[Vec3], keep: &dyn Fn(f32) -> bool, level: f32| {
            let mut kept = Vec::with_capacity(points.len() + 1);
            for (index, &from) in points.iter().enumerate() {
                let to = points[(index + 1) % points.len()];
                if keep(from.y) {
                    kept.push(from);
                }
                if keep(from.y) != keep(to.y) {
                    kept.push(from.lerp(to, (level - from.y) / (to.y - from.y)));
                }
            }
            kept
        };
        let above = cut(&self.corners, &|height| height >= low, low);
        cut(&above, &|height| height <= high, high)
    }
}

/// The area of a flat polygon in space, and its middle.
fn area_and_middle(polygon: &[Vec3]) -> (f32, Vec3) {
    let Some(&first) = polygon.first() else {
        return (0.0, Vec3::ZERO);
    };
    let (mut area, mut middle) = (0.0, Vec3::ZERO);
    for pair in polygon.windows(2).skip(1) {
        let piece = (pair[0] - first).cross(pair[1] - first).length() * 0.5;
        area += piece;
        middle += (first + pair[0] + pair[1]) / 3.0 * piece;
    }
    if area > 0.0 {
        (area, middle / area)
    } else {
        (0.0, first)
    }
}

/// How far a point of the plan is from a polygon in space, seen from above.
fn distance_on_the_plan(point: Vec2, polygon: &[Vec3]) -> f32 {
    let plan: Vec<Vec2> = polygon
        .iter()
        .map(|corner| Vec2::new(corner.x, -corner.z))
        .collect();
    let mut nearest = f32::INFINITY;
    let (mut turns_left, mut turns_right) = (true, true);
    let mut covered = 0.0_f32;
    for (index, &from) in plan.iter().enumerate() {
        let to = plan[(index + 1) % plan.len()];
        nearest = nearest.min(distance_to_segment(point, from, to));
        covered += (from - plan[0]).perp_dot(to - plan[0]);
        let turn = (to - from).perp_dot(point - from);
        turns_left &= turn >= 0.0;
        turns_right &= turn <= 0.0;
    }
    // Inside a polygon that lies flat, the point is on it. An upright one is
    // a line from above: a point further along that line is not on it.
    if covered.abs() > 1e-4 && (turns_left || turns_right) {
        0.0
    } else {
        nearest
    }
}

/// Lets a triangle answer the questions asked near it.
fn answer(drawn: &Drawn, questions: &mut Questions) {
    let plan = drawn.plan();
    let low = plan[0].min(plan[1]).min(plan[2]);
    let high = plan[0].max(plan[1]).max(plan[2]);
    let heights = drawn.corners.map(|corner| corner.y);
    let (lowest, highest) = (
        heights[0].min(heights[1]).min(heights[2]),
        heights[0].max(heights[1]).max(heights[2]),
    );
    for index in questions.within(low - NEAR - SINKS, high + NEAR + SINKS) {
        let Some((at, question)) = questions.asked.get_mut(index as usize) else {
            continue;
        };
        match question {
            Question::Seen {
                low,
                high,
                found,
                matter,
                ..
            } => {
                if *found || drawn.matter == Matter::Water || highest < *low || lowest > *high {
                    continue;
                }
                let part = drawn.between(*low, *high);
                // The branches that stop are inside the leaves one sees.
                let deep = if *matter == Matter::Foliage {
                    SINKS
                } else {
                    0.0
                };
                *found = part.len() >= 2 && distance_on_the_plan(*at, &part) <= NEAR + deep;
            }
            Question::Laid { height, found } => {
                if !*found && drawn.up > 0.5 {
                    *found = drawn
                        .height_over(*at)
                        .is_some_and(|over| (over - *height).abs() <= LEVEL);
                }
            }
            Question::Under {
                feet,
                top,
                edge,
                of,
            } => {
                if drawn.up > 0.5
                    && drawn.matter != Matter::Foliage
                    && let Some((over, inside)) = drawn.over(*at)
                    && over <= *feet + STEP_RISE
                {
                    if !inside {
                        // Of all that ends here, what is nearest the feet.
                        if (over - *feet).abs() < (*edge - *feet).abs() {
                            *edge = over;
                        }
                    } else if over > *top {
                        (*top, *of) = (over, drawn.matter);
                    }
                }
            }
        }
    }
}

/// Whether a body can stand right in a drawn wall: tried from its two
/// sides, each with the feet where one stands there.
fn walked_through(city: &City, drawn: &Drawn) -> Option<Finding> {
    if drawn.up.abs() > 0.5 || !(drawn.matter.stops() || drawn.matter == Matter::Glass) {
        return None;
    }
    let plan = drawn.plan();
    let middle = (plan[0] + plan[1] + plan[2]) / 3.0;
    let normal = (drawn.corners[1] - drawn.corners[0]).cross(drawn.corners[2] - drawn.corners[0]);
    let out = Vec2::new(normal.x, -normal.z).normalize_or_zero();
    let heights = drawn.corners.map(|corner| corner.y);
    let highest = heights[0].max(heights[1]).max(heights[2]);
    let lowest = heights[0].min(heights[1]).min(heights[2]);
    [out, -out].into_iter().find_map(|side| {
        let (feet, _) = standing(city, middle + side * 0.06);
        let (low, high) = (feet + STEP_RISE + CLEAR_OF_STEPS, feet + BODY_HEIGHT);
        if highest < low || lowest > high {
            return None;
        }
        let part = drawn.between(low, high);
        let (area, centre) = area_and_middle(&part);
        if area < LEAST_WALL {
            return None;
        }
        // In its middle, and from there every metre towards its corners: of
        // a long wall one stretch may be open to the body and another not.
        let through = looks_across(&part, centre).into_iter().find(|at| {
            // Higher up a step the same riser is under the feet.
            let feet = city.standing(*at + side * 0.06).height();
            // Of a low wall down a slope it is not enough that its upper end
            // is higher than a step over whoever stands at its foot.
            let body = drawn.between(feet + STEP_RISE + CLEAR_OF_STEPS, feet + BODY_HEIGHT);
            body.len() > 2
                && distance_on_the_plan(*at, &body) < 0.02
                && city.can_stand(*at, BODY_RADIUS, feet - city.ground(*at))
        });
        through.map(|at| Finding {
            kind: Kind::Unfelt,
            at,
            feet,
            by: area,
            matter: Some(drawn.matter),
        })
    })
}

/// The points of the plan where a body is tried in a piece of wall: its
/// middle, and a metre apart from there to near each of its corners.
fn looks_across(part: &[Vec3], centre: Vec3) -> Vec<Vec2> {
    let plan = |point: Vec3| Vec2::new(point.x, -point.z);
    let middle = plan(centre);
    let mut looks = vec![middle];
    for corner in part {
        let corner = plan(*corner);
        let far = middle.distance(corner);
        let mut gone = 1.0;
        while gone < far - 0.3 {
            looks.push(middle.lerp(corner, gone / far));
            gone += 1.0;
        }
    }
    looks
}

/// Lets the crowns of the trees answer too: they are in no chunk, and the
/// low limbs of a small tree are what one sees over its short trunk. Leaves
/// stop nobody and carry nobody: they are not tried as walls.
fn answer_from_the_crowns(world: &World, questions: &mut Questions) {
    for tree in world.grove().trees() {
        let mut crown = Chunk::default();
        world.grove().as_triangles(tree, false, &mut crown);
        for (_, matter, mesh) in crown.pieces() {
            for corners in mesh.indices.as_chunks::<3>().0 {
                if let Some(drawn) = Drawn::of(mesh, *corners, matter) {
                    answer(&drawn, questions);
                }
            }
        }
    }
}

/// Lays the city on the world drawn for it and says where they part.
pub fn check(city: &City, world: &World, sampling: &Sampling) -> Report {
    let mut report = Report::default();
    let mut questions = Questions::default();
    ask_obstacles(city, sampling, &mut questions, &mut report);
    ask_floors(city, sampling, &mut questions, &mut report);
    ask_ground(city, sampling, &mut questions, &mut report);
    answer_from_the_crowns(world, &mut questions);
    let (mut walls, mut through) = (0_usize, Vec::new());
    for (_, chunk) in world.chunks() {
        // Dirt lies on a wall: it is no wall.
        let solid = chunk.pieces().filter(|(surface, ..)| !surface.is_film());
        for (_, matter, mesh) in solid {
            for corners in mesh.indices.as_chunks::<3>().0 {
                let Some(drawn) = Drawn::of(mesh, *corners, matter) else {
                    continue;
                };
                answer(&drawn, &mut questions);
                let middle = (drawn.plan()[0] + drawn.plan()[1] + drawn.plan()[2]) / 3.0;
                if drawn.up.abs() > 0.5
                    || sampling
                        .window
                        .is_some_and(|window| !window.contains(middle))
                {
                    continue;
                }
                // Only walls near the height of somebody are worth a try.
                let ground = city.ground(middle);
                let heights = drawn.corners.map(|corner| corner.y);
                let (lowest, highest) = (
                    heights[0].min(heights[1]).min(heights[2]),
                    heights[0].max(heights[1]).max(heights[2]),
                );
                if highest < ground + STEP_RISE || lowest > ground + BODY_HEIGHT + 3.0 {
                    continue;
                }
                walls += 1;
                if walls.is_multiple_of(sampling.walls.max(1)) {
                    report.looked[1] += 1;
                    through.extend(walked_through(city, &drawn));
                }
            }
        }
    }
    for (at, question) in &questions.asked {
        let finding = match *question {
            Question::Seen {
                found: false,
                feet,
                matter,
                ..
            } => Some((Kind::Unseen, feet, 0.0, Some(matter))),
            Question::Laid {
                found: false,
                height,
            } => Some((Kind::Unlaid, height, 0.0, None)),
            Question::Under {
                feet,
                top,
                edge,
                of,
            } if (feet - top).abs() > LEVEL && (feet - edge).abs() > LEVEL => {
                // The iron that lies so low is a lid or a grate of the road.
                let road = matches!(of, Matter::Asphalt | Matter::Iron);
                if road && (feet - top - KERB).abs() <= LEVEL {
                    report.kerbs += 1;
                    None
                } else if of == Matter::Iron && (top - feet - RAIL_HEIGHT).abs() <= LEVEL {
                    report.rails += 1;
                    None
                } else {
                    Some((Kind::Adrift, feet, feet - top, Some(of)))
                }
            }
            Question::Seen { .. } | Question::Laid { .. } | Question::Under { .. } => None,
        };
        report
            .findings
            .extend(finding.map(|(kind, feet, by, matter)| Finding {
                kind,
                at: *at,
                feet,
                by,
                matter,
            }));
    }
    report.findings.extend(through);
    report
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::CityParts;
    use rimini_domain::fixtures::{district_parts, hilly_district_parts};
    use rimini_domain::floor::fixtures::{self, PALACE};
    use rimini_domain::floor::portico::RESPOND_PLINTH;
    use rimini_domain::floor::{Floor, PALE_STONE, Walkway};
    use rimini_domain::front::Order;

    use super::*;
    use crate::{Detail, build, build_with};

    fn city(parts: CityParts) -> City {
        City::new(parts).expect("a city")
    }

    /// What a check finds, kind by kind, as places a person can read.
    fn told(report: &Report, kind: Kind) -> Vec<String> {
        report
            .of(kind)
            .take(12)
            .map(|found| {
                format!(
                    "{:.1},{:.1} feet {:.2} by {:.2} {:?}",
                    found.at.x, found.at.y, found.feet, found.by, found.matter
                )
            })
            .collect()
    }

    #[test]
    fn a_lid_in_the_road_is_as_low_as_the_asphalt_around_it() {
        use rimini_domain::city::{ElementId, Paving, Street, StreetKind};
        use rimini_domain::cover::Cover;

        let line = vec![Vec2::new(-30.0, 0.0), Vec2::new(30.0, 0.0)];
        let (kind, paving) = (StreetKind::Local, Some(Paving::Asphalt));
        let road = Street::new(ElementId(1), line, kind, Some(7.0), paving, None, false);
        // Four rows of them, so that somebody steps on one.
        let places = (-40..40)
            .flat_map(|step| [-2.25, -0.75, 0.75, 2.25].map(|y| Vec2::new(step as f32 * 0.7, y)));
        let lids = places.filter_map(|at| Cover::round(at, 0.65).ok());
        let parts = CityParts {
            name: "road".into(),
            streets: road.into_iter().collect(),
            covers: lids.collect(),
            ..district_parts()
        };
        assert_eq!(parts.covers.len(), 320);
        let city = city(CityParts {
            buildings: Vec::new(),
            ..parts
        });
        let report = check(&city, &build(&city), &Sampling::close());
        let iron = report
            .of(Kind::Adrift)
            .filter(|found| found.matter == Some(Matter::Iron));
        assert_eq!(iron.count(), 0, "{:?}", told(&report, Kind::Adrift));
        assert!(report.kerbs > 0);
    }

    #[test]
    fn on_the_edge_of_a_step_one_is_on_it_and_beside_it() {
        let flat = |x: (f32, f32), y: f32| Drawn {
            corners: [
                Vec3::new(x.0, y, 0.0),
                Vec3::new(x.1, y, 0.0),
                Vec3::new(x.0, y, -2.0),
            ],
            up: 1.0,
            matter: Matter::Paving,
        };
        // A step 11 cm higher that begins at 1 m: a tenth of a millimetre
        // before it, and a hand before it.
        let (low, high) = (flat((0.0, 3.0), 1.0), flat((1.0, 3.0), 1.11));
        for (east, on_the_edge) in [(0.9999, true), (0.9, false)] {
            let at = Vec2::new(east, 0.5);
            assert_eq!(high.over(at), on_the_edge.then_some((1.11, false)));
            assert!(low.over(at).is_some_and(|(_, inside)| inside));
        }
        // What is drawn 11 cm off is still told, also beside an edge.
        let mut questions = Questions::default();
        for feet in [1.0, 1.2] {
            questions.ask(
                Vec2::new(0.9999, 0.5),
                Question::Under {
                    feet,
                    top: f32::NEG_INFINITY,
                    edge: f32::NEG_INFINITY,
                    of: Matter::Paving,
                },
            );
        }
        for drawn in [&high, &low] {
            answer(drawn, &mut questions);
        }
        let off = |question: &Question| match question {
            Question::Under {
                feet, top, edge, ..
            } => (feet - top).abs() > LEVEL && (feet - edge).abs() > LEVEL,
            _ => true,
        };
        let told: Vec<bool> = questions.asked.iter().map(|(_, q)| off(q)).collect();
        assert_eq!(told, [false, true]);
    }

    #[test]
    fn on_a_square_with_two_palaces_what_stops_is_drawn_and_what_is_drawn_stops() {
        for parts in [fixtures::square_parts(), fixtures::sloping_square_parts()] {
            let city = city(parts);
            for detail in [Detail::Full, Detail::Light] {
                let report = check(&city, &build_with(&city, detail), &Sampling::close());
                // It looked: at piers and walls, at the walls drawn, at
                // every step and floor, at the ground of the square.
                assert!(report.looked[0] > 150, "{:?}", report.looked);
                assert!(report.looked[1] > 2000, "{:?}", report.looked);
                assert!(
                    report.looked[2] >= city.floors().len() / 2,
                    "{:?}",
                    report.looked
                );
                assert!(report.looked[3] > 1500, "{:?}", report.looked);
                for kind in [Kind::Unseen, Kind::Unfelt, Kind::Unlaid] {
                    assert_eq!(
                        told(&report, kind),
                        Vec::<String>::new(),
                        "{kind:?} with {detail:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn recessed_doors_and_low_eaves_stop_where_they_are_drawn() {
        use rimini_domain::city::RoofShape;

        // A theatre with a door in its flanks, a tower with a doorway at its
        // foot, and sheds whose roofs come down at the height of a head.
        let shed = |x: f32, roof| fixtures::shed_at(Vec2::new(x, 2.0), roof);
        let buildings = [
            fixtures::theatre_at(Vec2::new(10.0, 0.0)),
            fixtures::tower_at(Vec2::new(40.0, 2.0), 5.9),
            shed(56.0, RoofShape::Hipped),
            shed(80.0, RoofShape::Gabled),
        ];
        let buildings = buildings.map(|building| building.expect("a building"));
        let city = city(fixtures::square_with(buildings.to_vec()));
        for detail in [Detail::Full, Detail::Light] {
            let report = check(&city, &build_with(&city, detail), &Sampling::close());
            assert!(report.looked[0] > 150 && report.looked[1] > 1000);
            for kind in [Kind::Unseen, Kind::Unfelt, Kind::Unlaid] {
                assert_eq!(
                    told(&report, kind),
                    Vec::<String>::new(),
                    "{kind:?} with {detail:?}"
                );
            }
        }
    }

    #[test]
    fn a_wall_where_arches_are_drawn_is_an_invisible_barrier_and_is_found() {
        // The world shows a palace on its arches; the city believes it is a
        // plain building, walled all around: the old way.
        let open = city(fixtures::square_parts());
        let mut walled = fixtures::square_parts();
        walled.buildings = walled.buildings.iter().map(without_its_front).collect();
        let walled = city(walled);
        let report = check(&walled, &build(&open), &Sampling::close());
        let unseen: Vec<&Finding> = report.of(Kind::Unseen).collect();
        // Across every arch of the two palaces, a look every metre, but for
        // as much beside each jamb as a look reaches; the plinths of the
        // loggia stand further into its arches.
        let open_to_looks: f32 = open
            .buildings()
            .iter()
            .filter_map(|building| building.front())
            .map(|front| {
                let plinth = match front.order() {
                    Order::Responds(_) => RESPOND_PLINTH.0,
                    Order::Pilasters => 0.0,
                };
                f32::from(front.bays()) * 2.0 * (front.radius() - plinth - NEAR)
            })
            .sum();
        assert!(open_to_looks > 30.0, "{open_to_looks}");
        assert!(
            unseen.len() as f32 >= open_to_looks - 2.0,
            "{} of {open_to_looks}",
            unseen.len()
        );
        assert!(unseen.iter().all(|found| found.at.y.abs() < 0.01));
        let palace = open.buildings()[0].front().expect("its front");
        for axis in palace.axes() {
            assert!(
                unseen
                    .iter()
                    .any(|found| (found.at.x - PALACE.x - axis).abs() < 1.0)
            );
        }
        // And the steps drawn before them are floors nobody can stand on:
        // the feet are in the stone.
        assert!(
            report.count(Kind::Adrift) > 5,
            "{}",
            report.count(Kind::Adrift)
        );
    }

    fn without_its_front(
        building: &rimini_domain::city::Building,
    ) -> rimini_domain::city::Building {
        use rimini_domain::city::{Building, BuildingSpec};
        let outline = building.outline().points().to_vec();
        Building::new(BuildingSpec {
            height: Some(building.eaves()),
            ..BuildingSpec::new(building.id(), outline, building.kind())
        })
        .expect("the same building, plain")
    }

    #[test]
    fn a_wall_drawn_where_the_city_lets_one_through_is_found() {
        // The other way round: the city has porticoes, the world drew plain walls.
        let open = city(fixtures::square_parts());
        let mut walled = fixtures::square_parts();
        walled.buildings = walled.buildings.iter().map(without_its_front).collect();
        let report = check(&open, &build(&city(walled)), &Sampling::close());
        let unfelt: Vec<&Finding> = report.of(Kind::Unfelt).collect();
        assert!(unfelt.len() > 50, "{}", unfelt.len());
        // On the line of the fronts, where the arches are open.
        assert!(unfelt.iter().filter(|found| found.at.y.abs() < 0.3).count() > 30);
        // The floors of the porticoes and their steps were not drawn at all.
        assert_eq!(report.count(Kind::Unlaid), report.looked[2]);
        // Inside, the city has piers and a wall at the back the world never
        // drew: barriers nobody sees. On the line of the front the piers
        // stand in the wall that is drawn, and are seen.
        let unseen: Vec<&Finding> = report.of(Kind::Unseen).collect();
        assert!(unseen.len() > 50, "{}", unseen.len());
        assert!(
            unseen
                .iter()
                .all(|found| found.at.y > 0.3 || found.at.y < -0.5)
        );
    }

    #[test]
    fn steps_somebody_wrote_down_are_drawn_where_one_climbs_them() {
        let mut parts = fixtures::sloping_square_parts();
        let foot = (Vec2::new(40.0, -20.0), Vec2::new(44.0, -20.0));
        let slab = [
            Vec2::new(60.0, -20.0),
            Vec2::new(64.0, -20.0),
            Vec2::new(64.0, -16.0),
            Vec2::new(60.0, -16.0),
        ];
        let slab = Floor::new(slab, 3.0, Under::Open(2.8), Matter::Paving).expect("a slab");
        parts.walkways = vec![
            Walkway::steps(foot, 5, (0.32, 0.16), PALE_STONE).expect("steps"),
            Walkway::platform(slab),
        ];
        let with_steps = city(parts);
        let report = check(&with_steps, &build(&with_steps), &Sampling::close());
        for kind in [Kind::Unseen, Kind::Unfelt, Kind::Unlaid] {
            assert_eq!(told(&report, kind), Vec::<String>::new(), "{kind:?}");
        }
        // The same city on a world that never heard of them.
        let plain = city(fixtures::sloping_square_parts());
        let report = check(&with_steps, &build(&plain), &Sampling::close());
        assert_eq!(
            report.count(Kind::Unlaid),
            6,
            "{:?}",
            told(&report, Kind::Unlaid)
        );
    }

    #[test]
    fn platforms_piers_and_rails_are_walked_as_they_are_drawn() {
        let station = city(fixtures::station_parts());
        assert_eq!((station.tracks().len(), station.platforms().len()), (2, 2));
        let tracks = Aabb::around([Vec2::new(-28.0, -78.0), Vec2::new(118.0, -50.0)]);
        let looking = Sampling {
            window: tracks,
            ground: Some(0.5),
            ..Sampling::close()
        };
        let report = check(&station, &build(&station), &looking);
        assert!(report.looked[2] > 20, "{:?}", report.looked);
        for kind in Kind::ALL {
            assert_eq!(told(&report, kind), Vec::<String>::new(), "{kind:?}");
        }
        // Two rails of seven centimetres every two tracks: one place in
        // thirty is on one.
        assert!((100..700).contains(&report.rails), "{}", report.rails);
    }

    #[test]
    fn the_test_district_is_walked_as_it_is_drawn() {
        for parts in [district_parts(), hilly_district_parts()] {
            let city = city(parts);
            let looking = Sampling {
                ground: Some(5.0),
                ..Sampling::close()
            };
            let report = check(&city, &build(&city), &looking);
            assert!(report.looked[0] > 1000 && report.looked[1] > 1000 && report.looked[3] > 1000);
            assert!(report.banks > 0, "the river has banks");
            for kind in [Kind::Unseen, Kind::Unfelt, Kind::Unlaid] {
                assert_eq!(told(&report, kind), Vec::<String>::new(), "{kind:?}");
            }
        }
    }

    #[test]
    fn a_window_keeps_the_check_to_one_place_and_the_same_check_finds_the_same() {
        let city = city(district_parts());
        let world = build(&city);
        let everywhere = check(&city, &world, &Sampling::light());
        let window = Aabb::around([Vec2::new(-30.0, -30.0), Vec2::new(30.0, 30.0)]);
        let here = check(
            &city,
            &world,
            &Sampling {
                window,
                ..Sampling::light()
            },
        );
        assert!(here.looked[0] > 0 && here.looked[0] < everywhere.looked[0] / 4);
        assert!(here.looked[3] > 0 && here.looked[3] < everywhere.looked[3] / 4);
        assert_eq!(everywhere, check(&city, &world, &Sampling::light()));
    }
}
