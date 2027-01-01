//! What is drawn into a paving with a paler stone: the stripes that rule a
//! square into bays, the ring around a monument, a sun in the middle; and
//! what is let into the ground flush with it, as the boards of iron grating
//! one walks on over a lawn.
//!
//! A map does not say these things: somebody measures them on a picture
//! from the air and writes them down. Here they are shapes on the plan that
//! cannot be nonsense: a stripe has a length, a ring is wider than its own
//! band, a sun has rays that reach beyond its disc.

use glam::Vec2;

use crate::shape::Polyline;

/// The widest a stripe or the band of a ring can be, in metres: beyond
/// this it is a paving of its own, not a line drawn into one.
pub const WIDEST: f32 = 12.0;
/// The largest radius of a ring or of a sun, in metres.
pub const LARGEST: f32 = 80.0;
/// The longest stripe, in metres.
pub const LONGEST: f32 = 600.0;
/// The narrowest stripe, in metres: a joint between two stones is not a design.
pub const NARROWEST: f32 = 0.015;
/// The fewest and the most rays a sun can have.
pub const RAYS: (u16, u16) = (3, 64);

/// The numbers do not describe a design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InlayError {
    /// A coordinate or a measure is not a number.
    #[error("a measure of the design is not a finite number")]
    NotFinite,
    /// The two ends of a stripe are the same place, or too far apart.
    #[error("a stripe must be between a hand's breadth and {LONGEST} m long")]
    Length,
    /// Too narrow to be seen or too wide to be a line.
    #[error("a band must be between {NARROWEST} and {WIDEST} m wide")]
    Width,
    /// A ring narrower than its own band, or huge.
    #[error("the radius must be larger than half the band and no more than {LARGEST} m")]
    Radius,
    /// Rays that do not leave the disc, or too few, or too many.
    #[error("a sun needs a disc, rays that reach beyond it, and between 3 and 64 of them")]
    Rays,
}

/// The stone a band is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stone {
    /// Limestone paler than the paving around it: the bands that rule a
    /// square into bays.
    #[default]
    Pale,
    /// Limestone of a warmer white, near ivory: the bands, the rings and the
    /// sun of piazza Tre Martiri.
    Ivory,
    /// Grey stone, that of the kerbs: the edge of a pavement, the ring
    /// the bollards of a fountain stand on.
    Grey,
    /// Stone much darker than a pale paving: the guide the blind follow
    /// with a stick, a line that has to be told from what is around it.
    Dark,
    /// Grey-brown stone of the same tone as small dark blocks: the guide laid
    /// between them, that one tells only by how long it is.
    Brown,
    /// The grey stone of the slabs around it, in one narrow course with a
    /// joint on both sides: the frame inside a bay.
    Slip,
    /// Rows of cubes, grey and pale: what fills the gap between two bands.
    Cubes,
    /// No stone at all: white road paint, a line drawn on the paving.
    Paint,
    /// Yellow road paint: the lanes and the stops of the buses.
    YellowPaint,
    /// Concrete with its fine gravel washed out, pale: a small platform in a
    /// lawn, a landing between two flights.
    Cast,
    /// Red road paint: the ground of a crossing, the bay of a motorcycle.
    RedPaint,
    /// Tar run into a crack of the asphalt, or around a patch.
    Tar,
    /// Asphalt laid not long ago, nearly black: the fill of a trench.
    FreshAsphalt,
    /// Asphalt bleached by the years: a strip nobody laid again.
    WornAsphalt,
    /// Iron left to rust: a grating in its frame, the grass coming through.
    Grate,
}

impl Stone {
    /// Whether it is a grating in its frame.
    #[must_use]
    pub fn is_grate(self) -> bool {
        matches!(self, Self::Grate)
    }

    /// Whether it is let into the ground piece by piece, wherever that is:
    /// in a lawn, on a terrace.
    #[must_use]
    pub fn is_let_in(self) -> bool {
        self.is_grate() || self == Self::Cast
    }

    /// Whether it is a patch in the asphalt of a road.
    #[must_use]
    pub fn is_patch(self) -> bool {
        matches!(self, Self::FreshAsphalt | Self::WornAsphalt)
    }

    /// Whether it is painted, not laid.
    #[must_use]
    pub fn is_paint(self) -> bool {
        matches!(
            self,
            Self::Paint | Self::YellowPaint | Self::RedPaint | Self::Tar
        )
    }
}

/// A piece of a design laid into a paving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Inlay {
    /// A straight stripe.
    Stripe {
        /// One end, in the middle of its width.
        from: Vec2,
        /// The other end.
        to: Vec2,
        /// How wide it is, in metres.
        width: f32,
        /// What it is drawn with.
        stone: Stone,
    },
    /// A band running in a circle.
    Ring {
        /// The middle of the circle.
        centre: Vec2,
        /// From the middle to the middle of the band, in metres.
        radius: f32,
        /// How wide the band is, in metres.
        width: f32,
        /// The part of the circle that is there, if it is not all of it: the
        /// bearings, in degrees from north, it goes from and to, clockwise.
        arc: Option<(f32, f32)>,
        /// What it is drawn with.
        stone: Stone,
    },
    /// A disc with flames around it.
    Sun {
        /// The middle.
        centre: Vec2,
        /// The radius of the disc, in metres.
        disc: f32,
        /// How far from the middle the tips of the rays reach, in metres.
        tips: f32,
        /// How many rays.
        rays: u16,
        /// Unit direction one of the rays points in.
        towards: Vec2,
    },
}

fn finite(points: &[Vec2], measures: &[f32]) -> Result<(), InlayError> {
    let fine = points.iter().all(|point| point.is_finite())
        && measures.iter().all(|measure| measure.is_finite());
    if fine {
        Ok(())
    } else {
        Err(InlayError::NotFinite)
    }
}

fn band(width: f32) -> Result<f32, InlayError> {
    if (NARROWEST..=WIDEST).contains(&width) {
        Ok(width)
    } else {
        Err(InlayError::Width)
    }
}

impl Inlay {
    /// A stripe `width` metres wide between two places.
    pub fn stripe(from: Vec2, to: Vec2, width: f32) -> Result<Self, InlayError> {
        finite(&[from, to], &[width])?;
        let width = band(width)?;
        if !(0.1..=LONGEST).contains(&from.distance(to)) {
            return Err(InlayError::Length);
        }
        Ok(Self::Stripe {
            from,
            to,
            width,
            stone: Stone::Pale,
        })
    }

    /// Boards of iron grating let into the ground one after the other along
    /// a line, each `long` metres of it and `wide` across, about one every
    /// `every` metres, as far from one end of the line as from the other.
    pub fn boards(
        line: &Polyline,
        (long, wide): (f32, f32),
        every: f32,
    ) -> Result<Vec<Self>, InlayError> {
        finite(&[], &[long, wide, every])?;
        if every < long || long < NARROWEST {
            return Err(InlayError::Length);
        }
        let count = (line.length() / every).round().max(1.0) as usize;
        (0..count)
            .map(|board| {
                let (at, way) = line.point_at(line.length() * (board as f32 + 0.5) / count as f32);
                let half = way * (long * 0.5);
                Ok(Self::stripe(at - half, at + half, wide)?.in_stone(Stone::Grate))
            })
            .collect()
    }

    /// A band `width` metres wide in a circle of a radius (to the middle of
    /// the band) around a place.
    pub fn ring(centre: Vec2, radius: f32, width: f32) -> Result<Self, InlayError> {
        finite(&[centre], &[radius, width])?;
        let width = band(width)?;
        if radius <= width * 0.5 || radius > LARGEST {
            return Err(InlayError::Radius);
        }
        Ok(Self::Ring {
            centre,
            radius,
            width,
            arc: None,
            stone: Stone::Pale,
        })
    }

    /// The same ring where only a part of it is there: from a bearing to
    /// another, clockwise, in degrees. What is no ring stays as it is.
    pub fn from_to(self, from: f32, to: f32) -> Result<Self, InlayError> {
        if !(from.is_finite() && to.is_finite()) {
            return Err(InlayError::NotFinite);
        }
        Ok(match self {
            Self::Ring {
                centre,
                radius,
                width,
                stone,
                ..
            } => Self::Ring {
                centre,
                radius,
                width,
                arc: Some((from.rem_euclid(360.0), to.rem_euclid(360.0))),
                stone,
            },
            other => other,
        })
    }

    /// Whether a ring is there in the direction of a bearing, in degrees.
    pub fn shows_at(&self, bearing: f32) -> bool {
        let Self::Ring {
            arc: Some((from, to)),
            ..
        } = *self
        else {
            return true;
        };
        (bearing - from).rem_euclid(360.0) <= (to - from).rem_euclid(360.0)
    }

    /// The same piece drawn with another stone. A sun is always of the
    /// warm white one.
    #[must_use]
    pub fn in_stone(self, stone: Stone) -> Self {
        match self {
            Self::Stripe {
                from, to, width, ..
            } => Self::Stripe {
                from,
                to,
                width,
                stone,
            },
            Self::Ring {
                centre,
                radius,
                width,
                arc,
                ..
            } => Self::Ring {
                centre,
                radius,
                width,
                arc,
                stone,
            },
            sun @ Self::Sun { .. } => sun,
        }
    }

    /// The stone it is drawn with.
    pub fn stone(&self) -> Stone {
        match *self {
            Self::Stripe { stone, .. } | Self::Ring { stone, .. } => stone,
            Self::Sun { .. } => Stone::Ivory,
        }
    }

    /// A disc of a radius with `rays` flames around it whose tips are
    /// `tips` metres from the middle, one of them pointing `towards`.
    pub fn sun(
        centre: Vec2,
        disc: f32,
        tips: f32,
        rays: u16,
        towards: Vec2,
    ) -> Result<Self, InlayError> {
        finite(&[centre, towards], &[disc, tips])?;
        let towards = towards.try_normalize().ok_or(InlayError::NotFinite)?;
        if disc < NARROWEST || tips > LARGEST {
            return Err(InlayError::Radius);
        }
        if tips <= disc || !(RAYS.0..=RAYS.1).contains(&rays) {
            return Err(InlayError::Rays);
        }
        Ok(Self::Sun {
            centre,
            disc,
            tips,
            rays,
            towards,
        })
    }

    /// Its middle.
    pub fn middle(&self) -> Vec2 {
        match *self {
            Self::Stripe { from, to, .. } => from.midpoint(to),
            Self::Ring { centre, .. } | Self::Sun { centre, .. } => centre,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stripe_has_a_length_and_a_width_one_can_see() {
        let (here, there) = (Vec2::ZERO, Vec2::new(30.0, 0.0));
        let stripe = Inlay::stripe(here, there, 0.4).expect("a stripe");
        assert_eq!(stripe.middle(), Vec2::new(15.0, 0.0));
        assert_eq!(Inlay::stripe(here, here, 0.4), Err(InlayError::Length));
        assert_eq!(Inlay::stripe(here, there, 0.0), Err(InlayError::Width));
        assert_eq!(Inlay::stripe(here, there, 40.0), Err(InlayError::Width));
        assert_eq!(
            Inlay::stripe(here, Vec2::new(f32::NAN, 0.0), 0.4),
            Err(InlayError::NotFinite)
        );
        assert_eq!(
            Inlay::stripe(here, Vec2::new(5_000.0, 0.0), 0.4),
            Err(InlayError::Length)
        );
    }

    #[test]
    fn a_ring_may_stop_halfway_and_go_on_through_the_north() {
        let whole = Inlay::ring(Vec2::ZERO, 9.0, 0.4).expect("a ring");
        assert!(whole.shows_at(200.0));
        let open = whole.from_to(312.0, 139.0).expect("an arc");
        assert!(
            [312.0, -10.0, 0.0, 90.0, 138.0]
                .into_iter()
                .all(|to| open.shows_at(to))
        );
        assert!(
            [140.0, 200.0, 311.0]
                .into_iter()
                .all(|to| !open.shows_at(to))
        );
        assert!(
            open.in_stone(Stone::Grey).shows_at(10.0)
                && !open.in_stone(Stone::Grey).shows_at(200.0)
        );
        assert_eq!(whole.from_to(f32::NAN, 3.0), Err(InlayError::NotFinite));
    }

    #[test]
    fn a_band_is_pale_unless_somebody_says_it_is_grey() {
        let stripe = Inlay::stripe(Vec2::ZERO, Vec2::X * 9.0, 0.3).expect("a stripe");
        assert_eq!(stripe.stone(), Stone::Pale);
        let kerb = stripe.in_stone(Stone::Grey);
        assert_eq!(kerb.stone(), Stone::Grey);
        assert_eq!(kerb.middle(), stripe.middle());
        let ring = Inlay::ring(Vec2::ONE, 4.4, 0.35).expect("a ring");
        assert_eq!(ring.in_stone(Stone::Grey).stone(), Stone::Grey);
        // A sun stays what it is.
        let sun = Inlay::sun(Vec2::ZERO, 2.6, 8.2, 16, Vec2::Y).expect("a sun");
        assert_eq!(sun.in_stone(Stone::Grey), sun);
    }

    #[test]
    fn a_ring_is_wider_than_its_own_band() {
        let ring = Inlay::ring(Vec2::ONE, 9.0, 0.4).expect("a ring");
        assert_eq!(ring.middle(), Vec2::ONE);
        assert_eq!(Inlay::ring(Vec2::ONE, 0.2, 0.4), Err(InlayError::Radius));
        assert_eq!(Inlay::ring(Vec2::ONE, 500.0, 0.4), Err(InlayError::Radius));
        assert_eq!(Inlay::ring(Vec2::ONE, 9.0, 0.01), Err(InlayError::Width));
    }

    #[test]
    fn the_rays_of_a_sun_reach_beyond_its_disc() {
        let sun = Inlay::sun(Vec2::ZERO, 2.6, 8.2, 16, Vec2::new(0.0, 3.0)).expect("a sun");
        let Inlay::Sun { towards, .. } = sun else {
            panic!("not a sun");
        };
        assert_eq!(towards, Vec2::Y);
        let bad = |disc, tips, rays, towards| Inlay::sun(Vec2::ZERO, disc, tips, rays, towards);
        assert_eq!(bad(2.6, 2.0, 16, Vec2::Y), Err(InlayError::Rays));
        assert_eq!(bad(2.6, 8.2, 2, Vec2::Y), Err(InlayError::Rays));
        assert_eq!(bad(2.6, 8.2, 200, Vec2::Y), Err(InlayError::Rays));
        assert_eq!(bad(0.0, 8.2, 16, Vec2::Y), Err(InlayError::Radius));
        assert_eq!(bad(2.6, 8.2, 16, Vec2::ZERO), Err(InlayError::NotFinite));
    }

    #[test]
    fn boards_lie_along_their_line_evenly_and_never_one_on_another() {
        let line = Polyline::new([Vec2::ZERO, Vec2::X * 7.2]).expect("a line");
        let boards = Inlay::boards(&line, (0.6, 1.3), 1.0).expect("boards");
        assert_eq!(boards.len(), 7);
        let ends: Vec<(f32, f32)> = boards
            .iter()
            .map(|board| {
                let Inlay::Stripe {
                    from,
                    to,
                    width,
                    stone,
                } = *board
                else {
                    panic!("{board:?}");
                };
                assert_eq!((width, stone), (1.3, Stone::Grate));
                (from.x, to.x)
            })
            .collect();
        // As much grass before the first as after the last.
        assert!((ends[0].0 - (7.2 - ends[6].1)).abs() < 1e-5);
        assert!(ends.windows(2).all(|pair| pair[1].0 - pair[0].1 > 0.4));
        // A single one fills a line of its own length.
        let one = Polyline::new([Vec2::ZERO, Vec2::X * 2.0]).expect("a line");
        assert_eq!(Inlay::boards(&one, (2.0, 2.0), 2.0).map(|b| b.len()), Ok(1));
        assert_eq!(
            Inlay::boards(&line, (1.2, 1.3), 1.0),
            Err(InlayError::Length)
        );
    }
}
