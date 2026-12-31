//! What is written of the side walls a portico goes round to:
//! `front:left` and `front:right`, for who looks at the front, with `;`
//! between the pieces. A piece is an arch, `arch@axis x width`, a window of
//! each row of the front, `window@axis`, a downpipe, `pipe@axis`, or the
//! word `street`: behind those arches the portico goes on along the wall, on
//! the level of the street, and out at its far end. Distances from the
//! corner with the front.

use rimini_domain::front::{Beyond, Flank, FlankArch};

use super::get;
use crate::raw::Tags;

/// A flank written as its pieces; a piece nobody can read is left out.
/// Whether they fit the wall is for the front to say.
fn flank(text: &str) -> Flank {
    let mut flank = Flank::default();
    for piece in text.split(';').map(str::trim) {
        if piece == "street" {
            flank.beyond = Beyond::Street;
            continue;
        }
        let Some((kind, place)) = piece.split_once('@') else {
            continue;
        };
        match (kind.trim(), place.split_once('x')) {
            ("arch", Some((axis, width))) => {
                let arch = axis.trim().parse().ok().zip(width.trim().parse().ok());
                flank
                    .arches
                    .extend(arch.map(|(axis, width)| FlankArch { axis, width }));
            }
            ("window", None) => flank.windows.extend(place.trim().parse::<f32>()),
            ("pipe", None) => flank.pipes.extend(place.trim().parse::<f32>()),
            _ => {}
        }
    }
    flank
}

/// The flanks of a front, at its left end and at its right one.
pub(super) fn flanks_of(tags: &Tags) -> [Option<Flank>; 2] {
    ["front:left", "front:right"].map(|key| get(tags, key).map(flank))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flank_is_read_piece_by_piece_and_what_nobody_can_read_is_left_out() {
        let tags: Tags = [
            (
                "front:right",
                "street; arch@3.7x3.45;arch@9.5x4.6; window@3.65;window@nove;pipe@6.35;balcone",
            ),
            ("front:rightmost", "arch@1x2"),
        ]
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
        let [left, right] = flanks_of(&tags);
        assert_eq!(left, None);
        let arch = |axis: f32, width: f32| FlankArch { axis, width };
        let wanted = Flank {
            arches: vec![arch(3.7, 3.45), arch(9.5, 4.6)],
            windows: vec![3.65],
            pipes: vec![6.35],
            beyond: Beyond::Street,
        };
        assert_eq!(right, Some(wanted));
        // Without the word, the portico ends there.
        assert_eq!(flank("arch@3.9x3.87").beyond, Beyond::End);
    }
}
