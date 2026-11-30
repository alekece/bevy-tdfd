//! Numbers that temporary effects can change.
//!
//! A [`Stat<S>`] keeps its base value and the value systems read. A modifier is an entity pointing
//! at the stat's owner with [`ModifierOf`], carrying a [`Multiplier<S>`], a [`ModifierKey`] and
//! usually a `Lifetime`. [`StatPlugin<S>`] recomputes the value when a multiplier comes or goes, so
//! no system polls modifiers. The mechanic that reads a stat owns its marker type `S` and
//! registers its `StatPlugin`.

use std::marker::PhantomData;

use bevy::prelude::*;

/// A number of kind `S`: its base value times every live multiplier on the same entity.
#[derive(Component)]
pub struct Stat<S: Send + Sync + 'static> {
    base: f32,
    value: f32,
    marker: PhantomData<fn() -> S>,
}

impl<S: Send + Sync + 'static> Stat<S> {
    /// A stat without modifiers.
    pub fn new(base: f32) -> Self {
        Self {
            base,
            value: base,
            marker: PhantomData,
        }
    }

    /// The value without modifiers.
    pub fn base(&self) -> f32 {
        self.base
    }

    /// The value with every modifier applied.
    pub fn value(&self) -> f32 {
        self.value
    }

    /// Sets the value to the base times every factor of the live multipliers.
    pub fn recompute(&mut self, factors: impl Iterator<Item = f32>) {
        self.value = self.base * factors.product::<f32>();
    }
}

/// Marks a modifier entity as changing the stats of the target entity.
#[derive(Component, Debug, PartialEq, Eq)]
#[relationship(relationship_target = Modifiers)]
pub struct ModifierOf(pub Entity);

/// The modifiers of an entity; they despawn with it.
#[derive(Component, Debug, Default)]
#[relationship_target(relationship = ModifierOf, linked_spawn)]
pub struct Modifiers(Vec<Entity>);

/// Multiplies the target's [`Stat<S>`].
#[derive(Component)]
pub struct Multiplier<S: Send + Sync + 'static> {
    factor: f32,
    marker: PhantomData<fn() -> S>,
}

impl<S: Send + Sync + 'static> Multiplier<S> {
    /// A modifier multiplying the stat by `factor`.
    pub fn new(factor: f32) -> Self {
        Self {
            factor,
            marker: PhantomData,
        }
    }
}

/// Identifies where a modifier comes from: a new modifier replaces the one with the same key on the
/// same target, so repeating an effect refreshes it instead of stacking.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct ModifierKey(pub String);

/// Keeps every [`Stat<S>`] equal to its base times its live multipliers.
pub struct StatPlugin<S>(PhantomData<fn() -> S>);

impl<S> Default for StatPlugin<S> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<S: Send + Sync + 'static> Plugin for StatPlugin<S> {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<ModifierPlugin>() {
            app.add_plugins(ModifierPlugin);
        }

        app.add_observer(add_multiplier::<S>)
            .add_observer(remove_multiplier::<S>);
    }
}

/// Replaces modifiers that share a key; added once by the first [`StatPlugin`].
struct ModifierPlugin;

impl Plugin for ModifierPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(replace_same_key);
    }
}

fn add_multiplier<S: Send + Sync + 'static>(
    added: On<Add<Multiplier<S>>>,
    modifiers: Query<(Entity, &ModifierOf, &Multiplier<S>)>,
    mut stats: Query<&mut Stat<S>>,
) {
    let Ok((_, &ModifierOf(target), _)) = modifiers.get(added.entity) else {
        return;
    };
    let Ok(mut stat) = stats.get_mut(target) else {
        return;
    };

    stat.recompute(
        modifiers
            .iter()
            .filter(|(_, source, _)| source.0 == target)
            .map(|(_, _, multiplier)| multiplier.factor),
    );
}

/// Runs before the multiplier is removed, so the departing modifier is left out by hand. It reads
/// the modifiers' own `ModifierOf` instead of the target's [`Modifiers`], which Bevy updates later.
fn remove_multiplier<S: Send + Sync + 'static>(
    removed: On<Remove<Multiplier<S>>>,
    modifiers: Query<(Entity, &ModifierOf, &Multiplier<S>)>,
    mut stats: Query<&mut Stat<S>>,
) {
    let Ok((_, &ModifierOf(target), _)) = modifiers.get(removed.entity) else {
        return;
    };
    let Ok(mut stat) = stats.get_mut(target) else {
        return;
    };

    stat.recompute(
        modifiers
            .iter()
            .filter(|&(entity, source, _)| source.0 == target && entity != removed.entity)
            .map(|(_, _, multiplier)| multiplier.factor),
    );
}

fn replace_same_key(
    added: On<Add<ModifierKey>>,
    modifiers: Query<(Entity, &ModifierOf, &ModifierKey)>,
    mut commands: Commands,
) {
    let Ok((_, source, key)) = modifiers.get(added.entity) else {
        return;
    };

    for (sibling, sibling_source, sibling_key) in &modifiers {
        if sibling != added.entity && sibling_source == source && sibling_key == key {
            commands.entity(sibling).try_despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::mechanics::timer::{Lifetime, LifetimePlugin};
    use crate::testing::TestApp;

    struct Power;

    fn app() -> App {
        let mut app = App::headless();
        app.add_plugins((StatPlugin::<Power>::default(), LifetimePlugin));

        app
    }

    fn modify(app: &mut App, target: Entity, key: &str, factor: f32) -> Entity {
        app.world_mut()
            .spawn((
                ModifierOf(target),
                ModifierKey(key.into()),
                Multiplier::<Power>::new(factor),
            ))
            .id()
    }

    fn power(app: &App, entity: Entity) -> f32 {
        app.world().get::<Stat<Power>>(entity).unwrap().value()
    }

    #[test]
    fn multipliers_multiply_the_base() {
        let mut app = app();
        let target = app.world_mut().spawn(Stat::<Power>::new(2.0)).id();

        modify(&mut app, target, "a", 3.0);
        modify(&mut app, target, "b", 0.5);

        assert_eq!(power(&app, target), 3.0);
        assert_eq!(app.world().get::<Stat<Power>>(target).unwrap().base(), 2.0);
    }

    #[test]
    fn removing_one_modifier_keeps_the_other() {
        let mut app = app();
        let target = app.world_mut().spawn(Stat::<Power>::new(2.0)).id();
        let first = modify(&mut app, target, "a", 3.0);
        modify(&mut app, target, "b", 5.0);

        app.world_mut().despawn(first);

        assert_eq!(power(&app, target), 10.0);
    }

    #[test]
    fn modifier_expires_with_its_lifetime() {
        let mut app = app();
        let target = app.world_mut().spawn(Stat::<Power>::new(1.0)).id();
        let modifier = modify(&mut app, target, "a", 3.0);
        app.world_mut()
            .entity_mut(modifier)
            .insert(Lifetime::new(Duration::from_secs(1)));

        app.advance_by(Duration::from_millis(900));

        assert_eq!(power(&app, target), 3.0);

        app.advance_by(Duration::from_millis(200));

        assert_eq!(power(&app, target), 1.0);
    }

    #[test]
    fn same_key_refreshes_instead_of_stacking() {
        let mut app = app();
        let target = app.world_mut().spawn(Stat::<Power>::new(1.0)).id();
        let old = modify(&mut app, target, "eat", 3.0);

        let new = modify(&mut app, target, "eat", 3.0);
        app.update();

        assert_eq!(power(&app, target), 3.0);
        assert!(app.world().get_entity(old).is_err());
        assert!(app.world().get_entity(new).is_ok());
    }

    #[test]
    fn modifiers_die_with_their_target() {
        let mut app = app();
        let target = app.world_mut().spawn(Stat::<Power>::new(1.0)).id();
        let modifier = modify(&mut app, target, "a", 3.0);

        app.world_mut().despawn(target);

        assert!(app.world().get_entity(modifier).is_err());
    }
}
