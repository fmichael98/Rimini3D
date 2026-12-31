//! While the city is prepared: a title page, and the thread that does the
//! work so the window stays alive.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use rimini_app::domain::sun::Daytime;
use rimini_app::ports::CitySource;
use rimini_app::{Command, Exploration};
use rimini_materials::{Surface, Texture};

use crate::config::ClientConfig;
use crate::flow::{self, Screen};
use crate::look::{Fonts, palette};
use crate::text;
use crate::world_view::{self, Doing, Prepared};

/// What the working thread tells the window.
enum Note {
    /// What it is doing now.
    Doing(&'static str),
    /// It could not go on.
    Failed(String),
    /// The city is ready.
    Ready(Box<Prepared>),
}

/// Gives the texture of a surface at a size in pixels: from photographs
/// where there are some, painted otherwise. Chosen by the composition root.
pub type Painter = Box<dyn Fn(Surface, u32) -> Texture + Send>;

/// Where the city and its textures come from, until the thread takes them,
/// and what the thread says. (Behind locks only because resources are
/// shared by systems.)
#[derive(Resource)]
pub struct Loader {
    work: Mutex<Option<(Box<dyn CitySource>, Painter)>>,
    notes: Mutex<Option<Receiver<Note>>>,
}

impl core::fmt::Debug for Loader {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Loader").finish_non_exhaustive()
    }
}

impl Loader {
    /// A loader that will read the city from `source` and its textures
    /// from `painter`.
    pub fn new(source: Box<dyn CitySource>, painter: Painter) -> Self {
        Self {
            work: Mutex::new(Some((source, painter))),
            notes: Mutex::new(None),
        }
    }
}

/// Why the city could not be shown.
#[derive(Resource, Debug)]
pub struct Failure(pub String);

/// The line that says what is being done.
#[derive(Component, Debug)]
struct Status;

/// See the [module docs](self).
#[derive(Debug)]
pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (begin, title_page))
            .add_systems(Update, follow.run_if(in_state(Screen::Loading)))
            .add_systems(OnEnter(Screen::Failed), failure_page);
    }
}

fn begin(
    loader: Res<Loader>,
    config: Res<ClientConfig>,
    mut commands: Commands,
    mut screen: ResMut<NextState<Screen>>,
) {
    let Some((source, painter)) = loader.work.lock().ok().and_then(|mut slot| slot.take()) else {
        return;
    };
    let (sender, receiver) = channel();
    let quality = config.quality;
    let work = move || {
        // A closed channel means the window is gone: nothing to tell anybody.
        let telling = sender.clone();
        let city = source.load(&mut |stage| drop(telling.send(Note::Doing(text::stage(stage)))));
        let note = match city {
            Ok(city) => {
                let say = |doing| {
                    let line = match doing {
                        Doing::Building => text::BUILDING_WORLD,
                        Doing::Painting => text::PAINTING,
                    };
                    drop(sender.send(Note::Doing(line)));
                };
                Note::Ready(Box::new(world_view::prepare(
                    Arc::new(city),
                    quality,
                    &painter,
                    say,
                )))
            }
            Err(problem) => Note::Failed(problem.to_string()),
        };
        drop(sender.send(note));
    };
    match std::thread::Builder::new()
        .name("city".to_owned())
        .spawn(work)
    {
        Ok(_) => {
            if let Ok(mut slot) = loader.notes.lock() {
                *slot = Some(receiver);
            }
        }
        Err(problem) => {
            commands.insert_resource(Failure(problem.to_string()));
            screen.set(Screen::Failed);
        }
    }
}

fn page() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(10),
            ..default()
        },
        BackgroundColor(palette::PAPER),
        // Above everything else the game may already have put on screen.
        GlobalZIndex(10),
    )
}

fn line(font: &Handle<Font>, size: f32, color: Color, content: &str) -> impl Bundle {
    (
        Text::new(content),
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

fn title_page(mut commands: Commands, fonts: Res<Fonts>) {
    commands.spawn((
        page(),
        DespawnOnExit(Screen::Loading),
        children![
            line(&fonts.title, 150.0, palette::INK, text::TITLE),
            (Node {
                height: px(60),
                ..default()
            },),
            (
                line(&fonts.body, 24.0, palette::INK, text::STARTING),
                Status
            ),
            (Node {
                height: px(120),
                ..default()
            },),
            line(&fonts.body, 16.0, palette::FADED, text::CREDIT),
        ],
    ));
}

fn failure_page(mut commands: Commands, fonts: Res<Fonts>, failure: Option<Res<Failure>>) {
    let why = failure.map_or_else(String::new, |failure| failure.0.clone());
    commands.spawn((
        page(),
        children![
            line(&fonts.title, 54.0, palette::INK, text::FAILED),
            (
                line(&fonts.body, 22.0, palette::INK, &why),
                Node {
                    max_width: percent(80),
                    ..default()
                }
            ),
            (Node {
                height: px(40),
                ..default()
            },),
            line(&fonts.body, 18.0, palette::FADED, text::FAILED_HINT),
        ],
    ));
}

/// Puts the explorer where the configuration asks, at the time it asks.
fn arrange(exploration: &mut Exploration, config: &ClientConfig) {
    let mut ask = |command: Command| {
        if let Err(refusal) = exploration.handle(command) {
            warn!("start-up request refused: {refusal}");
        }
    };
    if let Some(hours) = config.hours {
        ask(Command::SetTime(Daytime::new(
            Daytime::SUMMER_MORNING.day_of_year(),
            hours,
        )));
    }
    if let Some(view) = config.viewpoint {
        // Compass bearings grow clockwise, the walker's facing anticlockwise.
        let yaw = -view.bearing.to_radians();
        ask(Command::Stand {
            at: Vec2::new(view.east, view.north),
            yaw,
        });
        if view.height > 0.0 {
            ask(Command::Hover(view.height));
        }
        ask(Command::Look {
            yaw,
            pitch: view.pitch.to_radians(),
        });
    }
}

fn follow(
    loader: Res<Loader>,
    config: Res<ClientConfig>,
    mut status: Single<&mut Text, With<Status>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut screen: ResMut<NextState<Screen>>,
) {
    let Ok(notes) = loader.notes.lock() else {
        return;
    };
    let Some(notes) = notes.as_ref() else { return };
    for note in notes.try_iter() {
        match note {
            Note::Doing(what) => what.clone_into(&mut status.0),
            Note::Failed(problem) => {
                error!("the city cannot be shown: {problem}");
                commands.insert_resource(Failure(problem));
                screen.set(Screen::Failed);
            }
            Note::Ready(prepared) => {
                let Prepared {
                    city,
                    meshes: pieces,
                    crowns,
                    images: textures,
                    triangles,
                } = *prepared;
                info!(
                    "{}: {triangles} triangles in {} meshes, {} trees with {} crowns",
                    city.name(),
                    pieces.len(),
                    crowns.trees.len(),
                    crowns.models.len()
                );
                world_view::spawn(
                    &mut commands,
                    pieces,
                    crowns,
                    textures,
                    &mut meshes,
                    &mut images,
                    &mut materials,
                );
                let mut exploration = Exploration::begin(city);
                arrange(&mut exploration, &config);
                flow::begin(&mut commands, exploration);
                screen.set(Screen::Exploring);
            }
        }
    }
}
