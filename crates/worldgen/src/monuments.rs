//! Monuments with a shape of their own: the arch, the small temple, the
//! clock tower (the bridge is in `stone_bridge`).
//!
//! An arch is described in a frame of its own — `x` along the monument, `y`
//! up, `z` across — and is made of dressed pale stone, like the Istrian
//! stone of Rimini's Roman monuments.

use core::f32::consts::PI;

use glam::{Vec2, Vec3};
use rimini_domain::city::Arch;
use rimini_domain::clock_tower::ClockTower;
use rimini_domain::math::{TAU, sin_cos, to_world};
use rimini_domain::shape::Polygon;
use rimini_domain::temple::Temple;

use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};

const STONE: Tint = [0.9, 0.88, 0.84, 1.0];
/// Istrian stone two thousand years in the weather: the Roman arch.
const ISTRIAN: Tint = [0.9, 0.87, 0.8, 1.0];
/// Straight pieces a round arch is made of.
const SEGMENTS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    pub(crate) origin: Vec3,
    pub(crate) x: Vec3,
    pub(crate) z: Vec3,
}

impl Frame {
    pub(crate) fn new(origin: Vec2, along: Vec2) -> Self {
        let x = Vec3::new(along.x, 0.0, -along.y);
        Self {
            origin: to_world(origin, 0.0),
            x,
            z: Vec3::Y.cross(x),
        }
    }

    pub(crate) fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.origin + self.x * x + Vec3::Y * y + self.z * z
    }

    /// A flat piece of an upright face at depth `z`, facing the way of
    /// `side` along z. `outline` is a convex outline in (x, y).
    pub(crate) fn upright(
        &self,
        mesh: &mut MeshBuffer,
        side: f32,
        z: f32,
        outline: &[(f32, f32)],
        tint: Tint,
    ) {
        let tile = Surface::Stone.tile_metres();
        let corner = |&(x, y): &(f32, f32)| self.at(x, y, z);
        let toward = self.z * side;
        for third in 2..outline.len() {
            let corners = [
                corner(&outline[0]),
                corner(&outline[third - 1]),
                corner(&outline[third]),
            ];
            facing(mesh, corners, toward, self.x * -side, tile, tint);
        }
    }

    /// A four-sided face seen from the side `toward` points to.
    pub(crate) fn panel(
        mesh: &mut MeshBuffer,
        corners: [Vec3; 4],
        toward: Vec3,
        along: Vec3,
        tint: Tint,
    ) {
        Self::panel_by(
            Surface::Stone.tile_metres(),
            mesh,
            corners,
            toward,
            along,
            tint,
        );
    }

    /// The same with a picture that is `tile` metres wide.
    pub(crate) fn panel_by(
        tile: f32,
        mesh: &mut MeshBuffer,
        corners: [Vec3; 4],
        toward: Vec3,
        along: Vec3,
        tint: Tint,
    ) {
        facing(
            mesh,
            [corners[0], corners[1], corners[2]],
            toward,
            along,
            tile,
            tint,
        );
        facing(
            mesh,
            [corners[0], corners[2], corners[3]],
            toward,
            along,
            tile,
            tint,
        );
    }
}

/// How upright its normal is for a face to be laid like a floor: within ten
/// degrees. A pavement goes up and down with its street, and its stones go on
/// from one piece of it to the next all the same.
const LEVEL: f32 = 0.985;

/// A triangle wound so that it is seen from the side `toward` points to,
/// with the texture running along `along` and down the face.
pub(crate) fn facing(
    mesh: &mut MeshBuffer,
    mut corners: [Vec3; 3],
    toward: Vec3,
    along: Vec3,
    tile: f32,
    tint: Tint,
) {
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
    if normal.dot(toward) < 0.0 {
        corners.swap(1, 2);
    }
    let Some(normal) = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .try_normalize()
    else {
        return;
    };
    // "Down" on the face: as vertical as the face allows. On a level one no
    // way is down: what is left of the vertical is the rounding of its
    // corners, which on a long triangle points anywhere. On a floor that
    // follows the ground it points another way on every triangle, and the
    // slabs came out in splinters: seen from above, they are laid as if it
    // were level.
    let level = normal.y.abs() > LEVEL;
    let down = (-Vec3::Y + normal * normal.y)
        .try_normalize()
        .filter(|_| !level)
        .unwrap_or((Vec3::Y * normal.y.signum()).cross(along));
    mesh.triangle_mapped(corners, along, down, tile, tint);
}

/// The points of a round (or flattened) arch from its left foot to its right.
pub(crate) fn curve(centre: f32, half_span: f32, springing: f32, rise: f32) -> Vec<(f32, f32)> {
    (0..=SEGMENTS)
        .map(|step| {
            let (sin, cos) = (PI - step as f32 * PI / SEGMENTS as f32).sin_cos();
            (centre + half_span * cos, springing + rise * sin)
        })
        .collect()
}

/// The inside of an arch: the two jambs below the springing and the vault.
pub(crate) fn intrados(
    frame: &Frame,
    mesh: &mut MeshBuffer,
    points: &[(f32, f32)],
    bottom: f32,
    depth: f32,
    tint: Tint,
) {
    let (Some(&(left, springing)), Some(&(right, _))) = (points.first(), points.last()) else {
        return;
    };
    let middle = frame.at(f32::midpoint(left, right), springing, 0.0);
    for x in [left, right] {
        let corners = [
            frame.at(x, bottom, -depth),
            frame.at(x, bottom, depth),
            frame.at(x, springing, depth),
            frame.at(x, springing, -depth),
        ];
        Frame::panel(
            mesh,
            corners,
            middle - frame.at(x, springing, 0.0),
            frame.z,
            tint,
        );
    }
    for pair in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let corners = [
            frame.at(x0, y0, -depth),
            frame.at(x0, y0, depth),
            frame.at(x1, y1, depth),
            frame.at(x1, y1, -depth),
        ];
        Frame::panel(
            mesh,
            corners,
            middle - frame.at(f32::midpoint(x0, x1), f32::midpoint(y0, y1), 0.0) - Vec3::Y * 0.01,
            frame.z,
            tint,
        );
    }
}

/// Its columns, around which one walks.
const COLUMN: (f32, f32, f32) = rimini_domain::gate::USUAL_COLUMN;

/// Builds a free-standing arch.
pub(crate) fn arch(arch: &Arch, chunk: &mut Chunk) {
    let frame = Frame::new(arch.centre(), arch.across());
    let (half, depth, top) = (arch.width() * 0.5, arch.depth() * 0.5, arch.height());
    let radius = arch.opening_width() * 0.5;
    let springing = arch.opening_height() - radius;
    let points = curve(0.0, radius, springing, radius);
    let stone = chunk.surface(Surface::Ashlar);

    for side in [-1.0, 1.0] {
        let z = side * depth;
        frame.upright(
            stone,
            side,
            z,
            &[(-half, 0.0), (-radius, 0.0), (-radius, top), (-half, top)],
            ISTRIAN,
        );
        frame.upright(
            stone,
            side,
            z,
            &[(radius, 0.0), (half, 0.0), (half, top), (radius, top)],
            ISTRIAN,
        );
        for pair in points.windows(2) {
            frame.upright(
                stone,
                side,
                z,
                &[pair[0], pair[1], (pair[1].0, top), (pair[0].0, top)],
                ISTRIAN,
            );
        }
        // The two ends of the wall.
        let x = side * half;
        let end = [
            frame.at(x, 0.0, -depth),
            frame.at(x, 0.0, depth),
            frame.at(x, top, depth),
            frame.at(x, top, -depth),
        ];
        Frame::panel(stone, end, frame.x * side, frame.z, ISTRIAN);
    }
    let roof = [
        frame.at(-half, top, -depth),
        frame.at(half, top, -depth),
        frame.at(half, top, depth),
        frame.at(-half, top, depth),
    ];
    Frame::panel(stone, roof, Vec3::Y, frame.x, ISTRIAN);
    intrados(&frame, stone, &points, 0.0, depth, ISTRIAN);

    // The cornice above the opening, the gable on each front, the columns.
    let tile = Surface::Stone.tile_metres();
    let cornice = (arch.opening_height() + 1.0).min(top - 1.4);
    stone.slab(
        frame.at(0.0, cornice, 0.0),
        frame.x,
        Vec3::new(arch.width() + 0.5, 0.4, arch.depth() + 0.5),
        tile,
        ISTRIAN,
    );
    let (reach, peak) = (radius + 1.5, (cornice + 2.1).min(top - 0.2));
    for side in [-1.0, 1.0] {
        let (front, back) = (side * (depth + 0.22), side * depth);
        let gable = [(-reach, cornice + 0.4), (reach, cornice + 0.4), (0.0, peak)];
        frame.upright(stone, side, front, &gable, ISTRIAN);
        for end in [-reach, reach] {
            let slope = [
                frame.at(end, cornice + 0.4, front),
                frame.at(0.0, peak, front),
                frame.at(0.0, peak, back),
                frame.at(end, cornice + 0.4, back),
            ];
            Frame::panel(
                stone,
                slope,
                Vec3::Y + frame.x * end.signum(),
                frame.z,
                ISTRIAN,
            );
        }
        for column in [-1.0, 1.0] {
            stone.post(
                frame.at(column * (radius + COLUMN.0), 0.0, side * (depth - COLUMN.1)),
                (COLUMN.2, 0.46),
                cornice,
                12,
                tile,
                ISTRIAN,
            );
        }
    }
    // The battlements a later age put on top.
    let brick = chunk.surface(Surface::Brick);
    let merlons = (arch.width() / 2.0).floor() as usize;
    for merlon in 0..merlons {
        let x = (merlon as f32 + 0.5) * arch.width() / merlons as f32 - half;
        brick.block(
            frame.at(x, top, 0.0),
            frame.x,
            Vec3::new(1.0, 0.9, arch.depth() * 0.9),
            Surface::Brick.tile_metres(),
            [0.95, 0.93, 0.9, 1.0],
        );
    }
}

/// The measures of a small temple that its plan does not give: the two
/// steps it stands on (how far each comes out, how high each is), the
/// columns at its corners (radius, as a part of the radius of the plan),
/// the cornice (how high, how far out), the lantern on the dome (radius and
/// height, as parts of those of the dome), the door (width, height).
mod temple_measures {
    /// Shared with who climbs the steps and walks around the columns.
    pub(super) use rimini_domain::temple::{COLUMN, STEP};
    pub(super) const CORNICE: (f32, f32) = (0.4, 0.14);
    pub(super) const LANTERN: (f32, f32) = (0.16, 0.22);
    pub(super) const DOOR: (f32, f32) = (1.0, 2.3);
    /// Bands the dome is made of, from the cornice to the lantern.
    pub(super) const BANDS: u8 = 5;
}

/// The corners of a regular ring around `centre`, like those of the plan of
/// a temple but `scale` times as far out, at a height.
fn ring_at(temple: &Temple, scale: f32, height: f32) -> Vec<Vec3> {
    scaled(temple.outline(), temple.centre(), scale, height)
}

/// The corners of a plan, `scale` times as far from its middle, at a height.
fn scaled(plan: &Polygon, centre: Vec2, scale: f32, height: f32) -> Vec<Vec3> {
    plan.points()
        .iter()
        .map(|corner| to_world(centre + (*corner - centre) * scale, height))
        .collect()
}

/// The faces between two rings with as many corners (the lower first),
/// seen from outside; with `capped`, the upper ring is closed with a lid.
fn band(mesh: &mut MeshBuffer, lower: &[Vec3], upper: &[Vec3], capped: bool, tint: Tint) {
    let tile = Surface::Stone.tile_metres();
    let count = lower.len().min(upper.len());
    let middle = |ring: &[Vec3]| ring.iter().sum::<Vec3>() / ring.len().max(1) as f32;
    let (below, above) = (middle(lower), middle(upper));
    for index in 0..count {
        let next = (index + 1) % count;
        let (a, b, c, d) = (lower[index], lower[next], upper[next], upper[index]);
        let out = (a + b + c + d) * 0.25 - (below + above) * 0.5;
        let along = (b - a).normalize_or(Vec3::X);
        facing(mesh, [a, b, c], out, along, tile, tint);
        facing(mesh, [a, c, d], out, along, tile, tint);
        if capped {
            facing(mesh, [d, c, above], Vec3::Y, Vec3::X, tile, tint);
        }
    }
}

/// The dome of a temple and the lantern on it: as many slices as the plan
/// has sides, a quarter of a circle from the cornice to the foot of the
/// lantern.
fn dome_of(temple: &Temple, chunk: &mut Chunk) {
    use temple_measures::{BANDS, LANTERN};
    let (walls, dome) = (temple.walls(), temple.dome());
    let marble = tint(temple.wall_colour());
    let ring = |scale: f32, height: f32| ring_at(temple, scale, height);
    let metal = tint(temple.dome_colour());
    let (lantern, lantern_height) = (LANTERN.0, dome * LANTERN.1);
    let rise = dome - lantern_height;
    // On a circle of radius one, how high the dome is where it is as narrow
    // as the lantern: there it stops.
    let top = (1.0 - lantern * lantern).sqrt();
    let slice = |band_index: u8| {
        let height = top * f32::from(band_index) / f32::from(BANDS);
        let reach = (1.0 - height * height).max(0.0).sqrt();
        ring(reach, walls + rise * height / top)
    };
    let roof = chunk.surface(Surface::Plaster);
    for band_index in 0..BANDS {
        band(
            roof,
            &slice(band_index),
            &slice(band_index + 1),
            false,
            metal,
        );
    }
    let foot = walls + rise;
    band(
        roof,
        &ring(lantern, foot),
        &ring(lantern, foot + lantern_height * 0.7),
        false,
        marble,
    );
    // Its little roof: a pyramid.
    let (eaves, tip) = (
        ring(lantern * 1.25, foot + lantern_height * 0.7),
        ring(0.001, foot + lantern_height),
    );
    band(roof, &eaves, &tip, true, metal);
}

/// A small temple: two steps, walls of as many sides as its plan with a
/// column at every corner and a door in one side, a cornice, and a dome of
/// as many slices under a lantern. Built on level ground at height zero.
pub(crate) fn temple(temple: &Temple, chunk: &mut Chunk) {
    use temple_measures::{COLUMN, CORNICE, DOOR, STEP};
    let (radius, walls) = (temple.radius(), temple.walls());
    let marble = tint(temple.wall_colour());
    let ring = |scale: f32, height: f32| ring_at(temple, scale, height);
    let out = |metres: f32| 1.0 + metres / radius;

    // The steps: each a low plinth wider than the one above it.
    let floor = 2.0 * STEP.1;
    let stone = chunk.surface(Surface::Stone);
    band(
        stone,
        &ring(out(2.0 * STEP.0), 0.0),
        &ring(out(2.0 * STEP.0), STEP.1),
        true,
        STONE,
    );
    band(
        stone,
        &ring(out(STEP.0), STEP.1),
        &ring(out(STEP.0), floor),
        true,
        STONE,
    );

    // The walls stand back from the corners, where the columns are.
    let wall = 1.0 - 1.4 * COLUMN;
    let cornice = walls - CORNICE.0;
    let plaster = chunk.surface(Surface::Plaster);
    band(
        plaster,
        &ring(wall, floor),
        &ring(wall, cornice),
        false,
        marble,
    );
    // The cornice: out over the columns, and closed above (the dome starts inside it).
    let (under, over) = (ring(out(CORNICE.1), cornice), ring(out(CORNICE.1), walls));
    band(
        plaster,
        &ring(wall, cornice),
        &under,
        false,
        shade(marble, 0.85),
    );
    band(plaster, &under, &over, true, marble);
    for corner in ring(1.0 - COLUMN, floor) {
        let column = radius * COLUMN;
        plaster.post(
            corner,
            (column, column * 0.86),
            cornice - floor,
            10,
            1.0,
            marble,
        );
    }

    // The door: a dark leaf just in front of the side that looks `towards`.
    let (towards, across) = (temple.towards(), temple.towards().perp());
    let apothem = radius * wall * sin_cos(PI * 0.5 - PI / f32::from(temple.sides())).0;
    let sill = temple.centre() + towards * (apothem + 0.03);
    let jamb = |side: f32, height: f32| to_world(sill + across * side * DOOR.0 * 0.5, height);
    // Seen from outside, `across` is on the right: counter-clockwise from there.
    let door = [
        jamb(-1.0, floor),
        jamb(1.0, floor),
        jamb(1.0, floor + DOOR.1),
        jamb(-1.0, floor + DOOR.1),
    ];
    let leaf = [
        Vec2::new(0.0, 1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 0.0),
    ];
    chunk
        .surface(Surface::Door)
        .quad(door, leaf, [0.32, 0.24, 0.18, 1.0]);

    dome_of(temple, chunk);
}

/// The measures of a clock tower that its plan does not give: how far the
/// cornices come out and how high they are, how much narrower the belfry
/// and the foot of the spire are than the shaft, the dials (radius, as a
/// part of the side) and the openings of the belfry (width as a part of
/// its side, height as a part of its height).
mod tower_measures {
    pub(super) use rimini_domain::clock_tower::CORNICE;
    pub(super) const BELFRY: f32 = 0.86;
    pub(super) const SPIRE: f32 = 0.5;
    pub(super) const DIAL: f32 = 0.3;
    pub(super) const OPENING: (f32, f32) = (0.36, 0.6);
    /// The brick, a little paler than the photograph; the red ring of the
    /// calendar; the dark of an opening and of the hands.
    pub(super) const BRICK: [f32; 4] = [1.0, 0.94, 0.9, 1.0];
    pub(super) const RED: [f32; 4] = [0.72, 0.36, 0.26, 1.0];
    pub(super) const DARK: [f32; 4] = [0.07, 0.07, 0.08, 1.0];
    pub(super) const WHITE: [f32; 4] = [0.93, 0.92, 0.88, 1.0];
}

/// A disc standing upright against a wall: its middle, where it looks,
/// its radius.
fn disc(mesh: &mut MeshBuffer, middle: Vec3, towards: Vec3, radius: f32, tint: Tint) {
    let across = towards.cross(Vec3::Y).normalize_or(Vec3::X);
    let rim = |step: u8| {
        let (sin, cos) = sin_cos(TAU * f32::from(step) / 24.0);
        middle + (across * cos + Vec3::Y * sin) * radius
    };
    for step in 0..24 {
        facing(
            mesh,
            [middle, rim(step), rim(step + 1)],
            towards,
            across,
            1.0,
            tint,
        );
    }
}

/// The openings of the belfry of a clock tower: on each side a dark panel
/// as high as an arch, in a pale frame.
fn openings(tower: &ClockTower, chunk: &mut Chunk) {
    use tower_measures::{BELFRY, CORNICE, DARK, OPENING, WHITE};
    let (side, [_, shaft, belfry, _]) = (tower.side(), tower.levels());
    let plain = chunk.surface(Surface::Plaster);
    let (wide, high) = (side * BELFRY * OPENING.0, (belfry - shaft) * OPENING.1);
    let foot = shaft + (belfry - shaft - CORNICE.1 - high) * 0.5;
    for turn in 0..4_u8 {
        let (sin, cos) = sin_cos(TAU * f32::from(turn) / 4.0);
        let look = Vec2::new(
            tower.towards().x * cos - tower.towards().y * sin,
            tower.towards().x * sin + tower.towards().y * cos,
        );
        let wall = tower.centre() + look * (side * BELFRY * 0.5);
        for (grow, proud, tint) in [(0.12, 0.03, WHITE), (0.0, 0.05, DARK)] {
            let corner = |hand: f32, height: f32| {
                to_world(
                    wall + look * proud + look.perp() * hand * (wide * 0.5 + grow),
                    height,
                )
            };
            let (low, up) = (foot - grow, foot + high + grow);
            let look = to_world(look, 0.0);
            let along = look.cross(Vec3::Y);
            facing(
                plain,
                [corner(-1.0, low), corner(1.0, low), corner(1.0, up)],
                look,
                along,
                1.0,
                tint,
            );
            facing(
                plain,
                [corner(-1.0, low), corner(1.0, up), corner(-1.0, up)],
                look,
                along,
                1.0,
                tint,
            );
        }
    }
}

/// The stone base of a clock tower: a block as wide as its loggia under a
/// cornice. Where it is wide enough for three bays it is a loggia: a round
/// arch to each side, open from front to back, and a panel between them.
fn loggia(tower: &ClockTower, stone: &mut MeshBuffer) {
    use tower_measures::{CORNICE, WHITE};
    let (side, porch, base) = (tower.side(), tower.porch(), tower.levels()[0]);
    let top = base - CORNICE.1;
    let foot = |scale: f32, height: f32| scaled(tower.foot(), tower.centre(), scale, height);
    band(stone, &foot(1.0, top), &foot(1.04, top), false, WHITE);
    band(stone, &foot(1.04, top), &foot(1.04, base), true, WHITE);
    let Some((at, wide)) = tower.bays() else {
        band(stone, &foot(1.0, 0.0), &foot(1.0, top), false, WHITE);
        return;
    };
    // Along the face, up, and through the base from back to front.
    let frame = Frame::new(tower.centre(), tower.towards().perp());
    let (half, deep, clear) = (porch * 0.5, side * 0.5, wide * 0.5);
    let towards = to_world(tower.towards(), 0.0);
    let front = frame.z.dot(towards).signum();
    // A round arch: upright sides to the springing, half a circle above.
    let springing = tower.springing().unwrap_or(base * 0.62);
    let arches = [-at, at].map(|middle| curve(middle, clear, springing, clear));
    let walls = [
        (-half, -at - clear),
        (-at + clear, at - clear),
        (at + clear, half),
    ];
    for face in [front, -front] {
        let z = face * deep;
        for (from, to) in walls {
            let wall = [(from, 0.0), (to, 0.0), (to, top), (from, top)];
            frame.upright(stone, face, z, &wall, WHITE);
        }
        // The wall over each arch, piece by piece of its curve.
        for pair in arches.iter().flat_map(|arch| arch.windows(2)) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let over = [(x0, y0), (x1, y1), (x1, top), (x0, top)];
            frame.upright(stone, face, z, &over, WHITE);
        }
    }
    for end in [-half, half] {
        let corners = [
            frame.at(end, 0.0, -deep),
            frame.at(end, 0.0, deep),
            frame.at(end, top, deep),
            frame.at(end, top, -deep),
        ];
        Frame::panel(stone, corners, frame.x * end, frame.z, WHITE);
    }
    for arch in &arches {
        intrados(&frame, stone, arch, 0.0, deep, shade(WHITE, 0.9));
    }
    // The panel of the memorial, between the arches: a shade greyer, arched like them.
    let panel = clear * 0.9;
    let at_the_front = |along: f32, height: f32, proud: f32| {
        let on_the_face = tower.centre() + tower.towards() * (side * 0.5 + proud);
        to_world(on_the_face + tower.towards().perp() * along, height)
    };
    let (a, b) = (
        at_the_front(-panel, 0.0, 0.04),
        at_the_front(panel, 0.0, 0.04),
    );
    let (c, d) = (
        at_the_front(panel, springing, 0.04),
        at_the_front(-panel, springing, 0.04),
    );
    let grey = shade(WHITE, 0.88);
    facing(stone, [a, b, c], towards, frame.x, 1.0, grey);
    facing(stone, [a, c, d], towards, frame.x, 1.0, grey);
    disc(
        stone,
        at_the_front(0.0, springing, 0.03),
        towards,
        panel,
        grey,
    );
}

/// A clock tower: a base of stone, a shaft of brick with a stone course
/// half-way and its dials on the face that looks at the square, a cornice,
/// the cell of the bells open on four sides, a spire with its iron on top.
/// Built on level ground at height zero.
pub(crate) fn clock_tower(tower: &ClockTower, chunk: &mut Chunk) {
    use tower_measures::{BELFRY, BRICK, CORNICE, DARK, DIAL, RED, SPIRE, WHITE};
    let (side, [base, shaft, belfry, top]) = (tower.side(), tower.levels());
    let ring = |scale: f32, height: f32| scaled(tower.outline(), tower.centre(), scale, height);
    let out = 1.0 + 2.0 * CORNICE.0 / side;
    let towards = to_world(tower.towards(), 0.0);

    // Pale stone, dressed smooth: the base, and the courses that come out of the brick.
    let stone = chunk.surface(Surface::Plaster);
    if base > 0.0 {
        loggia(tower, stone);
    }
    let middle = f32::midpoint(base, shaft);
    for (height, reach) in [
        (base, out),
        (middle, 1.0 + CORNICE.0 / side),
        (shaft, out),
        (belfry, out * BELFRY),
    ] {
        let (under, over) = (ring(reach, height - CORNICE.1), ring(reach, height));
        if height > CORNICE.1 {
            band(
                stone,
                &ring(reach * 0.9, height - CORNICE.1),
                &under,
                false,
                STONE,
            );
            band(stone, &under, &over, true, WHITE);
        }
    }
    // Brick: the shaft, the belfry, the spire.
    let brick = chunk.surface(Surface::Brick);
    band(brick, &ring(1.0, base), &ring(1.0, shaft), false, BRICK);
    band(
        brick,
        &ring(BELFRY, shaft),
        &ring(BELFRY, belfry),
        false,
        BRICK,
    );
    let spire = belfry + (top - belfry) * 0.7;
    band(brick, &ring(SPIRE, belfry), &ring(0.02, spire), true, BRICK);
    let iron = chunk.surface(Surface::Metal);
    iron.post(
        to_world(tower.centre(), spire - 0.1),
        (0.05, 0.03),
        top - spire + 0.1,
        6,
        1.0,
        DARK,
    );

    // The dials, one above the other on the face that looks at the square:
    // the lower one is the calendar, with its red ring.
    let plain = chunk.surface(Surface::Plaster);
    let face = |height: f32, proud: f32| {
        to_world(
            tower.centre() + tower.towards() * (side * 0.5 + proud),
            height,
        )
    };
    let dials = tower.dials();
    for dial in 0..dials {
        let height =
            base + (shaft - base) * (f32::from(dial) * 2.0 + 1.0) / (f32::from(dials) * 2.0);
        let radius = side * DIAL;
        disc(plain, face(height, 0.05), towards, radius, WHITE);
        if dial == 0 && dials > 1 {
            disc(plain, face(height, 0.07), towards, radius * 0.74, RED);
            disc(plain, face(height, 0.09), towards, radius * 0.48, WHITE);
        }
        disc(plain, face(height, 0.11), towards, radius * 0.1, DARK);
    }
    openings(tower, chunk);
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::ElementId;

    use super::*;

    /// How many triangles a ray from `from` in direction `direction` crosses.
    fn crossings(mesh: &MeshBuffer, from: Vec3, direction: Vec3) -> usize {
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(mesh.positions[t[i] as usize]));
                let (e1, e2) = (b - a, c - a);
                let p = direction.cross(e2);
                let det = e1.dot(p);
                if det.abs() < 1e-9 {
                    return false;
                }
                let s = from - a;
                let u = s.dot(p) / det;
                let q = s.cross(e1);
                let v = direction.dot(q) / det;
                u >= 0.0 && v >= 0.0 && u + v <= 1.0 && e2.dot(q) / det > 0.0
            })
            .count()
    }

    fn outward(mesh: &MeshBuffer) -> bool {
        // Seen from far away in six directions, the nearest face always looks at the viewer:
        // enough to catch a face wound the wrong way.
        mesh.indices.as_chunks::<3>().0.iter().all(|t| {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(mesh.positions[t[i] as usize]));
            let normal = (b - a).cross(c - a);
            let stored = Vec3::from_array(mesh.normals[t[0] as usize]);
            normal.length() < 1e-6 || normal.normalize().dot(stored) > 0.5
        })
    }

    #[test]
    fn one_walks_through_the_arch_and_sees_stone_everywhere_else() {
        let gate = Arch::new(
            ElementId(1),
            None,
            Vec2::new(100.0, 50.0),
            Vec2::Y,
            15.0,
            4.2,
            17.5,
            8.8,
            10.2,
        )
        .expect("valid");
        let mut chunk = Chunk::default();
        arch(&gate, &mut chunk);
        let stone = chunk
            .surfaces()
            .find(|(s, _)| *s == Surface::Ashlar)
            .map(|(_, m)| m)
            .expect("stone");
        assert!(outward(stone));
        // The passage runs east-west (the wall runs north-south): world x.
        let eye = |y: f32, z: f32| Vec3::new(60.0, y, z);
        // Through the opening at eye level and just under its crown: nothing in the way.
        assert_eq!(crossings(stone, eye(1.7, -50.0), Vec3::X), 0);
        assert_eq!(crossings(stone, eye(9.9, -50.0), Vec3::X), 0);
        // Above the crown, and through a pier: in one side and out the other.
        assert_eq!(crossings(stone, eye(14.0, -50.0), Vec3::X) % 2, 0);
        assert!(crossings(stone, eye(14.0, -50.0), Vec3::X) >= 2);
        assert!(crossings(stone, eye(1.7, -50.0 + 6.0), Vec3::X) >= 2);
        // It stands on the ground and reaches its height (plus the battlements, in brick).
        let top = stone
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((top - 17.5).abs() < 1e-3, "{top}");
        assert!(chunk.surfaces().any(|(s, _)| s == Surface::Brick));
    }

    #[test]
    fn a_temple_stands_on_its_steps_under_its_dome_with_a_door_in_one_side() {
        use rimini_domain::city::{Colour, ElementId};
        use rimini_domain::temple::TempleSpec;

        let temple = Temple::new(TempleSpec {
            id: ElementId(1),
            name: None,
            centre: Vec2::new(12.0, -7.0),
            sides: 8,
            radius: 2.3,
            towards: Vec2::new(-1.0, -1.0),
            walls: 4.0,
            dome: 1.8,
            wall_colour: Colour([226, 222, 212]),
            dome_colour: Colour([169, 184, 168]),
            survey: None,
        })
        .expect("a temple");
        let mut chunk = Chunk::default();
        super::temple(&temple, &mut chunk);
        let corners = |surface: Surface| -> Vec<Vec3> {
            chunk
                .surfaces()
                .filter(|(found, _)| *found == surface)
                .flat_map(|(_, mesh)| {
                    mesh.positions
                        .iter()
                        .map(|corner| Vec3::from_array(*corner))
                })
                .collect()
        };
        let middle = to_world(temple.centre(), 0.0);
        let from_the_middle =
            |corner: &Vec3| Vec2::new(corner.x - middle.x, corner.z - middle.z).length();
        // It starts on the ground and ends at the top of its lantern.
        let all: Vec<Vec3> = [Surface::Stone, Surface::Plaster, Surface::Door]
            .into_iter()
            .flat_map(corners)
            .collect();
        let (lowest, highest) = all
            .iter()
            .fold((f32::MAX, f32::MIN), |(low, high), corner| {
                (low.min(corner.y), high.max(corner.y))
            });
        assert!(
            lowest.abs() < 1e-4 && (highest - 5.8).abs() < 1e-3,
            "{lowest}..{highest}"
        );
        // The steps come out beyond the plan; nothing else does by more than the cornice.
        let steps = corners(Surface::Stone);
        let widest = steps.iter().map(from_the_middle).fold(0.0, f32::max);
        assert!((widest - (2.3 + 0.64)).abs() < 1e-3, "{widest}");
        assert!(
            corners(Surface::Plaster)
                .iter()
                .all(|corner| from_the_middle(corner) < 2.3 + 0.2)
        );
        // The door: one leaf, upright, in front of the side that looks south-west, facing out.
        let door = chunk
            .surfaces()
            .find(|(found, _)| *found == Surface::Door)
            .expect("a door")
            .1;
        assert_eq!(door.positions.len(), 4);
        let towards = to_world(temple.towards(), 0.0);
        for (corner, normal) in door.positions.iter().zip(&door.normals) {
            let out = Vec3::from_array(*corner) - middle;
            assert!(Vec3::new(out.x, 0.0, out.z).normalize().dot(towards) > 0.9);
            assert!(Vec3::from_array(*normal).dot(towards) > 0.99, "{normal:?}");
        }
    }

    #[test]
    fn a_clock_tower_rises_in_its_parts_and_shows_its_dials_to_the_square() {
        use rimini_domain::clock_tower::ClockTowerSpec;

        let tower = ClockTower::new(ClockTowerSpec {
            id: ElementId(2),
            name: None,
            centre: Vec2::new(-30.0, 8.0),
            side: 4.2,
            towards: Vec2::new(-1.0, -1.0),
            base: 7.0,
            porch: 10.2,
            shaft: 10.5,
            belfry: 3.5,
            spire: 2.0,
            dials: 2,
            survey: None,
        })
        .expect("a tower");
        let mut chunk = Chunk::default();
        clock_tower(&tower, &mut chunk);
        let of = |surface: Surface| -> Vec<Vec3> {
            chunk
                .surfaces()
                .filter(|(found, _)| *found == surface)
                .flat_map(|(_, mesh)| {
                    mesh.positions
                        .iter()
                        .map(|corner| Vec3::from_array(*corner))
                })
                .collect()
        };
        let span = |corners: &[Vec3]| {
            corners
                .iter()
                .fold((f32::MAX, f32::MIN), |(low, high), corner| {
                    (low.min(corner.y), high.max(corner.y))
                })
        };
        // Brick from the top of the base to the tip of the spire; iron above it, to the very top.
        let (low, high) = span(&of(Surface::Brick));
        assert!(
            (low - 7.0).abs() < 1e-3 && (high - 22.4).abs() < 1e-3,
            "{low}..{high}"
        );
        assert!((span(&of(Surface::Metal)).1 - 23.0).abs() < 1e-3);
        // What is pale and stands proud of the face towards the square is the dials:
        // two of them, between the base and the belfry, one above the other.
        let middle = to_world(tower.centre(), 0.0);
        let towards = to_world(tower.towards(), 0.0);
        let across = towards.cross(Vec3::Y);
        let proud: Vec<Vec3> = of(Surface::Plaster)
            .into_iter()
            .filter(|corner| {
                let (out, aside) = (
                    (*corner - middle).dot(towards),
                    (*corner - middle).dot(across),
                );
                // Away from the edges, where the stone courses turn the corner.
                let on_the_face = out > 2.1 + 0.04 && out < 2.1 + 0.12 && aside.abs() < 1.5;
                on_the_face && corner.y > 7.5 && corner.y < 17.0
            })
            .collect();
        let (lowest, highest) = span(&proud);
        assert!((lowest - (9.625 - 1.26)).abs() < 1e-2, "{lowest}");
        assert!((highest - (14.875 + 1.26)).abs() < 1e-2, "{highest}");
        assert!(
            !proud.iter().any(|corner| (corner.y - 12.25).abs() < 1.0),
            "a gap between the dials"
        );

        // The base is a loggia wider than the tower: stone out to half its width
        // on each hand, and three bays on the face, the outer two dark.
        let wings = of(Surface::Plaster)
            .into_iter()
            .filter(|corner| corner.y < 7.0)
            .map(|corner| (corner - middle).dot(across).abs())
            .fold(0.0, f32::max);
        assert!((wings - 5.1 * 1.04).abs() < 1e-2, "{wings}");
        // Its two arches are open: nothing stands in them below the springing,
        // and their vaults spring where round arches of that width do.
        let (at, wide) = tower.bays().expect("two arches");
        let pale = of(Surface::Plaster);
        let in_an_arch = |corner: &&Vec3| {
            let aside = (**corner - middle).dot(across).abs();
            (aside - at).abs() < wide * 0.5 - 0.02
        };
        let lowest = pale
            .iter()
            .filter(in_an_arch)
            .map(|corner| corner.y)
            .fold(f32::MAX, f32::min);
        assert!(
            lowest > 7.0 * 0.62,
            "a bay is walled up: something at {lowest} m"
        );
        assert!(lowest < 7.0 * 0.62 + 0.3, "the vault begins at {lowest} m");
        // Between the arches the wall is whole, and the panel of the memorial
        // stands a little proud of it, from the ground up.
        let on_the_panel = |corner: &Vec3| {
            let (out, aside) = (
                (*corner - middle).dot(towards),
                (*corner - middle).dot(across),
            );
            out > 2.1 + 0.03 && aside.abs() < at - wide * 0.5 && corner.y < 0.5
        };
        assert!(pale.iter().any(on_the_panel));
    }

    #[test]
    fn the_stones_of_a_long_level_face_are_not_drawn_out_into_stripes() {
        // The terrace before the Arengo and the Podestà: 63 m by 4, turned
        // as the square is, a few metres above the sea. Its triangles are so
        // long that the rounding of their corners tilts them a hair.
        for bearing in 0..36_u8 {
            let (sin, cos) = (f32::from(bearing) * 0.1745).sin_cos();
            let frame = Frame::new(Vec2::new(-190.5, -30.22), Vec2::new(cos, sin));
            let mut mesh = MeshBuffer::default();
            let corner = |x: f32, z: f32| frame.at(x, 5.512, z);
            let level = [
                corner(1.33, -3.55),
                corner(63.88, -3.55),
                corner(63.88, 0.0),
                corner(1.33, 0.0),
            ];
            Frame::panel(&mut mesh, level, Vec3::Y, frame.x, [1.0; 4]);
            let tile = Surface::Stone.tile_metres();
            for corners in mesh.indices.chunks(3) {
                let at = |corner: u32| {
                    let index = corner as usize;
                    let [x, _, z] = mesh.positions[index];
                    (Vec2::new(x, z), Vec2::from_array(mesh.uvs[index]) * tile)
                };
                let [a, b, c] = [at(corners[0]), at(corners[1]), at(corners[2])];
                for (one, other) in [(a, b), (b, c), (c, a)] {
                    let (real, drawn) = (one.0.distance(other.0), one.1.distance(other.1));
                    assert!(
                        (real - drawn).abs() < 0.05,
                        "{real} m of stones drawn as {drawn} m at {bearing}"
                    );
                }
            }
        }
    }
}
