use bevy::prelude::*;
use bevy_tdfd::GamePlugins;

fn main() -> AppExit {
    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Top Dungeon Farmer Defense".into(),
                    ..default()
                }),
                ..default()
            }),
            GamePlugins,
        ))
        .run()
}
