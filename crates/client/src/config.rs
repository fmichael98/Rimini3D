//! How the client was asked to run.

use std::path::PathBuf;

use bevy::prelude::Resource;

/// Rendering quality: a few presets instead of a dozen switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    /// For weak or software GPUs: a plain sky, no shadows, small textures.
    Low,
    /// A real sky, shadows, textures of 1024 pixels.
    Medium,
    /// Everything: longer and sharper shadows, ambient occlusion, temporal
    /// anti-aliasing, textures of 2048 pixels.
    #[default]
    High,
}

impl Quality {
    /// Pixels per side of the painted textures.
    pub fn texture_size(self) -> u32 {
        match self {
            Self::Low => 512,
            Self::Medium => 1024,
            Self::High => 2048,
        }
    }
}

/// Where the game is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowChoice {
    /// Borderless full screen on the current monitor.
    Fullscreen,
    /// A window of the given size in logical pixels.
    Windowed {
        /// Width.
        width: u32,
        /// Height.
        height: u32,
    },
}

/// Automated screenshots: the game draws a fixed number of frames per second
/// of game time (however slow the machine), saves a picture at each requested
/// moment and quits. This is how the game is "looked at" without a person.
#[derive(Debug, Clone, PartialEq)]
pub struct Capture {
    /// Folder the pictures are written to (created if missing).
    pub folder: PathBuf,
    /// Moments to capture, in seconds of game time since the city appeared, ascending.
    pub at_seconds: Vec<f32>,
    /// Frames drawn per second of game time.
    pub frames_per_second: u32,
}

/// Where to stand and where to look when the city appears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewpoint {
    /// Metres east of the city's origin.
    pub east: f32,
    /// Metres north of the city's origin.
    pub north: f32,
    /// Compass bearing faced, in degrees (0 = north, 90 = east).
    pub bearing: f32,
    /// Degrees looking up (+) or down (−).
    pub pitch: f32,
    /// Metres above the ground: 0 stands, anything more hovers.
    pub height: f32,
}

/// Everything the composition root decides for the client.
#[derive(Debug, Clone, PartialEq, Resource)]
pub struct ClientConfig {
    /// Folder with `fonts/` and so on.
    pub assets_dir: PathBuf,
    /// Window or full screen.
    pub window: WindowChoice,
    /// Rendering quality.
    pub quality: Quality,
    /// Automated screenshots.
    pub capture: Option<Capture>,
    /// Where to start; default: the city's arrival point.
    pub viewpoint: Option<Viewpoint>,
    /// Solar time to start at, in hours; default: ten in the morning.
    pub hours: Option<f32>,
    /// Visit the next named place every this many seconds, by itself.
    pub tour_seconds: Option<f32>,
    /// The city on show is made up (the test district): say so on screen,
    /// so nobody takes it for a real place.
    pub invented: bool,
}
