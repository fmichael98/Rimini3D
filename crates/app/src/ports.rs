//! Ports: what the application needs from the outside world.

use rimini_domain::city::City;

/// Where a load has got to: shown to the person waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    /// Fetching the map data from the network.
    Downloading,
    /// Reading the map data.
    Reading,
    /// Turning it into a city.
    Building,
}

/// The city could not be supplied.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct SourceError(pub String);

/// Something that can supply a city: a map file, a download, a fixture.
///
/// Loading can take seconds (a download, a large file), so implementations
/// report their progress and must be usable from a background thread.
pub trait CitySource: Send {
    /// Supplies the city, calling `progress` at each new stage.
    fn load(&self, progress: &mut dyn FnMut(Stage)) -> Result<City, SourceError>;
}

/// Every closure of the right shape is a source: handy for fixtures and tests.
impl<F> CitySource for F
where
    F: Fn(&mut dyn FnMut(Stage)) -> Result<City, SourceError> + Send,
{
    fn load(&self, progress: &mut dyn FnMut(Stage)) -> Result<City, SourceError> {
        self(progress)
    }
}
