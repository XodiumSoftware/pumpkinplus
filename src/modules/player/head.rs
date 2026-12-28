//! Head module — planned rare player head drops on death.
//!
//! The intended mechanic gives a player a small chance (1%) to drop their head
//! as a player skull item with their profile texture. The current handler does
//! not drop a head.
//!
//! ## Status
//!
//! **Stub module** — Event handler and permission gate are wired; the head drop itself is
//! blocked, but not on the API the old note named.
//!
//! ## What is available
//!
//! | API | Status |
//! |-----|--------|
//! | `World.drop_item(pos, stack)` | Available for spawning the head once its position and profile are available |
//! | `ItemStack` with the `profile` data component | Component exists, but `set_component` takes raw `list<u8>` with no encoder |
//! | Player skin properties (`get_profile_properties`) | Not in 0.3.0 — needs the `feat/plugin-api-player-profile` branch |
//! | Random source | Not in 0.3.0 — `rand` gets no entropy under WASI; needs `feat/plugin-api-random` |
//! | Death position | `player-death-event` carries no position or world, only `player` |
//!
//! Tracked upstream in [Pumpkin#5446](https://github.com/Pumpkin-MC/Pumpkin/issues/5446)
//! (random source, entity death drop hook, typed data components).
//!
//! ## Permissions
//!
//! | Node | Default | Description |
//! |------|---------|-------------|
//! | `pumpkinplus:head.drop` | allow | Permission gate for the planned head drop |
//!
//! ## Configuration
//!
//! | Field     | Default | Description                     |
//! |-----------|---------|---------------------------------|
//! | `enabled` | `false` | Whether this module is active   |
//!
//! `IllyriaPlus` behavior reference:
//! - On `PlayerDeathEvent`: 1% chance to drop player head with skin texture
//! - Uses `ItemStack.of(Material.PLAYER_HEAD)` with `ResolvableProfile` data component

use crate::config::ConfigManager;
use crate::modules::module::{Module, allow_permission};
use pumpkin_plugin_api::events::{EventHandler, EventPriority, EventRef, PlayerDeathEvent};
use pumpkin_plugin_api::permission::Permission;
use pumpkin_plugin_api::{Context, Server};
use serde::{Deserialize, Serialize};

/// Permission gate checked before the planned player head drop.
pub(crate) const PERM_HEAD_DROP: &str = concat!(env!("CARGO_PKG_NAME"), ":head.drop");

/// Handles player death events for the planned head drop mechanic.
///
/// See module-level docs for the current implementation status and missing APIs.
#[derive(Default)]
pub(crate) struct Head;

impl Module for Head {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.head.enabled)
    }

    fn perms(&self) -> Vec<Permission> {
        vec![allow_permission(
            PERM_HEAD_DROP,
            "Allows this player's head to drop on death.",
        )]
    }

    fn events(&self, context: &Context) {
        self.register_event::<PlayerDeathEvent>(context, EventPriority::Normal, true);
    }
}

impl EventHandler<PlayerDeathEvent> for Head {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerDeathEvent>) {
        if !self.enabled() {
            return;
        }

        let Ok(data) = event.get() else { return };

        if data.player.has_permission(PERM_HEAD_DROP.to_string()).await {
            // Blocked on three things, none of which is the drop call:
            //   1. Random source for the 1% roll. `rand` gets no entropy under WASI; the
            //      `feat/plugin-api-random` branch adds a world random source.
            //   2. Skin properties. `get_profile_properties` is on the
            //      `feat/plugin-api-player-profile` branch; even then the `profile` data
            //      component is set through `set_component(.., list<u8>)` with no encoder,
            //      so the skull cannot yet be given a resolvable profile.
            //   3. A death position. `player-death-event` carries only `player`, so the
            //      drop would have to guess where the player died.
            //
            // The drop itself is ready: `player.get_world().drop_item(pos, stack)` exists.
        }
    }
}

/// Configuration for the head mechanics module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct HeadConfig {
    /// Whether this module is active.
    pub enabled: bool,
}
