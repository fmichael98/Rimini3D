//! A piece of old masonry that stands by itself, told face by face: the wall
//! of a gate that lost its town, with its broken top, its arch stone by
//! stone, the holes the scaffolds left, the faces that kept their bricks and
//! the ones that show the pebbles of the core. Porta Galliana at Rimini is
//! one; so are the stumps around it.
//!
//! Everything is told in a frame of its own: `x` along the wall, to the right
//! of who looks at its front; `y` up from a level told above the sea; `out`
//! from the front face, positive towards who looks at it, negative into the
//! wall.

use glam::Vec2;

use crate::city::{Colour, ElementError, ElementId};
use crate::floor::Reach;
use crate::math::right_of;
use crate::matter::Matter;
use crate::shape::segments_cross;
use crate::terrain::Terrain;

/// The fewest and the most corners of an outline.
pub const CORNERS: (usize, usize) = (3, 160);
/// The most pieces of each kind a wall is told in.
pub const MOST: usize = 400;
/// How far from its foot a piece may be, across or up, in metres.
pub const FARTHEST: f32 = 80.0;
/// How thick a mass may be, in metres.
const THICKNESS: (f32, f32) = (0.02, 12.0);
/// The smallest outline worth telling, in square metres.
const SMALLEST: f32 = 2e-3;
/// The deepest a face goes back or comes forward in a part of it, in metres.
const RELIEF: f32 = 0.6;
/// The smallest and the largest tuft of grass, in metres.
const TUFTS: (f32, f32) = (0.05, 1.5);
/// How wide the parts are in which a mass is looked at for what it stops.
const SLICE: f32 = 0.25;
/// What begins higher than this over its foot leaves room to walk under.
const OVERHEAD: f32 = 1.9;
/// How much two tops differ to be one obstacle.
const SAME_TOP: f32 = 0.1;

/// How light and how warm something is against the average of its kind: one is
/// the average; half as light is a dark crust, warmer is redder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shade {
    /// How light.
    pub light: f32,
    /// How warm.
    pub warm: f32,
}

impl Shade {
    /// The average.
    pub const PLAIN: Self = Self {
        light: 1.0,
        warm: 1.0,
    };

    fn holds(self) -> bool {
        (0.05..=5.0).contains(&self.light) && (0.2..=4.0).contains(&self.warm)
    }
}

/// What one sees of a face of a mass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dressing {
    /// Bricks in courses, one by one.
    #[default]
    Bricks,
    /// The core laid bare: river pebbles in their mortar, one by one.
    Pebbles,
    /// The same with fewer pebbles and more mortar: rubble, conglomerate.
    Rough,
    /// Stones of the river laid by courses, close to each other.
    Coursed,
    /// A coat of plaster.
    Plaster,
    /// Bricks nobody comes near, as the side of a quay over the water: a
    /// picture of them.
    Far,
    /// Nothing: another mass is against it, or nobody sees it.
    Hidden,
}

/// Which face of a wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The one it is told from.
    Front,
    /// The other.
    Back,
}

/// A body of masonry: an outline seen from the front, from so far out to so
/// far in.
#[derive(Debug, Clone, PartialEq)]
pub struct Mass {
    /// Its outline.
    pub outline: Vec<Vec2>,
    /// Where its front is and where its back.
    pub depth: (f32, f32),
    /// What its front shows.
    pub front: Dressing,
    /// What its back shows.
    pub back: Dressing,
    /// What its top and its ends show.
    pub edges: Dressing,
    /// Its colour against the average.
    pub shade: Shade,
}

/// A part of a face that stands out (or lies back) by so much.
#[derive(Debug, Clone, PartialEq)]
pub struct Relief {
    /// Which face.
    pub side: Side,
    /// Where.
    pub outline: Vec<Vec2>,
    /// How far out; back when negative.
    pub by: f32,
}

/// A hole in a face: what a scaffold left, a stone that fell.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    /// Which face; both when it goes through.
    pub side: Side,
    /// Where.
    pub outline: Vec<Vec2>,
    /// How deep it is; nothing: one sees through it.
    pub deep: Option<f32>,
}

/// A dressed stone: a voussoir, a block of a jamb, a bracket, a slab.
#[derive(Debug, Clone, PartialEq)]
pub struct Stone {
    /// Its outline.
    pub outline: Vec<Vec2>,
    /// Where its front is and where its back.
    pub depth: (f32, f32),
    /// Its colour against the average of the stones.
    pub shade: Shade,
    /// What it is of.
    pub kind: StoneKind,
}

/// What a dressed piece of an old wall is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoneKind {
    /// The sandstone of the hills.
    #[default]
    Sandstone,
    /// A brick that lies its own way: on edge around an arch, upright in a
    /// band.
    Brick,
}

/// Grass that grew on an old wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuft {
    /// Where its foot is: across and up.
    pub at: Vec2,
    /// And how far out of the front.
    pub out: f32,
    /// How wide and how tall it is.
    pub size: (f32, f32),
    /// Its colour: green, or that of straw.
    pub colour: Colour,
}

/// A colour read at a place of a face; between one and the next it flows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// Which face.
    pub side: Side,
    /// Where.
    pub at: Vec2,
    /// What colour, against the average of the bricks.
    pub shade: Shade,
}

/// What is known of an old wall before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct OldWallSpec {
    /// Its name.
    pub id: ElementId,
    /// The place of its front where `x` is nought.
    pub foot: Vec2,
    /// Which way `x` grows on the plan.
    pub along: Vec2,
    /// The height above the sea of what is told as nought.
    pub level: f32,
    /// Its bodies.
    pub masses: Vec<Mass>,
    /// What is cut through all of them: the opening of an arch.
    pub openings: Vec<Vec<Vec2>>,
    /// The parts of its faces that stand out or lie back.
    pub reliefs: Vec<Relief>,
    /// The holes in its faces.
    pub holes: Vec<Hole>,
    /// Its dressed stones.
    pub stones: Vec<Stone>,
    /// The colours somebody read on it.
    pub samples: Vec<Sample>,
    /// What grew on it.
    pub tufts: Vec<Tuft>,
}

/// An old wall whose outlines are outlines, whose bodies have a front before
/// their back and whose openings are in them.
#[derive(Debug, Clone, PartialEq)]
pub struct OldWall {
    spec: OldWallSpec,
}

/// A stretch from one place to another along a line.
pub type Span = (f32, f32);

/// Twice the area of an outline, positive when it turns counter-clockwise.
fn turning(outline: &[Vec2]) -> f32 {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum()
}

/// The outline counter-clockwise, if it is one.
fn checked(mut outline: Vec<Vec2>) -> Option<Vec<Vec2>> {
    let count = outline.len();
    let near = |point: &Vec2| point.is_finite() && point.abs().max_element() < FARTHEST;
    if !(CORNERS.0..=CORNERS.1).contains(&count) || !outline.iter().all(near) {
        return None;
    }
    let side = |at: usize| (outline[at % count], outline[(at + 1) % count]);
    let crosses = (0..count).any(|one| {
        (one + 2..count)
            .filter(|other| (other + 1) % count != one)
            .any(|other| {
                let ((a, b), (c, d)) = (side(one), side(other));
                segments_cross(a, b, c, d)
            })
    });
    let area = turning(&outline) * 0.5;
    if crosses || area.abs() < SMALLEST {
        return None;
    }
    if area < 0.0 {
        outline.reverse();
    }
    Some(outline)
}

/// Where a line crosses an outline: the stretches of it that are inside.
/// `level` is where the line is, `pick` gives of a corner first where it is
/// along the line and then where it is across it.
fn inside(outline: &[Vec2], level: f32, pick: fn(Vec2) -> (f32, f32)) -> Vec<Span> {
    let next = outline.iter().cycle().skip(1);
    let mut crossings: Vec<f32> = outline
        .iter()
        .zip(next)
        .filter_map(|(a, b)| {
            let ((along, across), (to, over)) = (pick(*a), pick(*b));
            let between = (across <= level) != (over <= level);
            between.then(|| along + (to - along) * (level - across) / (over - across))
        })
        .collect();
    crossings.sort_by(f32::total_cmp);
    let pairs = crossings.as_chunks::<2>().0.iter();
    pairs.map(|pair| (pair[0], pair[1])).collect()
}

/// The stretches of an outline at a height.
pub fn across(outline: &[Vec2], height: f32) -> Vec<Span> {
    inside(outline, height, |point| (point.x, point.y))
}

/// The stretches of an outline over a place across.
pub fn upright(outline: &[Vec2], place: f32) -> Vec<Span> {
    inside(outline, place, |point| (point.y, point.x))
}

/// What is left of some stretches once others are taken away.
pub fn without(from: &[Span], taken: &[Span]) -> Vec<Span> {
    let mut left = from.to_vec();
    for &(start, end) in taken {
        left = left
            .into_iter()
            .flat_map(|(a, b)| [(a, b.min(start)), (a.max(end), b)])
            .filter(|(a, b)| b - a > 1e-4)
            .collect();
    }
    left.sort_by(|a, b| a.0.total_cmp(&b.0));
    left.dedup();
    left
}

impl OldWall {
    /// Checks the pieces one by one.
    pub fn new(spec: OldWallSpec) -> Result<Self, ElementError> {
        let id = spec.id;
        let problem = |problem| ElementError::Monument { id, problem };
        let mut spec = spec;
        spec.along = spec
            .along
            .try_normalize()
            .ok_or_else(|| problem("an old wall runs some way"))?;
        if !spec.foot.is_finite() || !(-20.0..4000.0).contains(&spec.level) {
            return Err(problem("an old wall stands somewhere"));
        }
        let counts = [
            spec.masses.len(),
            spec.openings.len(),
            spec.reliefs.len(),
            spec.holes.len(),
            spec.stones.len(),
            spec.samples.len(),
        ];
        if spec.masses.is_empty() || counts.into_iter().any(|count| count > MOST) {
            return Err(problem("an old wall is made of some bodies, not too many"));
        }
        let outline = |outline: Vec<Vec2>| {
            checked(outline).ok_or_else(|| problem("an outline of an old wall crosses itself"))
        };
        let thick = |(front, back): (f32, f32)| {
            front.abs().max(back.abs()) < FARTHEST
                && (THICKNESS.0..=THICKNESS.1).contains(&(front - back))
        };
        for mass in &mut spec.masses {
            mass.outline = outline(core::mem::take(&mut mass.outline))?;
            if !thick(mass.depth) || !mass.shade.holds() {
                return Err(problem("a body of an old wall has a front before its back"));
            }
        }
        for stone in &mut spec.stones {
            stone.outline = outline(core::mem::take(&mut stone.outline))?;
            if !thick(stone.depth) || !stone.shade.holds() {
                return Err(problem(
                    "a stone of an old wall has a front before its back",
                ));
            }
        }
        for opening in &mut spec.openings {
            *opening = outline(core::mem::take(opening))?;
        }
        for relief in &mut spec.reliefs {
            relief.outline = outline(core::mem::take(&mut relief.outline))?;
            if !relief.by.is_finite() || relief.by.abs() > RELIEF {
                return Err(problem("a part of a face stands out a little"));
            }
        }
        for hole in &mut spec.holes {
            hole.outline = outline(core::mem::take(&mut hole.outline))?;
            if hole.deep.is_some_and(|deep| !(0.02..3.0).contains(&deep)) {
                return Err(problem("a hole of an old wall has a depth"));
            }
        }
        let grown = |tuft: &Tuft| {
            let sizes = [tuft.size.0, tuft.size.1];
            tuft.at.is_finite()
                && tuft.out.is_finite()
                && sizes.iter().all(|size| (TUFTS.0..=TUFTS.1).contains(size))
        };
        if spec.tufts.len() > MOST || !spec.tufts.iter().all(grown) {
            return Err(problem("grass on an old wall has a size"));
        }
        let read = |sample: &Sample| sample.at.is_finite() && sample.shade.holds();
        if !spec.samples.iter().all(read) {
            return Err(problem("a colour of an old wall is at a place of it"));
        }
        Ok(Self { spec })
    }

    /// Its name.
    pub fn id(&self) -> ElementId {
        self.spec.id
    }

    /// The height above the sea of what is told as nought.
    pub fn level(&self) -> f32 {
        self.spec.level
    }

    /// Where that is over a ground: as high as it was told, or on the ground
    /// where nobody surveyed it.
    pub fn level_over(&self, terrain: &Terrain) -> f32 {
        if terrain.is_flat() {
            terrain.height_at(self.centre())
        } else {
            self.spec.level
        }
    }

    /// Which way `x` grows on the plan, as a unit direction.
    pub fn along(&self) -> Vec2 {
        self.spec.along
    }

    /// Where its front looks, as a unit direction.
    pub fn towards(&self) -> Vec2 {
        right_of(self.spec.along)
    }

    /// A place of the plan: so far along, so far out of the front.
    pub fn place(&self, x: f32, out: f32) -> Vec2 {
        self.spec.foot + self.along() * x + self.towards() * out
    }

    /// Whether one of its bodies fills a place of the plan at a height above
    /// the sea: what is laid there nobody sees.
    pub fn fills(&self, at: Vec2, height: f32) -> bool {
        let off = at - self.spec.foot;
        let (x, out) = (off.dot(self.along()), off.dot(self.towards()));
        let y = height - self.spec.level;
        let within = |outline: &[Vec2]| {
            let spans = across(outline, y);
            spans.iter().any(|(from, to)| (*from..=*to).contains(&x))
        };
        let there = self.spec.masses.iter().any(|mass| {
            let (front, back) = mass.depth;
            (back..=front).contains(&out) && within(&mass.outline)
        });
        there && !self.spec.openings.iter().any(|open| within(open))
    }

    /// The middle of its bodies on the plan.
    pub fn centre(&self) -> Vec2 {
        let ((left, right), (front, back)) = self.extent();
        self.place(left.midpoint(right), front.midpoint(back))
    }

    /// From where to where it goes along, and out of its front.
    pub fn extent(&self) -> (Span, Span) {
        let none = (f32::INFINITY, f32::NEG_INFINITY);
        let bodies = self.spec.masses.iter();
        bodies.fold((none, (none.1, none.0)), |(across, deep), mass| {
            let points = mass.outline.iter();
            let across = points.fold(across, |(low, high), point| {
                (low.min(point.x), high.max(point.x))
            });
            let deep = (deep.0.max(mass.depth.0), deep.1.min(mass.depth.1));
            (across, deep)
        })
    }

    /// Its bodies.
    pub fn masses(&self) -> &[Mass] {
        &self.spec.masses
    }

    /// What is cut through them.
    pub fn openings(&self) -> &[Vec<Vec2>] {
        &self.spec.openings
    }

    /// The parts of its faces that stand out or lie back.
    pub fn reliefs(&self) -> &[Relief] {
        &self.spec.reliefs
    }

    /// The holes in its faces.
    pub fn holes(&self) -> &[Hole] {
        &self.spec.holes
    }

    /// Its dressed stones.
    pub fn stones(&self) -> &[Stone] {
        &self.spec.stones
    }

    /// What grew on it.
    pub fn tufts(&self) -> &[Tuft] {
        &self.spec.tufts
    }

    /// The colours read on it.
    pub fn samples(&self) -> &[Sample] {
        &self.spec.samples
    }

    /// What of it stops a body: for each part, its outline on the plan, from
    /// what height to what height over its level, and what it is made of.
    pub fn stops(&self) -> Vec<(Vec<Vec2>, Reach, Matter)> {
        let mut found = Vec::new();
        for mass in &self.spec.masses {
            let matter = match mass.front {
                Dressing::Bricks | Dressing::Far | Dressing::Hidden => Matter::Brick,
                Dressing::Pebbles | Dressing::Rough | Dressing::Coursed => Matter::Stone,
                Dressing::Plaster => Matter::Plaster,
            };
            for ((from, to), foot, top) in self.slices(&mass.outline) {
                let (front, back) = mass.depth;
                let corners = [(from, back), (to, back), (to, front), (from, front)];
                let reach = if foot < OVERHEAD {
                    Some(Reach::from_the_ground(top))
                } else {
                    Reach::between(foot, top)
                };
                if let Some(reach) = reach {
                    let plan = corners.map(|(x, out)| self.place(x, out)).to_vec();
                    found.push((plan, reach, matter));
                }
            }
        }
        found
    }

    /// A body in parts side by side, each as high as it is: from where to
    /// where along, its foot and its top.
    fn slices(&self, outline: &[Vec2]) -> Vec<(Span, f32, f32)> {
        let along = outline.iter().map(|point| point.x);
        let low = along.clone().fold(f32::INFINITY, f32::min);
        let high = along.fold(f32::NEG_INFINITY, f32::max);
        // Cut where an opening begins and ends, and evenly between.
        let mut cuts: Vec<f32> = vec![low, high];
        for opening in &self.spec.openings {
            let ends = opening.iter().map(|point| point.x);
            cuts.push(ends.clone().fold(f32::INFINITY, f32::min));
            cuts.push(ends.fold(f32::NEG_INFINITY, f32::max));
        }
        cuts.retain(|cut| (low..=high).contains(cut));
        cuts.sort_by(f32::total_cmp);
        let mut slices: Vec<(Span, f32, f32)> = Vec::new();
        for pair in cuts.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let pieces = ((to - from) / SLICE).ceil().clamp(1.0, 400.0);
            let step = (to - from) / pieces;
            let mut start = from;
            for _ in 0..pieces as u16 {
                let end = start + step;
                let middle = start + step * 0.5;
                let holes = self.spec.openings.iter();
                let taken: Vec<Span> = holes.flat_map(|hole| upright(hole, middle)).collect();
                for (foot, top) in without(&upright(outline, middle), &taken) {
                    let same = slices.iter_mut().rev().find(|(span, base, head)| {
                        (span.1 - start).abs() < 1e-3
                            && (base - foot).abs() < SAME_TOP
                            && (head - top).abs() < SAME_TOP
                    });
                    match same {
                        Some((span, _, head)) => {
                            span.1 = end;
                            *head = head.max(top);
                        }
                        None => slices.push(((start, end), foot, top)),
                    }
                }
                start = end;
            }
        }
        slices
    }
}

#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures {
    //! A small gate in ruin, for the tests.

    use super::*;

    /// A box from corner to corner.
    pub fn boxed(left: f32, foot: f32, right: f32, top: f32) -> Vec<Vec2> {
        [(left, foot), (right, foot), (right, top), (left, top)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec()
    }

    /// A wall six metres long and four high with a gap in its top, an arch
    /// two metres wide through it, a hole, two stones on the arch; pebbles
    /// behind.
    pub fn old_gate(foot: Vec2, level: f32) -> OldWallSpec {
        let points = |list: &[(f32, f32)]| -> Vec<Vec2> {
            list.iter().map(|&(x, y)| Vec2::new(x, y)).collect()
        };
        OldWallSpec {
            id: ElementId(77),
            foot,
            along: Vec2::X,
            level,
            masses: vec![
                Mass {
                    outline: points(&[
                        (-3.0, -0.3),
                        (3.0, -0.3),
                        (3.0, 4.0),
                        (1.0, 4.0),
                        (0.6, 3.4),
                        (-0.6, 3.4),
                        (-1.0, 4.0),
                        (-3.0, 4.0),
                    ]),
                    depth: (0.0, -0.5),
                    front: Dressing::Bricks,
                    back: Dressing::Bricks,
                    edges: Dressing::Bricks,
                    shade: Shade::PLAIN,
                },
                Mass {
                    outline: boxed(-3.0, -0.3, -1.4, 3.6),
                    depth: (-0.5, -1.2),
                    front: Dressing::Hidden,
                    back: Dressing::Pebbles,
                    edges: Dressing::Rough,
                    shade: Shade::PLAIN,
                },
            ],
            openings: vec![points(&[
                (-1.0, -0.5),
                (1.0, -0.5),
                (1.0, 1.8),
                (0.6, 2.4),
                (0.0, 2.7),
                (-0.6, 2.4),
                (-1.0, 1.8),
            ])],
            reliefs: vec![Relief {
                side: Side::Front,
                outline: boxed(-3.0, -0.3, -1.6, 0.8),
                by: 0.06,
            }],
            holes: vec![
                Hole {
                    side: Side::Front,
                    outline: boxed(1.9, 2.0, 2.05, 2.15),
                    deep: Some(0.3),
                },
                Hole {
                    side: Side::Front,
                    outline: boxed(-2.05, 2.0, -1.9, 2.15),
                    deep: None,
                },
            ],
            stones: vec![
                Stone {
                    outline: boxed(-1.35, -0.3, -1.0, 1.0),
                    depth: (0.01, -0.4),
                    shade: Shade::PLAIN,
                    kind: StoneKind::default(),
                },
                Stone {
                    outline: boxed(1.0, -0.3, 1.35, 1.0),
                    depth: (0.01, -0.4),
                    shade: Shade {
                        light: 0.8,
                        warm: 1.1,
                    },
                    kind: StoneKind::default(),
                },
            ],
            tufts: Vec::new(),
            samples: vec![
                Sample {
                    side: Side::Front,
                    at: Vec2::new(-2.0, 0.5),
                    shade: Shade {
                        light: 1.8,
                        warm: 0.6,
                    },
                },
                Sample {
                    side: Side::Front,
                    at: Vec2::new(2.0, 3.5),
                    shade: Shade::PLAIN,
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{boxed, old_gate};
    use super::*;

    #[test]
    fn a_line_across_an_outline_is_inside_it_by_stretches() {
        let gate = old_gate(Vec2::ZERO, 0.0);
        let wall = &gate.masses[0].outline;
        assert_eq!(across(wall, 1.0), vec![(-3.0, 3.0)]);
        let top = across(wall, 3.7);
        assert_eq!(top.len(), 2);
        assert!((top[0].1 + 0.8).abs() < 1e-5 && (top[1].0 - 0.8).abs() < 1e-5);
        assert_eq!(upright(wall, 0.0), vec![(-0.3, 3.4)]);
        assert_eq!(
            without(&[(0.0, 4.0)], &[(1.0, 2.0), (3.5, 9.0)]),
            vec![(0.0, 1.0), (2.0, 3.5)]
        );
        assert_eq!(without(&[(0.0, 1.0)], &[(-1.0, 2.0)]), vec![]);
    }

    #[test]
    fn one_walks_under_its_arch_and_not_through_its_wall() {
        let wall = OldWall::new(old_gate(Vec2::new(10.0, 5.0), 1.0)).expect("a wall");
        assert_eq!(wall.towards(), Vec2::new(0.0, -1.0));
        assert_eq!(wall.place(2.0, 1.0), Vec2::new(12.0, 4.0));
        let stops = wall.stops();
        let at = |x: f32, out: f32, feet: f32| {
            let place = wall.place(x, out);
            stops.iter().any(|(plan, reach, _)| {
                let count = plan.len();
                let within = (0..count).all(|side| {
                    let (a, b) = (plan[side], plan[(side + 1) % count]);
                    (b - a).perp_dot(place - a) * turning(plan) >= 0.0
                });
                within && reach.stops(feet)
            })
        };
        assert!(!at(0.0, -0.2, 0.0), "under the arch");
        assert!(at(2.0, -0.2, 0.0) && at(-2.0, -0.2, 0.0) && at(-2.0, -1.0, 0.0));
        assert!(at(0.0, -0.2, 2.8), "over it there is wall");
        assert!(!at(2.0, -1.0, 0.0), "there is nothing behind there");
        // As many obstacles as parts of a different height, no more.
        assert!(stops.len() < 40, "{}", stops.len());
        // And what is laid on the ground is hidden just there.
        assert!(wall.fills(wall.place(2.0, -0.2), 1.0));
        assert!(!wall.fills(wall.place(0.0, -0.2), 1.0), "under the arch");
        assert!(!wall.fills(wall.place(2.0, 0.5), 1.0), "before it");
    }

    #[test]
    fn what_is_no_wall_is_refused() {
        let good = || old_gate(Vec2::ZERO, 0.0);
        let mut crossed = good();
        crossed.masses[0].outline.swap(1, 2);
        let mut inside_out = good();
        inside_out.masses[1].depth = (-1.0, -0.5);
        let mut black = good();
        black.samples[0].shade.light = 0.0;
        let mut deep = good();
        deep.holes[0].deep = Some(9.0);
        let mut nowhere = good();
        nowhere.along = Vec2::ZERO;
        let mut empty = good();
        empty.masses.clear();
        let mut bulging = good();
        bulging.reliefs[0].by = 2.0;
        for wrong in [crossed, inside_out, black, deep, nowhere, empty, bulging] {
            assert!(OldWall::new(wrong).is_err());
        }
        // An outline told the other way round is the same outline.
        let mut turned = good();
        turned.masses[0].outline.reverse();
        let (one, other) = (OldWall::new(good()), OldWall::new(turned));
        let across_of = |wall: &OldWall| across(&wall.masses()[0].outline, 3.7);
        assert_eq!(
            one.as_ref().map(across_of).ok(),
            other.as_ref().map(across_of).ok()
        );
        assert_eq!(boxed(0.0, 0.0, 1.0, 1.0).len(), 4);
    }
}
