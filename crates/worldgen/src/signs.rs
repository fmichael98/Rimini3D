//! The signs of the shops, the plates of the streets, the numbers of the
//! doors.
//!
//! A sign is a board, a box or nothing at all, and the letters on it. Each
//! letter is one square cut from the sheet of our fonts
//! ([`rimini_materials::letters`]) and laid as a film a hair before its
//! board, in the colour of the sign: two triangles a letter, whatever it says
//! (`docs/adr/0031`). Letters that stand out of the wall are a few such films
//! one before the other.

mod writing;

use glam::{Vec2, Vec3};
use rimini_domain::city::City;
use rimini_domain::math::{sin_cos, to_world};
use rimini_domain::matter::Matter;
use rimini_domain::sign::{Outline, Sign, SignKind};
use rimini_domain::standing;

use crate::mesh::{Chunk, Surface, Tint, World, shade, tint};

/// How far before its board a letter lies, in metres.
const BEFORE: f32 = 0.006;
/// How far before its board a part of it in another colour lies.
const UNDER_THE_LETTERS: f32 = 0.003;
/// How far before a bare wall: farther than the dirt on it.
const BEFORE_A_WALL: f32 = 0.009;
/// Letters as bright as paint can be: white paper is not all light.
const PAINTED: f32 = 0.88;
/// How wide the rim of a box is, in metres.
const RIM: f32 = 0.025;
/// How far apart the films of a thick letter are, in metres, and how dark its
/// sides are.
const FILMS: (f32, f32) = (0.011, 0.5);
/// The arms of a cross are this share of its width.
const ARM: f32 = 0.34;
/// The iron that holds a flag: half its thickness, in metres, and its colour.
const IRON: (f32, Tint) = (0.02, [0.06, 0.06, 0.065, 1.0]);

/// An upright plane one writes on: the point of the plan under its middle,
/// the way of its right side and the way it looks.
#[derive(Debug, Clone, Copy)]
struct Plane {
    middle: Vec2,
    right: Vec2,
    out: Vec2,
    foot: f32,
}

impl Plane {
    /// The plane that looks `out` over a point of the plan.
    fn new(middle: Vec2, out: Vec2, foot: f32) -> Self {
        Self {
            middle,
            right: out.perp(),
            out,
            foot,
        }
    }

    /// A point of it: right of its middle, up from its foot, `z` before it.
    fn at(&self, place: Vec2, z: f32) -> Vec3 {
        let plan = self.middle + self.right * place.x + self.out * z;
        to_world(plan, self.foot + place.y)
    }

    /// A flat piece of it with any convex outline, counter-clockwise for who
    /// looks at it.
    fn piece(&self, chunk: &mut Chunk, dress: Dress, ring: &[Vec2], z: f32) {
        let corners: Vec<Vec3> = ring.iter().map(|corner| self.at(*corner, z)).collect();
        let tile = dress.surface.tile_metres();
        let sheet: Vec<Vec2> = (ring.iter())
            .map(|corner| Vec2::new(corner.x, -corner.y) / tile)
            .collect();
        let tints = vec![dress.colour; ring.len()];
        dress.on(chunk).fan(&corners, &sheet, &tints);
    }

    /// The sides of a box behind a piece of it, from `z.0` to `z.1`.
    fn sides(&self, chunk: &mut Chunk, dress: Dress, ring: &[Vec2], z: (f32, f32)) {
        let along = to_world(self.out, 0.0);
        for (a, b) in around(ring) {
            let across = (self.at(b, 0.0) - self.at(a, 0.0)).normalize_or(Vec3::Y);
            dress.on(chunk).quad_mapped(
                [
                    self.at(a, z.0),
                    self.at(b, z.0),
                    self.at(b, z.1),
                    self.at(a, z.1),
                ],
                along,
                across,
                dress.surface.tile_metres(),
                dress.colour,
            );
        }
    }

    /// What is written on a sign, `z` before the plane.
    fn write(&self, chunk: &mut Chunk, sign: &Sign, z: f32, matter: Matter) {
        let surface = if sign.is_lit() {
            Surface::LitLettering
        } else {
            Surface::Lettering
        };
        for (line, letters) in writing::letters(sign) {
            let colour = shade(tint(line.colour()), PAINTED);
            let films = (sign.relief() / FILMS.0).ceil() as u32;
            for film in 0..=films {
                // The last is the face of the letter, those behind its sides.
                let (z, colour) = if film == films {
                    (z + sign.relief(), colour)
                } else {
                    (z + film as f32 * FILMS.0, shade(colour, FILMS.1))
                };
                let mesh = chunk.made_of(surface, matter);
                for letter in &letters {
                    let corners = letter.corners.map(|corner| self.at(corner, z));
                    mesh.quad(corners, letter.sheet, colour);
                }
            }
        }
    }
}

/// What a face is drawn with and made of.
#[derive(Debug, Clone, Copy)]
struct Dress {
    surface: Surface,
    matter: Matter,
    colour: Tint,
}

impl Dress {
    fn on(self, chunk: &mut Chunk) -> &mut crate::mesh::MeshBuffer {
        chunk.made_of(self.surface, self.matter)
    }

    /// The face of a sign: a lamp shines through plastic, not through iron.
    fn face_of(sign: &Sign, colour: Tint) -> Self {
        match sign.kind() {
            SignKind::Plate { stone: true } => Self {
                surface: Surface::Marble,
                matter: Matter::Marble,
                colour,
            },
            _ if sign.is_lit() => Self {
                surface: Surface::LitBoard,
                matter: Matter::Glass,
                colour,
            },
            _ => Self {
                surface: Surface::Board,
                matter: Matter::Iron,
                colour,
            },
        }
    }

    /// The sides of a sign: never lit.
    fn sides_of(sign: &Sign, colour: Tint) -> Self {
        match sign.kind() {
            SignKind::Plate { stone: true } => Self::face_of(sign, colour),
            _ => Self {
                surface: Surface::Board,
                matter: Matter::Iron,
                colour,
            },
        }
    }
}

/// Every side of an outline: a corner and the next.
fn around(ring: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    let next = ring.iter().cycle().skip(1);
    ring.iter().copied().zip(next.copied())
}

/// The corners of a rectangle, counter-clockwise from the lower left one.
fn square((low, high): (Vec2, Vec2)) -> [Vec2; 4] {
    [
        low,
        Vec2::new(high.x, low.y),
        high,
        Vec2::new(low.x, high.y),
    ]
}

/// The outline of the face of a sign so wide and so high, `inset` metres
/// inside its edge.
fn outline(shape: Outline, (wide, high): (f32, f32), inset: f32) -> Vec<Vec2> {
    /// Sides of half a round.
    const HALF: u16 = 12;
    let half = wide * 0.5 - inset;
    // From the right end over the top to the left one, and on around.
    let turn = |step: u16| core::f32::consts::PI * f32::from(step) / f32::from(HALF);
    match shape {
        Outline::Square => square((Vec2::new(-half, inset), Vec2::new(half, high - inset))).into(),
        Outline::Arched(rise) => {
            let springs = (high - rise).max(inset);
            let rise = high - inset - springs;
            let arch = (0..=HALF).map(|step| {
                let (sin, cos) = sin_cos(turn(step));
                Vec2::new(half * cos, springs + rise * sin)
            });
            let feet = [Vec2::new(-half, inset), Vec2::new(half, inset)];
            // An arch that springs from the foot has no upright sides.
            let feet = feet.into_iter().filter(|_| springs > inset + 1e-3);
            feet.chain(arch).collect()
        }
        Outline::Round => (0..HALF * 2)
            .map(|step| {
                let (sin, cos) = sin_cos(turn(step));
                Vec2::new(half * cos, high * 0.5 + (high * 0.5 - inset) * sin)
            })
            .collect(),
    }
}

/// A box with a rim around its face, from `z.0` to `z.1` before its plane.
fn boxed(plane: &Plane, sign: &Sign, size: (f32, f32), z: (f32, f32), chunk: &mut Chunk) {
    let Some(board) = sign.board() else {
        return;
    };
    let face = Dress::face_of(sign, tint(board));
    let edge = Dress::sides_of(sign, tint(sign.frame().unwrap_or(board)));
    let whole = outline(sign.outline(), size, 0.0);
    if z.1 > z.0 {
        plane.sides(chunk, edge, &whole, z);
    }
    let rim = sign.frame().map_or(0.0, |_| RIM.min(size.1 * 0.12));
    let within = outline(sign.outline(), size, rim);
    if rim > 0.0 {
        for ((a, b), (c, d)) in around(&whole).zip(around(&within)) {
            plane.piece(chunk, edge, &[a, b, d, c], z.1);
        }
    }
    plane.piece(chunk, face, &within, z.1);
    let inner = (
        Vec2::new(rim - size.0 * 0.5, rim),
        Vec2::new(size.0 * 0.5 - rim, size.1 - rim),
    );
    for field in sign.fields() {
        let half = field.size * 0.5;
        let part = (
            (field.middle - half).max(inner.0),
            (field.middle + half).min(inner.1),
        );
        let dress = Dress {
            colour: tint(field.colour),
            ..face
        };
        plane.piece(chunk, dress, &square(part), z.1 + UNDER_THE_LETTERS);
    }
}

/// The cross of a pharmacy, read from both sides.
fn cross(planes: [Plane; 2], sign: &Sign, high: f32, half: f32, chunk: &mut Chunk) {
    let Some(board) = sign.board() else {
        return;
    };
    let face = Dress::face_of(sign, tint(board));
    let edge = Dress::sides_of(sign, tint(sign.frame().unwrap_or(board)));
    let (wide, arm) = (sign.width() * 0.5, sign.width() * ARM * 0.5);
    let (middle, tall) = (high * 0.5, high * ARM * 0.5);
    let parts = [
        (Vec2::new(-arm, 0.0), Vec2::new(arm, high)),
        (
            Vec2::new(-wide, middle - tall),
            Vec2::new(-arm, middle + tall),
        ),
        (
            Vec2::new(arm, middle - tall),
            Vec2::new(wide, middle + tall),
        ),
    ];
    for part in parts {
        for plane in &planes {
            plane.piece(chunk, face, &square(part), half);
        }
        planes[0].sides(chunk, edge, &square(part), (-half, half));
    }
}

/// A sign, built with the ground at height nothing.
fn sign(sign: &Sign, chunk: &mut Chunk) {
    let (foot, top) = sign.heights();
    let (wide, high, deep) = (sign.width(), top - foot, sign.kind().deep());
    let on_the_wall = Plane::new(sign.at(), sign.out(), foot);
    let z = sign.off();
    match sign.kind() {
        SignKind::Box { .. } | SignKind::Plate { .. } => {
            let matter = match sign.kind() {
                SignKind::Plate { stone: true } => Matter::Marble,
                _ => Matter::Iron,
            };
            boxed(&on_the_wall, sign, (wide, high), (z, z + deep), chunk);
            on_the_wall.write(chunk, sign, z + deep + BEFORE, matter);
        }
        SignKind::Letters | SignKind::Decal | SignKind::Valance => {
            let (matter, before) = match sign.kind() {
                SignKind::Decal => (Matter::Glass, BEFORE),
                SignKind::Valance => (Matter::Wood, BEFORE_A_WALL),
                _ if sign.relief() > 0.0 => (Matter::Iron, BEFORE_A_WALL),
                _ => (Matter::Plaster, BEFORE_A_WALL),
            };
            boxed(
                &on_the_wall,
                sign,
                (wide, high),
                (z + before, z + before),
                chunk,
            );
            let before = if sign.board().is_some() {
                before + BEFORE
            } else {
                before
            };
            on_the_wall.write(chunk, sign, z + before, matter);
        }
        SignKind::Flag { arm, .. } | SignKind::Cross { arm, .. } => {
            let middle = sign.at() + sign.out() * (z + arm + wide * 0.5);
            let sides = [sign.right(), -sign.right()].map(|out| Plane::new(middle, out, foot));
            if matches!(sign.kind(), SignKind::Cross { .. }) {
                cross(sides, sign, high, deep * 0.5, chunk);
            } else {
                two_faced(sides, sign, (wide, high), deep, chunk);
            }
            held(sign, (z, z + arm), chunk);
        }
        SignKind::Totem { .. } => {
            let middle = sign.at() + sign.out() * z;
            let sides = [sign.out(), -sign.out()].map(|out| Plane::new(middle, out, foot));
            two_faced(sides, sign, (wide, high), deep, chunk);
        }
    }
}

/// A board read from both sides.
fn two_faced(planes: [Plane; 2], sign: &Sign, size: (f32, f32), deep: f32, chunk: &mut Chunk) {
    for (index, plane) in planes.iter().enumerate() {
        // The sides are drawn once.
        let back = if index == 0 { -deep * 0.5 } else { deep * 0.5 };
        boxed(plane, sign, size, (back, deep * 0.5), chunk);
        plane.write(chunk, sign, deep * 0.5 + BEFORE, Matter::Iron);
    }
}

/// The two bars that hold a flag to its wall, from `reach.0` to `reach.1`.
fn held(sign: &Sign, reach: (f32, f32), chunk: &mut Chunk) {
    let (foot, top) = sign.heights();
    let long = reach.1 - reach.0;
    let rows = match sign.kind() {
        // A cross is held by its middle.
        SignKind::Cross { .. } => [0.42, 0.58],
        _ => [0.12, 0.88],
    };
    if long < 0.02 {
        return;
    }
    for share in rows {
        let middle = sign.at() + sign.out() * f32::midpoint(reach.0, reach.1);
        let base = to_world(middle, foot + (top - foot) * share - IRON.0);
        chunk.surface(Surface::Metal).slab(
            base,
            to_world(sign.out(), 0.0),
            Vec3::new(long, IRON.0 * 2.0, IRON.0 * 2.0),
            Surface::Metal.tile_metres(),
            IRON.1,
        );
    }
}

/// Hangs every sign of a city, each as high as the building it is on.
pub(crate) fn hang(city: &City, world: &mut World) {
    for one in city.signs() {
        let level = standing::of_a_sign(city, one);
        let chunk = world.chunk_at(one.at());
        let mark = chunk.mark();
        sign(one, chunk);
        chunk.lift_since(&mark, &|_| level);
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::Colour;
    use rimini_domain::sign::fixtures::over_a_door;
    use rimini_domain::sign::{Field, SignSpec};

    use super::*;

    fn built(spec: SignSpec) -> Chunk {
        let mut chunk = Chunk::default();
        sign(&Sign::new(spec).expect("a sign"), &mut chunk);
        chunk
    }

    /// The box around what is drawn with a surface.
    fn around_all(chunk: &Chunk, wanted: Surface) -> (Vec3, Vec3) {
        let pieces = chunk.surfaces().filter(|(surface, _)| *surface == wanted);
        let corners = pieces.flat_map(|(_, mesh)| mesh.positions.iter().copied());
        corners.map(Vec3::from_array).fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(low, high), at| (low.min(at), high.max(at)),
        )
    }

    fn triangles(chunk: &Chunk, wanted: Surface) -> usize {
        let pieces = chunk.surfaces().filter(|(surface, _)| *surface == wanted);
        pieces.map(|(_, mesh)| mesh.triangle_count()).sum()
    }

    #[test]
    fn a_box_stands_out_of_its_wall_with_its_letters_before_it() {
        let chunk = built(over_a_door("BAR"));
        // The wall looks south: z grows out of it.
        let (low, high) = around_all(&chunk, Surface::Board);
        assert!((high - Vec3::new(1.5, 3.5, 0.15)).length() < 1e-4, "{high}");
        assert!((low - Vec3::new(-1.5, 3.0, 0.0)).length() < 1e-4, "{low}");
        let (near, far) = around_all(&chunk, Surface::Lettering);
        assert!((near.z - 0.156).abs() < 1e-4 && (far.z - 0.156).abs() < 1e-4);
        // Two triangles a letter, whatever they say.
        assert_eq!(triangles(&chunk, Surface::Lettering), 6);
        assert_eq!(triangles(&chunk, Surface::Board), 10);
        // Everything is seen from the street.
        for (surface, mesh) in chunk.surfaces() {
            let front = mesh
                .normals
                .iter()
                .filter(|normal| normal[2] > 0.99)
                .count();
            assert!(front >= 4, "{surface:?}");
            assert!(mesh.normals.iter().all(|normal| normal[2] > -0.99));
        }
    }

    #[test]
    fn a_sign_that_shines_has_a_face_and_letters_that_do_and_sides_that_do_not() {
        let mut spec = over_a_door("BAR");
        (spec.lit, spec.frame) = (true, Some(Colour([90, 90, 90])));
        let chunk = built(spec);
        assert_eq!(triangles(&chunk, Surface::LitBoard), 2);
        assert_eq!(triangles(&chunk, Surface::LitLettering), 6);
        assert_eq!(triangles(&chunk, Surface::Lettering), 0);
        // A part of the face in another colour shines too, under the letters.
        let mut spec = over_a_door("BAR");
        spec.lit = true;
        spec.fields.push(Field {
            middle: Vec2::new(-0.5, 0.25),
            size: Vec2::new(1.0, 0.4),
            colour: Colour([10, 10, 80]),
        });
        assert_eq!(triangles(&built(spec), Surface::LitBoard), 4);
        // Four sides and the four strips of the rim.
        assert_eq!(triangles(&chunk, Surface::Board), 16);
    }

    #[test]
    fn a_round_face_and_an_arched_one_are_as_wide_and_as_high_as_they_were_told() {
        for (shape, share) in [
            (Outline::Round, core::f32::consts::FRAC_PI_4),
            (
                Outline::Arched(0.4),
                0.2 + 0.8 * core::f32::consts::FRAC_PI_4,
            ),
            (Outline::Arched(0.5), core::f32::consts::FRAC_PI_4),
        ] {
            let mut spec = over_a_door("BAR");
            (spec.outline, spec.frame) = (shape, Some(Colour([90, 90, 90])));
            let chunk = built(spec);
            let (low, high) = around_all(&chunk, Surface::Board);
            assert!(
                (low.x + 1.5).abs() < 1e-3 && (high.x - 1.5).abs() < 1e-3,
                "{low} {high}"
            );
            assert!((high.y - 3.5).abs() < 1e-3 && (low.y - 3.0).abs() < 1e-3);
            // The face and its rim cover the shape once.
            let mut area = 0.0;
            for (_, mesh) in chunk
                .surfaces()
                .filter(|(surface, _)| *surface == Surface::Board)
            {
                for corners in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] = corners.map(|at| Vec3::from_array(mesh.positions[at as usize]));
                    let across = (b - a).cross(c - a) * 0.5;
                    area += across.z.max(0.0);
                }
            }
            assert!(
                (area / (3.0 * 0.5) / share - 1.0).abs() < 0.03,
                "{shape:?} {area}"
            );
        }
    }

    #[test]
    fn letters_on_a_wall_have_no_board_and_stand_out_as_much_as_they_are_thick() {
        let mut spec = over_a_door("BAR");
        (spec.kind, spec.board, spec.relief) = (SignKind::Letters, None, 0.03);
        let chunk = built(spec);
        assert_eq!(triangles(&chunk, Surface::Board), 0);
        let (near, far) = around_all(&chunk, Surface::Lettering);
        assert!(
            near.z > 0.005 && (far.z - 0.039).abs() < 1e-3,
            "{near} {far}"
        );
        // The face is drawn last, over the films behind it.
        let (_, mesh) = chunk.surfaces().next().expect("letters");
        assert!(mesh.positions.iter().map(|at| at[2]).is_sorted());
    }

    #[test]
    fn a_flag_is_read_from_both_sides_and_held_by_two_bars() {
        let mut spec = over_a_door("BAR");
        spec.kind = SignKind::Flag {
            deep: 0.1,
            arm: 0.3,
        };
        (spec.width, spec.heights) = (0.8, (3.0, 3.6));
        let chunk = built(spec);
        let (low, high) = around_all(&chunk, Surface::Board);
        assert!((low - Vec3::new(-0.05, 3.0, 0.3)).length() < 1e-4, "{low}");
        assert!((high - Vec3::new(0.05, 3.6, 1.1)).length() < 1e-4, "{high}");
        assert_eq!(triangles(&chunk, Surface::Lettering), 12);
        // Neither side is a mirror of the other: on both one reads from left
        // to right, so the sheet runs along the right hand of who looks.
        for (_, mesh) in chunk
            .surfaces()
            .filter(|(surface, _)| *surface == Surface::Lettering)
        {
            for face in 0..6 {
                let at = |corner: usize| Vec3::from_array(mesh.positions[face * 4 + corner]);
                let normal = Vec3::from_array(mesh.normals[face * 4]);
                let right = (at(1) - at(0)).normalize();
                assert!(right.cross(Vec3::Y).dot(normal) > 0.99);
                assert!(mesh.uvs[face * 4][0] < mesh.uvs[face * 4 + 1][0]);
            }
        }
        assert_eq!(triangles(&chunk, Surface::Metal), 24);
    }

    #[test]
    fn a_cross_and_a_post_and_a_plate_are_what_they_are() {
        let mut spec = over_a_door("BAR");
        spec.kind = SignKind::Cross {
            deep: 0.14,
            arm: 0.25,
        };
        (spec.width, spec.heights, spec.lit) = (0.9, (3.0, 3.9), true);
        spec.lines.clear();
        let chunk = built(spec);
        // Three pieces on each side.
        assert_eq!(triangles(&chunk, Surface::LitBoard), 12);
        let mut spec = over_a_door("BAR");
        spec.kind = SignKind::Totem { deep: 0.2 };
        (spec.width, spec.heights, spec.off) = (0.8, (0.0, 2.4), 2.0);
        let (low, high) = around_all(&built(spec), Surface::Board);
        assert!((low - Vec3::new(-0.4, 0.0, 1.9)).length() < 1e-4, "{low}");
        assert!((high - Vec3::new(0.4, 2.4, 2.1)).length() < 1e-4, "{high}");
        let mut spec = over_a_door("VIA");
        spec.kind = SignKind::Plate { stone: true };
        let chunk = built(spec);
        assert!(triangles(&chunk, Surface::Marble) > 0 && triangles(&chunk, Surface::Board) == 0);
    }

    #[test]
    fn a_sign_hangs_as_high_as_the_house_it_is_on() {
        use rimini_domain::fixtures;

        let mut parts = fixtures::hilly_district_parts();
        let house = &parts.buildings[0];
        let level = standing::level(&parts.terrain, house);
        let (a, b) = house.outline().edges().next().expect("a wall");
        let along = (b - a).normalize();
        let spec = SignSpec {
            at: a.midpoint(b),
            out: Vec2::new(along.y, -along.x),
            width: 1.0,
            ..over_a_door("BAR")
        };
        parts.signs = vec![Sign::new(spec).expect("a sign")];
        let city = City::new(parts).expect("a city");
        let mut world = World::default();
        hang(&city, &mut world);
        let (_, chunk) = world.chunks().next().expect("a piece");
        let (low, high) = around_all(chunk, Surface::Board);
        assert!((low.y - level - 3.0).abs() < 1e-3 && (high.y - level - 3.5).abs() < 1e-3);
        assert!((city.ground(a.midpoint(b)) - level).abs() < 3.0);
    }
}
