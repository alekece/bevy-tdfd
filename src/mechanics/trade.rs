//! Trade: gold and selling items to a trader.
//!
//! Owns [`Gold`], the [`Trade`] prices a trader entity carries and the [`Sell`] event: the trader
//! buys every item it lists from the seller's inventory and pays into the seller's [`Gold`].
//! Depends on the inventory mechanic's [`Inventory`].

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::Deserialize;

use crate::mechanics::inventory::Inventory;

/// Gold held by an entity.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Gold(u32);

impl Gold {
    /// A purse holding `amount`.
    pub fn new(amount: u32) -> Self {
        Self(amount)
    }

    /// The gold held.
    pub fn amount(&self) -> u32 {
        self.0
    }

    /// Spends `cost` if there is enough gold. Returns whether it was spent.
    pub fn try_spend(&mut self, cost: u32) -> bool {
        let Some(amount) = self.0.checked_sub(cost) else {
            return false;
        };

        self.0 = amount;

        true
    }

    /// The resulting purse, if it can hold the entire payment.
    pub fn credited(&self, amount: u32) -> Option<Self> {
        self.0.checked_add(amount).map(Self)
    }
}

/// A trader's prices, in gold per item.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trade {
    /// What the trader buys.
    pub buys: BTreeMap<String, u32>,
    /// What the trader sells; the first id is the default offer.
    pub sells: BTreeMap<String, u32>,
}

impl Trade {
    /// Quotes the exact cargo, or nothing if any row is invalid or the price cannot be represented.
    pub fn quote_shipment(
        &self,
        inventory: &Inventory,
        cargo: &BTreeMap<String, u32>,
    ) -> Option<u32> {
        if cargo.is_empty() {
            return None;
        }

        cargo.iter().try_fold(0u32, |sum, (item, &count)| {
            if count == 0 || count > inventory.count(item) {
                return None;
            }

            sum.checked_add(self.buys.get(item)?.checked_mul(count)?)
        })
    }

    /// Removes every item the trader buys from `inventory`. Returns the gold earned.
    pub fn sell_all(&self, inventory: &mut Inventory) -> u32 {
        let mut proceeds = Gold::default();
        self.pay_for_all(inventory, &mut proceeds);

        proceeds.amount()
    }

    fn pay_for_all(&self, inventory: &mut Inventory, purse: &mut Gold) {
        let cargo = inventory
            .iter()
            .filter(|(item, _)| self.buys.contains_key(*item))
            .map(|(item, count)| (item.to_owned(), count))
            .collect();

        if let Some(price) = self.quote_shipment(inventory, &cargo)
            && let Some(paid) = purse.credited(price)
            && inventory.take_exact(&cargo)
        {
            *purse = paid;
        }
    }
}

/// `seller` sells everything `trader` buys.
#[derive(Event, Debug, Clone, Copy)]
pub struct Sell {
    /// Holds the [`Inventory`] sold from and the [`Gold`] paid into.
    pub seller: Entity,
    /// Holds the [`Trade`] prices.
    pub trader: Entity,
}

/// Runs sales between entities.
pub struct TradePlugin;

impl Plugin for TradePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(sell);
    }
}

fn sell(sale: On<Sell>, traders: Query<&Trade>, mut sellers: Query<(&mut Inventory, &mut Gold)>) {
    let Ok(trade) = traders.get(sale.trader) else {
        return;
    };
    let Ok((mut inventory, mut gold)) = sellers.get_mut(sale.seller) else {
        return;
    };

    trade.pay_for_all(&mut inventory, &mut gold);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestApp;

    fn trade() -> Trade {
        Trade {
            buys: BTreeMap::from([("a".to_owned(), 5), ("b".to_owned(), 2)]),
            sells: BTreeMap::new(),
        }
    }

    #[test]
    fn quote_shipment_values_selected_goods() {
        let mut inventory = Inventory::default();
        inventory.add("a", 3);
        inventory.add("b", 2);
        let cargo = BTreeMap::from([("a".into(), 2), ("b".into(), 1)]);

        assert_eq!(trade().quote_shipment(&inventory, &cargo), Some(12));
    }

    #[test]
    fn quote_shipment_rejects_invalid_cargo() {
        let mut inventory = Inventory::default();
        inventory.add("a", u32::MAX);
        inventory.add("c", 1);

        for cargo in [
            BTreeMap::new(),
            BTreeMap::from([("a".into(), 0)]),
            BTreeMap::from([("c".into(), 1)]),
            BTreeMap::from([("b".into(), 1)]),
            BTreeMap::from([("a".into(), u32::MAX)]),
        ] {
            assert_eq!(trade().quote_shipment(&inventory, &cargo), None);
        }
    }

    #[test]
    fn selling_uses_trade_prices() {
        let mut inventory = Inventory::default();
        inventory.add("a", 3);
        inventory.add("b", 1);
        inventory.add("c", 4);

        assert_eq!(trade().sell_all(&mut inventory), 17);
        assert_eq!(inventory.iter().collect::<Vec<_>>(), vec![("c", 4)]);
    }

    #[test]
    fn selling_to_a_trader_entity_consumes_inventory_and_adds_gold() {
        let mut app = App::headless();
        app.add_plugins(TradePlugin);
        let mut inventory = Inventory::default();
        inventory.add("a", 3);
        let seller = app.world_mut().spawn((inventory, Gold::new(10))).id();
        let trader = app.world_mut().spawn(trade()).id();

        app.world_mut().trigger(Sell { seller, trader });

        assert_eq!(app.world().get::<Gold>(seller).unwrap().amount(), 25);
        assert_eq!(app.world().get::<Inventory>(seller).unwrap().count("a"), 0);
    }

    #[test]
    fn spending_more_gold_than_owned_changes_nothing() {
        let mut gold = Gold::new(3);

        assert!(!gold.try_spend(4));
        assert_eq!(gold.amount(), 3);
        assert!(gold.try_spend(3));
        assert_eq!(gold.amount(), 0);
    }

    #[test]
    fn a_full_purse_keeps_its_balance_and_the_unsold_goods() {
        let mut app = App::headless();
        app.add_plugins(TradePlugin);
        let mut inventory = Inventory::default();
        inventory.add("a", 1);
        let seller = app.world_mut().spawn((inventory, Gold::new(u32::MAX))).id();
        let trader = app.world_mut().spawn(trade()).id();

        app.world_mut().trigger(Sell { seller, trader });

        assert_eq!(app.world().get::<Gold>(seller).unwrap().amount(), u32::MAX);
        assert_eq!(app.world().get::<Inventory>(seller).unwrap().count("a"), 1);
    }
}
