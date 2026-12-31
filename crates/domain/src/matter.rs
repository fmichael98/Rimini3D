//! What things are made of: not how they look (that is the surface they
//! are drawn with) but what they are, for whatever happens to them in the
//! game: a bullet, a car, a shader that wets them or chips them.
//!
//! A cornice of stone may be drawn with the texture of plaster and still be
//! stone; a pane and its frame are one texture and two matters. So every
//! piece of the world says its matter on its own.

/// How a matter gives way when something hits it hard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Break {
    /// Chips fly off and a pit is left: stone, brick, marble, terracotta.
    Chips,
    /// A skin crumbles and shows what is under it: plaster, paint.
    Crumbles,
    /// It shatters: glass.
    Shatters,
    /// It splinters: wood.
    Splinters,
    /// It dents or is pierced and rings: metal.
    Dents,
    /// It is ploughed or scattered: asphalt, gravel, earth.
    Scatters,
    /// It lets through and closes again: water, leaves.
    Yields,
}

/// What a piece of the world is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Matter {
    /// Plaster on a wall (what is under it is the wall's business).
    Plaster,
    /// Fired brick, bare.
    Brick,
    /// Building stone: Istrian stone, sandstone, dressed blocks.
    Stone,
    /// Marble, carved or in slabs.
    Marble,
    /// Roof tiles and other fired clay that is not a wall.
    Terracotta,
    /// Glass.
    Glass,
    /// Timber: doors, shutters, beams, benches, the trunk of a tree.
    Wood,
    /// Iron and steel: railings, lamps, downpipes.
    Iron,
    /// Bronze: statues, spouts, bells.
    Bronze,
    /// Stone laid to walk on: setts, slabs, kerbs.
    Paving,
    /// Asphalt, and the paint on it.
    Asphalt,
    /// Gravel.
    Gravel,
    /// Earth with what grows low on it: lawns, flowerbeds.
    Earth,
    /// Water.
    Water,
    /// Leaves: crowns of trees, hedges.
    Foliage,
}

impl Matter {
    /// Every matter, in a fixed order.
    pub const ALL: [Self; 15] = [
        Self::Plaster,
        Self::Brick,
        Self::Stone,
        Self::Marble,
        Self::Terracotta,
        Self::Glass,
        Self::Wood,
        Self::Iron,
        Self::Bronze,
        Self::Paving,
        Self::Asphalt,
        Self::Gravel,
        Self::Earth,
        Self::Water,
        Self::Foliage,
    ];

    /// A short lower-case name: for files and messages.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Plaster => "plaster",
            Self::Brick => "brick",
            Self::Stone => "stone",
            Self::Marble => "marble",
            Self::Terracotta => "terracotta",
            Self::Glass => "glass",
            Self::Wood => "wood",
            Self::Iron => "iron",
            Self::Bronze => "bronze",
            Self::Paving => "paving",
            Self::Asphalt => "asphalt",
            Self::Gravel => "gravel",
            Self::Earth => "earth",
            Self::Water => "water",
            Self::Foliage => "foliage",
        }
    }

    /// The matter with this short name.
    pub fn named(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|matter| matter.slug() == slug)
    }

    /// How it gives way when something hits it hard.
    pub fn breaks(self) -> Break {
        match self {
            Self::Brick | Self::Stone | Self::Marble | Self::Terracotta | Self::Paving => {
                Break::Chips
            }
            Self::Plaster => Break::Crumbles,
            Self::Glass => Break::Shatters,
            Self::Wood => Break::Splinters,
            Self::Iron | Self::Bronze => Break::Dents,
            Self::Asphalt | Self::Gravel | Self::Earth => Break::Scatters,
            Self::Water | Self::Foliage => Break::Yields,
        }
    }

    /// Whether a body is stopped by it (a wall, a trunk) or goes through
    /// (water, leaves, a pane that breaks).
    pub fn stops(self) -> bool {
        !matches!(self.breaks(), Break::Yields | Break::Shatters)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_matter_has_its_own_name_and_is_found_by_it() {
        let names: HashSet<&str> = Matter::ALL.iter().map(|matter| matter.slug()).collect();
        assert_eq!(names.len(), Matter::ALL.len());
        for matter in Matter::ALL {
            assert_eq!(Matter::named(matter.slug()), Some(matter));
        }
        assert_eq!(Matter::named("butter"), None);
    }

    #[test]
    fn what_is_hit_gives_way_in_its_own_manner() {
        assert_eq!(Matter::Stone.breaks(), Break::Chips);
        assert_eq!(Matter::Plaster.breaks(), Break::Crumbles);
        assert_eq!(Matter::Glass.breaks(), Break::Shatters);
        assert_eq!(Matter::Wood.breaks(), Break::Splinters);
        assert_eq!(Matter::Bronze.breaks(), Break::Dents);
        assert_eq!(Matter::Asphalt.breaks(), Break::Scatters);
        // A wall stops a car, a hedge and a pane do not.
        assert!(Matter::Brick.stops() && Matter::Iron.stops() && Matter::Wood.stops());
        assert!(!Matter::Foliage.stops() && !Matter::Water.stops() && !Matter::Glass.stops());
    }
}
