//! # rimini-app
//!
//! The application: one use case for now, [`Exploration`] — somebody walking
//! through a city at some time of day — and the [`ports`] through which the
//! outside world supplies cities.
//!
//! Adapters *drive* it (a game client feeds key presses, calls
//! [`Exploration::tick`] and draws what it says) or are *driven* by it (a map
//! reader implements [`ports::CitySource`]).

pub mod exploration;
pub mod ports;

pub use exploration::{Command, CommandError, Exploration, Sight};
pub use rimini_domain as domain;
