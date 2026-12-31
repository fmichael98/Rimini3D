//! The shape of the arches of a portico: half a circle, or two arcs that
//! meet in a point.

/// How many times half its span a pointed arch may rise.
pub const STEEPEST: f32 = 3.0;

/// The shape of an arch.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ArchShape {
    /// Half a circle: as high as half its span.
    #[default]
    Round,
    /// Two arcs that meet in a point, each drawn from a centre beyond the
    /// axis of the arch, at the height of the springing.
    Pointed {
        /// How high the point is above the springing.
        rise: f32,
    },
}

impl ArchShape {
    /// How high an arch of this shape and of this half span rises above
    /// its springing.
    pub fn rise(self, half_span: f32) -> f32 {
        match self {
            Self::Round => half_span,
            Self::Pointed { rise } => rise,
        }
    }

    /// The radius of the arcs of an arch of this half span, and how far
    /// beyond its axis their centres are (nothing, for a round arch).
    pub fn arcs(self, half_span: f32) -> (f32, f32) {
        let rise = self.rise(half_span);
        // The centre is at the height of the springing, as far from the
        // foot of its arc as from the point of the arch.
        let radius = (half_span * half_span + rise * rise) / (2.0 * half_span);
        (radius, radius - half_span)
    }

    /// Whether an arch of this shape can span twice `half_span`: a pointed
    /// one rises at least as high as a round one, and not out of all measure.
    pub(crate) fn spans(self, half_span: f32) -> bool {
        match self {
            Self::Round => true,
            Self::Pointed { rise } => {
                rise.is_finite() && rise >= half_span && rise <= STEEPEST * half_span
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_arch_is_drawn_from_its_axis_and_rises_half_its_span() {
        let (radius, beyond) = ArchShape::Round.arcs(1.94);
        assert!((radius - 1.94).abs() < 1e-5 && beyond.abs() < 1e-5);
        assert!((ArchShape::Round.rise(1.94) - 1.94).abs() < 1e-6);
    }

    #[test]
    fn a_pointed_arch_is_drawn_from_two_centres_beyond_its_axis() {
        // The arches of the Arengo: 4.35 m wide, 2.60 m high.
        let arch = ArchShape::Pointed { rise: 2.6 };
        let (radius, beyond) = arch.arcs(2.175);
        assert!((radius - 2.64).abs() < 0.01, "{radius}");
        assert!((beyond - 0.47).abs() < 0.01, "{beyond}");
        // The centre is as far from the foot as from the point.
        let to_the_point = (beyond * beyond + 2.6 * 2.6).sqrt();
        assert!((to_the_point - radius).abs() < 1e-4);
        assert!(arch.spans(2.175));
        // Lower than a round arch it is no pointed arch; nor is a spire.
        assert!(!ArchShape::Pointed { rise: 2.0 }.spans(2.175));
        assert!(!ArchShape::Pointed { rise: 7.0 }.spans(2.175));
        assert!(!ArchShape::Pointed { rise: f32::NAN }.spans(2.175));
    }
}
