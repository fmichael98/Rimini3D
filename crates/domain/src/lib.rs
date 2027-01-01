//! # rimini-domain
//!
//! The city and the rules for moving through it. Pure and deterministic: no
//! engine, no files, no clocks. Everything that comes from outside (map
//! data, key presses) is turned into the types of this crate by an adapter,
//! and those types cannot hold nonsense — a [`shape::Polygon`] is a valid
//! outline, a [`city::Building`] has a height and a number of floors.
//!
//! ## Map conventions
//!
//! * **Plan** coordinates ([`glam::Vec2`]): `x` = metres east, `y` = metres
//!   north of the city's origin. Outlines are counter-clockwise.
//! * **World** coordinates ([`glam::Vec3`]), the same as Bevy's: `x` = east,
//!   `y` = up, `z` = **south**. [`math::to_world`] converts.
//! * Yaw `0` faces north; positive yaw turns left (towards west).

pub mod bank;
pub mod barrier;
pub mod basilica;
pub mod bed;
pub mod bent;
pub mod blockwork;
pub mod bollard;
pub mod bridge;
pub mod cable;
pub mod canopy;
pub mod castle;
pub mod church;
pub mod city;
pub mod clock_tower;
pub mod colonnade;
pub mod cover;
pub mod elevation;
pub mod floor;
pub mod fountain;
pub mod front;
pub mod gate;
pub mod geo;
pub mod hung;
pub mod inlay;
pub mod light;
pub mod loggia;
pub mod lot;
pub mod math;
pub mod matter;
pub mod mural;
pub mod on_roof;
pub mod patina;
pub mod planter;
pub mod playhouse;
pub mod quay;
pub mod railway;
pub mod rng;
pub mod roof;
pub mod ruin;
pub mod seen;
pub mod shape;
pub mod shrubs;
pub mod sign;
pub mod standing;
pub mod statue;
pub mod stops;
pub mod strip;
pub mod sun;
pub mod temple;
pub mod terrain;
pub mod tone;
pub mod tree;
pub mod units;
pub mod walk;
pub mod whole;

#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures;
