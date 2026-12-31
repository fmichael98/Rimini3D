//! The faces of a thing told by the way they look, each laid out flat for
//! who stands before it: how far to the right, how high, how far out.

use glam::{Vec2, Vec3};
use rimini_domain::matter::Matter;

use crate::mesh::{Corner, Face, Surface};

/// Two walls look the same way when they are within this of each other: the
/// cosine of a degree and a half.
const SAME_WAY: f32 = 0.999_66;
/// What is cut away of a face is nothing below this, in metres.
const HAIR: f32 = 1e-4;

/// What stands before a wall and nearer than this leans on it, in metres.
const HIDDEN: f32 = 0.6;

/// A corner as who stands before the face sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Point {
    /// To the right.
    pub s: f32,
    /// Up (on a floor: north).
    pub y: f32,
    /// Towards who looks.
    pub out: f32,
    /// Which point of its own texture is there.
    pub uv: Vec2,
}

impl Point {
    fn towards(&self, other: &Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Self {
            s: mix(self.s, other.s),
            y: mix(self.y, other.y),
            out: mix(self.out, other.out),
            uv: self.uv.lerp(other.uv, share),
        }
    }
}

/// A face laid out flat.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Flat {
    pub points: Vec<Point>,
    pub piece: (Surface, Matter),
    /// Its lowest and its highest corner, in each measure.
    pub s: (f32, f32),
    pub y: (f32, f32),
    /// How far out its middle is.
    pub out: f32,
}

impl Flat {
    /// Whether a point is on the face, for who looks at it.
    pub(super) fn covers(&self, s: f32, y: f32) -> bool {
        let count = self.points.len();
        (0..count).all(|at| {
            let (a, b) = (&self.points[at], &self.points[(at + 1) % count]);
            (b.s - a.s) * (y - a.y) - (b.y - a.y) * (s - a.s) >= 0.0
        })
    }
}

/// All the faces that look one way.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Side {
    along: Vec3,
    up: Vec3,
    /// Which way they look.
    pub out: Vec3,
    pub flats: Vec<Flat>,
}

impl Side {
    fn new(along: Vec3, up: Vec3, out: Vec3) -> Self {
        Self {
            along,
            up,
            out,
            flats: Vec::new(),
        }
    }

    /// Which way the side looks on the plan.
    pub(super) fn looks(&self) -> Vec2 {
        Vec2::new(self.out.x, -self.out.z)
    }

    /// Where a point of the world is for who stands before this side.
    pub(super) fn place(&self, at: Vec3) -> (f32, f32, f32) {
        (at.dot(self.along), at.dot(self.up), at.dot(self.out))
    }

    /// A point of the side in the world, `lifted` metres off its face.
    pub(super) fn at(&self, point: &Point, lifted: f32) -> Vec3 {
        self.along * point.s + self.up * point.y + self.out * (point.out + lifted)
    }

    /// Whether nobody sees a piece of a face, for another stands right
    /// before all of it: the wall behind a pilaster is dirty for no one.
    pub(super) fn hides(&self, out: f32, points: &[Point]) -> bool {
        let count = points.len().max(1) as f32;
        let sum = points
            .iter()
            .fold(Vec2::ZERO, |sum, point| sum + Vec2::new(point.s, point.y));
        let middle = sum / count;
        // Drawn in a little, so that an edge in common does not count.
        let drawn_in = |point: &Point| Vec2::new(point.s, point.y).lerp(middle, 0.02);
        self.flats.iter().any(|flat| {
            (0.015..HIDDEN).contains(&(flat.out - out))
                && (flat.s.0..=flat.s.1).contains(&middle.x)
                && (flat.y.0..=flat.y.1).contains(&middle.y)
                && points.iter().all(|point| {
                    let at = drawn_in(point);
                    flat.covers(at.x, at.y)
                })
        })
    }

    fn take(&mut self, face: &Face) {
        let flat = |corner: &Corner| {
            let (s, y, out) = self.place(corner.at);
            let uv = corner.uv;
            Point { s, y, out, uv }
        };
        let points: Vec<Point> = face.corners.iter().map(flat).collect();
        let range = |of: fn(&Point) -> f32| {
            points
                .iter()
                .map(of)
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), value| {
                    (low.min(value), high.max(value))
                })
        };
        let out = range(|point| point.out);
        self.flats.push(Flat {
            s: range(|point| point.s),
            y: range(|point| point.y),
            out: f32::midpoint(out.0, out.1),
            points,
            piece: face.piece,
        });
    }
}

/// How much a wall may lean and still be one.
const UPRIGHT: f32 = 0.35;

/// The upright faces of a thing, told by the way they look.
pub(super) fn walls(faces: &[Face]) -> Vec<Side> {
    let mut sides: Vec<Side> = Vec::new();
    for face in faces.iter().filter(|face| face.normal.y.abs() < UPRIGHT) {
        let level = Vec3::new(face.normal.x, 0.0, face.normal.z);
        let Some(out) = level.try_normalize() else {
            continue;
        };
        let known = sides.iter().position(|side| side.out.dot(out) > SAME_WAY);
        let index = known.unwrap_or_else(|| {
            sides.push(Side::new(Vec3::Y.cross(out), Vec3::Y, out));
            sides.len() - 1
        });
        if let Some(side) = sides.get_mut(index) {
            side.take(face);
        }
    }
    sides
}

/// The faces one walks on, seen from above with north at the top.
pub(super) fn floor(faces: &[Face]) -> Side {
    let mut floor = Side::new(Vec3::X, -Vec3::Z, Vec3::Y);
    for face in faces.iter().filter(|face| face.normal.y > 0.9) {
        floor.take(face);
    }
    floor
}

/// What is left of a face where `inside` is not below zero (it must change
/// evenly across the face).
pub(super) fn cut(points: &[Point], inside: &dyn Fn(&Point) -> f32) -> Vec<Point> {
    let mut kept = Vec::with_capacity(points.len() + 1);
    for (at, here) in points.iter().enumerate() {
        let next = &points[(at + 1) % points.len()];
        let (a, b) = (inside(here), inside(next));
        if a >= -HAIR {
            kept.push(*here);
        }
        if (a > HAIR && b < -HAIR) || (a < -HAIR && b > HAIR) {
            kept.push(here.towards(next, a / (a - b)));
        }
    }
    kept
}

/// What is left of a face between two distances to the right and between two
/// heights.
pub(super) fn cut_to(points: &[Point], s: (f32, f32), y: (f32, f32)) -> Vec<Point> {
    let left = cut(points, &|point| point.s - s.0);
    let right = cut(&left, &|point| s.1 - point.s);
    let above = cut(&right, &|point| point.y - y.0);
    cut(&above, &|point| y.1 - point.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(corners: [Vec3; 4]) -> Face {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        Face {
            corners: corners
                .map(|at| Corner {
                    at,
                    uv: Vec2::new(at.x, at.y),
                })
                .to_vec(),
            normal: normal.normalize(),
            piece: (Surface::Plaster, Matter::Plaster),
        }
    }

    /// Looks south, two metres wide and one high.
    fn south() -> Face {
        face([Vec3::ZERO, Vec3::X * 2.0, Vec3::new(2.0, 1.0, 0.0), Vec3::Y])
    }

    #[test]
    fn walls_are_told_by_the_way_they_look_and_laid_out_from_left_to_right() {
        let north = face([Vec3::X, Vec3::ZERO, Vec3::Y, Vec3::new(1.0, 1.0, 0.0)]);
        let ground = face([Vec3::ZERO, Vec3::X, Vec3::new(1.0, 0.0, -1.0), -Vec3::Z]);
        let all = [south(), north, south(), ground];
        let sides = walls(&all);
        assert_eq!(sides.len(), 2);
        assert_eq!(sides[0].flats.len(), 2);
        assert_eq!(sides[0].looks(), -Vec2::Y);
        let flat = &sides[0].flats[0];
        assert_eq!((flat.s, flat.y, flat.out), ((0.0, 2.0), (0.0, 1.0), 0.0));
        assert!(flat.covers(1.0, 0.5) && !flat.covers(2.1, 0.5) && !flat.covers(1.0, -0.1));
        // Back in the world it is where it was, off its face.
        let back = sides[0].at(&flat.points[2], 0.5);
        assert!((back - Vec3::new(2.0, 1.0, 0.5)).length() < 1e-6);
        let floor = floor(&all);
        assert_eq!(floor.flats.len(), 1);
        assert_eq!(
            (floor.flats[0].s, floor.flats[0].y),
            ((0.0, 1.0), (0.0, 1.0))
        );
    }

    #[test]
    fn what_a_pilaster_stands_before_is_hidden_and_no_more() {
        let pilaster = face(
            [(0.5, 0.0), (1.5, 0.0), (1.5, 1.0), (0.5, 1.0)].map(|(x, y)| Vec3::new(x, y, 0.15)),
        );
        let sides = walls(&[south(), pilaster]);
        let side = &sides[0];
        let wall = &side.flats[0];
        let behind = cut_to(&wall.points, (0.5, 1.5), (0.2, 0.8));
        assert!(side.hides(wall.out, &behind));
        // Half of it shows; and nothing stands before the pilaster.
        assert!(!side.hides(wall.out, &cut_to(&wall.points, (0.0, 1.5), (0.2, 0.8))));
        assert!(!side.hides(0.15, &behind));
    }

    #[test]
    fn a_face_is_cut_to_a_window_with_its_texture() {
        let side = &walls(&[south()])[0];
        let left = cut_to(&side.flats[0].points, (0.5, 1.5), (-1.0, 0.25));
        assert_eq!(left.len(), 4);
        for point in &left {
            assert!((0.5..=1.5).contains(&point.s) && (0.0..=0.25).contains(&point.y));
            assert!((point.uv - Vec2::new(point.s, point.y)).length() < 1e-6);
        }
        assert!(cut_to(&side.flats[0].points, (3.0, 4.0), (0.0, 1.0)).len() < 3);
    }
}
