//! Map layout: the path, planting beds, spawner, crystal and peddler.
//!
//! Owns the [`MapLayout`] section of the level and the peddler's [`PeddlerTrade`]. When a level
//! starts, spawns the path, soil, spawner, the crystal (tagged `crystal`, with [`Health`]) and
//! the peddler with its [`Trade`], and shares the path with movement through [`PathWaypoints`].

use bevy::math::DVec2;
use bevy::prelude::*;
use serde::Deserialize;

use crate::beds::{Bed, PlantedArea};
use crate::game::GameState;
use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::mechanics::health::Health;
use crate::mechanics::movement::{GroundPosition, PathWaypoints};
use crate::mechanics::targeting::Tags;
use crate::mechanics::trade::Trade;

const CRYSTAL_TAG: &str = "crystal";
const PATH_WIDTH: f32 = 0.8;
const PATH_COLOR: Color = Color::srgb(0.72, 0.6, 0.42);
const SOIL_COLOR: Color = Color::srgb(0.4, 0.26, 0.15);
const SPAWNER_COLOR: Color = Color::srgb(0.2, 0.15, 0.1);
const CRYSTAL_COLOR: Color = Color::srgb(0.35, 0.65, 1.0);
/// The peddler's body color; shipments derive his hover and away looks from it.
pub const PEDDLER_COLOR: Color = Color::srgb(0.55, 0.35, 0.7);

/// Where things are on the map. Positions are on the ground plane, in world units.
#[derive(Resource, Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapLayout {
    /// Crystal health before it breaks.
    pub crystal_health: f32,
    pub path: MonsterPath,
    pub beds: Vec<Bed>,
    pub peddler: Vec2,
    pub farmer_start: Vec2,
    pub rabbit_home: Vec2,
}

impl MapLayout {
    /// The area available for the automatic first planting order, before any crop exists.
    pub fn opening_site(&self, footprint: UVec2) -> Option<PlantedArea> {
        let bed = self.beds.first()?;
        let site = bed.candidate(bed.origin.as_vec2(), footprint, &self.path)?;

        site.fits.then_some(site.area)
    }
}

impl Validate for MapLayout {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.crystal_health
            .positive(&format!("{field}.crystal_health"))?;

        for (index, waypoint) in self.path.waypoints().iter().enumerate() {
            waypoint.finite(&format!("{field}.path[{index}]"))?;
        }

        for (index, bed) in self.beds.iter().enumerate() {
            let field = format!("{field}.beds[{index}]");
            bed.validate(&field)?;

            if self.beds[..index]
                .iter()
                .any(|other| !bed.bounds().intersect(other.bounds()).is_empty())
            {
                return Err(LevelError::OverlappingBeds { field });
            }
        }

        self.peddler.finite(&format!("{field}.peddler"))?;
        self.farmer_start.finite(&format!("{field}.farmer_start"))?;
        self.rabbit_home.finite(&format!("{field}.rabbit_home"))
    }
}

/// The route enemies walk, from the spawner to the crystal. Always has at least two waypoints.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "Vec<Vec2>")]
pub struct MonsterPath(Vec<Vec2>);

impl MonsterPath {
    /// Where enemies appear.
    pub fn spawner(&self) -> Vec2 {
        self.0[0]
    }

    /// Where the crystal stands, at the end of the path.
    pub fn crystal(&self) -> Vec2 {
        self.0[self.0.len() - 1]
    }

    /// Every waypoint, from the spawner to the crystal.
    pub fn waypoints(&self) -> &[Vec2] {
        &self.0
    }

    /// Does the rectangle overlap a lane strip, including its square end caps?
    pub fn crosses(&self, area: Rect) -> bool {
        self.0.windows(2).any(|segment| {
            let (start, end) = (segment[0], segment[1]);
            let half_width = PATH_WIDTH * 0.5;

            if start.x == end.x || start.y == end.y {
                let lane = Rect::from_corners(start, end).inflate(half_width);

                return !area.intersect(lane).is_empty();
            }

            let (start, end) = (start.as_dvec2(), end.as_dvec2());
            let (min, max) = (area.min.as_dvec2(), area.max.as_dvec2());
            let segment = end - start;
            let length = segment.length();
            let half_width = f64::from(half_width);
            // Project the square end cap onto the soil's two world axes.
            let outset = half_width * (segment.x.abs() + segment.y.abs()) / length;

            if min.cmpge(start.max(end) + outset).any() || max.cmple(start.min(end) - outset).any()
            {
                return false;
            }

            // Then project the extreme soil corners onto the lane's own axes. Keep the axes
            // unnormalized so exact corner contact isn't rounded into a crossing.
            let cap = half_width * length;

            [segment, segment.perp()].into_iter().all(|axis| {
                let positive = axis.cmpge(DVec2::ZERO);
                let near = DVec2::select(positive, min, max);
                let far = DVec2::select(positive, max, min);

                (near - end).dot(axis) < cap && (far - start).dot(axis) > -cap
            })
        })
    }

    /// Distance from a point to the nearest path segment.
    #[cfg(test)]
    pub fn distance_to(&self, point: Vec2) -> f32 {
        self.0
            .windows(2)
            .map(|segment| {
                let (start, end) = (segment[0], segment[1]);
                let direction = end - start;
                let length_squared = direction.length_squared();

                if length_squared == 0.0 {
                    return point.distance(start);
                }

                let along = ((point - start).dot(direction) / length_squared).clamp(0.0, 1.0);

                point.distance(start + direction * along)
            })
            .fold(f32::INFINITY, f32::min)
    }
}

impl TryFrom<Vec<Vec2>> for MonsterPath {
    type Error = &'static str;

    fn try_from(waypoints: Vec<Vec2>) -> Result<Self, Self::Error> {
        if waypoints.len() < 2 {
            return Err("map.path needs a spawner and a crystal waypoint");
        }

        Ok(Self(waypoints))
    }
}

/// Where enemies appear.
#[derive(Component, Debug)]
pub struct Spawner;

/// The crystal enemies try to destroy.
#[derive(Component, Debug)]
pub struct Crystal;

/// The peddler who buys crops and recruits defenders.
#[derive(Component, Debug)]
pub struct Peddler;

/// What the peddler of the running level buys and sells, copied from the level.
#[derive(Resource, Debug, Clone, Default)]
pub struct PeddlerTrade(pub Trade);

/// Spawns the map when a level starts.
pub struct MapPlugin;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PeddlerTrade>()
            .add_systems(OnEnter(GameState::InLevel), spawn_map);
    }
}

fn spawn_map(
    mut commands: Commands,
    layout: Res<MapLayout>,
    trade: Res<PeddlerTrade>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(PathWaypoints(layout.path.waypoints().to_vec()));

    let path_material = materials.add(PATH_COLOR);

    for segment in layout.path.waypoints().windows(2) {
        let (start, end) = (segment[0].on_ground(), segment[1].on_ground());
        let length = start.distance(end) + PATH_WIDTH;

        commands.spawn((
            Name::new("Path"),
            Mesh3d(meshes.add(Cuboid::new(PATH_WIDTH, 0.02, length))),
            MeshMaterial3d(path_material.clone()),
            Transform::from_translation(start.midpoint(end)).looking_at(end, Vec3::Y),
            DespawnOnExit(GameState::InLevel),
        ));
    }

    // Soil stays above the ground but below a lane crossing the bed.
    let soil_mesh = meshes.add(Cuboid::new(1.0, 0.012, 1.0));
    let soil_material = materials.add(SOIL_COLOR);

    for bed in &layout.beds {
        let bounds = bed.bounds();

        commands.spawn((
            Name::new("Planting bed"),
            Mesh3d(soil_mesh.clone()),
            MeshMaterial3d(soil_material.clone()),
            Transform::from_translation(bounds.center().on_ground()).with_scale(Vec3::new(
                bounds.width(),
                1.0,
                bounds.height(),
            )),
            DespawnOnExit(GameState::InLevel),
        ));
    }

    commands.spawn((
        Name::new("Spawner"),
        Spawner,
        Mesh3d(meshes.add(Cylinder::new(0.9, 0.1))),
        MeshMaterial3d(materials.add(SPAWNER_COLOR)),
        Transform::from_translation(layout.path.spawner().on_ground()),
        DespawnOnExit(GameState::InLevel),
    ));

    commands.spawn((
        Name::new("Crystal"),
        Crystal,
        Tags::new([CRYSTAL_TAG]),
        Mesh3d(meshes.add(Cuboid::from_length(0.9))),
        MeshMaterial3d(materials.add(CRYSTAL_COLOR)),
        Transform::from_translation(layout.path.crystal().on_ground() + Vec3::Y)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.6, 0.0, 0.6)),
        Health::new(layout.crystal_health),
        DespawnOnExit(GameState::InLevel),
    ));

    commands.spawn((
        Name::new("Peddler"),
        Peddler,
        trade.0.clone(),
        Mesh3d(meshes.add(Capsule3d::new(0.35, 0.8))),
        MeshMaterial3d(materials.add(PEDDLER_COLOR)),
        Transform::from_translation(layout.peddler.on_ground() + Vec3::Y * 0.75),
        DespawnOnExit(GameState::InLevel),
    ));
}

/// Map values shared by tests of plugins that need a layout.
#[cfg(test)]
pub mod testing {
    use super::*;

    /// A straight path from (-9, 0) to (9, 0) and no beds.
    pub fn layout() -> MapLayout {
        MapLayout {
            crystal_health: 100.0,
            path: MonsterPath::try_from(vec![Vec2::new(-9.0, 0.0), Vec2::new(9.0, 0.0)]).unwrap(),
            beds: vec![],
            peddler: Vec2::ZERO,
            farmer_start: Vec2::ZERO,
            rabbit_home: Vec2::ZERO,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_without_a_crystal_waypoint_is_rejected() {
        assert!(ron::from_str::<MonsterPath>("[(0.0, 0.0)]").is_err());
        assert!(ron::from_str::<MonsterPath>("[(0.0, 0.0), (1.0, 0.0)]").is_ok());
    }
}
