//! Cubes laid one by one in rows round a place, circle inside circle: inside
//! the ring of a sun, round a little temple.
//!
//! These are the places people look at from above, and a sheet of painted
//! cubes would come back in them again and again. So every cube is taken by
//! lot from the store of the materials ([`rimini_materials::split`]), either
//! way round: pale ones and grey ones lie in lots, as they came to hand, its
//! joints keep away from those of the row before, and it is cut where it
//! meets a flame or a ring.

use std::collections::HashMap;

use glam::Vec2;
use rimini_domain::bed::Bed;
use rimini_domain::city::{City, Monument};
use rimini_domain::math::{TAU, atan2, sin_cos};
use rimini_domain::rng::DetRng;
use rimini_domain::shape::Aabb;
use rimini_materials::split::{TWO_TONE_ROWS, Tone, TwoToneCube, two_tone_cubes};

use super::slabs::cut_up;
use super::{Laying, MOTTLING, Skin, bounds_of, circle, mottle, wave};
use crate::mesh::{Surface, shade};
use crate::plan::{Region, intersection};

/// The outermost row goes this far beyond the circle, in metres, under the
/// ring around it.
const BEYOND: f32 = 0.05;
/// Nearer than this to the place, in metres, no row goes round it; and under
/// a little temple that stands there none goes further in than this part of it:
/// a plain sheet lies where nobody sees it.
const INNERMOST: f32 = 0.3;
const UNDER: f32 = 0.85;
/// Every cube goes this far over its neighbours, in metres.
const OVER: f32 = 0.001;
/// Two joints of neighbouring rows are at least this far apart, in metres,
/// if a few tries find a cube that does it.
const APART: f32 = 0.022;
const TRIES: u8 = 5;
/// How many are pale, on the whole, and how much that changes from one lot
/// to another; how often the next in the row is of the same stone.
const PALE: (f32, f32, f32) = (0.4, 0.95, 0.3);
/// How large the lots are, and the patches where the mortar is gone, in
/// metres.
const LOT: f32 = 0.75;
const PATCH: f32 = 2.1;
/// How much darker or lighter than the next a cube can be (a share of 1),
/// how many have sunk, and how dark those are.
const SHADES: f32 = 0.09;
const SUNK: (f32, f32) = (0.05, 0.8);
/// The side of the squares the edges of the free ground are filed in, in
/// metres.
const FILE: f32 = 0.6;

/// Lays what of a square is in rows round a place.
pub(super) fn pave(city: &City, region: &[Region], laying: Laying, skin: &mut Skin) {
    let store = Store::new();
    for bed in city.beds() {
        let Bed::Rounds { centre, reach, .. } = bed else {
            continue;
        };
        let hidden = city.monuments().iter().find_map(|monument| match monument {
            Monument::Temple(temple) if temple.centre().distance(*centre) < temple.radius() => {
                Some(temple.radius() * UNDER - temple.centre().distance(*centre))
            }
            _ => None,
        });
        let within: Region = vec![circle(*centre, hidden.unwrap_or(0.0).max(INNERMOST))];
        skin.claim(&intersection(region, &[within]), laying);
        let around: Region = vec![circle(*centre, reach + BEYOND)];
        let free = skin.take(&intersection(region, &[around]));
        if !free.is_empty() {
            round(&store, &free, (*centre, *reach), laying, skin);
        }
    }
}

/// The cubes there are to choose from: pale or grey, with their mortar or
/// without.
struct Store([Vec<TwoToneCube>; 4]);

impl Store {
    fn new() -> Self {
        let cubes = two_tone_cubes();
        Self([0, 1, 2, 3].map(|kind| {
            cubes
                .iter()
                .filter(|cube| Self::kind(cube.tone, cube.open) == kind)
                .copied()
                .collect()
        }))
    }

    fn kind(tone: Tone, open: bool) -> usize {
        usize::from(tone == Tone::Pale) * 2 + usize::from(open)
    }

    fn any(&self, tone: Tone, open: bool, rng: &mut DetRng) -> Option<TwoToneCube> {
        let kind = &self.0[Self::kind(tone, open)];
        kind.get(rng.below(kind.len() as u32) as usize).copied()
    }
}

/// The free ground: its edges filed by place, and its pieces.
struct Free<'a> {
    edges: HashMap<(i32, i32), Vec<(Vec2, Vec2)>>,
    all: Vec<(Vec2, Vec2)>,
    pieces: Vec<(Aabb, &'a Region)>,
}

impl<'a> Free<'a> {
    fn new(regions: &'a [Region]) -> Self {
        let all: Vec<(Vec2, Vec2)> = regions
            .iter()
            .flatten()
            .flat_map(|ring| {
                let next = ring.iter().cycle().skip(1);
                ring.iter().zip(next)
            })
            .map(|(from, to)| (Vec2::from_array(*from), Vec2::from_array(*to)))
            .collect();
        let mut edges: HashMap<(i32, i32), Vec<(Vec2, Vec2)>> = HashMap::new();
        for (from, to) in &all {
            for file in files(from.min(*to), from.max(*to)) {
                edges.entry(file).or_default().push((*from, *to));
            }
        }
        Self {
            edges,
            all,
            pieces: regions
                .iter()
                .filter_map(|piece| Some((bounds_of(std::slice::from_ref(piece))?, piece)))
                .collect(),
        }
    }

    /// Whether an edge passes through a box.
    fn is_crossed(&self, low: Vec2, high: Vec2) -> bool {
        files(low, high)
            .filter_map(|file| self.edges.get(&file))
            .flatten()
            .any(|(from, to)| {
                let (least, most) = (from.min(*to), from.max(*to));
                least.cmplt(high).all() && most.cmpgt(low).all()
            })
    }

    fn holds(&self, at: Vec2) -> bool {
        let crossed = self.all.iter().filter(|(from, to)| {
            (from.y > at.y) != (to.y > at.y)
                && at.x < from.x + (to.x - from.x) * (at.y - from.y) / (to.y - from.y)
        });
        crossed.count() % 2 == 1
    }

    /// What of a cube is on it, in triangles.
    fn cut(&self, corners: [Vec2; 4]) -> Vec<[Vec2; 3]> {
        let low = corners.into_iter().fold(Vec2::MAX, Vec2::min);
        let high = corners.into_iter().fold(Vec2::MIN, Vec2::max);
        let [a, b, c, d] = corners;
        if !self.is_crossed(low, high) {
            return if self.holds((a + c) * 0.5) {
                vec![[a, b, c], [a, c, d]]
            } else {
                Vec::new()
            };
        }
        let whole: Region = vec![corners.map(|corner| corner.to_array()).to_vec()];
        let near: Vec<Region> = self
            .pieces
            .iter()
            .filter(|(around, _)| around.min.cmple(high).all() && around.max.cmpge(low).all())
            .map(|(_, piece)| (*piece).clone())
            .collect();
        cut_up(&intersection(&[whole], &near))
    }

    /// How near to a place it begins.
    fn begins(&self, centre: Vec2) -> f32 {
        if self.holds(centre) {
            return 0.0;
        }
        let nearest = |(from, to): &(Vec2, Vec2)| {
            let way = *to - *from;
            let part = (centre - *from).dot(way) / way.length_squared().max(1e-9);
            centre.distance(*from + way * part.clamp(0.0, 1.0))
        };
        self.all.iter().map(nearest).fold(f32::MAX, f32::min)
    }
}

fn files(low: Vec2, high: Vec2) -> impl Iterator<Item = (i32, i32)> {
    let file = |value: f32| (value / FILE).floor() as i32;
    let columns = file(low.x)..=file(high.x);
    (file(low.y)..=file(high.y))
        .flat_map(move |row| columns.clone().map(move |column| (column, row)))
}

/// A cube in its row: where it begins and ends, in radians
/// counter-clockwise, and which of the store it is.
#[derive(Debug, Clone, Copy)]
struct Laid {
    from: f32,
    to: f32,
    cube: TwoToneCube,
}

/// Rows round a place, from the circle at `reach` inwards.
fn round(
    store: &Store,
    regions: &[Region],
    (centre, reach): (Vec2, f32),
    laying: Laying,
    skin: &mut Skin,
) {
    let free = Free::new(regions);
    let innermost = free.begins(centre).max(INNERMOST);
    let wide = TWO_TONE_ROWS.0;
    let seed = u64::from(centre.x.to_bits()) ^ (u64::from(centre.y.to_bits()) << 32);
    let mut rng = DetRng::new(seed ^ 0x47_49_52_49);
    let mut before: Vec<f32> = Vec::new();
    let mut out = reach;
    while out > innermost {
        let laid = row(store, (centre, out - wide * 0.5), &before, &mut rng);
        before = laid.iter().map(|cube| cube.from).collect();
        // The outermost row goes a little under the ring.
        let edge = if out < reach { OVER } else { BEYOND };
        for cube in &laid {
            put(&free, (centre, out, edge), cube, laying, &mut rng, skin);
        }
        out -= wide;
    }
}

/// The cubes of one row, by lot, their joints away from those of the row
/// `before` it.
fn row(
    store: &Store,
    (centre, middle): (Vec2, f32),
    before: &[f32],
    rng: &mut DetRng,
) -> Vec<Laid> {
    let middle = middle.max(TWO_TONE_ROWS.0 * 0.5);
    let start = rng.unit() * TAU / 64.0;
    let mut laid: Vec<Laid> = Vec::new();
    let mut at = start;
    let mut last = Tone::Grey;
    while at < start + TAU {
        let (sin, cos) = sin_cos(at);
        let place = centre + Vec2::new(cos, sin) * middle;
        let share = PALE.0 + PALE.1 * (wave(place, LOT, 41) - 0.5);
        let tone = if !laid.is_empty() && rng.unit() < PALE.2 {
            last
        } else if rng.unit() < share {
            Tone::Pale
        } else {
            Tone::Grey
        };
        let open = wave(place, PATCH, 42) + 0.2 * (rng.unit() - 0.5) > 0.5;
        let mut found = None;
        for _ in 0..TRIES {
            found = store.any(tone, open, rng);
            let Some(cube) = found else {
                break;
            };
            let end = at + cube.length / middle;
            let near = before.partition_point(|joint| *joint < end - APART / middle);
            if before
                .get(near)
                .is_none_or(|joint| *joint > end + APART / middle)
            {
                break;
            }
        }
        let Some(cube) = found else {
            break;
        };
        let to = at + cube.length / middle;
        laid.push(Laid { from: at, to, cube });
        last = tone;
        at = to;
    }
    // The last one closes the circle: all give a hair for it.
    let fit = TAU / (at - start).max(0.1);
    for cube in &mut laid {
        cube.from = start + (cube.from - start) * fit;
        cube.to = start + (cube.to - start) * fit;
    }
    laid
}

/// Puts one cube down, cut to the ground that is free; `out` is how far its
/// row reaches, and `edge` how far the cube goes beyond.
fn put(
    free: &Free,
    (centre, out, edge): (Vec2, f32, f32),
    laid: &Laid,
    laying: Laying,
    rng: &mut DetRng,
    skin: &mut Skin,
) {
    // The lot first, so that what is cut away changes nothing of the rest.
    let (own, turned, lot) = (rng.unit() + rng.unit() - 1.0, rng.unit() < 0.5, rng.unit());
    let wide = TWO_TONE_ROWS.0;
    let middle = out - wide * 0.5;
    let half = OVER / middle.max(wide);
    let way = |turn: f32| {
        let (sin, cos) = sin_cos(turn);
        Vec2::new(cos, sin)
    };
    let (from, to) = (way(laid.from - half), way(laid.to + half));
    let within = (out - wide - OVER).max(0.0);
    let pieces = free.cut([
        centre + from * within,
        centre + from * (out + edge),
        centre + to * (out + edge),
        centre + to * within,
    ]);
    if pieces.is_empty() {
        return;
    }
    let along = way(laid.from.midpoint(laid.to));
    let size = Vec2::new(laid.cube.length, wide);
    let start = Vec2::from_array(laid.cube.from);
    let uv = |at: Vec2| {
        let off = at - centre;
        // Seen from the middle the row goes round to the right: on the
        // picture out is up.
        let aside = atan2(along.perp_dot(off), along.dot(off)) * middle;
        let on = Vec2::new(size.x * 0.5 - aside, out - off.length());
        (start + if turned { size - on } else { on }) / Surface::TwoToneCubes.tile_metres()
    };
    let own = (1.0 + SHADES * own) * if lot < SUNK.0 { SUNK.1 } else { 1.0 };
    let tint = |at: Vec2| {
        shade(laying.tint, own * (1.0 - MOTTLING * mottle(at))).map(|channel| channel.min(1.0))
    };
    skin.put_small(&pieces, Surface::TwoToneCubes, &uv, &tint);
}

#[cfg(test)]
mod tests {
    use rimini_domain::terrain::Terrain;

    use super::super::Taken;
    use super::*;
    use crate::mesh::World;
    use crate::plan::{area, difference};

    const CENTRE: Vec2 = Vec2::new(3.0, -2.0);

    /// The corners of the triangles: on the plan, on the picture (in
    /// metres), and the tint.
    type Corner = (Vec2, Vec2, f32);

    fn laid(regions: &[Region], reach: f32) -> Vec<[Corner; 3]> {
        let terrain = Terrain::flat();
        let mut world = World::default();
        let mut skin = Skin {
            taken: Taken::default(),
            world: &mut world,
            terrain: &terrain,
        };
        let laying = Laying {
            height: 0.0,
            surface: Surface::TwoToneCubes,
            tint: [0.8; 4],
            grain: Vec2::X,
            walked: true,
        };
        round(&Store::new(), regions, (CENTRE, reach), laying, &mut skin);
        let tile = Surface::TwoToneCubes.tile_metres();
        world
            .chunks()
            .flat_map(|(_, chunk)| chunk.surfaces())
            .flat_map(|(_, mesh)| {
                mesh.indices.as_chunks::<3>().0.iter().map(|corners| {
                    corners.map(|index| {
                        let index = index as usize;
                        let [x, _, z] = mesh.positions[index];
                        let picture = Vec2::from_array(mesh.uvs[index]) * tile;
                        (Vec2::new(x, -z), picture, mesh.colours[index][0])
                    })
                })
            })
            .collect()
    }

    fn doubled([a, b, c]: &[Corner; 3]) -> f32 {
        (b.0 - a.0).perp_dot(c.0 - a.0)
    }

    fn yard() -> Vec<Region> {
        let ring: Region = vec![circle(CENTRE, 6.0), {
            let mut hole = circle(CENTRE, 2.6);
            hole.reverse();
            hole
        }];
        // A flame of another stone over it.
        let flame: Region = vec![vec![[5.0, -2.5], [8.4, -2.1], [5.0, -1.4]]];
        difference(&[ring], &[flame])
    }

    #[test]
    fn cubes_round_a_place_cover_the_free_ground_once() {
        let free = yard();
        let pieces = laid(&free, 6.0);
        let covered: f32 = pieces.iter().map(|piece| doubled(piece) * 0.5).sum();
        let ground = area(&free);
        assert!(
            (covered / ground - 1.0).abs() < 0.03,
            "{covered} of {ground}"
        );
        for piece in &pieces {
            assert!(doubled(piece) > 0.0);
            let middle = (piece[0].0 + piece[1].0 + piece[2].0) / 3.0;
            assert!(middle.distance(CENTRE) > 2.55, "{middle}");
        }
        // Two triangles to a cube, and a few more where one is cut.
        let cubes = ground / (TWO_TONE_ROWS.0 * 4.2 / 32.0);
        assert!(
            (pieces.len() as f32) < cubes * 2.9,
            "{} for {cubes}",
            pieces.len()
        );
    }

    #[test]
    fn a_cube_is_not_stretched_and_its_row_stays_a_row() {
        for piece in laid(&yard(), 6.0) {
            let [a, b, c] = piece;
            for (one, other) in [(a, b), (b, c), (c, a)] {
                let (ground, picture) = (one.0.distance(other.0), one.1.distance(other.1));
                assert!((ground - picture).abs() < 0.012, "{ground} and {picture}");
                // As far out on the ground as up or down the picture.
                let out = one.0.distance(CENTRE) - other.0.distance(CENTRE);
                assert!((out.abs() - (one.1.y - other.1.y).abs()).abs() < 1e-3);
            }
            assert!((b.1 - a.1).perp_dot(c.1 - a.1) < 1e-6, "seen from below");
        }
    }

    #[test]
    fn no_piece_of_the_floor_is_like_another() {
        // Two cubes side by side: hardly ever the same two again.
        let store = Store::new();
        let mut rng = DetRng::new(5);
        let mut pairs = std::collections::BTreeMap::new();
        let mut before: Vec<f32> = Vec::new();
        for number in 0..24_u8 {
            let out = 6.0 - TWO_TONE_ROWS.0 * f32::from(number);
            let cubes = row(&store, (CENTRE, out), &before, &mut rng);
            before = cubes.iter().map(|cube| cube.from).collect();
            for pair in cubes.windows(2) {
                let key = |laid: &Laid| laid.cube.from.map(f32::to_bits);
                *pairs.entry((key(&pair[0]), key(&pair[1]))).or_insert(0) += 1;
            }
        }
        let most = pairs.values().max().copied().unwrap_or(0);
        assert!(
            pairs.len() > 4000 && most <= 3,
            "{} pairs, {most}",
            pairs.len()
        );
        let pieces = laid(&yard(), 6.0);
        let shades: std::collections::BTreeSet<u32> = pieces
            .iter()
            .map(|piece| (piece[0].2 * 4000.0) as u32)
            .collect();
        assert!(shades.len() > 100, "{}", shades.len());
    }
}
