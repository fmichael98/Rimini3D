//! Trees: a trunk of its own thickness under a crown of sprays.
//!
//! A tree is as tall and as wide as its [`Tree`] says, to the centimetre,
//! counting only what one sees of it (the leaves, not the empty corners of
//! the cards they are painted on). The trunk is built here, tree by tree;
//! the crown is one of the models of the [`Grove`](crate::Grove), chosen by
//! habit and size (`grove.rs`), whose boughs are in `habit.rs` and whose
//! leaves are in `crown.rs`. Which model, how it is turned and how the trunk
//! leans are drawn from the id of the tree, so the same tree always comes
//! out the same.
//!
//! Triangles of a crown for who stands by it and for who sees it from
//! afar, for a tree 15 m tall and 9 m wide: see the test that keeps the list
//! true (`a_crown_costs_what_it_is_said_to`). A trunk is 80 triangles, 36
//! with [`Detail::Light`].

use core::f32::consts::TAU;

use glam::{Vec2, Vec3};
use rimini_domain::math::to_plan;
use rimini_domain::rng::DetRng;
use rimini_domain::tree::{Tree, TreeForm};

use crate::Detail;
use crate::grove::{Kind, VARIANTS};
use crate::mesh::{MeshBuffer, Surface, Tint, World, shade};

pub(crate) mod crown;
mod habit;

/// The mean colour of the painted leaves of the hedges and of the painted
/// pale bark, as light: a tint is the colour wanted over this (a test keeps
/// the two true).
const LEAF_MEAN: [f32; 3] = [0.68, 0.79, 0.56];
const PALE_BARK_MEAN: [f32; 3] = [0.83, 0.83, 0.79];

/// The tint that gives a painted surface a colour picked on screen.
fn tint_for(surface: Surface, colour: [u8; 3]) -> [f32; 3] {
    let mean = match surface {
        Surface::Foliage => LEAF_MEAN,
        Surface::PaleBark => PALE_BARK_MEAN,
        _ => [1.0; 3],
    };
    let wanted = crate::mesh::tint(rimini_domain::city::Colour(colour));
    [0, 1, 2].map(|channel| wanted[channel] / mean[channel])
}

/// The tint of a mass of leaves of a colour picked on screen: for hedges.
pub(crate) fn leaf_tint(colour: [u8; 3], tone: f32) -> Tint {
    let [red, green, blue] = tint_for(Surface::Foliage, colour);
    [red * tone, green * tone, blue * tone, 1.0]
}

/// The bark of a habit, its colour, and the part of the height the trunk is
/// bare for: from, to.
fn stem(form: TreeForm) -> (Surface, [u8; 3], (f32, f32)) {
    match form {
        // Cream and olive patches where the bark has flaked off.
        TreeForm::Plane => (Surface::PaleBark, [206, 200, 170], (0.26, 0.34)),
        TreeForm::Linden => (Surface::Bark, [230, 230, 226], (0.2, 0.27)),
        TreeForm::HolmOak => (Surface::Bark, [206, 198, 190], (0.2, 0.28)),
        // Thick plates of bark, grey outside and brown in the cracks.
        TreeForm::StonePine => (Surface::PaleBark, [150, 124, 104], (0.42, 0.54)),
        TreeForm::Cypress => (Surface::Bark, [206, 198, 190], (0.04, 0.07)),
        // A pale grey trunk.
        TreeForm::Poplar => (Surface::PaleBark, [190, 192, 180], (0.24, 0.32)),
        TreeForm::Palm => (Surface::Bark, [222, 212, 198], (0.66, 0.74)),
        TreeForm::Broadleaf => (Surface::Bark, [230, 230, 226], (0.28, 0.36)),
        TreeForm::Conifer => (Surface::Bark, [206, 198, 190], (0.08, 0.13)),
        TreeForm::Hornbeam => (Surface::Bark, [214, 210, 200], (0.05, 0.09)),
        // Grey, twisted, soon in branches.
        TreeForm::Olive => (Surface::Bark, [232, 224, 206], (0.24, 0.3)),
        TreeForm::Oleander => (Surface::Bark, [214, 200, 178], (0.26, 0.34)),
    }
}

/// A point at a distance and a bearing from the axis of the tree, at a height.
fn around(turn: f32, distance: f32, height: f32) -> Vec3 {
    let (sin, cos) = turn.sin_cos();
    Vec3::new(cos * distance, height, sin * distance)
}

/// Builds a tree with its foot where told: the trunk in the chunk of that
/// place, the crown planted in the grove.
pub(crate) fn tree(tree: &Tree, seed: u64, detail: Detail, foot: Vec3, world: &mut World) {
    let mut rng = DetRng::new(seed ^ 0x54_52_45_45_53);
    let (form, height) = (tree.form(), tree.height());
    let (bark, colour, bare) = stem(form);
    let clear = (height * rng.range(bare.0, bare.1)).min(height - 1.0);
    // Pines lean, away from the wind of the sea or towards the light.
    let lean = match form {
        TreeForm::StonePine => around(rng.range(0.0, TAU), height * rng.range(0.01, 0.07), 0.0),
        _ => Vec3::ZERO,
    };
    let (reach, deep) = (tree.crown() * 0.5, height - clear);
    let dusky = tree.evergreen() && !form.evergreen();
    let kind = Kind::near((form, dusky), (reach, deep), rng.below(VARIANTS));
    let top = foot + lean + Vec3::Y * clear;
    let turn = rng.range(0.0, TAU);
    let planted = world.grove_mut().plant(kind, top, turn, (reach, deep));

    let chest = tree.trunk() * 0.5;
    // As thick at the top as the limbs that go on from it.
    let neck = (habit::neck(form) * kind.size().1 * planted.wide).clamp(chest * 0.4, chest);
    let [red, green, blue] = tint_for(bark, colour);
    let trunk = Trunk {
        foot,
        lean,
        clear,
        chest,
        neck,
        // A trunk is never quite straight; a short thick one strays by
        // less of what it is thick, or it would stand beside its own foot.
        sway: around(
            rng.range(0.0, TAU),
            chest * rng.range(0.1, 0.5) * if form == TreeForm::Olive { 0.5 } else { 1.0 },
            0.0,
        ),
        roots: (rng.range(3.0, 5.99).floor(), rng.range(0.0, TAU)),
        palm: form == TreeForm::Palm,
    };
    let mesh = world.chunk_at(to_plan(foot)).surface(bark);
    trunk.build(mesh, detail, [red, green, blue, 1.0]);
}

/// A trunk from the ground to where the crown begins.
struct Trunk {
    foot: Vec3,
    /// Where its top stands off its foot.
    lean: Vec3,
    clear: f32,
    /// The radius at the height of a chest, which is what is measured, and
    /// where the crown begins.
    chest: f32,
    neck: f32,
    /// How far its middle stands off the line from foot to top.
    sway: Vec3,
    /// How many roots show at the foot, and the bearing of the first.
    roots: (f32, f32),
    palm: bool,
}

/// The height trunks are measured at, in metres.
const CHEST: f32 = 1.3;

impl Trunk {
    /// The middle of the trunk at a height.
    fn middle(&self, height: f32) -> Vec3 {
        let part = height / self.clear;
        let bend = (part * core::f32::consts::PI).sin();
        self.foot + Vec3::Y * height + self.lean * part * part + self.sway * bend
    }

    /// The radius at a height, towards a bearing: roots at the foot, then
    /// what was measured, thinner up to the crown.
    fn radius(&self, height: f32, turn: f32) -> f32 {
        let above = ((height - CHEST) / (self.clear - CHEST).max(0.1)).clamp(0.0, 1.0);
        let body = self.chest + (self.neck - self.chest) * above;
        if self.palm {
            // As thick all the way, swollen under the fronds and at the foot.
            let crown = ((height / self.clear - 0.85) / 0.15).clamp(0.0, 1.0);
            return self.chest * (0.95 + 0.4 * crown + 0.25 * (-height / 0.2).exp());
        }
        let root = 0.6 + 0.4 * (turn * self.roots.0 + self.roots.1).cos();
        body * (1.0 + 0.75 * root * (-height / (0.12 + self.chest * 0.25)).exp())
    }

    fn build(&self, mesh: &mut MeshBuffer, detail: Detail, tint: Tint) {
        let (sides, heights): (u32, &[f32]) = match detail {
            Detail::Full => (8, &[0.0, 0.14, 0.4, CHEST]),
            Detail::Light => (6, &[0.0, 0.3]),
        };
        let mut heights: Vec<f32> = heights
            .iter()
            .copied()
            .filter(|height| *height < self.clear * 0.6)
            .collect();
        heights.extend([self.clear * if self.palm { 0.85 } else { 0.62 }, self.clear]);
        let tile = Surface::Bark.tile_metres();
        // A whole number of pictures around it: no seam.
        let across = (TAU * self.chest / tile).round().max(1.0);
        let mut before: Option<Vec<u32>> = None;
        for height in heights {
            let middle = self.middle(height);
            // Darker under the leaves.
            let light = 1.0 - 0.35 * (height / self.clear).powi(3);
            let ring: Vec<u32> = (0..=sides)
                .map(|side| {
                    let part = side as f32 / sides as f32;
                    // The last corner is the first again.
                    let turn = (side % sides) as f32 / sides as f32 * TAU;
                    let out = around(turn, 1.0, 0.0);
                    mesh.vertex(
                        middle + out * self.radius(height, turn),
                        out,
                        Vec2::new(part * across, -height / tile),
                        shade(tint, light),
                    )
                })
                .collect();
            if let Some(old) = &before {
                for (low, high) in old.windows(2).zip(ring.windows(2)) {
                    mesh.face(low[0], high[0], high[1]);
                    mesh.face(low[0], high[1], low[1]);
                }
            }
            before = Some(ring);
        }
    }
}
#[cfg(test)]
mod tests {
    use rimini_domain::city::PropKind;
    use rimini_domain::tree::{Source, TreeSpec};
    use rimini_materials::{CUT, Texture, paint};

    use super::*;
    use crate::mesh::Chunk;

    fn measured(form: TreeForm, height: f32, crown: f32) -> Tree {
        let spec = TreeSpec {
            form: Some((form, Source::Survey)),
            height: Some((height, Source::Survey)),
            crown: Some((crown, Source::Survey)),
            ..TreeSpec::default()
        };
        Tree::new(spec, 1).expect("a tree")
    }

    /// One tree on its own, its foot at `foot`.
    fn planted(tree: &Tree, seed: u64, foot: Vec3) -> World {
        let mut world = World::default();
        super::tree(tree, seed, Detail::Full, foot, &mut world);
        world
    }

    /// The points of the crown of a tree where there is a leaf and not a
    /// hole: what one sees of it.
    fn leaves(world: &World, far: bool, sheet: &Texture) -> Vec<Vec3> {
        let mut chunk = Chunk::default();
        world
            .grove()
            .as_triangles(&world.grove().trees()[0], far, &mut chunk);
        let mesh = chunk.surface(Surface::Fronds);
        let mut seen = Vec::new();
        for face in mesh.indices.as_chunks::<3>().0 {
            let corner = |k: usize| Vec3::from(mesh.positions[face[k] as usize]);
            let uv = |k: usize| Vec2::from(mesh.uvs[face[k] as usize]);
            for a in 0..=20 {
                for b in 0..=20 - a {
                    let (a, b) = (a as f32 / 20.0, b as f32 / 20.0);
                    let c = 1.0 - a - b;
                    let at = (uv(0) * a + uv(1) * b + uv(2) * c) * sheet.size as f32;
                    // The bark of the limbs is on the same sheet: not a leaf.
                    if at.x > sheet.size as f32 * 0.5 && at.y > sheet.size as f32 * 0.875 {
                        continue;
                    }
                    let pixel = (at.y as usize * sheet.size as usize + at.x as usize) * 4 + 3;
                    if f32::from(sheet.albedo[pixel]) >= CUT * 255.0 {
                        seen.push(corner(0) * a + corner(1) * b + corner(2) * c);
                    }
                }
            }
        }
        seen
    }

    fn away(point: Vec3, foot: Vec3) -> f32 {
        Vec2::new(point.x - foot.x, point.z - foot.z).length()
    }

    #[test]
    fn what_one_sees_of_every_form_is_as_tall_and_as_wide_as_it_was_measured() {
        let foot = Vec3::new(40.0, 3.0, 25.0);
        let sheet = paint(Surface::Fronds, 512);
        for form in TreeForm::ALL {
            for (height, crown) in [(6.0, 3.0), (14.5, 9.0), (24.0, 16.0), (17.0, 3.2)] {
                let world = planted(&measured(form, height, crown), 99, foot);
                // A pine leans: its crown is as wide, a little off its foot.
                let axis = world.grove().trees()[0].at;
                assert!(form == TreeForm::StonePine || away(axis, foot) < 1e-3);
                assert!(away(axis, foot) <= height * 0.07 + 1e-3);
                for far in [false, true] {
                    let seen = leaves(&world, far, &sheet);
                    let high = seen.iter().map(|p| p.y - foot.y).fold(0.0, f32::max);
                    let wide = seen.iter().map(|p| away(*p, axis)).fold(0.0, f32::max);
                    // The leaves are painted: their tips miss the round they
                    // are drawn in by a few centimetres in a hundred.
                    assert!(
                        (high / height - 1.0).abs() < 0.05,
                        "{form:?} (far: {far}): {high} m tall, and not {height}"
                    );
                    assert!(
                        wide <= crown * 0.5 * 1.04 && wide >= crown * 0.5 * 0.88,
                        "{form:?} (far: {far}): reaches {wide} m for a crown of {crown}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_trunk_stands_on_the_ground_and_within_what_stops_a_walker() {
        let foot = Vec3::new(-7.0, 12.0, 31.0);
        for form in TreeForm::ALL {
            let tree = measured(form, 16.0, 9.0);
            let stops = PropKind::Tree(tree).footprint();
            for seed in 0..12 {
                let world = planted(&tree, seed, foot);
                let (_, chunk) = world.chunks().next().expect("a trunk");
                let (surface, trunk) = chunk.surfaces().next().expect("a trunk");
                assert!(matches!(surface, Surface::Bark | Surface::PaleBark));
                let (mut low, mut top) = (f32::INFINITY, f32::NEG_INFINITY);
                for position in &trunk.positions {
                    let point = Vec3::from(*position);
                    low = low.min(point.y);
                    top = top.max(point.y);
                    let height = point.y - foot.y;
                    // Where a body is: over the roots, which one steps on.
                    if (0.3..1.8).contains(&height) {
                        assert!(
                            away(point, foot) <= stops + 0.1,
                            "{form:?}: {} m out at {height} m, and stops at {stops}",
                            away(point, foot)
                        );
                    }
                }
                assert!((low - foot.y).abs() < 1e-3, "{form:?}: stands at {low}");
                // It ends where the crown begins.
                assert!((top - world.grove().trees()[0].at.y).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn a_crown_costs_what_it_is_said_to() {
        // Triangles of the crown of a tree 15 m tall and 9 m wide, near and far.
        let said = [
            (TreeForm::Plane, 878, 294),
            (TreeForm::Linden, 1590, 442),
            (TreeForm::HolmOak, 1384, 410),
            (TreeForm::StonePine, 1522, 504),
            (TreeForm::Cypress, 1796, 506),
            (TreeForm::Poplar, 1172, 394),
            (TreeForm::Palm, 680, 240),
            (TreeForm::Broadleaf, 1190, 366),
            (TreeForm::Conifer, 1408, 556),
            (TreeForm::Hornbeam, 1646, 454),
            (TreeForm::Olive, 1262, 366),
            (TreeForm::Oleander, 1784, 580),
        ];
        let found = said.map(|(form, ..)| {
            let world = planted(&measured(form, 15.0, 9.0), 5, Vec3::ZERO);
            let crown = &world.grove().crowns()[0];
            (
                form,
                crown.near.triangle_count(),
                crown.far.triangle_count(),
            )
        });
        assert_eq!(found, said);
        for (form, near, far) in said {
            assert!(near <= 1_800 && far <= 600 && far * 2 < near, "{form:?}");
        }
        // A trunk: rings of eight sides, or of six.
        for (detail, triangles) in [(Detail::Full, 80), (Detail::Light, 36)] {
            let mut world = World::default();
            let tree = measured(TreeForm::Plane, 15.0, 9.0);
            super::tree(&tree, 5, detail, Vec3::ZERO, &mut world);
            let (_, chunk) = world.chunks().next().expect("a trunk");
            assert_eq!(chunk.triangle_count(), triangles);
        }
    }

    #[test]
    fn the_tints_are_reckoned_on_the_colours_the_textures_really_have() {
        for (surface, said) in [
            (Surface::Foliage, LEAF_MEAN),
            (Surface::PaleBark, PALE_BARK_MEAN),
        ] {
            let texture = paint(surface, 64);
            let mut sum = [0.0_f64; 3];
            for pixel in texture.albedo.as_chunks::<4>().0 {
                let light =
                    crate::mesh::tint(rimini_domain::city::Colour([pixel[0], pixel[1], pixel[2]]));
                for channel in 0..3 {
                    sum[channel] += f64::from(light[channel]);
                }
            }
            let pixels = f64::from(texture.size * texture.size);
            for channel in 0..3 {
                let mean = (sum[channel] / pixels) as f32;
                assert!(
                    (mean / said[channel] - 1.0).abs() < 0.06,
                    "{surface:?}: {mean} and not {}",
                    said[channel]
                );
            }
        }
        // Leaves are dark: far from the pale green of a lawn in a drawing.
        let hedge = leaf_tint([68, 98, 42], 1.0);
        assert!(hedge[1] * LEAF_MEAN[1] < 0.15 && hedge[1] > hedge[0] && hedge[1] > hedge[2]);
        // And so are those of the crowns, green in every form, wherever they are.
        for form in TreeForm::ALL {
            let world = planted(&measured(form, 15.0, 9.0), 5, Vec3::ZERO);
            for tint in &world.grove().crowns()[0].near.colours {
                assert!(tint[1] * rimini_materials::SPRAY_MEAN < 0.6, "{form:?}");
            }
        }
    }

    #[test]
    fn the_same_tree_is_always_the_same_and_no_two_are_alike() {
        let tree = measured(TreeForm::Plane, 18.0, 12.0);
        let made = |seed| planted(&tree, seed, Vec3::ZERO);
        assert_eq!(made(7), made(7));
        // A row of the same tree: some share a crown, none stands the same way.
        let row: Vec<_> = (0..20).map(|seed| made(seed).grove().trees()[0]).collect();
        for (index, one) in row.iter().enumerate() {
            for other in &row[index + 1..] {
                assert!((one.turn - other.turn).abs() > 1e-4 || one.crown != other.crown);
            }
        }
    }

    #[test]
    fn trees_of_about_the_same_size_share_a_crown_little_stretched() {
        let mut world = World::default();
        for seed in 0..300_u32 {
            let size = 5.0 + seed as f32 * 0.05;
            let tree = measured(TreeForm::Broadleaf, size, size * 0.7);
            let foot = Vec3::X * seed as f32;
            super::tree(&tree, u64::from(seed), Detail::Light, foot, &mut world);
        }
        let grove = world.grove();
        assert_eq!(grove.trees().len(), 300);
        assert!(grove.crowns().len() <= 40, "{}", grove.crowns().len());
        let most = crate::grove::STEP.sqrt() * 1.01;
        for tree in grove.trees() {
            for stretch in [tree.wide, tree.tall] {
                assert!((1.0 / most..most).contains(&stretch), "{stretch}");
            }
        }
        // A model comes from its kind alone, whoever needed it first.
        let last = grove.trees()[299];
        let tree = measured(TreeForm::Broadleaf, 19.95, 19.95 * 0.7);
        let alone = planted(&tree, 299, Vec3::X * 299.0);
        assert_eq!(alone.grove().crowns()[0], grove.crowns()[last.crown]);
    }

    #[test]
    fn each_habit_has_its_own_outline() {
        let sheet = paint(Surface::Fronds, 256);
        // How wide the leaves are between two parts of the height of the tree.
        let width_in = |form: TreeForm, (from, to): (f32, f32)| {
            let world = planted(&measured(form, 16.0, 8.0), 3, Vec3::ZERO);
            let axis = world.grove().trees()[0].at;
            leaves(&world, false, &sheet)
                .into_iter()
                .filter(|p| p.y >= 16.0 * from && p.y <= 16.0 * to)
                .map(|p| away(p, axis))
                .fold(0.0, f32::max)
        };
        let (low, high) = ((0.0, 0.45), (0.75, 1.0));
        // An umbrella has nothing under it; a cypress is clothed to the foot.
        assert!(width_in(TreeForm::StonePine, low) < 0.01);
        assert!(width_in(TreeForm::Cypress, low) > 3.0);
        // A fir is widest at the foot, a pine at the top.
        assert!(width_in(TreeForm::Conifer, low) > width_in(TreeForm::Conifer, high) * 1.5);
        assert!(width_in(TreeForm::StonePine, high) > 3.0);
        // A hornbeam is in leaf to the foot and comes to a point; an olive is
        // wide all over its short trunk.
        assert!(width_in(TreeForm::Hornbeam, low) > 3.3);
        assert!(width_in(TreeForm::Hornbeam, (0.9, 1.0)) < 2.6);
        assert!(width_in(TreeForm::Olive, (0.3, 0.6)) > 3.0);
        // A plane and a holm oak are widest in the middle.
        for form in [TreeForm::Plane, TreeForm::HolmOak, TreeForm::Linden] {
            assert!(width_in(form, (0.45, 0.75)) > 3.3, "{form:?}");
        }
        // The bark of a plane and of a pine comes off in plates.
        let bark = |form| {
            let world = planted(&measured(form, 16.0, 8.0), 3, Vec3::ZERO);
            let (_, chunk) = world.chunks().next().expect("a trunk");
            let found: Vec<_> = chunk.surfaces().map(|(surface, _)| surface).collect();
            found
        };
        assert_eq!(bark(TreeForm::StonePine), [Surface::PaleBark]);
        assert_eq!(bark(TreeForm::Plane), [Surface::PaleBark]);
        assert_eq!(bark(TreeForm::HolmOak), [Surface::Bark]);
    }

    #[test]
    fn the_edge_of_a_crown_is_ragged_and_no_ball() {
        // How far out the leaves reach at every other degree around the tree,
        // and how much that changes from one to the next: next to nothing
        // for a ball.
        let sheet = paint(Surface::Fronds, 512);
        let found = TreeForm::ALL.map(|form| {
            let world = planted(&measured(form, 15.0, 10.0), 4, Vec3::ZERO);
            let axis = world.grove().trees()[0].at;
            let mut edge = vec![0.0_f32; 180];
            for point in leaves(&world, false, &sheet) {
                let turn = (point.z - axis.z).atan2(point.x - axis.x).rem_euclid(TAU);
                let step = (turn / TAU * 180.0) as usize % 180;
                edge[step] = edge[step].max(away(point, axis));
            }
            let changes: f32 = edge.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
            (form, changes / 179.0 / 5.0)
        });
        // As a part of half the width. A ball of ten sides, every other one
        // bulging by a fifth (the crowns of before), makes 0.011 at most.
        assert!(found.iter().all(|(_, rough)| *rough > 0.014), "{found:?}");
    }
}
