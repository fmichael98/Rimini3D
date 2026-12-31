//! What windows and shops are closed with when it is neither open nor shut:
//! a blind half way down, one pushed out at the foot for the air, shutters
//! ajar, the roller shutter of a shop.

use glam::{Vec2, Vec3};
use rimini_domain::math::sin_cos;
use rimini_domain::matter::Matter;
use rimini_domain::seen::{Grate, OpeningSpec};

use super::WallPlane;
use crate::mesh::{Chunk, Surface, Tint, shade, tint};

/// How high the slats of a blind and of the shutter of a shop are, and how
/// much darker each is under the lip of the one above it.
const SLATS: (f32, f32, f32) = (0.052, 0.085, 0.62);
/// A blind pushed out: which share of the window it covers, and how far out
/// of the wall its foot is, in shares of the height it covers.
const PUSHED: (f32, f32) = (0.6, 0.62);
/// Shutters ajar: how far each leaf is turned out of the wall, in radians.
const TURNED: f32 = 0.42;
/// A shutter one sees through: how long its links are, how thick, and which
/// share of its height at the foot is of whole slats.
const LINKS: (f32, f32, f32) = (0.24, 0.012, 0.22);
/// Galvanised steel, never painted.
const STEEL: Tint = [0.24, 0.24, 0.24, 1.0];
const DARK: Tint = [0.022, 0.023, 0.026, 1.0];

/// Whoever closes the openings of a wall.
pub(super) struct Shop<'a> {
    plane: &'a WallPlane,
    chunk: &'a mut Chunk,
}

impl<'a> Shop<'a> {
    pub(super) fn new(plane: &'a WallPlane, chunk: &'a mut Chunk) -> Self {
        Self { plane, chunk }
    }

    /// Slats one over the other between two lines, from the top down: `at`
    /// says where a point along the opening is, so far down (from 0 to 1).
    fn slats(
        &mut self,
        (surface, matter): (Surface, Matter),
        count: usize,
        x: (f32, f32),
        at: &dyn Fn(f32, f32) -> Vec3,
        colour: Tint,
    ) {
        let under = shade(colour, SLATS.2);
        let tile = surface.tile_metres();
        let mesh = self.chunk.made_of(surface, matter);
        for slat in 0..count {
            let (top, foot) = (slat as f32 / count as f32, (slat + 1) as f32 / count as f32);
            let corners = [at(x.0, foot), at(x.1, foot), at(x.1, top), at(x.0, top)];
            // Along the slat only: its grain is that of the paint.
            let uv = |along: f32, down: f32| Vec2::new(along / tile, down * 0.05);
            let (from, to) = (slat as f32, slat as f32 + 1.0);
            let uvs = [uv(x.0, to), uv(x.1, to), uv(x.1, from), uv(x.0, from)];
            for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
                let tones = [colour, colour, under, under];
                mesh.triangle_tinted(
                    [corners[a], corners[b], corners[c]],
                    [uvs[a], uvs[b], uvs[c]],
                    [tones[a], tones[b], tones[c]],
                );
            }
        }
    }

    /// The roller shutter of a shop, down; with a grate it is of links one
    /// sees through, on a foot of slats.
    pub(super) fn roller(&mut self, x: (f32, f32), y: (f32, f32), depth: f32, seen: &OpeningSpec) {
        let plane = *self.plane;
        let colour = seen.colour.map_or(STEEL, tint);
        let metal = (Surface::Metal, Matter::Iron);
        let high = y.1 - y.0;
        let solid = if seen.grate == Grate::Bars {
            high * LINKS.2
        } else {
            high
        };
        let count = (solid / SLATS.1).round().max(1.0) as usize;
        let at = |along: f32, down: f32| plane.at(along, y.0 + solid * (1.0 - down), -depth);
        self.slats(metal, count, x, &at, colour);
        if seen.grate != Grate::Bars {
            return;
        }
        // The dark of the shop behind the links.
        let tile = Surface::Glass.tile_metres();
        let open = (y.0 + solid, y.1);
        plane.rect(
            self.chunk.surface(Surface::Glass),
            tile,
            x,
            open,
            -depth - 0.04,
            DARK,
        );
        let mesh = self.chunk.made_of(Surface::Metal, Matter::Iron);
        let (long, thick, _) = LINKS;
        let rows = ((open.1 - open.0) / SLATS.1).round().max(1.0) as usize;
        let tile = Surface::Metal.tile_metres();
        for row in 0..rows {
            let low = open.0 + (open.1 - open.0) * row as f32 / rows as f32;
            let next = open.0 + (open.1 - open.0) * (row + 1) as f32 / rows as f32;
            plane.rect(mesh, tile, x, (low, low + thick), -depth, colour);
            let mut link = x.0 + if row % 2 == 0 { long } else { long * 0.5 };
            while link < x.1 - thick {
                let across = (link, link + thick);
                plane.rect(mesh, tile, across, (low + thick, next), -depth, colour);
                link += long;
            }
        }
    }

    /// A blind stopped half way: `share` of the window is behind it.
    pub(super) fn blind(&mut self, x: (f32, f32), y: (f32, f32), share: f32, colour: Tint) {
        let plane = *self.plane;
        let high = (y.1 - y.0) * share;
        let count = (high / SLATS.0).round().max(1.0) as usize;
        let at = |along: f32, down: f32| plane.at(along, y.1 - high * down, -0.09);
        self.slats((Surface::Metal, Matter::Wood), count, x, &at, colour);
    }

    /// A blind pushed out at its foot, on two thin arms.
    pub(super) fn pushed_out(&mut self, x: (f32, f32), y: (f32, f32), colour: Tint) {
        let plane = *self.plane;
        let high = (y.1 - y.0) * PUSHED.0;
        let out = high * PUSHED.1;
        let count = (high / SLATS.0).round().max(1.0) as usize;
        let wood = (Surface::Metal, Matter::Wood);
        let at = |along: f32, down: f32| {
            plane.at(along, y.1 - high * down * 0.86, -0.06 + (out + 0.06) * down)
        };
        self.slats(wood, count, x, &at, colour);
        // From the room, and from under it, one sees its back.
        let back = |along: f32, down: f32| {
            at(x.0 + x.1 - along, down) - plane.normal * 0.008 - Vec3::Y * 0.004
        };
        self.slats(wood, count, x, &back, shade(colour, 0.8));
        let mesh = self.chunk.made_of(Surface::Metal, Matter::Iron);
        let tile = Surface::Metal.tile_metres();
        for along in [x.0 + 0.02, x.1 - 0.035] {
            let foot = y.1 - high * 0.86;
            plane.rect(
                mesh,
                tile,
                (along, along + 0.015),
                (foot, y.1),
                -0.03,
                STEEL,
            );
        }
    }

    /// Two shutters ajar, each on its hinge.
    pub(super) fn ajar(&mut self, x: (f32, f32), y: (f32, f32), colour: Tint) {
        let plane = *self.plane;
        let half = (x.1 - x.0) * 0.5;
        let (sin, cos) = sin_cos(TURNED);
        let mesh = self.chunk.surface(Surface::Shutter);
        for (hinge, way) in [(x.0, 1.0), (x.1, -1.0)] {
            let tip = hinge + way * half * cos;
            let (left, right) = if way > 0.0 {
                ((hinge, 0.02), (tip, 0.02 + half * sin))
            } else {
                ((tip, 0.02 + half * sin), (hinge, 0.02))
            };
            let corners = [
                plane.at(left.0, y.0, left.1),
                plane.at(right.0, y.0, right.1),
                plane.at(right.0, y.1, right.1),
                plane.at(left.0, y.1, left.1),
            ];
            let uvs = [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)].map(Vec2::from);
            mesh.quad(corners, uvs, colour);
            // Its other face, for whoever comes from the side.
            let [a, b, c, d] = corners.map(|corner| corner - plane.normal * 0.03);
            let [ua, ub, uc, ud] = uvs;
            mesh.quad([b, a, d, c], [ub, ua, ud, uc], shade(colour, 0.9));
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::seen::OpeningKind;

    use super::*;

    fn points(work: impl Fn(&mut Shop)) -> Vec<(Surface, Vec3)> {
        let plane = WallPlane::new(Vec2::ZERO, Vec2::X, 0.0);
        let mut chunk = Chunk::default();
        work(&mut Shop::new(&plane, &mut chunk));
        chunk
            .surfaces()
            .flat_map(|(surface, mesh)| {
                let all = mesh.positions.clone();
                all.into_iter().map(move |p| (surface, Vec3::from(p)))
            })
            .collect()
    }

    const X: (f32, f32) = (2.0, 3.0);
    const Y: (f32, f32) = (4.0, 6.0);

    #[test]
    fn a_blind_goes_down_as_far_as_somebody_saw_it() {
        let half = points(|shop| shop.blind(X, Y, 0.5, [1.0; 4]));
        let low = half.iter().map(|(_, p)| p.y).fold(9.0, f32::min);
        assert!((low - 5.0).abs() < 1e-3, "{low}");
    }

    #[test]
    fn a_blind_pushed_out_is_on_the_wall_at_the_top_and_out_at_the_foot() {
        let blind = points(|shop| shop.pushed_out(X, Y, [1.0; 4]));
        let far = |low: f32, high: f32| {
            blind
                .iter()
                .filter(|(_, p)| (low..high).contains(&p.y))
                .map(|(_, p)| p.z)
                .fold(-1.0, f32::max)
        };
        assert!(far(5.95, 6.1) < 0.05 && far(4.9, 5.1) > 0.6);
    }

    #[test]
    fn shutters_ajar_leave_a_gap_between_them_and_stand_out() {
        let leaves = points(|shop| shop.ajar(X, Y, [1.0; 4]));
        let out = leaves.iter().map(|(_, p)| p.z).fold(0.0, f32::max);
        assert!((0.15..0.3).contains(&out), "{out}");
        let gap = leaves
            .iter()
            .map(|(_, p)| (p.x - 2.5).abs())
            .fold(9.0, f32::min);
        assert!(gap > 0.02, "{gap}");
    }

    #[test]
    fn one_sees_through_a_shutter_of_links_and_not_through_one_of_slats() {
        let mut seen = OpeningSpec::plain(OpeningKind::Roller, 2.5, Y, 1.0);
        let whole = points(|shop| shop.roller(X, Y, 0.1, &seen));
        assert!(whole.iter().all(|(surface, _)| *surface == Surface::Metal));
        seen.grate = Grate::Bars;
        let links = points(|shop| shop.roller(X, Y, 0.1, &seen));
        assert!(links.iter().any(|(surface, _)| *surface == Surface::Glass));
        assert!(links.len() > whole.len());
    }
}
