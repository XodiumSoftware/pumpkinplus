//! Condense module — convert items to/from their block forms.
//!
//! Allows players to condense 9 items into their block form (e.g., 9 diamonds
//! → 1 diamond block) and uncondense blocks back into items.
//!
//! ## Commands
//!
//! | Command | Aliases | Permission                          | Description |
//!|---------|---------|-------------------------------------|-------------|
//! | `/condense` | `cn` | `pumpkinplus:command.condense`     | Condense all applicable items into blocks |
//! | `/uncondense` | `ucn` | `pumpkinplus:command.uncondense` | Uncondense all blocks into items |
//!
//! ## Condensable Items
//!
//! | Item | Block |
//! |------|-------|
//! | Amethyst Shard | Amethyst Block |
//! | Bone Meal | Bone Block |
//! | Coal | Coal Block |
//! | Copper Ingot | Copper Block |
//! | Diamond | Diamond Block |
//! | Dried Kelp | Dried Kelp Block |
//! | Emerald | Emerald Block |
//! | Gold Ingot | Gold Block |
//! | Gold Nugget | Gold Ingot |
//! | Iron Ingot | Iron Block |
//! | Iron Nugget | Iron Ingot |
//! | Lapis Lazuli | Lapis Block |
//! | Melon Slice | Melon |
//! | Nether Wart | Nether Wart Block |
//! | Netherite Ingot | Netherite Block |
//! | Quartz | Quartz Block |
//! | Redstone | Redstone Block |
//! | Slime Ball | Slime Block |
//! | Wheat | Hay Block |
//!
//! ## Status
//!
//! **Partial implementation** — Commands work but overflow handling is limited.
//!
//! ## Missing / Limited APIs
//!
//! | API | Status | Purpose |
//! |-----|--------|---------|
//! | `World.drop_item()` | ❌ Missing | Drop items when inventory is full |
//! | `Player.send_action_bar()` | ⚠️ Partial | Use `send_system_message` instead |
//! | Inventory `add_item()` | ⚠️ Manual | Must manually find empty slots |
//!
//! ## Configuration
//!
//! | Field         | Default           | Description                                          |
//! |---------------|-------------------|------------------------------------------------------|
//! | `enabled`     | `false`           | Whether this module is active                        |
//! | `condensable` | see default impl  | Map of item IDs to block IDs (`[item, block]` pairs) |
//!
//! The `condensable` field is a list of `[item_id, block_id]` pairs in JSON:
//!
//! ```json
//! "condensable": [
//!   ["minecraft:amethyst_shard", "minecraft:amethyst_block"],
//!   ["minecraft:coal", "minecraft:coal_block"]
//! ]
//! ```

use crate::config::ConfigManager;
use crate::modules::module::Module;
use pumpkin_plugin_api::command::{Command, CommandError, CommandSender};
use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::permission::{Permission, PermissionDefault};
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::text::TextComponent;
use pumpkin_plugin_api::{ItemStack, Server};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Number of items needed to condense into one block.
const CONDENSE_AMOUNT: u8 = 9;

/// Permission node required to use the `/condense` command.
pub(crate) const PERM_CONDENSE: &str = concat!(env!("CARGO_PKG_NAME"), ":command.condense");

/// Permission node required to use the `/uncondense` command.
pub(crate) const PERM_UNCONDENSE: &str = concat!(env!("CARGO_PKG_NAME"), ":command.uncondense");

/// Handles item condensing and uncondensing.
#[derive(Default)]
pub(crate) struct Condense;

impl Module for Condense {
    fn enabled(&self) -> bool {
        ConfigManager::get().is_some_and(|cm| cm.mechanics.condense.enabled)
    }

    fn perms(&self) -> Vec<Permission> {
        vec![
            Permission {
                node: PERM_CONDENSE.into(),
                description: "Allows using the /condense and /cn commands.".into(),
                default: PermissionDefault::Allow,
                children: Vec::new(),
            },
            Permission {
                node: PERM_UNCONDENSE.into(),
                description: "Allows using the /uncondense and /ucn commands.".into(),
                default: PermissionDefault::Allow,
                children: Vec::new(),
            },
        ]
    }

    fn cmds(&self) -> Vec<Command> {
        vec![
            Command::new(
                &["condense".to_string(), "cn".to_string()],
                "Condense all applicable items into blocks",
            )
            .execute(CondenseExecutor { reverse: false }),
            Command::new(
                &["uncondense".to_string(), "ucn".to_string()],
                "Uncondense all blocks into items",
            )
            .execute(CondenseExecutor { reverse: true }),
        ]
    }
}

/// Command executor for condense/uncondense.
struct CondenseExecutor {
    reverse: bool,
}

impl CommandHandler for CondenseExecutor {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: pumpkin_plugin_api::command::ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let required_perm = if self.reverse {
            PERM_UNCONDENSE
        } else {
            PERM_CONDENSE
        };
        if !sender.has_permission(required_perm.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }

        let player = sender.as_player().ok_or(CommandError::PermissionDenied)?;
        let total = condense_inventory(&player, self.reverse).await;

        let message = if total > 0 {
            format!(
                "{}Condensed {} item(s){}",
                if self.reverse { "Un" } else { "" },
                total,
                if self.reverse {
                    " from blocks"
                } else {
                    " into blocks"
                }
            )
        } else {
            format!(
                "Nothing to {}",
                if self.reverse {
                    "uncondense"
                } else {
                    "condense"
                }
            )
        };

        player.send_system_message(TextComponent::text(&message), false);
        Ok(1)
    }
}

/// Map of item to block (or block to item) registry keys, for condensing or uncondensing.
///
/// Item identity is a registry-key string now that the API has no `Item` enum, so the pair is
/// resolved by its `(item_id, block_id)` strings directly rather than through `from_registry_key`.
fn condensable_map(config: &CondenseConfig, reverse: bool) -> HashMap<String, String> {
    config
        .condensable
        .iter()
        .map(|(item_id, block_id)| {
            if reverse {
                (block_id.clone(), item_id.clone())
            } else {
                (item_id.clone(), block_id.clone())
            }
        })
        .collect()
}

/// Condenses or uncondenses all applicable items in the player's inventory.
///
/// Returns the total number of items condensed/uncondensed.
async fn condense_inventory(player: &Player, reverse: bool) -> u32 {
    let config: CondenseConfig =
        ConfigManager::get().map_or_else(Default::default, |cm| cm.mechanics.condense);

    let map = condensable_map(&config, reverse);
    let inventory = player.get_inventory().as_inventory();
    let size = inventory.get_size();
    let mut total = 0u32;

    for slot in 0..size {
        let Some(item) = inventory.get_item(slot) else {
            continue;
        };

        let item_key = item.get_registry_key().await;
        let Some(target) = map.get(&item_key).cloned() else {
            continue;
        };

        let count = item.get_count().await;
        let amount = count / CONDENSE_AMOUNT;
        if amount < 1 {
            continue;
        }

        let remaining = count - (amount * CONDENSE_AMOUNT);
        let produced = u32::from(amount);

        if remaining > 0 {
            item.set_count(remaining).await;
        } else {
            inventory.set_item(slot, None).await;
        }

        add_items(&inventory, &target, amount).await;

        total += produced;
    }

    total
}

/// Adds items to the inventory, dropping overflow.
///
/// # Limitations
///
/// Since `World.drop_item()` is not available, overflow items are discarded
/// instead of dropped. This is a limitation of the current Pumpkin API.
async fn add_items(
    inventory: &pumpkin_plugin_api::inventory::Inventory,
    item: &str,
    mut amount: u8,
) {
    let max_stack = 64; // TODO: Get from item type
    let size = inventory.get_size();

    for slot in 0..size {
        if amount == 0 {
            break;
        }

        match inventory.get_item(slot) {
            None => {
                let add = amount.min(max_stack);
                inventory
                    .set_item(slot, Some(ItemStack::new(item, add)))
                    .await;
                amount -= add;
            }
            Some(existing) => {
                if existing.get_registry_key().await == item {
                    let existing_count = existing.get_count().await;
                    let space = max_stack.saturating_sub(existing_count);
                    if space > 0 {
                        let add = amount.min(space);
                        existing.set_count(existing_count + add).await;
                        amount -= add;
                    }
                }
            }
        }
    }

    // TODO: Drop remaining items when World.drop_item() is available
    // For now, excess items are silently discarded
}

/// Configuration for the condense mechanics module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct CondenseConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// Map of item IDs to block IDs for condensing.
    /// Each entry is `[item_id, block_id]` (e.g., `["minecraft:coal", "minecraft:coal_block"]`).
    pub condensable: Vec<(String, String)>,
}
