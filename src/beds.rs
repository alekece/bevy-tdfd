//! Plantable soil and its occupied cells. The map owns the beds, and each live crop owns the
//! [`PlantedArea`] it occupies. The farmer and cursor preview consult the same [`PlantingSites`].

mod preview;

use bevy::ecs::system::SystemParam;
use bevy::math::DVec2;
use bevy::prelude::*;
use serde::Deserialize;

pub use self::preview::BedPreviewPlugin;
use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::map::{MapLayout, MonsterPath};
use crate::stage::FIELD_HALF_SIZE;

/// Rectangular soil. `origin` is its minimum (x, z) corner; each cell is one world unit square.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bed {
    pub origin: DVec2,
    pub columns: u16,
    pub rows: u16,
}

impl Bed {
    // Round to the world's precision once, after adding the cell offset to the authored corner.
    fn edge(&self, cell: Vec2) -> Vec2 {
        (self.origin + cell.as_dvec2()).as_vec2()
    }

    pub fn bounds(&self) -> Rect {
        Rect::from_corners(
            self.origin.as_vec2(),
            self.edge(Vec2::new(self.columns.into(), self.rows.into())),
        )
    }

    /// The clicked cell anchors the minimum corner, even for an even-sized footprint.
    fn area_at(&self, point: Vec2, footprint: UVec2) -> Option<PlantedArea> {
        if !PlantedArea(self.bounds()).contains(point) {
            return None;
        }

        // Compare in world coordinates: subtracting a decimal origin can round a shared edge
        // into the previous cell even when the point is exactly on the displayed edge.
        let nearest_edge = (point - self.origin.as_vec2()).round();
        let below_edge = point.cmplt(self.edge(nearest_edge));
        let cell = nearest_edge - Vec2::select(below_edge, Vec2::ONE, Vec2::ZERO);
        let area = Rect::from_corners(self.edge(cell), self.edge(cell + footprint.as_vec2()));

        Some(PlantedArea(area))
    }

    pub fn candidate(
        &self,
        point: Vec2,
        footprint: UVec2,
        path: &MonsterPath,
    ) -> Option<Candidate> {
        let area = self.area_at(point, footprint)?;
        let fits = self.bounds().contains(area.0.max) && !path.crosses(area.0);

        Some(Candidate { area, fits })
    }
}

impl Validate for Bed {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.origin.as_vec2().finite(&format!("{field}.origin"))?;
        f32::from(self.columns).positive(&format!("{field}.columns"))?;
        f32::from(self.rows).positive(&format!("{field}.rows"))?;
        let bounds = self.bounds();

        if bounds.min.min_element() < -FIELD_HALF_SIZE || bounds.max.max_element() > FIELD_HALF_SIZE
        {
            return Err(LevelError::OutsideField {
                field: field.to_owned(),
            });
        }

        Ok(())
    }
}

/// The ground rectangle reserved for a planted crop, independent of its transform or mesh.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct PlantedArea(pub Rect);

impl PlantedArea {
    fn contains(self, point: Vec2) -> bool {
        point.cmpge(self.0.min).all() && point.cmplt(self.0.max).all()
    }

    fn overlaps(self, other: Self) -> bool {
        !self.0.intersect(other.0).is_empty()
    }

    /// Center of the first cell, suitable for looking up this footprint again.
    pub fn anchor(self) -> Vec2 {
        self.0.min + Vec2::splat(0.5)
    }
}

/// Snapped footprint, including rejected attempts so the player can see why a crop won't fit.
pub struct Candidate {
    pub area: PlantedArea,
    pub fits: bool,
}

/// Resolves placement against authored ground and the occupied footprints still on the field.
#[derive(SystemParam)]
pub struct PlantingSites<'w, 's> {
    layout: Res<'w, MapLayout>,
    occupied: Query<'w, 's, (Entity, &'static PlantedArea)>,
}

impl PlantingSites<'_, '_> {
    pub fn at(&self, point: Vec2, footprint: UVec2) -> Option<Candidate> {
        let mut candidate = self
            .layout
            .beds
            .iter()
            .find_map(|bed| bed.candidate(point, footprint, &self.layout.path))?;

        candidate.fits = candidate.fits
            && !self
                .occupied
                .iter()
                .any(|(_, occupied)| occupied.overlaps(candidate.area));

        Some(candidate)
    }

    pub fn occupant(&self, point: Vec2) -> Option<Entity> {
        self.occupied
            .iter()
            .find(|(_, area)| area.contains(point))
            .map(|(crop, _)| crop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_edge_of_fractionally_positioned_cells_belongs_to_the_next_cell() {
        let bed = Bed {
            origin: DVec2::new(0.1, 0.3),
            columns: 4,
            rows: 1,
        };
        let edge = Vec2::new(2.1, 0.4);
        let left = bed
            .area_at(Vec2::new(edge.x.next_down(), edge.y), UVec2::ONE)
            .unwrap();
        let right = bed.area_at(edge, UVec2::ONE).unwrap();

        assert_eq!(left.0.max.x, edge.x);
        assert_eq!(right.0.min.x, edge.x);
    }

    #[test]
    fn a_multicell_crop_snaps_from_the_clicked_cell_not_the_mesh_center() {
        let bed = Bed {
            origin: DVec2::new(-3.5, 1.0),
            columns: 3,
            rows: 2,
        };
        let footprint = UVec2::new(2, 1);
        let left = bed.area_at(Vec2::new(-3.45, 1.9), footprint).unwrap();
        let right = bed.area_at(Vec2::new(-1.5, 1.1), footprint).unwrap();

        assert_eq!(left.0, Rect::new(-3.5, 1.0, -1.5, 2.0));
        assert!(!left.contains(right.0.min));
        assert!(!left.overlaps(right));
        assert!(!bed.bounds().contains(right.0.max));
        assert!(bed.area_at(Vec2::new(-0.5, 2.0), footprint).is_none());
    }

    #[test]
    fn diagonal_lane_rejects_corner_and_end_cap_but_not_its_bounding_box() {
        let path = MonsterPath::try_from(vec![Vec2::ZERO, Vec2::splat(4.0)]).unwrap();

        assert!(path.crosses(Rect::new(1.0, 2.0, 2.0, 3.0)));
        assert!(path.crosses(Rect::new(4.2, 3.8, 5.2, 4.8)));
        assert!(!path.crosses(Rect::new(0.0, 2.0, 1.0, 3.0)));
        assert!(!path.crosses(Rect::new(4.8, 4.8, 5.8, 5.8)));
    }

    #[test]
    fn a_cell_touching_the_lane_edge_is_free_but_one_float_step_inside_is_not() {
        let path = MonsterPath::try_from(vec![Vec2::new(-2.0, 0.7), Vec2::new(2.0, 0.7)]).unwrap();
        let edge = 1.1_f32;

        assert!(!path.crosses(Rect::new(0.0, edge, 1.0, 2.1)));
        assert!(path.crosses(Rect::new(0.0, edge.next_down(), 1.0, 2.1)));
    }

    #[test]
    fn a_cell_corner_can_touch_a_diagonal_lane_without_crossing_it() {
        let end = Vec2::new(4.5, 6.0);
        let edge = 0.8_f32;

        for endpoints in [[Vec2::ZERO, end], [end, Vec2::ZERO]] {
            let path = MonsterPath::try_from(endpoints.to_vec()).unwrap();

            assert!(!path.crosses(Rect::new(edge, -0.6, 1.8, 0.4)));
            assert!(path.crosses(Rect::new(edge.next_down(), -0.6, 1.8, 0.4)));
        }
    }

    #[test]
    fn edge_to_edge_authored_beds_share_exactly_one_boundary() {
        let mut layout = crate::map::testing::layout();
        layout.beds = ron::from_str(
            "[(origin:(-1.8,2.0),columns:1,rows:1),(origin:(-0.8,2.0),columns:1,rows:1)]",
        )
        .unwrap();
        layout.validate("map").unwrap();
        let edge = Vec2::new(-0.8, 2.5);

        assert!(layout.beds[0].area_at(edge, UVec2::ONE).is_none());
        assert_eq!(
            layout.beds[1].area_at(edge, UVec2::ONE).unwrap().0.min.x,
            edge.x
        );
    }
}
