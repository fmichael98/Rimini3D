//! From latitude and longitude to metres on the plan.

use glam::Vec2;

/// A place on Earth, in degrees (WGS84, the system GPS and OpenStreetMap use).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatLon {
    lat: f64,
    lon: f64,
}

/// The numbers are not a latitude and a longitude.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[error("not a place on Earth: latitude {lat}, longitude {lon}")]
pub struct NotOnEarth {
    /// The rejected latitude.
    pub lat: f64,
    /// The rejected longitude.
    pub lon: f64,
}

impl LatLon {
    /// Piazza Tre Martiri, the old forum: the heart of Rimini.
    pub const RIMINI: Self = Self {
        lat: 44.0594,
        lon: 12.5683,
    };

    /// Checks the ranges: latitude within ±90°, longitude within ±180°.
    pub fn new(lat: f64, lon: f64) -> Result<Self, NotOnEarth> {
        if lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0 {
            Ok(Self { lat, lon })
        } else {
            Err(NotOnEarth { lat, lon })
        }
    }

    /// Degrees north of the equator.
    pub fn lat(self) -> f64 {
        self.lat
    }

    /// Degrees east of Greenwich.
    pub fn lon(self) -> f64 {
        self.lon
    }
}

/// Equatorial radius of the WGS84 ellipsoid, in metres.
const SEMI_MAJOR_AXIS: f64 = 6_378_137.0;
/// Square of the eccentricity of the WGS84 ellipsoid.
const ECCENTRICITY_SQUARED: f64 = 0.006_694_379_990_14;

/// The flat map of a city: metres east and north of an origin.
///
/// Around the origin the ellipsoid is replaced by its tangent plane, using
/// the true radii of curvature at that latitude. Within two kilometres the
/// error stays below a few centimetres — far less than the precision of the
/// map data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projection {
    origin: LatLon,
    north_per_degree: f64,
    east_per_degree: f64,
}

impl Projection {
    /// The plan whose origin is the given place.
    pub fn around(origin: LatLon) -> Self {
        let latitude = origin.lat.to_radians();
        let sin = libm::sin(latitude);
        let w2 = 1.0 - ECCENTRICITY_SQUARED * sin * sin;
        let w = libm::sqrt(w2);
        let meridional = SEMI_MAJOR_AXIS * (1.0 - ECCENTRICITY_SQUARED) / (w2 * w);
        let normal = SEMI_MAJOR_AXIS / w;
        let per_degree = core::f64::consts::PI / 180.0;
        Self {
            origin,
            north_per_degree: meridional * per_degree,
            east_per_degree: normal * libm::cos(latitude) * per_degree,
        }
    }

    /// The place at the centre of the plan.
    pub fn origin(&self) -> LatLon {
        self.origin
    }

    /// How many metres of the plan one degree is worth near the origin:
    /// towards the east (of longitude) and towards the north (of latitude).
    /// What another program needs to put its own places on this plan.
    pub fn metres_per_degree(&self) -> (f64, f64) {
        (self.east_per_degree, self.north_per_degree)
    }

    /// Where a place falls on the plan.
    pub fn to_plan(&self, place: LatLon) -> Vec2 {
        Vec2::new(
            ((place.lon - self.origin.lon) * self.east_per_degree) as f32,
            ((place.lat - self.origin.lat) * self.north_per_degree) as f32,
        )
    }

    /// The place a point of the plan stands for.
    pub fn to_geo(&self, plan: Vec2) -> LatLon {
        LatLon {
            lat: (self.origin.lat + f64::from(plan.y) / self.north_per_degree).clamp(-90.0, 90.0),
            lon: (self.origin.lon + f64::from(plan.x) / self.east_per_degree).clamp(-180.0, 180.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rimini() -> LatLon {
        LatLon::new(44.06, 12.567).expect("valid")
    }

    #[test]
    fn nonsense_coordinates_are_rejected() {
        assert!(LatLon::new(91.0, 0.0).is_err());
        assert!(LatLon::new(0.0, 200.0).is_err());
        assert!(LatLon::new(f64::NAN, 0.0).is_err());
        assert!(LatLon::new(-90.0, 180.0).is_ok());
    }

    #[test]
    fn a_hundredth_of_a_degree_is_about_a_kilometre() {
        // Values for latitude 44.06° on the WGS84 ellipsoid.
        let plan = Projection::around(rimini());
        let north = plan.to_plan(LatLon::new(44.07, 12.567).expect("valid"));
        let east = plan.to_plan(LatLon::new(44.06, 12.577).expect("valid"));
        assert!(
            north.x.abs() < 1e-3 && (north.y - 1111.13).abs() < 0.5,
            "{north}"
        );
        assert!(
            east.y.abs() < 1e-3 && (east.x - 801.26).abs() < 0.5,
            "{east}"
        );
    }

    #[test]
    fn the_metres_of_a_degree_are_those_the_plan_is_drawn_with() {
        let plan = Projection::around(rimini());
        let (east, north) = plan.metres_per_degree();
        assert!((east - 80_126.0).abs() < 50.0 && (north - 111_113.0).abs() < 50.0);
        let there = plan.to_plan(LatLon::new(44.061, 12.569).expect("valid"));
        assert!((f64::from(there.x) - 0.002 * east).abs() < 1e-3);
        assert!((f64::from(there.y) - 0.001 * north).abs() < 1e-3);
    }

    #[test]
    fn going_to_the_plan_and_back_returns_to_the_same_place() {
        let plan = Projection::around(rimini());
        let place = LatLon::new(44.0637, 12.5636).expect("valid");
        let back = plan.to_geo(plan.to_plan(place));
        assert!((back.lat() - place.lat()).abs() < 1e-6 && (back.lon() - place.lon()).abs() < 1e-6);
    }
}
