//! Openable module — synchronizes double doors and adds a knock mechanic to
//! doors, trapdoors, and fence gates.
//!
//! ## Double door sync
//!
//! When a player right-clicks a door that is part of a double door setup, the
//! adjacent door is toggled to match, so both open and close together. This
//! sync only applies to doors; trapdoors and fence gates are not synced.
//!
//! ## Knock
//!
//! When a player left-clicks an openable block (door, trapdoor, or fence gate)
//! while sneaking with an empty main hand, the interaction is cancelled so the
//! block is not damaged, and the vanilla door-knock sound is played.
//!
//! ## Configuration
//!
//! | Field                  | Default                       | Description                                              |
//! |------------------------|-------------------------------|----------------------------------------------------------|
//! | `enabled`              | `false`                       | Whether this module is active                                    |
//! | `sync_enabled`         | `false`                       | Whether double door sync is enabled                              |
//! | `sync_gamemodes`       | `["Survival", "Adventure"]`   | Gamemodes that trigger sync                                      |
//! | `sync_actions`         | `["RightClickBlock"]`         | Actions that trigger sync                                        |
//! | `sync_sneaking_required` | `false`                     | Whether the player must be sneaking to trigger sync              |
//! | `knock_enabled`        | `false`                       | Whether sneaking left-click knock is enabled                    |
//! | `knock_gamemodes`      | `["Survival", "Adventure"]`   | Gamemodes allowed to knock                                       |
//! | `knock_actions`        | `["LeftClickBlock"]`          | Actions that trigger knock                                       |
//! | `knock_sneaking_required` | `true`                     | Whether the player must be sneaking to knock                     |
//!
//! ## Permissions
//!
//! | Node | Default | Description |
//! |------|---------|-------------|
//! | `pumpkinplus:openable.sync`  | allow | Allows triggering double-door sync |
//! | `pumpkinplus:openable.knock` | allow | Allows knocking on openable blocks |
//!
//! Both nodes default to `allow`, so players can use the mechanics out of the
//! box. To restrict them, deny the node via a permissions-management plugin.

use crate::config::ConfigManager;
use crate::modules::module::{Module, allow_permission};
use crate::utils::block::{door_open_pair, is_door, is_double_door_pair, is_openable};
use crate::{GameMode, InteractAction};
use pumpkin_plugin_api::common::Hand;
use pumpkin_plugin_api::events::{EventHandler, EventPriority, EventRef, PlayerInteractEvent};
use pumpkin_plugin_api::host::world::BlockFlags;
use pumpkin_plugin_api::permission::Permission;
use pumpkin_plugin_api::wit::pumpkin::plugin::sounds;
use pumpkin_plugin_api::world::{BlockPos, World, block_state_to_info};
use pumpkin_plugin_api::{Context, Server};
use serde::{Deserialize, Serialize};

/// Permission node required to trigger double-door sync.
pub(crate) const PERM_SYNC: &str = concat!(env!("CARGO_PKG_NAME"), ":openable.sync");

/// Permission node required to knock on openable blocks.
pub(crate) const PERM_KNOCK: &str = concat!(env!("CARGO_PKG_NAME"), ":openable.knock");

/// Sound played when a player knocks on an openable block.
const KNOCK_SOUND: sounds::Sound = sounds::Sound::EntityZombieAttackWoodenDoor;

/// Handles openable block synchronization and door knocking.
#[derive(Default)]
pub(crate) struct Openable;

impl Module for Openable {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.openable.enabled)
    }

    fn perms(&self) -> Vec<Permission> {
        vec![
            allow_permission(PERM_SYNC, "Allows the player to trigger double-door sync"),
            allow_permission(PERM_KNOCK, "Allows the player to knock on openable blocks"),
        ]
    }

    fn events(&self, context: &Context) {
        self.register_event::<PlayerInteractEvent>(context, EventPriority::Normal, true);
    }
}

impl EventHandler<PlayerInteractEvent> for Openable {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        if !self.enabled() {
            return;
        }

        let Ok(data) = event.get() else {
            return;
        };

        if data.cancelled {
            return;
        }

        let config: OpenableConfig = ConfigManager::section(|m| &m.openable);

        let action = InteractAction::from(data.action);

        if config.knock_enabled && action.matches_config(&config.knock_actions) {
            if !data.player.has_permission(PERM_KNOCK.to_string()).await {
                return;
            }
            handle_knock(&event, data, &config);
            return;
        }

        if config.sync_enabled && action.matches_config(&config.sync_actions) {
            if !data.player.has_permission(PERM_SYNC.to_string()).await {
                return;
            }
            handle_sync(&event, data, &config).await;
        }
    }
}

/// Handles the double-door sync interaction.
///
/// The clicked door's current `open` bit decides the direction: closed opens both,
/// open closes both. Each door resolves its own target from its own properties, so
/// only the `open` flag changes and the adjacent door keeps its own facing, half and
/// hinge rather than inheriting the clicked door's state.
async fn handle_sync(
    event: &EventRef<'_, PlayerInteractEvent>,
    data: PlayerInteractEvent,
    config: &OpenableConfig,
) {
    let gamemode = GameMode::from(data.player.get_gamemode());
    if !gamemode.matches_config(&config.sync_gamemodes) {
        return;
    }

    if config.sync_sneaking_required && !data.player.as_entity().is_sneaking() {
        return;
    }

    let Some(clicked_pos) = data.clicked_pos else {
        return;
    };

    let world = data.player.get_world();

    let clicked_state_id = world.get_block_state_id(clicked_pos);
    let Some(clicked_info) = block_state_to_info(clicked_state_id) else {
        return;
    };

    if !is_door(&clicked_info) {
        return;
    }

    let Some(adjacent_pos) = find_adjacent_door(&world, clicked_pos) else {
        return;
    };

    let adjacent_state_id = world.get_block_state_id(adjacent_pos);
    let Some(adjacent_info) = block_state_to_info(adjacent_state_id) else {
        return;
    };

    if !is_door(&adjacent_info) || !is_double_door_pair(&clicked_info, &adjacent_info) {
        return;
    }

    let Some((clicked_closed, clicked_open)) = door_open_pair(&clicked_info) else {
        return;
    };
    let Some((adjacent_closed, adjacent_open)) = door_open_pair(&adjacent_info) else {
        return;
    };

    let opening = clicked_state_id == clicked_closed;
    if !opening && clicked_state_id != clicked_open {
        return;
    }

    let clicked_target = if opening {
        clicked_open
    } else {
        clicked_closed
    };
    let adjacent_target = if opening {
        adjacent_open
    } else {
        adjacent_closed
    };

    let _ = event.set(PlayerInteractEvent {
        cancelled: true,
        ..data
    });

    let flags = BlockFlags::NOTIFY_NEIGHBORS | BlockFlags::NOTIFY_LISTENERS;

    for (pos, current_id, target_id) in [
        (clicked_pos, clicked_state_id, clicked_target),
        (adjacent_pos, adjacent_state_id, adjacent_target),
    ] {
        if current_id != target_id {
            world.set_block_state(pos, target_id, flags).await;
        }
    }
}

/// Handles the door-knock interaction.
fn handle_knock(
    event: &EventRef<'_, PlayerInteractEvent>,
    data: PlayerInteractEvent,
    config: &OpenableConfig,
) {
    let gamemode = GameMode::from(data.player.get_gamemode());
    if !gamemode.matches_config(&config.knock_gamemodes) {
        return;
    }

    let is_sneaking = data.player.as_entity().is_sneaking();
    if config.knock_sneaking_required && !is_sneaking {
        return;
    }

    let hand_item = data.player.get_item_in_hand(Hand::Right);
    if hand_item.is_some() {
        return;
    }

    let Some(clicked_pos) = data.clicked_pos else {
        return;
    };

    let world = data.player.get_world();

    let clicked_state_id = world.get_block_state_id(clicked_pos);
    let Some(clicked_info) = block_state_to_info(clicked_state_id) else {
        return;
    };

    if !is_openable(&clicked_info) {
        return;
    }

    let _ = event.set(PlayerInteractEvent {
        cancelled: true,
        ..data
    });

    world.play_sound(
        KNOCK_SOUND,
        sounds::SoundCategory::Blocks,
        block_center(clicked_pos),
        1.0,
        1.0,
    );
}

/// Returns the center of `pos`, which is where a sound is played from.
fn block_center(pos: BlockPos) -> (f64, f64, f64) {
    (
        f64::from(pos.x) + 0.5,
        f64::from(pos.y) + 0.5,
        f64::from(pos.z) + 0.5,
    )
}

/// Searches the four horizontal neighbors for another door block.
fn find_adjacent_door(world: &World, pos: BlockPos) -> Option<BlockPos> {
    let neighbors = [
        BlockPos {
            x: pos.x + 1,
            y: pos.y,
            z: pos.z,
        },
        BlockPos {
            x: pos.x - 1,
            y: pos.y,
            z: pos.z,
        },
        BlockPos {
            x: pos.x,
            y: pos.y,
            z: pos.z + 1,
        },
        BlockPos {
            x: pos.x,
            y: pos.y,
            z: pos.z - 1,
        },
    ];

    for neighbor in &neighbors {
        let state_id = world.get_block_state_id(*neighbor);
        if block_state_to_info(state_id).is_some_and(|info| is_door(&info)) {
            return Some(*neighbor);
        }
    }

    None
}

/// Configuration for the openable mechanics module.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct OpenableConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// Whether double door sync is enabled.
    pub sync_enabled: bool,
    /// List of gamemodes allowed to trigger door sync. Use variant names like "Survival", "Creative", etc. Leave empty to allow all.
    pub sync_gamemodes: Vec<GameMode>,
    /// List of interaction actions that trigger door sync. Use variant names like `RightClickBlock`, `RightClickAir`, etc. Leave empty to allow all.
    pub sync_actions: Vec<InteractAction>,
    /// Whether the player must be sneaking to trigger door sync.
    pub sync_sneaking_required: bool,
    /// Whether sneaking left-click knock is enabled.
    pub knock_enabled: bool,
    /// List of gamemodes allowed to knock on doors. Leave empty to allow all.
    pub knock_gamemodes: Vec<GameMode>,
    /// List of interaction actions that trigger knocking. Use variant names like `LeftClickBlock`, `RightClickBlock`, etc. Leave empty to allow all.
    pub knock_actions: Vec<InteractAction>,
    /// Whether the player must be sneaking to knock.
    pub knock_sneaking_required: bool,
}

impl Default for OpenableConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            sync_enabled: false,
            sync_gamemodes: vec![GameMode::Survival, GameMode::Adventure],
            sync_actions: vec![InteractAction::RightClickBlock],
            sync_sneaking_required: false,
            knock_enabled: false,
            knock_gamemodes: vec![GameMode::Survival, GameMode::Adventure],
            knock_actions: vec![InteractAction::LeftClickBlock],
            knock_sneaking_required: true,
        }
    }
}
