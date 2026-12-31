//! Keys and mouse: from the player's hands to inputs for the walker and
//! commands for the exploration. Nothing here changes the game itself.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use rimini_app::Command;
use rimini_app::domain::units::{Axis, DT};
use rimini_app::domain::walk::WalkInput;

use crate::config::ClientConfig;
use crate::flow::{GameCommand, Inputs, PendingLook, Screen, Session, Step};

/// Radians turned per pixel the mouse moves.
const MOUSE_TURN: f32 = 0.0022;
/// Radians per second turned by the arrow keys.
const KEY_TURN: f32 = 1.9;
/// Hours the time of day moves at each press.
const TIME_STEP: f32 = 0.5;
/// Places shown on one page of the list (the keys 1 to 9).
pub const PLACES_PER_PAGE: usize = 9;

/// What the player has open or closed, besides the city itself.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Panels {
    /// The game waits and the mouse is free.
    pub paused: bool,
    /// The page of the list of places on show, if the list is open.
    pub places: Option<usize>,
    /// The facts about the building in front.
    pub inspect: bool,
    /// Everything written over the city.
    pub hud: bool,
}

impl Default for Panels {
    fn default() -> Self {
        Self {
            paused: false,
            places: None,
            inspect: false,
            hud: true,
        }
    }
}

impl Panels {
    /// Turns the pages of the list of places: open, next page, closed after the last.
    fn turn_places(&mut self, count: usize) {
        let pages = count.div_ceil(PLACES_PER_PAGE);
        self.places = match self.places {
            None if pages > 0 => Some(0),
            Some(page) if page + 1 < pages => Some(page + 1),
            _ => None,
        };
    }
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Panels>()
            .add_systems(OnEnter(Screen::Exploring), hold_mouse)
            .add_systems(
                Update,
                (
                    (keys, walk, tour).chain(),
                    hold_mouse.run_if(resource_changed::<Panels>),
                )
                    .in_set(Step::Input)
                    .run_if(in_state(Screen::Exploring)),
            )
            .add_systems(Update, leave.run_if(in_state(Screen::Failed)));
    }
}

/// The first key of a row that was just pressed, as its place in the row.
fn pressed_in(keys: &ButtonInput<KeyCode>, row: &[KeyCode]) -> Option<usize> {
    row.iter().position(|key| keys.just_pressed(*key))
}

const DIGITS: [KeyCode; PLACES_PER_PAGE] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    session: Res<Session>,
    mut panels: ResMut<Panels>,
    mut commands: MessageWriter<GameCommand>,
    mut exit: MessageWriter<AppExit>,
) {
    let mut fresh = *panels;
    if keys.just_pressed(KeyCode::Escape) {
        if fresh.places.is_some() {
            fresh.places = None;
        } else {
            fresh.paused = !fresh.paused;
        }
    }
    if fresh.paused {
        if mouse.just_pressed(MouseButton::Left) {
            fresh.paused = false;
        }
        if keys.just_pressed(KeyCode::KeyQ) {
            exit.write(AppExit::Success);
        }
    } else {
        if keys.just_pressed(KeyCode::Tab) {
            fresh.turn_places(session.0.city().places().len());
        }
        if let (Some(page), Some(key)) = (fresh.places, pressed_in(&keys, &DIGITS)) {
            commands.write(GameCommand(Command::Visit(page * PLACES_PER_PAGE + key)));
            fresh.places = None;
        }
        if keys.just_pressed(KeyCode::KeyF) {
            commands.write(GameCommand(Command::ToggleFlight));
        }
        if keys.just_pressed(KeyCode::KeyT) {
            commands.write(GameCommand(Command::ShiftTime(-TIME_STEP)));
        }
        if keys.just_pressed(KeyCode::KeyY) {
            commands.write(GameCommand(Command::ShiftTime(TIME_STEP)));
        }
        if keys.just_pressed(KeyCode::KeyI) {
            fresh.inspect = !fresh.inspect;
        }
        if keys.just_pressed(KeyCode::KeyH) {
            fresh.hud = !fresh.hud;
        }
    }
    // Written only when something changed: others watch for the change.
    if *panels != fresh {
        *panels = fresh;
    }
}

fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    panels: Res<Panels>,
    config: Res<ClientConfig>,
    mut inputs: ResMut<Inputs>,
    mut look: ResMut<PendingLook>,
) {
    if panels.paused {
        inputs.0 = WalkInput::default();
        return;
    }
    let held = |key: KeyCode| if keys.pressed(key) { 1.0 } else { 0.0 };
    let either = |a: KeyCode, b: KeyCode| {
        if keys.pressed(a) || keys.pressed(b) {
            1.0
        } else {
            0.0
        }
    };
    inputs.0 = WalkInput {
        forward: Axis::clamped(held(KeyCode::KeyW) - held(KeyCode::KeyS)),
        strafe: Axis::clamped(held(KeyCode::KeyD) - held(KeyCode::KeyA)),
        climb: Axis::clamped(held(KeyCode::Space) - either(KeyCode::ControlLeft, KeyCode::KeyC)),
        fast: keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
        jump: keys.pressed(KeyCode::Space),
        // The arrows look around too, for those without a mouse at hand.
        turn: (held(KeyCode::ArrowLeft) - held(KeyCode::ArrowRight)) * KEY_TURN * DT,
        tilt: (held(KeyCode::ArrowUp) - held(KeyCode::ArrowDown)) * KEY_TURN * DT,
    };
    // While pictures are taken nobody holds the mouse.
    if config.capture.is_none() {
        look.turn -= motion.delta.x * MOUSE_TURN;
        look.tilt -= motion.delta.y * MOUSE_TURN;
    }
}

/// Keeps the mouse inside the window while exploring, frees it in pause.
fn hold_mouse(
    panels: Res<Panels>,
    config: Res<ClientConfig>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let hold = !panels.paused && config.capture.is_none();
    cursor.grab_mode = if hold {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    cursor.visible = !hold;
}

/// The tour: from one named place to the next, by itself.
fn tour(
    config: Res<ClientConfig>,
    session: Res<Session>,
    time: Res<Time>,
    mut waited: Local<f32>,
    mut next: Local<usize>,
    mut commands: MessageWriter<GameCommand>,
) {
    let (Some(every), places) = (config.tour_seconds, session.0.city().places().len()) else {
        return;
    };
    if places == 0 {
        return;
    }
    *waited += time.delta_secs();
    if *waited >= every.max(0.1) {
        *waited = 0.0;
        *next = (*next + 1) % places;
        commands.write(GameCommand(Command::Visit(*next)));
    }
}

fn leave(keys: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_places_opens_turns_its_pages_and_closes() {
        let mut panels = Panels::default();
        // Twenty places: three pages.
        let mut seen = Vec::new();
        for _ in 0..5 {
            panels.turn_places(20);
            seen.push(panels.places);
        }
        assert_eq!(seen, [Some(0), Some(1), Some(2), None, Some(0)]);
        // No places: nothing to open.
        let mut empty = Panels::default();
        empty.turn_places(0);
        assert_eq!(empty.places, None);
    }
}
