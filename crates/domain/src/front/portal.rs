//! What dresses the doorway of a narrow body between two palaces, when it is
//! more than an arch in a wall: blocks of stone at its jambs, a band around
//! the arch that widens towards its point with a few white stones in it, a
//! flat arch of bricks across the whole front over it, a gate of iron bars.
//! The wing between the Arengo and the Palazzo del Podestà has them all.
//!
//! Heights are above the floor of the portico, like all those of a front.

/// The narrowest and the widest jamb of stone, in metres.
pub const JAMBS: (f32, f32) = (0.05, 1.0);
/// The lowest gate one does not step over, and the highest.
pub const GATE: (f32, f32) = (0.8, 5.0);

/// See the module.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Portal {
    /// How wide the blocks of stone at each side of the opening are.
    pub jambs: f32,
    /// How wide the band around the arch is at its point; where the arch
    /// springs it is as wide as the archivolt says.
    pub band: f32,
    /// How wide the white stones in that band are: one at the point, one
    /// half way up each side.
    pub stones: f32,
    /// The flat arch over it.
    pub hood: Option<Hood>,
    /// How high its gate is: one sees over it and through it, and does not
    /// walk in.
    pub gate: Option<f32>,
}

/// A flat arch of bricks from end to end of a narrow front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hood {
    /// How high its lower edge is at the two ends of the front.
    pub foot: f32,
    /// How high its lower edge is in the middle.
    pub crown: f32,
    /// How wide the band is.
    pub width: f32,
}

impl Hood {
    /// Over a front so long: the height of the centre of its circle, and
    /// the radius of its lower edge.
    pub fn circle(&self, length: f32) -> (f32, f32) {
        let (half, rise) = (length * 0.5, self.crown - self.foot);
        let radius = (half * half + rise * rise) / (2.0 * rise);
        (self.crown - radius, radius)
    }

    /// How high its lower and its upper edge are, `aside` from the middle.
    pub fn edges(&self, length: f32, aside: f32) -> (f32, f32) {
        let (centre, radius) = self.circle(length);
        let edge = |radius: f32| centre + (radius * radius - aside * aside).max(0.0).sqrt();
        (edge(radius), edge(radius + self.width))
    }
}

impl Portal {
    /// Whether it is on a front `length` long whose arch springs at
    /// `springing`, is `half` as wide on each side, has a band `archivolt`
    /// wide around it and its point at `crown`; `cornice` is where the wall
    /// over the arch begins and `top` where it ends.
    pub(super) fn fits(
        &self,
        (length, half): (f32, f32),
        (springing, crown, archivolt): (f32, f32, f32),
        (cornice, top): (f32, f32),
    ) -> bool {
        let hood = self.hood.is_none_or(|hood| {
            hood.foot >= springing
                && hood.crown > hood.foot + 0.05
                && hood.crown - hood.foot <= length * 0.5
                && (0.05..=1.0).contains(&hood.width)
                && hood.crown + hood.width <= top
        });
        let gate = |high: f32| (GATE.0..=GATE.1).contains(&high) && high <= crown;
        (JAMBS.0..=JAMBS.1).contains(&self.jambs)
            && self.jambs <= length * 0.5 - half + 1e-3
            && self.band >= archivolt
            && crown + self.band <= cornice + 1e-3
            && (0.0..=1.0).contains(&self.stones)
            && hood
            && self.gate.is_none_or(gate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOOD: Hood = Hood {
        foot: 4.37,
        crown: 4.85,
        width: 0.28,
    };

    #[test]
    fn a_flat_arch_goes_from_end_to_end_through_its_highest_point() {
        let (low, high) = HOOD.edges(2.69, 0.0);
        assert!((low - 4.85).abs() < 1e-4 && (high - 5.13).abs() < 1e-4);
        let (low, high) = HOOD.edges(2.69, 1.345);
        assert!((low - 4.37).abs() < 1e-3, "{low}");
        assert!(high > low + 0.28, "square to the curve it is as wide");
    }

    #[test]
    fn a_portal_that_does_not_hold_on_its_front_is_refused() {
        let portal = Portal {
            jambs: 0.3,
            band: 0.75,
            stones: 0.24,
            hood: Some(HOOD),
            gate: Some(1.85),
        };
        let fits = |portal: Portal| portal.fits((2.69, 0.935), (2.07, 3.52, 0.3), (4.3, 6.35));
        assert!(fits(portal));
        assert!(!fits(Portal {
            jambs: 0.6,
            ..portal
        }));
        assert!(!fits(Portal {
            band: 0.2,
            ..portal
        }));
        assert!(!fits(Portal {
            band: 0.9,
            ..portal
        }));
        assert!(!fits(Portal {
            gate: Some(0.4),
            ..portal
        }));
        let flat = Hood {
            crown: 4.37,
            ..HOOD
        };
        assert!(!fits(Portal {
            hood: Some(flat),
            ..portal
        }));
        let high = Hood {
            crown: 6.2,
            foot: 5.8,
            ..HOOD
        };
        assert!(!fits(Portal {
            hood: Some(high),
            ..portal
        }));
    }
}
