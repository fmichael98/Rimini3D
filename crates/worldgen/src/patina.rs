//! What the years left on what is already built (`rimini_domain::patina`),
//! laid over it: whoever built it knows nothing of it.
//!
//! The dirt itself is painted (`rimini_materials::Stain`): a sheet of films
//! one sees through, finer than any corner of a wall. Here it is decided
//! where each film goes, from the faces of the thing alone: streaks and
//! crusts hang from its ledges ([`ledge`]) and stop at the next one below,
//! damp and moss stand on the ground, stains and flakes lie in patches,
//! bricks of another making in the courses of the wall; where the plaster has
//! fallen the bricks are bare ([`bare`]). A film is cut to the
//! faces it lies on, so that no window gets dirty, and stands a hair off
//! them. How much of it there is goes in the opacity of its corners.
//!
//! Everything is drawn from the id of the element: the same city is dirty in
//! the same places every time.

mod bare;
mod ledge;
pub(crate) mod noise;
mod side;

use std::collections::BTreeMap;

use glam::{Vec2, Vec3};
use rimini_domain::city::{City, Colour};
use rimini_domain::matter::Matter;
use rimini_domain::patina::{Beneath, Faces, Mark as Worn, Patina, Wear};
use rimini_domain::rng::DetRng;
use rimini_domain::shape::Polygon;
use rimini_materials::{BRICKS_ACROSS, Stain};

use crate::mesh::{Chunk, Mark, MeshBuffer, Surface, Tint, World, tint};
use ledge::Ledge;
use noise::{noise, step};
use side::{Flat, Point, Side, cut, cut_to};

/// How far a film stands off the face it lies on, in metres: more than the
/// web page loses when it packs the corners, less than the thinnest frame.
const LIFTED: f32 = 0.006;
/// How far behind the edge it falls from the water still finds the wall: a
/// thinner ledge sheds nothing, a wall further back is in the dry.
const BEHIND: (f32, f32) = (0.03, 1.3);
/// The two ends of a ledge, where the streaks thin out, in metres.
const END: f32 = 0.08;
/// Streaks shorter than this are not worth their triangles, in metres.
const TOO_SHORT: f32 = 0.1;
/// The squares patches are laid in are this wide, in metres: at their
/// corners it is decided how much there is.
const SQUARE: f32 = 1.6;
/// What is fainter than this is left out.
const FAINT: f32 = 0.03;
/// A face lower than this is a band of a moulding, in metres; and one lower
/// than two courses of bricks is less than that.
const MOULDING: f32 = 0.25;
/// See [`MOULDING`].
const COURSES: f32 = 0.13;
/// How far below the ground the damp begins, in metres: no line at the foot.
const ROOTED: f32 = 0.05;

/// The colours of the dirt where nobody told another, by eye on the
/// photographs of the author (docs/CREDITI.md).
fn usual_colour(wear: Wear) -> Colour {
    Colour(match wear {
        Wear::Runs { .. } => [58, 51, 43],
        Wear::Crust { .. } => [44, 41, 38],
        Wear::Damp { .. } => [84, 75, 63],
        Wear::Moss { .. } => [74, 82, 46],
        Wear::Salt { .. } => [228, 223, 214],
        Wear::Blotches => [80, 72, 60],
        Wear::Flaked { beneath } => match beneath {
            Beneath::Coat => [206, 198, 182],
            Beneath::Brick => [176, 130, 104],
        },
        // The bricks bring their own colours.
        Wear::Mended => [255, 255, 255],
    })
}

/// Whether dirt sticks to what is drawn with a surface: masonry, and what
/// one walks on. Glass, timber, iron, tiles and plants have their own ways.
fn takes_dirt(surface: Surface) -> bool {
    matches!(
        surface,
        Surface::Plaster
            | Surface::Brick
            | Surface::PaleBrick
            | Surface::JointedBrick
            | Surface::OldBrick
            | Surface::WornBrick
            | Surface::PatchedBrick
            | Surface::Ashlar
            | Surface::Marble
            | Surface::Carving
            | Surface::Travertine
            | Surface::Roughcast
            | Surface::Stone
            | Surface::Sandstone
            | Surface::Sett
            | Surface::Slabs
            | Surface::Cubes
            | Surface::Porphyry
            | Surface::PorphyryPointed
            | Surface::Flagstone
            | Surface::SawnSlabs
            | Surface::Granite
            | Surface::Pebbles
            | Surface::Kerb
            | Surface::Asphalt
    )
}

/// The films as they are laid, each with what it lies on.
struct Films {
    seed: u64,
    laid: BTreeMap<Matter, MeshBuffer>,
    /// The bricks that show where the plaster has fallen.
    bricks: MeshBuffer,
}

/// How a mark is laid on a side: its colour and its strip of the sheet.
struct Brush<'a> {
    mark: &'a Worn,
    tint: Tint,
    strip: Stain,
}

impl<'a> Brush<'a> {
    /// Whether the mark is on what a face is made of.
    fn sticks_to(&self, flat: &Flat) -> bool {
        self.mark.sticks_to(flat.piece.1)
    }

    fn of(mark: &'a Worn) -> Self {
        let wear = mark.wear();
        Self {
            mark,
            tint: tint(mark.colour().unwrap_or_else(|| usual_colour(wear))),
            strip: match wear {
                Wear::Runs { .. } => Stain::Runs,
                Wear::Crust { .. } => Stain::Crust,
                Wear::Damp { .. } | Wear::Moss { .. } | Wear::Salt { .. } => Stain::Damp,
                Wear::Blotches => Stain::Blotches,
                Wear::Flaked { .. } => Stain::Flakes,
                Wear::Mended => Stain::Bricks,
            },
        }
    }

    /// The point of the sheet `s` metres along it and a share `t` down its
    /// strip.
    fn sheet(&self, s: f32, t: f32) -> Vec2 {
        let (top, foot) = self.strip.frame();
        Vec2::new(
            s / Surface::Stains.tile_metres(),
            top + (foot - top) * t.clamp(0.0, 1.0),
        )
    }
}

impl Films {
    /// Lays a film over a piece of a face: `at` says which point of the
    /// sheet comes to a point of it, `strength` how much there is there.
    fn lay(
        &mut self,
        side: &Side,
        matter: Matter,
        points: &[Point],
        brush: &Brush,
        at: &dyn Fn(&Point) -> Vec2,
        strength: &dyn Fn(&Point) -> f32,
    ) {
        if points.len() < 3 {
            return;
        }
        let [red, green, blue, _] = brush.tint;
        let tints: Vec<Tint> = points
            .iter()
            .map(|point| [red, green, blue, strength(point).clamp(0.0, 1.0)])
            .collect();
        if tints.iter().all(|tint| tint[3] < FAINT) {
            return;
        }
        let corners: Vec<Vec3> = points.iter().map(|point| side.at(point, LIFTED)).collect();
        let uvs: Vec<Vec2> = points.iter().map(at).collect();
        self.laid
            .entry(matter)
            .or_default()
            .fan(&corners, &uvs, &tints);
    }

    /// A number between 0 and 1 for a place and a purpose.
    fn chance(&self, for_what: u64, (a, b): (i32, i32)) -> f32 {
        let place = u64::from(a.cast_unsigned()) << 32 | u64::from(b.cast_unsigned());
        DetRng::new(self.seed ^ for_what.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ place).unit()
    }

    /// What hangs from the ledges of a side, `down` metres at most.
    fn hang(&mut self, side: &Side, ledges: &[Ledge], brush: &Brush, down: f32) {
        let (low, high) = brush.mark.heights();
        // The bands of a moulding are darkened whole, not streaked.
        let walls = |flat: &&Flat| brush.sticks_to(flat) && flat.y.1 - flat.y.0 > MOULDING;
        for flat in side.flats.iter().filter(walls) {
            let over = |ledge: &&Ledge| {
                let behind = ledge.out - flat.out;
                (BEHIND.0..BEHIND.1).contains(&behind)
                    && ledge.s.0 < flat.s.1
                    && ledge.s.1 > flat.s.0
                    && ledge.y > flat.y.0 + LIFTED
            };
            let above: Vec<&Ledge> = ledges.iter().filter(over).collect();
            let hangs = |ledge: &Ledge| {
                (low..high).contains(&ledge.over)
                    && brush.mark.ledges().holds(ledge.s.1 - ledge.s.0)
            };
            for (from, to) in stretches(&above, flat.s) {
                let middle = f32::midpoint(from, to);
                let here = |ledge: &&&Ledge| (ledge.s.0..=ledge.s.1).contains(&middle);
                let falling: Vec<&&Ledge> = above.iter().filter(here).collect();
                for (index, ledge) in falling.iter().enumerate() {
                    let rest = falling.get(index + 1..).unwrap_or_default();
                    let next = rest.iter().map(|next| next.y).find(|y| *y < ledge.y - 0.02);
                    // Of two edges at the same height only the last sheds.
                    let doubled = rest.first().is_some_and(|next| next.y >= ledge.y - 0.02);
                    let foot = (ledge.y - down).max(next.unwrap_or(f32::NEG_INFINITY));
                    if doubled || ledge.y - foot < TOO_SHORT.min(down) || !hangs(ledge) {
                        continue;
                    }
                    let points = cut_to(&flat.points, (from, to), (foot, ledge.y));
                    if side.hides(flat.out, &points) {
                        continue;
                    }
                    let begins = self.chance(1, ((ledge.y * 20.0) as i32, (flat.out * 8.0) as i32))
                        * Surface::Stains.tile_metres();
                    let at =
                        |point: &Point| brush.sheet(begins + point.s, (ledge.y - point.y) / down);
                    let strength = |point: &Point| {
                        let end = (point.s - ledge.s.0).min(ledge.s.1 - point.s);
                        brush.mark.strength() * (end / END).clamp(0.0, 1.0)
                    };
                    self.lay(side, flat.piece.1, &points, brush, &at, &strength);
                }
            }
        }
    }

    /// What climbs from the ground, `up` metres at most. `ground` is its
    /// height under a point of the side.
    fn climb(&mut self, side: &Side, brush: &Brush, up: f32, ground: &dyn Fn(f32, f32) -> f32) {
        let begins = self.chance(2, (brush.tint[1].to_bits().cast_signed(), 0))
            * Surface::Stains.tile_metres();
        let (from, to) = brush.mark.heights();
        let walls = |flat: &&Flat| brush.sticks_to(flat) && flat.y.1 - flat.y.0 > COURSES;
        for flat in side.flats.iter().filter(walls) {
            let ends = [flat.s.0, flat.s.1].map(|s| ground(s, flat.out) + from);
            let wide = (flat.s.1 - flat.s.0).max(1e-3);
            let foot = |point: &Point| {
                ends[0] + (ends[1] - ends[0]) * ((point.s - flat.s.0) / wide).clamp(0.0, 1.0)
            };
            let height = |point: &Point| point.y - foot(point);
            if flat.y.0 > ends[0].max(ends[1]) + up {
                continue;
            }
            let points = cut(&flat.points, &|point| height(point) + ROOTED);
            let points = cut(&points, &|point| up.min(to - from) - height(point));
            if side.hides(flat.out, &points) {
                continue;
            }
            let at = |point: &Point| brush.sheet(begins + point.s, 1.0 - height(point) / up);
            let strength = |_: &Point| brush.mark.strength();
            self.lay(side, flat.piece.1, &points, brush, &at, &strength);
        }
    }

    /// What lies in patches all over a side, more here and less there.
    fn scatter(
        &mut self,
        side: &Side,
        brush: &Brush,
        ground: &dyn Fn(f32, f32) -> f32,
        within: &dyn Fn(Vec3) -> bool,
    ) {
        let high = brush.strip.metres();
        let (low, top) = brush.mark.heights();
        let much = brush.mark.strength();
        // Flakes are there or are not; stains fade away.
        let (soft, most) = match brush.mark.wear() {
            Wear::Flaked { .. } => (0.06, 1.0),
            _ => (0.22, 0.4 + 0.6 * much),
        };
        let edge = 1.0 - 0.9 * much;
        let seed = self.seed ^ u64::from(brush.tint[2].to_bits());
        for flat in side.flats.iter().filter(|flat| brush.sticks_to(flat)) {
            let y = if brush.mark.faces() == Faces::Floors {
                flat.y
            } else {
                let base = ground(f32::midpoint(flat.s.0, flat.s.1), flat.out);
                (flat.y.0.max(base + low), flat.y.1.min(base + top))
            };
            let squares = |(from, to): (f32, f32), wide: f32| {
                (from / wide).floor() as i32..(to / wide).ceil() as i32
            };
            for row in squares(y, high) {
                let begins = self.chance(3, (row, 0)) * Surface::Stains.tile_metres();
                let of_row = (row as f32 * high, (row + 1) as f32 * high);
                for column in squares(flat.s, SQUARE) {
                    let of_column = (column as f32 * SQUARE, (column + 1) as f32 * SQUARE);
                    let band = (of_row.0.max(y.0), of_row.1.min(y.1));
                    let points = cut_to(&flat.points, of_column, band);
                    if side.hides(flat.out, &points) {
                        continue;
                    }
                    let at =
                        |point: &Point| brush.sheet(begins + point.s, (of_row.1 - point.y) / high);
                    let strength = |point: &Point| {
                        let place = side.at(point, 0.0);
                        if !within(place) {
                            return 0.0;
                        }
                        most * step(edge - soft, edge + soft, noise(seed, place, 2.6))
                    };
                    self.lay(side, flat.piece.1, &points, brush, &at, &strength);
                }
            }
        }
    }

    /// Bricks of another making in the courses of a wall of pale bricks.
    fn mend(&mut self, side: &Side, brush: &Brush, ground: &dyn Fn(f32, f32) -> f32) {
        let (low, top) = brush.mark.heights();
        let much = brush.mark.strength();
        let seed = self.seed ^ 0x4D45_4E44;
        let across = f32::from(BRICKS_ACROSS);
        let (_, high) = brush.strip.frame();
        // Neither a moulding nor the piece of a ring has room for its courses.
        let bricks = |flat: &&Flat| {
            let (wide, tall) = (flat.s.1 - flat.s.0, flat.y.1 - flat.y.0);
            flat.piece.0 == Surface::PaleBrick && tall > MOULDING && wide * tall > 0.12
        };
        for flat in side.flats.iter().filter(bricks) {
            let base = ground(f32::midpoint(flat.s.0, flat.s.1), flat.out);
            let points = cut_to(&flat.points, flat.s, (base + low, base + top));
            let range = |of: fn(&Point) -> f32| {
                let all = points.iter().map(of);
                let from = all.clone().fold(f32::INFINITY, f32::min);
                let to = all.fold(f32::NEG_INFINITY, f32::max);
                (from + 1e-3).floor() as i32..(to - 1e-3).ceil() as i32
            };
            for row in range(|point| point.uv.y) {
                let of_row = cut(&points, &|point| point.uv.y - row as f32);
                let of_row = cut(&of_row, &|point| (row + 1) as f32 - point.uv.y);
                let shift = (self.chance(4, (row, 0)) * across).floor();
                for column in range(|point| point.uv.x) {
                    let square = cut(&of_row, &|point| point.uv.x - column as f32);
                    let square = cut(&square, &|point| (column + 1) as f32 - point.uv.x);
                    if side.hides(flat.out, &square) {
                        continue;
                    }
                    let from = ((column as f32 + shift).rem_euclid(across)).floor();
                    let at = |point: &Point| {
                        let (u, v) = (point.uv.x - column as f32, point.uv.y - row as f32);
                        Vec2::new((from + u) / across, v.clamp(0.0, 1.0) * high)
                    };
                    let strength = |point: &Point| {
                        let place = side.at(point, 0.0);
                        much * (0.45 + 0.55 * step(0.3, 0.65, noise(seed, place, 2.2)))
                    };
                    self.lay(side, flat.piece.1, &square, brush, &at, &strength);
                }
            }
        }
    }
}

/// A side cut where a ledge over it begins, where its streaks are whole, and
/// where it ends: from where to where each stretch goes.
fn stretches(ledges: &[&Ledge], (from, to): (f32, f32)) -> Vec<(f32, f32)> {
    let mut cuts = vec![from, to];
    for ledge in ledges {
        let (start, stop) = ledge.s;
        let end = END.min((stop - start) * 0.5);
        cuts.extend([start, start + end, stop - end, stop]);
    }
    cuts.retain(|at| (from..=to).contains(at));
    cuts.sort_by(f32::total_cmp);
    cuts.windows(2)
        .map(|pair| (pair[0], pair[1]))
        .filter(|(from, to)| to - from > 1e-3)
        .collect()
}

/// What the soot leaves of the light of a face, at its most: of one that
/// looks down, of one that looks up.
const SOOTED: ([f32; 3], [f32; 3]) = ([0.42, 0.45, 0.52], [0.34, 0.35, 0.35]);

/// The tops and the undersides of the ledges, dark with soot: the corners
/// that are there are tinted, nothing is added.
fn soot(sides: &[(Side, Vec<Ledge>)], mark: &Worn, seed: u64, at: Vec3, up: f32) -> [f32; 3] {
    let clean = [1.0; 3];
    if up.abs() < 0.3 {
        return clean;
    }
    let (low, high) = mark.heights();
    let on = sides.iter().any(|(side, ledges)| {
        let (s, y, out) = side.place(at);
        mark.is_on(side.looks())
            && ledges.iter().any(|ledge| {
                let (within, over) = (ledge.out - out, y - ledge.y);
                let near = if up < 0.0 {
                    (-0.05..0.7).contains(&within) && over.abs() < 0.4
                } else {
                    (-0.3..1.0).contains(&within) && (0.0..0.9).contains(&over)
                };
                near && mark.ledges().holds(ledge.s.1 - ledge.s.0)
                    && (ledge.s.0 - 0.05..=ledge.s.1 + 0.05).contains(&s)
                    && (low..high).contains(&ledge.over)
            })
    });
    if !on {
        return clean;
    }
    let much = mark.strength() * (0.7 + 0.3 * noise(seed ^ 0x50_4F_54, at, 0.7));
    let most = if up < 0.0 { SOOTED.0 } else { SOOTED.1 };
    most.map(|left| 1.0 - much * (1.0 - left))
}

/// Lays the patina of an element over what was added to a chunk between two
/// marks, where it stands. `ground` is the height of the ground at a point of
/// the plan, `within` whether a place gets any.
fn lay(
    patina: &Patina,
    seed: u64,
    (from, to): (&Mark, &Mark),
    ground: &dyn Fn(Vec2) -> f32,
    within: &dyn Fn(Vec3) -> bool,
    chunk: &mut Chunk,
) {
    let mut faces = chunk.faces_between((from, to), &takes_dirt);
    faces.retain(|face| {
        let middle: Vec3 = face.corners.iter().map(|corner| corner.at).sum();
        // One walks on large faces: they are cut corner by corner.
        face.normal.y > 0.9 || within(middle / face.corners.len() as f32)
    });
    let under = |side: &Side, s: f32, out: f32| {
        let (y, uv) = (0.0, Vec2::ZERO);
        let at = side.at(&Point { s, y, out, uv }, 0.0);
        ground(Vec2::new(at.x, -at.z))
    };
    let sides: Vec<(Side, Vec<Ledge>)> = (side::walls(&faces).into_iter())
        .map(|side| {
            let ledges = ledge::of(&side, &|s, out| under(&side, s, out));
            (side, ledges)
        })
        .collect();
    let floor = side::floor(&faces);
    let mut films = Films {
        seed,
        laid: BTreeMap::new(),
        bricks: MeshBuffer::default(),
    };
    for mark in patina.marks() {
        let brush = Brush::of(mark);
        if mark.faces() == Faces::Floors {
            films.scatter(&floor, &brush, &|_, _| 0.0, within);
            continue;
        }
        for (side, ledges) in sides.iter().filter(|(side, _)| mark.is_on(side.looks())) {
            let ground = |s: f32, out: f32| under(side, s, out);
            match mark.wear() {
                Wear::Runs { down } | Wear::Crust { down } => {
                    films.hang(side, ledges, &brush, down);
                }
                Wear::Damp { up } | Wear::Moss { up } | Wear::Salt { up } => {
                    films.climb(side, &brush, up, &ground);
                }
                Wear::Flaked {
                    beneath: Beneath::Brick,
                } => films.lay_bare(side, &brush, &ground, within),
                Wear::Blotches | Wear::Flaked { .. } => {
                    films.scatter(side, &brush, &ground, within);
                }
                Wear::Mended => films.mend(side, &brush, &ground),
            }
        }
        if matches!(mark.wear(), Wear::Crust { .. }) {
            let which = |surface, matter| takes_dirt(surface) && mark.sticks_to(matter);
            chunk.tint_between((from, to), &which, &|at, normal, [r, g, b, a]| {
                let [red, green, blue] = soot(&sides, mark, seed, at, normal.y);
                [r * red, g * green, b * blue, a]
            });
        }
    }
    if films.bricks.triangle_count() > 0 {
        chunk.surface(Surface::PaleBrick).append(&films.bricks);
    }
    for (matter, films) in films.laid {
        chunk.made_of(Surface::Stains, matter).append(&films);
    }
}

/// Lays what the years left on an element over what was built of it: all
/// that was added to the chunk between two marks, already where it stands.
pub(crate) fn on(
    patina: &Patina,
    seed: u64,
    marks: (&Mark, &Mark),
    city: &City,
    chunk: &mut Chunk,
) {
    let ground = |point: Vec2| city.ground(point);
    lay(patina, seed, marks, &ground, &|_| true, chunk);
}

/// Lays what the years left on the pieces of ground somebody told, over
/// whatever lies or stands in them. Heights are above the sea.
pub(crate) fn within(city: &City, world: &mut World) {
    for (outline, patina) in city.patinas_within() {
        let inside = |at: Vec3| outline.contains(Vec2::new(at.x, -at.z));
        let start = outline.points().first().copied().unwrap_or_default();
        let seed = u64::from(start.x.to_bits()) << 32 | u64::from(start.y.to_bits());
        for chunk in world.chunks_near(reach(outline)) {
            let all = chunk.mark();
            lay(
                patina,
                seed,
                (&Mark::default(), &all),
                &|_| 0.0,
                &inside,
                chunk,
            );
        }
    }
}

/// The part of the plan whose chunks may have something in an outline: what
/// is large is in the chunk of its middle.
fn reach(outline: &Polygon) -> rimini_domain::shape::Aabb {
    outline.bounds().grown(crate::mesh::CHUNK_METRES * 0.5)
}

#[cfg(test)]
mod tests;
