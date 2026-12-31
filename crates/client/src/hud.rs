//! What is written over the city: where one is, which way one faces, what
//! time it is; the list of places and the facts about a building.
//!
//! One system fills every line from the [`Session`]; lines are told apart by
//! their [`Line`].

use bevy::prelude::*;
use rimini_app::domain::math::bearing_degrees;
use rimini_app::domain::walk::Mode;

use crate::config::ClientConfig;
use crate::flow::{Screen, Session, Step};
use crate::input::{PLACES_PER_PAGE, Panels};
use crate::look::{Fonts, palette};
use crate::text;

/// The height of the window the sizes below are meant for.
const DESIGN_HEIGHT: f32 = 1080.0;
/// Seconds the help stays on screen at the start.
const HELP_SECONDS: f32 = 14.0;

/// Which line of the interface a text is.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Street,
    Place,
    Compass,
    Clock,
    Position,
    Help,
    Paused,
    Places,
    Building,
}

/// A box that is shown only while something is open.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// With the rest of the interface.
    Always,
    /// While the list of places is open.
    Places,
    /// While the facts of a building are asked for and there is one in front.
    Building,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::Exploring), spawn)
            .add_systems(Update, scale)
            .add_systems(
                Update,
                (write, show)
                    .in_set(Step::View)
                    .run_if(in_state(Screen::Exploring)),
            );
    }
}

/// Everything is sized for a window 1080 pixels tall and scaled to the real one.
fn scale(window: Single<&Window>, mut scale: ResMut<UiScale>) {
    let fresh = (window.height() / DESIGN_HEIGHT).max(0.3);
    if (scale.0 - fresh).abs() > 1e-3 {
        scale.0 = fresh;
    }
}

fn label(font: &Handle<Font>, size: f32, color: Color, line: Line) -> impl Bundle {
    (
        Text::new(""),
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        TextShadow {
            offset: Vec2::splat(size * 0.06),
            color: Color::srgba(0.0, 0.0, 0.0, 0.8),
        },
        line,
    )
}

/// A column pinned to a corner of the screen.
fn corner(top: Option<f32>, bottom: Option<f32>, left: Option<f32>, right: Option<f32>) -> Node {
    let side = |value: Option<f32>| value.map_or(Val::Auto, Val::Px);
    Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        top: side(top),
        bottom: side(bottom),
        left: side(left),
        right: side(right),
        row_gap: px(2),
        ..default()
    }
}

fn boxed(node: Node) -> impl Bundle {
    (
        Node {
            padding: UiRect::axes(px(22), px(16)),
            border_radius: BorderRadius::all(px(8)),
            ..node
        },
        BackgroundColor(palette::SHADE),
    )
}

fn spawn(mut commands: Commands, fonts: Res<Fonts>) {
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        Shown::Always,
        children![
            (
                corner(Some(34.0), None, Some(44.0), None),
                children![
                    label(&fonts.title, 50.0, palette::CHALK, Line::Street),
                    label(&fonts.body, 24.0, palette::DUST, Line::Place),
                ],
            ),
            (
                Node {
                    align_items: AlignItems::End,
                    ..corner(Some(38.0), None, None, Some(44.0))
                },
                children![
                    label(&fonts.bold, 30.0, palette::CHALK, Line::Compass),
                    label(&fonts.body, 24.0, palette::DUST, Line::Clock),
                ],
            ),
            (
                corner(None, Some(30.0), Some(44.0), None),
                children![
                    label(&fonts.body, 17.0, palette::DUST, Line::Position),
                    (
                        Text::new(text::CREDIT),
                        TextFont {
                            font: fonts.body.clone().into(),
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(palette::DUST),
                    ),
                ],
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    bottom: px(78),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                children![label(&fonts.body, 17.0, palette::CHALK, Line::Help)],
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    top: percent(42),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                children![label(&fonts.title, 44.0, palette::CHALK, Line::Paused)],
            ),
            // The dot in the middle: what one is looking at.
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50),
                    top: percent(50),
                    width: px(4),
                    height: px(4),
                    margin: UiRect::all(px(-2)),
                    border_radius: BorderRadius::all(px(2)),
                    ..default()
                },
                BackgroundColor(palette::DUST),
            ),
            (
                boxed(corner(Some(150.0), None, Some(44.0), None)),
                Shown::Places,
                children![label(&fonts.body, 22.0, palette::CHALK, Line::Places)],
            ),
            (
                boxed(Node {
                    align_items: AlignItems::End,
                    ..corner(Some(150.0), None, None, Some(44.0))
                }),
                Shown::Building,
                children![label(&fonts.body, 22.0, palette::CHALK, Line::Building)],
            ),
        ],
    ));
}

/// The time of day as a clock shows it.
fn clock(hours: f32) -> String {
    let minutes = (hours.rem_euclid(24.0) * 60.0).round() as u32 % (24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// One page of the list of places, a line each, numbered by the key that goes there.
fn places_page(names: &[&str], page: usize) -> String {
    let pages = names.len().div_ceil(PLACES_PER_PAGE).max(1);
    let mut lines = vec![format!("{}  {}/{pages}", text::PLACES, page + 1)];
    lines.extend(
        names
            .iter()
            .skip(page * PLACES_PER_PAGE)
            .take(PLACES_PER_PAGE)
            .enumerate()
            .map(|(key, name)| format!("{}   {name}", key + 1)),
    );
    lines.push(text::PLACES_HINT.to_owned());
    lines.join("\n")
}

fn write(
    session: Res<Session>,
    panels: Res<Panels>,
    config: Res<ClientConfig>,
    time: Res<Time>,
    mut lines: Query<(&Line, &mut Text)>,
) {
    let exploration = &session.0;
    let walker = exploration.walker();
    let city = exploration.city();
    let sight = if panels.inspect {
        exploration.sight()
    } else {
        None
    };
    for (line, mut text) in &mut lines {
        let fresh = match line {
            Line::Street => exploration.street_name().unwrap_or_default().to_owned(),
            Line::Place => match exploration.place_name() {
                Some(place) => place.to_owned(),
                None if config.invented => text::NOT_REAL.to_owned(),
                None => String::new(),
            },
            Line::Compass => {
                let bearing = bearing_degrees(walker.yaw());
                format!(
                    "{}  {:03.0}°",
                    text::wind(bearing),
                    bearing.rem_euclid(360.0)
                )
            }
            Line::Clock => clock(exploration.daytime().hours()),
            Line::Position => {
                let here = exploration.position();
                let mode = match walker.mode() {
                    Mode::Walking => text::WALKING,
                    Mode::Flying => text::FLYING,
                };
                format!(
                    "{}   {:.5}° N  {:.5}° E   {mode}",
                    city.name(),
                    here.lat(),
                    here.lon()
                )
            }
            Line::Help if time.elapsed_secs() < HELP_SECONDS || panels.paused => {
                text::HELP.to_owned()
            }
            Line::Paused if panels.paused => text::PAUSED.to_owned(),
            // Nothing to say right now.
            Line::Help | Line::Paused => String::new(),
            Line::Places => match panels.places {
                Some(page) => {
                    let names: Vec<&str> = city
                        .places()
                        .iter()
                        .map(|place| place.name.as_str())
                        .collect();
                    places_page(&names, page)
                }
                None => String::new(),
            },
            Line::Building => match &sight {
                Some(sight) => {
                    let building = sight.building;
                    let floors = if building.levels() == 1 {
                        text::FLOOR
                    } else {
                        text::FLOORS
                    };
                    let mut facts = Vec::new();
                    facts.extend(building.name().map(str::to_owned));
                    facts.push(format!(
                        "{}, {} {floors}",
                        text::kind(building.kind()),
                        building.levels()
                    ));
                    facts.push(text::finish(building.finish()).to_owned());
                    facts.push(format!(
                        "{} {:.1} m ({})",
                        text::EAVES,
                        building.eaves(),
                        text::height_source(building.height_source())
                    ));
                    facts.push(building.id().to_string());
                    facts.join("\n")
                }
                None => String::new(),
            },
        };
        if text.0 != fresh {
            text.0 = fresh;
        }
    }
}

fn show(session: Res<Session>, panels: Res<Panels>, mut boxes: Query<(&Shown, &mut Visibility)>) {
    for (shown, mut visibility) in &mut boxes {
        let visible = match shown {
            Shown::Always => panels.hud,
            Shown::Places => panels.places.is_some(),
            Shown::Building => panels.inspect && session.0.sight().is_some(),
        };
        let fresh = if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != fresh {
            *visibility = fresh;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_shows_hours_and_minutes() {
        assert_eq!(clock(10.0), "10:00");
        assert_eq!(clock(17.5), "17:30");
        assert_eq!(clock(23.999), "00:00");
        assert_eq!(clock(-0.25), "23:45");
    }

    #[test]
    fn the_list_of_places_is_shown_a_page_at_a_time() {
        let names: Vec<String> = (1..=11).map(|n| format!("Piazza {n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let first = places_page(&names, 0);
        assert!(first.starts_with("Luoghi  1/2\n1   Piazza 1\n"));
        assert!(first.contains("9   Piazza 9") && !first.contains("Piazza 10"));
        let second = places_page(&names, 1);
        assert!(
            second.contains("1   Piazza 10\n2   Piazza 11\n")
                && second.ends_with(text::PLACES_HINT)
        );
    }
}
