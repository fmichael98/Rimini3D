//! # rimini-client
//!
//! The driving adapter: the city as one sees and walks it, built on Bevy.
//!
//! Nothing here decides anything about the city or the walker: views read
//! the [`Session`](flow::Session) and send [`GameCommand`](flow::GameCommand)s;
//! only [`flow`] changes it. Geometry comes from `rimini-worldgen`, textures
//! from `rimini-materials`.
//!
//! * [`loading`] — the title page, and the thread that prepares the city;
//! * [`world_view`] — meshes and materials handed to the renderer;
//! * [`scene`] — camera, sky and sun;
//! * [`input`] — keys and mouse;
//! * [`hud`] — what is written over the city;
//! * [`look`] — fonts, colours, materials; [`text`] — every word shown;
//! * [`capture`] — automated screenshots.

// Bevy systems take their parameters by value and have many of them.
#![allow(
    clippy::needless_pass_by_value,
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "the shape of Bevy systems"
)]

pub mod capture;
pub mod config;
pub mod flow;
pub mod hud;
pub mod input;
pub mod loading;
pub mod look;
pub mod scene;
pub mod text;
pub mod world_view;

use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::window::{MonitorSelection, PresentMode, WindowMode, WindowResolution};
use rimini_app::ports::CitySource;

pub use config::{Capture, ClientConfig, Quality, Viewpoint, WindowChoice};
pub use loading::Painter;

/// Opens the window, reads the city from `source`, dresses it with the
/// textures `painter` gives and lets the player walk it. Returns when the
/// window is closed.
pub fn run(source: Box<dyn CitySource>, painter: Painter, config: ClientConfig) -> AppExit {
    let window = Window {
        title: text::TITLE.to_owned(),
        mode: match config.window {
            WindowChoice::Fullscreen => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            WindowChoice::Windowed { .. } => WindowMode::Windowed,
        },
        resolution: match config.window {
            WindowChoice::Windowed { width, height } => WindowResolution::new(width, height),
            WindowChoice::Fullscreen => WindowResolution::default(),
        },
        present_mode: PresentMode::AutoVsync,
        ..default()
    };
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: config.assets_dir.to_string_lossy().into_owned(),
                    ..default()
                })
                // Pictures must not be taken while shaders are still being built.
                .set(RenderPlugin {
                    synchronous_pipeline_compilation: config.capture.is_some(),
                    ..default()
                }),
        )
        .insert_resource(config)
        .insert_resource(loading::Loader::new(source, painter))
        .add_systems(PreStartup, look::load_fonts)
        .add_plugins((
            flow::FlowPlugin,
            scene::ScenePlugin,
            loading::LoadingPlugin,
            input::InputPlugin,
            hud::HudPlugin,
            capture::CapturePlugin,
        ))
        .run()
}
