//! Condense module — convert items to/from their compacted forms.
//!
//! Players can condense items into a more compact form (e.g. 9 diamonds → 1
//! diamond block, or 4 quartz → 1 quartz block) and uncondense them back, using
//! typed, configurable recipes.
//!
//! ## Commands
//!
//! | Command | Aliases | Permission                          | Description |
//! |---------|---------|-------------------------------------|-------------|
//! | `/condense` | `cn` | `pumpkinplus:command.condense`     | Condense all applicable items into their compacted form |
//! | `/uncondense` | `ucn` | `pumpkinplus:command.uncondense` | Uncondense all compacted items back into their components |
//!
//! ## Status
//!
//! Both directions share one plan driven by each recipe's `input_count` and
//! `output_count`: `/condense` consumes `input_count` items per cycle and yields
//! `output_count`, while `/uncondense` runs the same cycle in reverse. Consumption,
//! production and the slot remainder are computed before the inventory is touched,
//! the output is split into valid stacks, and overflow is dropped at the player's
//! feet rather than discarded: `Inventory::add_items` reports what did not fit and
//! `World::drop_item` spawns it, so a conversion that fills the inventory never
//! loses what it just consumed.
//!
//! ## Notes
//!
//! Results are sent with `send_system_message`; the API has no action-bar call for a player,
//! only the `c-action-bar` packet.
//!
//! ## Configuration
//!
//! | Field     | Default                  | Description                       |
//! |-----------|--------------------------|-----------------------------------|
//! | `enabled` | `false`                  | Whether this module is active     |
//! | `recipes` | vanilla 9:1 and 4:1 set  | Typed recipes (see below)         |
//!
//! Each entry in `recipes` names an input item, an output item and the two counts:
//!
//! ```toml
//! [[condense.recipes]]
//! input = "minecraft:quartz"
//! output = "minecraft:quartz_block"
//! input_count = 4
//! output_count = 1
//! ```
//!
//! Recipes with a zero count, or two recipes that map the same input to different
//! outputs, are reported as startup errors and skipped without discarding the rest
//! of the configuration.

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
use tracing::warn;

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

/// A typed condense recipe: `input_count` of `input` ⇄ `output_count` of `output`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Recipe {
    /// Registry key of the item consumed by `/condense`.
    pub input: String,
    /// Registry key of the item produced by `/condense`.
    pub output: String,
    /// Number of `input` items consumed per cycle.
    pub input_count: u32,
    /// Number of `output` items produced per cycle.
    pub output_count: u32,
}

impl Recipe {
    /// Returns whether the recipe's counts are usable (both non-zero).
    fn is_valid(&self) -> bool {
        self.input_count > 0 && self.output_count > 0
    }
}

/// Collects the configured recipes into a lookup keyed by the source item for the
/// requested direction.
///
/// Forward maps `input → output`; reverse maps `output → input`. Each recipe also
/// supplies the per-cycle source and destination counts that drive the conversion.
/// Recipes with a zero count, or two recipes that map the same source to different
/// targets, are logged and skipped so one bad entry never discards the rest.
fn recipe_map(config: &CondenseConfig, reverse: bool) -> HashMap<String, Conversion> {
    let mut map: HashMap<String, Conversion> = HashMap::new();
    for recipe in &config.recipes {
        if !recipe.is_valid() {
            warn!(
                "Condense: skipping recipe {} -> {} with a zero count (input_count={}, output_count={})",
                recipe.input, recipe.output, recipe.input_count, recipe.output_count
            );
            continue;
        }

        let (source, target, source_count, target_count) = if reverse {
            (
                recipe.output.clone(),
                recipe.input.clone(),
                recipe.output_count,
                recipe.input_count,
            )
        } else {
            (
                recipe.input.clone(),
                recipe.output.clone(),
                recipe.input_count,
                recipe.output_count,
            )
        };

        let conversion = Conversion {
            target,
            source_count,
            target_count,
        };
        if let Some(existing) = map.get(&source)
            && existing.target != conversion.target
        {
            warn!(
                "Condense: {source} maps to both {} and {}; keeping the first and skipping the duplicate",
                existing.target, conversion.target
            );
            continue;
        }
        map.insert(source, conversion);
    }
    map
}

/// One resolved conversion for a single source item: where it goes and at what ratio.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Conversion {
    /// Registry key of the item produced.
    target: String,
    /// Number of source items consumed per cycle.
    source_count: u32,
    /// Number of target items produced per cycle.
    target_count: u32,
}

/// A plan for converting one stack of `count` source items at a fixed ratio.
///
/// One cycle consumes `source_count` items and yields `target_count`. Computing the
/// whole plan before touching the inventory keeps consumption, production and the
/// remainder consistent in both directions and at any ratio, not just 9:1.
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
    /// Plans converting `count` source items at `source_count → target_count` per cycle.
    ///
    /// A stack too short for one cycle consumes nothing and produces nothing, leaving
    /// the slot untouched. A zero `source_count` is rejected as `None` so a malformed
    /// recipe can never divide by zero.
    fn new(count: u32, source_count: u32, target_count: u32) -> Option<Self> {
        if source_count == 0 {
            return None;
        }
        let cycles = count / source_count;
        Some(Self {
            consumed: cycles * source_count,
            produced: cycles * target_count,
            remainder: count % source_count,
        })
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

    let map = recipe_map(&config, reverse);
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
        let Some(conversion) = map.get(&item_key).cloned() else {
            continue;
        };

        let count = u32::from(item.get_count().await);
        let Some(plan) =
            ConversionPlan::new(count, conversion.source_count, conversion.target_count)
        else {
            continue;
        };
        if plan.consumed == 0 {
            continue;
        }

        if plan.remainder > 0 {
            item.set_count(u8::try_from(plan.remainder).unwrap_or(u8::MAX))
                .await;
        } else {
            inventory.set_item(slot, None).await;
        }

        let max_stack =
            u32::from(ItemStack::new(&conversion.target, 1).get_max_count().await).max(1);
        let stacks = split_stacks(plan.produced, max_stack)
            .into_iter()
            .map(|size| ItemStack::new(&conversion.target, u8::try_from(size).unwrap_or(u8::MAX)))
            .collect::<Vec<_>>();

        for leftover in inventory.add_items(stacks).await {
            world.drop_item(position, leftover).await;
        }

        total += plan.produced;
    }

    total
}

/// Configuration for the condense mechanics module.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CondenseConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// Typed recipes, each mapping `input_count` of `input` to `output_count` of `output`.
    pub recipes: Vec<Recipe>,
}

impl Default for CondenseConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            recipes: default_recipes(),
        }
    }
}

/// A useful set of vanilla condense recipes covering the common 9:1 storage blocks
/// and the 4:1 forms such as quartz, glowstone, clay and snow.
fn default_recipes() -> Vec<Recipe> {
    let nine = [
        ("minecraft:coal", "minecraft:coal_block"),
        ("minecraft:iron_ingot", "minecraft:iron_block"),
        ("minecraft:gold_ingot", "minecraft:gold_block"),
        ("minecraft:diamond", "minecraft:diamond_block"),
        ("minecraft:emerald", "minecraft:emerald_block"),
        ("minecraft:redstone", "minecraft:redstone_block"),
        ("minecraft:lapis_lazuli", "minecraft:lapis_block"),
        ("minecraft:copper_ingot", "minecraft:copper_block"),
        ("minecraft:netherite_ingot", "minecraft:netherite_block"),
        ("minecraft:amethyst_shard", "minecraft:amethyst_block"),
        ("minecraft:iron_nugget", "minecraft:iron_ingot"),
        ("minecraft:gold_nugget", "minecraft:gold_ingot"),
        ("minecraft:wheat", "minecraft:hay_block"),
        ("minecraft:slime_ball", "minecraft:slime_block"),
        ("minecraft:honey_bottle", "minecraft:honey_block"),
        ("minecraft:honeycomb", "minecraft:honeycomb_block"),
        ("minecraft:nether_wart", "minecraft:nether_wart_block"),
        ("minecraft:magma_cream", "minecraft:magma_block"),
    ];
    let four = [
        ("minecraft:quartz", "minecraft:quartz_block"),
        ("minecraft:glowstone_dust", "minecraft:glowstone"),
        ("minecraft:clay_ball", "minecraft:clay"),
        ("minecraft:snowball", "minecraft:snow_block"),
        ("minecraft:brick", "minecraft:bricks"),
        ("minecraft:nether_brick", "minecraft:nether_bricks"),
    ];

    nine.iter()
        .map(|(input, output)| Recipe {
            input: (*input).to_string(),
            output: (*output).to_string(),
            input_count: 9,
            output_count: 1,
        })
        .chain(four.iter().map(|(input, output)| Recipe {
            input: (*input).to_string(),
            output: (*output).to_string(),
            input_count: 4,
            output_count: 1,
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{CondenseConfig, ConversionPlan, Recipe, recipe_map, split_stacks};

    fn recipe(input: &str, output: &str, input_count: u32, output_count: u32) -> Recipe {
        Recipe {
            input: input.to_string(),
            output: output.to_string(),
            input_count,
            output_count,
        }
    }

    fn config_with(recipes: Vec<Recipe>) -> CondenseConfig {
        CondenseConfig {
            enabled: true,
            recipes,
        }
    }

    #[test]
    fn nine_items_condense_into_one_block() {
        let plan = ConversionPlan::new(9, 9, 1).unwrap();
        assert_eq!(plan.consumed, 9);
        assert_eq!(plan.produced, 1);
        assert_eq!(plan.remainder, 0);
    }

    #[test]
    fn one_block_uncondenses_into_nine_items() {
        let plan = ConversionPlan::new(1, 1, 9).unwrap();
        assert_eq!(plan.consumed, 1);
        assert_eq!(plan.produced, 9);
        assert_eq!(plan.remainder, 0);
    }

    #[test]
    fn short_stack_condenses_nothing() {
        let plan = ConversionPlan::new(8, 9, 1).unwrap();
        assert_eq!(plan.consumed, 0);
        assert_eq!(plan.produced, 0);
        assert_eq!(plan.remainder, 8);
    }

    #[test]
    fn partial_stack_preserves_remainder() {
        let plan = ConversionPlan::new(23, 9, 1).unwrap();
        assert_eq!(plan.consumed, 18);
        assert_eq!(plan.produced, 2);
        assert_eq!(plan.remainder, 5);
    }

    #[test]
    fn four_to_one_recipe_condenses_quartz() {
        let plan = ConversionPlan::new(10, 4, 1).unwrap();
        assert_eq!(plan.consumed, 8);
        assert_eq!(plan.produced, 2);
        assert_eq!(plan.remainder, 2);
    }

    #[test]
    fn four_to_one_reverse_produces_four_per_block() {
        let plan = ConversionPlan::new(3, 1, 4).unwrap();
        assert_eq!(plan.consumed, 3);
        assert_eq!(plan.produced, 12);
        assert_eq!(plan.remainder, 0);
    }

    #[test]
    fn many_to_many_ratio_conserves_value() {
        let plan = ConversionPlan::new(20, 4, 2).unwrap();
        assert_eq!(plan.consumed, 20);
        assert_eq!(plan.produced, 10);
        assert_eq!(plan.remainder, 0);
    }

    #[test]
    fn zero_source_count_is_rejected() {
        assert!(ConversionPlan::new(10, 0, 1).is_none());
    }

    #[test]
    fn forward_and_reverse_are_inverse_per_stack() {
        for blocks in 1..=64u32 {
            let items = blocks * 9;
            let forward = ConversionPlan::new(items, 9, 1).unwrap();
            assert_eq!(forward.produced, blocks);
            assert_eq!(forward.remainder, 0);
            let reverse = ConversionPlan::new(forward.produced, 1, 9).unwrap();
            assert_eq!(reverse.produced, items);
            assert_eq!(reverse.remainder, 0);
        }
    }

    #[test]
    fn split_stacks_leaves_partial_last_stack() {
        assert_eq!(split_stacks(9, 64), vec![9]);
        assert_eq!(split_stacks(65, 64), vec![64, 1]);
        assert_eq!(split_stacks(0, 64), Vec::<u32>::new());
    }

    #[test]
    fn split_stacks_clamps_zero_max() {
        assert_eq!(split_stacks(3, 0), vec![1, 1, 1]);
    }

    #[test]
    fn forward_map_keys_input_to_output() {
        let config = config_with(vec![recipe(
            "minecraft:quartz",
            "minecraft:quartz_block",
            4,
            1,
        )]);
        let map = recipe_map(&config, false);
        let conv = map.get("minecraft:quartz").expect("quartz maps forward");
        assert_eq!(conv.target, "minecraft:quartz_block");
        assert_eq!(conv.source_count, 4);
        assert_eq!(conv.target_count, 1);
    }

    #[test]
    fn reverse_map_keys_output_to_input() {
        let config = config_with(vec![recipe(
            "minecraft:quartz",
            "minecraft:quartz_block",
            4,
            1,
        )]);
        let map = recipe_map(&config, true);
        let conv = map
            .get("minecraft:quartz_block")
            .expect("block maps in reverse");
        assert_eq!(conv.target, "minecraft:quartz");
        assert_eq!(conv.source_count, 1);
        assert_eq!(conv.target_count, 4);
    }

    #[test]
    fn zero_count_recipe_is_skipped() {
        let config = config_with(vec![
            recipe("minecraft:quartz", "minecraft:quartz_block", 0, 1),
            recipe("minecraft:coal", "minecraft:coal_block", 9, 1),
        ]);
        let map = recipe_map(&config, false);
        assert!(!map.contains_key("minecraft:quartz"));
        assert!(map.contains_key("minecraft:coal"));
    }

    #[test]
    fn ambiguous_mapping_keeps_first_and_skips_duplicate() {
        let config = config_with(vec![
            recipe("minecraft:quartz", "minecraft:quartz_block", 4, 1),
            recipe("minecraft:quartz", "minecraft:smooth_quartz", 4, 1),
        ]);
        let map = recipe_map(&config, false);
        assert_eq!(
            map.get("minecraft:quartz").unwrap().target,
            "minecraft:quartz_block"
        );
    }

    #[test]
    fn default_recipes_cover_nine_and_four_ratios() {
        let config = CondenseConfig::default();
        let map = recipe_map(&config, false);
        assert_eq!(map.get("minecraft:coal").unwrap().source_count, 9);
        assert_eq!(map.get("minecraft:quartz").unwrap().source_count, 4);
        assert_eq!(map.get("minecraft:snowball").unwrap().source_count, 4);
    }
}
