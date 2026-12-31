//! The wall at the back of a theatre, piece by piece, as somebody saw it.
//!
//! `x` runs along the wall from its middle, positive towards the right of
//! who looks at it; heights are above the floor of the portico, like all
//! those of the building.

/// The most pieces a wall at the back is told in, and the most places of one.
pub const MOST: (usize, usize) = (40, 40);

/// How a row of windows is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// Glass.
    Glass,
    /// Glass behind a grating.
    Grated,
    /// Plaster: only the shape of a window.
    Walled,
}

/// One piece of the wall at the back.
#[derive(Debug, Clone, PartialEq)]
pub enum Behind {
    /// A door of dark boards: its middle, how wide, from where to where up.
    Door {
        /// Its middle.
        at: f32,
        /// How wide it is.
        width: f32,
        /// From where to where up.
        y: (f32, f32),
    },
    /// Half-round windows, all on one course.
    Lunettes {
        /// Where the half circles spring.
        sill: f32,
        /// Their radius.
        radius: f32,
        /// The middle of each.
        at: Vec<f32>,
    },
    /// The half-round window in the gable of the nave, over its roof.
    Gable {
        /// Where the half circle springs.
        sill: f32,
        /// Its radius.
        radius: f32,
    },
    /// A row of windows, all as large.
    Windows {
        /// From where to where up.
        y: (f32, f32),
        /// How wide each is.
        width: f32,
        /// What closes them.
        pane: Pane,
        /// The middle of each.
        at: Vec<f32>,
    },
    /// Two courses of brick that run along the whole wall, at this height.
    Band(f32),
    /// A downpipe from the eaves to the ground.
    Pipe(f32),
}

impl Behind {
    /// The openings it makes in the wall: from where to where across and up.
    pub fn openings(&self) -> Vec<((f32, f32), (f32, f32))> {
        let boxed = |at: &[f32], half: f32, y: (f32, f32)| {
            at.iter().map(|at| ((at - half, at + half), y)).collect()
        };
        match self {
            Self::Door { at, width, y } => boxed(&[*at], width * 0.5, *y),
            Self::Lunettes { sill, radius, at } => boxed(at, *radius, (*sill, sill + radius)),
            Self::Windows { y, width, at, .. } => boxed(at, width * 0.5, *y),
            Self::Gable { .. } | Self::Band(_) | Self::Pipe(_) => Vec::new(),
        }
    }

    /// Whether it has a size, and not more places than a wall.
    fn is_whole(&self) -> bool {
        let grown = self.openings().iter().all(|(x, y)| {
            [x.0, x.1, y.0, y.1].iter().all(|edge| edge.is_finite())
                && x.1 - x.0 > 0.2
                && y.1 - y.0 > 0.2
        });
        let many = match self {
            Self::Lunettes { at, .. } | Self::Windows { at, .. } => {
                (1..=MOST.1).contains(&at.len())
            }
            Self::Gable { sill, radius } => sill.is_finite() && *radius > 0.2,
            Self::Door { .. } => true,
            Self::Band(at) | Self::Pipe(at) => at.is_finite(),
        };
        grown && many
    }
}

/// Whether the pieces of a wall so wide on each side of its middle fit it:
/// inside it and under `top`, no opening over another.
pub(super) fn fits(pieces: &[Behind], half: f32, top: f32) -> bool {
    let open: Vec<_> = pieces.iter().flat_map(Behind::openings).collect();
    let apart = |a: (f32, f32), b: (f32, f32)| a.1 <= b.0 || b.1 <= a.0;
    pieces.len() <= MOST.0
        && pieces.iter().all(Behind::is_whole)
        && open
            .iter()
            .all(|(x, y)| x.0 > -half && x.1 < half && y.0 >= 0.0 && y.1 < top)
        && open.iter().enumerate().all(|(index, (x, y))| {
            open.iter()
                .take(index)
                .all(|(other, up)| apart(*x, *other) || apart(*y, *up))
        })
        && pieces.iter().all(|piece| match piece {
            Behind::Band(at) => *at > 0.0 && *at < top,
            Behind::Pipe(at) => at.abs() < half,
            _ => true,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_in_the_wall_fits_it_and_nothing_is_over_another() {
        let row = |y: (f32, f32), at: Vec<f32>| Behind::Windows {
            y,
            width: 1.0,
            pane: Pane::Glass,
            at,
        };
        let door = Behind::Door {
            at: 0.0,
            width: 3.0,
            y: (0.8, 3.0),
        };
        let good = [
            door.clone(),
            row((1.0, 2.0), vec![-4.0, 4.0]),
            row((5.0, 6.0), vec![-4.0, 0.0, 4.0]),
            Behind::Band(4.0),
            Behind::Pipe(-6.0),
        ];
        assert!(fits(&good, 8.0, 10.0));
        assert!(fits(&[], 8.0, 10.0));
        for wrong in [
            row((1.0, 2.0), vec![1.0]),
            row((5.0, 6.0), vec![7.8]),
            row((9.5, 10.5), vec![5.0]),
            row((7.0, 7.1), vec![5.0]),
            row((7.0, 8.0), vec![]),
            Behind::Band(12.0),
            Behind::Pipe(9.0),
            Behind::Gable {
                sill: 12.0,
                radius: 0.0,
            },
        ] {
            assert!(
                !fits(&[door.clone(), wrong.clone()], 8.0, 10.0),
                "{wrong:?}"
            );
        }
    }
}
