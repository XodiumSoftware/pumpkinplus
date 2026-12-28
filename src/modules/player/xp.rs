//! XP module — convert experience into an item.
//!
//! By default, right-clicking an enchanting table while holding a glass bottle
//! consumes 11 raw XP points and produces one experience bottle. Every parameter
//! of that conversion is configurable.
//!
//! ## Mechanics
//!
//! The cost is raw XP points, not levels, so a player part-way through a level can
//! still convert. The produced item goes into the inventory, split into valid
//! stacks, and anything that does not fit drops at the player's feet rather than
//! being lost. Gamemode, interaction, hand and sneaking policies gate the trigger.
//!
//! ## Permissions
//!
//! | Node | Default | Description |
//! |------|---------|-------------|
//! | `pumpkinplus:xp.bottle` | allow | Allows converting XP into the produced item |
//!
//! ## Configuration
//!
//! | Field        | Default                        | Description                                   |
//! |--------------|--------------------------------|-----------------------------------------------|
//! | `enabled`    | `false`                        | Whether this module is active                 |
//! | `cost`       | `11`                           | Raw XP points consumed per conversion         |
//! | `source_item`| `"minecraft:glass_bottle"`     | Item the player must hold                     |
//! | `source_amount` | `1`                         | How many source items are consumed            |
//! | `result_item`| `"minecraft:experience_bottle"`| Item produced                                 |
//! | `result_amount` | `1`                         | How many result items are produced            |
//! | `target_block` | `"minecraft:enchanting_table"`| Block that triggers the conversion           |
//! | `gamemodes`  | `[]`                           | Allowed gamemodes (empty = all)               |
//! | `actions`    | `["RightClickBlock"]`          | Interaction actions that trigger conversion   |
//! | `hands`      | `[]`                           | Hands the source item may be held in (empty = either) |
//! | `sneaking_required` | `false`                 | Whether the player must be sneaking           |
//!
//! A `cost` of zero or a zero `source_amount`/`result_amount` is invalid and is
//! reported at startup without disabling the rest of the configuration.

use crate::config::ConfigManager;
use crate::modules::module::{Module, allow_permission};
use crate::{GameMode, InteractAction, MirrorHand};
use pumpkin_plugin_api::common::Hand;
use pumpkin_plugin_api::events::{EventHandler, EventPriority, EventRef, PlayerInteractEvent};
use pumpkin_plugin_api::permission::Permission;
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::{Context, ItemStack, Server};
use serde::{Deserialize, Serialize};
use tracing::warn;

/// Permission node required to convert XP into the produced item.
pub(crate) const PERM_XP_BOTTLE: &str = concat!(env!("CARGO_PKG_NAME"), ":xp.bottle");

/// Default cost in raw XP points (not levels) for one conversion.
const DEFAULT_COST: i32 = 11;

/// Default registry key of the block that triggers the conversion.
const DEFAULT_TARGET_BLOCK: &str = "minecraft:enchanting_table";

/// Default registry key of the item the player must hold.
const DEFAULT_SOURCE_ITEM: &str = "minecraft:glass_bottle";

/// Default registry key of the item produced.
const DEFAULT_RESULT_ITEM: &str = "minecraft:experience_bottle";

/// Handles XP to item conversion.
#[derive(Default)]
pub(crate) struct Xp;

impl Module for Xp {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.xp.enabled)
    }

    fn perms(&self) -> Vec<Permission> {
        vec![allow_permission(
            PERM_XP_BOTTLE,
            "Allows converting XP into the produced item.",
        )]
    }

    fn events(&self, context: &Context) {
        self.register_event::<PlayerInteractEvent>(context, EventPriority::Normal, true);

        let config: XpConfig = ConfigManager::section(|m| &m.xp);
        for problem in config.validate() {
            warn!("XP config: {problem}");
        }
    }
}

impl EventHandler<PlayerInteractEvent> for Xp {
    /// Converts XP into the configured item on a valid trigger.
    ///
    /// The hand stack is revalidated immediately before consumption because it may
    /// have changed while the permission check awaited: a different item is never
    /// consumed as the source. Every precondition is rechecked before any mutation,
    /// so the conversion happens in full or not at all, and a committed conversion
    /// cancels the normal block interaction so the block's own GUI does not open.
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        if !self.enabled() {
            return;
        }

        let Ok(data) = event.get() else { return };

        if data.cancelled {
            return;
        }

        let config: XpConfig = ConfigManager::section(|m| &m.xp);
        if !config.validate().is_empty() {
            return;
        }

        let action = InteractAction::from(data.action);
        if !action.matches_config(&config.actions) || data.block != config.target_block {
            return;
        }

        let gamemode = GameMode::from(data.player.get_gamemode());
        if !gamemode.matches_config(&config.gamemodes) {
            return;
        }

        let hand = MirrorHand::from(data.hand);
        if !hand.matches_config(&config.hands) {
            return;
        }

        if config.sneaking_required && !data.player.as_entity().is_sneaking() {
            return;
        }

        let Some(held) = data.player.get_item_in_hand(data.hand) else {
            return;
        };
        if held.get_registry_key().await != config.source_item {
            return;
        }

        if !data.player.has_permission(PERM_XP_BOTTLE.to_string()).await {
            return;
        }

        if data.player.get_experience_points() < config.cost {
            return;
        }

        let Some(current) = data.player.get_item_in_hand(data.hand) else {
            return;
        };
        if current.get_registry_key().await != config.source_item {
            return;
        }
        if u32::from(current.get_count().await) < config.source_amount {
            return;
        }

        data.player.add_experience_points(-config.cost).await;
        consume_source(&data.player, data.hand, config.source_amount).await;
        give_or_drop_result(&data.player, &config).await;

        let _ = event.set(PlayerInteractEvent {
            cancelled: true,
            ..data
        });
    }
}

/// Removes `amount` of the source item from `hand`, clearing the slot when emptied.
async fn consume_source(player: &Player, hand: Hand, amount: u32) {
    let Some(item) = player.get_item_in_hand(hand) else {
        return;
    };

    let count = u32::from(item.get_count().await);
    if count > amount {
        item.set_count(u8::try_from(count - amount).unwrap_or(u8::MAX))
            .await;
    } else {
        player.set_item_in_hand(hand, None).await;
    }
}

/// Gives the player the configured result, split into valid stacks, dropping any
/// overflow at their feet so a full inventory never loses the produced items.
async fn give_or_drop_result(player: &Player, config: &XpConfig) {
    let max_stack = u32::from(ItemStack::new(&config.result_item, 1).get_max_count().await).max(1);

    let mut remaining = config.result_amount;
    let mut stacks = Vec::new();
    while remaining > 0 {
        let size = remaining.min(max_stack);
        stacks.push(ItemStack::new(
            &config.result_item,
            u8::try_from(size).unwrap_or(u8::MAX),
        ));
        remaining -= size;
    }

    let leftover = player
        .get_inventory()
        .as_inventory()
        .add_items(stacks)
        .await;

    for stack in leftover {
        player
            .get_world()
            .drop_item(player.get_position(), stack)
            .await;
    }
}

/// Configuration for the XP mechanics module.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct XpConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// Raw XP points consumed per conversion.
    pub cost: i32,
    /// Registry key of the item the player must hold.
    pub source_item: String,
    /// How many source items are consumed per conversion.
    pub source_amount: u32,
    /// Registry key of the item produced.
    pub result_item: String,
    /// How many result items are produced per conversion.
    pub result_amount: u32,
    /// Registry key of the block that triggers the conversion.
    pub target_block: String,
    /// Allowed gamemodes. Empty allows all.
    pub gamemodes: Vec<GameMode>,
    /// Interaction actions that trigger conversion. Empty allows all.
    pub actions: Vec<InteractAction>,
    /// Hands the source item may be held in. Empty allows either.
    pub hands: Vec<MirrorHand>,
    /// Whether the player must be sneaking to trigger the conversion.
    pub sneaking_required: bool,
}

impl Default for XpConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            cost: DEFAULT_COST,
            source_item: DEFAULT_SOURCE_ITEM.to_string(),
            source_amount: 1,
            result_item: DEFAULT_RESULT_ITEM.to_string(),
            result_amount: 1,
            target_block: DEFAULT_TARGET_BLOCK.to_string(),
            gamemodes: Vec::new(),
            actions: vec![InteractAction::RightClickBlock],
            hands: Vec::new(),
            sneaking_required: false,
        }
    }
}

impl XpConfig {
    /// Returns a list of human-readable problems with the configuration.
    ///
    /// An empty list means the conversion can run safely. A negative or zero cost,
    /// a zero source/result amount, or a blank item or block key are all rejected
    /// so an invalid conversion never consumes resources.
    fn validate(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.cost <= 0 {
            problems.push(format!("cost must be positive, got {}", self.cost));
        }
        if self.source_amount == 0 {
            problems.push("source_amount must be at least 1".to_string());
        }
        if self.result_amount == 0 {
            problems.push("result_amount must be at least 1".to_string());
        }
        for (field, value) in [
            ("source_item", &self.source_item),
            ("result_item", &self.result_item),
            ("target_block", &self.target_block),
        ] {
            if value.trim().is_empty() {
                problems.push(format!("{field} must not be blank"));
            }
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::XpConfig;

    #[test]
    fn defaults_preserve_original_behavior() {
        let config = XpConfig::default();
        assert_eq!(config.cost, 11);
        assert_eq!(config.source_item, "minecraft:glass_bottle");
        assert_eq!(config.source_amount, 1);
        assert_eq!(config.result_item, "minecraft:experience_bottle");
        assert_eq!(config.result_amount, 1);
        assert_eq!(config.target_block, "minecraft:enchanting_table");
        assert!(!config.sneaking_required);
        assert_eq!(config.validate().len(), 0);
    }

    #[test]
    fn non_positive_cost_is_rejected() {
        let config = XpConfig {
            cost: 0,
            ..XpConfig::default()
        };
        assert_eq!(config.validate().len(), 1);
        let negative = XpConfig {
            cost: -5,
            ..XpConfig::default()
        };
        assert_eq!(negative.validate().len(), 1);
    }

    #[test]
    fn zero_amounts_are_rejected() {
        let config = XpConfig {
            source_amount: 0,
            result_amount: 0,
            ..XpConfig::default()
        };
        let problems = config.validate();
        assert_eq!(problems.len(), 2);
    }

    #[test]
    fn blank_keys_are_rejected() {
        let config = XpConfig {
            source_item: "  ".to_string(),
            result_item: String::new(),
            target_block: String::new(),
            ..XpConfig::default()
        };
        assert_eq!(config.validate().len(), 3);
    }

    #[test]
    fn custom_valid_config_passes() {
        let config = XpConfig {
            cost: 30,
            result_amount: 5,
            sneaking_required: true,
            ..XpConfig::default()
        };
        assert_eq!(config.validate().len(), 0);
    }
}
