//! Tablist module - custom header/footer with dynamic placeholders.
//!
//! ## Configuration
//!
//! | Field           | Default | Description                                                          |
//! |-----------------|---------|----------------------------------------------------------------------|
//! | `enabled`       | `false` | Whether this module is active                                       |
//! | `refresh_ticks` | `40`    | Ticks between refreshes (20 = 1s; clamped to a safe minimum)        |
//! | `header`        | `[]`    | Header lines, joined with newlines. Supports placeholders and `MiniMessage` formatting |
//! | `footer`        | `[]`    | Footer lines, joined with newlines. Supports placeholders and `MiniMessage` formatting |
//!
//! Header and footer lines are joined with newlines and support
//! [MiniMessage](https://docs.advntr.dev/minimessage/format.html)
//! formatting tags (resolved after placeholders).
//!
//! ## Efficiency
//!
//! The configured text is compiled once into which placeholders it actually uses,
//! so a refresh only queries the server values it needs. Shared server values are
//! read once per refresh and reused across players, and a player whose rendered
//! header and footer have not changed since the last send is skipped entirely.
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
use crate::utils::placeholders::parse_with_player_component;
use pumpkin_plugin_api::events::{
    EventHandler, EventPriority, EventRef, PlayerJoinEvent, PlayerLeaveEvent,
};
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::scheduler::{cancel_task, schedule_repeating_task};
use pumpkin_plugin_api::{Context, Server};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// Default refresh interval: 40 ticks = 2 seconds.
const DEFAULT_REFRESH_TICKS: u64 = 40;

/// Lower bound on the refresh interval so a misconfiguration cannot spin the task
/// every tick. 20 ticks = 1 second.
const MIN_REFRESH_TICKS: u64 = 20;

thread_local! {
    /// Host task id of the repeating tab-list refresh, if one is scheduled.
    ///
    /// Kept so `on_unload` can cancel the task: an in-place unload or reload must
    /// not leave a stale refresh running, and a reload must not stack a second one.
    static REFRESH_TASK: Cell<Option<u32>> = const { Cell::new(None) };

    /// Last header/footer JSON sent to each player, keyed by UUID.
    ///
    /// Used to skip redundant `set_tab_list_header_footer` calls when a refresh
    /// would render the same components the player already shows. Entries are
    /// dropped when the player leaves so the map cannot grow unbounded.
    static LAST_SENT: RefCell<HashMap<UuidKey, (String, String)>> = RefCell::new(HashMap::new());
}

/// A player UUID used as a cache key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct UuidKey {
    /// High 64 bits of the UUID.
    high: u64,
    /// Low 64 bits of the UUID.
    low: u64,
}

impl UuidKey {
    /// Reads the key from a player.
    fn of(player: &Player) -> Self {
        let uuid = player.as_entity().get_uuid();
        Self {
            high: uuid.high,
            low: uuid.low,
        }
    }
}

/// The configured text compiled down to the placeholders it actually contains.
#[allow(clippy::struct_excessive_bools)]
struct CompiledLine {
    /// The joined source text.
    text: String,
    /// Whether `{player}` occurs.
    uses_player: bool,
    /// Whether `{online}` occurs.
    uses_online: bool,
    /// Whether `{tps}` occurs.
    uses_tps: bool,
    /// Whether `{mspt}` occurs.
    uses_mspt: bool,
}

impl CompiledLine {
    /// Compiles a set of configured lines into one template.
    fn new(lines: &[String]) -> Self {
        let text = lines.join("\n");
        Self {
            uses_player: text.contains("{player}"),
            uses_online: text.contains("{online}"),
            uses_tps: text.contains("{tps}"),
            uses_mspt: text.contains("{mspt}"),
            text,
        }
    }

    /// Whether this line needs any live server value.
    #[cfg(test)]
    fn uses_server(&self) -> bool {
        self.uses_online || self.uses_tps || self.uses_mspt
    }
}

/// Server values resolved once per refresh and shared across all players.
#[derive(Default)]
struct ServerSnapshot {
    /// Rendered `{online}` value, if needed.
    online: Option<String>,
    /// Rendered `{tps}` value, if needed.
    tps: Option<String>,
    /// Rendered `{mspt}` value, if needed.
    mspt: Option<String>,
}

impl ServerSnapshot {
    /// Reads only the values the two templates actually reference.
    fn gather(server: &Server, header: &CompiledLine, footer: &CompiledLine) -> Self {
        let needs = |pick: fn(&CompiledLine) -> bool| pick(header) || pick(footer);
        Self {
            online: needs(|l| l.uses_online).then(|| server.get_player_count().to_string()),
            tps: needs(|l| l.uses_tps).then(|| format!("{:.1}", server.get_tps())),
            mspt: needs(|l| l.uses_mspt).then(|| format!("{:.1}", server.get_mspt())),
        }
    }

    /// Substitutes the shared server placeholders into `text`.
    fn apply(&self, line: &CompiledLine, mut text: String) -> String {
        if line.uses_online
            && let Some(v) = &self.online
        {
            text = text.replace("{online}", v);
        }
        if line.uses_tps
            && let Some(v) = &self.tps
        {
            text = text.replace("{tps}", v);
        }
        if line.uses_mspt
            && let Some(v) = &self.mspt
        {
            text = text.replace("{mspt}", v);
        }
        text
    }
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

        let config: TablistConfig = ConfigManager::section(|m| &m.tablist);
        let interval = config.refresh_ticks.max(MIN_REFRESH_TICKS);

        Self::cancel_refresh_task();
        let task_id = schedule_repeating_task(interval, interval, |server| async move {
            Self::refresh_all(&server);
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

    /// Renders the header and footer for one player from a shared snapshot.
    ///
    /// Returns the rendered JSON pair without sending it, so the caller can decide
    /// whether the player actually needs an update.
    fn render(
        header: &CompiledLine,
        footer: &CompiledLine,
        snapshot: &ServerSnapshot,
        player: &Player,
    ) -> (String, String) {
        (
            Self::render_line(header, snapshot, player),
            Self::render_line(footer, snapshot, player),
        )
    }

    /// Renders a single compiled line into its final JSON form.
    fn render_line(line: &CompiledLine, snapshot: &ServerSnapshot, player: &Player) -> String {
        let text = snapshot.apply(line, line.text.clone());
        let component = if line.uses_player {
            parse_with_player_component(&text, player)
        } else {
            crate::utils::text::parse_minimessage(&text)
        };
        component.to_json()
    }

    /// Sends the rendered header/footer to `player` only if it changed.
    fn apply_to_player(player: &Player, rendered: (String, String)) {
        let key = UuidKey::of(player);
        let unchanged = LAST_SENT.with(|cache| cache.borrow().get(&key) == Some(&rendered));
        if unchanged {
            return;
        }

        let header = pumpkin_plugin_api::text::TextComponent::from_json(&rendered.0)
            .unwrap_or_else(|_| pumpkin_plugin_api::text::TextComponent::text(""));
        let footer = pumpkin_plugin_api::text::TextComponent::from_json(&rendered.1)
            .unwrap_or_else(|_| pumpkin_plugin_api::text::TextComponent::text(""));
        player.set_tab_list_header_footer(header, footer);

        LAST_SENT.with(|cache| {
            cache.borrow_mut().insert(key, rendered);
        });
    }

    /// Refreshes the tab list for every online player using one shared snapshot.
    fn refresh_all(server: &Server) {
        let config: TablistConfig = ConfigManager::section(|m| &m.tablist);
        if !config.enabled {
            return;
        }

        let header = CompiledLine::new(&config.header);
        let footer = CompiledLine::new(&config.footer);
        let snapshot = ServerSnapshot::gather(server, &header, &footer);

        for player in server.get_all_players() {
            let rendered = Self::render(&header, &footer, &snapshot, &player);
            Self::apply_to_player(&player, rendered);
        }
    }

    /// Forgets the cached header/footer for a player who left.
    fn forget(player: &Player) {
        let key = UuidKey::of(player);
        LAST_SENT.with(|cache| {
            cache.borrow_mut().remove(&key);
        });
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

        if !self.enabled() {
            return;
        }

        let config: TablistConfig = ConfigManager::section(|m| &m.tablist);
        let header = CompiledLine::new(&config.header);
        let footer = CompiledLine::new(&config.footer);
        let snapshot = ServerSnapshot::gather(&server, &header, &footer);

        Self::apply_to_player(
            &data.player,
            Self::render(&header, &footer, &snapshot, &data.player),
        );

        for player in server.get_all_players() {
            if UuidKey::of(&player) != UuidKey::of(&data.player) {
                Self::apply_to_player(&player, Self::render(&header, &footer, &snapshot, &player));
            }
        }
    }
}

impl EventHandler<PlayerLeaveEvent> for Tablist {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        Self::forget(&data.player);

        if !self.enabled() {
            return;
        }

        Self::refresh_all(&server);
    }
}

/// Configuration for the tablist mechanics module.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TablistConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// Ticks between refreshes. Clamped to a minimum of 20 (1 second).
    pub refresh_ticks: u64,
    /// Header lines displayed at the top of the tab list, joined with newlines. Supports `MiniMessage` tags. Leave empty to disable.
    pub header: Vec<String>,
    /// Footer lines displayed at the bottom of the tab list, joined with newlines. Supports `MiniMessage` tags. Leave empty to disable.
    pub footer: Vec<String>,
}

impl Default for TablistConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            refresh_ticks: DEFAULT_REFRESH_TICKS,
            header: Vec::new(),
            footer: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CompiledLine, MIN_REFRESH_TICKS};

    #[test]
    fn compiled_line_detects_used_placeholders() {
        let line = CompiledLine::new(&["Hello {player}, {online} online".to_string()]);
        assert!(line.uses_player);
        assert!(line.uses_online);
        assert!(!line.uses_tps);
        assert!(!line.uses_mspt);
        assert!(line.uses_server());
    }

    #[test]
    fn static_line_uses_no_server_values() {
        let line = CompiledLine::new(&["<red>Welcome".to_string()]);
        assert!(!line.uses_player);
        assert!(!line.uses_server());
    }

    #[test]
    fn multi_line_text_is_joined_with_newlines() {
        let line = CompiledLine::new(&["a".to_string(), "b".to_string()]);
        assert_eq!(line.text, "a\nb");
    }

    #[test]
    fn tps_and_mspt_detected() {
        let line = CompiledLine::new(&["TPS {tps} MSPT {mspt}".to_string()]);
        assert!(line.uses_tps);
        assert!(line.uses_mspt);
        assert!(line.uses_server());
    }

    #[test]
    fn refresh_minimum_is_one_second() {
        assert_eq!(MIN_REFRESH_TICKS, 20);
    }
}
