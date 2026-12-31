//! A statue on its pedestal, from its measures to stone and metal: a
//! plinth in steps, a shaft with a sunk panel in each of its faces, a
//! cornice, and on top a figure made of a few plain volumes.
//!
//! The figure is nobody's portrait: a seat, a body, a head, two arms, as
//! large as the measures say. Built at height zero and lifted to the
//! ground by who calls ([`crate::build_with`]).

use glam::{Vec2, Vec3};
use rimini_domain::math::{right_of, to_world};
use rimini_domain::statue::{Pose, Statue};

use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, tint};
use crate::turned::{Shading, bar, sunk_panel, sweep};

/// What the measures of a pedestal do not say, as parts of its bodies:
/// taken from photographs of the monument of piazza Cavour.
mod measures {
    /// The plinth: how high its upright step is (a part of its height).
    pub(super) const STEP: f32 = 0.4;
    /// The cornice: how high the band at its foot and the slab at its top
    /// are (parts of its height); what lies between flares out.
    pub(super) const CORNICE: (f32, f32) = (0.1, 0.38);
    /// The panel sunk in a face of the shaft: the narrowest face that has
    /// one (metres), its frame (a part of the width of the face), its depth.
    pub(super) const PANEL: (f32, f32, f32) = (0.6, 0.1, 0.04);
    /// The plate the figure stands on: its width as a part of the height
    /// of the figure, and its thickness likewise.
    pub(super) const PLATE: (f32, f32) = (0.5, 0.04);
}

/// The pedestal: plinth, shaft, cornice. Its plan is that of the shaft,
/// wider or narrower from level to level.
fn pedestal(statue: &Statue, mesh: &mut MeshBuffer) {
    use measures::{CORNICE, PANEL, STEP};
    let stone = tint(statue.stone());
    let centre = statue.centre();
    // The corners of the plan where it is one metre wide.
    let spokes: Vec<Vec2> = statue.plan(1.0).iter().map(|c| *c - centre).collect();
    let (plinth, shaft, cornice) = (statue.plinth(), statue.shaft(), statue.cornice());
    let top = statue.pedestal();
    let foot = top - cornice.1;
    let wider = plinth.0 - shaft;
    let low = [
        (plinth.0, 0.0),
        (plinth.0, plinth.1 * STEP),
        (plinth.0 - wider * 0.2, plinth.1 * (STEP + 0.03)),
        (shaft + wider * 0.25, plinth.1 * 0.78),
        (shaft + wider * 0.18, plinth.1 * 0.8),
        (shaft + wider * 0.18, plinth.1),
        (shaft, plinth.1),
    ];
    sweep(mesh, centre, &spokes, &low, Shading::Flat, stone);
    let (wider, rise) = (cornice.0 - shaft, cornice.1);
    let high = [
        (shaft, foot),
        (shaft + wider * 0.14, foot),
        (shaft + wider * 0.14, foot + rise * CORNICE.0),
        (shaft + wider * 0.06, foot + rise * (CORNICE.0 + 0.02)),
        (shaft + wider * 0.35, foot + rise * 0.36),
        (shaft + wider * 0.85, foot + rise * (1.0 - CORNICE.1 - 0.03)),
        (cornice.0, foot + rise * (1.0 - CORNICE.1)),
        (cornice.0, top),
        (0.0, top),
    ];
    sweep(mesh, centre, &spokes, &high, Shading::Flat, stone);

    // The shaft, face by face: the wide ones carry a sunk panel.
    let corners: Vec<Vec2> = spokes.iter().map(|spoke| centre + *spoke * shaft).collect();
    let widest = (0..corners.len())
        .map(|index| corners[index].distance(corners[(index + 1) % corners.len()]))
        .fold(0.0, f32::max);
    for (index, left) in corners.iter().enumerate() {
        let right = corners[(index + 1) % corners.len()];
        let width = left.distance(right);
        let along = (right - *left).normalize_or(Vec2::X);
        let out = Vec3::new(along.y, 0.0, along.x);
        let face_foot = (to_world(*left, plinth.1), to_world(right, plinth.1));
        let height = foot - plinth.1;
        if width >= PANEL.0 && width > widest * 0.9 {
            let frame = (width * PANEL.1, PANEL.2);
            sunk_panel(mesh, face_foot, height, frame, out, stone);
        } else {
            let up = Vec3::Y * height;
            let quad = [face_foot.0, face_foot.1, face_foot.1 + up, face_foot.0 + up];
            crate::turned::face(mesh, &quad, out, stone);
        }
    }
}

/// Where the parts of a figure are: its feet in the middle of the top of
/// the pedestal, and the three directions it is described in.
struct Body {
    feet: Vec3,
    forward: Vec3,
    right: Vec3,
    /// How tall the figure is: every measure of it is a part of this.
    tall: f32,
}

impl Body {
    /// A point of the figure: to its right, up, and in front of it, each
    /// as a part of how tall it is.
    fn at(&self, right: f32, up: f32, forward: f32) -> Vec3 {
        self.feet + (self.right * right + Vec3::Y * up + self.forward * forward) * self.tall
    }

    /// A limb between two points; radii as parts of how tall the figure is.
    fn limb(&self, mesh: &mut MeshBuffer, from: Vec3, to: Vec3, radii: (f32, f32), metal: Tint) {
        let radii = (radii.0 * self.tall, radii.1 * self.tall);
        bar(mesh, from, to, radii, 8, metal);
    }

    /// A round lump around a point: across and up, as parts of how tall
    /// the figure is.
    fn lump(&self, mesh: &mut MeshBuffer, middle: Vec3, (across, up): (f32, f32), metal: Tint) {
        let radii = Vec3::new(across, up, across) * self.tall;
        mesh.blob(middle, radii, Surface::Metal.tile_metres(), metal, 0.6);
    }

    /// Shoulders, a neck and a head whose crown is as high as the figure
    /// is tall; `shoulders` is where the neck begins.
    fn head(&self, mesh: &mut MeshBuffer, shoulders: Vec3, wide: f32, metal: Tint) {
        let (across, up) = (0.07, 0.085);
        let middle = self.at(0.0, 1.0 - up, 0.01);
        self.lump(mesh, shoulders, (wide, 0.06), metal);
        self.limb(mesh, shoulders, middle, (0.04, 0.035), metal);
        self.lump(mesh, middle, (across, up), metal);
    }

    /// A figure on a seat: its legs under a long robe, one arm raised, the
    /// other on its knee.
    fn seated(&self, mesh: &mut MeshBuffer, metal: Tint) {
        let seat = Vec3::new(0.46, 0.34, 0.3) * self.tall;
        let tile = Surface::Metal.tile_metres();
        mesh.block(self.at(0.0, 0.0, -0.1), self.right, seat, tile, metal);
        // A back to the seat, lower than the shoulders.
        let back = Vec3::new(0.46, 0.56, 0.07) * self.tall;
        mesh.block(self.at(0.0, 0.0, -0.24), self.right, back, tile, metal);
        let (hips, knees) = (self.at(0.0, 0.37, -0.06), self.at(0.0, 0.36, 0.2));
        let (hem, shoulders) = (self.at(0.0, 0.0, 0.24), self.at(0.0, 0.75, -0.04));
        self.limb(mesh, hips, knees, (0.19, 0.18), metal);
        self.limb(mesh, knees, hem, (0.18, 0.24), metal);
        self.lump(mesh, knees, (0.19, 0.15), metal);
        self.limb(
            mesh,
            self.at(0.0, 0.3, -0.06),
            shoulders,
            (0.2, 0.16),
            metal,
        );
        self.head(mesh, shoulders, 0.2, metal);
        // The right arm, raised: shoulder, elbow, hand above the head of who looks up.
        let (shoulder, elbow) = (self.at(0.18, 0.73, -0.02), self.at(0.28, 0.67, 0.1));
        let hand = self.at(0.3, 0.93, 0.16);
        self.limb(mesh, shoulder, elbow, (0.055, 0.05), metal);
        self.limb(mesh, elbow, hand, (0.05, 0.04), metal);
        self.lump(mesh, elbow, (0.055, 0.055), metal);
        self.lump(mesh, hand, (0.04, 0.05), metal);
        // The left arm, down to the knee.
        let (shoulder, elbow) = (self.at(-0.18, 0.73, -0.02), self.at(-0.24, 0.52, 0.04));
        let hand = self.at(-0.15, 0.47, 0.22);
        self.limb(mesh, shoulder, elbow, (0.055, 0.05), metal);
        self.limb(mesh, elbow, hand, (0.05, 0.04), metal);
        self.lump(mesh, elbow, (0.055, 0.055), metal);
        self.lump(mesh, hand, (0.04, 0.04), metal);
    }

    /// A figure on its feet, in a long robe, its arms by its sides.
    fn standing(&self, mesh: &mut MeshBuffer, metal: Tint) {
        let (hem, hips) = (self.at(0.0, 0.0, 0.0), self.at(0.0, 0.5, 0.0));
        let shoulders = self.at(0.0, 0.81, 0.0);
        self.limb(mesh, hem, hips, (0.15, 0.12), metal);
        self.limb(mesh, hips, shoulders, (0.12, 0.11), metal);
        self.head(mesh, shoulders, 0.15, metal);
        for side in [-1.0, 1.0] {
            let (shoulder, hand) = (
                self.at(0.14 * side, 0.79, 0.0),
                self.at(0.17 * side, 0.44, 0.03),
            );
            self.limb(mesh, shoulder, hand, (0.045, 0.035), metal);
            self.lump(mesh, hand, (0.035, 0.04), metal);
        }
    }
}

/// A statue on its pedestal, built on level ground at height zero.
pub(crate) fn statue(statue: &Statue, chunk: &mut Chunk) {
    use measures::PLATE;
    pedestal(statue, chunk.surface(Surface::Marble));
    let metal = tint(statue.metal());
    let mesh = chunk.surface(Surface::Metal);
    let (towards, tall) = (statue.towards(), statue.figure());
    // The plate it stands on: as wide as the figure needs, no wider than the pedestal.
    let centre = statue.centre();
    let spokes: Vec<Vec2> = statue.plan(1.0).iter().map(|c| *c - centre).collect();
    let (top, wide) = (
        statue.pedestal(),
        (tall * PLATE.0).min(statue.cornice().0 * 0.9),
    );
    let plate = [
        (wide, top),
        (wide, top + tall * PLATE.1),
        (0.0, top + tall * PLATE.1),
    ];
    sweep(mesh, centre, &spokes, &plate, Shading::Flat, metal);
    let world = |direction: Vec2| Vec3::new(direction.x, 0.0, -direction.y);
    let body = Body {
        feet: to_world(centre, top + tall * PLATE.1),
        forward: world(towards),
        right: world(right_of(towards)),
        tall: tall * (1.0 - PLATE.1),
    };
    match statue.pose() {
        Pose::Seated => body.seated(mesh, metal),
        Pose::Standing => body.standing(mesh, metal),
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{Colour, ElementId};
    use rimini_domain::statue::StatueSpec;

    use super::*;
    use crate::turned::tests::{extent, wound_like_its_normals};

    /// The monument of piazza Cavour, as its measures are written in the
    /// corrections.
    fn spec() -> StatueSpec {
        StatueSpec {
            id: ElementId(2),
            name: Some("Monumento".to_owned()),
            centre: Vec2::new(-129.7, -5.9),
            towards: Vec2::new(0.81, 0.59),
            plinth: (3.15, 0.89),
            shaft: 2.3,
            cut: 0.56,
            cornice: (2.95, 0.89),
            pedestal: 4.7,
            figure: 3.05,
            pose: Pose::Seated,
            stone: Colour([236, 234, 226]),
            metal: Colour([70, 80, 66]),
        }
    }

    fn built(spec: StatueSpec) -> (Statue, Chunk) {
        let made = Statue::new(spec).expect("a statue");
        let mut chunk = Chunk::default();
        statue(&made, &mut chunk);
        (made, chunk)
    }

    #[test]
    fn the_pedestal_is_of_stone_as_high_and_as_wide_as_its_measures() {
        let (made, mut chunk) = built(spec());
        let stone = chunk.surface(Surface::Marble).clone();
        let (low, high, reach) = extent(&stone, made.centre());
        assert!(
            low.abs() < 1e-5 && (high - 4.7).abs() < 1e-4,
            "{low}..{high}"
        );
        // The plinth is the widest part: its corners are the farthest out.
        let corner = made.outline().points()[0].distance(made.centre());
        assert!((reach - corner).abs() < 1e-3, "{reach} vs {corner}");
        assert!(wound_like_its_normals(&stone));
        // Between plinth and cornice there is only the shaft, with its four panels sunk in.
        let girth = stone
            .positions
            .iter()
            .filter(|position| position[1] > 0.95 && position[1] < 3.75)
            .map(|p| Vec2::new(p[0], -p[2]).distance(made.centre()))
            .fold(0.0, f32::max);
        let shaft = made.plan(2.3)[0].distance(made.centre());
        assert!(girth <= shaft + 1e-3, "{girth} vs {shaft}");
        // Eight faces, four of them with a panel of nine faces.
        let eight_sided = stone.triangle_count();
        let mut plain = spec();
        plain.cut = 0.0;
        let (_, mut square) = built(plain);
        let four_sided = square.surface(Surface::Marble).triangle_count();
        assert!(eight_sided > four_sided && four_sided > 4 * 18);
    }

    #[test]
    fn the_figure_is_of_metal_as_tall_as_its_measure_and_raises_its_right_hand() {
        for pose in [Pose::Seated, Pose::Standing] {
            let mut posed = spec();
            posed.pose = pose;
            let (made, mut chunk) = built(posed);
            let metal = chunk.surface(Surface::Metal).clone();
            let (low, high, reach) = extent(&metal, made.centre());
            assert!((low - 4.7).abs() < 1e-4, "{pose:?}: {low}");
            assert!((high - 7.75).abs() < 0.02, "{pose:?}: {high}");
            // It does not lean out of its pedestal by more than an arm.
            assert!(reach < 3.15 * 0.75, "{pose:?}: {reach}");
            assert!(wound_like_its_normals(&metal), "{pose:?}");
            assert!((200..2_500).contains(&metal.triangle_count()), "{pose:?}");
            // The highest thing on its right-hand side: a raised hand, or a shoulder.
            let right = right_of(made.towards());
            let highest_right = metal
                .positions
                .iter()
                .filter(|p| (Vec2::new(p[0], -p[2]) - made.centre()).dot(right) > 0.2 * 3.05)
                .map(|p| p[1])
                .fold(0.0, f32::max);
            match pose {
                Pose::Seated => assert!(highest_right > 4.7 + 0.9 * 3.05, "{highest_right}"),
                Pose::Standing => assert!(highest_right < 4.7 + 0.85 * 3.05, "{highest_right}"),
            }
        }
        // The same figure every time.
        assert_eq!(built(spec()).1, built(spec()).1);
    }
}
