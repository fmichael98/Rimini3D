//! Walking through a city.

use std::sync::Arc;

use glam::Vec2;
use rimini_domain::city::{Building, City, PlaceKind};
use rimini_domain::geo::LatLon;
use rimini_domain::math::{facing, yaw_towards};
use rimini_domain::sun::{Daytime, Sun, sun};
use rimini_domain::walk::{BODY_RADIUS, WalkInput, Walker};

/// How far one looks for the name of the street or of the place one is in.
const NAME_REACH: (f32, f32) = (14.0, 45.0);
/// How far the eyes pick out a building.
const SIGHT_REACH: f32 = 120.0;
/// How far from a monument one is put down to look at it.
const VIEWING_DISTANCE: f32 = 22.0;

/// Something to do during an exploration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    /// Go to the place with this index in [`City::places`].
    Visit(usize),
    /// Stand at a point of the plan, facing `yaw`.
    Stand {
        /// Where.
        at: Vec2,
        /// Facing: 0 = north, positive = towards west.
        yaw: f32,
    },
    /// Turn the head: face `yaw`, look up by `pitch` (radians).
    Look {
        /// Facing: 0 = north, positive = towards west.
        yaw: f32,
        /// Looking up (+) or down (−).
        pitch: f32,
    },
    /// Hover at a height above the ground.
    Hover(f32),
    /// Take off, or land.
    ToggleFlight,
    /// Move the clock by some hours.
    ShiftTime(f32),
    /// Set the day and the hour.
    SetTime(Daytime),
}

/// A command that cannot be carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CommandError {
    /// The city has fewer places than that.
    #[error("there is no place number {0}")]
    NoSuchPlace(usize),
}

/// The building one is looking at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sight<'a> {
    /// The building.
    pub building: &'a Building,
    /// How far its wall is, along the ground.
    pub distance: f32,
}

/// Somebody walking through a city at some time of the day.
#[derive(Debug, Clone)]
pub struct Exploration {
    city: Arc<City>,
    walker: Walker,
    daytime: Daytime,
}

impl Exploration {
    /// Starts at the city's arrival point, on a summer morning.
    pub fn begin(city: Arc<City>) -> Self {
        let start = city.arrival_point(BODY_RADIUS);
        // Face the longest view: towards the middle of the map.
        let yaw = yaw_towards(city.bounds().centre() - start + Vec2::new(0.0, 1e-3));
        // Placed, not just standing: the feet are on the ground of that spot.
        let mut walker = Walker::standing_at(start, yaw);
        walker.place(&city, start, yaw);
        Self {
            walker,
            city,
            daytime: Daytime::SUMMER_MORNING,
        }
    }

    /// The city being explored.
    pub fn city(&self) -> &Arc<City> {
        &self.city
    }

    /// The explorer.
    pub fn walker(&self) -> &Walker {
        &self.walker
    }

    /// The day and the hour.
    pub fn daytime(&self) -> Daytime {
        self.daytime
    }

    /// Where the sun is right now, at the latitude of the city.
    pub fn sun(&self) -> Sun {
        sun(self.city.projection().origin().lat() as f32, self.daytime)
    }

    /// Advances by one simulation step.
    pub fn tick(&mut self, input: &WalkInput) {
        self.walker.step(&self.city, input);
    }

    /// Carries out a command.
    pub fn handle(&mut self, command: Command) -> Result<(), CommandError> {
        match command {
            Command::Visit(index) => {
                let place = self
                    .city
                    .places()
                    .get(index)
                    .ok_or(CommandError::NoSuchPlace(index))?;
                let (at, kind) = (place.at, place.kind);
                if kind == PlaceKind::Square {
                    self.walker.place(&self.city, at, self.walker.yaw());
                } else {
                    // Step back towards the middle of town and look at it.
                    let back = (self.city.bounds().centre() - at).normalize_or(Vec2::Y);
                    self.walker
                        .place(&self.city, at + back * VIEWING_DISTANCE, 0.0);
                    let yaw = yaw_towards(at - self.walker.position());
                    self.walker.place(&self.city, self.walker.position(), yaw);
                }
            }
            Command::Stand { at, yaw } => self.walker.place(&self.city, at, yaw),
            Command::Look { yaw, pitch } => self.walker.look(yaw, pitch),
            Command::Hover(height) => self.walker.hover(height),
            Command::ToggleFlight => self.walker.toggle_flight(&self.city),
            Command::ShiftTime(hours) => self.daytime = self.daytime.shifted(hours),
            Command::SetTime(daytime) => self.daytime = daytime,
        }
        Ok(())
    }

    /// The name of the street one is in or next to.
    pub fn street_name(&self) -> Option<&str> {
        self.city
            .street_near(self.walker.position(), NAME_REACH.0)
            .and_then(|street| street.name())
    }

    /// The name of the place one is at.
    pub fn place_name(&self) -> Option<&str> {
        self.city
            .place_near(self.walker.position(), NAME_REACH.1)
            .map(|place| place.name.as_str())
    }

    /// Where one is on Earth.
    pub fn position(&self) -> LatLon {
        self.city.projection().to_geo(self.walker.position())
    }

    /// The building one is looking at, if one is near enough.
    pub fn sight(&self) -> Option<Sight<'_>> {
        self.city
            .building_ahead(
                self.walker.position(),
                facing(self.walker.yaw()),
                SIGHT_REACH,
            )
            .map(|(building, distance)| Sight { building, distance })
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures;
    use rimini_domain::units::{Axis, TICK_RATE};
    use rimini_domain::walk::Mode;

    use super::*;

    fn exploration() -> Exploration {
        Exploration::begin(Arc::new(
            City::new(fixtures::district_parts()).expect("a city"),
        ))
    }

    #[test]
    fn it_begins_in_the_square_on_a_summer_morning() {
        let exploration = exploration();
        assert_eq!(exploration.place_name(), Some("Piazza Grande"));
        assert!(
            exploration
                .city()
                .is_free(exploration.walker().position(), BODY_RADIUS)
        );
        assert_eq!(exploration.daytime(), Daytime::SUMMER_MORNING);
        // The sun is up in the east; the square is in Rimini.
        assert!(exploration.sun().elevation > 0.5 && exploration.sun().direction.x > 0.0);
        let here = exploration.position();
        assert!((here.lat() - 44.06).abs() < 0.01 && (here.lon() - 12.568).abs() < 0.01);
    }

    #[test]
    fn walking_changes_the_street_and_the_sight() {
        let mut exploration = exploration();
        let corso = exploration
            .city()
            .places()
            .iter()
            .position(|place| place.name == "Arco di Prova")
            .expect("the arch");
        exploration
            .handle(Command::Visit(corso))
            .expect("it exists");
        assert_eq!(exploration.street_name(), Some("Corso di Prova"));
        // Put down in front of the arch, looking at it.
        let arch = exploration.city().places()[corso].at;
        let ahead = facing(exploration.walker().yaw());
        assert!(ahead.dot((arch - exploration.walker().position()).normalize()) > 0.99);
        // Facing a house across the street, one sees it.
        let position = exploration.walker().position();
        let across = Vec2::new(-ahead.y, ahead.x);
        exploration
            .handle(Command::Stand {
                at: position,
                yaw: yaw_towards(across),
            })
            .expect("always possible");
        let sight = exploration.sight().expect("a house across the Corso");
        assert!(sight.distance < 12.0, "{}", sight.distance);
        // And walking on for ten seconds, one is somewhere else.
        let walk = WalkInput {
            forward: Axis::clamped(1.0),
            ..WalkInput::default()
        };
        exploration
            .handle(Command::Stand {
                at: position,
                yaw: yaw_towards(-ahead),
            })
            .expect("always possible");
        for _ in 0..10 * TICK_RATE {
            exploration.tick(&walk);
        }
        assert!(exploration.walker().position().distance(position) > 25.0);
    }

    #[test]
    fn commands_are_carried_out_or_refused() {
        let mut exploration = exploration();
        assert_eq!(
            exploration.handle(Command::Visit(999)),
            Err(CommandError::NoSuchPlace(999))
        );
        exploration
            .handle(Command::ToggleFlight)
            .expect("always possible");
        assert_eq!(exploration.walker().mode(), Mode::Flying);
        exploration
            .handle(Command::ShiftTime(9.5))
            .expect("always possible");
        assert!((exploration.daytime().hours() - 19.5).abs() < 1e-5);
        exploration
            .handle(Command::SetTime(Daytime::new(355, 12.0)))
            .expect("always possible");
        assert!(exploration.sun().elevation.to_degrees() < 25.0);
        // Every place can be visited, and one always ends on free ground.
        for index in 0..exploration.city().places().len() {
            exploration
                .handle(Command::Visit(index))
                .expect("it exists");
            assert!(
                exploration
                    .city()
                    .is_free(exploration.walker().position(), BODY_RADIUS),
                "place {index}"
            );
        }
    }
}
