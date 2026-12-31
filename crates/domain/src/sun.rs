//! Where the sun is: the light of the city follows the day and the season.

use glam::Vec3;

use crate::math::{asin, atan2, sin_cos};

/// Tilt of the Earth's axis, in degrees.
const AXIAL_TILT: f32 = 23.44;

/// A moment of the year: the day and the solar time.
///
/// *Solar* time: at 12:00 the sun is due south. (Clocks in Rimini are about
/// ten minutes ahead of it in winter and an hour more in summer.)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Daytime {
    day_of_year: u16,
    hours: f32,
}

impl Daytime {
    /// Day 172 (21 June) at ten in the morning: long shadows, plenty of light.
    pub const SUMMER_MORNING: Self = Self {
        day_of_year: 172,
        hours: 10.0,
    };

    /// Day 274 (1 October) at 12:36 of the sun, which the clocks of Rimini
    /// call 13:36: the light of the previews. The town is laid out on two
    /// ways, and its fronts look at 53, 143, 233 and 323 degrees; from 192
    /// degrees and 41 high the sun rakes two of them at half a right angle
    /// (the Arch towards the Borgo, the Arengo, the bridge towards the
    /// park, the palaces of the square of the Three Martyrs), so that every
    /// cornice and every pilaster has its shade beside it.
    pub const RAKING: Self = Self {
        day_of_year: 274,
        hours: 12.6,
    };

    /// Any day (wrapped to 1–365) and any hour (wrapped to 0–24).
    pub fn new(day_of_year: u16, hours: f32) -> Self {
        let hours = if hours.is_finite() {
            hours.rem_euclid(24.0)
        } else {
            12.0
        };
        Self {
            day_of_year: (day_of_year.max(1) - 1) % 365 + 1,
            hours,
        }
    }

    /// Day of the year, 1–365.
    pub fn day_of_year(self) -> u16 {
        self.day_of_year
    }

    /// Solar time in hours, `[0, 24)`.
    pub fn hours(self) -> f32 {
        self.hours
    }

    /// The same day, some hours later (or earlier).
    #[must_use]
    pub fn shifted(self, hours: f32) -> Self {
        Self::new(self.day_of_year, self.hours + hours)
    }
}

/// The position of the sun in the sky.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sun {
    /// Angle above the horizon in radians; negative at night.
    pub elevation: f32,
    /// Unit vector from the ground **towards** the sun, in world coordinates.
    pub direction: Vec3,
}

/// Where the sun is at a latitude (degrees north) and a moment.
pub fn sun(latitude_degrees: f32, when: Daytime) -> Sun {
    let day = f32::from(when.day_of_year);
    // Declination: the sun is highest around day 172, lowest around day 355.
    let (_, season) = sin_cos(core::f32::consts::TAU * (day + 10.0) / 365.0);
    let declination = (-AXIAL_TILT * season).to_radians();
    let hour_angle = ((when.hours - 12.0) * 15.0).to_radians();
    let (sin_lat, cos_lat) = sin_cos(latitude_degrees.to_radians());
    let (sin_dec, cos_dec) = sin_cos(declination);
    let (sin_hour, cos_hour) = sin_cos(hour_angle);

    // Components towards east, north and up of the unit vector to the sun.
    let east = -cos_dec * sin_hour;
    let north = cos_lat * sin_dec - sin_lat * cos_dec * cos_hour;
    let up = sin_lat * sin_dec + cos_lat * cos_dec * cos_hour;
    Sun {
        elevation: asin(up),
        direction: Vec3::new(east, up, -north).normalize_or(Vec3::Y),
    }
}

/// Compass bearing of the sun in degrees (0 = north, 90 = east).
pub fn bearing_degrees(sun: Sun) -> f32 {
    atan2(sun.direction.x, -sun.direction.z)
        .to_degrees()
        .rem_euclid(360.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIMINI: f32 = 44.06;

    #[test]
    fn at_noon_the_sun_is_due_south_and_higher_in_summer() {
        let summer = sun(RIMINI, Daytime::new(172, 12.0));
        let winter = sun(RIMINI, Daytime::new(355, 12.0));
        let equinox = sun(RIMINI, Daytime::new(80, 12.0));
        assert!((bearing_degrees(summer) - 180.0).abs() < 0.5);
        // 90° − latitude ± the tilt of the axis.
        assert!(
            (summer.elevation.to_degrees() - 69.4).abs() < 0.5,
            "{}",
            summer.elevation.to_degrees()
        );
        assert!(
            (winter.elevation.to_degrees() - 22.5).abs() < 0.5,
            "{}",
            winter.elevation.to_degrees()
        );
        assert!(
            (equinox.elevation.to_degrees() - 45.9).abs() < 1.0,
            "{}",
            equinox.elevation.to_degrees()
        );
    }

    #[test]
    fn the_sun_rises_in_the_east_and_is_below_the_horizon_at_night() {
        let morning = sun(RIMINI, Daytime::new(172, 7.0));
        assert!(morning.direction.x > 0.5 && morning.elevation > 0.0);
        let evening = sun(RIMINI, Daytime::new(172, 18.0));
        assert!(evening.direction.x < -0.5 && evening.elevation > 0.0);
        assert!(sun(RIMINI, Daytime::new(172, 0.0)).elevation < 0.0);
    }

    #[test]
    fn the_light_of_the_previews_rakes_two_sides_of_the_town() {
        let light = sun(RIMINI, Daytime::RAKING);
        assert!((40.0..43.0).contains(&light.elevation.to_degrees()));
        // The ways its fronts look, and how much of the sun each takes.
        let taken = |bearing: f32| {
            let (east, north) = sin_cos(bearing.to_radians());
            light.direction.dot(Vec3::new(east, 0.0, -north))
        };
        for bearing in [143.0, 233.0] {
            assert!((0.4..0.65).contains(&taken(bearing)), "{}", taken(bearing));
        }
        for bearing in [53.0, 323.0] {
            assert!(taken(bearing) < 0.0);
        }
    }

    #[test]
    fn hours_and_days_wrap_around() {
        assert_eq!(Daytime::new(172, 25.5).hours(), 1.5);
        assert_eq!(Daytime::new(366, 3.0).day_of_year(), 1);
        assert_eq!(Daytime::new(172, 23.0).shifted(2.0).hours(), 1.0);
    }
}
