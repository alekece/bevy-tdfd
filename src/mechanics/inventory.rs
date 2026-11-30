//! Inventories: items held by an entity.
//!
//! Owns [`Inventory`], a plain component on whoever holds items. It has no systems: plugins that
//! give, take or trade items call its methods.

use std::collections::BTreeMap;

use bevy::prelude::*;

/// Items held, by id, in a stable order.
#[derive(Component, Debug, Default, Clone, PartialEq, Eq)]
pub struct Inventory(BTreeMap<String, u32>);

impl Inventory {
    /// Adds `amount` of `item`.
    pub fn add(&mut self, item: &str, amount: u32) {
        if amount == 0 {
            return;
        }

        *self.0.entry(item.to_owned()).or_default() += amount;
    }

    /// Removes one `item` if there is any. Returns whether one was removed.
    pub fn take(&mut self, item: &str) -> bool {
        let Some(count) = self.0.get_mut(item) else {
            return false;
        };

        *count -= 1;

        if *count == 0 {
            self.0.remove(item);
        }

        true
    }

    /// How many `item` are held.
    pub fn count(&self, item: &str) -> u32 {
        self.0.get(item).copied().unwrap_or_default()
    }

    /// Removes every specified quantity or leaves the entire inventory unchanged.
    pub fn take_exact(&mut self, cargo: &BTreeMap<String, u32>) -> bool {
        if cargo.is_empty()
            || cargo
                .iter()
                .any(|(item, &n)| n == 0 || n > self.count(item))
        {
            return false;
        }

        for (item, quantity) in cargo {
            let remaining = self.count(item) - quantity;

            if remaining == 0 {
                self.0.remove(item);
            } else {
                self.0.insert(item.clone(), remaining);
            }
        }

        true
    }

    /// Every held item and its count, in item order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, u32)> {
        self.0.iter().map(|(item, count)| (item.as_str(), *count))
    }

    /// Removes every item `keep` returns false for.
    pub fn retain(&mut self, mut keep: impl FnMut(&str, u32) -> bool) {
        self.0.retain(|item, count| keep(item, *count));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn take_exact_removes_only_selected_goods() {
        let mut inventory = Inventory::default();
        inventory.add("a", 3);
        inventory.add("b", 1);
        inventory.add("c", 4);

        assert!(inventory.take_exact(&BTreeMap::from([("a".into(), 2), ("b".into(), 1)])));
        assert_eq!(inventory.iter().collect::<Vec<_>>(), [("a", 1), ("c", 4)]);
    }

    #[test]
    fn take_exact_rejects_without_partial_removal() {
        let mut inventory = Inventory::default();
        inventory.add("a", 2);
        inventory.add("b", 1);
        let before = inventory.clone();

        assert!(!inventory.take_exact(&BTreeMap::from([("a".into(), 2), ("b".into(), 2)])));
        assert_eq!(inventory, before);
    }

    #[test]
    fn taking_the_last_item_removes_it() {
        let mut inventory = Inventory::default();
        inventory.add("a", 1);
        inventory.add("b", 0);

        assert!(inventory.take("a"));
        assert!(!inventory.take("a"));
        assert_eq!(inventory.count("a"), 0);
        assert_eq!(inventory.iter().count(), 0);
    }
}
