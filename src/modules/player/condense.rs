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
//! ## Status
//!
//! Both directions share one plan: `/condense` consumes nine items per block, `/uncondense`
//! consumes one block and yields nine items. Consumption, production and the slot remainder
//! are computed before the inventory is touched, the output is split into valid stacks, and
//! overflow is dropped at the player's feet rather than discarded: `Inventory::add_items`
//! reports what did not fit and `World::drop_item` spawns it, so a conversion that fills the
//! inventory never loses what it just consumed.
//!
//! ## Notes
//!
//! Results are sent with `send_system_message`; the API has no action-bar call for a player,
//! only the `c-action-bar` packet.
//!
//! ## Configuration
//!
//! | Field         | Default           | Description                                          |
//! |---------------|-------------------|------------------------------------------------------|
//! | `enabled`     | `false`           | Whether this module is active                        |
//! | `condensable` | `[]`              | List of `[item_id, block_id]` pairs                  |
//!
//! The `condensable` field is a list of `[item_id, block_id]` pairs in TOML:
//!
//! ```toml
//! condensable = [
//!   ["minecraft:amethyst_shard", "minecraft:amethyst_block"],
//!   ["minecraft:coal", "minecraft:coal_block"],
//! ]
//! ```

use crate::config::ConfigManager;
use crate::modules::module::{Module, allow_permission};
use pumpkin_plugin_api::command::{Command, CommandError, CommandSender};
use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::permission::Permission;
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::text::TextComponent;
use pumpkin_plugin_api::{ItemStack, Server};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Number of items needed to condense into one block.
const CONDENSE_AMOUNT: u32 = 9;

/// Permission node required to use the `/condense` command.
pub(crate) const PERM_CONDENSE: &str = concat!(env!("CARGO_PKG_NAME"), ":command.condense");

/// Permission node required to use the `/uncondense` command.
pub(crate) const PERM_UNCONDENSE: &str = concat!(env!("CARGO_PKG_NAME"), ":command.uncondense");

/// Handles item condensing and uncondensing.
#[derive(Default)]
pub(crate) struct Condense;

impl Module for Condense {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.condense.enabled)
    }

    fn perms(&self) -> Vec<Permission> {
        vec![
            allow_permission(
                PERM_CONDENSE,
                "Allows using the /condense and /cn commands.",
            ),
            allow_permission(
                PERM_UNCONDENSE,
                "Allows using the /uncondense and /ucn commands.",
            ),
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

        let (prefix, target, empty_verb) = if self.reverse {
            ("Un", " from blocks", "uncondense")
        } else {
            ("", " into blocks", "condense")
        };

        let message = if total > 0 {
            format!("{prefix}Condensed {total} item(s){target}")
        } else {
            format!("Nothing to {empty_verb}")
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

/// A direction-agnostic plan for converting one stack of `count` source items.
///
/// Both commands reduce to the same arithmetic once the input/output ratio is fixed:
/// condensing consumes `input_per_output` items per block, uncondensing consumes one block
/// and produces `input_per_output` items. Computing the whole plan before touching the
/// inventory keeps consumption, production and the remainder consistent in both directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ConversionPlan {
    /// Number of source items removed from the slot.
    consumed: u32,
    /// Number of target items the conversion yields.
    produced: u32,
    /// Number of source items left in the slot afterwards.
    remainder: u32,
}

impl ConversionPlan {
    /// Plans a conversion of `count` source items at the given items-per-block ratio.
    ///
    /// `forward` is `true` for `/condense` (many items into few blocks) and `false` for
    /// `/uncondense` (one block into many items). A plan that consumes nothing produces
    /// nothing, so a short stack leaves the slot untouched.
    fn new(count: u32, ratio: u32, forward: bool) -> Self {
        if forward {
            let produced = count / ratio;
            Self {
                consumed: produced * ratio,
                produced,
                remainder: count % ratio,
            }
        } else {
            Self {
                consumed: count,
                produced: count * ratio,
                remainder: 0,
            }
        }
    }
}

/// Splits `total` items into stacks no larger than `max_stack`.
///
/// Every stack but the last is full. A `max_stack` of zero would loop forever, so it is
/// clamped to one; the real per-item maximum is always at least one.
fn split_stacks(total: u32, max_stack: u32) -> Vec<u32> {
    let max_stack = max_stack.max(1);
    let mut stacks = Vec::new();
    let mut remaining = total;
    while remaining > 0 {
        let size = remaining.min(max_stack);
        stacks.push(size);
        remaining -= size;
    }
    stacks
}

/// Condenses or uncondenses all applicable items in the player's inventory.
///
/// Returns the total number of items produced (blocks for `/condense`, items for
/// `/uncondense`).
async fn condense_inventory(player: &Player, reverse: bool) -> u32 {
    let config: CondenseConfig = ConfigManager::section(|m| &m.condense);

    let map = condensable_map(&config, reverse);
    let world = player.get_world();
    let position = player.get_position();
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

        let count = u32::from(item.get_count().await);
        let plan = ConversionPlan::new(count, CONDENSE_AMOUNT, !reverse);
        if plan.consumed == 0 {
            continue;
        }

        if plan.remainder > 0 {
            item.set_count(u8::try_from(plan.remainder).unwrap_or(u8::MAX))
                .await;
        } else {
            inventory.set_item(slot, None).await;
        }

        let max_stack = u32::from(ItemStack::new(&target, 1).get_max_count().await).max(1);
        let stacks = split_stacks(plan.produced, max_stack)
            .into_iter()
            .map(|size| ItemStack::new(&target, u8::try_from(size).unwrap_or(u8::MAX)))
            .collect::<Vec<_>>();

        for leftover in inventory.add_items(stacks).await {
            world.drop_item(position, leftover).await;
        }

        total += plan.produced;
    }

    total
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

#[cfg(test)]
mod tests {
    use super::{CONDENSE_AMOUNT, ConversionPlan, split_stacks};

    #[test]
    fn nine_items_condense_into_one_block() {
        let plan = ConversionPlan::new(9, CONDENSE_AMOUNT, true);
        assert_eq!(plan.consumed, 9);
        assert_eq!(plan.produced, 1);
        assert_eq!(plan.remainder, 0);
    }

    #[test]
    fn one_block_uncondenses_into_nine_items() {
        let plan = ConversionPlan::new(1, CONDENSE_AMOUNT, false);
        assert_eq!(plan.consumed, 1);
        assert_eq!(plan.produced, 9);
        assert_eq!(plan.remainder, 0);
    }

    #[test]
    fn short_stack_condenses_nothing() {
        let plan = ConversionPlan::new(8, CONDENSE_AMOUNT, true);
        assert_eq!(plan.consumed, 0);
        assert_eq!(plan.produced, 0);
        assert_eq!(plan.remainder, 8);
    }

    #[test]
    fn partial_stack_preserves_remainder() {
        let plan = ConversionPlan::new(23, CONDENSE_AMOUNT, true);
        assert_eq!(plan.consumed, 18);
        assert_eq!(plan.produced, 2);
        assert_eq!(plan.remainder, 5);
    }

    #[test]
    fn full_stack_condenses_into_seven_blocks() {
        let plan = ConversionPlan::new(64, CONDENSE_AMOUNT, true);
        assert_eq!(plan.consumed, 63);
        assert_eq!(plan.produced, 7);
        assert_eq!(plan.remainder, 1);
    }

    #[test]
    fn uncondense_scales_with_block_count() {
        let plan = ConversionPlan::new(7, CONDENSE_AMOUNT, false);
        assert_eq!(plan.consumed, 7);
        assert_eq!(plan.produced, 63);
        assert_eq!(plan.remainder, 0);
    }

    #[test]
    fn uncondense_full_stack_splits_into_valid_stacks() {
        let plan = ConversionPlan::new(64, CONDENSE_AMOUNT, false);
        assert_eq!(plan.produced, 576);
        let stacks = split_stacks(plan.produced, 64);
        assert_eq!(stacks.iter().sum::<u32>(), 576);
        assert!(stacks.iter().all(|&s| (1..=64).contains(&s)));
        assert_eq!(stacks, vec![64, 64, 64, 64, 64, 64, 64, 64, 64]);
    }

    #[test]
    fn split_stacks_leaves_partial_last_stack() {
        assert_eq!(split_stacks(9, 64), vec![9]);
        assert_eq!(split_stacks(63, 64), vec![63]);
        assert_eq!(split_stacks(65, 64), vec![64, 1]);
        assert_eq!(split_stacks(0, 64), Vec::<u32>::new());
    }

    #[test]
    fn split_stacks_clamps_zero_max() {
        assert_eq!(split_stacks(3, 0), vec![1, 1, 1]);
    }

    #[test]
    fn forward_and_reverse_are_inverse_per_stack() {
        for blocks in 1..=64u32 {
            let items = blocks * CONDENSE_AMOUNT;
            let forward = ConversionPlan::new(items, CONDENSE_AMOUNT, true);
            assert_eq!(forward.produced, blocks);
            assert_eq!(forward.remainder, 0);
            let reverse = ConversionPlan::new(forward.produced, CONDENSE_AMOUNT, false);
            assert_eq!(reverse.produced, items);
            assert_eq!(reverse.remainder, 0);
        }
    }
}
