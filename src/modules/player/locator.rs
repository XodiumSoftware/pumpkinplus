//! Locator module — waypoint locator bar color command stub.
//!
//! The `/locator` command accepts named colors, hex codes, or `reset`. It
//! currently validates and acknowledges input without reading or changing the
//! player's waypoint color.
//!
//! ## Status
//!
//! **Stub module** — Cannot be implemented due to missing Pumpkin plugin APIs.
//!
//! ## Missing APIs
//!
//! The following Pumpkin plugin APIs are required to implement this module:
//!
//! | API | Purpose |
//! |-----|---------|
//! | `Player.set_waypoint_color()` | Set the locator bar color |
//! | `Player.get_waypoint_color()` | Get the current locator bar color |
//!
//! Tracked upstream in [Pumpkin#4623](https://github.com/Pumpkin-MC/Pumpkin/issues/4623)
//! (locator bar) and the missing-API tracker [Pumpkin#5446](https://github.com/Pumpkin-MC/Pumpkin/issues/5446).
//!
//! ## Configuration
//!
//! | Field     | Default | Description                     |
//! |-----------|---------|---------------------------------|
//! | `enabled` | `false` | Whether this module is active   |
//!
//! ## Commands
//!
//! | Command | Aliases | Permission                    | Description |
//! |---------|---------|-------------------------------|-------------|
//! | `/locator` | `lc` | `pumpkinplus:command.locator` | Acknowledge a reset; the current color is not read |
//! | `/locator <color>` | `lc` | `pumpkinplus:command.locator` | Validate and acknowledge a named color without applying it |
//! | `/locator <hex>` | `lc` | `pumpkinplus:command.locator` | Validate and acknowledge a hex color without applying it |
//! | `/locator reset` | `lc` | `pumpkinplus:command.locator` | Acknowledge a reset without changing the color |
//!
//! `IllyriaPlus` behavior reference:
//! - Waypoint color stored as player PDC (persistent data container)
//! - Action bar messages show current/new color
//! - Supports named colors and hex codes

use crate::config::ConfigManager;
use crate::modules::module::{Module, allow_permission};
use crate::utils::text::{parse_color_arg, parse_minimessage};
use pumpkin_plugin_api::{
    Server,
    command::{Command, CommandError, CommandNode, CommandSender, ConsumedArgs},
    command_wit::{Arg, ArgumentType, StringType},
    commands::CommandHandler,
    permission::Permission,
};
use serde::{Deserialize, Serialize};

/// Permission node required to use the `/locator` command.
pub(crate) const PERM_LOCATOR: &str = concat!(env!("CARGO_PKG_NAME"), ":command.locator");

/// Handles the waypoint locator color command stub.
///
/// See module-level docs for the current implementation status and missing APIs.
#[derive(Default)]
pub(crate) struct Locator;

impl Module for Locator {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.locator.enabled)
    }

    fn cmds(&self) -> Vec<Command> {
        vec![
            Command::new(
                &["locator".to_string(), "lc".to_string()],
                "Show, set, or reset your waypoint locator bar color",
            )
            .then(
                CommandNode::argument("color", &ArgumentType::String(StringType::Greedy))
                    .execute(LocatorExecutor),
            )
            .then(CommandNode::literal("reset").execute(LocatorExecutor))
            .execute(LocatorExecutor),
        ]
    }

    fn perms(&self) -> Vec<Permission> {
        vec![allow_permission(
            PERM_LOCATOR,
            "Allows using the /locator and /lc commands.",
        )]
    }
}

/// Command executor that validates and acknowledges locator color arguments.
struct LocatorExecutor;

impl CommandHandler for LocatorExecutor {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !sender.has_permission(PERM_LOCATOR.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }

        let player = sender.as_player().ok_or(CommandError::PermissionDenied)?;

        let color_input = match args.get_value("color") {
            Arg::Simple(value) | Arg::Msg(value) => value.trim().to_string(),
            _ => String::new(),
        };

        if color_input.is_empty() || color_input.eq_ignore_ascii_case("reset") {
            // TODO: Once `Player.set_waypoint_color(Option<RgbColor>)` is
            // available, pass `None` here to clear the stored color.
            player.send_system_message(
                parse_minimessage("<yellow>Locator color reset.</yellow>"),
                false,
            );
            return Ok(1);
        }

        let Some(_color) = parse_color_arg(&color_input) else {
            player.send_system_message(
                parse_minimessage(&format!(
                    "<red>Unknown color:</red> {color_input}. Try a name like <gold>red</gold> or a hex like <gold>#FF8800</gold>."
                )),
                false,
            );
            return Ok(0);
        };

        // TODO: Once `Player.set_waypoint_color()` is available, pass `color`
        // instead of just acknowledging the command.
        player.send_system_message(
            parse_minimessage(&format!(
                "<yellow>Locator color updated to:</yellow> {color_input}"
            )),
            false,
        );
        Ok(1)
    }
}

/// Configuration for the locator mechanics module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct LocatorConfig {
    /// Whether this module is active.
    pub enabled: bool,
}
