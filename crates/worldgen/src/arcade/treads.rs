//! What one climbs to a portico and walks on there, drawn from the treads
//! of the front ([`rimini_domain::front::Tread`]): each a slab of stone,
//! solid down to the ground where the ground is.

use glam::{Vec2, Vec3};
use rimini_domain::front::{Tread, TreadKind};
use rimini_materials::Surface;

use super::{Parts, Site};
use crate::mesh::{MeshBuffer, Tint, shade};
use crate::monuments::Frame;

/// The slab of stone along the edge of a terrace: how wide it is before
/// the cobbles start.
const EDGE: f32 = 0.45;
/// How far the cobbles of a terrace stand over the bed they are laid in.
const LAID: f32 = 0.012;
/// Cobbles nobody drives on: grey and pale.
const COBBLES: Tint = [0.86, 0.85, 0.82, 1.0];

/// The stone on top of a step: how thick it is and how far it comes out over
/// what is under it, in the shade of which one tells a step from the next.
const NOSE: (f32, f32) = (0.045, 0.03);
/// How wide the picture of the stones of a step is laid: they are from 1.2
/// to 1.8 m long, longer than those of a kerb.
pub(super) const STONES: f32 = 6.0;
/// The slabs of the floor of a portico: grey stone, smooth from the feet.
const FLOOR: Tint = [0.5, 0.485, 0.455, 1.0];

/// The slabs one walks on under a portico.
pub(super) fn slabs(site: &Site) -> Tint {
    // As pale as its front is, greyer: never the warm stone of the wall.
    let [red, green, blue, _] = site.stone;
    let pale = ((red + green + blue) / 3.0).clamp(0.7, 1.0);
    shade(FLOOR, pale)
}

/// The stone of steps: the dressed stone of the front, greyer and darker
/// from the feet and the rain (the stones it is drawn with are pale).
pub(super) fn worn(stone: Tint) -> Tint {
    let [red, green, blue, alpha] = stone;
    [red * 0.5, green * 0.49, blue * 0.46, alpha]
}

/// Builds the steps, the terrace and the floor of a portico.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    // The front counts from the foot of its walls.
    let ground = |point: Vec2| (site.land)(point) - site.ground;
    let treads = site.front.treads(&ground);
    for tread in &treads {
        let (x, z) = extent(site, tread);
        let top = site.ground + tread.top;
        let square = squarely(site, tread);
        let colour = match tread.kind {
            TreadKind::Step | TreadKind::Terrace => worn(site.stone),
            // The floor is a shade darker than the steps that climb to it.
            TreadKind::Floor => shade(worn(site.stone), 0.95),
        };
        let foot = site.under(&site.frame, x, z).min(top - 0.05);
        if !square {
            sector(site, tread, (foot, top), colour, parts);
            continue;
        }
        let over = above(site, &treads, tread, (x, z));
        step(site, [x, (foot, top), z], over, colour, parts);
        // The sill of an arch is of the same stone from side to side.
        if tread.kind == TreadKind::Floor && z.1 - z.0 > 5.0 * EDGE {
            let at = |x: f32, z: f32| site.frame.at(x, top + LAID, z);
            let laid = [at(x.0, z.0), at(x.1, z.0), at(x.1, z.1), at(x.0, z.1)];
            let inside = rimmed(laid, site.frame.x, site.frame.z);
            let tile = Surface::SawnSlabs.tile_metres();
            Frame::panel_by(
                tile,
                &mut parts.floor,
                inside,
                Vec3::Y,
                site.frame.x,
                slabs(site),
            );
        }
        if tread.kind == TreadKind::Terrace && x.1 - x.0 > 3.0 * EDGE && z.1 - z.0 > 2.0 * EDGE {
            let at = |x: f32, z: f32| site.frame.at(x, top + LAID, z);
            let bed = [
                at(x.0 + EDGE, z.0 + EDGE),
                at(x.1 - EDGE, z.0 + EDGE),
                at(x.1 - EDGE, z.1),
                at(x.0 + EDGE, z.1),
            ];
            Frame::panel(&mut parts.setts, bed, Vec3::Y, site.frame.x, COBBLES);
        }
    }
}

/// What lies on a tread: the next step, if one rises from it.
fn above(
    site: &Site,
    treads: &[Tread],
    tread: &Tread,
    (x, z): ((f32, f32), (f32, f32)),
) -> Option<((f32, f32), (f32, f32))> {
    /// How much higher the next step is, at least and at most.
    const RISE: (f32, f32) = (0.03, 0.4);
    let common = |a: (f32, f32), b: (f32, f32)| a.1.min(b.1) - a.0.max(b.0);
    treads
        .iter()
        .filter(|next| (RISE.0..RISE.1).contains(&(next.top - tread.top)))
        .filter(|next| squarely(site, next))
        .map(|next| extent(site, next))
        .filter(|(there, deep)| common(x, *there) > 0.1 && common(z, *deep) > 0.05)
        .max_by(|a, b| {
            let on_it =
                |(there, deep): &((f32, f32), (f32, f32))| common(x, *there) * common(z, *deep);
            on_it(a).total_cmp(&on_it(b))
        })
}

/// A step, down to where the ground is: a slab of stone that comes out all
/// round over what carries it. Where nothing lights it but the sky one tells
/// a step from the next by its shades: the riser is darker than the tread,
/// and the tread darkens where the next one rises from it.
fn step(
    site: &Site,
    [x, y, z]: [(f32, f32); 3],
    over: Option<((f32, f32), (f32, f32))>,
    colour: Tint,
    parts: &mut Parts,
) {
    /// The face of the slab, and the riser under it, against the tread.
    const SHADES: (f32, f32) = (0.7, 0.42);
    let (thick, out) = NOSE;
    let (under, frame) = (y.1 - thick, &site.frame);
    // The stones lie end to end along the step, whichever way it runs.
    let along = if x.1 - x.0 >= z.1 - z.0 {
        frame.x
    } else {
        frame.z
    };
    let mesh = &mut parts.steps;
    for (x, z, heights, tint) in [
        (x, z, (under, y.1), SHADES.0),
        (
            (x.0 + out, x.1 - out),
            (z.0 + out, z.1 - out),
            (y.0, under),
            SHADES.1,
        ),
    ] {
        let corners = [(x.0, z.0), (x.1, z.0), (x.1, z.1), (x.0, z.1)];
        for index in 0..4 {
            let (from, to) = (corners[index], corners[(index + 1) % 4]);
            let at = |(x, z): (f32, f32), height: f32| frame.at(x, height, z);
            let face = [
                at(from, heights.0),
                at(to, heights.0),
                at(to, heights.1),
                at(from, heights.1),
            ];
            let way = (face[1] - face[0]).normalize_or(along);
            let middle = frame.at(f32::midpoint(x.0, x.1), 0.0, f32::midpoint(z.0, z.1));
            let outwards = (face[0] + face[1]) * 0.5 - middle;
            let outwards = Vec3::new(outwards.x, 0.0, outwards.z);
            let outwards = outwards - way * outwards.dot(way);
            Frame::panel_by(STONES, mesh, face, outwards, way, shade(colour, tint));
        }
    }
    // The underside of what comes out.
    let lip = [(x.0, z.0), (x.1, z.0), (x.1, z.1), (x.0, z.1)];
    let lip = lip.map(|(x, z)| frame.at(x, under, z));
    Frame::panel_by(STONES, mesh, lip, -Vec3::Y, along, shade(colour, 0.3));
    let mut top = Top {
        frame,
        height: y.1,
        along,
        colour,
        mesh,
    };
    let Some((there, deep)) = over else {
        return top.lay([x.0, x.1], [z.0, z.1], None);
    };
    // What the next step leaves of it, side by side.
    let inner = (there.0.max(x.0), there.1.min(x.1));
    top.lay([x.0, inner.0], [z.0, z.1], Some(true));
    top.lay([x.1, inner.1], [z.0, z.1], Some(true));
    top.lay([inner.0, inner.1], [z.0, deep.0.max(z.0)], Some(false));
    top.lay([inner.0, inner.1], [z.1, deep.1.min(z.1)], Some(false));
    // And its bed under the next one.
    let bed = [deep.0.max(z.0), deep.1.min(z.1)];
    top.lay([inner.0, inner.1], bed, None);
}

/// The top of a step as it is laid.
struct Top<'a> {
    frame: &'a Frame,
    height: f32,
    along: Vec3,
    colour: Tint,
    mesh: &'a mut MeshBuffer,
}

impl Top<'_> {
    /// A piece of it between two lines each way. `rises` says that the next
    /// step stands at the second of the two lines along the front (`true`)
    /// or into the building (`false`): towards it the stone darkens.
    fn lay(&mut self, x: [f32; 2], z: [f32; 2], rises: Option<bool>) {
        /// How far from the next step its shade reaches, and how dark it is.
        const CORNER: (f32, f32) = (0.17, 0.5);
        if (x[1] - x[0]).abs() < 1e-3 || (z[1] - z[0]).abs() < 1e-3 {
            return;
        }
        let Some(front) = rises else {
            return self.piece(x, z, [1.0; 4]);
        };
        let line = if front { x } else { z };
        let reach = CORNER.0.min((line[1] - line[0]).abs());
        let turn = line[1] - reach * (line[1] - line[0]).signum();
        if front {
            self.piece([x[0], turn], z, [1.0; 4]);
            self.piece([turn, x[1]], z, [1.0, CORNER.1, CORNER.1, 1.0]);
        } else {
            self.piece(x, [z[0], turn], [1.0; 4]);
            self.piece(x, [turn, z[1]], [1.0, 1.0, CORNER.1, CORNER.1]);
        }
    }

    /// Four corners, each with its light: near left, near right, far right,
    /// far left.
    fn piece(&mut self, x: [f32; 2], z: [f32; 2], light: [f32; 4]) {
        if (x[1] - x[0]).abs() < 1e-3 || (z[1] - z[0]).abs() < 1e-3 {
            return;
        }
        let across = Vec3::Y.cross(self.along);
        let corners = [(x[0], z[0]), (x[1], z[0]), (x[1], z[1]), (x[0], z[1])];
        let mut numbers = [0; 4];
        for (number, ((x, z), light)) in numbers.iter_mut().zip(corners.into_iter().zip(light)) {
            let at = self.frame.at(x, self.height, z);
            let uv = Vec2::new(at.dot(self.along), at.dot(across)) / STONES;
            let tint = shade(self.colour, light);
            *number = self.mesh.vertex_along(at, (Vec3::Y, self.along), uv, tint);
        }
        let [a, b, c, d] = numbers;
        // Seen from above, whichever way the two lines were given.
        if ((x[1] - x[0]) * (z[1] - z[0])) > 0.0 {
            self.mesh.face(a, b, c);
            self.mesh.face(a, c, d);
        } else {
            self.mesh.face(a, c, b);
            self.mesh.face(a, d, c);
        }
    }
}

/// The slabs of a floor leave a rim of the stone they lie on along its edges.
fn rimmed(corners: [Vec3; 4], along: Vec3, across: Vec3) -> [Vec3; 4] {
    let middle = (corners[0] + corners[2]) * 0.5;
    corners.map(|corner| {
        let out = corner - middle;
        let kept = |way: Vec3| {
            let far = out.dot(way);
            way * (far - far.signum() * EDGE.min(far.abs() * 0.5))
        };
        middle + kept(along) + kept(across)
    })
}

/// Whether a tread is a rectangle that runs along the front.
fn squarely(site: &Site, tread: &Tread) -> bool {
    let [a, b, c, _] = tread.plan;
    let along = site.front.along();
    (b - a).perp_dot(along).abs() < 1e-3 && (c - b).dot(along).abs() < 1e-3
}

/// A piece of a round end: from the middle of the circle, its first corner,
/// to two sides of the edge. Between it and the next nothing shows.
fn sector(site: &Site, tread: &Tread, (foot, top): (f32, f32), colour: Tint, parts: &mut Parts) {
    let world = |point: Vec2, y: f32| Vec3::new(point.x, y, -point.y);
    let level = |points: [Vec2; 4], y: f32| points.map(|point| world(point, y));
    let [middle, a, b, c] = tread.plan;
    let along = site.frame.x;
    let paving = &mut parts.steps;
    Frame::panel_by(
        STONES,
        paving,
        level(tread.plan, top),
        Vec3::Y,
        along,
        colour,
    );
    for (from, to) in [(a, b), (b, c)] {
        let side = [
            world(from, foot),
            world(to, foot),
            world(to, top),
            world(from, top),
        ];
        let out = world(from.midpoint(to) - middle, 0.0);
        let edge = world(to - from, 0.0).normalize_or(along);
        Frame::panel_by(STONES, paving, side, out, edge, colour);
    }
    let radius = a.distance(middle);
    if tread.kind == TreadKind::Terrace && radius > 2.0 * EDGE {
        let inside = (radius - EDGE) / radius;
        let bed = tread.plan.map(|point| middle + (point - middle) * inside);
        Frame::panel(
            &mut parts.setts,
            level(bed, top + LAID),
            Vec3::Y,
            along,
            COBBLES,
        );
    }
}

/// From where to where a tread goes along the front and into the building.
fn extent(site: &Site, tread: &Tread) -> ((f32, f32), (f32, f32)) {
    let front = site.front;
    let span = |along: Vec2| {
        tread
            .plan
            .iter()
            .map(|corner| (*corner - front.from()).dot(along))
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), at| {
                (low.min(at), high.max(at))
            })
    };
    (span(front.along()), span(-front.towards()))
}
