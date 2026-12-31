//! A fountain in tiers: basins one inside the other, each higher than the
//! one around it, and in the middle a stack of drums that may end in a pine
//! cone. Every body is described by its radius and its heights above the
//! paving. The Fontana della Pigna of piazza Cavour is one: two basins of
//! thirty sides, two drums, the pine cone that names it.

use glam::Vec2;

use crate::city::{Colour, ElementError, ElementId};
use crate::math::{TAU, sin_cos};
use crate::shape::Polygon;

/// The fewest and the most sides of a basin or of a drum that is not round.
pub const SIDES: (u8, u8) = (3, 48);
/// The smallest and the largest radius of the outermost basin, in metres.
pub const RADIUS: (f32, f32) = (0.5, 15.0);
/// The most basins, one inside the other.
pub const MOST_BASINS: usize = 4;
/// The most drums, one on top of the other.
pub const MOST_DRUMS: usize = 6;
/// The most spouts, and the most bollards.
pub const MOST_AROUND: u8 = 64;
/// How far below its rim the water of a basin lies, in metres: nobody
/// measures it, and it changes with the season.
pub const FREEBOARD: f32 = 0.25;
/// The straight pieces a round plan is drawn with.
pub const ROUND: u8 = 32;
/// The thinnest wall of a basin and the narrowest water around what stands
/// in it, in metres.
const THINNEST: f32 = 0.05;
/// The highest anything of a fountain reaches, in metres.
const HIGHEST: f32 = 30.0;

/// The plan of a basin or of a drum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plan {
    /// A circle.
    Round,
    /// A regular polygon of so many sides.
    Sided(u8),
}

impl Plan {
    /// How many corners the plan is drawn with.
    pub fn corners(self) -> u8 {
        match self {
            Self::Round => ROUND,
            Self::Sided(sides) => sides,
        }
    }

    fn is_valid(self) -> bool {
        match self {
            Self::Round => true,
            Self::Sided(sides) => (SIDES.0..=SIDES.1).contains(&sides),
        }
    }
}

/// A basin: a ring of wall that holds water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Basin {
    /// From the middle to the outside of its wall (to a corner), in metres.
    pub radius: f32,
    /// How thick its wall is, in metres.
    pub wall: f32,
    /// How high its rim is above the paving, in metres.
    pub rim: f32,
}

impl Basin {
    /// From the middle to the inside of its wall, in metres.
    pub fn inner(&self) -> f32 {
        self.radius - self.wall
    }

    /// How high its water lies above the paving, in metres.
    pub fn water(&self) -> f32 {
        self.rim - FREEBOARD.min(self.rim * 0.4)
    }
}

/// A drum of the stack in the middle. It begins where the one below ends
/// (the lowest, in the water of the innermost basin).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drum {
    /// Its plan.
    pub plan: Plan,
    /// From the middle to its face (to a corner), in metres.
    pub radius: f32,
    /// How high its top is above the paving, in metres.
    pub top: f32,
}

/// What stands on the last drum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Finial {
    /// Nothing: the drum ends flat.
    Bare,
    /// A low dome, a neck and a pine cone. Heights above the paving.
    PineCone {
        /// The top of the dome.
        cap: f32,
        /// The top of the neck: where the cone begins.
        neck: f32,
        /// How thick the neck is (its radius), in metres.
        neck_radius: f32,
        /// The tip of the cone.
        top: f32,
        /// The radius of the cone where it is widest, in metres.
        radius: f32,
    },
}

/// The spouts the water falls from: evenly around, on the wall of the
/// innermost basin (they pour into the one around it) or, where there is
/// one basin only, on the lowest drum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spouts {
    /// How many.
    pub count: u8,
    /// How high above the paving, in metres.
    pub height: f32,
}

/// The stone bollards that keep carts away, in a ring around the fountain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bollards {
    /// How many.
    pub count: u8,
    /// From the middle of the fountain to each of them, in metres.
    pub ring: f32,
    /// How high they are, in metres.
    pub height: f32,
    /// How thick they are (their radius), in metres.
    pub radius: f32,
}

/// What is known of a fountain before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct FountainSpec {
    /// Id in the source.
    pub id: ElementId,
    /// What it is called.
    pub name: Option<String>,
    /// The middle of its plan.
    pub centre: Vec2,
    /// Where the middle of one side of its basins looks.
    pub towards: Vec2,
    /// The plan of its basins.
    pub plan: Plan,
    /// The basins, from the outermost in.
    pub basins: Vec<Basin>,
    /// The drums in the middle, from the lowest up.
    pub drums: Vec<Drum>,
    /// What stands on the last drum.
    pub finial: Finial,
    /// Its spouts, if it has any.
    pub spouts: Option<Spouts>,
    /// The bollards around it, if there are any.
    pub bollards: Option<Bollards>,
    /// The colour of its stone.
    pub colour: Colour,
}

/// A fountain in tiers.
#[derive(Debug, Clone, PartialEq)]
pub struct Fountain {
    spec: FountainSpec,
    outline: Polygon,
}

/// What does not fit in the basins, if anything.
fn basins_problem(spec: &FountainSpec) -> Option<&'static str> {
    let Some(outermost) = spec.basins.first() else {
        return Some("a fountain has at least one basin");
    };
    if spec.basins.len() > MOST_BASINS {
        return Some("too many basins");
    }
    if !(RADIUS.0..=RADIUS.1).contains(&outermost.radius) {
        return Some("the plan is too small or too large for a fountain");
    }
    for basin in &spec.basins {
        if basin.wall < THINNEST || basin.inner() < THINNEST * 2.0 {
            return Some("the wall of a basin is too thin or leaves no room for water");
        }
        if !(0.2..=HIGHEST).contains(&basin.rim) {
            return Some("the rim of a basin is too low or too high");
        }
    }
    for pair in spec.basins.windows(2) {
        if pair[1].radius > pair[0].inner() - THINNEST {
            return Some("a basin does not fit inside the one around it");
        }
        if pair[1].rim <= pair[0].rim {
            return Some("an inner basin is no higher than the one around it");
        }
    }
    None
}

/// What does not fit in the stack in the middle, if anything.
fn stack_problem(spec: &FountainSpec, innermost: Basin) -> Option<&'static str> {
    if spec.drums.len() > MOST_DRUMS {
        return Some("too many drums");
    }
    let (mut width, mut height) = (innermost.inner() - THINNEST, innermost.rim);
    for drum in &spec.drums {
        if !drum.plan.is_valid() {
            return Some("a drum has between 3 and 48 sides, or is round");
        }
        if drum.radius < THINNEST || drum.radius > width {
            return Some("a drum is wider than what it stands in or on");
        }
        if drum.top <= height || drum.top > HIGHEST {
            return Some("a drum does not rise above what is below it");
        }
        (width, height) = (drum.radius, drum.top);
    }
    match spec.finial {
        Finial::Bare => None,
        Finial::PineCone { .. } if spec.drums.is_empty() => {
            Some("a pine cone needs a drum to stand on")
        }
        Finial::PineCone {
            cap,
            neck,
            neck_radius,
            top,
            radius,
        } => {
            let rises = height < cap && cap < neck && neck < top && top <= HIGHEST;
            let narrows = THINNEST * 0.5 <= neck_radius && neck_radius < radius && radius <= width;
            (!rises || !narrows)
                .then_some("the dome, the neck and the cone do not stand on each other")
        }
    }
}

/// What does not fit in the spouts and in the bollards, if anything.
fn around_problem(spec: &FountainSpec, outermost: Basin, innermost: Basin) -> Option<&'static str> {
    if let Some(spouts) = spec.spouts {
        if !(1..=MOST_AROUND).contains(&spouts.count) {
            return Some("a fountain has between 1 and 64 spouts");
        }
        // They pour from the wall of the innermost basin into the one around
        // it, or from the lowest drum into the only basin.
        let (below, above) = match (spec.basins.len(), spec.drums.first()) {
            (1, Some(drum)) => (innermost.water(), drum.top),
            (1, None) => return Some("the spouts have nothing to come out of"),
            (count, _) => (spec.basins[count - 2].water(), innermost.rim),
        };
        if spouts.height <= below || spouts.height >= above {
            return Some("the spouts are not above the water they pour into");
        }
    }
    if let Some(bollards) = spec.bollards {
        if !(3..=MOST_AROUND).contains(&bollards.count) {
            return Some("a ring has between 3 and 64 bollards");
        }
        let fits = (0.05..=0.4).contains(&bollards.radius)
            && (0.2..=1.5).contains(&bollards.height)
            && bollards.ring >= outermost.radius + bollards.radius + 0.2
            && bollards.ring <= RADIUS.1 * 2.0;
        if !fits {
            return Some("the bollards are no bollards, or stand in the basin");
        }
    }
    None
}

impl Fountain {
    /// Checks the measures: basins one inside the other and each higher
    /// than the one around it, drums that stand on each other and rise out
    /// of the water, a pine cone on a neck on a dome, spouts above the water
    /// they pour into, bollards outside the basin.
    pub fn new(mut spec: FountainSpec) -> Result<Self, ElementError> {
        let id = spec.id;
        let problem = |problem| Err(ElementError::Monument { id, problem });
        let mut measures = vec![spec.centre.x, spec.centre.y];
        measures.extend(spec.basins.iter().flat_map(|b| [b.radius, b.wall, b.rim]));
        measures.extend(spec.drums.iter().flat_map(|drum| [drum.radius, drum.top]));
        if let Finial::PineCone {
            cap,
            neck,
            neck_radius,
            top,
            radius,
        } = spec.finial
        {
            measures.extend([cap, neck, neck_radius, top, radius]);
        }
        measures.extend(spec.spouts.map(|spouts| spouts.height));
        measures.extend(
            spec.bollards
                .iter()
                .flat_map(|b| [b.ring, b.height, b.radius]),
        );
        if measures.iter().any(|measure| !measure.is_finite()) {
            return problem("every measure must be a number");
        }
        let Some(towards) = spec.towards.try_normalize() else {
            return problem("the fountain looks nowhere");
        };
        spec.towards = towards;
        if !spec.plan.is_valid() {
            return problem("a basin has between 3 and 48 sides, or is round");
        }
        if let Some(found) = basins_problem(&spec) {
            return problem(found);
        }
        let (Some(outermost), Some(innermost)) =
            (spec.basins.first().copied(), spec.basins.last().copied())
        else {
            return problem("a fountain has at least one basin");
        };
        if let Some(found) =
            stack_problem(&spec, innermost).or_else(|| around_problem(&spec, outermost, innermost))
        {
            return problem(found);
        }
        let corners = ring(spec.centre, towards, spec.plan, outermost.radius);
        let Ok(outline) = Polygon::new(corners) else {
            return problem("the plan is no outline");
        };
        Ok(Self { spec, outline })
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.spec.id
    }

    /// What it is called.
    pub fn name(&self) -> Option<&str> {
        self.spec.name.as_deref()
    }

    /// The middle of its plan.
    pub fn centre(&self) -> Vec2 {
        self.spec.centre
    }

    /// Unit direction the middle of one side of its basins looks in.
    pub fn towards(&self) -> Vec2 {
        self.spec.towards
    }

    /// The plan of its basins.
    pub fn plan(&self) -> Plan {
        self.spec.plan
    }

    /// The basins, from the outermost in.
    pub fn basins(&self) -> &[Basin] {
        &self.spec.basins
    }

    /// The drums in the middle, from the lowest up.
    pub fn drums(&self) -> &[Drum] {
        &self.spec.drums
    }

    /// What stands on the last drum.
    pub fn finial(&self) -> Finial {
        self.spec.finial
    }

    /// Its spouts, if it has any.
    pub fn spouts(&self) -> Option<Spouts> {
        self.spec.spouts
    }

    /// The bollards around it, if there are any.
    pub fn bollards(&self) -> Option<Bollards> {
        self.spec.bollards
    }

    /// The colour of its stone.
    pub fn colour(&self) -> Colour {
        self.spec.colour
    }

    /// The outside of its outermost basin: the corners, counter-clockwise;
    /// the side after the last corner is the one that looks `towards`.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// How high its highest part is above the paving, in metres.
    pub fn height(&self) -> f32 {
        let basins = self.spec.basins.iter().map(|basin| basin.rim);
        let drums = self.spec.drums.iter().map(|drum| drum.top);
        let finial = match self.spec.finial {
            Finial::Bare => 0.0,
            Finial::PineCone { top, .. } => top,
        };
        basins.chain(drums).fold(finial, f32::max)
    }

    /// The corners of a plan of this fountain with the given radius,
    /// counter-clockwise, turned like its basins.
    pub fn ring(&self, plan: Plan, radius: f32) -> Vec<Vec2> {
        ring(self.spec.centre, self.spec.towards, plan, radius).collect()
    }

    /// The unit direction `turn` radians counter-clockwise of `towards`.
    pub fn direction(&self, turn: f32) -> Vec2 {
        turned(self.spec.towards, turn)
    }

    /// What carries the spouts: the plan and the radius of the wall they
    /// come out of.
    fn carrier(&self) -> Option<(Plan, f32)> {
        match (self.spec.basins.as_slice(), self.spec.drums.first()) {
            ([_], Some(drum)) => Some((drum.plan, drum.radius)),
            ([_], None) | ([], _) => None,
            ([.., innermost], _) => Some((self.spec.plan, innermost.radius)),
        }
    }

    /// Where the spouts come out of their wall, and the unit direction each
    /// points in. Where the sides can be shared out evenly, each is in the
    /// middle of a side, beginning with the side that looks `towards`.
    pub fn spout_points(&self) -> Vec<(Vec2, Vec2)> {
        let (Some(spouts), Some((plan, radius))) = (self.spec.spouts, self.carrier()) else {
            return Vec::new();
        };
        (0..spouts.count)
            .map(|index| {
                let turn = TAU * f32::from(index) / f32::from(spouts.count);
                let out = self.direction(turn);
                (self.spec.centre + out * reach(plan, radius, turn), out)
            })
            .collect()
    }

    /// Where the bollards stand: evenly around, the first on the ray
    /// through the first corner of the basins.
    pub fn bollard_points(&self) -> Vec<Vec2> {
        let Some(bollards) = self.spec.bollards else {
            return Vec::new();
        };
        let first = match self.spec.plan {
            Plan::Round => 0.0,
            Plan::Sided(sides) => TAU / f32::from(sides) * 0.5,
        };
        (0..bollards.count)
            .map(|index| {
                let turn = first + TAU * f32::from(index) / f32::from(bollards.count);
                self.spec.centre + self.direction(turn) * bollards.ring
            })
            .collect()
    }
}

/// A unit direction turned counter-clockwise by an angle.
fn turned(direction: Vec2, turn: f32) -> Vec2 {
    let (sin, cos) = sin_cos(turn);
    Vec2::new(
        direction.x * cos - direction.y * sin,
        direction.x * sin + direction.y * cos,
    )
}

/// The corners of a plan around `centre`: the middle of the side after the
/// last corner looks `towards`.
fn ring(centre: Vec2, towards: Vec2, plan: Plan, radius: f32) -> impl Iterator<Item = Vec2> {
    let corners = plan.corners();
    let step = TAU / f32::from(corners);
    (0..corners)
        .map(move |corner| centre + turned(towards, step * (f32::from(corner) + 0.5)) * radius)
}

/// How far from the middle the face of a plan is, along the direction
/// `turn` radians counter-clockwise of the middle of its first side.
pub fn reach(plan: Plan, radius: f32, turn: f32) -> f32 {
    match plan {
        Plan::Round => radius,
        Plan::Sided(sides) => {
            let step = TAU / f32::from(sides.max(SIDES.0));
            // The angle from the middle of the nearest side.
            let aside = turn - (turn / step).round() * step;
            radius * sin_cos(step * 0.5).1 / sin_cos(aside).1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fountain like the one of piazza Cavour, a little simpler.
    fn spec() -> FountainSpec {
        FountainSpec {
            id: ElementId(11),
            name: Some("Fontana".to_owned()),
            centre: Vec2::new(-20.0, 6.0),
            towards: Vec2::new(0.0, 2.0),
            plan: Plan::Sided(12),
            basins: vec![
                Basin {
                    radius: 3.4,
                    wall: 0.4,
                    rim: 1.0,
                },
                Basin {
                    radius: 2.5,
                    wall: 0.3,
                    rim: 1.9,
                },
            ],
            drums: vec![
                Drum {
                    plan: Plan::Sided(9),
                    radius: 1.0,
                    top: 2.9,
                },
                Drum {
                    plan: Plan::Round,
                    radius: 0.4,
                    top: 3.4,
                },
            ],
            finial: Finial::PineCone {
                cap: 3.7,
                neck: 4.1,
                neck_radius: 0.1,
                top: 4.6,
                radius: 0.2,
            },
            spouts: Some(Spouts {
                count: 6,
                height: 1.4,
            }),
            bollards: Some(Bollards {
                count: 6,
                ring: 4.3,
                height: 0.75,
                radius: 0.12,
            }),
            colour: Colour([230, 228, 220]),
        }
    }

    #[test]
    fn the_outline_is_the_outermost_basin_with_a_side_that_looks_towards() {
        let fountain = Fountain::new(spec()).expect("a fountain");
        assert_eq!(fountain.towards(), Vec2::Y);
        let corners = fountain.outline().points();
        assert_eq!(corners.len(), 12);
        for corner in corners {
            assert!((corner.distance(fountain.centre()) - 3.4).abs() < 1e-4);
        }
        let side = corners[11].midpoint(corners[0]) - fountain.centre();
        assert!(side.normalize().distance(Vec2::Y) < 1e-4, "{side}");
        assert!((fountain.height() - 4.6).abs() < 1e-6);
        // A round plan is drawn with many short sides.
        let mut round = spec();
        round.plan = Plan::Round;
        let round = Fountain::new(round).expect("a round fountain");
        assert_eq!(round.outline().points().len(), usize::from(ROUND));
    }

    #[test]
    fn the_water_lies_below_the_rim_and_a_low_basin_is_not_dry() {
        let basin = Basin {
            radius: 2.0,
            wall: 0.3,
            rim: 1.0,
        };
        assert!((basin.water() - 0.75).abs() < 1e-6 && (basin.inner() - 1.7).abs() < 1e-6);
        let low = Basin { rim: 0.3, ..basin };
        assert!(low.water() > 0.15 && low.water() < 0.3);
    }

    #[test]
    fn spouts_come_out_of_the_middle_of_the_sides_of_the_inner_basin() {
        let fountain = Fountain::new(spec()).expect("a fountain");
        let spouts = fountain.spout_points();
        assert_eq!(spouts.len(), 6);
        // Twelve sides, six spouts: every second side, on its face.
        let apothem = 2.5 * sin_cos(TAU / 24.0).1;
        for (at, out) in &spouts {
            assert!((at.distance(fountain.centre()) - apothem).abs() < 1e-4);
            assert!((*at - fountain.centre()).normalize().distance(*out) < 1e-4);
        }
        assert!(spouts[0].1.distance(Vec2::Y) < 1e-5);
        // Five spouts do not share twelve sides evenly: they still lie on the wall.
        let mut odd = spec();
        odd.spouts = Some(Spouts {
            count: 5,
            height: 1.4,
        });
        let odd = Fountain::new(odd).expect("a fountain");
        let wall = Polygon::new(odd.ring(Plan::Sided(12), 2.5)).expect("a wall");
        for (at, _) in odd.spout_points() {
            assert!(wall.distance_to_edge(at) < 1e-3, "{at}");
        }
        // With one basin they come out of the lowest drum.
        let mut single = spec();
        single.basins.truncate(1);
        single.spouts = Some(Spouts {
            count: 3,
            height: 1.5,
        });
        let single = Fountain::new(single).expect("a fountain");
        let drum = Polygon::new(single.ring(Plan::Sided(9), 1.0)).expect("a drum");
        for (at, _) in single.spout_points() {
            assert!(drum.distance_to_edge(at) < 1e-3, "{at}");
        }
    }

    #[test]
    fn bollards_stand_evenly_around_the_first_before_a_corner() {
        let fountain = Fountain::new(spec()).expect("a fountain");
        let bollards = fountain.bollard_points();
        assert_eq!(bollards.len(), 6);
        let corner = fountain.outline().points()[0] - fountain.centre();
        let first = bollards[0] - fountain.centre();
        assert!(first.normalize().distance(corner.normalize()) < 1e-4);
        for (index, at) in bollards.iter().enumerate() {
            assert!((at.distance(fountain.centre()) - 4.3).abs() < 1e-4);
            assert!(!fountain.outline().contains(*at));
            let next = bollards[(index + 1) % 6];
            assert!((at.distance(next) - 4.3).abs() < 1e-3);
        }
    }

    #[test]
    fn the_face_of_a_plan_is_nearest_in_the_middle_of_a_side() {
        let apothem = 2.0 * sin_cos(TAU / 16.0).1;
        assert!((reach(Plan::Sided(8), 2.0, 0.0) - apothem).abs() < 1e-5);
        assert!((reach(Plan::Sided(8), 2.0, TAU / 16.0) - 2.0).abs() < 1e-4);
        assert!((reach(Plan::Sided(8), 2.0, TAU * 0.25) - apothem).abs() < 1e-4);
        assert!((reach(Plan::Round, 2.0, 1.0) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn measures_that_make_no_fountain_are_refused() {
        let refused = |change: &dyn Fn(&mut FountainSpec)| {
            let mut spec = spec();
            change(&mut spec);
            matches!(Fountain::new(spec), Err(ElementError::Monument { .. }))
        };
        assert!(refused(&|spec| spec.plan = Plan::Sided(2)));
        assert!(refused(&|spec| spec.plan = Plan::Sided(90)));
        assert!(refused(&|spec| spec.towards = Vec2::ZERO));
        assert!(refused(&|spec| spec.centre.x = f32::NAN));
        assert!(refused(&|spec| spec.basins.clear()));
        assert!(refused(&|spec| spec.basins[0].radius = 40.0));
        assert!(refused(&|spec| spec.basins[0].wall = 0.0));
        assert!(refused(&|spec| spec.basins[0].rim = 0.05));
        // The inner basin must fit in the outer one, and be higher.
        assert!(refused(&|spec| spec.basins[1].radius = 3.2));
        assert!(refused(&|spec| spec.basins[1].rim = 0.9));
        // Drums: inside the basin, each on the one below, each higher.
        assert!(refused(&|spec| spec.drums[0].radius = 2.4));
        assert!(refused(&|spec| spec.drums[1].radius = 1.2));
        assert!(refused(&|spec| spec.drums[0].top = 1.5));
        assert!(refused(&|spec| spec.drums[1].top = 2.9));
        assert!(refused(&|spec| spec.drums[0].plan = Plan::Sided(1)));
        assert!(refused(&|spec| spec.drums[0].top = f32::INFINITY));
        // The pine cone: on a drum, each part on the one below.
        assert!(refused(&|spec| spec.drums.clear()));
        let cone = |change: &dyn Fn(&mut f32, &mut f32, &mut f32, &mut f32, &mut f32)| {
            refused(&|spec| {
                if let Finial::PineCone {
                    cap,
                    neck,
                    neck_radius,
                    top,
                    radius,
                } = &mut spec.finial
                {
                    change(cap, neck, neck_radius, top, radius);
                }
            })
        };
        assert!(cone(&|cap, _, _, _, _| *cap = 3.0));
        assert!(cone(&|_, neck, _, _, _| *neck = 3.6));
        assert!(cone(&|_, _, _, top, _| *top = 4.0));
        assert!(cone(&|_, _, neck_radius, _, _| *neck_radius = 0.3));
        assert!(cone(&|_, _, _, _, radius| *radius = 0.6));
        // Spouts above the water of the outer basin, below the inner rim.
        assert!(refused(&|spec| spec.spouts = Some(Spouts {
            count: 6,
            height: 0.5
        })));
        assert!(refused(&|spec| spec.spouts = Some(Spouts {
            count: 6,
            height: 2.0
        })));
        assert!(refused(&|spec| spec.spouts = Some(Spouts {
            count: 0,
            height: 1.4
        })));
        // Bollards outside the basin.
        let ring = |ring: f32, count: u8| {
            refused(&|spec| {
                spec.bollards = Some(Bollards {
                    count,
                    ring,
                    height: 0.75,
                    radius: 0.12,
                });
            })
        };
        assert!(ring(3.0, 6) && ring(4.3, 2) && !ring(4.3, 6));
    }

    #[test]
    fn a_plain_basin_is_a_fountain_too() {
        let mut plain = spec();
        plain.basins.truncate(1);
        plain.drums.clear();
        plain.finial = Finial::Bare;
        plain.spouts = None;
        plain.bollards = None;
        let plain = Fountain::new(plain).expect("a basin");
        assert!(plain.spout_points().is_empty() && plain.bollard_points().is_empty());
        assert!((plain.height() - 1.0).abs() < 1e-6);
        // Spouts need something to come out of.
        let mut dry = spec();
        dry.basins.truncate(1);
        dry.drums.clear();
        dry.finial = Finial::Bare;
        assert!(Fountain::new(dry).is_err());
    }
}
