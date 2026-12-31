//! A castle somebody measured: Castel Sismondo at Rimini is one.
//!
//! A map draws it as one block. Here it is told work by work — towers,
//! curtains, the gate, the palace — each with the plan of its upright
//! walls, how far its scarp comes out, where the belt between the two runs,
//! how high it goes and what crowns it. A castle in ruins is told as it
//! stands: walls that end ragged, scarps broken off.
//!
//! Plans are on the ground of the town and heights are **above the sea**:
//! the belt runs level around works whose feet stand in a square, in a yard
//! or in a ditch metres below. A work is seen from outside: along a side
//! `x` grows to the right.

use glam::Vec2;

use crate::city::{Colour, ElementError, ElementId};
use crate::floor::Reach;
use crate::math::right_of;
use crate::shape::Polygon;

/// The most works, passages, roofs and breaks a castle is told with.
const MOST: usize = 64;
/// The steepest scarp one tells: metres out for each metre down.
const LEAN: f32 = 1.2;
/// The highest a work may stand, in metres above the sea.
const HIGHEST: f32 = 120.0;
/// Two sides that turn less than this meet as one goes on into the other:
/// the sine of the angle.
const STRAIGHT_ON: f32 = 0.2;
/// How far apart the outlines a scarp stops at are, and how high each is:
/// whoever comes against it meets it where it is drawn, whatever the ground.
const SLICE: (f32, f32) = (0.5, 1.0);
/// The corners of a roof lie on one plane, within this many metres.
const FLAT: f32 = 0.3;

/// From where to where.
pub type Span = (f32, f32);

/// What closes a work above its walls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Crown {
    /// The masonry ends there: a flat top, as the weather left it.
    Bare,
    /// Nothing one sees: a roof told apart lies on it, or another work.
    Covered,
    /// A terrace behind a parapet: its floor, and how thick the parapet is.
    Terrace {
        /// How high its floor is.
        floor: f32,
        /// How thick the parapet is.
        thick: f32,
    },
    /// A loggia under a low roof on corner piers, where the battlements were.
    Loggia(Loggia),
    /// A gallery on corbels and arches, with two merlons under sloping caps.
    Corbelled(Corbelled),
}

/// The loggia on top of a tower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loggia {
    /// How far its parapet stands back from the wall below.
    pub back: f32,
    /// Where it starts: between the wall and there the top slopes.
    pub foot: f32,
    /// The top of the parapet between the piers.
    pub sill: f32,
    /// How wide the piers are.
    pub pier: f32,
    /// Where the piers end, under the timber.
    pub beam: f32,
    /// The edge of the roof.
    pub eaves: f32,
    /// Its ridge.
    pub ridge: f32,
    /// How far the roof goes past the wall below.
    pub over: f32,
}

/// The corbelled top of a gate tower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corbelled {
    /// Where the corbels leave the wall.
    pub foot: f32,
    /// Where they are all the way out, and the arches spring.
    pub springing: f32,
    /// How far out they carry.
    pub out: f32,
    /// From the middle of an arch to the middle of the next, and how wide
    /// each is.
    pub arches: Span,
    /// The tip of the sloping caps over the merlons.
    pub tip: f32,
    /// How far in from the edge the slope reaches the tip.
    pub slope: f32,
    /// The gap between the two merlons along the first side of the work.
    pub gap: Span,
}

/// What the walls of a work are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Skin {
    /// Brick, of this colour above the belt and of this one on the scarp.
    Brick(Colour, Colour),
    /// Panes between brick piers: from one pier to the next, how wide each.
    Glazed(Colour, Span),
    /// Plaster of this colour.
    Plaster(Colour),
}

/// How an opening ends above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    /// Under a lintel.
    Flat,
    /// In a half circle, or in less of one.
    Round,
    /// In two arcs that meet in a point.
    Pointed,
}

/// What closes an opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closure {
    /// Nothing: one looks into the dark.
    Dark,
    /// An iron grate before the dark.
    Grate,
    /// A pane.
    Glass,
    /// A wooden door, shut.
    Door,
    /// Bricks laid with gaps, as a door is walled up and still breathes.
    Lattice,
}

impl Closure {
    /// How far behind the wall it is, in metres.
    pub fn depth(self) -> f32 {
        match self {
            Self::Lattice => 0.14,
            Self::Dark | Self::Grate | Self::Glass | Self::Door => 0.38,
        }
    }
}

/// Something in or on a side of a work: across from its left end, and up in
/// metres above the sea.
#[derive(Debug, Clone, PartialEq)]
pub enum Feature {
    /// An opening one does not go through.
    Opening {
        /// From where to where across.
        x: Span,
        /// From where to where up.
        y: Span,
        /// How it ends.
        head: Head,
        /// What closes it.
        closure: Closure,
    },
    /// A slab of pale stone in a frame; what is carved on it is only hinted.
    Slab {
        /// From where to where across.
        x: Span,
        /// From where to where up.
        y: Span,
        /// Whether something is carved on it.
        carved: bool,
    },
    /// An arch that was walled up: its ring is seen in the wall.
    Walled {
        /// The middle of it.
        middle: f32,
        /// Where it springs.
        springing: f32,
        /// Half as wide as it is, inside the ring.
        half: f32,
        /// How wide the ring is.
        ring: f32,
    },
    /// The holes the scaffolding left, all at one height.
    Putlogs {
        /// The middle of the holes, up.
        y: f32,
        /// The side of each.
        side: f32,
        /// The middle of each, across.
        at: Vec<f32>,
    },
    /// Corbels left without what they carried.
    Stumps {
        /// From where to where across.
        x: Span,
        /// From where to where up.
        y: Span,
        /// From one to the next, and how wide each is.
        pitch: Span,
        /// How far out they are at the top.
        out: f32,
    },
    /// Plaster left on the bricks.
    Patch {
        /// From where to where across.
        x: Span,
        /// From where to where up.
        y: Span,
    },
    /// A row of glazed tiles, blue and white.
    Tiles {
        /// From where to where across.
        x: Span,
        /// The middle of the row, up.
        y: f32,
    },
    /// What grows out of the joints: tufts, scattered over a part of it.
    Weeds {
        /// From where to where across.
        x: Span,
        /// From where to where up.
        y: Span,
        /// How many tufts, a hundred at most.
        count: u8,
        /// How large the largest is.
        size: f32,
    },
}

impl Feature {
    /// The box it takes on its side: across, and up.
    pub fn extent(&self) -> (Span, Span) {
        match self {
            Self::Opening { x, y, .. }
            | Self::Slab { x, y, .. }
            | Self::Stumps { x, y, .. }
            | Self::Weeds { x, y, .. }
            | Self::Patch { x, y } => (*x, *y),
            Self::Walled {
                middle,
                springing,
                half,
                ring,
            } => {
                let wide = half + ring;
                (
                    (middle - wide, middle + wide),
                    (*springing, springing + wide),
                )
            }
            Self::Putlogs { y, side, at } => {
                let half = side * 0.5;
                let (first, last) = at.iter().fold((f32::MAX, f32::MIN), |(low, high), x| {
                    (low.min(*x), high.max(*x))
                });
                ((first - half, last + half), (y - half, y + half))
            }
            Self::Tiles { x, y } => (*x, (y - 0.1, y + 0.1)),
        }
    }
}

/// What was measured of a work, before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkSpec {
    /// What it is called, for whoever reads what is wrong with it.
    pub name: String,
    /// The corners of its upright walls, counter-clockwise: side number one
    /// goes from the first to the second.
    pub plan: Vec<Vec2>,
    /// How far out the scarp of each side comes for each metre down; one
    /// for each side.
    pub lean: Vec<f32>,
    /// How much of the scarp of each side is broken off at its right end,
    /// in metres at its foot; one for each side.
    pub broken: Vec<f32>,
    /// Where the scarp begins, if there is one.
    pub belt: Option<f32>,
    /// Where it stands: under the ground around it, or in the air.
    pub foot: f32,
    /// How high its walls are, corner by corner.
    pub tops: Vec<f32>,
    /// What is on top.
    pub crown: Crown,
    /// What its walls are.
    pub skin: Skin,
    /// What is in each side: the number of the side, and the thing.
    pub features: Vec<(usize, Feature)>,
}

/// A piece of a castle: a tower, a curtain, a palace.
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    spec: WorkSpec,
}

/// A side of a work, seen from outside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Side {
    /// Its left end, on the plan.
    pub from: Vec2,
    /// Unit direction to its right end.
    pub along: Vec2,
    /// Unit direction out of the wall.
    pub out: Vec2,
    /// How long it is.
    pub length: f32,
    /// How far out its scarp comes for each metre down.
    pub lean: f32,
    /// Where the scarp begins; under everything, where there is none.
    pub belt: f32,
    /// The top at its left and at its right end.
    pub tops: Span,
    /// How far beyond its two ends it reaches at the foot (less than
    /// nothing: it stops before them), to meet the sides next to it.
    pub flare: Span,
}

impl Side {
    /// How far out of the upright wall its face is at a height.
    pub fn out_at(&self, height: f32) -> f32 {
        (self.belt - height).max(0.0) * self.lean
    }

    /// The point of the plan `x` along it, on its face at that height.
    pub fn at(&self, x: f32, height: f32) -> Vec2 {
        self.from + self.along * x + self.out * self.out_at(height)
    }

    /// How far out of the upright wall what closes an opening is: upright,
    /// and as far behind the face where the face is furthest in.
    pub fn back(&self, up: Span, closure: Closure) -> f32 {
        self.out_at(up.1) - closure.depth()
    }

    /// The top of the wall `x` along it.
    pub fn top_at(&self, x: f32) -> f32 {
        let share = (x / self.length).clamp(0.0, 1.0);
        self.tops.0 + (self.tops.1 - self.tops.0) * share
    }
}

fn within(value: f32, (low, high): Span) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

fn grows(span: Span) -> bool {
    span.0.is_finite() && span.1.is_finite() && span.1 > span.0 + 0.02
}

impl Work {
    /// Checks what was measured.
    pub fn new(spec: WorkSpec) -> Result<Self, &'static str> {
        let count = spec.plan.len();
        let turning: f32 = (0..count)
            .map(|at| spec.plan[at].perp_dot(spec.plan[(at + 1) % count]))
            .sum();
        // The sides are numbered: a plan drawn the other way would put
        // every window in another wall.
        if turning <= 0.0 || Polygon::new(spec.plan.iter().copied()).is_err() {
            return Err("the plan of a work goes counter-clockwise around it");
        }
        let one_each = [&spec.lean, &spec.broken, &spec.tops]
            .iter()
            .all(|list| list.len() == count);
        if !one_each {
            return Err("a work has a lean and a break for each side, a top for each corner");
        }
        let work = Self { spec };
        work.stands()?;
        work.crowned()?;
        work.holds_its_features()?;
        Ok(work)
    }

    fn stands(&self) -> Result<(), &'static str> {
        let spec = &self.spec;
        let lowest = spec.tops.iter().copied().fold(f32::MAX, f32::min);
        let heights = within(spec.foot, (-20.0, HIGHEST))
            && spec
                .tops
                .iter()
                .all(|top| within(*top, (spec.foot + 0.2, HIGHEST)));
        if !heights {
            return Err("a work is higher than its foot");
        }
        let leans = spec.lean.iter().all(|lean| within(*lean, (0.0, LEAN)));
        let sloping = spec.lean.iter().any(|lean| *lean > 0.0);
        let belted = spec
            .belt
            .is_none_or(|belt| within(belt, (spec.foot + 0.2, lowest)));
        if !leans || !belted || (sloping && spec.belt.is_none()) {
            return Err("a scarp begins at a belt, between the foot of a work and its top");
        }
        let breaks = self.sides().zip(&spec.broken).all(|(side, broken)| {
            within(*broken, (0.0, side.length)) && (*broken == 0.0 || side.lean > 0.0)
        });
        breaks
            .then_some(())
            .ok_or("only a scarp breaks off, and no more than all of it")
    }

    fn crowned(&self) -> Result<(), &'static str> {
        let top = self.spec.tops.iter().copied().fold(f32::MIN, f32::max);
        match self.spec.crown {
            Crown::Bare | Crown::Covered => Ok(()),
            Crown::Terrace { floor, thick } => (within(floor, (self.spec.foot, top + 0.01))
                && within(thick, (0.05, 3.0)))
            .then_some(())
            .ok_or("the floor of a terrace is behind its parapet"),
            Crown::Loggia(loggia) => {
                let climb = [
                    top - 1e-3,
                    loggia.foot,
                    loggia.sill,
                    loggia.beam,
                    loggia.eaves + 0.3,
                    loggia.ridge + 0.3,
                ];
                let climbs = climb.windows(2).all(|pair| pair[1] >= pair[0]);
                let short = self
                    .sides()
                    .map(|side| side.length)
                    .fold(f32::MAX, f32::min);
                let fits = within(loggia.back, (0.0, short * 0.3))
                    && within(loggia.pier, (0.2, (short - loggia.back * 2.0) * 0.45))
                    && within(loggia.over, (0.0, 3.0))
                    && loggia.ridge > loggia.eaves
                    && loggia.ridge < HIGHEST;
                (climbs && fits && self.spec.plan.len() == 4)
                    .then_some(())
                    .ok_or("a loggia stands on a tower of four sides, each part over the last")
            }
            Crown::Corbelled(made) => {
                let first = self.side(0).length;
                let climbs = made.foot >= self.spec.foot
                    && made.springing > made.foot
                    && top > made.springing + made.arches.1 * 0.5
                    && made.tip > top;
                let fits = within(made.out, (0.05, 2.0))
                    && made.arches.1 > 0.1
                    && made.arches.0 > made.arches.1 + 0.05
                    && within(made.slope, (0.0, first * 0.45))
                    && grows(made.gap)
                    && within(made.gap.0, (0.0, first))
                    && within(made.gap.1, (0.0, first));
                (climbs && fits && self.spec.plan.len() == 4)
                    .then_some(())
                    .ok_or("the corbels of a gate carry its arches, its arches the merlons")
            }
        }
    }

    fn holds_its_features(&self) -> Result<(), &'static str> {
        let mut open: Vec<(usize, Span, Span)> = Vec::new();
        for (number, feature) in &self.spec.features {
            if *number >= self.spec.plan.len() {
                return Err("a work has no side with that number");
            }
            let side = self.side(*number);
            let (x, y) = feature.extent();
            let fits = grows(x)
                && grows(y)
                && x.0 >= -side.flare_at(y.0) - 0.01
                && x.1 <= side.length + side.flare_at(y.0) + 0.01
                && y.0 >= self.spec.foot - 0.01
                && y.1 <= side.top_at(x.0).max(side.top_at(x.1)) + 0.01;
            if !fits {
                return Err("something is outside the side it is in");
            }
            if let Feature::Weeds { count, size, .. } = feature
                && !((1..=100).contains(count) && (0.1..=2.5).contains(size))
            {
                return Err("weeds nobody ever saw on a wall");
            }
            if matches!(feature, Feature::Opening { .. }) {
                let apart = open.iter().all(|(other, across, up)| {
                    other != number
                        || across.1 <= x.0
                        || x.1 <= across.0
                        || up.1 <= y.0
                        || y.1 <= up.0
                });
                if !apart {
                    return Err("two openings are in the same place");
                }
                open.push((*number, x, y));
            }
        }
        Ok(())
    }

    /// What was measured.
    pub fn measures(&self) -> &WorkSpec {
        &self.spec
    }

    /// A side, by its number.
    fn side(&self, number: usize) -> Side {
        let spec = &self.spec;
        let count = spec.plan.len();
        let number = number % count;
        let next = (number + 1) % count;
        let (from, to) = (spec.plan[number], spec.plan[next]);
        let along = (to - from).normalize_or(Vec2::X);
        let belt = spec.belt.unwrap_or(spec.foot);
        let deep = belt - spec.foot;
        let out = right_of(along);
        let lean = spec.lean[number];
        // Where it meets the sides next to it, all the way down.
        let (_, start) = self.corner(number, deep);
        let (end, _) = self.corner(next, deep);
        let length = from.distance(to);
        Side {
            from,
            along,
            out,
            length,
            lean,
            belt,
            tops: (spec.tops[number], spec.tops[next]),
            flare: (
                -(start - from).dot(along),
                (end - to).dot(along) - spec.broken[number],
            ),
        }
    }

    /// Its sides, in order.
    pub fn sides(&self) -> impl Iterator<Item = Side> + '_ {
        (0..self.spec.plan.len()).map(|number| self.side(number))
    }

    /// Where the two scarps at a corner are, so many metres under the belt:
    /// the right end of the side before it and the left end of the side
    /// after it. One point, where the two meet at an edge.
    fn corner(&self, number: usize, deep: f32) -> (Vec2, Vec2) {
        let spec = &self.spec;
        let count = spec.plan.len();
        let (before, after) = ((number + count - 1) % count, number % count);
        let at = spec.plan[after];
        let way = |side: usize| {
            let (a, b) = (spec.plan[side], spec.plan[(side + 1) % count]);
            right_of((b - a).normalize_or(Vec2::X))
        };
        let (first, second) = (way(before), way(after));
        let (one, two) = (spec.lean[before] * deep, spec.lean[after] * deep);
        let turn = first.perp_dot(second);
        if turn.abs() < STRAIGHT_ON {
            return (at + first * one, at + second * two);
        }
        // The point that is `one` out of the first and `two` out of the second.
        let meet = |one: f32, two: f32| {
            let x = one * second.y - two * first.y;
            let y = two * first.x - one * second.x;
            at + Vec2::new(x, y) / turn
        };
        // A scarp broken off before the corner leaves the next side alone.
        if spec.broken[before] > 0.0 {
            return (at + first * one, meet(0.0, two));
        }
        (meet(one, two), meet(one, two))
    }

    /// The outline of its upright walls so many metres further out (less
    /// than nothing: further in), corner for corner.
    pub fn grown(&self, by: f32) -> Vec<Vec2> {
        let mut around = self.clone();
        around.spec.lean = vec![1.0; self.spec.plan.len()];
        around.spec.broken = vec![0.0; self.spec.plan.len()];
        (0..self.spec.plan.len())
            .map(|number| around.corner(number, by).0)
            .collect()
    }

    /// Its outline at a height: the upright walls, or the scarp under the
    /// belt with what is broken off it.
    pub fn outline_at(&self, height: f32) -> Vec<Vec2> {
        let spec = &self.spec;
        let count = spec.plan.len();
        let deep = spec.belt.map_or(0.0, |belt| (belt - height).max(0.0));
        let whole = spec.belt.map_or(1.0, |belt| (belt - spec.foot).max(0.1));
        let mut ring: Vec<Vec2> = Vec::with_capacity(count + 2);
        let mut push = |point: Vec2| {
            if ring.last().is_none_or(|last| last.distance(point) > 5e-3) {
                ring.push(point);
            }
        };
        for number in 0..count {
            let (_, start) = self.corner(number, deep);
            push(start);
            for point in self.niches(number, height) {
                push(point);
            }
            let next = (number + 1) % count;
            let (end, _) = self.corner(next, deep);
            let broken = spec.broken[number] * deep / whole;
            if broken > 0.0 {
                let side = self.side(number);
                let stop = side.length - broken;
                push(side.at(stop, height));
                push(side.from + side.along * stop);
                push(spec.plan[next]);
            } else {
                push(end);
            }
        }
        // It comes back to where it started.
        if let [first, .., last] = ring[..]
            && first.distance(last) < 5e-3
        {
            ring.pop();
        }
        ring
    }
}

impl Work {
    /// The doors in a scarp, at a height one walks at: a scarp leans, a door
    /// does not, and one stands in the niche between the two.
    fn niches(&self, number: usize, height: f32) -> Vec<Vec2> {
        let side = self.side(number);
        let mut doors: Vec<(Span, f32)> = self
            .spec
            .features
            .iter()
            .filter_map(|(at, feature)| match feature {
                Feature::Opening { x, y, closure, .. }
                    if *at == number && height < y.1.min(side.belt) && height > y.0 - 1.2 =>
                {
                    Some((*x, side.back(*y, *closure)))
                }
                _ => None,
            })
            .collect();
        doors.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
        let deep = |x: f32, back: f32| side.from + side.along * x + side.out * back;
        doors
            .into_iter()
            .flat_map(|(x, back)| {
                [
                    side.at(x.0, height),
                    deep(x.0, back),
                    deep(x.1, back),
                    side.at(x.1, height),
                ]
            })
            .collect()
    }

    /// Where its scarps broke off, bricks stick out all along the edge.
    fn broken_edges(&self) -> Vec<Tear> {
        let foot = self.spec.foot;
        self.sides()
            .zip(&self.spec.broken)
            .filter(|(_, broken)| **broken > 0.0)
            .map(|(side, broken)| Tear {
                from: (side.at(side.length - broken, foot), foot),
                to: (side.at(side.length, side.belt - 0.2), side.belt - 0.2),
                towards: side.along,
                size: (0.45, 0.28),
            })
            .collect()
    }
}

impl Side {
    /// How far beyond its ends it may reach at a height, at most.
    fn flare_at(&self, height: f32) -> f32 {
        self.out_at(height) * 1.5
    }
}

/// A way through the works, on the ground, under an arch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Passage {
    /// The middle of the way before it goes in.
    pub from: Vec2,
    /// The same after it came out.
    pub to: Vec2,
    /// How wide it is.
    pub width: f32,
    /// Where its arch springs, and its crown, above the sea.
    pub arch: Span,
    /// How the arch goes.
    pub head: Head,
    /// Whether pale stones frame it where one goes in.
    pub framed: bool,
}

impl Passage {
    fn holds(&self) -> bool {
        let long = self.from.distance(self.to);
        self.from.is_finite()
            && self.to.is_finite()
            && within(long, (0.3, 60.0))
            && within(self.width, (0.7, 12.0))
            && within(self.arch.0, (-20.0, HIGHEST))
            && within(self.arch.1, (self.arch.0, HIGHEST))
    }

    /// Unit direction of who goes through.
    pub fn along(&self) -> Vec2 {
        (self.to - self.from).normalize_or(Vec2::X)
    }

    /// Where its two edges cross a side of a work, across from the left end
    /// of the side; nothing where it does not go through that side.
    pub fn through(&self, side: &Side) -> Option<Span> {
        let along = self.along();
        let slant = along.perp_dot(side.along);
        // Along the wall, or nearly: it does not go through it.
        if slant.abs() < 0.3 {
            return None;
        }
        // How far along the side a line of the way crosses it.
        let across = |edge: f32| {
            let start = self.from + right_of(along) * edge;
            along.perp_dot(start - side.from) / slant
        };
        let half = self.width * 0.5;
        let (one, two) = (across(-half), across(half));
        let (low, high) = (one.min(two), one.max(two));
        let middle = side.from + side.along * f32::midpoint(low, high);
        let far = (middle - self.from).dot(along);
        let reaches = far > -0.05 && far < self.from.distance(self.to) + 0.05;
        (reaches && low > 0.05 && high < side.length - 0.05).then_some((low, high))
    }

    /// What is left of a plan on one side of the way: on its right for
    /// `1.0`, on its left for `-1.0`.
    fn beside(&self, plan: &[Vec2], hand: f32) -> Vec<Vec2> {
        let normal = right_of(self.along()) * hand;
        let off = |point: Vec2| (point - self.from).dot(normal) - self.width * 0.5;
        let mut kept = Vec::with_capacity(plan.len() + 2);
        for (index, &here) in plan.iter().enumerate() {
            let next = plan[(index + 1) % plan.len()];
            let (a, b) = (off(here), off(next));
            if a >= 0.0 {
                kept.push(here);
            }
            if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
                kept.push(here.lerp(next, a / (a - b)));
            }
        }
        kept
    }
}

/// What a roof is laid with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    /// Tiles.
    Tiles,
    /// Sheets of metal.
    Sheet,
}

/// A slope of a roof: its corners, each with its height.
#[derive(Debug, Clone, PartialEq)]
pub struct Slope {
    corners: Vec<(Vec2, f32)>,
    cover: Cover,
}

impl Slope {
    /// Checks that the corners lie on one plane that is not a wall.
    pub fn new(corners: Vec<(Vec2, f32)>, cover: Cover) -> Result<Self, &'static str> {
        let wrong = Err("a slope of a roof is a flat piece with three corners or more");
        let finite = corners
            .iter()
            .all(|(at, height)| at.is_finite() && within(*height, (-20.0, HIGHEST)));
        if corners.len() < 3
            || !finite
            || Polygon::new(corners.iter().map(|corner| corner.0)).is_err()
        {
            return wrong;
        }
        let slope = Self { corners, cover };
        let flat = slope.plane().is_some_and(|(rise, level)| {
            slope
                .corners
                .iter()
                .all(|(at, height)| (at.dot(rise) + level - height).abs() < FLAT)
        });
        if flat { Ok(slope) } else { wrong }
    }

    /// The plane through its corners, as near to all of them as it goes: how
    /// it rises to the east and to the north, and its height at the origin.
    fn plane(&self) -> Option<(Vec2, f32)> {
        let count = self.corners.len() as f32;
        let middle = self.corners.iter().map(|corner| corner.0).sum::<Vec2>() / count;
        let mean = self.corners.iter().map(|corner| corner.1).sum::<f32>() / count;
        let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (at, height) in &self.corners {
            let (from, up) = (*at - middle, height - mean);
            xx += from.x * from.x;
            xy += from.x * from.y;
            yy += from.y * from.y;
            xz += from.x * up;
            yz += from.y * up;
        }
        let whole = xx * yy - xy * xy;
        if whole.abs() < 1e-4 {
            return None;
        }
        let rise = Vec2::new(yy * xz - xy * yz, xx * yz - xy * xz) / whole;
        (rise.length() < 3.0).then(|| (rise, mean - middle.dot(rise)))
    }

    /// Its corners.
    pub fn corners(&self) -> &[(Vec2, f32)] {
        &self.corners
    }

    /// What it is laid with.
    pub fn cover(&self) -> Cover {
        self.cover
    }
}

/// Where a wall was torn off another: the bricks that tied the two stick
/// out, course by course, along a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tear {
    /// Its lower end, and how high it is.
    pub from: (Vec2, f32),
    /// Its upper end.
    pub to: (Vec2, f32),
    /// The way the bricks stick out.
    pub towards: Vec2,
    /// How wide it is across, and how far out the longest bricks reach.
    pub size: Span,
}

impl Tear {
    /// Its line at a height, clamped to its two ends.
    pub fn at(&self, height: f32) -> Vec2 {
        let share = (height - self.from.1) / (self.to.1 - self.from.1);
        self.from.0.lerp(self.to.0, share.clamp(0.0, 1.0))
    }

    /// What of it one comes against between two heights.
    fn block(&self, low: f32, high: f32) -> Vec<Vec2> {
        let across = right_of(self.towards);
        let (a, b) = (self.at(low), self.at(high));
        let (from, to) = (a.dot(self.towards), b.dot(self.towards));
        let (one, two) = (a.dot(across), b.dot(across));
        let half = self.size.0 * 0.5;
        let out = (from.min(to) - 0.1, from.max(to) + self.size.1);
        let wide = (one.min(two) - half, one.max(two) + half);
        [
            (out.0, wide.0),
            (out.0, wide.1),
            (out.1, wide.1),
            (out.1, wide.0),
        ]
        .map(|(ahead, aside)| self.towards * ahead + across * aside)
        .to_vec()
    }

    fn holds(&self) -> bool {
        self.from.0.is_finite()
            && self.to.0.is_finite()
            && within(self.from.1, (-20.0, HIGHEST))
            && within(self.to.1, (self.from.1 + 0.2, HIGHEST))
            && (0.99..=1.01).contains(&self.towards.length())
            && within(self.size.0, (0.05, 5.0))
            && within(self.size.1, (0.02, 2.0))
    }
}

/// What was measured of a castle, before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct CastleSpec {
    /// Its id in the map.
    pub id: ElementId,
    /// What it is called.
    pub name: Option<String>,
    /// How high the ground at its gate is, above the sea.
    pub ground: f32,
    /// Its works.
    pub works: Vec<WorkSpec>,
    /// The ways through them.
    pub passages: Vec<Passage>,
    /// The roofs told slope by slope.
    pub roofs: Vec<Slope>,
    /// Where something was torn off.
    pub tears: Vec<Tear>,
}

/// A castle whose measures hold together.
#[derive(Debug, Clone, PartialEq)]
pub struct Castle {
    id: ElementId,
    name: Option<String>,
    ground: f32,
    works: Vec<Work>,
    passages: Vec<Passage>,
    roofs: Vec<Slope>,
    tears: Vec<Tear>,
    centre: Vec2,
}

impl Castle {
    /// Checks what was measured, work by work.
    pub fn new(spec: CastleSpec) -> Result<Self, ElementError> {
        let id = spec.id;
        let problem = |problem| ElementError::Monument { id, problem };
        let many = [
            spec.works.len(),
            spec.passages.len(),
            spec.roofs.len(),
            spec.tears.len(),
        ];
        if spec.works.is_empty() || many.iter().any(|count| *count > MOST) {
            return Err(problem("a castle has from one to 64 works"));
        }
        if !within(spec.ground, (-20.0, HIGHEST)) {
            return Err(problem("the ground of a castle is somewhere above the sea"));
        }
        let works = spec
            .works
            .into_iter()
            .map(|work| Work::new(work).map_err(problem))
            .collect::<Result<Vec<_>, _>>()?;
        let goes = |passage: &Passage| {
            passage.holds()
                && works.iter().any(|work| {
                    work.sides()
                        .filter(|side| passage.through(side).is_some())
                        .count()
                        >= 2
                })
        };
        if !spec.passages.iter().all(goes) {
            return Err(problem(
                "a passage goes in on one side of a work and out on another",
            ));
        }
        if !spec.tears.iter().all(Tear::holds) {
            return Err(problem(
                "what was torn off a wall leaves a line that climbs",
            ));
        }
        let corners: Vec<Vec2> = works
            .iter()
            .flat_map(|work| work.spec.plan.iter().copied())
            .collect();
        let centre = corners.iter().sum::<Vec2>() / corners.len() as f32;
        let mut tears = spec.tears;
        tears.extend(works.iter().flat_map(Work::broken_edges));
        Ok(Self {
            id,
            name: spec.name,
            ground: spec.ground,
            works,
            passages: spec.passages,
            roofs: spec.roofs,
            tears,
            centre,
        })
    }

    /// Its id in the map.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// What it is called.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// How high the ground at its gate is, above the sea. Whoever has no
    /// survey of the ground puts the castle that much lower.
    pub fn ground(&self) -> f32 {
        self.ground
    }

    /// The middle of it all.
    pub fn centre(&self) -> Vec2 {
        self.centre
    }

    /// Its works.
    pub fn works(&self) -> &[Work] {
        &self.works
    }

    /// The ways through them.
    pub fn passages(&self) -> &[Passage] {
        &self.passages
    }

    /// The roofs told slope by slope.
    pub fn roofs(&self) -> &[Slope] {
        &self.roofs
    }

    /// Where something was torn off, the broken ends of its scarps with it.
    pub fn tears(&self) -> &[Tear] {
        &self.tears
    }

    /// The passage that goes through a side of a work, if one does, and
    /// where across.
    pub fn passage_in(&self, work: &Work, side: &Side) -> Option<(&Passage, Span)> {
        self.passages.iter().find_map(|passage| {
            let across = passage.through(side)?;
            // It goes through that work, and does not only touch it.
            let sides = work.sides();
            let crossed = sides.filter(|side| passage.through(side).is_some());
            (crossed.count() >= 2).then_some((passage, across))
        })
    }

    /// What of it one cannot walk through: outlines, and from where to where
    /// above the sea each stands.
    pub fn standing(&self) -> Vec<(Vec<Vec2>, Option<Reach>)> {
        let mut standing = Vec::new();
        for work in &self.works {
            let spec = &work.spec;
            let top = spec.tops.iter().copied().fold(f32::MIN, f32::max);
            // On the ground, or in the air over it.
            let hangs = spec.foot > self.ground + 0.6;
            let reach = |high: f32| {
                if hangs {
                    Reach::between(spec.foot, high)
                } else {
                    Some(Reach::from_the_ground(high))
                }
            };
            let sides = || work.sides();
            let way = sides().find_map(|side| self.passage_in(work, &side));
            if let Some((passage, _)) = way {
                for hand in [1.0, -1.0] {
                    standing.push((passage.beside(&spec.plan, hand), reach(passage.arch.1)));
                }
                standing.push((spec.plan.clone(), Reach::between(passage.arch.1, top)));
                continue;
            }
            standing.push((spec.plan.clone(), reach(top)));
            let Some(belt) = spec.belt else { continue };
            let mut low = spec.foot;
            while low < belt {
                let high = (low + SLICE.1).min(belt);
                standing.push((work.outline_at(low), reach(high)));
                low += SLICE.0;
            }
        }
        // Bricks that stick out, as far up as a head or a jump reaches.
        for tear in &self.tears {
            let mut low = tear.from.1;
            while low < tear.to.1 && low < self.ground + 4.0 {
                let high = (low + SLICE.0).min(tear.to.1);
                let reach = if low > tear.from.1 {
                    Reach::between(low, high)
                } else {
                    Some(Reach::from_the_ground(high))
                };
                standing.push((tear.block(low, high), reach));
                low += SLICE.0;
            }
        }
        standing
    }
}

/// The castle the tests of the workspace use: not a real one. A tower with
/// a scarp and a loggia, a wall that ends broken, a gate one walks through,
/// a hall on a terrace.
#[doc(hidden)]
pub fn example() -> CastleSpec {
    let brick = Skin::Brick(Colour([190, 150, 120]), Colour([130, 95, 75]));
    let square = |x: f32, y: f32, wide: f32, deep: f32| {
        vec![
            Vec2::new(x, y),
            Vec2::new(x + wide, y),
            Vec2::new(x + wide, y + deep),
            Vec2::new(x, y + deep),
        ]
    };
    let work = |name: &str, plan: Vec<Vec2>, top: f32| WorkSpec {
        name: name.to_owned(),
        lean: vec![0.0; plan.len()],
        broken: vec![0.0; plan.len()],
        belt: None,
        foot: -1.0,
        tops: vec![top; plan.len()],
        crown: Crown::Bare,
        skin: brick,
        features: Vec::new(),
        plan,
    };
    let mut tower = work("torre", square(0.0, 0.0, 9.0, 8.0), 12.0);
    tower.lean = vec![0.3, 0.3, 0.0, 0.3];
    tower.belt = Some(6.5);
    tower.crown = Crown::Loggia(Loggia {
        back: 0.2,
        foot: 12.0,
        sill: 12.4,
        pier: 1.0,
        beam: 13.4,
        eaves: 13.8,
        ridge: 15.6,
        over: 0.6,
    });
    tower.features = vec![
        (
            0,
            Feature::Opening {
                x: (4.0, 4.8),
                y: (9.0, 10.4),
                head: Head::Round,
                closure: Closure::Grate,
            },
        ),
        (
            0,
            Feature::Putlogs {
                y: 8.0,
                side: 0.15,
                at: vec![1.0, 2.5, 6.0],
            },
        ),
    ];
    let mut gate = work("porta", square(9.5, 1.0, 6.0, 3.0), 11.5);
    gate.crown = Crown::Corbelled(Corbelled {
        foot: 9.0,
        springing: 10.6,
        out: 0.4,
        arches: (0.95, 0.5),
        tip: 12.4,
        slope: 1.2,
        gap: (2.7, 3.3),
    });
    let mut wall = work("cortina", square(16.0, 2.0, 8.0, 2.0), 8.0);
    wall.lean = vec![0.2, 0.0, 0.0, 0.0];
    wall.broken = vec![1.5, 0.0, 0.0, 0.0];
    wall.belt = Some(6.5);
    wall.tops = vec![8.0, 7.0, 7.0, 8.0];
    let mut hall = work("sala", square(9.5, 6.0, 12.0, 8.0), 9.0);
    hall.crown = Crown::Covered;
    CastleSpec {
        id: ElementId(77),
        name: Some("Rocca di prova".to_owned()),
        ground: 0.0,
        works: vec![tower, gate, wall, hall],
        passages: vec![Passage {
            from: Vec2::new(12.5, 0.5),
            to: Vec2::new(12.5, 4.5),
            width: 2.1,
            arch: (1.8, 3.1),
            head: Head::Pointed,
            framed: true,
        }],
        roofs: example_roof(),
        tears: vec![Tear {
            from: (Vec2::new(23.0, 2.0), 0.0),
            to: (Vec2::new(24.0, 2.0), 6.0),
            towards: Vec2::X,
            size: (0.5, 0.3),
        }],
    }
}

/// The two slopes over its hall.
fn example_roof() -> Vec<Slope> {
    [(6.0, 10.0), (14.0, 10.0)]
        .into_iter()
        .filter_map(|(eaves, ridge)| {
            let corners = vec![
                (Vec2::new(9.0, eaves), 9.0),
                (Vec2::new(22.0, eaves), 9.0),
                (Vec2::new(22.0, ridge), 11.0),
                (Vec2::new(9.0, ridge), 11.0),
            ];
            Slope::new(corners, Cover::Tiles).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(change: &dyn Fn(&mut CastleSpec)) -> bool {
        let mut spec = example();
        change(&mut spec);
        matches!(Castle::new(spec), Err(ElementError::Monument { .. }))
    }

    #[test]
    fn a_scarp_comes_out_under_the_belt_and_two_of_them_meet_at_an_edge() {
        let castle = Castle::new(example()).expect("a castle");
        let tower = &castle.works()[0];
        let sides: Vec<Side> = tower.sides().collect();
        assert!((sides[0].out - -Vec2::Y).length() < 1e-6);
        assert_eq!((sides[0].out_at(6.5), sides[0].out_at(9.0)), (0.0, 0.0));
        assert!((sides[0].out_at(1.5) - 1.5).abs() < 1e-5);
        assert!((sides[0].at(2.0, 1.5) - Vec2::new(2.0, -1.5)).length() < 1e-5);
        // At the corner between two scarps the outline has one corner, out
        // of both; where the next wall is upright it stays on its line.
        let low = tower.outline_at(1.5);
        assert_eq!(low.len(), 4);
        assert!((low[1] - Vec2::new(10.5, -1.5)).length() < 1e-4, "{low:?}");
        assert!((low[2] - Vec2::new(10.5, 8.0)).length() < 1e-4, "{low:?}");
        assert_eq!(tower.outline_at(9.0), tower.measures().plan);
        let out = tower.grown(0.5);
        assert!((out[2] - Vec2::new(9.5, 8.5)).length() < 1e-5 && out.len() == 4);
        assert!((tower.grown(-1.0)[0] - Vec2::ONE).length() < 1e-5);
        assert!((sides[0].flare.0 - 2.25).abs() < 1e-4);
        assert!((sides[2].flare.1 - 2.25).abs() < 1e-4);
    }

    #[test]
    fn a_broken_scarp_stops_before_the_corner_and_leaves_the_next_wall_bare() {
        let castle = Castle::new(example()).expect("a castle");
        let wall = &castle.works()[2];
        let foot = wall.outline_at(-1.0);
        assert!(
            foot.iter()
                .any(|p| (*p - Vec2::new(22.5, 0.5)).length() < 1e-3),
            "{foot:?}"
        );
        assert!(
            foot.iter()
                .any(|p| (*p - Vec2::new(22.5, 2.0)).length() < 1e-3),
            "{foot:?}"
        );
        assert!(
            foot.iter()
                .any(|p| (*p - Vec2::new(24.0, 2.0)).length() < 1e-3),
            "{foot:?}"
        );
        assert!(foot.iter().all(|p| p.x < 24.01));
    }

    #[test]
    fn one_walks_through_the_gate_and_comes_against_everything_else() {
        let castle = Castle::new(example()).expect("a castle");
        let gate = &castle.works()[1];
        let front = gate.sides().next().expect("a front");
        let (passage, across) = castle.passage_in(gate, &front).expect("open");
        assert!(passage.framed && (across.0 - 1.95).abs() < 1e-4 && (across.1 - 4.05).abs() < 1e-4);
        assert!(castle.passage_in(&castle.works()[3], &front).is_none());
        assert!(
            gate.sides()
                .nth(1)
                .is_some_and(|side| castle.passage_in(gate, &side).is_none())
        );
        let stands = |at: Vec2, height: f32| {
            castle.standing().iter().any(|(plan, reach)| {
                let holds = Polygon::plan(plan.iter().copied()).is_ok_and(|plan| plan.contains(at));
                holds && reach.is_some_and(|reach| reach.foot() <= height && reach.top() > height)
            })
        };
        // Through the gate, and over the heads of who walks there.
        assert!(!stands(Vec2::new(12.5, 2.5), 1.0) && stands(Vec2::new(12.5, 2.5), 5.0));
        assert!(stands(Vec2::new(10.5, 2.5), 1.0) && stands(Vec2::new(14.5, 2.5), 1.0));
        // What sticks out of a wall that was torn stops as well.
        assert!(stands(Vec2::new(23.2, 1.9), 0.3) && !stands(Vec2::new(23.9, 1.9), 0.3));
        assert_eq!(castle.tears().len(), 2, "the broken scarp has its own");
        // The scarp stops where it is at that height, the wall over it further in.
        assert!(stands(Vec2::new(4.0, -1.7), 0.2) && !stands(Vec2::new(4.0, -1.7), 3.0));
        assert!(!stands(Vec2::new(4.0, -2.4), 0.2));
        assert!(!stands(Vec2::new(12.5, 5.0), 1.0), "the yard");
    }

    #[test]
    fn a_door_in_a_scarp_is_a_niche_one_steps_into() {
        let mut spec = example();
        spec.works[0].features.push((
            0,
            Feature::Opening {
                x: (6.0, 7.0),
                y: (0.0, 2.2),
                head: Head::Flat,
                closure: Closure::Door,
            },
        ));
        let castle = Castle::new(spec).expect("a castle");
        let ring = Polygon::plan(castle.works()[0].outline_at(0.5)).expect("a ring");
        // The scarp is 1.8 out there, the door 0.91 out of the wall.
        assert!(ring.contains(Vec2::new(5.5, -1.5)) && !ring.contains(Vec2::new(6.5, -1.5)));
        assert!(ring.contains(Vec2::new(6.5, -0.8)));
        let over = Polygon::plan(castle.works()[0].outline_at(3.0)).expect("a ring");
        assert!(
            over.contains(Vec2::new(6.5, -0.95)),
            "over the door it leans on"
        );
    }

    #[test]
    fn what_does_not_hold_together_is_refused() {
        assert!(!refused(&|_| {}));
        assert!(refused(&|spec| spec.works.clear()));
        assert!(refused(&|spec| spec.works[0].plan.reverse()));
        assert!(refused(&|spec| spec.works[0].belt = None));
        assert!(refused(&|spec| spec.works[0].belt = Some(12.5)));
        assert!(refused(&|spec| spec.works[0].lean = vec![0.3]));
        assert!(refused(&|spec| spec.works[0].tops[1] = -2.0));
        assert!(refused(&|spec| spec.works[2].broken[1] = 0.5));
        assert!(refused(&|spec| spec.passages[0].width = 9.0));
        assert!(refused(&|spec| spec.passages[0].to = Vec2::new(12.5, 0.7)));
        assert!(refused(&|spec| spec.tears[0].to.1 = -3.0));
        assert!(refused(&|spec| {
            let twice = spec.works[0].features[0].clone();
            spec.works[0].features.push(twice);
        }));
        assert!(refused(&|spec| spec.works[0].features[0].0 = 7));
        for (count, size) in [(0, 0.5), (101, 0.5), (9, 5.0)] {
            assert!(refused(&|spec| {
                let (x, y) = ((1.0, 8.0), (1.0, 6.0));
                let weeds = Feature::Weeds { x, y, count, size };
                spec.works[0].features.push((0, weeds));
            }));
        }
        assert!(refused(&|spec| {
            spec.works[0].features.push((
                1,
                Feature::Patch {
                    x: (7.0, 9.0),
                    y: (9.0, 10.0),
                },
            ));
        }));
        assert!(refused(&|spec| {
            let mut loggia = spec.works[0].crown;
            if let Crown::Loggia(made) = &mut loggia {
                made.ridge = 13.0;
            }
            spec.works[0].crown = loggia;
        }));
        assert!(refused(&|spec| spec.works[3].crown = spec.works[1].crown));
    }

    #[test]
    fn a_slope_is_flat_and_is_no_wall() {
        let corner = |x: f32, y: f32, up: f32| (Vec2::new(x, y), up);
        let slope = |list: Vec<(Vec2, f32)>| Slope::new(list, Cover::Tiles).is_ok();
        let (a, b, c) = (
            corner(0.0, 0.0, 9.0),
            corner(5.0, 0.0, 9.0),
            corner(5.0, 4.0, 11.0),
        );
        assert!(slope(vec![a, b, c]) && slope(vec![a, b, c, corner(0.0, 4.0, 11.2)]));
        assert!(!slope(vec![a, b]) && !slope(vec![a, b, c, corner(0.0, 4.0, 13.0)]));
        assert!(!slope(vec![a, b, corner(5.0, 0.2, 12.0)]));
    }
}
