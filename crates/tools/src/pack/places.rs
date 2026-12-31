//! Where things are: the named places, the streets with their names, where
//! to start from, where on Earth the plan lies, the sun the city was looked
//! at with. Plain JSON; the fields are those of `docs/PACCHETTO.md`.

use glam::Vec2;
use rimini_domain::city::{City, Paving, PlaceKind, StreetKind};
use rimini_domain::sun::{Daytime, bearing_degrees, sun};
use rimini_domain::walk;
use serde_json::{Value, json};

use crate::web::viewpoint;

/// A number to the centimetre.
fn centimetres(length: f32) -> f64 {
    (f64::from(length) * 100.0).round() / 100.0
}

/// A point one can stand at, and what one has under the feet there.
fn standing(city: &City, point: Vec2) -> Value {
    json!({
        "x": centimetres(point.x),
        "y": centimetres(point.y),
        "quota": centimetres(city.standing(point).height()),
    })
}

/// The bearing of a point seen from another, in degrees clockwise from
/// north; north itself when they are the same point.
fn bearing(from: Vec2, to: Vec2) -> f64 {
    let way = to - from;
    if way.length() < 0.01 {
        return 0.0;
    }
    f64::from((way.x.atan2(way.y).to_degrees().rem_euclid(360.0) * 10.0).round()) / 10.0
}

/// The named places: where each is, how high the ground is there, and
/// where to appear to look at it, turned towards it.
fn places(city: &City) -> Vec<Value> {
    city.places()
        .iter()
        .map(|place| {
            let from = viewpoint(city, place);
            let kind = match place.kind {
                PlaceKind::Square => "piazza",
                PlaceKind::Monument => "monumento",
                PlaceKind::Church => "chiesa",
                PlaceKind::Other => "altro",
            };
            let mut stand = standing(city, from);
            stand["bussola_gradi"] = json!(bearing(from, place.at));
            json!({
                "nome": place.name,
                "tipo": kind,
                "x": centimetres(place.at.x),
                "y": centimetres(place.at.y),
                "quota": centimetres(city.ground(place.at)),
                "guarda_da": stand,
            })
        })
        .collect()
}

/// The streets: centre line, width, what they are and what they are paved
/// with, and their name when they have one.
fn streets(city: &City) -> Vec<Value> {
    city.streets()
        .iter()
        .map(|street| {
            let kind = match street.kind() {
                StreetKind::Main => "principale",
                StreetKind::Local => "locale",
                StreetKind::Pedestrian => "pedonale",
                StreetKind::Service => "servizio",
                StreetKind::Footpath => "sentiero",
                StreetKind::Cycleway => "ciclabile",
                StreetKind::Steps => "scalinata",
            };
            // The names of the surfaces they are drawn with.
            let paving = match street.paving() {
                Paving::Asphalt => "asphalt",
                Paving::Sett => "sett",
                Paving::Cubes => "cubes",
                Paving::Porphyry => "porphyry",
                Paving::Slabs => "slabs",
                Paving::Flagstone => "flagstone",
                Paving::Chevron => "chevron",
                Paving::Granite => "granite",
                Paving::SawnSlabs => "sawn_slabs",
                Paving::SplitSlabs => "split_slabs",
                Paving::TwoToneCubes => "two_tone_cubes",
                Paving::Planks => "wood",
                Paving::Concrete => "concrete",
                Paving::Bricks => "bricks",
                Paving::Grating => "metal_grid",
                Paving::Pebbles => "pebbles",
                Paving::Gravel => "gravel",
                Paving::Earth => "ground",
            };
            let line: Vec<f64> = street
                .line()
                .points()
                .iter()
                .flat_map(|point| [centimetres(point.x), centimetres(point.y)])
                .collect();
            json!({
                "nome": street.name(),
                "tipo": kind,
                "fondo": paving,
                "larghezza": centimetres(street.width()),
                "ponte": street.is_bridge(),
                "punti": line,
            })
        })
        .collect()
}

/// The sun of a summer morning over the city: the light the previews are
/// made with. Nothing of it is baked into the geometry.
fn light(latitude: f64) -> Value {
    let when = Daytime::RAKING;
    let light = sun(latitude as f32, when);
    json!({
        "giorno_dell_anno": when.day_of_year(),
        "ora": when.hours(),
        "verso_il_sole": light.direction.to_array(),
        "altezza_gradi": centimetres(light.elevation.to_degrees()),
        "bussola_gradi": centimetres(bearing_degrees(light)),
    })
}

/// Everything about where things are, as one JSON document.
pub(crate) fn located(city: &City, format: u32) -> Value {
    let projection = city.projection();
    let origin = projection.origin();
    let (east, north) = projection.metres_per_degree();
    let bounds = city.bounds();
    let start: Vec2 = city.arrival_point(walk::BODY_RADIUS);
    json!({
        "formato": format,
        "nome": city.name(),
        "origine": {
            "lat": origin.lat(),
            "lon": origin.lon(),
            "metri_per_grado_est": east,
            "metri_per_grado_nord": north,
        },
        "confini": {
            "ovest": bounds.min.x,
            "sud": bounds.min.y,
            "est": bounds.max.x,
            "nord": bounds.max.y,
        },
        "partenza": standing(city, start),
        "sole": light(origin.lat()),
        "luoghi": places(city),
        "strade": streets(city),
    })
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures;

    use super::*;

    #[test]
    fn places_streets_start_and_origin_are_those_of_the_city() {
        let city = City::new(fixtures::hilly_district_parts()).expect("a city");
        let json = located(&city, 3);
        assert_eq!(json["formato"], 3);
        assert_eq!(json["nome"], city.name());

        // Where on Earth: a point of the plan is found again from the numbers written.
        let origin = &json["origine"];
        let number = |value: &Value| value.as_f64().expect("a number");
        let there = Vec2::new(120.0, -80.0);
        let geo = city.projection().to_geo(there);
        let east = (geo.lon() - number(&origin["lon"])) * number(&origin["metri_per_grado_est"]);
        let north = (geo.lat() - number(&origin["lat"])) * number(&origin["metri_per_grado_nord"]);
        assert!((east - 120.0).abs() < 1e-3 && (north + 80.0).abs() < 1e-3);

        // One starts on free ground, at the height of the ground.
        let start = Vec2::new(
            number(&json["partenza"]["x"]) as f32,
            number(&json["partenza"]["y"]) as f32,
        );
        assert!(city.is_free(start, walk::BODY_RADIUS * 0.9));
        let ground = number(&json["partenza"]["quota"]) as f32;
        assert!((ground - city.ground(start)).abs() < 0.02);
        let bounds = &json["confini"];
        assert!(number(&bounds["ovest"]) < number(&bounds["est"]));
        assert!(number(&bounds["sud"]) < number(&bounds["nord"]));

        // Every place and every street, with what the city says of them.
        let places = json["luoghi"].as_array().expect("places");
        assert_eq!(places.len(), city.places().len());
        assert!(places.len() > 2);
        for (written, place) in places.iter().zip(city.places()) {
            assert_eq!(written["nome"], place.name);
            let at = Vec2::new(number(&written["x"]) as f32, number(&written["y"]) as f32);
            assert!(at.distance(place.at) < 0.01);
            assert!((number(&written["quota"]) as f32 - city.ground(place.at)).abs() < 0.01);
            // One appears on free ground, with the place in front.
            let from = &written["guarda_da"];
            let here = Vec2::new(number(&from["x"]) as f32, number(&from["y"]) as f32);
            assert!(
                city.is_free(here, walk::BODY_RADIUS * 0.9),
                "{}",
                place.name
            );
            assert!((number(&from["quota"]) as f32 - city.standing(here).height()).abs() < 0.02);
            if here.distance(place.at) > 1.0 {
                let turn = (number(&from["bussola_gradi"]) as f32).to_radians();
                let ahead = Vec2::new(turn.sin(), turn.cos());
                assert!(
                    ahead.dot((place.at - here).normalize()) > 0.99,
                    "{}",
                    place.name
                );
            }
        }
        let streets = json["strade"].as_array().expect("streets");
        assert_eq!(streets.len(), city.streets().len());
        for (written, street) in streets.iter().zip(city.streets()) {
            assert_eq!(written["nome"].as_str(), street.name());
            let points = written["punti"].as_array().expect("points");
            assert_eq!(points.len(), street.line().points().len() * 2);
            assert!((number(&written["larghezza"]) as f32 - street.width()).abs() < 0.01);
        }
        assert!(streets.iter().any(|street| street["nome"].is_string()));

        // North is nought, east is ninety, and nobody is turned towards himself.
        assert_eq!(bearing(Vec2::ZERO, Vec2::Y), 0.0);
        assert_eq!(bearing(Vec2::ZERO, Vec2::X), 90.0);
        assert_eq!(bearing(Vec2::ONE, Vec2::new(0.0, 0.0)), 225.0);
        assert_eq!(bearing(Vec2::ONE, Vec2::ONE), 0.0);

        // The sun is above the horizon, and its direction is of length one.
        let sun = &json["sole"];
        assert!(number(&sun["altezza_gradi"]) > 20.0);
        let towards: Vec<f64> = sun["verso_il_sole"]
            .as_array()
            .expect("a direction")
            .iter()
            .map(number)
            .collect();
        let length: f64 = towards.iter().map(|part| part * part).sum::<f64>().sqrt();
        assert!((length - 1.0).abs() < 1e-4 && towards[1] > 0.0);
    }
}
