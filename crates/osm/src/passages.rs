//! Passages through buildings: gateways, arcades one walks along, covered
//! lanes.
//!
//! The map draws the building whole and the lane as a line through it
//! (`tunnel=building_passage`). Here the footprint is cut along the lane:
//! what is left on either side stays on the ground, and the strip over the
//! lane becomes a building of its own that begins above people's heads. The
//! domain lets one walk under a building that begins that high, and the
//! world draws its walls from there up.

use glam::Vec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::stroke::offset::StrokeOffset;
use i_overlay::mesh::float::style::{LineCap, LineJoin, StrokeStyle};
use rimini_domain::city::{Building, BuildingSpec, ElementId, ElementSource};
use rimini_domain::shape::Aabb;
use rimini_domain::whole::Whole;

use crate::volumes::{area, tidy};

/// A ring of points, and an outline with its holes, as `i_overlay` wants them.
type Ring = Vec<[f32; 2]>;
type Shape = Vec<Ring>;

/// How far beyond the ends of its line a passage is cut, in metres: the
/// Eaves lower than this over the foot of a piece are not believed, in
/// metres (see `Building::new`).
const LOWEST_WALL: f32 = 2.2;
/// line often stops at the wall, and the wall is what must go.
const BEYOND: f32 = 0.8;
/// A passage is cut no narrower and no wider than this, in metres.
const WIDTHS: (f32, f32) = (2.4, 6.0);
/// How high a passage is when the map does not say, in metres.
const HEADROOM: f32 = 3.0;
/// No passage is lower than this: one walks under what begins higher than
/// 2.4 m (`City::obstacles`).
const LOWEST: f32 = 2.5;
/// At least this much of the building must be left over a passage, in
/// metres: a shed lower than that is left closed.
const OVER: f32 = 2.2;
/// Pieces smaller than this, in m², are not buildings.
const SCRAP: f32 = 3.0;

/// The strip of ground a passage takes out of the buildings it goes through.
#[derive(Debug, Clone)]
pub(crate) struct Passage {
    strip: Vec<Shape>,
    bounds: Aabb,
    headroom: f32,
}

impl Passage {
    /// The passage along a line, so wide and so high (as high as passages
    /// usually are, if nobody measured). Nothing for a line that is no line.
    pub(crate) fn new(line: &[Vec2], width: f32, headroom: Option<f32>) -> Option<Self> {
        let (&first, &last) = (line.first()?, line.last()?);
        let mut path: Vec<Vec2> = line.to_vec();
        // A little longer at both ends.
        let (second, before_last) = (*line.get(1)?, *line.get(line.len().checked_sub(2)?)?);
        path[0] = first + (first - second).normalize_or_zero() * BEYOND;
        let end = path.len() - 1;
        path[end] = last + (last - before_last).normalize_or_zero() * BEYOND;
        let width = if width.is_finite() { width } else { WIDTHS.0 };
        let style = StrokeStyle::new(width.clamp(WIDTHS.0, WIDTHS.1))
            .line_join(LineJoin::Miter(0.35))
            .start_cap(LineCap::Butt)
            .end_cap(LineCap::Butt);
        let ring: Ring = path.iter().map(Vec2::to_array).collect();
        let strip: Vec<Shape> = ring.stroke(style, false);
        let bounds = Aabb::around(
            strip
                .iter()
                .flatten()
                .flatten()
                .map(|point| Vec2::from_array(*point)),
        )?;
        Some(Self {
            strip,
            bounds,
            headroom: headroom
                .filter(|height| height.is_finite())
                .unwrap_or(HEADROOM)
                .max(LOWEST),
        })
    }

    /// The same passage, and besides it these other pieces of ground (rings
    /// of points, either way round).
    pub(crate) fn and(mut self, more: &[Vec<Vec2>]) -> Self {
        let turns = |ring: &[[f32; 2]]| {
            let next = ring.iter().cycle().skip(1);
            let twice: f32 = ring
                .iter()
                .zip(next)
                .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
                .sum();
            twice > 0.0
        };
        // All the same way round as the strip: where two rings that go
        // opposite ways lie one on the other there would be a hole.
        let way = self
            .strip
            .first()
            .and_then(|shape| shape.first())
            .is_none_or(|ring| turns(ring));
        for ring in more {
            let mut ring: Ring = ring.iter().map(Vec2::to_array).collect();
            if turns(&ring) != way {
                ring.reverse();
            }
            self.strip.push(vec![ring]);
        }
        let points = self.strip.iter().flatten().flatten();
        if let Some(bounds) = Aabb::around(points.map(|point| Vec2::from_array(*point))) {
            self.bounds = bounds;
        }
        self
    }
}

/// The id of a piece of a building cut by a passage: nothing of the map has
/// it, no body, and (to one chance in billions of billions) no other piece.
fn piece_id(building: ElementId, index: usize) -> ElementId {
    /// Bits 59 to 61: bodies have the highest and two more that say whose
    /// they are, never all three.
    const PIECE: u64 = 0b111 << 59;
    // The bits of the id of the building and of the place of the piece,
    // stirred: the same piece, the same id.
    let mut mixed = building.0 ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^= mixed >> 31;
    ElementId::of(ElementSource::Derived, PIECE | (mixed & ((1 << 59) - 1)))
}

/// A building as the passages that go through it leave it: its pieces on
/// the ground, and those over the passages, which begin above the heads of
/// who walks there. All of one height, one finish and one colour: it is
/// still one building. The building itself, alone, if no passage touches it
/// or if it is too low to leave anything over one.
pub(crate) fn pierced(spec: BuildingSpec, passages: &[Passage]) -> Vec<BuildingSpec> {
    let Some(bounds) = Aabb::around(spec.outline.iter().copied()) else {
        return vec![spec];
    };
    let through: Vec<&Passage> = passages
        .iter()
        .filter(|passage| passage.bounds.overlaps(&bounds))
        .collect();
    if through.is_empty() {
        return vec![spec];
    }
    let Ok(whole) = Building::new(spec.clone()) else {
        return vec![spec];
    };
    let headroom = through
        .iter()
        .map(|passage| passage.headroom)
        .fold(f32::INFINITY, f32::min);
    let lifted = (whole.base() + headroom).max(whole.base());
    if whole.eaves() - lifted < OVER {
        return vec![spec];
    }

    let footprint: Shape = std::iter::once(whole.outline().points().to_vec())
        .chain(whole.courtyards().iter().map(|yard| {
            let mut ring = yard.points().to_vec();
            ring.reverse();
            ring
        }))
        .map(|ring| ring.iter().map(Vec2::to_array).collect())
        .collect();
    let footprint = vec![footprint];
    let strips: Vec<Shape> = through
        .iter()
        .flat_map(|passage| passage.strip.iter().cloned())
        .collect();
    let over = footprint.overlay(&strips, OverlayRule::Intersect, FillRule::NonZero);
    let beside = footprint.overlay(&strips, OverlayRule::Difference, FillRule::NonZero);

    // One building still: what the whole would have been, every piece is.
    let rise = spec
        .height
        .map_or(1.5, |height| (height - whole.eaves()).max(0.0));
    let piece = |shape: &Shape, index: usize, base: f32| -> Option<BuildingSpec> {
        let mut rings = shape.iter().map(|ring| tidy(ring));
        let outline = rings.next()?;
        let yards: Vec<Vec<Vec2>> = rings.filter(|yard| yard.len() >= 3).collect();
        let size = area(&outline) - yards.iter().map(|yard| area(yard)).sum::<f32>();
        if outline.len() < 3 || size < SCRAP {
            return None;
        }
        let mut piece = BuildingSpec::new(piece_id(spec.id, index), outline, spec.kind);
        piece.courtyards = yards;
        piece.name.clone_from(&spec.name);
        piece.height = Some(whole.eaves() + rise);
        // Every piece is as high as the whole, and under its one roof; one
        // that begins just under the eaves has only the rise to go by.
        piece.eaves = Some(whole.eaves());
        piece.roof_height = if whole.eaves() > base + LOWEST_WALL {
            spec.roof_height
        } else {
            Some(rise)
        };
        piece.base = base;
        // Floors are counted from the ground: over a passage there are fewer.
        piece.levels = if base > whole.base() {
            None
        } else {
            spec.levels
        };
        piece.roof = spec.roof;
        piece.roof_survey = spec.roof_survey;
        piece.finish = Some(whole.finish());
        piece.wall_colour = Some(whole.wall_colour());
        piece.roof_colour = spec.roof_colour;
        // Over a lane or beside it, it is still the house somebody described.
        piece.lot = spec.lot;
        // And all the pieces are drawn as that one house, or row of houses.
        piece.part_of =
            Some(Whole::new(spec.id, whole.outline().clone()).around(whole.courtyards()));
        Some(piece)
    };
    let on_the_ground = beside.iter().map(|shape| (shape, whole.base()));
    let raised = over.iter().map(|shape| (shape, lifted));
    let pieces: Vec<BuildingSpec> = on_the_ground
        .chain(raised)
        .enumerate()
        .filter_map(|(index, (shape, base))| piece(shape, index, base))
        .collect();
    // A passage that only brushes the building takes nothing out of it.
    let opened = pieces.iter().any(|piece| piece.base > whole.base());
    if opened { pieces } else { vec![spec] }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::BuildingKind;

    use super::*;

    /// A house twenty metres long and ten deep, around the origin, ten high.
    fn house() -> BuildingSpec {
        let outline = [(-10.0, -5.0), (10.0, -5.0), (10.0, 5.0), (-10.0, 5.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        let mut spec = BuildingSpec::new(
            ElementId::of(ElementSource::Way, 7),
            outline,
            BuildingKind::House,
        );
        spec.height = Some(10.0);
        spec
    }

    /// A lane from the street in front of the house to the one behind it.
    fn lane(x: f32, headroom: Option<f32>) -> Passage {
        Passage::new(&[Vec2::new(x, -5.0), Vec2::new(x, 5.0)], 3.0, headroom).expect("a passage")
    }

    fn built(specs: Vec<BuildingSpec>) -> Vec<Building> {
        specs
            .into_iter()
            .map(|spec| Building::new(spec).expect("a building"))
            .collect()
    }

    #[test]
    fn a_passage_cuts_a_house_in_two_with_a_piece_over_the_lane() {
        let whole = Building::new(house()).expect("a building");
        let pieces = built(pierced(house(), &[lane(2.0, None)]));
        assert_eq!(pieces.len(), 3);
        // Two on the ground, of 105 and 65 m²; one of 30 that begins three
        // metres up, where one walks.
        let mut on_the_ground: Vec<f32> = pieces
            .iter()
            .filter(|piece| piece.base() == 0.0)
            .map(|piece| piece.outline().area())
            .collect();
        on_the_ground.sort_by(f32::total_cmp);
        assert!((on_the_ground[0] - 65.0).abs() < 0.5 && (on_the_ground[1] - 105.0).abs() < 0.5);
        let over: Vec<&Building> = pieces.iter().filter(|piece| piece.base() > 0.0).collect();
        assert_eq!(over.len(), 1);
        assert!((over[0].outline().area() - 30.0).abs() < 0.5);
        assert!((over[0].base() - HEADROOM).abs() < 1e-6);
        assert!(over[0].covers(Vec2::new(2.0, 0.0)));
        // One building still: one height, one finish, one colour; and each
        // piece with an id of its own, none the id of the house.
        let mut ids = vec![whole.id()];
        for piece in &pieces {
            assert!((piece.eaves() - whole.eaves()).abs() < 1e-4);
            assert_eq!(
                (piece.finish(), piece.wall_colour()),
                (whole.finish(), whole.wall_colour())
            );
            assert!(!ids.contains(&piece.id()));
            ids.push(piece.id());
        }
        // The same house, the same pieces.
        assert_eq!(pieces, built(pierced(house(), &[lane(2.0, None)])));
    }

    #[test]
    fn a_passage_is_as_high_as_the_map_says_but_never_too_low_to_walk() {
        let height = |headroom| {
            built(pierced(house(), &[lane(0.0, headroom)]))
                .iter()
                .map(Building::base)
                .fold(0.0, f32::max)
        };
        assert!((height(Some(4.2)) - 4.2).abs() < 1e-6);
        assert!((height(Some(1.9)) - LOWEST).abs() < 1e-6);
        assert!((height(Some(f32::NAN)) - HEADROOM).abs() < 1e-6);
    }

    #[test]
    fn what_a_passage_does_not_go_through_stays_whole() {
        // A lane beside the house, and one that only brushes its corner.
        for passage in [lane(40.0, None), lane(11.4, None)] {
            assert_eq!(pierced(house(), &[passage]), vec![house()]);
        }
        // A shed too low to leave anything over a passage.
        let mut shed = house();
        shed.height = Some(3.5);
        assert_eq!(pierced(shed.clone(), &[lane(0.0, None)]), vec![shed]);
        // No passages at all.
        assert_eq!(pierced(house(), &[]), vec![house()]);
        assert!(Passage::new(&[Vec2::ZERO], 3.0, None).is_none());
    }

    #[test]
    fn a_gateway_into_a_courtyard_opens_one_wing_only() {
        // A palace around a courtyard, entered from the south.
        let mut palace = house();
        palace.outline = [(-15.0, -15.0), (15.0, -15.0), (15.0, 15.0), (-15.0, 15.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        palace.courtyards = vec![
            [(-8.0, -8.0), (8.0, -8.0), (8.0, 8.0), (-8.0, 8.0)]
                .map(|(x, y)| Vec2::new(x, y))
                .to_vec(),
        ];
        let gateway = Passage::new(&[Vec2::new(0.0, -15.0), Vec2::new(0.0, -8.0)], 3.0, None)
            .expect("a passage");
        let pieces = built(pierced(palace, &[gateway]));
        // The palace, open to the south, around its courtyard; and the room
        // over the gateway.
        assert_eq!(pieces.len(), 2);
        let over = pieces
            .iter()
            .find(|piece| piece.base() > 0.0)
            .expect("over the gateway");
        assert!((over.outline().area() - 21.0).abs() < 0.5);
        let rest = pieces
            .iter()
            .find(|piece| piece.base() == 0.0)
            .expect("the palace");
        assert!(!rest.covers(Vec2::new(0.0, -11.0)) && !rest.covers(Vec2::ZERO));
        assert!(rest.covers(Vec2::new(0.0, 11.0)) && rest.covers(Vec2::new(-11.0, -11.0)));
    }
}
