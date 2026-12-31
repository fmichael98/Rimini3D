//! The heartbeat of the client: where the exploration lives and how it
//! advances.
//!
//! * The walker moves in `FixedUpdate`, exactly [`TICK_RATE`] times per
//!   second of game time, whatever the display frame rate. The last two
//!   positions are kept in [`Steps`] so the camera can blend between them.
//! * Every frame runs [`Step::Input`] → [`Step::Flow`] → [`Step::View`].
//! * Only this module changes the [`Session`]; views read it and send
//!   [`GameCommand`]s.

use bevy::prelude::*;
use rimini_app::domain::units::TICK_RATE;
use rimini_app::domain::walk::WalkInput;
use rimini_app::{Command, Exploration};

/// What the game is showing.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen {
    /// The city is being prepared.
    #[default]
    Loading,
    /// Walking around.
    Exploring,
    /// The city could not be prepared.
    Failed,
}

/// The order of things within a frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// Keys and mouse become inputs and commands.
    Input,
    /// Commands are carried out.
    Flow,
    /// What is on screen follows.
    View,
}

/// The exploration in progress. Present from the moment the city is ready.
#[derive(Resource, Debug)]
pub struct Session(pub Exploration);

/// Something a view asks the exploration to do.
#[derive(Message, Debug, Clone, Copy)]
pub struct GameCommand(pub Command);

/// What the keys ask for at each step of the walker.
#[derive(Resource, Debug, Default)]
pub struct Inputs(pub WalkInput);

/// Turning asked for by the mouse and not yet given to the walker (radians).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct PendingLook {
    /// To the left.
    pub turn: f32,
    /// Upwards.
    pub tilt: f32,
}

/// Where the eyes were at the last two steps.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Steps {
    previous: Vec3,
    current: Vec3,
}

impl Steps {
    /// Where the eyes are `alpha` of the way from the step before last to
    /// the last one. Pass `Time<Fixed>::overstep_fraction()`.
    pub fn blended(&self, alpha: f32) -> Vec3 {
        self.previous.lerp(self.current, alpha.clamp(0.0, 1.0))
    }

    fn jump_to(&mut self, eye: Vec3) {
        *self = Self {
            previous: eye,
            current: eye,
        };
    }
}

fn eye_of(exploration: &Exploration) -> Vec3 {
    exploration.walker().eye()
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct FlowPlugin;

impl Plugin for FlowPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(f64::from(TICK_RATE)))
            .init_state::<Screen>()
            .init_resource::<Inputs>()
            .init_resource::<PendingLook>()
            .init_resource::<Steps>()
            .add_message::<GameCommand>()
            .configure_sets(Update, (Step::Input, Step::Flow, Step::View).chain())
            .add_systems(FixedUpdate, tick.run_if(in_state(Screen::Exploring)))
            .add_systems(
                Update,
                apply_commands
                    .in_set(Step::Flow)
                    .run_if(in_state(Screen::Exploring)),
            );
    }
}

fn tick(
    mut session: ResMut<Session>,
    inputs: Res<Inputs>,
    mut look: ResMut<PendingLook>,
    mut steps: ResMut<Steps>,
) {
    // What the mouse asked for since the last step is given all at once.
    let input = WalkInput {
        turn: inputs.0.turn + look.turn,
        tilt: inputs.0.tilt + look.tilt,
        ..inputs.0
    };
    *look = PendingLook::default();
    session.0.tick(&input);
    steps.previous = steps.current;
    steps.current = eye_of(&session.0);
}

fn apply_commands(
    mut session: ResMut<Session>,
    mut commands: MessageReader<GameCommand>,
    mut steps: ResMut<Steps>,
) {
    for GameCommand(command) in commands.read() {
        match session.0.handle(*command) {
            // Being put somewhere else is not a movement to smooth out.
            Ok(())
                if matches!(
                    command,
                    Command::Visit(_) | Command::Stand { .. } | Command::Hover(_)
                ) =>
            {
                steps.jump_to(eye_of(&session.0));
            }
            Ok(()) => {}
            Err(refusal) => debug!("command refused: {refusal}"),
        }
    }
}

/// Starts the exploration of a city that has just been prepared.
pub fn begin(commands: &mut Commands, exploration: Exploration) {
    let mut steps = Steps::default();
    steps.jump_to(eye_of(&exploration));
    commands.insert_resource(steps);
    commands.insert_resource(Session(exploration));
}
