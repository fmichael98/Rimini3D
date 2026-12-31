//! The line of a front that goes round: a palace whose wall curves from one
//! street into the next.
//!
//! The map gives the curve as short straight stretches. What somebody saw of
//! such a front is measured along the wall, metre after metre, as on a flat
//! one; a [`FrontLine`] says where on the plan a metre of it is, and which
//! way the wall looks there. Where the wall turns by a few degrees the way it
//! looks turns little by little, so that who draws the wall draws a round
//! one; where it turns more there is an edge, as on the house at the corner
//! of two streets, whose two fronts are then one.

use glam::Vec2;

/// Two corners closer than this, in metres, are one.
const SAME: f32 = 0.02;
/// How far from the line a point is still on it, in metres.
const ON_IT: f32 = 0.3;
/// How far past a corner of the house an end of its front may be written, in
/// metres.
const A_HAND: f32 = 0.6;
/// Where the wall turns more than this at once (the cosine of the turn) the
/// front ends: what is past it is a side of the house.
const A_CORNER: f32 = 0.5;
/// Where it turns less than this it is a curve, and one sees no edge.
const A_CURVE: f32 = 0.97;

/// A corner of the foot of a front.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Corner {
    foot: Vec2,
    /// How far along the front it is.
    along: f32,
    /// Out of the wall, as long as it takes to keep a moulding at its
    /// distance from both stretches that meet here.
    out: Vec2,
    /// Which way the wall looks just before and just after it.
    faces: (Vec2, Vec2),
}

/// A place on a front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Where on the plan the wall is.
    pub foot: Vec2,
    /// Where a metre out of the wall is, from there.
    pub out: Vec2,
    /// Which way the wall looks: a unit vector.
    pub faces: Vec2,
}

/// The foot of a front, from its left end to its right for who looks at it.
#[derive(Debug, Clone, PartialEq)]
pub struct FrontLine {
    corners: Vec<Corner>,
}

impl FrontLine {
    /// The line along an outline (counter-clockwise) from one point of it to
    /// another; nothing where the two are not on it, or where the wall
    /// between them turns a sharp corner.
    pub fn along(outline: &[Vec2], from: Vec2, to: Vec2) -> Option<Self> {
        let edge_of = |point: Vec2| {
            (0..outline.len())
                .map(|index| {
                    let (a, b) = (outline[index], outline[(index + 1) % outline.len()]);
                    (index, crate::shape::distance_to_segment(point, a, b))
                })
                .min_by(|one, other| one.1.total_cmp(&other.1))
                .filter(|(_, off)| *off < A_HAND)
                .map(|(index, _)| index)
        };
        let (first, last) = (edge_of(from)?, edge_of(to)?);
        let mut points = vec![from];
        let mut index = first;
        while index != last {
            index = (index + 1) % outline.len();
            points.push(outline[index]);
            if points.len() > outline.len() + 1 {
                return None;
            }
        }
        points.push(to);
        // An end written a hand past the corner of the house is meant to be
        // at the corner.
        let strays = |a: Vec2, corner: Vec2, b: Vec2| {
            let (before, after) = (corner - a, b - corner);
            a.distance(corner) < A_HAND
                && before.normalize_or_zero().dot(after.normalize_or_zero()) < A_CORNER
        };
        if let [one, corner, next, ..] = points[..]
            && strays(one, corner, next)
        {
            points.remove(0);
        }
        if let [.., next, corner, last] = points[..]
            && strays(last, corner, next)
        {
            points.pop();
        }
        Self::through(&points)
    }

    /// The line through some points.
    pub fn through(points: &[Vec2]) -> Option<Self> {
        let mut line: Vec<Vec2> = Vec::with_capacity(points.len());
        for point in points {
            if line.last().is_none_or(|last| last.distance(*point) > SAME) {
                line.push(*point);
            }
        }
        let ways: Vec<Vec2> = line
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).normalize_or_zero())
            .collect();
        let (one, other) = (*ways.first()?, *ways.last()?);
        let sharp = |pair: &[Vec2]| pair[0].dot(pair[1]) < A_CORNER;
        if ways.windows(2).any(sharp) || !line.iter().all(|point| point.is_finite()) {
            return None;
        }
        // Out of the wall is on the right of who walks along it.
        let out = |way: Vec2| Vec2::new(way.y, -way.x);
        let mut walked = 0.0;
        let corners = line
            .iter()
            .enumerate()
            .map(|(index, point)| {
                if index > 0 {
                    walked += line[index - 1].distance(*point);
                }
                let before = index.checked_sub(1).map_or(one, |back| ways[back]);
                let after = ways.get(index).copied().unwrap_or(other);
                let middle = (out(before) + out(after)).normalize_or(out(after));
                let long = 1.0 / middle.dot(out(after)).max(0.5);
                let faces = if before.dot(after) > A_CURVE {
                    (middle, middle)
                } else {
                    (out(before), out(after))
                };
                Corner {
                    foot: *point,
                    along: walked,
                    out: middle * long,
                    faces,
                }
            })
            .collect();
        Some(Self { corners })
    }

    /// How long the front is, along the wall.
    pub fn length(&self) -> f32 {
        self.corners.last().map_or(0.0, |corner| corner.along)
    }

    /// How far along the front each corner of it is.
    pub fn breaks(&self) -> impl Iterator<Item = f32> {
        self.corners.iter().map(|corner| corner.along)
    }

    /// Where a metre of the front is. Before the start and past the end the
    /// line goes on straight. On an edge it is on the stretch that `towards`
    /// (another metre) is on.
    pub fn at(&self, along: f32, towards: f32) -> Spot {
        let seat = f32::midpoint(along, towards);
        let next = self
            .corners
            .iter()
            .position(|corner| corner.along >= seat)
            .unwrap_or(self.corners.len() - 1)
            .max(1);
        let (a, b) = (self.corners[next - 1], self.corners[next]);
        let share = (along - a.along) / (b.along - a.along);
        let within = share.clamp(0.0, 1.0);
        Spot {
            foot: a.foot.lerp(b.foot, share),
            out: a.out.lerp(b.out, within),
            faces: a.faces.1.lerp(b.faces.0, within).normalize_or(a.faces.1),
        }
    }

    /// Whether a point of the wall is on this front.
    pub fn holds(&self, point: Vec2) -> bool {
        self.corners.windows(2).any(|pair| {
            crate::shape::distance_to_segment(point, pair[0].foot, pair[1].foot) < ON_IT
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quarter of a round tower of ten metres' radius, seen from outside:
    /// from its east side round to the north, in chords of nine degrees.
    fn quarter() -> Vec<Vec2> {
        (0..=10_u8)
            .map(|step| {
                let turn = core::f32::consts::FRAC_PI_2 * f32::from(step) / 10.0;
                {
                    let (sin, cos) = crate::math::sin_cos(turn);
                    Vec2::new(10.0 * cos, 10.0 * sin)
                }
            })
            .collect()
    }

    #[test]
    fn a_round_front_is_as_long_as_its_curve_and_looks_away_from_its_middle() {
        let line = FrontLine::through(&quarter()).expect("a line");
        let round = core::f32::consts::FRAC_PI_2 * 10.0;
        assert!((line.length() - round).abs() < 0.05, "{}", line.length());
        let mut metre = 0.0;
        while metre <= line.length() {
            let spot = line.at(metre, metre);
            let away = spot.foot.normalize();
            assert!((9.95..=10.001).contains(&spot.foot.length()), "{spot:?}");
            // Within a chord the look turns from one end of it to the other;
            // at the two ends of the front, where nothing says how the curve
            // goes on, it is that of the last chord: half a chord off.
            let on_the_last = metre < 1.6 || metre > line.length() - 1.6;
            let least = if on_the_last { 0.9969 } else { 0.9999 };
            assert!(away.dot(spot.faces) > least, "at {metre}: {spot:?}");
            assert!((0.99..=1.02).contains(&spot.out.length()));
            metre += 0.25;
        }
    }

    #[test]
    fn a_line_is_found_on_the_outline_and_not_round_a_sharp_corner() {
        let mut outline = quarter();
        outline.extend([Vec2::new(0.0, 4.0), Vec2::new(4.0, 0.0)]);
        let (from, to) = (outline[0], outline[10]);
        let line = FrontLine::along(&outline, from, to).expect("a line");
        assert_eq!(line.breaks().count(), 11);
        assert!(line.holds(outline[4]) && !line.holds(Vec2::new(4.0, 0.0)));
        // From the middle of one chord to the middle of another.
        let part = FrontLine::along(&outline, line.at(2.0, 2.0).foot, line.at(9.0, 9.0).foot)
            .expect("a part");
        assert!((part.length() - 7.0).abs() < 1e-3, "{}", part.length());
        // On over the corner with the flat side.
        assert!(FrontLine::along(&outline, line.at(9.0, 9.0).foot, outline[11]).is_none());
        // A hand past the corner: it ends at the corner.
        let past = outline[10] + (outline[11] - outline[10]).normalize() * 0.2;
        let ends = FrontLine::along(&outline, from, past).expect("a line");
        assert!((ends.length() - line.length()).abs() < 1e-3);
        // Off the wall altogether.
        assert!(FrontLine::along(&outline, Vec2::ZERO, to).is_none());
    }

    #[test]
    fn past_its_ends_a_front_goes_on_straight() {
        let line = FrontLine::through(&[Vec2::ZERO, Vec2::new(4.0, 0.0), Vec2::new(8.0, 0.0)])
            .expect("a line");
        for (metre, foot) in [(-1.0, -1.0), (9.0, 9.0)] {
            let spot = line.at(metre, metre);
            assert_eq!(spot.foot, Vec2::new(foot, 0.0));
            assert_eq!((spot.out, spot.faces), (Vec2::NEG_Y, Vec2::NEG_Y));
        }
        assert!(FrontLine::through(&[Vec2::ZERO]).is_none());
    }

    #[test]
    fn the_house_at_the_corner_of_two_streets_has_an_edge_and_no_gap_in_it() {
        // Two streets that meet at 45 degrees.
        let line = FrontLine::through(&[Vec2::ZERO, Vec2::new(5.0, 0.0), Vec2::new(9.0, 4.0)])
            .expect("a line");
        let (before, after) = (line.at(5.0, 4.0), line.at(5.0, 6.0));
        assert_eq!((before.foot, before.out), (after.foot, after.out));
        assert_eq!(before.faces, Vec2::NEG_Y);
        assert!((after.faces - Vec2::new(1.0, -1.0).normalize()).length() < 1e-5);
        // A metre out of the corner is a metre from both walls.
        for faces in [before.faces, after.faces] {
            assert!((before.out.dot(faces) - 1.0).abs() < 1e-5);
        }
    }
}
