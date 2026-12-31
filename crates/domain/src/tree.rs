//! Trees: what one looks like, how big it is, and where each of those was
//! learnt.
//!
//! A tree of the map is a point. A tree of the town is a plane with a
//! mottled trunk twenty metres high, a stone pine like an umbrella, a
//! cypress like a column: the [`TreeForm`] says which, the [`Tree`] how tall
//! and how wide. Of each of them it is known whether somebody wrote it on
//! the map, whether it was measured from the air, or whether it is a guess
//! ([`Source`]): what nobody measured is drawn from the usual sizes of the
//! form, always the same for the same tree.

use crate::rng::DetRng;

/// The shortest and the tallest tree, in metres: under the first it is a
/// shrub, over the second a mistake.
pub const HEIGHT: (f32, f32) = (1.5, 50.0);
/// The narrowest and the widest crown, in metres.
pub const CROWN: (f32, f32) = (0.5, 35.0);
/// The thinnest and the thickest trunk at the height of a chest, in metres
/// across.
pub const TRUNK: (f32, f32) = (0.04, 4.0);
/// How many times wider than the tree is tall a crown can be.
pub const WIDEST: f32 = 2.5;

/// The habit of a tree: what tells it from the others at a glance. Each
/// carries the name of the tree that has it in Rimini, and stands for the
/// others that look like it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TreeForm {
    /// A plane: a tall pale trunk with patches, heavy limbs, a wide open
    /// crown.
    Plane,
    /// A linden: a straight trunk under a dense crown shaped like an egg.
    Linden,
    /// A holm oak, and any round evergreen: a short dark trunk, a dense
    /// dark dome.
    HolmOak,
    /// A stone pine: a long bare trunk, often leaning, and a flat umbrella.
    StonePine,
    /// A cypress: a dark column.
    Cypress,
    /// A poplar: a tall trunk, a narrow light crown.
    Poplar,
    /// A palm: a rough trunk and a tuft of fronds.
    Palm,
    /// Any other tree that loses its leaves: a round crown on a trunk.
    Broadleaf,
    /// Any other conifer (a cedar, a fir): a dark cone, wide at the foot.
    Conifer,
    /// A hornbeam of the upright kind planted along streets: a broad flame,
    /// all its branches upwards, in leaf almost from the ground.
    Hornbeam,
    /// An olive: a short stout trunk, a low wide crown, grey-green and
    /// light.
    Olive,
    /// An oleander grown as a small tree, in flower.
    Oleander,
}

impl TreeForm {
    /// Every form, in a fixed order.
    pub const ALL: [Self; 12] = [
        Self::Plane,
        Self::Linden,
        Self::HolmOak,
        Self::StonePine,
        Self::Cypress,
        Self::Poplar,
        Self::Palm,
        Self::Broadleaf,
        Self::Conifer,
        Self::Hornbeam,
        Self::Olive,
        Self::Oleander,
    ];

    /// Whether a tree of this form usually keeps its leaves in winter.
    pub fn evergreen(self) -> bool {
        matches!(
            self,
            Self::HolmOak
                | Self::StonePine
                | Self::Cypress
                | Self::Palm
                | Self::Conifer
                | Self::Olive
                | Self::Oleander
        )
    }

    /// A short lower-case name: for data files and reports.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Plane => "plane",
            Self::Linden => "linden",
            Self::HolmOak => "holm_oak",
            Self::StonePine => "stone_pine",
            Self::Cypress => "cypress",
            Self::Poplar => "poplar",
            Self::Palm => "palm",
            Self::Broadleaf => "broadleaf",
            Self::Conifer => "conifer",
            Self::Hornbeam => "hornbeam",
            Self::Olive => "olive",
            Self::Oleander => "oleander",
        }
    }

    /// The form a short name stands for.
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|form| form.slug() == slug)
    }

    /// The sizes of a grown tree of this form in a town of the Adriatic
    /// coast: how tall (metres), how wide the crown for its height, how
    /// thick the trunk for its height. Estimates, used only where nobody
    /// measured.
    fn usual(self) -> Usual {
        let usual = |height, spread, girth| Usual {
            height,
            spread,
            girth,
        };
        match self {
            Self::Plane => usual((14.0, 22.0), (0.55, 0.8), 0.036),
            Self::Linden => usual((10.0, 16.0), (0.5, 0.7), 0.03),
            Self::HolmOak => usual((7.0, 12.0), (0.7, 0.95), 0.04),
            Self::StonePine => usual((12.0, 18.0), (0.6, 0.9), 0.034),
            Self::Cypress => usual((10.0, 16.0), (0.14, 0.22), 0.026),
            Self::Poplar => usual((16.0, 24.0), (0.3, 0.48), 0.028),
            Self::Palm => usual((5.0, 9.0), (0.5, 0.75), 0.06),
            Self::Broadleaf => usual((6.0, 11.0), (0.6, 0.85), 0.03),
            Self::Conifer => usual((10.0, 17.0), (0.38, 0.55), 0.034),
            Self::Hornbeam => usual((7.0, 12.0), (0.42, 0.62), 0.022),
            Self::Olive => usual((3.5, 6.0), (0.9, 1.25), 0.06),
            Self::Oleander => usual((2.5, 4.5), (0.8, 1.1), 0.035),
        }
    }
}

/// The usual sizes of a form.
#[derive(Debug, Clone, Copy)]
struct Usual {
    /// The shortest and the tallest, in metres.
    height: (f32, f32),
    /// The narrowest and the widest crown, as a part of the height.
    spread: (f32, f32),
    /// How thick the trunk is, as a part of the height.
    girth: f32,
}

/// Where something known about a tree comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    /// Somebody wrote it on the map.
    Map,
    /// It was measured from the air, or read on a survey of the place.
    Survey,
    /// Nobody knows: it is the usual for a tree of its form.
    Guess,
}

/// Something measured of a tree that cannot be.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum TreeError {
    /// Not a height a tree has.
    #[error("a tree {0} m tall")]
    Height(f32),
    /// Not a width a crown has, or one far too wide for the height.
    #[error("a crown {0} m wide")]
    Crown(f32),
    /// Not a thickness a trunk has.
    #[error("a trunk {0} m across")]
    Trunk(f32),
}

/// What is known of a tree before it is checked. Whatever is `None` is
/// drawn from the usual sizes of its form.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TreeSpec {
    /// Its habit, and who says so.
    pub form: Option<(TreeForm, Source)>,
    /// Whether it keeps its leaves in winter, where that is known apart
    /// from the form.
    pub evergreen: Option<bool>,
    /// How tall it is, in metres, and who says so.
    pub height: Option<(f32, Source)>,
    /// How wide its crown is, in metres, and who says so.
    pub crown: Option<(f32, Source)>,
    /// How thick its trunk is at the height of a chest, in metres across,
    /// and who says so.
    pub trunk: Option<(f32, Source)>,
}

/// A tree: its habit and its size, each with its source. Sizes are kept to
/// the decimetre (the trunk to the centimetre): nothing that measures a
/// tree is finer than that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tree {
    form: TreeForm,
    evergreen: bool,
    height_dm: u16,
    crown_dm: u16,
    trunk_cm: u16,
    /// Who says the form, the height, the crown and the trunk.
    sources: [Source; 4],
}

impl Tree {
    /// Checks what was measured and draws the rest from the usual sizes of
    /// the form: the same `seed` always gives the same tree. A measure that
    /// cannot be is an error that says which: the caller may leave it out
    /// and try again.
    pub fn new(spec: TreeSpec, seed: u64) -> Result<Self, TreeError> {
        let within = |value: f32, (least, most): (f32, f32)| {
            value.is_finite() && value >= least && value <= most
        };
        if let Some((height, _)) = spec.height.filter(|(height, _)| !within(*height, HEIGHT)) {
            return Err(TreeError::Height(height));
        }
        if let Some((crown, _)) = spec.crown.filter(|(crown, _)| !within(*crown, CROWN)) {
            return Err(TreeError::Crown(crown));
        }
        if let Some((trunk, _)) = spec.trunk.filter(|(trunk, _)| !within(*trunk, TRUNK)) {
            return Err(TreeError::Trunk(trunk));
        }
        let (form, form_source) = spec.form.unwrap_or((TreeForm::Broadleaf, Source::Guess));
        let usual = form.usual();
        // Always the same draws in the same order, whatever is measured: a
        // tree whose height is measured later keeps the crown it had.
        let mut rng = DetRng::new(seed ^ 0x54_52_45_45);
        let grown = rng.unit();
        let spread = rng.range(usual.spread.0, usual.spread.1);
        let stout = rng.range(0.85, 1.2);
        let (height, height_source) = match (spec.height, spec.crown) {
            (Some(height), _) => height,
            // A crown of that width belongs to a tree about this tall.
            (None, Some((crown, _))) => (
                (crown / spread).clamp(usual.height.0 * 0.5, usual.height.1 * 1.2),
                Source::Guess,
            ),
            (None, None) => (
                usual.height.0 + (usual.height.1 - usual.height.0) * grown,
                Source::Guess,
            ),
        };
        let (crown, crown_source) = spec
            .crown
            .unwrap_or(((height * spread).clamp(CROWN.0, CROWN.1), Source::Guess));
        if crown > height * WIDEST {
            return Err(TreeError::Crown(crown));
        }
        let (trunk, trunk_source) = spec.trunk.unwrap_or((
            (height * usual.girth * stout).clamp(TRUNK.0, TRUNK.1),
            Source::Guess,
        ));
        Ok(Self {
            form,
            evergreen: spec.evergreen.unwrap_or(form.evergreen()),
            height_dm: (height * 10.0).round() as u16,
            crown_dm: (crown * 10.0).round() as u16,
            trunk_cm: (trunk * 100.0).round() as u16,
            sources: [form_source, height_source, crown_source, trunk_source],
        })
    }

    /// A tree nothing is known about: every size is the usual one.
    pub fn guessed(seed: u64) -> Self {
        // Nothing is measured, so nothing can be wrong: the fallback is
        // never taken, and it is a tree all the same.
        Self::new(TreeSpec::default(), seed).unwrap_or(Self {
            form: TreeForm::Broadleaf,
            evergreen: false,
            height_dm: 80,
            crown_dm: 55,
            trunk_cm: 25,
            sources: [Source::Guess; 4],
        })
    }

    /// Its habit.
    pub fn form(&self) -> TreeForm {
        self.form
    }

    /// Whether it keeps its leaves in winter.
    pub fn evergreen(&self) -> bool {
        self.evergreen
    }

    /// How tall it is, in metres.
    pub fn height(&self) -> f32 {
        f32::from(self.height_dm) / 10.0
    }

    /// How wide its crown is, in metres.
    pub fn crown(&self) -> f32 {
        f32::from(self.crown_dm) / 10.0
    }

    /// How thick its trunk is at the height of a chest, in metres across.
    pub fn trunk(&self) -> f32 {
        f32::from(self.trunk_cm) / 100.0
    }

    /// Who says its form.
    pub fn form_source(&self) -> Source {
        self.sources[0]
    }

    /// Who says how tall it is.
    pub fn height_source(&self) -> Source {
        self.sources[1]
    }

    /// Who says how wide its crown is.
    pub fn crown_source(&self) -> Source {
        self.sources[2]
    }

    /// Who says how thick its trunk is.
    pub fn trunk_source(&self) -> Source {
        self.sources[3]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(height: f32, crown: f32) -> TreeSpec {
        TreeSpec {
            form: Some((TreeForm::StonePine, Source::Survey)),
            height: Some((height, Source::Survey)),
            crown: Some((crown, Source::Survey)),
            ..TreeSpec::default()
        }
    }

    #[test]
    fn what_was_measured_is_kept_and_says_where_it_comes_from() {
        let tree = Tree::new(measured(16.4, 11.2), 7).expect("a pine");
        assert_eq!(tree.form(), TreeForm::StonePine);
        assert!(tree.evergreen());
        assert!((tree.height() - 16.4).abs() < 0.051 && (tree.crown() - 11.2).abs() < 0.051);
        assert_eq!(
            (
                tree.form_source(),
                tree.height_source(),
                tree.crown_source()
            ),
            (Source::Survey, Source::Survey, Source::Survey)
        );
        // Nobody measured the trunk: it follows from the height, and says so.
        assert_eq!(tree.trunk_source(), Source::Guess);
        assert!(tree.trunk() > 0.3 && tree.trunk() < 0.8, "{}", tree.trunk());
    }

    #[test]
    fn what_nobody_measured_is_the_usual_for_the_form_and_always_the_same() {
        for form in TreeForm::ALL {
            let spec = TreeSpec {
                form: Some((form, Source::Map)),
                ..TreeSpec::default()
            };
            let usual = form.usual();
            let mut heights = std::collections::BTreeSet::new();
            for seed in 0..40 {
                let tree = Tree::new(spec, seed).expect("a tree");
                assert_eq!(tree, Tree::new(spec, seed).expect("the same tree"));
                assert!(
                    tree.height() >= usual.height.0 - 0.06
                        && tree.height() <= usual.height.1 + 0.06,
                    "{form:?}: {} m",
                    tree.height()
                );
                let spread = tree.crown() / tree.height();
                assert!(
                    spread >= usual.spread.0 - 0.02 && spread <= usual.spread.1 + 0.02,
                    "{form:?}: crown {} of {}",
                    tree.crown(),
                    tree.height()
                );
                assert_eq!(tree.form_source(), Source::Map);
                assert_eq!(tree.height_source(), Source::Guess);
                assert_eq!(tree.evergreen(), form.evergreen());
                heights.insert((tree.height() * 10.0) as i32);
            }
            // Not one tree forty times.
            assert!(heights.len() > 10, "{form:?}: {heights:?}");
            assert_eq!(TreeForm::from_slug(form.slug()), Some(form));
        }
        // A cypress is a column, a pine an umbrella.
        let of = |form| {
            let spec = TreeSpec {
                form: Some((form, Source::Map)),
                ..TreeSpec::default()
            };
            Tree::new(spec, 3).expect("a tree")
        };
        let (cypress, pine) = (of(TreeForm::Cypress), of(TreeForm::StonePine));
        assert!(cypress.crown() * 3.0 < cypress.height());
        assert!(pine.crown() * 2.0 > pine.height());
    }

    #[test]
    fn measuring_the_height_later_does_not_change_the_rest() {
        let before = Tree::new(TreeSpec::default(), 11).expect("a tree");
        let spec = TreeSpec {
            crown: Some((before.crown(), Source::Survey)),
            ..TreeSpec::default()
        };
        let after = Tree::new(spec, 11).expect("a tree");
        assert_eq!(before.crown(), after.crown());
        assert_eq!(after.crown_source(), Source::Survey);
        // The height that goes with a measured crown is still a guess.
        assert_eq!(after.height_source(), Source::Guess);
        assert!((after.height() - before.height()).abs() < before.height() * 0.5);
    }

    #[test]
    fn a_tree_of_no_size_at_all_is_refused_and_says_what_is_wrong() {
        let tall = |height| TreeSpec {
            height: Some((height, Source::Map)),
            ..TreeSpec::default()
        };
        assert_eq!(Tree::new(tall(0.4), 1), Err(TreeError::Height(0.4)));
        assert_eq!(Tree::new(tall(120.0), 1), Err(TreeError::Height(120.0)));
        assert!(matches!(
            Tree::new(tall(f32::NAN), 1),
            Err(TreeError::Height(_))
        ));
        assert_eq!(
            Tree::new(measured(12.0, 60.0), 1),
            Err(TreeError::Crown(60.0))
        );
        // Four metres tall and fifteen wide is a hedge seen from above.
        assert_eq!(
            Tree::new(measured(4.0, 15.0), 1),
            Err(TreeError::Crown(15.0))
        );
        let thick = TreeSpec {
            trunk: Some((9.0, Source::Map)),
            ..TreeSpec::default()
        };
        assert_eq!(Tree::new(thick, 1), Err(TreeError::Trunk(9.0)));
        // An evergreen broadleaf is said apart from its form.
        let magnolia = TreeSpec {
            evergreen: Some(true),
            ..TreeSpec::default()
        };
        let tree = Tree::new(magnolia, 1).expect("a tree");
        assert!(tree.evergreen() && tree.form() == TreeForm::Broadleaf);
        assert_eq!(Tree::guessed(5), Tree::guessed(5));
    }
}
