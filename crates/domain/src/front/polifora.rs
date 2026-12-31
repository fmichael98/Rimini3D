//! The polifora: a window of several lights side by side, each under its
//! own little round arch, parted by slender columns; often the whole
//! stands under one blind arch. The hall of the Arengo has four.

/// The fewest and the most lights of a polifora.
pub const LIGHTS: (u8, u8) = (2, 12);
/// The most polifore on a front.
pub const MOST_POLIFORE: usize = 16;
/// The slenderest column between two lights, in metres.
pub const SLENDEREST: f32 = 0.08;
/// The deepest the field under a blind arch is set back, in metres.
pub const DEEPEST_FIELD: f32 = 0.5;

/// A window of several lights: heights above the floor of the portico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Polifora {
    /// Its middle, as a distance along the front from its left end.
    pub axis: f32,
    /// How many lights it has.
    pub lights: u8,
    /// The distance from the middle of a light to the middle of the next.
    pub pitch: f32,
    /// Where the lights start.
    pub sill: f32,
    /// Where their little arches spring.
    pub springing: f32,
    /// The top of the little arches.
    pub head: f32,
    /// How far behind the face of the wall the field under the blind arch
    /// is, when one spans the whole window, springing with the little arches.
    pub blind: Option<f32>,
}

impl Polifora {
    /// How wide it is, from jamb to jamb.
    pub fn width(&self) -> f32 {
        f32::from(self.lights) * self.pitch
    }

    /// The radius of the little round arches.
    pub fn radius(&self) -> f32 {
        self.head - self.springing
    }

    /// How wide the stone between two lights is: what the column carries.
    pub fn mullion(&self) -> f32 {
        self.pitch - 2.0 * self.radius()
    }

    /// The middle of every light, as a distance along the front from its left end.
    pub fn lights(&self) -> impl Iterator<Item = f32> + '_ {
        let first = self.axis - self.width() * 0.5 + self.pitch * 0.5;
        (0..self.lights).map(move |light| first + f32::from(light) * self.pitch)
    }

    /// Where it ends at the top: the top of the blind arch, if it has one.
    pub fn top(&self) -> f32 {
        match self.blind {
            Some(_) => self.springing + self.width() * 0.5,
            None => self.head,
        }
    }

    /// From where to where it runs along the front.
    pub fn span(&self) -> (f32, f32) {
        let half = self.width() * 0.5;
        (self.axis - half, self.axis + half)
    }

    /// Whether its measures make a window: lights one can look through,
    /// under arches that leave room for the columns.
    pub(crate) fn is_a_window(&self) -> bool {
        (LIGHTS.0..=LIGHTS.1).contains(&self.lights)
            && self.axis.is_finite()
            && self.sill.is_finite()
            && self.pitch >= 0.5
            && self.pitch <= 4.0
            && self.radius() >= 0.15
            && self.mullion() >= SLENDEREST
            && self.springing >= self.sill + 0.3
            && self.springing <= self.sill + 10.0
            && self
                .blind
                .is_none_or(|field| (0.02..=DEEPEST_FIELD).contains(&field))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The second window of the Arengo: six lights.
    fn six() -> Polifora {
        Polifora {
            axis: 14.63,
            lights: 6,
            pitch: 1.15,
            sill: 10.51,
            springing: 11.87,
            head: 12.37,
            blind: Some(0.1),
        }
    }

    #[test]
    fn the_lights_share_the_window_and_the_blind_arch_spans_it() {
        let window = six();
        assert!(window.is_a_window());
        assert!((window.width() - 6.9).abs() < 1e-4);
        assert!((window.radius() - 0.5).abs() < 1e-4);
        assert!((window.mullion() - 0.15).abs() < 1e-4);
        let lights: Vec<f32> = window.lights().collect();
        assert_eq!(lights.len(), 6);
        assert!((lights[0] - 11.755).abs() < 1e-3 && (lights[5] - 17.505).abs() < 1e-3);
        // Half a circle as wide as the window, springing with the little arches.
        assert!((window.top() - 15.32).abs() < 1e-3);
        let bare = Polifora {
            blind: None,
            ..window
        };
        assert!((bare.top() - 12.37).abs() < 1e-4);
    }

    #[test]
    fn measures_that_make_no_window_are_refused() {
        let refused = |change: &dyn Fn(&mut Polifora)| {
            let mut window = six();
            change(&mut window);
            !window.is_a_window()
        };
        // One light is a window like any other; fifty are a colonnade.
        assert!(refused(&|w| w.lights = 1));
        assert!(refused(&|w| w.lights = 50));
        // Arches so wide they leave nothing for the columns to carry.
        assert!(refused(&|w| w.head = 12.5));
        assert!(refused(&|w| w.head = 11.9));
        assert!(refused(&|w| w.springing = 10.6));
        assert!(refused(&|w| w.pitch = f32::NAN));
        assert!(refused(&|w| w.axis = f32::INFINITY));
        assert!(refused(&|w| w.blind = Some(2.0)));
    }
}
