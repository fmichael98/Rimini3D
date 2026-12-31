//! A flight of steps built against a wall ([`Flight`]), step by step: every
//! slab one treads on and the line its parapet follows. It is drawn from
//! here, and whoever walks up it climbs these.
//!
//! The frame is that of the wall: `x` along it from the left end of the
//! stretch the flight stands against, `z` into the building (the steps are
//! at `z` < 0), heights above the level the building stands at.

use glam::Vec2;

use super::{CornerFlight, Flight, UnderArch};

/// The highest a step rises, in metres.
pub const RISER: f32 = 0.175;
/// How long the last step is, before the door, in metres: the stair of the
/// Arengo climbs right up to the doorway of its tower, with no landing.
pub const LANDING: f32 = 0.35;
/// The parapet on the open side: how high above the steps, how thick.
pub const PARAPET: (f32, f32) = (1.0, 0.35);
/// The coping of stone on the parapet: how thick, how far it oversails.
pub const COPING: (f32, f32) = (0.08, 0.04);
/// The pier at the foot of the parapet, before the first step: how long,
/// how wide, how high above the foot of the stair (its cap apart).
pub const PIER: (f32, f32, f32) = (0.66, 0.5, 1.47);
/// How many risers above the floor the parapet of a lower flight begins: it
/// comes down to the cap of the pier, not to the first step.
const BEGINS: f32 = 2.0;

/// A block of stone: a step, a landing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slab {
    /// From where to where along the wall.
    pub x: (f32, f32),
    /// From where to where into the building.
    pub z: (f32, f32),
    /// How high its top is.
    pub top: f32,
    /// How high it is open below, where the flight goes over an arch: at the
    /// lower of its two ends. Elsewhere it is solid down to the ground.
    pub under: Option<f32>,
}

/// A point of the line the parapet follows: along the wall, into the
/// building, and how high one walks there.
pub type Turn = (f32, f32, f32);
/// A stretch of the parapet: from where to where its line runs, and which
/// way the steps are from it, along the wall and into the building.
pub type Stretch = (Turn, Turn, (f32, f32));

/// A flight with its steps counted.
#[derive(Debug, Clone, PartialEq)]
pub struct Climb {
    /// The steps and the landings.
    pub slabs: Vec<Slab>,
    /// The outer edge of the stair from its foot to the end of its last
    /// landing, corner by corner: the parapet stands inside it.
    pub line: Vec<Turn>,
    /// Which way it climbs along the wall: 1 to the right, -1 to the left.
    pub way: f32,
    /// How high the foot of the stair is.
    pub foot: f32,
    /// The arch under the upper flight, its heights above the level the
    /// building stands at.
    pub arch: Option<UnderArch>,
}

fn ordered(a: f32, b: f32) -> (f32, f32) {
    (a.min(b), a.max(b))
}

/// How many steps climb `rise` metres, none higher than a riser.
fn steps_up(rise: f32) -> u16 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a landing at most 12 m high: at most some seventy steps"
    )]
    let steps = (rise / RISER - 1e-3).ceil().clamp(1.0, 200.0) as u16;
    steps
}

impl Flight {
    /// Its steps, its landings and the line of its parapet: `floor` is how
    /// high the floor of the portico is, `ground` how high the ground is at
    /// a point of the frame of the wall. `None` where there is nothing to
    /// climb.
    pub fn climb(&self, floor: f32, ground: &dyn Fn(f32, f32) -> f32) -> Option<Climb> {
        let way = (self.to - self.from).signum();
        let run = (self.to - self.from).abs() - LANDING;
        // From the ground at its foot, or from the landing at the corner.
        let start = match self.corner {
            Some(corner) => floor + corner.top,
            None => ground(self.from, -self.width * 0.5),
        };
        let top = floor + self.top;
        if top <= start || run <= 0.0 {
            return None;
        }
        let steps = steps_up(top - start);
        let (riser, tread) = ((top - start) / f32::from(steps), run / f32::from(steps));
        let across = (PARAPET.1 - self.width, 0.0);
        // The last step is the landing, as long as it is.
        let mut slabs: Vec<Slab> = (0..steps)
            .map(|step| {
                let near = self.from + way * tread * f32::from(step);
                let far = if step + 1 == steps {
                    self.to
                } else {
                    near + way * tread
                };
                Slab {
                    x: ordered(near, far),
                    z: across,
                    top: start + riser * f32::from(step + 1),
                    under: None,
                }
            })
            .collect();
        let out = -self.width;
        let mut line = vec![
            (self.from, out, start),
            (self.from + way * run, out, top),
            (self.to, out, top),
        ];
        let arch = self.trim.arch.map(|arch| UnderArch {
            crown: floor + arch.crown,
            ..arch
        });
        if let Some(arch) = arch {
            slabs = slabs.iter().flat_map(|slab| over(slab, arch)).collect();
        }
        let mut foot = start;
        if let Some(corner) = self.corner {
            line.splice(0..0, self.lower(corner, floor, way, &mut slabs));
            foot = floor;
        }
        Some(Climb {
            slabs,
            line,
            way,
            foot,
            arch,
        })
    }

    /// How high its steps are at a place along the wall, about: on the line
    /// that goes up with them.
    pub(super) fn steps_at(&self, x: f32) -> Option<f32> {
        let (from, to) = self.span();
        let start = self.corner.map_or(0.0, |corner| corner.top);
        let share = (x - self.from) / (self.to - self.from);
        (from..=to)
            .contains(&x)
            .then_some(start + (self.top - start) * share)
    }

    /// The lower flight, along the front: its steps, from the floor of the
    /// portico, and the landing at the corner. Returns the line its parapet
    /// follows up to the landing.
    fn lower(
        &self,
        corner: CornerFlight,
        floor: f32,
        way: f32,
        slabs: &mut Vec<Slab>,
    ) -> [Turn; 3] {
        let edge = self.from - way * corner.width;
        let x = ordered(edge + way * PARAPET.1, self.from);
        let steps = steps_up(corner.top);
        let (riser, tread) = (corner.top / f32::from(steps), corner.run / f32::from(steps));
        slabs.extend((1..steps).map(|step| {
            let near = corner.run - tread * f32::from(step);
            Slab {
                x,
                z: (near, near + tread),
                top: floor + riser * f32::from(step),
                under: None,
            }
        }));
        let level = floor + corner.top;
        // Its last riser is one tread before the corner: the landing starts there.
        slabs.push(Slab {
            x,
            z: (PARAPET.1 - self.width, tread),
            top: level,
            under: None,
        });
        [
            (
                edge,
                corner.run,
                floor + riser * BEGINS.min(f32::from(steps)),
            ),
            (edge, 0.0, level),
            (edge, -self.width, level),
        ]
    }
}

/// A step where it goes over an arch: cut where the arch begins and ends,
/// open below over it.
fn over(slab: &Slab, arch: UnderArch) -> Vec<Slab> {
    let (low, high) = slab.x;
    let mut cuts = vec![low];
    cuts.extend(
        [arch.from, arch.to]
            .into_iter()
            .filter(|cut| (low + 0.01..high - 0.01).contains(cut)),
    );
    cuts.push(high);
    cuts.sort_by(f32::total_cmp);
    cuts.windows(2)
        .map(|piece| {
            let ends = (
                arch.open_at(piece[0].max(arch.from)),
                arch.open_at(piece[1].min(arch.to)),
            );
            let inside = piece[0] >= arch.from - 0.01 && piece[1] <= arch.to + 0.01;
            Slab {
                x: (piece[0], piece[1]),
                under: match ends {
                    (Some(a), Some(b)) if inside => Some(a.min(b)),
                    _ => None,
                },
                ..*slab
            }
        })
        .collect()
}

impl Climb {
    /// The stretches of the parapet: from where to where its line runs, and
    /// which way the steps are from it, along the wall and into the building.
    pub fn parapet(&self) -> impl Iterator<Item = Stretch> + '_ {
        self.line.windows(2).filter_map(|pair| {
            let (from, to) = (pair[0], pair[1]);
            let long = Vec2::new(to.0 - from.0, to.1 - from.1).length();
            (long > 1e-3).then(|| {
                let ahead = ((to.0 - from.0) / long, (to.1 - from.1) / long);
                (from, to, (-ahead.1 * self.way, ahead.0 * self.way))
            })
        })
    }

    /// A stretch of the parapet cut where the arch under the upper flight
    /// begins and ends, and whether each piece is over it.
    pub fn over_the_arch(&self, stretch: Stretch) -> Vec<(Stretch, bool)> {
        let (from, to, inwards) = stretch;
        let run = to.0 - from.0;
        let Some(arch) = self.arch.filter(|_| run.abs() > 1e-3) else {
            return vec![(stretch, false)];
        };
        let mut shares = vec![0.0];
        let cuts = [arch.from, arch.to].map(|x| (x - from.0) / run);
        shares.extend(cuts.into_iter().filter(|share| (0.0..1.0).contains(share)));
        shares.push(1.0);
        shares.sort_by(f32::total_cmp);
        let at = |share: f32| -> Turn {
            (
                from.0 + run * share,
                from.1 + (to.1 - from.1) * share,
                from.2 + (to.2 - from.2) * share,
            )
        };
        shares
            .windows(2)
            .filter(|pair| pair[1] - pair[0] > 1e-4)
            .map(|pair| {
                let middle = from.0 + run * f32::midpoint(pair[0], pair[1]);
                let over = arch.open_at(middle).is_some();
                ((at(pair[0]), at(pair[1]), inwards), over)
            })
            .collect()
    }

    /// The pier at the foot of the parapet, before the first step: from
    /// where to where along the wall and into the building, and its top (its
    /// cap apart).
    pub fn pier(&self) -> Option<Slab> {
        let (foot, next, inwards) = self.parapet().next()?;
        let long = Vec2::new(next.0 - foot.0, next.1 - foot.1).length();
        let ahead = ((next.0 - foot.0) / long, (next.1 - foot.1) / long);
        let corner = |on: f32, by: f32| {
            (
                foot.0 + ahead.0 * on + inwards.0 * by,
                foot.1 + ahead.1 * on + inwards.1 * by,
            )
        };
        // A little outside its line and a little inside it.
        let (long, wide, high) = PIER;
        let out = (wide - PARAPET.1) * 0.5;
        let (a, b) = (corner(-long, -out), corner(0.0, wide - out));
        Some(Slab {
            x: ordered(a.0, b.0),
            z: ordered(a.1, b.1),
            top: self.foot + high,
            under: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::front::Trim;

    /// A stair like that of the Arengo: ten steps along the front to a landing at
    /// the corner, twenty along the flank.
    fn stair() -> Flight {
        Flight {
            from: 0.0,
            to: 11.9,
            top: 5.2,
            width: 3.1,
            corner: Some(CornerFlight {
                run: 3.3,
                top: 1.7,
                width: 2.8,
            }),
            trim: Trim::default(),
        }
    }

    #[test]
    fn a_stair_that_turns_climbs_step_by_step_and_its_parapet_goes_with_it() {
        let climb = stair().climb(1.0, &|_, _| 0.0).expect("a stair");
        let mut tops: Vec<f32> = climb.slabs.iter().map(|slab| slab.top).collect();
        tops.sort_by(f32::total_cmp);
        assert_eq!(tops.len(), 30);
        assert!((tops[29] - 6.2).abs() < 1e-5);
        // From the floor of the portico no step is higher than a riser.
        let mut feet = 1.0;
        for top in tops {
            assert!((0.1..=RISER + 1e-4).contains(&(top - feet)), "{feet} {top}");
            feet = top;
        }
        // The line turns the corner once and rises from the floor to the top.
        assert_eq!(climb.line.len(), 6);
        assert!((climb.line[0].2 - 1.34).abs() < 1e-5, "two risers up");
        assert!((climb.line[5].2 - 6.2).abs() < 1e-5);
        // The steps are inside it: towards the front, then towards the wall.
        let sides: Vec<(f32, f32)> = climb.parapet().map(|(_, _, inwards)| inwards).collect();
        assert_eq!(sides.first(), Some(&(1.0, 0.0)));
        assert_eq!(sides.last(), Some(&(0.0, 1.0)));
        // The pier stands before the first step, astride the line.
        let Slab { x, z, top, .. } = climb.pier().expect("its pier");
        assert!(x.0 < climb.line[0].0 && x.1 > climb.line[0].0);
        assert!((z.0 - 3.3).abs() < 1e-5 && (z.1 - 3.96).abs() < 1e-5);
        assert!((top - 2.47).abs() < 1e-5);
    }

    #[test]
    fn a_plain_flight_starts_from_the_ground_at_its_foot() {
        let plain = Flight {
            corner: None,
            ..stair()
        };
        let climb = plain.climb(1.0, &|x, _| 0.5 + x).expect("a stair");
        assert_eq!(climb.line[0], (0.0, -3.1, 0.5));
        assert_eq!(climb.line.len(), 3);
        // Nothing to climb where the ground is already higher.
        assert_eq!(plain.climb(1.0, &|_, _| 9.0), None);
    }

    #[test]
    fn over_an_arch_the_steps_are_open_below_and_nowhere_else() {
        let arch = UnderArch {
            from: 2.0,
            to: 8.4,
            crown: 3.0,
            at: 7.8,
            radius: 6.8,
        };
        let carried = Flight {
            trim: Trim {
                arch: Some(arch),
                ..Trim::default()
            },
            ..stair()
        };
        let climb = carried.climb(1.0, &|_, _| 0.0).expect("a stair");
        let plain = stair().climb(1.0, &|_, _| 0.0).expect("a stair");
        // Cut at the two ends of the arch, and otherwise the same steps.
        assert_eq!(climb.slabs.len(), plain.slabs.len() + 2);
        for slab in &climb.slabs {
            let middle = f32::midpoint(slab.x.0, slab.x.1);
            let open = arch.open_at(middle);
            assert_eq!(
                slab.under.is_some(),
                open.is_some() && slab.z.1 <= 0.0,
                "{slab:?}"
            );
            if let (Some(under), Some(open)) = (slab.under, open) {
                assert!(
                    under <= open + 1.0 && under > open + 1.0 - 0.4,
                    "{under} {open}"
                );
                assert!(under < slab.top - 0.2);
            }
        }
    }
}
