//! What opens in the walls of a palace one by one. The rows of
//! [`SideRow`](super::SideRow) say what every wall has at an even pitch;
//! here somebody looked at one wall and wrote what is there: the polifora
//! of the hall on the flank of the Arengo, the bifora under the merlons of
//! its tower, a slit, a doorway at the top of a stair.
//!
//! A wall is named by where it looks. Distances run along it from its left
//! end for who looks at it, heights rise from the floor of the portico, as
//! on the front.

use glam::Vec2;

use super::{FACING, FrontError, Polifora, Trim, wall_looking};
use crate::shape::Polygon;

/// The most walls somebody can describe one by one.
pub const MOST_WALLS: usize = 8;
/// The most openings of each kind in one wall.
pub const MOST_IN_A_WALL: usize = 24;
/// The narrowest and the widest single opening, in metres.
pub const SINGLE: (f32, f32) = (0.15, 6.0);
/// The narrowest and the widest flight of steps against a wall, in metres.
pub const FLIGHT_WIDTH: (f32, f32) = (0.6, 6.0);
/// The highest landing of such a flight above the ground.
pub const HIGHEST_LANDING: f32 = 12.0;
/// How near an end of its wall an opening may come.
const FROM_THE_END: f32 = 0.2;
/// The lowest sill of a window in a wall that stands on the ground, above
/// the floor of the portico.
pub(super) const LOWEST: f32 = 0.3;
/// The top of a wall nobody measured: as high as any wall goes.
pub(super) const HIGHEST: f32 = 60.0;

/// A single opening that ends in a half circle as wide as it is: a slit,
/// a window, a doorway.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arched {
    /// Its middle, as a distance along the wall from its left end.
    pub axis: f32,
    /// Where it starts.
    pub sill: f32,
    /// The top of its round head.
    pub head: f32,
    /// How wide it is.
    pub width: f32,
    /// What one sees in it.
    pub filling: Filling,
}

/// What one sees in a single opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filling {
    /// Glass, in the dark of the room.
    Glass,
    /// A blind drawn down, of the colour of those of the front.
    Blind,
    /// Nothing: one walks through (no sill of stone, no glass near the face).
    Doorway,
}

impl Arched {
    /// From where to where it runs along the wall.
    pub fn span(&self) -> (f32, f32) {
        (self.axis - self.width * 0.5, self.axis + self.width * 0.5)
    }

    /// Whether its measures make an opening under a round head.
    fn is_an_opening(&self) -> bool {
        self.axis.is_finite()
            && self.sill.is_finite()
            && (SINGLE.0..=SINGLE.1).contains(&self.width)
            && self.head >= self.sill + self.width * 0.5 + 0.05
            && self.head <= self.sill + 30.0
    }
}

/// A flight of steps built against a wall, outside it: it climbs along
/// the wall from the ground to a landing in front of a door.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    /// Where its first step is, as a distance along the wall from its left end.
    pub from: f32,
    /// Where its landing ends: the flight climbs from `from` towards here.
    pub to: f32,
    /// How high the landing is, above the floor of the portico.
    pub top: f32,
    /// How far it stands out of the wall.
    pub width: f32,
    /// The flight below it, when it starts from a landing at the corner of
    /// the building instead of from the ground.
    pub corner: Option<CornerFlight>,
    /// What stands on it, hangs on it and opens under it.
    pub trim: Trim,
}

/// The lower flight of a stair that turns the corner of its building: it
/// climbs along the front, before it, from the floor of the portico (or the
/// terrace level with it) to a landing at the corner, as wide as the two
/// flights that meet there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerFlight {
    /// How long it is, along the front, from its foot to the corner.
    pub run: f32,
    /// How high the landing at the corner is, above the floor of the portico.
    pub top: f32,
    /// How far it stands out of the front.
    pub width: f32,
}

impl CornerFlight {
    /// Whether one can climb it to a landing lower than `top`.
    fn climbs(&self, top: f32) -> bool {
        (FLIGHT_WIDTH.0..=FLIGHT_WIDTH.1).contains(&self.width)
            && self.top >= 0.2
            && self.top < top
            && (self.top..=20.0).contains(&self.run)
    }
}

impl Flight {
    /// From where to where it runs along the wall, left to right.
    pub fn span(&self) -> (f32, f32) {
        (self.from.min(self.to), self.from.max(self.to))
    }

    /// Whether its measures make steps one can climb: `drop` is how far
    /// the ground is below the floor of the portico.
    fn climbs(&self, drop: f32) -> bool {
        let (from, to) = self.span();
        let rise = self.top + drop;
        let landing = self
            .corner
            .map(|corner| (corner.width, self.width, corner.top));
        (FLIGHT_WIDTH.0..=FLIGHT_WIDTH.1).contains(&self.width)
            && (0.3..=HIGHEST_LANDING).contains(&rise)
            && self.corner.is_none_or(|corner| corner.climbs(self.top))
            // No steeper than a step as high as it is deep, landing aside.
            && to - from >= rise + 1.0
            && self.trim.fits(landing, drop, &|x| self.steps_at(x))
    }
}

/// What somebody saw in one wall.
#[derive(Debug, Clone, PartialEq)]
pub struct SideWall {
    /// Where the wall looks.
    pub towards: Vec2,
    /// Its windows of several lights.
    pub polifore: Vec<Polifora>,
    /// Its single openings.
    pub arched: Vec<Arched>,
    /// The flight of steps built against it, when it has one.
    pub stair: Option<Flight>,
}

/// The openings of a stretch of wall, measured from where the stretch starts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Openings {
    /// Windows of several lights.
    pub polifore: Vec<Polifora>,
    /// Single openings.
    pub arched: Vec<Arched>,
    /// The flight of steps built against the stretch.
    pub stair: Option<Flight>,
}

impl Openings {
    /// Whether nothing opens there, and nothing is built against it.
    pub fn is_empty(&self) -> bool {
        self.polifore.is_empty() && self.arched.is_empty() && self.stair.is_none()
    }

    /// The box of every opening: along the stretch, and up.
    pub fn boxes(&self) -> impl Iterator<Item = ((f32, f32), (f32, f32))> + '_ {
        let polifore = self
            .polifore
            .iter()
            .map(|window| (window.span(), (window.sill, window.top())));
        let arched = self
            .arched
            .iter()
            .map(|opening| (opening.span(), (opening.sill, opening.head)));
        polifore.chain(arched)
    }
}

/// A described wall, fitted to the outline of its building.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Fitted {
    from: Vec2,
    to: Vec2,
    wall: SideWall,
}

impl Fitted {
    /// What of this wall opens in a stretch that starts at `from` and runs
    /// `length` metres `along`; nothing, if the stretch is not on this wall.
    pub(super) fn along(&self, from: Vec2, along: Vec2, length: f32) -> Openings {
        let Some(mine) = (self.to - self.from).try_normalize() else {
            return Openings::default();
        };
        let across = Vec2::new(mine.y, -mine.x);
        if mine.dot(along) < 0.99 || (from - self.from).dot(across).abs() > 0.3 {
            return Openings::default();
        }
        let offset = (from - self.from).dot(mine);
        let inside = |(low, high): (f32, f32)| low >= offset + 0.1 && high <= offset + length - 0.1;
        // A flight may start at one corner and end at the other.
        let against =
            |(low, high): (f32, f32)| low >= offset - 0.01 && high <= offset + length + 0.01;
        Openings {
            stair: self
                .wall
                .stair
                .filter(|flight| against(flight.span()))
                .map(|flight| Flight {
                    from: flight.from - offset,
                    to: flight.to - offset,
                    trim: Trim {
                        arch: flight.trim.arch.map(|arch| arch.from_further(offset)),
                        ..flight.trim
                    },
                    ..flight
                }),
            polifore: self
                .wall
                .polifore
                .iter()
                .filter(|window| inside(window.span()))
                .map(|window| Polifora {
                    axis: window.axis - offset,
                    ..*window
                })
                .collect(),
            arched: self
                .wall
                .arched
                .iter()
                .filter(|opening| inside(opening.span()))
                .map(|opening| Arched {
                    axis: opening.axis - offset,
                    ..*opening
                })
                .collect(),
        }
    }
}

/// Whether two boxes on a wall keep a hand apart.
fn apart(one: ((f32, f32), (f32, f32)), other: ((f32, f32), (f32, f32))) -> bool {
    one.0.1 + 0.1 <= other.0.0
        || other.0.1 + 0.1 <= one.0.0
        || one.1.1 <= other.1.0
        || other.1.1 <= one.1.0
}

/// Fits the described walls to `outline`: each must be a wall of the
/// building, none described twice, and every opening must stand in its
/// wall between the heights `low` and `high`, clear of the others. The
/// wall on the arcade (`arcade` says where it looks and where its cornice
/// is) opens only above that cornice, and no stair is built against it.
pub(super) fn fit(
    walls: &[SideWall],
    outline: &Polygon,
    arcade: Option<(Vec2, f32)>,
    (low, high): (f32, f32),
    drop: f32,
) -> Result<Vec<Fitted>, FrontError> {
    if walls.len() > MOST_WALLS {
        return Err(FrontError::Walls);
    }
    let mut fitted: Vec<Fitted> = Vec::with_capacity(walls.len());
    for wall in walls {
        let towards = wall.towards.try_normalize().ok_or(FrontError::Walls)?;
        let (from, to) = wall_looking(outline, towards).ok_or(FrontError::Walls)?;
        let length = from.distance(to);
        let twice = fitted
            .iter()
            .any(|other| other.wall.towards.dot(towards) > FACING);
        // Over an arcade the wall starts at its cornice, for doors too;
        // elsewhere a doorway may start at the ground.
        let (low, lowest_door) = match arcade.filter(|(front, _)| front.dot(towards) > FACING) {
            Some(_) if wall.stair.is_some() => return Err(FrontError::Walls),
            Some((_, cornice)) => (low.max(cornice), low.max(cornice)),
            None => (low, -drop),
        };
        if twice {
            return Err(FrontError::Walls);
        }
        let within = |((from, to), (_, top)): ((f32, f32), (f32, f32))| {
            from >= FROM_THE_END && to <= length - FROM_THE_END && top <= high
        };
        let openings = Openings {
            polifore: wall.polifore.clone(),
            arched: wall.arched.clone(),
            stair: None,
        };
        let climbs = |flight: Flight| {
            let (from, to) = flight.span();
            flight.climbs(drop) && from >= 0.0 && to <= length && flight.top <= high
        };
        if !wall.stair.is_none_or(climbs) {
            return Err(FrontError::Walls);
        }
        let boxes: Vec<_> = openings.boxes().collect();
        let clear = boxes.iter().enumerate().all(|(index, one)| {
            boxes
                .iter()
                .skip(index + 1)
                .all(|other| apart(*one, *other))
        });
        let stand = wall.arched.iter().all(|opening| {
            let lowest = match opening.filling {
                Filling::Doorway => lowest_door,
                Filling::Glass | Filling::Blind => low,
            };
            opening.is_an_opening() && opening.sill >= lowest
        });
        if wall.polifore.len() > MOST_IN_A_WALL
            || wall.arched.len() > MOST_IN_A_WALL
            || !wall
                .polifore
                .iter()
                .all(|window| window.is_a_window() && window.sill >= low)
            || !stand
            || !boxes.iter().all(|one| within(*one))
            || !clear
        {
            return Err(FrontError::Walls);
        }
        fitted.push(Fitted {
            from,
            to,
            wall: SideWall {
                towards,
                ..wall.clone()
            },
        });
    }
    Ok(fitted)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A palace 39 m by 16.9 m whose front looks south.
    fn palace() -> Polygon {
        Polygon::new([
            Vec2::new(0.0, 0.0),
            Vec2::new(39.0, 0.0),
            Vec2::new(39.0, 12.0),
            Vec2::new(39.0, 16.9),
            Vec2::new(0.0, 16.9),
        ])
        .expect("a rectangle is a polygon")
    }

    fn quadrifora(axis: f32) -> Polifora {
        Polifora {
            axis,
            lights: 4,
            pitch: 1.15,
            sill: 10.51,
            springing: 11.87,
            head: 12.37,
            blind: Some(0.12),
        }
    }

    fn slit(axis: f32, sill: f32) -> Arched {
        Arched {
            axis,
            sill,
            head: sill + 0.6,
            width: 0.3,
            filling: Filling::Glass,
        }
    }

    /// The east flank, with the window of the hall and a slit over it.
    fn flank() -> SideWall {
        SideWall {
            towards: Vec2::X,
            polifore: vec![quadrifora(8.6)],
            arched: vec![slit(8.6, 16.0)],
            stair: None,
        }
    }

    const SOUTH: Vec2 = Vec2::new(0.0, -1.0);

    #[test]
    fn a_wall_is_found_by_where_it_looks_and_measured_from_its_left_end() {
        let fitted =
            fit(&[flank()], &palace(), Some((SOUTH, 12.0)), (0.3, 20.9), 1.0).expect("it fits");
        // Who looks at the east flank has the front corner on the left: the
        // wall is the two stretches the map draws, 16.9 m in all.
        let wall = &fitted[0];
        assert!(wall.from.distance(Vec2::new(39.0, 0.0)) < 1e-4);
        assert!(wall.to.distance(Vec2::new(39.0, 16.9)) < 1e-4);
        // The first stretch, 12 m from the front corner, has both openings
        // where they were measured.
        let first = wall.along(Vec2::new(39.0, 0.0), Vec2::Y, 12.0);
        assert_eq!(first.polifore.len(), 1);
        assert!((first.polifore[0].axis - 8.6).abs() < 1e-4);
        assert_eq!(first.arched.len(), 1);
        // A stretch that starts 5 m on sees them 5 m nearer its start.
        let later = wall.along(Vec2::new(39.0, 5.0), Vec2::Y, 7.0);
        assert!((later.polifore[0].axis - 3.6).abs() < 1e-4);
        assert!((later.arched[0].axis - 3.6).abs() < 1e-4);
        // The second stretch has nothing, and neither has another wall,
        // nor the same line walked the other way.
        assert!(wall.along(Vec2::new(39.0, 12.0), Vec2::Y, 4.9).is_empty());
        assert!(wall.along(Vec2::new(0.0, 16.9), -Vec2::Y, 16.9).is_empty());
        assert!(wall.along(Vec2::new(39.0, 16.9), -Vec2::Y, 16.9).is_empty());
        // A flight of steps goes with the stretch it is built against, whole.
        let flight = Flight {
            from: 12.0,
            to: 0.0,
            top: 5.2,
            width: 3.1,
            corner: None,
            trim: Trim::default(),
        };
        let with_stair = SideWall {
            stair: Some(flight),
            ..flank()
        };
        let fitted = fit(
            &[with_stair],
            &palace(),
            Some((SOUTH, 12.0)),
            (0.3, 20.9),
            1.0,
        )
        .expect("fits");
        let first = fitted[0].along(Vec2::new(39.0, 0.0), Vec2::Y, 12.0);
        assert_eq!(first.stair, Some(flight));
        assert_eq!(flight.span(), (0.0, 12.0));
        let part = fitted[0].along(Vec2::new(39.0, 5.0), Vec2::Y, 7.0);
        assert_eq!(part.stair, None);
        // A stretch too short for the window leaves it out whole.
        let short = wall.along(Vec2::new(39.0, 0.0), Vec2::Y, 9.0);
        assert!(short.polifore.is_empty() && short.arched.len() == 1);
    }

    #[test]
    fn openings_that_do_not_stand_in_their_wall_are_refused() {
        let refused = |wall: SideWall| {
            fit(&[wall], &palace(), Some((SOUTH, 12.0)), (0.3, 20.9), 1.0) == Err(FrontError::Walls)
        };
        assert!(!refused(flank()));
        // No wall looks that way; the wall on the arcade opens only above
        // its cornice (here 12 m up: the polifora would start below it).
        let mut wall = flank();
        wall.towards = Vec2::new(1.0, 1.0);
        assert!(refused(wall));
        let mut wall = flank();
        wall.towards = SOUTH;
        assert!(refused(wall));
        // Out of the wall at an end, above its top, into one another.
        let mut wall = flank();
        wall.polifore = vec![quadrifora(15.0)];
        assert!(refused(wall));
        let mut wall = flank();
        wall.arched = vec![slit(8.6, 20.6)];
        assert!(refused(wall));
        let mut wall = flank();
        wall.arched = vec![slit(8.6, 12.0)];
        assert!(refused(wall));
        // A window on the ground; a doorway may start there.
        let mut wall = flank();
        wall.arched = vec![slit(3.0, 0.0)];
        assert!(refused(wall.clone()));
        wall.arched[0].filling = Filling::Doorway;
        assert!(!refused(wall));
        // A head lower than its half circle.
        let mut wall = flank();
        wall.arched = vec![Arched {
            width: 2.0,
            ..slit(3.0, 5.0)
        }];
        assert!(refused(wall));
        // The same wall described twice.
        assert_eq!(
            fit(
                &[flank(), flank()],
                &palace(),
                Some((SOUTH, 12.0)),
                (0.3, 20.9),
                1.0
            ),
            Err(FrontError::Walls)
        );
        // A flight of steps: against the wall from end to end, to a landing
        // no higher than a flight climbs, no steeper than its steps allow.
        let flight = Flight {
            from: 0.0,
            to: 12.0,
            top: 5.2,
            width: 3.1,
            corner: None,
            trim: Trim::default(),
        };
        let with = |flight: Flight| SideWall {
            stair: Some(flight),
            ..flank()
        };
        assert!(!refused(with(flight)));
        assert!(refused(with(Flight { to: 17.5, ..flight })));
        assert!(refused(with(Flight { to: 5.0, ..flight })));
        assert!(refused(with(Flight {
            top: 14.0,
            ..flight
        })));
        assert!(refused(with(Flight {
            width: 0.2,
            ..flight
        })));
        // From a landing at the corner: a lower flight one can climb, to a
        // landing below the upper one.
        let turned = |run: f32, top: f32| Flight {
            corner: Some(CornerFlight {
                run,
                top,
                width: 2.7,
            }),
            ..flight
        };
        assert!(fit(&[with(turned(3.3, 1.7))], &palace(), None, (0.3, 20.9), 1.0).is_ok());
        assert!(refused(with(turned(3.3, 5.2))), "as high as the upper one");
        assert!(refused(with(turned(1.2, 1.7))), "steeper than its steps");
        // Above its cornice the wall on the arcade opens like the others,
        // but no stair is built against it.
        let mut wall = flank();
        wall.towards = SOUTH;
        let low = Some((SOUTH, 8.0));
        assert!(fit(&[wall.clone()], &palace(), low, (0.3, 20.9), 1.0).is_ok());
        wall.stair = Some(flight);
        assert_eq!(
            fit(&[wall], &palace(), low, (0.3, 20.9), 1.0),
            Err(FrontError::Walls)
        );
        // A front with no arcade is a wall like the others.
        let mut wall = flank();
        wall.towards = SOUTH;
        assert!(fit(&[wall], &palace(), None, (0.3, 20.9), 1.0).is_ok());
    }
}
