//! The small things of the town told apart from it: benches, pots, baskets,
//! posts, lamps, bushes. Drawn they are part of the city like everything
//! else; whoever plays in it wants to push them, break them, take them away,
//! and has to have each of them in hand.

use glam::Vec3;
use rimini_domain::bollard::BollardShape;
use rimini_domain::city::{Barrier, Prop, PropKind};
use rimini_domain::shrubs::Shrubs;

use crate::mesh::{Chunk, World};

/// What a small thing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LooseKind {
    /// A bench of wood and iron.
    Bench,
    /// A bench of stone in one piece.
    StoneBench,
    /// A waste basket.
    Basket,
    /// A pot with what grows in it.
    Pot,
    /// A post of iron that keeps the wheels away.
    Post,
    /// A ball of iron.
    Ball,
    /// A post of stone.
    StonePost,
    /// A chain from one post to the next.
    Chain,
    /// A street lamp with its lantern.
    Lamp,
    /// A bed of bushes.
    Bushes,
    /// A hedge.
    Hedge,
}

impl LooseKind {
    /// Its name in the data, in Italian like all of them.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Bench => "panchina",
            Self::StoneBench => "panchina_di_pietra",
            Self::Basket => "cestino",
            Self::Pot => "vaso",
            Self::Post => "paletto",
            Self::Ball => "sfera",
            Self::StonePost => "paracarro",
            Self::Chain => "catena",
            Self::Lamp => "lampione",
            Self::Bushes => "cespugli",
            Self::Hedge => "siepe",
        }
    }

    /// What a thing of the street is, if it is a small one. Trees, piers and
    /// fountains stay where they are; so do the piles in the water.
    pub(crate) fn of(prop: &Prop) -> Option<Self> {
        match prop.kind {
            PropKind::Bench => Some(Self::Bench),
            PropKind::StoneBench(_) => Some(Self::StoneBench),
            PropKind::Basket => Some(Self::Basket),
            PropKind::Planter(_) => Some(Self::Pot),
            PropKind::Lamp
            | PropKind::TwinLamp(..)
            | PropKind::HookLamp(..)
            | PropKind::Lantern(_) => Some(Self::Lamp),
            PropKind::Bollard(made) => match made.shape() {
                BollardShape::Post => Some(Self::Post),
                BollardShape::Ball => Some(Self::Ball),
                BollardShape::Stone => Some(Self::StonePost),
                BollardShape::Pile | BollardShape::PileWithRing => None,
            },
            _ => None,
        }
    }
}

/// What of the city a small thing is, to ask the city about it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origin<'a> {
    /// A thing of the street.
    Prop(&'a Prop),
    /// A hedge, a chain.
    Barrier(&'a Barrier),
    /// A bed of bushes.
    Shrubs(&'a Shrubs),
}

/// A small thing, whole and by itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Loose<'a> {
    /// What it is.
    pub kind: LooseKind,
    /// Which one of the city it is.
    pub origin: Origin<'a>,
    /// Where it stands: the middle of its foot, in the world.
    pub foot: Vec3,
    /// What it is drawn with, measured from its foot.
    pub mesh: Chunk,
}

/// Builds a small thing in a world of its own and takes it out of there.
/// Nothing if trees grew in it: their crowns belong to the grove of the city.
pub(crate) fn apart(
    (kind, origin): (LooseKind, Origin<'_>),
    foot: Vec3,
    build: impl FnOnce(&mut World),
) -> Option<Loose<'_>> {
    let mut own = World::default();
    build(&mut own);
    if !own.grove().trees().is_empty() {
        return None;
    }
    let mut mesh = Chunk::default();
    for (_, chunk) in own.into_chunks() {
        mesh.take(chunk);
    }
    mesh.shift(-foot);
    Some(Loose {
        kind,
        origin,
        foot,
        mesh,
    })
}
