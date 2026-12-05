//! Heads-up display: the resources and controls the player needs while playing a level.
//!
//! Presentation only: reads the farmer's components, the crystal's health and the placement mode,
//! and never changes them.

use bevy::prelude::*;

use crate::content::Recipes;
use crate::farmer::{Farmer, SeedConfig};
use crate::game::{GameSet, GameState};
use crate::map::Crystal;
use crate::mechanics::health::Health;
use crate::mechanics::inventory::Inventory;
use crate::mechanics::mana::Mana;
use crate::mechanics::trade::Gold;
use crate::recruiting::Placement;

const CONTROLS: &str = "Right click: walk, plant or harvest  |  Shift + right click: remove crop  |  G: Growth Boost  |  E: eat  |  S or click peddler: sell  |  K + left click: hire  |  Esc: pause";

/// Widest share of the window a top-corner panel may take, so panels in opposite corners never meet.
pub const CORNER_PANEL_MAX_WIDTH: Val = Val::Percent(48.0);

/// The text showing the player's resources.
#[derive(Component, Debug)]
struct ResourcesText;

#[derive(Component, Debug)]
struct CrystalText;

#[derive(Component, Debug)]
struct PlacementText;

/// Shows resources and controls during a level.
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::InLevel), spawn_hud)
            .add_systems(Update, show_resources.in_set(GameSet::Presentation));
    }
}

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        Name::new("HUD"),
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            top: px(10),
            left: px(10),
            max_width: CORNER_PANEL_MAX_WIDTH,
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
        DespawnOnExit(GameState::InLevel),
        children![
            (
                ResourcesText,
                Pickable::IGNORE,
                Text::default(),
                TextFont::from_font_size(20.0)
            ),
            (
                CrystalText,
                Pickable::IGNORE,
                Text::default(),
                TextFont::from_font_size(16.0)
            ),
            (
                Text::new(CONTROLS),
                Pickable::IGNORE,
                TextFont::from_font_size(14.0)
            ),
            (
                PlacementText,
                Pickable::IGNORE,
                Text::default(),
                TextFont::from_font_size(14.0)
            ),
        ],
    ));
}

fn show_resources(
    seed: Res<SeedConfig>,
    recipes: Res<Recipes>,
    placement: Res<Placement>,
    farmer: Single<(&Gold, &Inventory, &Mana), With<Farmer>>,
    crystal: Query<&Health, With<Crystal>>,
    mut text: Single<
        &mut Text,
        (
            With<ResourcesText>,
            Without<CrystalText>,
            Without<PlacementText>,
        ),
    >,
    mut crystal_text: Single<
        &mut Text,
        (
            With<CrystalText>,
            Without<ResourcesText>,
            Without<PlacementText>,
        ),
    >,
    mut placement_text: Single<
        &mut Text,
        (
            With<PlacementText>,
            Without<ResourcesText>,
            Without<CrystalText>,
        ),
    >,
) {
    let (gold, inventory, mana) = *farmer;
    let crops = recipes
        .crops
        .keys()
        .map(|crop| format!("{} {}", crop.replace('_', " "), inventory.count(crop)))
        .collect::<Vec<_>>()
        .join("   ");

    text.0 = format!(
        "Gold {}   Seeds {}   {}   Mana {:.0}/{:.0}",
        gold.amount(),
        inventory.count(&seed.item),
        crops,
        mana.current(),
        mana.max(),
    );

    if let Ok(health) = crystal.single() {
        crystal_text.0 = format!("Warp Crystal {:.0}/{:.0}", health.current(), health.max());
    }

    placement_text.0 = match &*placement {
        Placement::Idle => String::new(),
        Placement::Placing { defender } => {
            format!("Choose a {} position", defender.replace('_', " "))
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestApp;

    #[test]
    fn hud_starts_without_conflicting_text_queries() {
        let mut app = App::level();

        app.add_plugins(HudPlugin)
            .insert_resource(SeedConfig {
                item: "a_seed".to_owned(),
                crop: "a".to_owned(),
            })
            .init_resource::<Recipes>()
            .init_resource::<Placement>();
        app.world_mut()
            .spawn((Farmer, Gold::new(0), Inventory::default(), Mana::full(10.0)));
        app.enter(GameState::InLevel);
        app.update();
    }
}
