//! A crown: sprays of leaves laid on the boughs of its habit.
//!
//! Each spray is a flat card with the picture of a branch end on it, holes
//! and all (`rimini_materials::Spray`). Two in five stand out from their
//! bough, foot inwards: against the sky they are the ragged edge of the
//! crown. The others lie across it and fill it. The light does not know they
//! are cards: every corner faces the way the mass of leaves faces there,
//! and the deeper in the crown, the darker it is.

use core::f32::consts::TAU;

use glam::{Vec2, Vec3};
use rimini_domain::rng::DetRng;
use rimini_materials::{Frame, SPRAY_MEAN, Spray};

use super::habit::{self, Bough, Skeleton};
use crate::grove::{Crown, Kind};
use crate::mesh::{MeshBuffer, Tint, shade};

/// The part of a picture its leaves reach to, from its middle: what is
/// beyond is nothing, and does not count as crown.
const FULL: f32 = 0.96;

/// A spray in its place: the middle of the card, half its width and half its
/// height as vectors (the foot of the spray is at `middle - up`).
#[derive(Debug, Clone, Copy)]
pub(super) struct Card {
    pub middle: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub frame: Frame,
    /// The middle of the bough it grows on, and the sizes of the bough.
    pub hub: (Vec3, Vec3),
    pub tone: f32,
}

impl Card {
    /// The corner at a side (−1 left, 1 right) and an end (−1 foot, 1 tip).
    fn corner(&self, side: f32, end: f32) -> Vec3 {
        self.middle + self.right * side + self.up * end
    }

    /// Points on the outline of the leaves: a round one, inside the card.
    fn outline(&self) -> impl Iterator<Item = Vec3> + use<> {
        let card = *self;
        (0..12).map(move |step| {
            let (sin, cos) = (step as f32 / 12.0 * TAU).sin_cos();
            card.corner(cos * FULL, sin * FULL)
        })
    }
}

/// A strip of a palm frond: from point to point along its rib, how far its
/// edges are from the rib at each (to one side, to the other), and how light.
pub(super) struct Strip {
    pub rib: Vec<Vec3>,
    pub sides: Vec<(Vec3, Vec3)>,
    pub tone: f32,
}

/// How finely a crown is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seen {
    Near,
    Far,
}

/// The tint that brings the leaves (or the bark) of the sheet to a colour
/// picked on screen.
fn tint_for(colour: [u8; 3], tone: f32) -> Tint {
    let [red, green, blue, _] = crate::mesh::tint(rimini_domain::city::Colour(colour));
    [
        red / SPRAY_MEAN * tone,
        green / SPRAY_MEAN * tone,
        blue / SPRAY_MEAN * tone,
        1.0,
    ]
}

/// Makes the model of a kind of crown.
pub(crate) fn model(kind: Kind) -> Crown {
    Crown {
        kind,
        near: made(kind, Seen::Near),
        far: made(kind, Seen::Far),
    }
}

fn made(kind: Kind, seen: Seen) -> MeshBuffer {
    let mut rng = DetRng::new(kind.seed());
    let (reach, deep) = kind.size();
    let skeleton = habit::skeleton(kind.form(), reach, deep, &mut rng);
    // Each crown its own shade of its green; evergreens among trees that
    // lose their leaves are the dark ones.
    let dusk = if kind.dusky() { 0.62 } else { 1.0 };
    let (tone, warm) = (rng.range(0.88, 1.1) * dusk, rng.range(-0.06, 0.06));
    let [red, green, blue, opaque] = tint_for(skeleton.green, tone);
    let leaf = [red * (1.0 + warm), green, blue * (1.0 - warm), opaque];
    let cards = cards(&skeleton, seen, &mut rng.fork());
    let strips = habit::fronds(kind.form(), (reach, deep), seen, &mut rng.fork());
    let (wide, tall) = fit(&cards, &strips, reach, deep);

    let mut mesh = MeshBuffer::default();
    let size = Vec3::new(wide, tall, wide);
    let light = Light::of(&skeleton, reach, deep);
    for card in &cards {
        lay(&mut mesh, card, size, &light, leaf);
    }
    if let Some((colour, share)) = skeleton.blossom {
        // Bunches of flowers at the tips of the sprays that lie outside.
        let petals = tint_for(colour, 1.0);
        let mut rng = rng.fork();
        for card in &cards {
            if rng.unit() < share && light.at(card.middle) > 0.55 {
                for _ in 0..BUNCH.2 {
                    lay(&mut mesh, &bunch(card, &mut rng), size, &light, petals);
                }
            }
        }
    }
    for strip in &strips {
        lay_strip(&mut mesh, strip, size, leaf);
    }
    let bark = tint_for(skeleton.bark, 1.0);
    for limb in &skeleton.limbs {
        // From afar only the heavy limbs are seen, and not how round they are.
        if seen == Seen::Far && limb.minor {
            continue;
        }
        let sides = if seen == Seen::Far { 3 } else { limb.sides };
        tube(&mut mesh, &limb.path, size, sides, (bark, deep));
    }
    mesh
}

/// How much the leaves have to be stretched, sideways and in height, for the
/// crown to be exactly as wide and as deep as it is said to be.
fn fit(cards: &[Card], strips: &[Strip], reach: f32, deep: f32) -> (f32, f32) {
    let (mut widest, mut highest) = (0.0_f32, 0.0_f32);
    let ribs = strips.iter().flat_map(|strip| strip.rib.iter().copied());
    for point in cards.iter().flat_map(Card::outline).chain(ribs) {
        widest = widest.max(Vec2::new(point.x, point.z).length());
        highest = highest.max(point.y);
    }
    let ratio = |wanted: f32, found: f32| if found > 1e-3 { wanted / found } else { 1.0 };
    (ratio(reach, widest), ratio(deep, highest))
}

/// How dark it is where in a crown.
struct Light {
    middle: Vec3,
    radii: Vec3,
    deep: f32,
}

impl Light {
    fn of(skeleton: &Skeleton, reach: f32, deep: f32) -> Self {
        let low = skeleton.waist * deep;
        Self {
            middle: Vec3::Y * low,
            radii: Vec3::new(reach, (deep - low).max(low), reach),
            deep,
        }
    }

    /// The light that reaches a point, from the dark inside (a third) to the
    /// leaves in the sun (1).
    fn at(&self, point: Vec3) -> f32 {
        let out = ((point - self.middle) / self.radii).length();
        let up = (point.y / self.deep).clamp(0.0, 1.0);
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let open = ease(((out - 0.25) / 0.7).clamp(0.0, 1.0));
        (0.44 + 0.56 * open) * (0.72 + 0.28 * up)
    }

    /// Which way the mass of leaves faces at a point of a bough.
    fn facing(&self, point: Vec3, (hub, radii): (Vec3, Vec3)) -> Vec3 {
        let own = ((point - hub) / (radii * radii)).normalize_or(Vec3::Y);
        let whole = ((point - self.middle) / (self.radii * self.radii)).normalize_or(Vec3::Y);
        (own * 0.6 + whole * 0.6 + Vec3::Y * 0.2).normalize_or(Vec3::Y)
    }
}

/// How much of the surface of the boughs the cards cover, all together.
const LEAFY: f32 = 2.2;
/// The most cards a crown has, near and far.
const MOST: (f32, f32) = (560.0, 150.0);
/// How much larger the cards of a crown seen from afar are.
const COARSE: f32 = 1.75;

/// Lays the sprays on the boughs of a crown.
fn cards(skeleton: &Skeleton, seen: Seen, rng: &mut DetRng) -> Vec<Card> {
    let area = |bough: &Bough| {
        let Vec3 { x, y, z } = bough.radii;
        TAU * 2.0 * (x * y + y * z + z * x) / 3.0 * bough.leafy
    };
    let whole: f32 = skeleton.boughs.iter().map(area).sum();
    let coarse = if seen == Seen::Far { COARSE } else { 1.0 };
    let half = skeleton.spray_metres * 0.5 * coarse;
    let wanted = whole * LEAFY / (4.0 * half * half);
    let most = if seen == Seen::Far { MOST.1 } else { MOST.0 };
    // Too many: fewer, and larger in proportion, so that the crown is as full.
    let share = (most / wanted.max(1.0)).min(1.0);
    let half = half * share.powf(-0.5);
    let frames = skeleton.spray.frames();
    let mut cards = Vec::new();
    for bough in &skeleton.boughs {
        let count = (area(bough) / whole.max(1e-3) * wanted * share)
            .round()
            .max(2.0) as u32;
        let own = rng.range(0.92, 1.08);
        let start = rng.range(0.0, TAU);
        for number in 0..count {
            // Evenly around the bough, each a little off its place.
            let up = 1.0 - (number as f32 + rng.unit()) / count as f32 * (1.0 + bough.under);
            let (sin, cos) = (start + number as f32 * 2.399_963).sin_cos();
            let flat = (1.0 - up * up).max(0.0).sqrt();
            let out = Vec3::new(cos * flat, up, sin * flat);
            let size = half * rng.range(0.78, 1.18);
            let frame = frames[rng.below(frames.len() as u32) as usize];
            let mut card = spray(bough, out, size, number % 5 < 2, rng);
            card.frame = frame;
            card.tone = own * rng.range(0.9, 1.1);
            cards.push(card);
        }
    }
    cards
}

/// One spray at the side `out` of a bough: standing out from it, or lying
/// across it.
fn spray(bough: &Bough, out: Vec3, half: f32, stands: bool, rng: &mut DetRng) -> Card {
    let any = |rng: &mut DetRng| {
        Vec3::new(
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
        )
    };
    let far = if stands {
        rng.range(0.5, 1.0)
    } else {
        rng.range(0.62, 1.0)
    };
    let middle = bough.centre + out * bough.radii * far;
    // The tip goes outwards and the way the branches of this habit go.
    let tip = if stands {
        (out + bough.rise * 0.45 + any(rng) * 0.35).normalize_or(Vec3::Y)
    } else {
        let face = (out + any(rng) * 0.55).normalize_or(Vec3::Y);
        let along = out * 0.35 + bough.rise + any(rng) * 0.7;
        (along - face * along.dot(face)).normalize_or(Vec3::Y)
    };
    let face = if stands {
        any(rng)
    } else {
        out + any(rng) * 0.4
    };
    let right = tip.cross(face).normalize_or(Vec3::X);
    // Half of them mirrored: two pictures look like four.
    let hand = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
    Card {
        middle,
        right: right * half * hand,
        up: tip * half,
        frame: Spray::Broadleaf.frames()[0],
        hub: (bough.centre, bough.radii),
        tone: 1.0,
    }
}

/// How large a bunch of flowers is beside the spray it is on, how far out
/// along it, and how many there are on one.
const BUNCH: (f32, f32, u8) = (0.087, 0.9, 1);

/// A bunch of flowers at the tip of a spray: a little card, turned any way,
/// all of it petals (of the plain picture of the bark, that takes a tint).
fn bunch(card: &Card, rng: &mut DetRng) -> Card {
    let out = (card.middle - card.hub.0).normalize_or(Vec3::Y);
    let half = card.up.length() * BUNCH.0 * rng.range(0.6, 1.2);
    let aside = card.right * rng.range(-0.8, 0.8);
    let turned = card.up * rng.range(-1.0, 1.0) + card.right * rng.range(-1.0, 1.0);
    let right = turned.cross(out).normalize_or(Vec3::X);
    let up = out.cross(right).normalize_or(Vec3::Y);
    Card {
        middle: card.middle + card.up * BUNCH.1 * rng.unit() + aside + out * half,
        right: right * half,
        up: up * half,
        frame: Spray::Limb.frames()[0],
        tone: rng.range(0.8, 1.2),
        ..*card
    }
}

/// A side of a card (−1 or 1) as a part of its picture: a little inside, or
/// the edge of the card would show a line of the picture next to it.
fn inset(side: f32) -> f32 {
    0.5 + 0.488 * side
}

/// Adds a card to the mesh: two triangles.
fn lay(mesh: &mut MeshBuffer, card: &Card, size: Vec3, light: &Light, leaf: Tint) {
    let along = (card.right * size).normalize_or(Vec3::X);
    let made = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(side, end)| {
        let point = card.corner(side, end);
        // The dark of the crown is where the leaves are, not at the empty corner.
        let seen = card.corner(side * 0.7, end * 0.7);
        mesh.vertex_along(
            point * size,
            (light.facing(seen, card.hub), along),
            Vec2::from(card.frame.at(inset(side), inset(-end))),
            shade(leaf, light.at(seen) * card.tone),
        )
    });
    mesh.face(made[0], made[1], made[2]);
    mesh.face(made[0], made[2], made[3]);
}

/// Adds a frond: two rows of faces, folded along the rib.
fn lay_strip(mesh: &mut MeshBuffer, strip: &Strip, size: Vec3, leaf: Tint) {
    let frame = Spray::Palm.frames()[0];
    let last = strip.rib.len().saturating_sub(1).max(1) as f32;
    let mut before: Option<[u32; 3]> = None;
    for (step, (rib, sides)) in strip.rib.iter().zip(&strip.sides).enumerate() {
        let part = step as f32 / last;
        // Dark at the heart of the palm, light where the frond arches out.
        let tint = shade(leaf, strip.tone * (0.5 + 0.5 * (part * 1.6).min(1.0)));
        let along = (*rib * size).normalize_or(Vec3::X);
        let made = [(sides.0, -1.0), (Vec3::ZERO, 0.0), (sides.1, 1.0)].map(|(side, edge)| {
            // A roof along the rib, and all of it looks up.
            let normal = (Vec3::Y * 0.8 + side.normalize_or_zero() * 0.45 + along * 0.2) / size;
            mesh.vertex_along(
                (*rib + side) * size,
                (normal, along),
                Vec2::from(frame.at(inset(part * 2.0 - 1.0), inset(edge))),
                tint,
            )
        });
        if let Some(old) = before {
            for row in 0..2 {
                mesh.face(old[row], made[row], made[row + 1]);
                mesh.face(old[row], made[row + 1], old[row + 1]);
            }
        }
        before = Some(made);
    }
}

/// Adds a limb: a tube through points, each with its radius.
fn tube(
    mesh: &mut MeshBuffer,
    path: &[(Vec3, f32)],
    size: Vec3,
    sides: u32,
    (bark, deep): (Tint, f32),
) {
    let frame = Spray::Limb.frames()[0];
    let sides = sides.max(3);
    let mut before: Option<Vec<u32>> = None;
    let mut far = 0.0;
    // The same side of the limb all along it, or the faces would twist.
    let guide = match path {
        [first, second, ..] => (second.0 - first.0)
            .normalize_or(Vec3::Y)
            .any_orthonormal_vector(),
        _ => return,
    };
    for (step, &(point, radius)) in path.iter().enumerate() {
        let from = path.get(step.saturating_sub(1)).map_or(point, |p| p.0);
        let to = path.get(step + 1).map_or(point, |p| p.0);
        far += point.distance(from);
        let axis = (to - from).normalize_or(Vec3::Y);
        let aside = (guide - axis * guide.dot(axis)).normalize_or(axis.any_orthonormal_vector());
        let other = axis.cross(aside);
        // Under the leaves it is dark, and more so further in.
        let light = 0.72 - 0.25 * (point.y / deep).clamp(0.0, 1.0);
        let ring: Vec<u32> = (0..=sides)
            .map(|side| {
                let turn = side as f32 / sides as f32;
                let (sin, cos) = (turn * TAU).sin_cos();
                let out = aside * cos + other * sin;
                // The picture is as long as a limb of four metres: kept clear
                // of its edges, where the other sprays begin.
                let uv = frame.at(0.02 + (far * 0.24).min(0.96), 0.06 + 0.88 * turn);
                mesh.vertex_along(
                    point * size + out * radius * size.x,
                    (out, axis),
                    Vec2::from(uv),
                    shade(bark, light),
                )
            })
            .collect();
        if let Some(old) = &before {
            for (low, high) in old.windows(2).zip(ring.windows(2)) {
                mesh.face(low[0], low[1], high[1]);
                mesh.face(low[0], high[1], high[0]);
            }
        }
        before = Some(ring);
    }
}
