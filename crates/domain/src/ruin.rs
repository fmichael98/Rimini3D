//! What the centuries left of a gate, piece by piece: the stones of its two
//! faces one by one, with the ones that broke and the holes where one is
//! missing; how much of each moulding still runs; the drums of its columns;
//! the masses of brick, rubble and rough blocks still standing beside it;
//! what grows on it. The Arch of Augustus at Rimini, read on photographs.
//!
//! Everything is told as one sees it from outside the town, like the rest of
//! a gate (`crate::gate`): across from the axis of the opening (to the right
//! is positive) and up from the ground at the foot of the piers. What is in
//! front of a face is positive, what is behind it negative.

use glam::Vec2;

use crate::city::{ElementError, ElementId};
use crate::gate::{Body, FARTHEST};
use crate::shape::segments_cross;

/// The most pieces a face is told in, and the most masses beside a gate.
pub const MOST: usize = 400;
/// The fewest and the most corners an outline has.
pub const CORNERS: (usize, usize) = (3, 80);
/// The smallest thing worth telling, in square metres.
const SMALLEST: f32 = 0.004;
/// How far out of its face or behind it a piece can be.
const DEEPEST: f32 = 10.0;
/// What starts higher than this over the ground leaves room to walk under.
const OVERHEAD: f32 = 2.0;
/// What is lower than this is stepped over.
const UNDERFOOT: f32 = 0.35;
/// How wide the parts are in which a mass is looked at, in metres; what is
/// higher than nobody jumps; how much two heights differ to be one.
const SLICE: f32 = 0.4;
/// See [`SLICE`].
const CLEAR: f32 = 3.2;
/// See [`SLICE`].
const SAME_HEIGHT: f32 = 0.12;

/// How light and how warm something is against the average of what it is made
/// of: one is the average, half is a dark crust; more warmth is redder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shade {
    /// How light.
    pub tone: f32,
    /// How warm.
    pub warm: f32,
}

impl Shade {
    /// The average.
    pub const PLAIN: Self = Self {
        tone: 1.0,
        warm: 1.0,
    };

    fn holds(self) -> bool {
        (0.1..=2.5).contains(&self.tone) && (0.4..=2.5).contains(&self.warm)
    }
}

/// What a piece or a mass is made of, and in what state it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Make {
    /// A dressed block with its edges worn round.
    Stone,
    /// A block that lost its face: a rough break.
    Broken,
    /// The dark mortar seen between the blocks.
    Mortar,
    /// Brick in courses.
    Brick,
    /// The brick core of a wall that lost its face: eaten away.
    Core,
    /// Bricks on edge around an arch.
    Ring,
    /// The core of a wall that lost its bricks: pebbles and mortar.
    Rubble,
    /// Large blocks of yellow sandstone.
    Sandstone,
    /// Earth with grass on it.
    Turf,
    /// Nothing: a hole, a stone that is missing.
    Hole,
}

/// An outline with a front and a back: a stone of a face, a patch, a hole; a
/// piece of wall that stands by itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// What it is made of.
    pub make: Make,
    /// Its outline seen from outside the town, counter-clockwise.
    pub outline: Vec<Vec2>,
    /// Where its front is and where it ends behind, measured out of the face
    /// (for what stands beside the gate, out of its outer face).
    pub depth: (f32, f32),
    /// Its colour.
    pub shade: Shade,
}

impl Piece {
    /// From where to where it goes across, and from where to where up.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let points = self.outline.iter();
        points.fold(
            (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
            |(low, high), point| (low.min(*point), high.max(*point)),
        )
    }

    /// Where it is over a place across: the lowest and the highest of it.
    fn over(&self, x: f32) -> Option<(f32, f32)> {
        let count = self.outline.len();
        let crossings = (0..count).filter_map(|at| {
            let (a, b) = (self.outline[at], self.outline[(at + 1) % count]);
            let within = a.x.min(b.x) <= x && x < a.x.max(b.x);
            within.then(|| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x))
        });
        crossings.fold(None, |found: Option<(f32, f32)>, y| {
            Some(found.map_or((y, y), |(low, high)| (low.min(y), high.max(y))))
        })
    }

    /// What of it stops a body: from where to where across, and up to what
    /// height, a stretch for each part of it as high as the next.
    pub(crate) fn stops(&self) -> Vec<((f32, f32), f32)> {
        let (low, high) = self.bounds();
        let steps = ((high.x - low.x) / SLICE).ceil().clamp(1.0, 200.0) as u16;
        let step = (high.x - low.x) / f32::from(steps);
        let mut stretches: Vec<((f32, f32), f32)> = Vec::new();
        for slice in 0..steps {
            let from = low.x + step * f32::from(slice);
            let Some((foot, top)) = self.over(from + step * 0.5) else {
                continue;
            };
            if foot > OVERHEAD || top < UNDERFOOT {
                continue;
            }
            // What is higher than a jump is as good as any height.
            let top = if top > CLEAR { high.y } else { top };
            match stretches.last_mut() {
                Some(last)
                    if (last.0.1 - from).abs() < 1e-3 && (last.1 - top).abs() < SAME_HEIGHT =>
                {
                    last.0.1 = from + step;
                    last.1 = last.1.max(top);
                }
                _ => stretches.push(((from, from + step), top)),
            }
        }
        stretches
    }

    /// The same piece with its outline counter-clockwise, if it is one: an
    /// outline that does not cross itself, a front before its back.
    fn checked(mut self) -> Option<Self> {
        let count = self.outline.len();
        let sound = (CORNERS.0..=CORNERS.1).contains(&count)
            && self.outline.iter().all(|point| {
                point.is_finite() && point.x.abs() < FARTHEST && (-3.0..60.0).contains(&point.y)
            })
            && self.shade.holds()
            && self.depth.1 < self.depth.0
            && self.depth.0.abs().max(self.depth.1.abs()) <= DEEPEST;
        if !sound {
            return None;
        }
        let side = |at: usize| (self.outline[at % count], self.outline[(at + 1) % count]);
        let crosses = (0..count).any(|one| {
            (one + 2..count)
                .filter(|other| (other + 1) % count != one)
                .any(|other| {
                    let ((a, b), (c, d)) = (side(one), side(other));
                    segments_cross(a, b, c, d)
                })
        });
        let area: f32 = (0..count)
            .map(|at| side(at).0.perp_dot(side(at).1))
            .sum::<f32>()
            * 0.5;
        if crosses || area.abs() < SMALLEST {
            return None;
        }
        if area < 0.0 {
            self.outline.reverse();
        }
        Some(self)
    }
}

/// A stretch of a moulding that still runs along a face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    /// From where to where.
    pub along: (f32, f32),
    /// How far in front of the wall it was carried (over a column).
    pub proud: f32,
}

/// A stone of the band around the arch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Voussoir {
    /// Where it ends, in degrees around the arch from its left foot; it
    /// begins where the one before ends.
    pub until: f32,
    /// Whether it still has its mouldings.
    pub carved: bool,
    /// Its colour.
    pub shade: Shade,
}

/// What a drum of a column is like today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drum {
    /// The moulded base.
    Base,
    /// What is left of a base: a rough lump.
    Stump,
    /// Its flutes are whole.
    Fluted,
    /// Its flutes are nearly gone.
    Worn,
    /// Nothing carved is left of it.
    Rough,
    /// The capital, leaf by leaf.
    Capital,
    /// A capital that lost its leaves.
    WornCapital,
}

/// A colour read at a place of a wall of brick; between one place and the
/// next it flows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// Where.
    pub at: Vec2,
    /// What colour.
    pub shade: Shade,
}

/// A plant that grows out of a joint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuft {
    /// Where its foot is.
    pub at: Vec2,
    /// How far out of the face that is.
    pub out: f32,
    /// How large it is, across.
    pub wide: f32,
    /// Whether it is dry.
    pub dry: bool,
}

/// What is left of one face.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FaceRuin {
    /// Its stones, patches and holes.
    pub pieces: Vec<Piece>,
    /// The band around the arch.
    pub ring: Vec<Voussoir>,
    /// How much of the architrave, of the cornice and of the raking cornice
    /// is left.
    pub architrave: Vec<Stretch>,
    /// See [`Self::architrave`].
    pub cornice: Vec<Stretch>,
    /// See [`Self::architrave`].
    pub raking: Vec<Stretch>,
    /// The drums of the column on the left and of the one on the right, from
    /// the podium up: where each ends and what it is like.
    pub drums: [Vec<(f32, Drum)>; 2],
    /// The colours of the brick of the face, and of the walls beside it.
    pub bricks: Vec<Sample>,
    /// What grows on it.
    pub tufts: Vec<Tuft>,
    /// Whether the podium is lost on the left and on the right.
    pub bare: [bool; 2],
}

/// What is known of what is left of a gate, before it is checked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RuinSpec {
    /// The face that looks out of town.
    pub outer: FaceRuin,
    /// The face that looks into town, told from outside like the other.
    pub inner: FaceRuin,
    /// What stands beside the gate, in front of it and on top of it: walls,
    /// merlons, blocks on the ground.
    pub masses: Vec<Piece>,
}

/// What is left of a gate, piece by piece: every outline is one, the
/// mouldings run along the face, the drums stand on each other.
#[derive(Debug, Clone, PartialEq)]
pub struct Ruin {
    spec: RuinSpec,
}

impl Ruin {
    /// Checks the pieces against the gate: outlines that do not cross
    /// themselves, a band whose stones go once around the arch, stretches
    /// that run forwards within the face, drums each above the one before.
    pub fn new(id: ElementId, spec: RuinSpec, body: Body) -> Result<Self, ElementError> {
        let problem = |problem| Err(ElementError::Monument { id, problem });
        let RuinSpec {
            outer,
            inner,
            masses,
        } = spec;
        let checked = |pieces: Vec<Piece>| -> Option<Vec<Piece>> {
            (pieces.len() <= MOST)
                .then(|| pieces.into_iter().map(Piece::checked).collect())
                .flatten()
        };
        let Some(masses) = checked(masses) else {
            return problem("a mass of the ruin is no outline with a front and a back");
        };
        if masses.iter().any(|mass| mass.make == Make::Hole) {
            return problem("a mass of the ruin is made of something");
        }
        let mut faces = Vec::with_capacity(2);
        for mut face in [outer, inner] {
            if let Some(wrong) = face_problem(&face, body) {
                return problem(wrong);
            }
            let Some(pieces) = checked(core::mem::take(&mut face.pieces)) else {
                return problem("a piece of a face is no outline with a front and a back");
            };
            face.pieces = pieces;
            faces.push(face);
        }
        let (Some(inner), Some(outer)) = (faces.pop(), faces.pop()) else {
            return problem("a gate has two faces");
        };
        Ok(Self {
            spec: RuinSpec {
                outer,
                inner,
                masses,
            },
        })
    }

    /// The face that looks out of town.
    pub fn outer(&self) -> &FaceRuin {
        &self.spec.outer
    }

    /// The face that looks into town, told from outside.
    pub fn inner(&self) -> &FaceRuin {
        &self.spec.inner
    }

    /// What stands beside the gate, in front of it and on top of it.
    pub fn masses(&self) -> &[Piece] {
        &self.spec.masses
    }
}

fn face_problem(face: &FaceRuin, body: Body) -> Option<&'static str> {
    let half = body.width * 0.5 + 1.0;
    let runs = |stretches: &[Stretch]| {
        stretches.len() <= MOST
            && stretches.iter().all(|stretch| {
                stretch.along.0 < stretch.along.1
                    && stretch.along.0 >= -half
                    && stretch.along.1 <= half
                    && (0.0..2.0).contains(&stretch.proud)
            })
    };
    if ![&face.architrave, &face.cornice, &face.raking]
        .into_iter()
        .all(|stretches| runs(stretches))
    {
        return Some("a stretch of a moulding runs forwards, along the face");
    }
    let ends: Vec<f32> = face.ring.iter().map(|stone| stone.until).collect();
    let around = ends.first().is_none_or(|first| *first > 0.0)
        && ends.windows(2).all(|pair| pair[0] < pair[1])
        && ends.last().is_none_or(|last| (last - 180.0).abs() < 1e-2)
        && face.ring.iter().all(|stone| stone.shade.holds());
    if !around || ends.len() > MOST {
        return Some("the stones of the band go once around the arch");
    }
    let standing = |drums: &Vec<(f32, Drum)>| {
        drums.len() <= MOST
            && drums.first().is_none_or(|first| first.0 > 0.0)
            && drums.windows(2).all(|pair| pair[0].0 < pair[1].0)
            && drums.last().is_none_or(|last| last.0 < body.height)
    };
    if !face.drums.iter().all(standing) {
        return Some("each drum of a column ends above the one it stands on");
    }
    let placed = |at: Vec2| at.is_finite() && at.x.abs() < FARTHEST && at.y < 60.0;
    let read = |sample: &Sample| placed(sample.at) && sample.shade.holds();
    let grows = |tuft: &Tuft| {
        placed(tuft.at) && tuft.out.abs() <= DEEPEST && (0.05..=3.0).contains(&tuft.wide)
    };
    if face.bricks.len() > MOST
        || face.tufts.len() > MOST
        || !face.bricks.iter().all(read)
        || !face.tufts.iter().all(grows)
    {
        return Some("a colour or a plant is at a place of the face");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: Body = Body {
        width: 15.2,
        depth: 4.1,
        height: 17.5,
        opening_width: 8.84,
        opening_height: 10.15,
    };

    fn piece(make: Make, corners: &[(f32, f32)], depth: (f32, f32)) -> Piece {
        Piece {
            make,
            outline: corners.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
            depth,
            shade: Shade::PLAIN,
        }
    }

    fn told() -> RuinSpec {
        crate::fixtures::ruined_gate()
    }

    fn refused(change: &dyn Fn(&mut RuinSpec)) -> bool {
        let mut spec = told();
        change(&mut spec);
        Ruin::new(ElementId(1), spec, BODY).is_err()
    }

    #[test]
    fn what_is_left_of_a_gate_is_kept_with_every_outline_turned_the_same_way() {
        let ruin = Ruin::new(ElementId(1), told(), BODY).expect("it fits");
        assert!(!ruin.outer().pieces.is_empty() && !ruin.masses().is_empty());
        let turning = |piece: &Piece| {
            let count = piece.outline.len();
            (0..count)
                .map(|at| piece.outline[at].perp_dot(piece.outline[(at + 1) % count]))
                .sum::<f32>()
        };
        let all = [
            &ruin.outer().pieces[..],
            &ruin.inner().pieces,
            ruin.masses(),
        ];
        assert!(
            all.iter()
                .flat_map(|some| some.iter())
                .all(|p| turning(p) > 0.0)
        );
    }

    #[test]
    fn pieces_that_are_no_pieces_are_refused() {
        assert!(!refused(&|_| {}));
        // An outline that crosses itself, a front behind its back, no area.
        let crossed = [(0.0, 0.0), (1.0, 1.0), (1.0, 0.0), (0.0, 1.0)];
        assert!(refused(&|spec| spec.outer.pieces.push(piece(
            Make::Stone,
            &crossed,
            (0.0, -0.1)
        ))));
        let square = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        assert!(refused(&|spec| spec.outer.pieces.push(piece(
            Make::Stone,
            &square,
            (-0.2, -0.1)
        ))));
        let flat = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)];
        assert!(refused(&|spec| spec.masses.push(piece(
            Make::Brick,
            &flat,
            (0.0, -0.1)
        ))));
        // A hole that stands by itself.
        assert!(refused(&|spec| spec.masses.push(piece(
            Make::Hole,
            &square,
            (0.0, -0.1)
        ))));
        // A band that stops half way, drums that go down, a stretch that runs
        // backwards, a colour that is none.
        assert!(refused(&|spec| {
            spec.outer.ring.pop();
        }));
        assert!(refused(&|spec| spec.inner.drums[0].push((0.5, Drum::Worn))));
        assert!(refused(&|spec| spec.outer.cornice[0].along = (3.0, -3.0)));
        assert!(refused(&|spec| spec.outer.bricks[0].shade.tone = 9.0));
        assert!(refused(&|spec| spec.outer.tufts[0].wide = f32::NAN));
    }

    #[test]
    fn a_mass_stops_as_high_as_it_is_where_one_walks() {
        // A wall eight metres high that slopes down to the ground.
        let wall = piece(
            Make::Brick,
            &[
                (8.0, 0.0),
                (12.0, 0.0),
                (10.0, 2.0),
                (10.0, 8.0),
                (8.0, 8.0),
            ],
            (-0.2, -1.2),
        );
        let stops = wall.stops();
        let ((from, to), high) = stops[0];
        assert!(
            (from - 8.0).abs() < 1e-4 && (to - 10.0).abs() < 1e-3,
            "{to}"
        );
        assert!((high - 8.0).abs() < 1e-4);
        // Then lower and lower, until one steps over it.
        assert!(stops.len() > 3);
        assert!(stops.windows(2).all(|pair| pair[1].1 < pair[0].1));
        let last = stops.last().expect("a last one");
        assert!((UNDERFOOT..0.8).contains(&last.1) && last.0.1 < 11.7);
        // A merlon over the head and a slab in the grass stop nobody.
        let over = [(0.0, 17.5), (1.2, 17.5), (1.2, 19.0), (0.0, 19.0)];
        assert_eq!(piece(Make::Brick, &over, (0.0, -0.5)).stops(), []);
        let under = [(0.0, 0.0), (1.2, 0.0), (1.2, 0.2), (0.0, 0.2)];
        assert_eq!(piece(Make::Stone, &under, (0.0, -0.5)).stops(), []);
    }
}
