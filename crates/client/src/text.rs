//! Every word the player reads, in one place (Italian).

use rimini_app::domain::city::{BuildingKind, HeightSource, WallFinish};
use rimini_app::ports::Stage;

/// The name of the game.
pub const TITLE: &str = "RIMINI";
/// While the loader thread starts.
pub const STARTING: &str = "Un momento…";
/// While the geometry is generated.
pub const BUILDING_WORLD: &str = "Tiro su muri e tetti…";
/// While the textures are painted.
pub const PAINTING: &str = "Dipingo intonaci, mattoni e coppi…";
/// Above the error message when the city cannot be shown.
pub const FAILED: &str = "Non riesco a mostrare la città";
/// Below it.
pub const FAILED_HINT: &str = "Esc per uscire";
/// Whose data the map is: the licence asks to say it wherever it is shown.
pub const CREDIT: &str = "Mappa © OpenStreetMap contributors (ODbL)  ·  rilievi aerei: Regione Emilia-Romagna (CC BY 4.0)  ·  materiali fotografici: Poly Haven (CC0)";
/// Shown with the name of the city when the map is not a real one.
pub const NOT_REAL: &str = "quartiere inventato per le prove: non è una città vera";
/// What the keys do.
pub const HELP: &str = "WASD muovi  ·  mouse guarda  ·  Maiusc corri  ·  Spazio salta  ·  F vola  ·  Tab luoghi  ·  T / Y ora del giorno  ·  I edificio  ·  H nascondi  ·  Esc pausa";
/// Shown while the mouse is free.
pub const PAUSED: &str = "In pausa  ·  clic per continuare  ·  Q per uscire";
/// Title of the list of places.
pub const PLACES: &str = "Luoghi";
/// Under the list of places.
pub const PLACES_HINT: &str = "numero: vai  ·  Tab: altri  ·  Esc: chiudi";
/// Units and words of the building panel.
pub const FLOORS: &str = "piani";
/// One floor.
pub const FLOOR: &str = "piano";
/// Before the height of the eaves.
pub const EAVES: &str = "gronda a";
/// Mode labels.
pub const WALKING: &str = "a piedi";
/// Mode labels.
pub const FLYING: &str = "in volo";

/// What the loader is doing.
pub fn stage(stage: Stage) -> &'static str {
    match stage {
        Stage::Downloading => "Scarico la mappa da OpenStreetMap…",
        Stage::Reading => "Leggo la mappa…",
        Stage::Building => "Metto insieme la città…",
    }
}

/// The eight winds, for the compass.
pub fn wind(bearing_degrees: f32) -> &'static str {
    const WINDS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SO", "O", "NO"];
    WINDS[((bearing_degrees.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8]
}

/// What a building is.
pub fn kind(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::House => "casa",
        BuildingKind::Civic => "palazzo pubblico",
        BuildingKind::Church => "chiesa",
        BuildingKind::Tower => "torre",
        BuildingKind::Fortification => "fortificazione",
        BuildingKind::Utility => "rimessa",
        BuildingKind::Canopy => "tettoia",
    }
}

/// What its walls are made of.
pub fn finish(finish: WallFinish) -> &'static str {
    match finish {
        WallFinish::Plaster => "intonaco",
        WallFinish::Brick => "mattoni",
        WallFinish::Stone => "pietra",
    }
}

/// Where its height comes from.
pub fn height_source(source: HeightSource) -> &'static str {
    match source {
        HeightSource::Measured => "altezza dalla mappa",
        HeightSource::FromLevels => "altezza dai piani",
        HeightSource::Estimated => "altezza stimata",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compass_names_the_eight_winds() {
        assert_eq!(wind(0.0), "N");
        assert_eq!(wind(359.0), "N");
        assert_eq!(wind(44.0), "NE");
        assert_eq!(wind(90.0), "E");
        assert_eq!(wind(225.0), "SO");
        assert_eq!(wind(-90.0), "O");
    }
}
