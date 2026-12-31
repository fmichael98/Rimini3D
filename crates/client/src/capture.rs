//! Automated screenshots: how the game is looked at without a person.
//!
//! With a [`Capture`](crate::config::Capture) plan the game draws a fixed
//! number of frames per second of game time, however slow the machine,
//! saves a picture at each requested moment after the city has appeared and
//! then quits.

use std::time::Duration;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Capturing, Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;

use crate::config::ClientConfig;
use crate::flow::Session;

/// Frames to wait after the last capture so the file is written.
const FRAMES_AFTER_LAST: u32 = 30;

#[derive(Resource, Debug, Default)]
struct Progress {
    /// When the city appeared, in seconds of game time.
    appeared: Option<f32>,
    taken: usize,
    frames_since_last: u32,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        let frames_per_second = app
            .world()
            .get_resource::<ClientConfig>()
            .and_then(|config| config.capture.as_ref())
            .map(|capture| capture.frames_per_second.max(1));
        if let Some(frames_per_second) = frames_per_second {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / f64::from(frames_per_second),
            )))
            .init_resource::<Progress>()
            .add_systems(Last, capture);
        }
    }
}

fn capture(
    config: Res<ClientConfig>,
    time: Res<Time<Virtual>>,
    session: Option<Res<Session>>,
    writing: Query<(), With<Capturing>>,
    mut progress: ResMut<Progress>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(plan) = &config.capture else { return };
    // The clock of the plan starts when there is a city to look at.
    let Some(appeared) = progress.appeared else {
        if session.is_some() {
            progress.appeared = Some(time.elapsed_secs());
        }
        return;
    };
    let Some(&at) = plan.at_seconds.get(progress.taken) else {
        progress.frames_since_last += 1;
        if progress.frames_since_last >= FRAMES_AFTER_LAST && writing.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    };
    if time.elapsed_secs() - appeared < at {
        return;
    }
    if let Err(error) = std::fs::create_dir_all(&plan.folder) {
        error!("cannot create {}: {error}", plan.folder.display());
        exit.write(AppExit::error());
        return;
    }
    let path = plan
        .folder
        .join(format!("shot-{:02}-{at:05.1}s.png", progress.taken + 1));
    info!("capturing {}", path.display());
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
    progress.taken += 1;
    progress.frames_since_last = 0;
}
