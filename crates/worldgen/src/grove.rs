//! The crowns of the trees: a few models, each standing in many places.
//!
//! A crown worth looking at takes a thousand triangles and there are two
//! thousand trees in town: one mesh for each would weigh as much as all the
//! houses. Trees of the same habit and of about the same size share a crown
//! instead (`docs/adr/0014`): each has it turned its own way and brought to
//! its own measures, to the centimetre. Trunks are not shared: a trunk is
//! what one stands beside and walks into, and it has its own thickness.

use core::f32::consts::TAU;
use std::collections::BTreeMap;

use glam::Vec3;
use rimini_domain::tree::TreeForm;

use crate::mesh::{Chunk, MeshBuffer, Surface};
use crate::trees::crown;

/// How many crowns are drawn for trees of the same habit and size.
pub const VARIANTS: u32 = 3;

/// How much larger each size of crown is than the one before: no tree has a
/// crown stretched by more than the square root of this.
pub(crate) const STEP: f32 = 1.45;

/// Which crown a tree has: its habit, whether it is one of the dark ones
/// among trees that lose their leaves, about how wide and how deep it is,
/// and which of the crowns that are alike in all of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Kind {
    form: TreeForm,
    dusky: bool,
    /// Half the width: this many steps from one metre.
    wide: i8,
    /// The depth: this many steps from half the width.
    deep: i8,
    variant: u8,
}

impl Kind {
    /// The kind of crown that comes closest to half a width and a depth, in
    /// metres.
    pub(crate) fn near(
        (form, dusky): (TreeForm, bool),
        (reach, deep): (f32, f32),
        variant: u32,
    ) -> Self {
        let steps = |ratio: f32| (ratio.max(1e-3).ln() / STEP.ln()).round();
        let wide = steps(reach);
        Self {
            form,
            dusky,
            wide: wide as i8,
            deep: steps(deep / STEP.powf(wide)) as i8,
            variant: (variant % VARIANTS) as u8,
        }
    }

    /// The habit of the trees it belongs to.
    pub fn form(self) -> TreeForm {
        self.form
    }

    /// Whether it is darker than its habit: evergreen among trees that are not.
    pub(crate) fn dusky(self) -> bool {
        self.dusky
    }

    /// Half the width of the model and its depth, in metres.
    pub fn size(self) -> (f32, f32) {
        let reach = STEP.powi(i32::from(self.wide));
        (reach, reach * STEP.powi(i32::from(self.deep)))
    }

    /// A number of its own: what the model is drawn from.
    pub(crate) fn seed(self) -> u64 {
        [
            self.form as u64,
            u64::from(self.dusky),
            self.wide as u64 & 0xFF,
            self.deep as u64 & 0xFF,
            u64::from(self.variant),
        ]
        .into_iter()
        .fold(0x54_52_45_45, |seed, part| {
            (seed ^ part).wrapping_mul(0x0100_0000_01B3)
        })
    }
}

/// A crown as it is modelled: its middle axis is the vertical through the
/// origin, which is where the trunk ends and the crown begins. All of it is
/// drawn with [`Surface::Fronds`], limbs too.
#[derive(Debug, Clone, PartialEq)]
pub struct Crown {
    /// What it is a model of.
    pub kind: Kind,
    /// For who stands by the tree.
    pub near: MeshBuffer,
    /// For who sees it from across the square: fewer and larger sprays on
    /// the same boughs.
    pub far: MeshBuffer,
}

/// A crown where it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Planted {
    /// Which of the models ([`Grove::crowns`]).
    pub crown: usize,
    /// The top of the trunk: the origin of the model goes here.
    pub at: Vec3,
    /// How far it is turned around the vertical, in radians: anticlockwise
    /// seen from above, like every rotation around +Y.
    pub turn: f32,
    /// How many times wider than the model it is.
    pub wide: f32,
    /// How many times deeper than the model it is.
    pub tall: f32,
}

impl Planted {
    /// Where a point of the model is in the world: made wider and deeper,
    /// turned, brought to its place.
    pub fn place(&self, point: Vec3) -> Vec3 {
        self.at + self.turned(point * Vec3::new(self.wide, self.tall, self.wide))
    }

    /// Which way a normal of the model faces in the world.
    pub fn facing(&self, normal: Vec3) -> Vec3 {
        self.turned(normal / Vec3::new(self.wide, self.tall, self.wide))
            .normalize_or(Vec3::Y)
    }

    fn turned(&self, point: Vec3) -> Vec3 {
        let (sin, cos) = self.turn.sin_cos();
        Vec3::new(
            point.x * cos + point.z * sin,
            point.y,
            point.z * cos - point.x * sin,
        )
    }
}

/// All the crowns of a world.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Grove {
    crowns: Vec<Crown>,
    known: BTreeMap<Kind, usize>,
    trees: Vec<Planted>,
}

impl Grove {
    /// Plants a crown `reach` metres to each side and `deep` metres tall on
    /// a trunk that ends at `at`. The model is made the first time a tree
    /// needs it, from its kind alone: which trees came before is nothing to
    /// it. Returns the model, for who builds the trunk under it.
    pub(crate) fn plant(
        &mut self,
        kind: Kind,
        at: Vec3,
        turn: f32,
        (reach, deep): (f32, f32),
    ) -> Planted {
        let crowns = &mut self.crowns;
        let crown = *self.known.entry(kind).or_insert_with(|| {
            crowns.push(crown::model(kind));
            crowns.len() - 1
        });
        let size = kind.size();
        let planted = Planted {
            crown,
            at,
            turn: turn.rem_euclid(TAU),
            wide: reach / size.0,
            tall: deep / size.1,
        };
        self.trees.push(planted);
        planted
    }

    /// The models, in the order the trees first needed them.
    pub fn crowns(&self) -> &[Crown] {
        &self.crowns
    }

    /// Gives the models away, in the same order: a renderer takes them
    /// without copying.
    pub fn into_crowns(self) -> impl Iterator<Item = Crown> {
        self.crowns.into_iter()
    }

    /// Every tree of the town: where its crown stands and which it is.
    pub fn trees(&self) -> &[Planted] {
        &self.trees
    }

    /// Triangles of the models, near and far, each counted once: what the
    /// crowns weigh.
    pub fn triangle_count(&self) -> usize {
        self.crowns
            .iter()
            .map(|crown| crown.near.triangle_count() + crown.far.triangle_count())
            .sum()
    }

    /// Corners of the models, near and far, each counted once.
    pub fn vertex_count(&self) -> usize {
        self.crowns
            .iter()
            .map(|crown| crown.near.positions.len() + crown.far.positions.len())
            .sum()
    }

    /// Triangles drawn if every tree of the town were seen from near, and
    /// from far.
    pub fn triangles_planted(&self) -> (usize, usize) {
        self.trees
            .iter()
            .filter_map(|tree| self.crowns.get(tree.crown))
            .fold((0, 0), |(near, far), crown| {
                (
                    near + crown.near.triangle_count(),
                    far + crown.far.triangle_count(),
                )
            })
    }

    /// Adds the crown of a tree to a chunk as plain triangles, where it
    /// stands: for whoever cannot repeat a model.
    pub fn as_triangles(&self, tree: &Planted, far: bool, chunk: &mut Chunk) {
        let Some(crown) = self.crowns.get(tree.crown) else {
            return;
        };
        let mut mesh = if far { &crown.far } else { &crown.near }.clone();
        for position in &mut mesh.positions {
            *position = tree.place(Vec3::from(*position)).into();
        }
        for normal in &mut mesh.normals {
            *normal = tree.facing(Vec3::from(*normal)).into();
        }
        for tangent in &mut mesh.tangents {
            let [x, y, z, hand] = *tangent;
            let turned = tree.turned(Vec3::new(x, y, z));
            *tangent = [turned.x, turned.y, turned.z, hand];
        }
        chunk.surface(Surface::Fronds).append(&mesh);
    }
}
