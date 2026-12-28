//! Tablist module - custom header/footer with dynamic placeholders.
//!
//! ## Configuration
//!
//! | Field     | Default | Description                                                          |
//! |-----------|---------|----------------------------------------------------------------------|
//! | `enabled` | `false` | Whether this module is active                                       |
//! | `header`  | `[]`    | Header lines, joined with newlines. Supports placeholders and `MiniMessage` formatting |
//! | `footer`  | `[]`    | Footer lines, joined with newlines. Supports placeholders and `MiniMessage` formatting |
//!
//! Header and footer lines are joined with newlines and support
//! [MiniMessage](https://docs.advntr.dev/minimessage/format.html)
//! formatting tags (resolved after placeholders).
//!
//! ## Placeholders
//!
//! | Placeholder | Description                    | Example Output |
//! |-------------|--------------------------------|----------------|
//! | `{player}`  | Current player's name            | `Notch`        |
//! | `{online}`  | Number of online players         | `42`           |
//! | `{tps}`     | Server TPS (ticks per second)    | `20.0`         |
//! | `{mspt}`    | Milliseconds per tick            | `5.2`          |

use crate::config::ConfigManager;
use crate::modules::module::Module;
use crate::utils::placeholders::replace_all_placeholders;
use crate::utils::text::parse_minimessage;
use pumpkin_plugin_api::events::{
    EventHandler, EventPriority, EventRef, PlayerJoinEvent, PlayerLeaveEvent,
};
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::scheduler::{cancel_task, schedule_repeating_task};
use pumpkin_plugin_api::{Context, Server};
use serde::{Deserialize, Serialize};
use std::cell::Cell;

/// Refresh interval for live tab-list placeholders such as `{tps}` and `{mspt}`.
/// 40 ticks = 2 seconds.
const REFRESH_TICKS: u64 = 40;

thread_local! {
    /// Host task id of the repeating tab-list refresh, if one is scheduled.
    ///
    /// Kept so `on_unload` can cancel the task: an in-place unload or reload must
    /// not leave a stale refresh running, and a reload must not stack a second one.
    static REFRESH_TASK: Cell<Option<u32>> = const { Cell::new(None) };
}

/// Handles tab-list mechanics, including custom messages.
#[derive(Default)]
pub(crate) struct Tablist;

impl Module for Tablist {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.tablist.enabled)
    }

    fn events(&self, context: &Context) {
        self.register_event::<PlayerJoinEvent>(context, EventPriority::Normal, true);
        self.register_event::<PlayerLeaveEvent>(context, EventPriority::Normal, true);

        Self::cancel_refresh_task();
        let task_id = schedule_repeating_task(REFRESH_TICKS, REFRESH_TICKS, |server| async move {
            Self::update_tablist_for_all_players(&server);
        });
        REFRESH_TASK.with(|slot| slot.set(Some(task_id)));
    }
}

impl Tablist {
    /// Cancels the repeating tab-list refresh task, if one is scheduled.
    ///
    /// Called before scheduling a fresh task and from `Plugin::on_unload`, so a
    /// reload never leaves duplicate periodic updates and teardown stops the
    /// refresh instead of leaking it.
    pub(crate) fn cancel_refresh_task() {
        REFRESH_TASK.with(|slot| {
            if let Some(task_id) = slot.take() {
                cancel_task(task_id);
            }
        });
    }
    /// Applies the configured header and footer to a single player,
    /// resolving placeholders for that player.
    fn update_tablist_for_player(config: &TablistConfig, server: &Server, player: &Player) {
        let header = parse_minimessage(&replace_all_placeholders(
            &config.header.join("\n"),
            server,
            player,
        ));
        let footer = parse_minimessage(&replace_all_placeholders(
            &config.footer.join("\n"),
            server,
            player,
        ));
        player.set_tab_list_header_footer(header, footer);
    }

    /// Refreshes the tab list header and footer for every online player.
    fn update_tablist_for_all_players(server: &Server) {
        let config: TablistConfig = ConfigManager::section(|m| &m.tablist);

        if !config.enabled {
            return;
        }

        for player in server.get_all_players() {
            Self::update_tablist_for_player(&config, server, &player);
        }
    }
}

impl EventHandler<PlayerJoinEvent> for Tablist {
    #[expect(
        clippy::unused_async_trait_impl,
        reason = "EventHandler::handle is async by the trait; tab-list updates are sync"
    )]
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(data) = event.get() else {
            return;
        };
        let config: TablistConfig = ConfigManager::section(|m| &m.tablist);

        if !self.enabled() {
            return;
        }

        Self::update_tablist_for_player(&config, &server, &data.player);

        for player in server.get_all_players() {
            if player.get_display_name().get_text() != data.player.get_display_name().get_text() {
                Self::update_tablist_for_player(&config, &server, &player);
            }
        }
    }
}

impl EventHandler<PlayerLeaveEvent> for Tablist {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(_data) = event.get() else {
            return;
        };
        if !self.enabled() {
            return;
        }

        Self::update_tablist_for_all_players(&server);
    }
}

/// Configuration for the tablist mechanics module.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub(crate) struct TablistConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// Header lines displayed at the top of the tab list, joined with newlines. Supports `MiniMessage` tags. Leave empty to disable.
    pub header: Vec<String>,
    /// Footer lines displayed at the bottom of the tab list, joined with newlines. Supports `MiniMessage` tags. Leave empty to disable.
    pub footer: Vec<String>,
}
