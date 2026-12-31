//! The steps of a stair the map draws as a line: how many, how high, how
//! deep, laid on the ground it climbs.
//!
//! A map says where a stair goes and, at best, how wide it is and how many
//! steps it has; the ground says how much it climbs. So its steps are all
//! as high as one another, and each begins where the ground has come up to
//! the top of the one below: where the slope is steep they are close, where
//! it is gentle they are deep, and nowhere does the ground come up through
//! them. Their number, when nobody counted them, is what makes each about
//! [`RISER`] high: an estimate, and a stair that is drawn is one that is
//! climbed.
//!
//! Where the ground does not slope but jumps, a stair built against a wall
//! (from a quay up to the street), nothing tells where each step is: they
//! are spread evenly from the foot of the stair to the wall.

use glam::Vec2;

use super::{Floor, FloorError, NARROWEST_TREAD, Under, Walkway};
use crate::city::Colour;
use crate::math::right_of;
use crate::matter::Matter;
use crate::shape::Polyline;
use crate::walk::STEP_RISE;

/// How high a step is that nobody measured, in metres.
pub const RISER: f32 = 0.16;
/// The lowest and the highest a counted step may be, for the count to be
/// believed: the ground of a map is calmer than the real one.
pub const RISERS: (f32, f32) = (0.09, 0.2);
/// How far over the ground at its back a board let into a lawn is, in metres.
const PROUD: f32 = 0.03;
/// A stair that climbs less than this, in metres, is drawn as the slope it
/// is: a step or two nobody would see, or the ground of the map does not
/// show what it climbs (it goes down under the street).
pub const LEAST_CLIMB: f32 = 0.24;
/// How far apart the ground is looked at along a stair, in metres.
const LOOK: f32 = 0.05;

/// A stair as the map tells it.
#[derive(Debug, Clone, Copy)]
pub struct Ascent<'a> {
    /// Its middle line, from either end.
    pub line: &'a Polyline,
    /// How wide it is.
    pub width: f32,
    /// How many steps somebody counted.
    pub count: Option<u8>,
    /// How much of the ground shows between a step and the next, where the
    /// ground leaves the room: none, where the steps are whole.
    pub gap: f32,
    /// What it is made of.
    pub matter: Matter,
    /// Its colour.
    pub tone: Colour,
}

/// The middle line of a stair with its two sides, which turn the corners
/// with it: a place on it is so many metres from its lower end.
struct Path {
    middle: Vec<Vec2>,
    left: Vec<Vec2>,
    right: Vec<Vec2>,
    /// How far each corner is from the start.
    reached: Vec<f32>,
}

impl Path {
    fn new(points: Vec<Vec2>, half: f32) -> Self {
        let way = |index: usize| {
            let (from, to) = (points.get(index)?, points.get(index + 1)?);
            (*to - *from).try_normalize()
        };
        let mut reached = vec![0.0];
        for pair in points.windows(2) {
            let last = reached.last().copied().unwrap_or(0.0);
            reached.push(last + pair[0].distance(pair[1]));
        }
        let aside = |hand: f32| -> Vec<Vec2> {
            (0..points.len())
                .map(|index| {
                    let before = index.checked_sub(1).and_then(way);
                    let after = way(index);
                    let (one, two) = match (before, after) {
                        (Some(one), Some(two)) => (one, two),
                        (Some(only), None) | (None, Some(only)) => (only, only),
                        (None, None) => (Vec2::X, Vec2::X),
                    };
                    let out = (right_of(one) + right_of(two)).normalize_or(right_of(two));
                    // Both sides keep their distance round a corner, up to
                    // a corner so sharp that its point would run away.
                    let longer = 1.0 / out.dot(right_of(two)).max(0.6);
                    points[index] + out * (half * hand * longer)
                })
                .collect()
        };
        Self {
            left: aside(-1.0),
            right: aside(1.0),
            reached,
            middle: points,
        }
    }

    fn length(&self) -> f32 {
        self.reached.last().copied().unwrap_or(0.0)
    }

    /// A place on one of the three lines, so many metres along the middle.
    fn on(&self, line: &[Vec2], at: f32) -> Vec2 {
        for (index, pair) in self.reached.windows(2).enumerate() {
            if at <= pair[1] || index + 2 == self.reached.len() {
                let long = (pair[1] - pair[0]).max(1e-6);
                let share = ((at - pair[0]) / long).clamp(0.0, 1.0);
                return line[index].lerp(line[index + 1], share);
            }
        }
        line.first().copied().unwrap_or(Vec2::ZERO)
    }

    /// The outline of what lies between two places.
    fn between(&self, from: f32, to: f32) -> Vec<Vec2> {
        let along = |line: &[Vec2]| -> Vec<Vec2> {
            let mut points = vec![self.on(line, from)];
            let turned = self.reached.iter().enumerate();
            points.extend(
                turned
                    .filter(|(_, at)| **at > from + 0.01 && **at < to - 0.01)
                    .map(|(index, _)| line[index]),
            );
            points.push(self.on(line, to));
            points
        };
        let mut outline = along(&self.right);
        outline.extend(along(&self.left).into_iter().rev());
        outline
    }
}

/// How many steps climb `rise`: as many as somebody counted, if they are
/// steps of a stair, else as many as make each about [`RISER`] high. Boards
/// let into a lawn can climb as little as the lawn does.
fn steps_of(rise: f32, ascent: &Ascent) -> u8 {
    let lowest = if ascent.gap > 0.0 { 0.0 } else { RISERS.0 };
    let counted = ascent.count.filter(|count| {
        let each = rise / f32::from((*count).max(1));
        (lowest..=RISERS.1).contains(&each)
    });
    counted.unwrap_or_else(|| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "between one and two hundred"
        )]
        let steps = (rise / RISER).round().clamp(1.0, 200.0) as u8;
        steps
    })
}

/// The last step of a stair against a wall is this much over the ground
/// behind the wall, in metres: two surfaces at one height would flicker.
const OVER: f32 = 0.01;

/// A wall a stair goes up against.
#[derive(Debug, Clone, Copy)]
struct Cliff {
    /// The ground at the foot of the stair and behind the wall.
    low: f32,
    high: f32,
    /// Where the stair reaches the wall with one of its sides, and where all
    /// of it is behind it.
    from: f32,
    to: f32,
}

impl Cliff {
    /// The wall across a path, if the ground is level up to a jump no leg
    /// climbs.
    fn on(
        path: &Path,
        climbed: &[(f32, f32)],
        across: &dyn Fn(f32) -> [f32; 3],
        start: f32,
    ) -> Option<Self> {
        let jump = climbed
            .windows(2)
            .find(|pair| pair[1].1 - pair[0].1 > STEP_RISE)?;
        if jump[0].1 - start > LEAST_CLIMB {
            return None;
        }
        let from = jump[1].0;
        let behind = |at: f32| across(at).into_iter().fold(f32::INFINITY, f32::min);
        let whole = climbed
            .iter()
            .find(|(at, _)| *at >= from && behind(*at) > jump[0].1 + STEP_RISE);
        let to = whole.map_or(path.length(), |(at, _)| *at);
        let high = across(to).into_iter().fold(jump[1].1, f32::max);
        Some(Self {
            low: start,
            high,
            from,
            to,
        })
    }

    /// The steps against it, all as deep as one another; their heights are
    /// measured from `level`, the ground at `at`.
    fn climbed_by(
        self,
        ascent: &Ascent,
        path: &Path,
        (at, level): (Vec2, f32),
    ) -> Result<Walkway, FloorError> {
        let rise = self.high + OVER - self.low;
        let steps = steps_of(rise, ascent);
        let (riser, tread) = (rise / f32::from(steps), self.from / f32::from(steps));
        if tread < NARROWEST_TREAD {
            return Err(FloorError::TooHigh(riser));
        }
        let mut floors = Vec::with_capacity(usize::from(steps));
        for step in 0..steps {
            let from = tread * f32::from(step);
            let to = if step + 1 == steps {
                self.to
            } else {
                from + tread
            };
            let height = self.low + riser * f32::from(step + 1);
            let outline = path.between(from, to);
            let floor = Floor::new(outline, height - level, Under::Solid, ascent.matter)?;
            floors.push(floor.toned(ascent.tone));
        }
        Ok(Walkway {
            at,
            floors,
            rails: Vec::new(),
        })
    }
}

impl Walkway {
    /// The steps of a stair on the ground it climbs, `ground` metres above
    /// the sea at a point of the plan. Refused where the ground does not
    /// climb, or climbs more steeply than steps do.
    pub fn climbing(ascent: &Ascent, ground: &dyn Fn(Vec2) -> f32) -> Result<Self, FloorError> {
        let mut points = ascent.line.points().to_vec();
        let (first, last) = (points.first().copied(), points.last().copied());
        let (Some(first), Some(last)) = (first, last) else {
            return Err(FloorError::Steps);
        };
        if ground(first) > ground(last) {
            points.reverse();
        }
        let path = Path::new(points, ascent.width * 0.5);
        // The highest the ground is across the stair, from its foot to each
        // place: a step is never under it.
        let across = |at: f32| {
            let lines = [&path.middle, &path.left, &path.right];
            lines.map(|line| ground(path.on(line, at)))
        };
        let start = across(0.0).into_iter().fold(f32::NEG_INFINITY, f32::max);
        let looks = (path.length() / LOOK).ceil().max(1.0);
        let mut climbed = Vec::new();
        let (mut look, mut highest) = (0.0, start);
        while look <= looks {
            let at = path.length() * look / looks;
            highest = across(at).into_iter().fold(highest, f32::max);
            climbed.push((at, highest));
            look += 1.0;
        }
        if let Some(flight) = Cliff::on(&path, &climbed, &across, start) {
            return flight.climbed_by(ascent, &path, (first, ground(first)));
        }
        let rise = highest - start;
        if rise.is_nan() || rise < LEAST_CLIMB {
            return Err(FloorError::Steps);
        }
        let steps = steps_of(rise, ascent);
        let riser = rise / f32::from(steps);
        // Where the ground falls across the stair, its first step is higher
        // in the middle than the others: one still has to climb it.
        if start - ground(path.on(&path.middle, 0.0)) + riser > STEP_RISE {
            return Err(FloorError::TooHigh(riser));
        }
        // Where each riser is: the last place where the ground has not come
        // up over the step below, and at least a tread before the next one.
        let mut risers: Vec<f32> = (0..steps)
            .map(|step| {
                let level = start + riser * f32::from(step) + 1e-4;
                let under = climbed.iter().take_while(|(_, height)| *height <= level);
                let last = under.last().map_or(0.0, |(at, _)| *at);
                if step == 0 { 0.0 } else { last }
            })
            .collect();
        let mut next = path.length();
        for at in risers.iter_mut().rev() {
            *at = at.min(next - NARROWEST_TREAD);
            next = *at;
        }
        if risers.first().is_none_or(|first| *first < -1e-3) {
            return Err(FloorError::TooHigh(riser));
        }
        let level = ground(first);
        let mut floors = Vec::with_capacity(risers.len());
        for (index, from) in risers.iter().enumerate() {
            let to = risers.get(index + 1).copied().unwrap_or(path.length());
            let height = if ascent.gap > 0.0 {
                // Boards let into a lawn: each lies on the grass at its back.
                ground(path.on(&path.middle, to)) + PROUD
            } else {
                start + riser * (index as f32 + 1.0)
            };
            let after = from + ascent.gap;
            let from = if to - after >= NARROWEST_TREAD {
                after
            } else {
                *from
            };
            let outline = path.between(from, to);
            let floor = Floor::new(outline, height - level, Under::Solid, ascent.matter)?;
            floors.push(floor.toned(ascent.tone));
        }
        Ok(Self {
            at: first,
            floors,
            rails: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Rail;
    use super::*;

    const TONE: Colour = Colour([200, 196, 188]);

    fn climbing(
        points: &[(f32, f32)],
        count: Option<u8>,
        ground: &dyn Fn(Vec2) -> f32,
    ) -> Result<Walkway, FloorError> {
        let line = Polyline::new(points.iter().map(|&(x, y)| Vec2::new(x, y))).expect("a line");
        let ascent = Ascent {
            line: &line,
            width: 2.4,
            count,
            gap: 0.0,
            matter: Matter::Paving,
            tone: TONE,
        };
        Walkway::climbing(&ascent, ground)
    }

    #[test]
    fn between_two_boards_the_ground_shows_where_there_is_room() {
        let line = Polyline::new([Vec2::ZERO, Vec2::new(10.0, 0.0)]).expect("a line");
        let slope = |at: Vec2| at.x.clamp(0.0, 10.0) * 0.2;
        let ascent = Ascent {
            line: &line,
            width: 1.6,
            count: None,
            gap: 0.12,
            matter: Matter::Iron,
            tone: TONE,
        };
        let stair = Walkway::climbing(&ascent, &slope).expect("a stair");
        // As many as were counted, though each climbs seven centimetres.
        let many = Ascent {
            count: Some(28),
            ..ascent
        };
        let many = Walkway::climbing(&many, &slope).expect("a stair");
        assert_eq!(many.floors().len(), 28);
        let whole = Walkway::climbing(&Ascent { gap: 0.0, ..ascent }, &slope).expect("a stair");
        assert_eq!(stair.floors().len(), whole.floors().len());
        for (board, step) in stair.floors().iter().zip(whole.floors()) {
            // On the ground at its back, and shorter by the gap at its front.
            let corners = board.outline().points().iter();
            let back = corners.map(|corner| slope(*corner)).fold(0.0, f32::max);
            assert!((board.height() - back - PROUD).abs() < 1e-4);
            assert!((board.height() - step.height()).abs() < 0.06);
            let less = (step.outline().area() - board.outline().area()) / 1.6;
            assert!((less - 0.12).abs() < 1e-3, "{less}");
        }
    }

    #[test]
    fn a_railing_stands_on_the_steps_it_goes_along_and_ends_where_they_do() {
        let slope = |at: Vec2| at.x.clamp(0.0, 10.0) * 0.4;
        let mut stair = climbing(&[(0.0, 0.0), (10.0, 0.0)], None, &slope).expect("a stair");
        let line =
            |y: f32| Polyline::new([Vec2::new(-3.0, y), Vec2::new(14.0, y)]).expect("a line");
        assert!(!stair.railed(&line(3.0)) && stair.rails().is_empty());
        assert!(stair.railed(&line(1.1)));
        let [Rail { posts, look: None }] = stair.rails() else {
            panic!("one railing, not {}", stair.rails().len());
        };
        assert!(posts.len() >= 9);
        for (at, height) in posts {
            assert!((-0.01..=10.01).contains(&at.x), "{at}");
            let on = stair.floors().iter();
            let own = on
                .filter(|floor| floor.outline().contains(*at))
                .map(Floor::height)
                .fold(0.0, f32::max);
            assert!((height - own).abs() < 1e-5);
        }
        assert!(posts.windows(2).all(|pair| pair[1].1 >= pair[0].1));
    }

    /// The tops of the steps above the sea, from the lowest.
    fn tops(walkway: &Walkway, ground: &dyn Fn(Vec2) -> f32) -> Vec<f32> {
        let level = ground(walkway.at());
        let floors = walkway.floors().iter();
        floors.map(|floor| floor.height() + level).collect()
    }

    #[test]
    fn the_steps_of_a_stair_are_alike_and_lie_on_the_ground_they_climb() {
        // Three metres up over ten, level before and after.
        let ground = |at: Vec2| 1.0 + (at.y.clamp(0.0, 10.0)) * 0.3;
        for points in [[(0.0, 0.0), (0.0, 10.0)], [(0.0, 10.0), (0.0, 0.0)]] {
            let stair = climbing(&points, None, &ground).expect("a stair");
            let tops = tops(&stair, &ground);
            assert_eq!(
                tops.len(),
                19,
                "three metres in steps of sixteen centimetres"
            );
            let mut feet = 1.0;
            for top in &tops {
                assert!((top - feet - 3.0 / 19.0).abs() < 1e-3, "{top} after {feet}");
                feet = *top;
            }
            assert!((feet - 4.0).abs() < 1e-3);
            for floor in stair.floors() {
                // The ground is never over a step, nor more than a riser under it.
                let level = ground(stair.at()) + floor.height();
                for corner in floor.outline().points() {
                    let under = level - ground(*corner);
                    assert!((-2e-3..=3.0 / 19.0 + 0.03).contains(&under), "{under}");
                }
                assert_eq!((floor.tone(), floor.under()), (TONE, Under::Solid));
            }
        }
    }

    #[test]
    fn steps_somebody_counted_are_that_many_unless_nobody_could_climb_them() {
        let ground = |at: Vec2| at.y * 0.3;
        let points = [(0.0, 0.0), (0.0, 10.0)];
        let counted = |count| climbing(&points, Some(count), &ground).map(|s| s.floors().len());
        assert_eq!(counted(22), Ok(22));
        assert_eq!(counted(16), Ok(16));
        // Two steps of a metre and a half: the ground is not what was counted.
        assert_eq!(counted(2), Ok(19));
        assert_eq!(counted(90), Ok(19));
    }

    #[test]
    fn a_stair_against_a_wall_has_even_steps_from_its_foot_to_the_wall() {
        // A quay half a metre above the sea, and at 8 m the street, at four.
        let ground = |at: Vec2| if at.y + at.x * 0.2 > 8.0 { 4.0 } else { 0.5 };
        for points in [[(0.0, 0.0), (0.0, 10.0)], [(0.0, 10.0), (0.0, 0.0)]] {
            let stair = climbing(&points, Some(20), &ground).expect("a stair");
            let tops = tops(&stair, &ground);
            assert_eq!(tops.len(), 20);
            let mut feet = 0.5;
            for top in &tops {
                assert!(
                    (top - feet - 3.51 / 20.0).abs() < 1e-3,
                    "{top} after {feet}"
                );
                feet = *top;
            }
            // As deep as one another, the last as far as the street reaches.
            let deep = |floor: &Floor| floor.outline().bounds().size().y;
            let first = deep(&stair.floors()[0]);
            assert!((first - 7.8 / 20.0).abs() < 0.01, "{first}");
            let last = stair.floors().last().expect("a step");
            for corner in last
                .outline()
                .points()
                .iter()
                .filter(|corner| corner.y > 7.9)
            {
                assert!((ground(*corner) - 4.0).abs() < 1e-6, "{corner}");
            }
            assert!((feet - 4.01).abs() < 1e-3, "a hair over the street");
        }
        // Too short for its steps: nobody climbs it.
        let short = |at: Vec2| if at.y > 2.0 { 4.0 } else { 0.5 };
        assert!(climbing(&[(0.0, 0.0), (0.0, 10.0)], Some(20), &short).is_err());
    }

    #[test]
    fn a_stair_turns_its_corners_and_every_step_is_whole() {
        let ground = |at: Vec2| (at.y.min(9.0) + (at.x - 4.0).max(0.0)) * 0.25;
        let points = [(0.0, 0.0), (0.0, 5.0), (4.0, 9.0), (10.0, 9.0)];
        let stair = climbing(&points, None, &ground).expect("a stair");
        let line = Polyline::new(points.map(|(x, y)| Vec2::new(x, y))).expect("a line");
        // Wherever one is on its middle line there is a step, one riser at
        // most above the one before.
        let (mut at, mut feet) = (0.05, 0.0);
        while at < line.length() - 0.05 {
            let (place, _) = line.point_at(at);
            let under = stair.floors().iter().filter(|floor| floor.covers(place));
            let top = under.map(Floor::height).fold(f32::NEG_INFINITY, f32::max);
            assert!(top.is_finite(), "no step {at} m along");
            assert!(
                top - feet < STEP_RISE - 0.05 && top >= feet - 1e-4,
                "{at} m along"
            );
            feet = top;
            at += 0.1;
        }
    }

    #[test]
    fn where_the_ground_does_not_climb_or_climbs_like_a_wall_there_are_no_steps() {
        let points = [(0.0, 0.0), (0.0, 10.0)];
        assert!(climbing(&points, Some(20), &|_| 3.0).is_err());
        assert!(climbing(&points, None, &|at| at.y * 0.02).is_err());
        // Eight metres in one: treads of two centimetres.
        let cliff = |at: Vec2| if at.y > 1.0 { 8.0 } else { 0.0 };
        assert!(climbing(&points, None, &cliff).is_err());
        // Nor where it falls so much across the stair that nobody would get
        // on its first step.
        assert!(climbing(&points, None, &|at| at.y * 0.2 + at.x * 0.2).is_err());
        // Across the stair the ground slopes a little: no step is under it.
        let aslant = |at: Vec2| at.y * 0.2 + at.x * 0.1;
        let stair = climbing(&points, None, &aslant).expect("a stair");
        let level = aslant(stair.at());
        for floor in stair.floors() {
            for corner in floor.outline().points() {
                assert!(level + floor.height() >= aslant(*corner) - 2e-3);
            }
        }
    }
}
