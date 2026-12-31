//! Lids and grates in the ground: iron let into the paving, level with it.
//!
//! They are laid before what they are let into (those of the roads a kerb
//! lower, once the low ground is known: else it would have a kerb round
//! every lid), and what lies around them is cut
//! to go round, as a paviour does. A lid is a frame with its plate, and a
//! ring cast on the plate; a grate has its slots, dark because one looks
//! down into the drain.

use glam::Vec2;
use rimini_domain::city::{City, KERB};
use rimini_domain::cover::Cover;

use super::{Grains, Laying, Skin, bar, circle, is_on_the_road};
use crate::mesh::{Surface, Tint};
use crate::plan::{Region, difference};

/// Cast iron: the frame worn bright by the traffic, the plate, and the dark
/// one sees through a slot.
const IRON: [Tint; 3] = [
    [0.17, 0.165, 0.16, 1.0],
    [0.1, 0.098, 0.095, 1.0],
    [0.012, 0.012, 0.012, 1.0],
];
/// How wide a frame is, as a part of the lid, and the most it is in metres.
const FRAME: (f32, f32) = (0.1, 0.05);
/// The ring cast on a round plate: its two radii as a part of the plate's.
const CAST: (f32, f32) = (0.55, 0.68);
/// The slots of a grate: how wide each is, how far one is from the next, in
/// metres, and how much of the width of the plate they take.
const SLOTS: (f32, f32, f32) = (0.03, 0.065, 0.78);

/// A circle as a region.
fn disc(centre: Vec2, radius: f32) -> Region {
    vec![circle(centre, radius)]
}

/// The parts of a cover, each with its iron: what comes first stays whole.
fn parts(cover: &Cover) -> Vec<(Vec<Region>, Tint)> {
    let [bright, plain, dark] = IRON;
    match *cover {
        Cover::Round { centre, diameter } => {
            let whole = diameter * 0.5;
            let plate = whole - (diameter * FRAME.0).min(FRAME.1);
            let cast = difference(
                &[disc(centre, plate * CAST.1)],
                &[disc(centre, plate * CAST.0)],
            );
            vec![
                (cast, bright),
                (vec![disc(centre, plate)], plain),
                (vec![disc(centre, whole)], bright),
            ]
        }
        Cover::Grate {
            centre,
            along,
            size: (long, wide),
        } => {
            let edge = (long.min(wide) * FRAME.0).min(FRAME.1);
            let (slot, step, share) = SLOTS;
            let count = ((long - 2.0 * edge) / step).floor().max(1.0);
            let slots = (0..count as u16)
                .map(|index| {
                    let out = (f32::from(index) - (count - 1.0) * 0.5) * step;
                    let half = (wide - 2.0 * edge) * share * 0.5;
                    bar(centre + along * out, along, slot * 0.5, half)
                })
                .collect();
            vec![
                (slots, dark),
                (vec![bar(centre, along, long * 0.5, wide * 0.5)], plain),
            ]
        }
    }
}

/// Which lids and grates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Where {
    /// Those let into the stone, level with the doorsteps.
    Paving,
    /// Those of the carriageways, a kerb lower.
    Road,
}

/// Lays the lids and the grates of a city that lie there.
pub(super) fn lay(city: &City, there: Where, grains: &Grains, skin: &mut Skin) {
    let height = match there {
        Where::Paving => 0.0,
        Where::Road => -KERB,
    };
    let lies_there =
        |cover: &&Cover| is_on_the_road(city, cover.centre()) == (there == Where::Road);
    for cover in city.covers().iter().filter(lies_there) {
        for (region, tint) in parts(cover) {
            skin.claim(
                &region,
                Laying {
                    height,
                    surface: Surface::Metal,
                    tint,
                    grain: grains.town,
                    walked: false,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::area;

    #[test]
    fn a_lid_is_a_frame_with_its_plate_and_a_grate_has_slots() {
        let lid = parts(&Cover::round(Vec2::ONE, 0.6).expect("a lid"));
        assert_eq!(lid.len(), 3);
        // The whole of it is a circle of sixty centimetres, near enough.
        let whole = area(&lid[2].0);
        assert!((whole - 0.283).abs() < 0.01, "{whole} m2");
        let grate = parts(&Cover::grate(Vec2::ONE, Vec2::X, (0.4, 0.4)).expect("a grate"));
        assert_eq!(grate[0].0.len(), 4);
        assert!(area(&grate[0].0) < area(&grate[1].0) * 0.5);
        for slot in &grate[0].0 {
            assert!(slot[0].iter().all(|corner| {
                let out = Vec2::from_array(*corner) - Vec2::ONE;
                out.abs().max_element() < 0.2
            }));
        }
    }
}
