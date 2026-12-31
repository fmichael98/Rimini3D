//! A church of brick wrapped in marble and left unfinished, built as it was
//! measured (`rimini_domain::basilica`): the plinth ([`plinth`]), the front
//! with its half columns ([`order`]), its arches ([`arches`]) and its
//! doorway ([`portal`]), the entablature that comes forward over the columns
//! ([`entablature`]), the wall that stopped over it ([`unfinished`]), the
//! flanks ([`flank`]), the old church behind ([`old`]) and its bell tower
//! ([`bell`]).
//!
//! It is one of a kind, and it is built block by block ([`stones`]): the
//! courses are those of the photographs, no picture of a wall is repeated.
//! What is carved on the real one (names, arms, faces) is here leaves and
//! empty shields.
//!
//! Heights are above the ground before the front. The frame has `x` along
//! the front, to the right of who looks at it, and `z` towards him.

mod arches;
mod bell;
mod ending;
mod entablature;
mod flank;
mod kit;
mod landing;
mod old;
mod order;
mod plinth;
mod portal;
mod rubble;
mod stones;
#[cfg(test)]
mod tests;
mod unfinished;
mod weather;
mod wreath;

use rimini_domain::basilica::{Basilica, BasilicaSpec};
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;

use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, tint};
use crate::monuments::Frame;

type Span = (f32, f32);

/// The lead and the slates that keep the rain off a ledge.
const LEAD: Tint = [0.1, 0.1, 0.105, 1.0];
/// Iron: bars, crosses.
const IRON: Tint = [0.02, 0.02, 0.022, 1.0];
/// What is behind a window.
const NIGHT: Tint = [0.012, 0.013, 0.016, 1.0];
/// The tiles of the roofs, sixty years in the sun.
const TILES: Tint = [0.62, 0.42, 0.3, 1.0];

/// What the church is made of, each for its material.
#[derive(Default)]
struct Parts {
    marble: MeshBuffer,
    carving: MeshBuffer,
    films: MeshBuffer,
    /// Bricks eaten by the rain.
    eaten: MeshBuffer,
    /// Broken stone and old brick, each piece with its colour.
    rough: MeshBuffer,
    brick: MeshBuffer,
    /// The brick of before the marble: red, pale and burnt, side by side.
    old: MeshBuffer,
    plaster: MeshBuffer,
    tiles: MeshBuffer,
    lead: MeshBuffer,
    iron: MeshBuffer,
    glass: MeshBuffer,
    wood: MeshBuffer,
}

/// The church, where it stands, and its colours.
struct Site<'a> {
    church: &'a Basilica,
    measures: &'a BasilicaSpec,
    frame: Frame,
    stone: Tint,
    brick: Tint,
    seed: u64,
}

impl Site<'_> {
    /// Chance of its own for a part of the church, always the same.
    fn chance(&self, part: u64) -> DetRng {
        DetRng::new(self.seed ^ part.wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    /// A brick as light and as warm as its part of that of the church, for
    /// each of the three colours.
    fn brick_as(&self, part: [f32; 3]) -> Tint {
        [
            self.brick[0] * part[0],
            self.brick[1] * part[1],
            self.brick[2] * part[2],
            1.0,
        ]
    }

    /// The frame of a flank, seen from outside it, with its `x` along the
    /// flank and its `z` out of it. For the right one (`hand` = 1) `x` grows
    /// away from the front, for the left one (`hand` = -1) towards it:
    /// `along * hand` is the place so far from the front on either.
    fn flank(&self, hand: f32, half: f32) -> Frame {
        Frame {
            origin: self.frame.at(half * hand, 0.0, 0.0),
            x: self.frame.z * -hand,
            z: self.frame.x * hand,
        }
    }
}

/// Builds the church into its chunk.
pub(crate) fn build(church: &Basilica, seed: u64, chunk: &mut Chunk) {
    let measures = church.measures();
    let site = Site {
        church,
        measures,
        frame: Frame {
            origin: to_world(measures.foot, 0.0),
            x: to_world(church.along(), 0.0),
            z: to_world(measures.towards, 0.0),
        },
        stone: tint(measures.stone),
        brick: tint(measures.brick),
        seed,
    };
    let mut parts = Parts::default();
    site.plinth(&mut parts);
    site.arches(&mut parts);
    site.order(&mut parts);
    site.entablature(&mut parts);
    site.portal(&mut parts);
    site.unfinished(&mut parts);
    for hand in [-1.0, 1.0] {
        site.side(hand, &mut parts);
    }
    site.old_church(&mut parts);
    site.bell_tower(&mut parts);
    site.weather(&mut parts);
    for (surface, matter, mesh) in [
        (Surface::Marble, Matter::Stone, parts.marble),
        (Surface::Carving, Matter::Stone, parts.carving),
        (Surface::Sandstone, Matter::Stone, parts.rough),
        (Surface::PaleBrick, Matter::Brick, parts.brick),
        (Surface::PatchedBrick, Matter::Brick, parts.old),
        (Surface::WornBrick, Matter::Brick, parts.eaten),
        (Surface::Plaster, Matter::Plaster, parts.plaster),
        (Surface::RoofTiles, Matter::Terracotta, parts.tiles),
        (Surface::Plaster, Matter::Iron, parts.lead),
        (Surface::Metal, Matter::Iron, parts.iron),
        (Surface::Plaster, Matter::Glass, parts.glass),
        (Surface::Wood, Matter::Wood, parts.wood),
        (Surface::Stains, Matter::Stone, parts.films),
    ] {
        chunk.made_of(surface, matter).append(&mesh);
    }
}
