//! The blocks of an arch that lost the wall around it, as somebody read
//! them on photographs and wrote them in the corrections, one by one.

use glam::Vec2;
use rimini_domain::blockwork::{Block, BlockworkSpec, Guard, Slab};

use crate::gate::numbers;
use crate::raw::Tags;
use crate::tags::get;

/// The key that turns an arch into its blocks: the face that looks out of
/// town.
pub(crate) const OUTER: &str = "arch:blocks:outer";
const INNER: &str = "arch:blocks:inner";
const GUARDS: &str = "arch:guards";
const SLABS: &str = "arch:slabs";

/// A block: four corners `across:up:tone` separated by commas, and after an
/// `@` how warm its stone is.
fn block_of(text: &str) -> Option<Block> {
    let (corners, warm) = text.split_once('@')?;
    let corners: [(Vec2, f32); 4] = corners
        .split(',')
        .map(|corner| match numbers(corner, ':')?[..] {
            [across, up, tone] => Some((Vec2::new(across, up), tone)),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    Some(Block {
        corners: corners.map(|(corner, _)| corner),
        tones: corners.map(|(_, tone)| tone),
        warm: warm.trim().parse().ok()?,
    })
}

fn face_of(tags: &Tags, key: &str) -> Option<Vec<Block>> {
    get(tags, key)?.split(';').map(block_of).collect()
}

/// A slab of the street in the gate: its corners `across:out` separated by
/// commas, and after an `@` how high it is, how much it rises for each metre
/// across and outwards, its shade and its warmth.
fn slab_of(text: &str) -> Option<Slab> {
    let (outline, rest) = text.split_once('@')?;
    let corner = |text: &str| match numbers(text, ':')?[..] {
        [across, out] => Some(Vec2::new(across, out)),
        _ => None,
    };
    let [height, across, out, tone, warm] = numbers(rest, ':')?[..] else {
        return None;
    };
    Some(Slab {
        outline: outline.split(',').map(corner).collect::<Option<_>>()?,
        height,
        tilt: Vec2::new(across, out),
        tone,
        warm,
    })
}

/// The blocks of an arch, if the corrections tell them (`arch:blocks:outer`
/// turns them on): see `docs/DATI.md`, «Un arco di soli conci». One that
/// cannot be read leaves the arch without any of them.
pub(crate) fn blocks_of(tags: &Tags) -> Option<BlockworkSpec> {
    let guards = match get(tags, GUARDS) {
        None => Vec::new(),
        Some(text) => text
            .split(';')
            .map(|guard| match numbers(guard, ':')?[..] {
                [x0, x1, from, to, height] => Some(Guard {
                    across: (x0, x1),
                    out: (from, to),
                    height,
                }),
                _ => None,
            })
            .collect::<Option<Vec<Guard>>>()?,
    };
    Some(BlockworkSpec {
        outer: face_of(tags, OUTER)?,
        inner: face_of(tags, INNER)?,
        guards,
        slabs: match get(tags, SLABS) {
            None => Vec::new(),
            Some(text) => text.split(';').map(slab_of).collect::<Option<_>>()?,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_four_corners_with_their_shades_and_a_warmth() {
        let block = block_of("-2.5:1:0.8, -1.7:1:1.2,-1.7:0.5:1,-2.5:0.5:0.9@1.1").expect("read");
        assert_eq!(block.corners[1], Vec2::new(-1.7, 1.0));
        assert!((block.tones[1] - 1.2).abs() < 1e-6 && (block.warm - 1.1).abs() < 1e-6);
        for wrong in [
            "",
            "1:1:1,2:1:1,2:2:1@1",
            "1:1:1,2:1:1,2:2:1,1:2:1",
            "1:1,2:1,2:2,1:2@1",
            "a:1:1,2:1:1,2:2:1,1:2:1@1",
        ] {
            assert!(block_of(wrong).is_none(), "{wrong}");
        }
    }

    #[test]
    fn both_faces_are_needed_and_one_bad_block_spoils_them() {
        let good = "0:0:1,1:0:1,1:1:1,0:1:1@1";
        let tags = |pairs: &[(&str, &str)]| -> Tags {
            pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect()
        };
        let read = blocks_of(&tags(&[
            (OUTER, &format!("{good};{good}")),
            (INNER, good),
            (GUARDS, "-1.7:-1.5:0.7:1:0.4"),
        ]))
        .expect("read");
        assert_eq!(
            (read.outer.len(), read.inner.len(), read.guards.len()),
            (2, 1, 1)
        );
        assert_eq!(read.slabs, Vec::new());
        let slabs = |text: &str| blocks_of(&tags(&[(OUTER, good), (INNER, good), (SLABS, text)]));
        let street = slabs("0:0,1:0,1.2:0.9,0:1@0.08:0.01:-0.02:0.9:1.1").expect("a street");
        assert_eq!(street.slabs.len(), 1);
        let slab = &street.slabs[0];
        assert_eq!(
            (slab.outline.len(), slab.outline[2]),
            (4, Vec2::new(1.2, 0.9))
        );
        assert_eq!((slab.height, slab.tilt), (0.08, Vec2::new(0.01, -0.02)));
        assert_eq!((slab.tone, slab.warm), (0.9, 1.1));
        assert!(slabs("0:0,1:0,1:1@0.08").is_none());
        assert!(blocks_of(&tags(&[(OUTER, good)])).is_none());
        assert!(blocks_of(&tags(&[(OUTER, good), (INNER, "boh")])).is_none());
        let guards = [(OUTER, good), (INNER, good), (GUARDS, "1:2:3")];
        assert!(blocks_of(&tags(&guards)).is_none());
    }
}
