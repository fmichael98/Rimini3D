//! The light of the street lamps as a picture of the plan, for a page that
//! cannot afford a real light for each of them.
//!
//! Over a thousand lamps light the town: no telephone draws that many. But
//! they hang still, and what they light lies near the ground: so what they
//! do is reckoned once, on squares of the plan, and whoever draws asks the
//! square he is over. Each square says four things ([`Texel`]): how much
//! light comes there, from which way on average, and from how high. With
//! those the page works out ground, walls and vaults, each by the way it
//! faces, as if one lamp hung there.
//!
//! Light does not go through houses: a lamp lights its street and not the
//! yard behind. It does go under a portico, wherever one can walk, and the
//! lamps of a portico light the street before it. Of the floodlights of the monuments there is nothing here:
//! they are few, and drawn one by one.

use glam::{Vec2, Vec3};
use rimini_domain::city::City;
use rimini_domain::light::Light;

/// Side of a square, in metres.
pub const SQUARE: f32 = 1.5;
/// The light of a lamp is written as if it hung this high above the ground,
/// in metres, whatever its height: from how slanting it comes the page works
/// out how far away the lamp is, and from [`Texel`]'s last number how high.
pub const USUAL_HEIGHT: f32 = 4.5;
/// A lamp gives this much light (1 = the brightest a square can say) to the
/// ground straight under it when it hangs [`USUAL_HEIGHT`] metres up.
/// It is what comes there; what is said of it is [`settled`].
const UNDER_A_LAMP: f32 = 0.42;
/// Up to here the light of the lamps adds up as it is; what comes on top of
/// it counts less and less.
const ENOUGH: f32 = 0.15;
/// The most light a square ever says, however many lamps hang over it. The
/// eye, and whoever takes a photograph by night, settles on what is lit: a
/// square with two rows of lamps is not whiter than a street with one. On
/// the four free photographs of the town by night the brightest ground under
/// street lamps is 196 176 124 (the cobbles before the cathedral, with its
/// front well exposed), and it is no more than that on pale paving with this
/// much light.
pub const BRIGHTEST: f32 = 0.3;
/// The most light that falls on level ground anywhere, of that of the lamps:
/// what is right under a street lamp of the usual height.
pub const MOST_ON_THE_GROUND: f32 = 0.4;
/// How far reaches the lamp that gives that, in metres: one that reaches
/// farther is that much stronger.
const USUAL_REACH: f32 = 20.0;
/// Beside what comes straight from the lamps, the part the street sends back.
const SENT_BACK: f32 = 0.28;
/// How far apart the places are where one looks for a house in the way, in
/// metres.
const LOOK: f32 = 0.7;
/// Walls of a house nearer to the ground than this, in metres, stop light:
/// what hangs higher is a passage.
const OVER_A_PASSAGE: f32 = 2.5;

/// What a square of the plan says, each from 0 to 255: how much light;
/// east and south, the way it comes from (128 = from neither side); how high
/// above the sea its lamps are, between [`Lamplight::low`] and
/// [`Lamplight::high`].
pub type Texel = [u8; 4];

/// The light of the lamps on the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Lamplight {
    /// The south-west corner.
    pub origin: Vec2,
    /// Squares from west to east.
    pub columns: usize,
    /// Squares from south to north.
    pub rows: usize,
    /// The heights the last number of a square goes between.
    pub low: f32,
    /// The upper one.
    pub high: f32,
    /// Row after row from the south-west.
    pub texels: Vec<Texel>,
}

/// What has come to a square so far.
#[derive(Clone, Copy, Default)]
struct Sum {
    light: f32,
    /// East and south.
    from: Vec2,
    height: f32,
}

/// Whether a house stands between two places of the plan, or on the second.
/// Where one walks under it, in a portico, there is no house.
fn hidden(city: &City, lamp: Vec2, place: Vec2) -> bool {
    let steps = (lamp.distance(place) / LOOK).ceil().max(1.0);
    (1..=steps as u32).any(|step| {
        let at = lamp.lerp(place, step as f32 / steps);
        city.building_at(at)
            .is_some_and(|building| building.base() < OVER_A_PASSAGE)
            && !city.is_free(at, 0.05)
    })
}

/// How much of its light a lamp still gives at a distance: all of it near,
/// nothing at the end of its reach.
fn left_at(distance: f32, reach: f32) -> f32 {
    let part = (distance / reach).min(1.0);
    let end = 1.0 - part * part;
    end * end
}

/// What a square says of all the light that comes to it.
fn settled(light: f32) -> f32 {
    let room = BRIGHTEST - ENOUGH;
    let more = (light - ENOUGH).max(0.0);
    light.min(ENOUGH) + room * more / (room + more)
}

/// How much of the light a square says falls on level ground, when its lamps
/// are on average that way (east and south, as it is written) and so high
/// above the ground: under a low lamp more than all of it.
fn down_to_the_ground(sides: Vec2, height: f32) -> f32 {
    let up = (1.0 - sides.length_squared()).max(0.02).sqrt();
    let away = sides * (USUAL_HEIGHT / up);
    let there = away.length_squared() + height * height;
    let written = away.length_squared() + USUAL_HEIGHT * USUAL_HEIGHT;
    let direct = height.max(0.0) / there.sqrt().max(1.1) * written / there.max(1.2);
    direct.min(3.5) + SENT_BACK
}

/// Squares under a house next to a lit one take its light: the foot of a
/// wall falls half on one and half on the other, and would be black.
fn spread(sums: &mut [Sum], under: &[bool], columns: usize) {
    let rows = sums.len() / columns.max(1);
    let before = sums.to_vec();
    for (index, sum) in sums.iter_mut().enumerate() {
        if !under[index] {
            continue;
        }
        let (column, row) = (index % columns, index / columns);
        let mut total = Sum::default();
        let mut lit = 0.0;
        for other_row in row.saturating_sub(1)..(row + 2).min(rows) {
            for other in column.saturating_sub(1)..(column + 2).min(columns) {
                let near = before[other_row * columns + other];
                if near.light > 0.0 {
                    total.light += near.light;
                    total.from += near.from;
                    total.height += near.height;
                    lit += 1.0;
                }
            }
        }
        if lit > 0.0 {
            sum.light = total.light / lit;
            sum.from = total.from / lit;
            sum.height = total.height / lit;
        }
    }
}

/// The light the lamps of a town throw on its plan.
#[must_use]
pub fn lamplight(city: &City, lights: &[Light]) -> Lamplight {
    let bounds = city.bounds();
    let size = bounds.size() / SQUARE;
    let (columns, rows) = (
        size.x.ceil().max(1.0) as usize,
        size.y.ceil().max(1.0) as usize,
    );
    let mut sums = vec![Sum::default(); columns * rows];
    let middle = |column: usize, row: usize| {
        bounds.min + Vec2::new(column as f32 + 0.5, row as f32 + 0.5) * SQUARE
    };
    let lamps: Vec<&Light> = lights.iter().filter(|light| light.is_a_lamp()).collect();
    let above_the_sea = |lamp: &Light| city.ground(lamp.at()) + lamp.height();
    let low = lamps
        .iter()
        .map(|lamp| above_the_sea(lamp))
        .fold(f32::INFINITY, f32::min);
    let high = lamps
        .iter()
        .map(|lamp| above_the_sea(lamp))
        .fold(f32::NEG_INFINITY, f32::max);
    let (low, high) = if lamps.is_empty() {
        (0.0, 1.0)
    } else {
        (low, high.max(low + 1.0))
    };
    for lamp in lamps {
        let first = ((lamp.at() - lamp.reach() - bounds.min) / SQUARE).max(Vec2::ZERO);
        let last = (lamp.at() + lamp.reach() - bounds.min) / SQUARE;
        let height = above_the_sea(lamp);
        for row in first.y as usize..rows.min(last.y.max(0.0).ceil() as usize) {
            for column in first.x as usize..columns.min(last.x.max(0.0).ceil() as usize) {
                let place = middle(column, row);
                let away = lamp.at() - place;
                let distance = away.length();
                if distance >= lamp.reach() || hidden(city, lamp.at(), place) {
                    continue;
                }
                let way = Vec3::new(away.x, USUAL_HEIGHT, -away.y);
                let strength = lamp.reach() / USUAL_REACH;
                let light = UNDER_A_LAMP * strength * strength * USUAL_HEIGHT * USUAL_HEIGHT
                    / way.length_squared()
                    * left_at(distance, lamp.reach());
                let way = way / way.length();
                let sum = &mut sums[row * columns + column];
                sum.light += light;
                sum.from += Vec2::new(way.x, way.z) * light;
                sum.height += height * light;
            }
        }
    }
    let under: Vec<bool> = (0..columns * rows)
        .map(|index| {
            sums[index].light <= 0.0
                && city
                    .building_at(middle(index % columns, index / columns))
                    .is_some()
        })
        .collect();
    spread(&mut sums, &under, columns);
    let texels = sums
        .iter()
        .enumerate()
        .map(|(index, sum)| {
            if sum.light <= 0.0 {
                return [0, 128, 128, 0];
            }
            let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let from = sum.from / sum.light;
            let sides = [from.x, from.y].map(|side| (128.0 + side * 127.0).round() as u8);
            // Under a low lamp the ground is nearer: there it says less.
            let ground = city.ground(middle(index % columns, index / columns));
            let falls = down_to_the_ground(from, sum.height / sum.light - ground);
            let light = settled(sum.light).min(MOST_ON_THE_GROUND / falls);
            [
                // The square root: more steps where it is dark.
                byte(light.sqrt()),
                sides[0],
                sides[1],
                byte((sum.height / sum.light - low) / (high - low)),
            ]
        })
        .collect();
    Lamplight {
        origin: bounds.min,
        columns,
        rows,
        low,
        high,
        texels,
    }
}

impl Lamplight {
    /// What the square over a place of the plan says; nothing outside.
    #[must_use]
    pub fn at(&self, place: Vec2) -> Option<Texel> {
        let cell = ((place - self.origin) / SQUARE).floor();
        if cell.min_element() < 0.0 {
            return None;
        }
        let (column, row) = (cell.x as usize, cell.y as usize);
        if column >= self.columns || row >= self.rows {
            return None;
        }
        self.texels.get(row * self.columns + column).copied()
    }

    /// How much light falls on level ground at a place, `ground` metres above
    /// the sea: what whoever draws the night works out from the square, with
    /// the true height of its lamps.
    #[must_use]
    pub fn on_the_ground(&self, place: Vec2, ground: f32) -> f32 {
        let Some([light, east, south, high]) = self.at(place) else {
            return 0.0;
        };
        let light = (f32::from(light) / 255.0).powi(2);
        let side = |byte: u8| (f32::from(byte) - 128.0) / 127.0;
        let height = self.low + f32::from(high) / 255.0 * (self.high - self.low) - ground;
        light * down_to_the_ground(Vec2::new(side(east), side(south)), height)
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures;
    use rimini_domain::light::{Known, LAMPLIGHT, LightKind, LightSpec, of_the_town};

    use super::*;

    /// A lamp at a place of the plan.
    fn lamp(at: Vec2) -> Light {
        Light::new(LightSpec {
            kind: LightKind::Post,
            at,
            height: 4.5,
            colour: LAMPLIGHT,
            reach: 20.0,
            known: Known::Seen,
        })
        .expect("a lamp")
    }

    /// A house of the district and a place in the open in front of a wall of
    /// it: the lamp, a place beside it, and one behind the house.
    fn before_a_house(city: &City) -> (Vec2, Vec2) {
        city.buildings()
            .iter()
            .filter(|building| building.base() < 0.5)
            .find_map(|building| {
                let middle = building.outline().centroid();
                building.outline().edges().find_map(|(a, b)| {
                    let out = -(b - a).try_normalize()?.perp();
                    let front = a.midpoint(b) + out * 2.0;
                    let back = building.outline().crossed(middle, out)?;
                    let far = [back.0, back.1].into_iter().max_by(|one, other| {
                        one.distance(front).total_cmp(&other.distance(front))
                    })?;
                    let behind = far - out * 2.0;
                    let open = city.building_at(front).is_none()
                        && city.building_at(behind).is_none()
                        && front.distance(behind) < 17.0;
                    open.then_some((front, behind))
                })
            })
            .expect("a house with open ground in front and behind")
    }

    #[test]
    fn a_lamp_lights_the_ground_around_it_and_not_what_is_behind_the_house() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        let (front, behind) = before_a_house(&city);
        let light = lamplight(&city, &[lamp(front)]);
        let under = light.at(front).expect("on the plan");
        // A quarter of the light, as its square root.
        assert!((120..=130).contains(&under[0]), "{under:?}");
        assert_eq!(light.at(behind), Some([0, 128, 128, 0]));
        // Without a lamp, or only with floodlights, it is dark.
        assert!(
            lamplight(&city, &[])
                .texels
                .iter()
                .all(|texel| texel[0] == 0)
        );
    }

    #[test]
    fn many_lamps_over_a_square_do_not_burn_it() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        let (front, _) = before_a_house(&city);
        let light = |count: usize| {
            let lamps = vec![lamp(front); count];
            let under = lamplight(&city, &lamps).at(front).expect("on the plan");
            (f32::from(under[0]) / 255.0).powi(2)
        };
        let (one, two, twenty) = (light(1), light(2), light(20));
        assert!(one < two && two < twenty, "{one} {two} {twenty}");
        assert!(two < one * 1.2, "{one} {two}");
        assert!(twenty <= BRIGHTEST + 0.005, "{twenty}");
        // Nor does one that hangs low, however strong.
        let low = Light::new(LightSpec {
            kind: LightKind::Post,
            at: front,
            height: 2.5,
            colour: LAMPLIGHT,
            reach: 30.0,
            known: Known::Seen,
        })
        .expect("a lamp");
        let under = lamplight(&city, &[low]).on_the_ground(front, city.ground(front));
        assert!(
            (0.3..=MOST_ON_THE_GROUND + 0.02).contains(&under),
            "{under}"
        );
        // Far from the lamps, where little comes, nothing is taken away.
        assert!((settled(0.1) - 0.1).abs() < 1e-6);
    }

    #[test]
    fn a_lamp_under_a_portico_lights_it_and_the_street_before_it() {
        let city = City::new(rimini_domain::floor::fixtures::square_parts()).expect("a city");
        let lights = of_the_town(&city);
        let under: Vec<_> = lights
            .iter()
            .filter(|light| city.building_at(light.at()).is_some())
            .collect();
        assert_ne!(under.len(), 0, "a portico in the district");
        let mut reached = 0;
        for lamp in under {
            let LightKind::Wall { out, .. } = lamp.kind() else {
                continue;
            };
            let alone = lamplight(&city, &[*lamp]);
            let floor = alone.at(lamp.at()).expect("on the plan");
            assert!(floor[0] > 60, "{floor:?}");
            // Out between two piers: behind a pier it is dark, and so it is
            // beyond the end of a portico that a wall closes.
            let street = [-2.0, 0.0, 2.0].map(|side| {
                let at = lamp.at() + out * 4.0 + out.perp() * side;
                alone.at(at).map_or(0, |texel| texel[0])
            });
            reached += usize::from(street.iter().any(|light| *light > 20));
        }
        assert_ne!(reached, 0, "no light comes out of a portico");
    }

    #[test]
    fn a_square_knows_from_which_way_its_light_comes_and_from_how_high() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        let (front, _) = before_a_house(&city);
        let light = lamplight(&city, &[lamp(front)]);
        let mut looked = 0;
        for (east, north) in [(5.0, 0.0), (-5.0, 0.0), (0.0, 5.0), (0.0, -5.0)] {
            let place = front + Vec2::new(east, north);
            if city.building_at(place).is_some() {
                continue;
            }
            let texel = light.at(place).expect("on the plan");
            if texel[0] == 0 {
                continue;
            }
            // The lamp is the other way: west of who is east of it. South
            // of who is north of it, and south is the last of the two.
            let [_, from_east, from_south, _] = texel.map(f32::from);
            let way = Vec2::new(from_east - 128.0, 128.0 - from_south);
            let true_way = (front - place).normalize();
            assert!(
                way.normalize().dot(true_way) > 0.9,
                "{place}: {way} is not {true_way}"
            );
            looked += 1;
        }
        assert!(looked >= 2, "{looked}");
        // One lamp: its height is the lower end.
        let height = city.ground(front) + 4.5;
        assert!((light.low - height).abs() < 0.01, "{}", light.low);
    }

    #[test]
    fn the_streets_of_the_town_are_lit_and_the_same_town_is_always_lit_the_same() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        let lights = of_the_town(&city);
        let light = lamplight(&city, &lights);
        assert_eq!(light.texels.len(), light.columns * light.rows);
        assert_eq!(light, lamplight(&city, &lights));
        for lamp in lights.iter().filter(|light| light.is_a_lamp()) {
            let texel = light.at(lamp.at()).expect("on the plan");
            assert!(texel[0] > 110, "{lamp:?} {texel:?}");
        }
    }
}
