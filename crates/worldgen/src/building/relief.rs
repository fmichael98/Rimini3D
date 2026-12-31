//! Figures carved over the door of a church: one that stands in the middle
//! with a hand raised, one on each side that kneels to it. They are nobody:
//! what one reads from the square is a relief over a door, not whose.

use glam::{Vec2, Vec3};
use rimini_domain::matter::Matter;

use super::WallPlane;
use crate::carved::{Stand, Volume, figure};
use crate::mesh::{Chunk, Surface, Tint};

/// How near two volumes melt into each other and how fine the skin is, in
/// shares of the radius of the arch over them.
const SKIN: (f32, f32) = (0.055, 0.042);
/// How far out of its ground the relief goes at most, in the same shares.
const OUT: f32 = 0.115;

fn limb(from: (f32, f32), to: (f32, f32), thick: f32, thin: f32) -> Volume {
    let deep = OUT * 0.45;
    Volume::Limb(
        Vec3::new(from.0, from.1, deep),
        Vec3::new(to.0, to.1, deep),
        thick,
        thin,
    )
}

fn egg(at: (f32, f32), wide: f32, high: f32, deep: f32) -> Volume {
    Volume::Egg(
        Vec3::new(at.0, at.1, OUT * 0.4),
        Vec3::new(wide, high, deep),
    )
}

/// The figure in the middle: a long robe, a cope over the shoulders, a tall
/// cap, a staff.
fn standing() -> Vec<Volume> {
    vec![
        egg((0.0, 0.22), 0.2, 0.34, OUT),
        egg((0.0, 0.5), 0.17, 0.24, OUT),
        limb((-0.17, 0.02), (-0.09, 0.5), 0.05, 0.05),
        limb((0.17, 0.02), (0.09, 0.5), 0.05, 0.05),
        limb((0.0, 0.03), (0.02, 0.4), 0.045, 0.03),
        // A hand up, the other on the staff.
        limb((-0.12, 0.56), (-0.25, 0.5), 0.05, 0.04),
        limb((-0.25, 0.5), (-0.24, 0.66), 0.04, 0.03),
        limb((0.12, 0.56), (0.25, 0.46), 0.05, 0.04),
        limb((0.27, 0.05), (0.27, 0.78), 0.018, 0.018),
        // Head and cap.
        egg((0.0, 0.73), 0.065, 0.08, OUT * 0.9),
        limb((0.0, 0.8), (0.0, 0.9), 0.055, 0.015),
    ]
}

/// Who kneels at his side; `side` is -1 on the left and 1 on the right.
fn kneeling(side: f32) -> Vec<Volume> {
    let at = |x: f32, y: f32| (side * x, y);
    vec![
        limb(at(0.72, 0.05), at(0.5, 0.09), 0.08, 0.09),
        limb(at(0.6, 0.12), at(0.54, 0.34), 0.11, 0.08),
        limb(at(0.54, 0.33), at(0.38, 0.4), 0.045, 0.03),
        egg(at(0.53, 0.46), 0.06, 0.07, OUT * 0.8),
        // The hem of the robe, and a low shape behind him.
        limb(at(0.8, 0.03), at(0.44, 0.03), 0.045, 0.05),
        egg(at(0.84, 0.1), 0.07, 0.12, OUT * 0.5),
    ]
}

/// Carves them on a plane: `foot` is the middle of the sill they stand on,
/// `radius` that of the arch over them.
pub(super) fn relief(
    plane: &WallPlane,
    foot: Vec2,
    radius: f32,
    out: f32,
    tint: Tint,
    chunk: &mut Chunk,
) {
    let mut volumes = standing();
    volumes.extend(kneeling(-1.0));
    volumes.extend(kneeling(1.0));
    let volumes: Vec<Volume> = volumes
        .into_iter()
        .map(|volume| volume.scaled(radius))
        .collect();
    let stand = Stand {
        at: plane.at(foot.x, foot.y, out),
        axes: [plane.along, Vec3::Y, plane.normal],
    };
    let surface = Surface::Marble;
    let mesh = chunk.made_of(surface, Matter::Stone);
    figure(
        mesh,
        &volumes,
        (SKIN.0 * radius, SKIN.1 * radius),
        &stand,
        (surface.tile_metres(), tint),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_figures_stay_under_their_arch_and_in_front_of_their_ground() {
        let plane = WallPlane::new(Vec2::ZERO, Vec2::X, 0.0);
        let mut chunk = Chunk::default();
        relief(&plane, Vec2::new(5.0, 6.0), 1.5, -0.3, [1.0; 4], &mut chunk);
        let mut highest = 0.0_f32;
        for (_, mesh) in chunk.surfaces() {
            for point in &mesh.positions {
                let from = Vec2::new(point[0] - 5.0, point[1] - 6.0);
                assert!(from.y > -1e-3 && from.length() < 1.5, "{from}");
                assert!(point[2] < -0.3 + 0.3, "{}", point[2]);
                highest = highest.max(from.y);
            }
        }
        assert!(highest > 1.2);
        let triangles = chunk.triangle_count();
        assert!((300..6000).contains(&triangles), "{triangles}");
    }
}
