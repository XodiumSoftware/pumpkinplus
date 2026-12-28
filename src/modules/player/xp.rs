//! XP module — convert experience to experience bottles.
//!
//! When a player right-clicks an enchanting table while holding a glass bottle,
//! 11 XP points are consumed and converted into an experience bottle.
//!
//! ## Mechanics
//!
//! The cost is 11 raw points, not a level, so a player part-way through a level can still
//! convert. The bottle goes into the inventory, and if the inventory is full it drops at the
//! player's feet rather than being lost.
//!
//! ## Permissions
//!
//! | Node | Default | Description |
//! |------|---------|-------------|
//! | `pumpkinplus:xp.bottle` | allow | Allows converting XP into experience bottles |
//!
//! ## Configuration
//!
//! | Field     | Default | Description                     |
//! |-----------|---------|---------------------------------|
//! | `enabled` | `false` | Whether this module is active   |
//!
//! `IllyriaPlus` behavior reference:
//! - On `PlayerInteractEvent`: if clicked enchanting table with glass bottle,
//!   consume 11 XP and give experience bottle
//! - Costs 11 XP points (not levels)
//! - Bottle drops at player location if inventory is full

use crate::config::ConfigManager;
use crate::modules::module::{Module, allow_permission};
use pumpkin_plugin_api::common::Hand;
use pumpkin_plugin_api::events::{EventHandler, EventPriority, EventRef, PlayerInteractEvent};
use pumpkin_plugin_api::host::event::InteractAction;
use pumpkin_plugin_api::permission::Permission;
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::{Context, ItemStack, Server};
use serde::{Deserialize, Serialize};

/// Permission node required to convert XP into experience bottles.
pub(crate) const PERM_XP_BOTTLE: &str = concat!(env!("CARGO_PKG_NAME"), ":xp.bottle");

/// Cost in raw XP points (not levels) to produce one experience bottle.
pub(crate) const XP_PER_BOTTLE: i32 = 11;

/// Registry key of the block that consumes the conversion.
const ENCHANTING_TABLE: &str = "minecraft:enchanting_table";

/// Registry key of the item the player must hold.
const GLASS_BOTTLE: &str = "minecraft:glass_bottle";

/// Registry key of the item produced.
const EXPERIENCE_BOTTLE: &str = "minecraft:experience_bottle";

/// Handles XP to bottle conversion.
#[derive(Default)]
pub(crate) struct Xp;

impl Module for Xp {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.xp.enabled)
    }

    fn perms(&self) -> Vec<Permission> {
        vec![allow_permission(
            PERM_XP_BOTTLE,
            "Allows converting XP into experience bottles.",
        )]
    }

    fn events(&self, context: &Context) {
        self.register_event::<PlayerInteractEvent>(context, EventPriority::Normal, true);
    }
}

impl EventHandler<PlayerInteractEvent> for Xp {
    /// Converts 11 XP into an experience bottle on a valid enchanting-table click.
    ///
    /// The hand stack is revalidated immediately before consumption because it may
    /// have changed while the permission check awaited: a different item is never
    /// consumed as a glass bottle. Every precondition is rechecked before any
    /// mutation, so the conversion happens in full or not at all, and a committed
    /// conversion cancels the normal block interaction so the enchanting GUI does
    /// not also open.
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        if !self.enabled() {
            return;
        }

        let Ok(data) = event.get() else { return };

        if data.cancelled {
            return;
        }

        if !matches!(data.action, InteractAction::RightClickBlock) || data.block != ENCHANTING_TABLE
        {
            return;
        }

        let Some(bottle) = data.player.get_item_in_hand(data.hand) else {
            return;
        };
        if bottle.get_registry_key().await != GLASS_BOTTLE {
            return;
        }

        if !data.player.has_permission(PERM_XP_BOTTLE.to_string()).await {
            return;
        }

        let points = data.player.get_experience_points();
        if points < XP_PER_BOTTLE {
            return;
        }

        let Some(current) = data.player.get_item_in_hand(data.hand) else {
            return;
        };
        if current.get_registry_key().await != GLASS_BOTTLE {
            return;
        }
        let count = current.get_count().await;
        if count == 0 {
            return;
        }

        data.player.add_experience_points(-XP_PER_BOTTLE).await;
        consume_one_bottle(&data.player, data.hand).await;
        give_or_drop_bottle(&data.player).await;

        let _ = event.set(PlayerInteractEvent {
            cancelled: true,
            ..data
        });
    }
}

/// Removes one glass bottle from `hand`, clearing the slot when it was the last one.
async fn consume_one_bottle(player: &Player, hand: Hand) {
    let Some(bottle) = player.get_item_in_hand(hand) else {
        return;
    };

    let count = bottle.get_count().await;
    if count > 1 {
        bottle.set_count(count - 1).await;
    } else {
        player.set_item_in_hand(hand, None).await;
    }
}

/// Gives the player an experience bottle, dropping it at their feet if the inventory is full.
async fn give_or_drop_bottle(player: &Player) {
    let leftover = player
        .get_inventory()
        .as_inventory()
        .add_item(ItemStack::new(EXPERIENCE_BOTTLE, 1))
        .await;

    if let Some(leftover) = leftover {
        player
            .get_world()
            .drop_item(player.get_position(), leftover)
            .await;
    }
}

/// Configuration for the XP mechanics module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct XpConfig {
    /// Whether this module is active.
    pub enabled: bool,
}
