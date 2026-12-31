//! The eyes and the light: the camera that follows the walker, the sky and
//! the sun that follows the time of day.

use bevy::anti_alias::fxaa::Fxaa;
use bevy::anti_alias::smaa::Smaa;
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::light_consts::lux;
use bevy::light::{
    Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder,
    DirectionalLightShadowMap, SunDisk,
};
use bevy::pbr::{AtmosphereSettings, DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use rimini_app::domain::walk::PITCH_LIMIT;

use crate::config::{ClientConfig, Quality};
use crate::flow::{PendingLook, Screen, Session, Step, Steps};
use crate::look::palette;

/// The camera through which the city is seen.
#[derive(Component, Debug)]
pub struct Eyes;

/// The sun.
#[derive(Component, Debug)]
struct Sunlight {
    /// Its light at noon, in lux.
    full: f32,
}

/// Vertical field of view: wide enough to feel the narrow streets.
const FIELD_OF_VIEW: f32 = 1.05;
/// Light of the sun when there is no atmosphere to filter it, in lux.
const PLAIN_SUNLIGHT: f32 = 11_000.0;
/// Light thrown back into the shade by sunlit walls and pavings, under a real sky.
const BOUNCED_LIGHT: f32 = 2_600.0;
/// Light of the sky when there is no atmosphere to give it.
const PLAIN_SKYLIGHT: f32 = 1_600.0;

/// See the [module docs](self).
#[derive(Debug)]
pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        let quality = app
            .world()
            .get_resource::<ClientConfig>()
            .map_or(Quality::High, |config| config.quality);
        app.insert_resource(ClearColor(palette::SKY))
            .insert_resource(DirectionalLightShadowMap {
                size: match quality {
                    Quality::Low => 1024,
                    Quality::Medium => 2048,
                    Quality::High => 4096,
                },
            })
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (follow_walker, follow_sun)
                    .in_set(Step::View)
                    .run_if(in_state(Screen::Exploring)),
            );
    }
}

fn setup(
    mut commands: Commands,
    config: Res<ClientConfig>,
    mut mediums: ResMut<Assets<ScatteringMedium>>,
) {
    let quality = config.quality;
    let real_sky = quality != Quality::Low;
    let mut camera = commands.spawn((
        Camera3d::default(),
        Eyes,
        Hdr,
        Msaa::Off,
        Projection::Perspective(PerspectiveProjection {
            fov: FIELD_OF_VIEW,
            near: 0.1,
            far: 12_000.0,
            ..default()
        }),
        Tonemapping::TonyMcMapface,
        Transform::from_xyz(0.0, 40.0, 0.0),
    ));
    if real_sky {
        // Light in real units: the exposure of a sunny day.
        camera.insert((
            AtmosphereSettings::default(),
            AtmosphereEnvironmentMapLight::default(),
            Exposure { ev100: 13.2 },
            Bloom::NATURAL,
        ));
    } else {
        camera.insert(DistanceFog {
            color: Color::srgb(0.72, 0.8, 0.9),
            falloff: FogFalloff::from_visibility_squared(2600.0),
            ..default()
        });
    }
    match quality {
        Quality::Low => {
            camera.insert(Fxaa::default());
        }
        Quality::Medium => {
            camera.insert(Smaa::default());
        }
        Quality::High => {
            camera.insert((
                TemporalAntiAliasing::default(),
                ScreenSpaceAmbientOcclusion::default(),
            ));
        }
    }

    let full = if real_sky {
        lux::RAW_SUNLIGHT
    } else {
        PLAIN_SUNLIGHT
    };
    let mut sun = commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: quality != Quality::Low,
            illuminance: full,
            ..default()
        },
        Sunlight { full },
        CascadeShadowConfigBuilder {
            num_cascades: if quality == Quality::High { 4 } else { 3 },
            first_cascade_far_bound: 14.0,
            maximum_distance: if quality == Quality::High {
                320.0
            } else {
                180.0
            },
            ..default()
        }
        .build(),
        Transform::from_xyz(0.3, 1.0, 0.4).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    if real_sky {
        sun.insert(SunDisk::EARTH);
        commands.spawn(Atmosphere::earth(
            mediums.add(ScatteringMedium::earth(256, 256)),
        ));
        // The sky itself lights the shade; a little warm light stands for
        // what sunlit walls and pavings throw back, or shade would be blue.
        commands.insert_resource(GlobalAmbientLight {
            color: Color::srgb(1.0, 0.93, 0.82),
            brightness: BOUNCED_LIGHT,
            ..default()
        });
    } else {
        commands.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.8, 0.88, 1.0),
            brightness: PLAIN_SKYLIGHT,
            ..default()
        });
    }
}

fn follow_walker(
    session: Res<Session>,
    steps: Res<Steps>,
    look: Res<PendingLook>,
    time: Res<Time<Fixed>>,
    mut eyes: Single<&mut Transform, With<Eyes>>,
) {
    let walker = session.0.walker();
    // The mouse turns the view at once; the walker catches up at its next step.
    let yaw = walker.yaw() + look.turn;
    let pitch = (walker.pitch() + look.tilt).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    eyes.translation = steps.blended(time.overstep_fraction());
    eyes.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
}

fn follow_sun(
    session: Res<Session>,
    mut sun: Single<(&mut Transform, &mut DirectionalLight, &Sunlight)>,
) {
    let now = session.0.sun();
    let (transform, light, sunlight) = &mut *sun;
    // Light travels from the sun: the opposite of the direction towards it.
    transform.look_to(-now.direction, Vec3::Y);
    // In the last few degrees above the horizon the sun fades out.
    let fresh = sunlight.full * (now.elevation / 0.07).clamp(0.0, 1.0);
    if (light.illuminance - fresh).abs() > f32::EPSILON {
        light.illuminance = fresh;
    }
}
