//! Floors laid stone by stone: slabs split by hand, taken one at a time from
//! the store the materials paint ([`rimini_materials::split`]).
//!
//! A sheet of painted slabs comes back every few metres and shows it; here
//! every slab is chosen by lot, either way round, with a shade of its own,
//! and its joints never line up with those of the course before. It is cut
//! where it meets a band, a drain or a wall, as a mason cuts it.

use glam::Vec2;
use rimini_domain::bed::{Bed, Courses};
use rimini_domain::city::City;
use rimini_domain::rng::DetRng;
use rimini_domain::shape::Aabb;
use rimini_materials::split::{Course, SplitSlab, split_slabs};

use super::{Laying, MOTTLING, Skin, bounds_of, mottle};
use crate::mesh::{Surface, Tint, shade};
use crate::plan::{Region, difference, intersection, region_of, triangles};

/// Two joints of neighbouring courses are at least this far apart, in
/// metres, if a few tries find a slab that does it.
const APART: f32 = 0.12;
const TRIES: u8 = 6;
/// The most a slab is darker or lighter than the next (a share of 1), and
/// how many are of another lot altogether: paler (put in later) or darker.
const LOTS: (f32, f32) = (0.11, 0.045);
/// How much darker and paler those are.
const OTHER_LOTS: (f32, f32) = (0.82, 1.24);
/// Every slab goes this far over its neighbours, in metres: they do not
/// share their corners, and between two sides that only touch the renderer
/// leaves specks of nothing.
const OVER: f32 = 0.0012;

/// Courses side by side: where they are counted from, which way they run
/// and which slabs they are of.
#[derive(Debug, Clone, Copy)]
struct Way {
    origin: Vec2,
    /// Unit direction the courses run in. They are counted to its right.
    along: Vec2,
    kind: Course,
    wide: f32,
}

impl Way {
    /// Along the courses and across them.
    fn local(&self, at: Vec2) -> Vec2 {
        let from = at - self.origin;
        Vec2::new(from.dot(self.along), -from.dot(self.along.perp()))
    }

    fn plan(&self, at: Vec2) -> Vec2 {
        self.origin + self.along * at.x - self.along.perp() * at.y
    }
}

/// The free ground as the courses meet it: for each of them, where along it
/// an edge passes, and where one crosses its middle line.
struct Edges {
    first: i32,
    near: Vec<Vec<(f32, f32)>>,
    crossings: Vec<Vec<f32>>,
    /// The box around it, along and across.
    low: Vec2,
    high: Vec2,
}

impl Edges {
    fn of(free: &[Region], way: &Way) -> Option<Self> {
        let rings: Vec<Vec<Vec2>> = free
            .iter()
            .flatten()
            .map(|ring| {
                ring.iter()
                    .map(|at| way.local(Vec2::from_array(*at)))
                    .collect()
            })
            .collect();
        let all = || rings.iter().flatten().copied();
        let low = all().reduce(Vec2::min)?;
        let high = all().reduce(Vec2::max)?;
        let course = |across: f32| (across / way.wide).floor() as i32;
        let (first, last) = (course(low.y), course(high.y));
        let count = usize::try_from(last - first + 1).ok()?;
        let mut edges = Self {
            first,
            near: vec![Vec::new(); count],
            crossings: vec![Vec::new(); count],
            low,
            high,
        };
        for ring in &rings {
            for (index, &from) in ring.iter().enumerate() {
                edges.pass(from, ring[(index + 1) % ring.len()], way.wide);
            }
        }
        for crossings in &mut edges.crossings {
            crossings.sort_by(f32::total_cmp);
        }
        Some(edges)
    }

    /// Notes an edge in every course it passes.
    fn pass(&mut self, from: Vec2, to: Vec2, wide: f32) {
        let (low, high) = if from.y <= to.y {
            (from, to)
        } else {
            (to, from)
        };
        let at = |across: f32| {
            let part = if high.y > low.y {
                ((across - low.y) / (high.y - low.y)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            low.x + (high.x - low.x) * part
        };
        let row = |across: f32| (across / wide).floor() as i32 - self.first;
        for index in row(low.y)..=row(high.y) {
            let Some(slot) = usize::try_from(index)
                .ok()
                .filter(|slot| *slot < self.near.len())
            else {
                continue;
            };
            let top = (index + self.first) as f32 * wide;
            let (one, other) = if high.y > low.y {
                (at(top.max(low.y)), at((top + wide).min(high.y)))
            } else {
                (low.x, high.x)
            };
            self.near[slot].push((one.min(other), one.max(other)));
            let middle = top + wide * 0.5;
            if (low.y <= middle) != (high.y <= middle) {
                self.crossings[slot].push(at(middle));
            }
        }
    }

    /// What of a slab of a course is on the free ground: all of it, some of
    /// it (an edge passes), or nothing.
    fn meet(&self, course: i32, from: f32, to: f32) -> Meeting {
        let slot = usize::try_from(course - self.first).ok();
        let Some((near, crossings)) =
            slot.and_then(|slot| Some((self.near.get(slot)?, self.crossings.get(slot)?)))
        else {
            return Meeting::Outside;
        };
        if near.iter().any(|(low, high)| *low < to && *high > from) {
            return Meeting::Cut;
        }
        let middle = from.midpoint(to);
        if crossings.partition_point(|crossing| *crossing < middle) % 2 == 1 {
            Meeting::Whole
        } else {
            Meeting::Outside
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Meeting {
    Whole,
    Cut,
    Outside,
}

/// A slab in its place: from where to where along its course, which of the
/// store it is, how much of it was cut off before its beginning, whether it
/// lies the other way round, and its shade.
struct Laid {
    from: f32,
    to: f32,
    slab: SplitSlab,
    behind: f32,
    turned: bool,
    shade: f32,
}

/// The slabs of one course from a place to another, by lot, their joints
/// away from those of the course `before` it.
fn course(
    store: &[SplitSlab],
    (from, to): (f32, f32),
    before: &[f32],
    rng: &mut DetRng,
) -> Vec<Laid> {
    let mut laid = Vec::new();
    let Some(&first) = store.first() else {
        return laid;
    };
    let mut at = from;
    while at < to {
        let mut slab = first;
        let mut behind = 0.0;
        for _ in 0..TRIES {
            slab = store
                .get(rng.below(store.len() as u32) as usize)
                .copied()
                .unwrap_or(first);
            // The first of a course is what was left of another.
            behind = if laid.is_empty() {
                rng.unit() * 0.6 * slab.length
            } else {
                0.0
            };
            let end = at + slab.length - behind;
            let next = before.partition_point(|joint| *joint < end - APART);
            if before.get(next).is_none_or(|joint| *joint > end + APART) {
                break;
            }
        }
        let end = (at + slab.length - behind).min(to);
        let lot = rng.unit();
        let shade = if lot < LOTS.1 {
            OTHER_LOTS.0
        } else if lot > 1.0 - LOTS.1 {
            OTHER_LOTS.1
        } else {
            1.0 + LOTS.0 * (rng.unit() + rng.unit() - 1.0)
        };
        laid.push(Laid {
            from: at,
            to: end,
            slab,
            behind,
            turned: rng.unit() < 0.5,
            shade,
        });
        at = end;
    }
    laid
}

/// Lays courses on some free ground. `span` says from where to where along
/// it each course goes.
fn lay(
    free: &[Region],
    way: &Way,
    span: &dyn Fn(i32) -> (f32, f32),
    (seed, laying): (u64, Laying),
    skin: &mut Skin,
) {
    let Some(edges) = Edges::of(free, way) else {
        return;
    };
    let ground = Ground {
        pieces: free
            .iter()
            .filter_map(|piece| Some((bounds_of(std::slice::from_ref(piece))?, piece)))
            .collect(),
        edges,
        laying,
    };
    let edges = &ground.edges;
    let store = split_slabs(way.kind);
    let mut before: Vec<f32> = Vec::new();
    let last = edges.first + edges.near.len() as i32;
    for index in edges.first..last {
        let (from, to) = span(index);
        // Far beyond the ground there is nothing to choose for.
        let (from, to) = (from.max(edges.low.x - 2.0), to.min(edges.high.x + 2.0));
        let mut rng = DetRng::new(seed ^ ((index as u64) << 20) ^ 0x4C_41_53_54);
        let slabs = course(&store, (from, to), &before, &mut rng);
        before = slabs.iter().map(|slab| slab.to).collect();
        for slab in slabs {
            put(&ground, way, (index, &slab), skin);
        }
    }
}

/// The free ground some courses are laid on, piece by piece.
struct Ground<'a> {
    pieces: Vec<(Aabb, &'a Region)>,
    edges: Edges,
    laying: Laying,
}

impl Ground<'_> {
    /// What of a slab is on it, in triangles.
    fn cut(&self, corners: [Vec2; 4]) -> Vec<[Vec2; 3]> {
        let whole: Region = vec![corners.map(|corner| corner.to_array()).to_vec()];
        let Some(bounds) = Aabb::around(corners) else {
            return Vec::new();
        };
        let near: Vec<Region> = self
            .pieces
            .iter()
            .filter(|(around, _)| around.overlaps(&bounds))
            .map(|(_, piece)| (*piece).clone())
            .collect();
        cut_up(&intersection(&[whole], &near))
    }
}

/// Some regions as triangles, corner by corner.
pub(super) fn cut_up(regions: &[Region]) -> Vec<[Vec2; 3]> {
    let (points, indices) = triangles(regions);
    let corner = |index: u32| points.get(index as usize).copied();
    let triangle = |[a, b, c]: &[u32; 3]| Some([corner(*a)?, corner(*b)?, corner(*c)?]);
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(triangle)
        .collect()
}

/// Puts one slab down, cut to the ground that is free.
fn put(ground: &Ground, way: &Way, (index, laid): (i32, &Laid), skin: &mut Skin) {
    let laying = ground.laying;
    let meeting = ground.edges.meet(index, laid.from, laid.to);
    if meeting == Meeting::Outside {
        return;
    }
    let top = index as f32 * way.wide;
    // Counter-clockwise on the plan: across is to the right of along.
    let corners = [
        Vec2::new(laid.from - OVER, top + way.wide + OVER),
        Vec2::new(laid.to + OVER, top + way.wide + OVER),
        Vec2::new(laid.to + OVER, top - OVER),
        Vec2::new(laid.from - OVER, top - OVER),
    ]
    .map(|corner| way.plan(corner));
    let pieces: Vec<[Vec2; 3]> = if meeting == Meeting::Whole {
        let [a, b, c, d] = corners;
        vec![[a, b, c], [a, c, d]]
    } else {
        ground.cut(corners)
    };
    let size = Vec2::new(laid.slab.length, way.kind.width());
    let start = Vec2::from_array(laid.slab.from);
    let tile = Surface::SplitSlabs.tile_metres();
    let uv = |at: Vec2| {
        let local = way.local(at);
        let on = Vec2::new(
            laid.behind + local.x - laid.from,
            // A course laid a hair wider or narrower than it was painted.
            (local.y - top) / way.wide * size.y,
        );
        (start + if laid.turned { size - on } else { on }) / tile
    };
    let tint = |at: Vec2| {
        let own = shade(laying.tint, laid.shade * (1.0 - MOTTLING * mottle(at)));
        own.map(|channel| channel.min(1.0))
    };
    skin.put(&pieces, Surface::SplitSlabs, &uv, &tint);
}

/// The kind of slab a floor is laid with.
fn kind(courses: Courses) -> Course {
    match courses {
        Courses::Wide => Course::Wide,
        Courses::Narrow => Course::Narrow,
    }
}

/// Paves a square slab by slab: first the parts of it whose courses go
/// round a place, then the rest, in courses along its grain.
pub(super) fn pave(
    city: &City,
    (square, region): (u64, &[Region]),
    laying: Laying,
    skin: &mut Skin,
) {
    // Where cubes go round something, the slabs stop: the circle is the
    // smaller and more precise shape.
    let circles: Vec<Region> = city
        .beds()
        .iter()
        .filter(|bed| matches!(bed, Bed::Rounds { .. }))
        .map(|bed| region_of(bed.outline(), &[]))
        .collect();
    let region = &difference(region, &circles);
    for (number, bed) in city.beds().iter().enumerate() {
        let Bed::Squares {
            outline,
            centre,
            towards,
            courses,
        } = bed
        else {
            continue;
        };
        let part = intersection(region, &[region_of(outline, &[])]);
        let free = skin.take(&part);
        let seed = square ^ ((number as u64 + 1) << 44);
        round(
            &free,
            (*centre, *towards),
            kind(*courses),
            (seed, laying),
            skin,
        );
    }
    let free = skin.take(region);
    let kind = Course::Narrow;
    let way = Way {
        origin: Vec2::ZERO,
        along: laying.grain,
        kind,
        wide: kind.width(),
    };
    let everywhere = |_: i32| (f32::NEG_INFINITY, f32::INFINITY);
    lay(&free, &way, &everywhere, (square, laying), skin);
}

/// Courses that go round a place in squares. Each of the four sides ends
/// against the flank of the next, like the courses of a herringbone: the
/// corners make a zigzag along the lines they are on, never a ruled mitre.
fn round(
    free: &[Region],
    (centre, towards): (Vec2, Vec2),
    kind: Course,
    (seed, laying): (u64, Laying),
    skin: &mut Skin,
) {
    let wide = kind.width();
    let mut corner = towards;
    for side in 0..4_u64 {
        let next = corner.perp();
        let way = Way {
            origin: centre,
            along: (next - corner).normalize_or(Vec2::X),
            kind,
            wide,
        };
        // Its own quarter of the ground, and a course more on either side.
        let quarter = wedge(free, centre, (corner, next), wide * 2.0);
        // From behind the corner this side starts at to the far edge of the
        // one it ends at.
        let span = |index: i32| {
            if index < 0 {
                (0.0, 0.0)
            } else {
                (-(index as f32) * wide, (index as f32 + 1.0) * wide)
            }
        };
        lay(&quarter, &way, &span, (seed ^ (side << 40), laying), skin);
        corner = next;
    }
}

/// The part of some ground between two directions from a place, and `more`
/// metres beyond each.
fn wedge(free: &[Region], centre: Vec2, (from, to): (Vec2, Vec2), more: f32) -> Vec<Region> {
    let Some(bounds) = bounds_of(free) else {
        return Vec::new();
    };
    let far = bounds.size().length() + bounds.centre().distance(centre) + more;
    let start = centre - (from + to) * more;
    let wedge: Region = vec![
        [
            start,
            start + from * far * 2.0,
            start + (from + to) * far * 2.0,
            start + to * far * 2.0,
        ]
        .map(|corner| corner.to_array())
        .to_vec(),
    ];
    intersection(free, &[wedge])
}

/// Lays a slip of the same stone from one place to another: one course of
/// narrow slabs, the joints of the picture on both its sides.
pub(super) fn slip(
    region: &[Region],
    (from, to, width): (Vec2, Vec2, f32),
    laying: Laying,
    skin: &mut Skin,
) {
    let Some(along) = (to - from).try_normalize() else {
        return;
    };
    let way = Way {
        origin: from + along.perp() * (width * 0.5),
        along,
        kind: Course::Slip,
        wide: width,
    };
    let free = skin.take(region);
    let length = from.distance(to);
    let seed = (u64::from(from.x.to_bits()) << 32) ^ u64::from(from.y.to_bits());
    let span = |index: i32| {
        if index == 0 {
            (0.0, length)
        } else {
            (0.0, 0.0)
        }
    };
    lay(&free, &way, &span, (seed, laying), skin);
}

/// The tint of a slab nobody saw the colour of: a grey sandstone.
pub(super) const SANDSTONE: Tint = [0.667, 0.647, 0.624, 1.0];

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures;
    use rimini_domain::terrain::Terrain;

    use super::super::Taken;
    use super::*;
    use crate::mesh::World;
    use crate::plan::area;

    const YARD: [[f32; 2]; 4] = [[-9.0, -6.0], [12.0, -6.0], [12.0, 8.0], [-9.0, 8.0]];

    /// The triangles laid: each corner on the plan and on the picture, in
    /// metres, with its tint.
    type Corner = (Vec2, Vec2, f32);

    fn laid(terrain: &Terrain, free: &[Region], centre: Vec2) -> Vec<[Corner; 3]> {
        let mut world = World::default();
        let mut skin = Skin {
            taken: Taken::default(),
            world: &mut world,
            terrain,
        };
        let laying = Laying {
            height: 0.0,
            surface: Surface::SplitSlabs,
            tint: SANDSTONE,
            grain: Vec2::X,
            walked: true,
        };
        round(
            free,
            (centre, Vec2::new(0.6, 0.8)),
            Course::Narrow,
            (7, laying),
            &mut skin,
        );
        let tile = Surface::SplitSlabs.tile_metres();
        world
            .chunks()
            .flat_map(|(_, chunk)| chunk.surfaces())
            .flat_map(|(_, mesh)| {
                mesh.indices.as_chunks::<3>().0.iter().map(|corners| {
                    corners.map(|index| {
                        let index = index as usize;
                        let [x, _, z] = mesh.positions[index];
                        (
                            Vec2::new(x, -z),
                            Vec2::from_array(mesh.uvs[index]) * tile,
                            mesh.colours[index][0],
                        )
                    })
                })
            })
            .collect()
    }

    fn doubled([a, b, c]: &[Corner; 3]) -> f32 {
        (b.0 - a.0).perp_dot(c.0 - a.0)
    }

    #[test]
    fn slabs_round_a_place_cover_the_ground_once_and_only_the_ground() {
        // With a hole in it, and the place itself inside.
        let hole = vec![[2.0, 1.0], [2.0, 3.0], [5.0, 3.0], [5.0, 1.0]];
        let free: Vec<Region> = vec![vec![YARD.to_vec(), hole]];
        let flat = Terrain::flat();
        let pieces = laid(&flat, &free, Vec2::new(-1.0, 0.5));
        let covered: f32 = pieces.iter().map(|piece| doubled(piece) * 0.5).sum();
        let ground = area(&free);
        // All of it, and a hair over every joint.
        assert!(
            (0.0..0.015 * ground).contains(&(covered - ground)),
            "{covered} of {ground}"
        );
        for piece in &pieces {
            assert!(doubled(piece) > 0.0);
            let middle = (piece[0].0 + piece[1].0 + piece[2].0) / 3.0;
            let in_the_hole = middle.x > 2.0 && middle.x < 5.0 && middle.y > 1.0 && middle.y < 3.0;
            assert!(!in_the_hole, "{middle}");
        }
    }

    #[test]
    fn a_slab_is_neither_stretched_nor_mirrored_and_is_one_stone() {
        let free: Vec<Region> = vec![vec![YARD.to_vec()]];
        let mut shades = std::collections::BTreeSet::new();
        for piece in laid(&Terrain::flat(), &free, Vec2::ZERO) {
            let [a, b, c] = piece;
            for (one, other) in [(a, b), (b, c), (c, a)] {
                let (ground, picture) = (one.0.distance(other.0), one.1.distance(other.1));
                assert!((ground - picture).abs() < 0.004, "{ground} and {picture}");
            }
            // The picture is seen from above: down on it is right of along.
            let picture = (b.1 - a.1).perp_dot(c.1 - a.1);
            assert!((picture + doubled(&piece)).abs() < 0.01, "{picture}");
            shades.insert((a.2 * 4000.0) as u32);
        }
        assert!(shades.len() > 60, "{} shades", shades.len());
    }

    #[test]
    fn the_courses_run_at_forty_five_degrees_to_the_lines_they_turn_on() {
        let free: Vec<Region> = vec![vec![YARD.to_vec()]];
        let towards = Vec2::new(0.6, 0.8);
        for piece in laid(&Terrain::flat(), &free, Vec2::ZERO) {
            let [a, b, c] = piece;
            let (one, other) = (b.0 - a.0, c.0 - a.0);
            let doubled = one.perp_dot(other);
            if doubled < 0.02 {
                continue;
            }
            // Which way one goes on the ground for a metre along the picture.
            let (to_one, to_other) = (b.1 - a.1, c.1 - a.1);
            let picture = to_one.perp_dot(to_other);
            let along = (one * to_other.y - other * to_one.y) / picture;
            let part = along.normalize().dot(towards).abs();
            assert!((part - 0.5_f32.sqrt()).abs() < 0.02, "{part}");
        }
    }

    #[test]
    fn joints_of_neighbouring_courses_keep_apart() {
        let store = split_slabs(Course::Narrow);
        let mut before: Vec<f32> = Vec::new();
        let (mut close, mut all) = (0, 0);
        for index in 0..60 {
            let mut rng = DetRng::new(index);
            let slabs = course(&store, (0.0, 30.0), &before, &mut rng);
            let joints: Vec<f32> = slabs.iter().map(|slab| slab.to).collect();
            assert!((joints.last().expect("a joint") - 30.0).abs() < 1e-4);
            for joint in joints.iter().take(joints.len() - 1) {
                all += 1;
                close += usize::from(before.iter().any(|other| (other - joint).abs() < APART));
            }
            before = joints;
            before.pop();
        }
        assert!(all > 1500 && close * 50 < all, "{close} of {all}");
    }

    #[test]
    fn a_square_of_split_slabs_lies_on_its_hill() {
        use rimini_domain::city::{Area, AreaKind, Paving};
        let mut parts = fixtures::hilly_district_parts();
        for area in &mut parts.areas {
            if area.kind() == AreaKind::Square(Paving::Slabs) {
                *area = Area::new(
                    area.id(),
                    AreaKind::Square(Paving::SplitSlabs),
                    area.outline().points().to_vec(),
                    Vec::new(),
                    None,
                )
                .expect("a square");
            }
        }
        let city = City::new(parts).expect("a city");
        let mut world = World::default();
        super::super::ground(&city, &mut world);
        let mut seen = 0;
        for (_, chunk) in world.chunks() {
            for (surface, mesh) in chunk.surfaces() {
                if surface != Surface::SplitSlabs {
                    continue;
                }
                for [x, y, z] in &mesh.positions {
                    let ground = city.terrain().lattice_at(Vec2::new(*x, -z));
                    assert!((y - ground).abs() < 0.01, "{y} over {ground}");
                    seen += 1;
                }
            }
        }
        assert!(seen > 500, "{seen}");
    }
}
