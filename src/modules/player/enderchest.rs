//! Enderchest module - portable per-player enderchest access.
//!
//! ## Configuration
//!
//! | Field       | Default                     | Description                               |
//! |-------------|-----------------------------|-------------------------------------------|
//! | `enabled`   | `false`                     | Whether this module is active             |
//! | `gamemodes` | `["Survival", "Adventure"]` | Gamemodes allowed to use enderchests      |
//! | `actions`   | `["RightClickAir"]`         | Interaction actions that trigger the GUI  |
//! | `hand`      | `["Right"]`                 | Hands the ender chest item can be held in |
//!
//! ## Permissions
//!
//! | Node | Default | Description |
//! |------|---------|-------------|
//! | `pumpkinplus:enderchest.use` | allow | Allows opening the enderchest via right-click |
//!
//! Note: the permission node uses the `enderchest.use` subpath rather than
//! `command.*` because this mechanic is event-driven, not command-driven.
//!
//! ## Mechanics
//!
//! When a player right-clicks in the air while holding an ender chest item,
//! their personal ender chest inventory screen is opened. This makes the ender
//! chest portable.

use crate::config::ConfigManager;
use crate::modules::module::Module;
use crate::{GameMode, InteractAction, MirrorHand};
use pumpkin_plugin_api::events::{EventHandler, EventPriority, EventRef, PlayerInteractEvent};
use pumpkin_plugin_api::permission::{Permission, PermissionDefault};
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::{Context, Server};
use serde::{Deserialize, Serialize};

/// Permission node required to open the enderchest via the item interaction.
pub(crate) const PERM_ENDERCHEST: &str = concat!(env!("CARGO_PKG_NAME"), ":enderchest.use");

/// Handles enderchest mechanics.
#[derive(Default)]
pub(crate) struct Enderchest;

impl Module for Enderchest {
    fn enabled(&self) -> bool {
        ConfigManager::get().is_some_and(|cm| cm.mechanics.enderchest.enabled)
    }

    fn perms(&self) -> Vec<Permission> {
        vec![Permission {
            node: PERM_ENDERCHEST.into(),
            description: "Allows opening the enderchest via the item interaction.".into(),
            default: PermissionDefault::Allow,
            children: Vec::new(),
        }]
    }

    fn events(&self, context: &Context) {
        self.register_event::<PlayerInteractEvent>(context, EventPriority::Normal, true);
    }
}

impl EventHandler<PlayerInteractEvent> for Enderchest {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        if !self.enabled() {
            return;
        }

        let config: EnderchestConfig =
            ConfigManager::get().map_or_else(Default::default, |cm| cm.mechanics.enderchest);

        let Ok(data) = event.get() else { return };

        let action = InteractAction::from(data.action);
        if !action.matches_config(&config.actions) {
            return;
        }

        let gamemode = GameMode::from(data.player.get_gamemode());
        if !gamemode.matches_config(&config.gamemodes) {
            return;
        }

        if !data
            .player
            .has_permission(PERM_ENDERCHEST.to_string())
            .await
        {
            return;
        }

        if !holding_ender_chest(&data.player, &config.hand).await {
            return;
        }

        data.player.open_ender_chest().await;

        let _ = event.set(PlayerInteractEvent {
            cancelled: true,
            ..data
        });
    }
}

/// Returns whether the player is holding an ender chest item in a hand
/// permitted by the config, reading item data only for those hands.
async fn holding_ender_chest(player: &Player, allowed: &[MirrorHand]) -> bool {
    for hand in [MirrorHand::Right, MirrorHand::Left] {
        if !hand.matches_config(allowed) {
            continue;
        }
        if let Some(item) = player.get_item_in_hand(hand.into())
            && item.get_registry_key().await == "minecraft:ender_chest"
        {
            return true;
        }
    }
    false
}

/// Configuration for the enderchest mechanics module.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct EnderchestConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// List of gamemodes allowed to use enderchests. Use variant names like "Survival", "Creative", etc. Leave empty to allow all.
    pub gamemodes: Vec<GameMode>,
    /// List of interaction actions that trigger opening the enderchest. Use variant names like `RightClickBlock`, `RightClickAir`, etc. Leave empty to allow all.
    pub actions: Vec<InteractAction>,
    /// Which hands the ender chest item can be held in to trigger the GUI.
    /// Use variant names like "Left" or "Right". Leave empty to allow either hand.
    pub hand: Vec<MirrorHand>,
}

impl Default for EnderchestConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            gamemodes: vec![GameMode::Survival, GameMode::Adventure],
            actions: vec![InteractAction::RightClickAir],
            hand: vec![MirrorHand::Right],
        }
    }
}
