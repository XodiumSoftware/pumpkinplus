//! Messages module - custom join, leave, kick, and death messages.
//!
//! ## Configuration
//!
//! | Field         | Default | Description                                                        |
//! |---------------|---------|--------------------------------------------------------------------|
//! | `enabled`     | `false` | Whether this module is active                                      |
//! | `join_msg`    | `""`    | Message broadcast when a player joins                              |
//! | `leave_msg`   | `""`    | Message broadcast when a player leaves                             |
//! | `kick_msg`    | `""`    | Message shown when a player is kicked during login                 |
//! | `death_msg`   | `""`    | Message broadcast when a player dies                               |
//!
//! All message fields support [MiniMessage](https://docs.advntr.dev/minimessage/format.html)
//! formatting tags (resolved after placeholders).
//!
//! ## Placeholders
//!
//! | Placeholder | Available in                                     |
//! |-------------|--------------------------------------------------|
//! | `{player}`  | `join_msg`, `leave_msg`, `kick_msg`, `death_msg` |

use crate::config::ConfigManager;
use crate::modules::module::Module;
use crate::utils::placeholders::parse_with_player_component;
use pumpkin_plugin_api::events::{
    EventHandler, EventPriority, EventRef, PlayerDeathEvent, PlayerJoinEvent, PlayerLeaveEvent,
    PlayerLoginEvent,
};
use pumpkin_plugin_api::{Context, Server};
use serde::{Deserialize, Serialize};

/// Handles player join, leave, and kick messages.
#[derive(Default)]
pub(crate) struct Messages;

impl Module for Messages {
    fn enabled(&self) -> bool {
        ConfigManager::get().is_some_and(|cm| cm.mechanics.messages.enabled)
    }

    fn events(&self, context: &Context) {
        self.register_event::<PlayerJoinEvent>(context, EventPriority::Highest, true);
        self.register_event::<PlayerLeaveEvent>(context, EventPriority::Highest, true);
        self.register_event::<PlayerLoginEvent>(context, EventPriority::Highest, true);
        self.register_event::<PlayerDeathEvent>(context, EventPriority::Highest, true);
    }
}

impl EventHandler<PlayerJoinEvent> for Messages {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(data) = event.get() else { return };
        let config: MessagesConfig =
            ConfigManager::get().map_or_else(Default::default, |cm| cm.mechanics.messages);
        if config.join_msg.is_empty() {
            return;
        }
        let join_message = parse_with_player_component(&config.join_msg, &data.player);
        let _ = event.set(PlayerJoinEvent {
            join_message,
            ..data
        });
    }
}

impl EventHandler<PlayerLeaveEvent> for Messages {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(data) = event.get() else { return };
        let config: MessagesConfig =
            ConfigManager::get().map_or_else(Default::default, |cm| cm.mechanics.messages);
        if config.leave_msg.is_empty() {
            return;
        }
        let leave_message = parse_with_player_component(&config.leave_msg, &data.player);
        let _ = event.set(PlayerLeaveEvent {
            leave_message,
            ..data
        });
    }
}

impl EventHandler<PlayerLoginEvent> for Messages {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLoginEvent>) {
        let Ok(data) = event.get() else { return };
        let config: MessagesConfig =
            ConfigManager::get().map_or_else(Default::default, |cm| cm.mechanics.messages);
        if config.kick_msg.is_empty() {
            return;
        }
        let kick_message = parse_with_player_component(&config.kick_msg, &data.player);
        let _ = event.set(PlayerLoginEvent {
            kick_message,
            ..data
        });
    }
}

impl EventHandler<PlayerDeathEvent> for Messages {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerDeathEvent>) {
        let Ok(data) = event.get() else { return };
        let config: MessagesConfig =
            ConfigManager::get().map_or_else(Default::default, |cm| cm.mechanics.messages);
        if config.death_msg.is_empty() {
            return;
        }
        let death_message = parse_with_player_component(&config.death_msg, &data.player);
        let _ = event.set(PlayerDeathEvent {
            death_message,
            ..data
        });
    }
}

/// Configuration for the messages module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct MessagesConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// Message broadcast when a player joins. Use `{player}` as a placeholder for the player's name. Supports `MiniMessage` tags. Leave empty to disable.
    pub join_msg: String,
    /// Message broadcast when a player leaves. Use `{player}` as a placeholder for the player's name. Supports `MiniMessage` tags. Leave empty to disable.
    pub leave_msg: String,
    /// Message shown to the player when they are kicked during login. Use `{player}` as a placeholder for the player's name. Supports `MiniMessage` tags. Leave empty to disable.
    pub kick_msg: String,
    /// Message broadcast when a player dies. Use `{player}` as a placeholder for the player's name. Supports `MiniMessage` tags. Leave empty to disable.
    pub death_msg: String,
}
