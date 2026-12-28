//! Nickname module — set player nicknames via a chat command.
//!
//! ## Commands
//!
//! | Command              | Aliases | Permission                     | Description                          |
//! |----------------------|---------|--------------------------------|--------------------------------------|
//! | `/nickname <text>`   | `nick`  | `pumpkinplus:command.nickname` | Set your nickname                    |
//! | `/nickname`          | `nick`  | `pumpkinplus:command.nickname` | Clear your nickname                  |
//! | `/nickname clear`    | `nick`  | `pumpkinplus:command.nickname` | Clear your nickname                  |
//!
//! ## Permissions
//!
//! | Node | Default | Description |
//! |------|---------|-------------|
//! | `pumpkinplus:command.nickname` | allow | Set or clear your own nickname |
//! | `pumpkinplus:nickname.format` | allow | Use `MiniMessage` formatting tags in a nickname |
//! | `pumpkinplus:nickname.others` | op | Change another player's nickname |
//!
//! ## Configuration
//!
//! | Field          | Default | Description                                          |
//! |----------------|---------|------------------------------------------------------|
//! | `enabled`      | `false` | Whether this module is active                        |
//! | `max_length`   | `24`    | Maximum visible length of a nickname (0 = unlimited) |
//! | `allow_formatting` | `true` | Whether `MiniMessage` tags are allowed at all      |
//!
//! ## Mechanics
//!
//! - `/nickname <text>` — sets your nickname. When formatting is enabled and the
//!   player holds `pumpkinplus:nickname.format`, [MiniMessage](https://docs.advntr.dev/minimessage/format.html)
//!   tags are honored (e.g. `/nick <red><bold>Illyrius`).
//! - `/nickname` with no argument, or `/nickname clear`, removes your nickname.
//! - Nicknames are persisted on the player's entity via `PersistentDataHolder`.
//! - On join, the stored nickname is re-validated against the current policy before
//!   being applied, so a name that no longer complies is not restored.

use crate::utils::text::{has_markup, parse_minimessage, visible_text};
use crate::{
    config::ConfigManager,
    modules::module::{Module, allow_permission},
};
use pumpkin_plugin_api::permission::{PermissionDefault, PermissionLevel};
use pumpkin_plugin_api::{
    Context, PersistentDataHolder, Server,
    command::{Command, CommandError, CommandNode, CommandSender, ConsumedArgs},
    command_wit::{Arg, ArgumentType, StringType},
    commands::CommandHandler,
    events::{EventHandler, EventPriority, EventRef, PlayerJoinEvent},
    permission::Permission,
    player::Player,
    text::TextComponent,
};
use serde::{Deserialize, Serialize};

/// Plugin namespace for persistent data keys.
pub(crate) const DATA_NAMESPACE: &str = "pumpkinplus";
/// Persistent data key storing a player's nickname.
pub(crate) const NICKNAME_KEY: &str = "nickname";

/// Permission node required to use the `/nickname` command.
pub(crate) const PERM_NICKNAME: &str = concat!(env!("CARGO_PKG_NAME"), ":command.nickname");
/// Permission node required to use formatting tags in a nickname.
pub(crate) const PERM_NICKNAME_FORMAT: &str = concat!(env!("CARGO_PKG_NAME"), ":nickname.format");
/// Permission node required to change another player's nickname.
pub(crate) const PERM_NICKNAME_OTHERS: &str = concat!(env!("CARGO_PKG_NAME"), ":nickname.others");

/// Handles player nicknames.
#[derive(Default)]
pub(crate) struct Nickname;

impl Module for Nickname {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.nickname.enabled)
    }

    fn cmds(&self) -> Vec<Command> {
        vec![
            Command::new(
                &["nickname".to_string(), "nick".to_string()],
                "Set or clear your nickname",
            )
            .then(
                CommandNode::argument("name", &ArgumentType::String(StringType::Greedy))
                    .execute(NicknameExecutor),
            )
            .then(CommandNode::literal("clear").execute(NicknameExecutor))
            .execute(NicknameExecutor),
        ]
    }

    fn perms(&self) -> Vec<Permission> {
        vec![
            allow_permission(
                PERM_NICKNAME,
                "Allows using the /nickname and /nick commands.",
            ),
            allow_permission(
                PERM_NICKNAME_FORMAT,
                "Allows using MiniMessage formatting tags in a nickname.",
            ),
            Permission {
                node: PERM_NICKNAME_OTHERS.to_string(),
                description: "Allows changing another player's nickname.".to_string(),
                default: PermissionDefault::Op(PermissionLevel::Three),
                children: Vec::new(),
            },
        ]
    }

    fn events(&self, context: &Context) {
        self.register_event::<PlayerJoinEvent>(context, EventPriority::Normal, true);
    }
}

/// Why a nickname was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NicknameError {
    /// The visible text is empty once markup is stripped.
    Empty,
    /// The visible text exceeds the configured length limit.
    TooLong { length: usize, max: u32 },
    /// The input uses markup but formatting is not permitted for this player.
    FormattingNotAllowed,
}

impl NicknameError {
    /// A player-facing description of the rejection.
    fn message(&self) -> String {
        match self {
            Self::Empty => "Nickname cannot be empty.".to_string(),
            Self::TooLong { length, max } => {
                format!("Nickname is too long ({length} characters, max {max}).")
            }
            Self::FormattingNotAllowed => {
                "Formatting tags are not allowed in your nickname.".to_string()
            }
        }
    }
}

/// Validates `input` against the nickname policy and returns the trimmed nickname.
///
/// Length is measured on the visible text (markup stripped), so a colorful name is
/// judged by what readers see. When `allow_formatting` is false, any markup is
/// rejected; the caller folds the player's formatting permission into that flag.
/// An empty visible result is rejected so a name made only of tags cannot be set.
fn validate_nickname(
    input: &str,
    max_length: u32,
    allow_formatting: bool,
) -> Result<String, NicknameError> {
    let trimmed = input.trim();
    let visible = visible_text(trimmed);
    let visible = visible.trim();

    if visible.is_empty() {
        return Err(NicknameError::Empty);
    }

    if !allow_formatting && has_markup(trimmed) {
        return Err(NicknameError::FormattingNotAllowed);
    }

    if max_length > 0 {
        let length = visible.chars().count();
        if length > max_length as usize {
            return Err(NicknameError::TooLong {
                length,
                max: max_length,
            });
        }
    }

    Ok(trimmed.to_string())
}

/// Command executor that sets or clears the player's nickname.
struct NicknameExecutor;

impl CommandHandler for NicknameExecutor {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !sender.has_permission(PERM_NICKNAME.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }

        let player = sender.as_player().ok_or(CommandError::PermissionDenied)?;
        let config: NicknameConfig = ConfigManager::section(|m| &m.nickname);

        let raw = match args.get_value("name") {
            Arg::Simple(value) | Arg::Msg(value) => value.trim().to_string(),
            _ => String::new(),
        };

        if raw.is_empty() || raw.eq_ignore_ascii_case("clear") {
            player
                .remove_custom_data(DATA_NAMESPACE, NICKNAME_KEY)
                .await;
            update_player(&player, None);
            player.send_system_message(
                parse_minimessage("<yellow>Nickname cleared.</yellow>"),
                false,
            );
            return Ok(1);
        }

        let can_format = config.allow_formatting
            && player
                .has_permission(PERM_NICKNAME_FORMAT.to_string())
                .await;

        let nickname = match validate_nickname(&raw, config.max_length, can_format) {
            Ok(name) => name,
            Err(err) => {
                player.send_system_message(
                    parse_minimessage(&format!("<red>{}</red>", err.message())),
                    false,
                );
                return Ok(0);
            }
        };

        player
            .set_string(DATA_NAMESPACE, NICKNAME_KEY, &nickname)
            .await;
        update_player(&player, Some(&nickname));
        player.send_system_message(
            parse_minimessage(&format!("<yellow>Nickname updated to:</yellow> {nickname}")),
            false,
        );

        Ok(1)
    }
}

impl EventHandler<PlayerJoinEvent> for Nickname {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        if !self.enabled() {
            return;
        }

        let Ok(data) = event.get() else {
            return;
        };

        let config: NicknameConfig = ConfigManager::section(|m| &m.nickname);

        if let Some(stored) = data.player.get_string(DATA_NAMESPACE, NICKNAME_KEY).await {
            let can_format = config.allow_formatting
                && data
                    .player
                    .has_permission(PERM_NICKNAME_FORMAT.to_string())
                    .await;
            match validate_nickname(&stored, config.max_length, can_format) {
                Ok(name) => update_player(&data.player, Some(&name)),
                Err(_) => update_player(&data.player, None),
            }
        }
    }
}

/// Applies a nickname to a player's display name and tab list name.
pub(crate) fn update_player(player: &Player, nickname: Option<&str>) {
    let display = nickname.map_or_else(
        || TextComponent::text(&player.get_name()),
        parse_minimessage,
    );

    let tab_list = nickname.map_or_else(
        || TextComponent::text(&player.get_name()),
        parse_minimessage,
    );

    player.set_display_name(display);
    player.set_tab_list_name(Some(tab_list));
}

/// Configuration for the nickname mechanics module.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct NicknameConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// Maximum visible length of a nickname. `0` means unlimited.
    pub max_length: u32,
    /// Whether `MiniMessage` formatting tags are allowed at all. Even when enabled,
    /// a player still needs the `nickname.format` permission to use them.
    pub allow_formatting: bool,
}

impl Default for NicknameConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_length: 24,
            allow_formatting: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NicknameError, validate_nickname};

    #[test]
    fn plain_nickname_is_accepted() {
        assert_eq!(
            validate_nickname("Illyrius", 24, false).as_deref(),
            Ok("Illyrius")
        );
    }

    #[test]
    fn whitespace_is_trimmed() {
        assert_eq!(
            validate_nickname("  Illyrius  ", 24, false).as_deref(),
            Ok("Illyrius")
        );
    }

    #[test]
    fn empty_input_is_rejected() {
        assert_eq!(validate_nickname("", 24, true), Err(NicknameError::Empty));
        assert_eq!(
            validate_nickname("   ", 24, true),
            Err(NicknameError::Empty)
        );
    }

    #[test]
    fn tags_only_input_is_empty() {
        assert_eq!(
            validate_nickname("<red><bold>", 24, true),
            Err(NicknameError::Empty)
        );
    }

    #[test]
    fn length_counts_visible_characters_not_markup() {
        assert!(validate_nickname("<red>Illyrius", 24, true).is_ok());
        let long = "<red>".to_string() + &"x".repeat(30);
        assert!(matches!(
            validate_nickname(&long, 24, true),
            Err(NicknameError::TooLong {
                length: 30,
                max: 24
            })
        ));
    }

    #[test]
    fn over_limit_plain_name_is_rejected() {
        let name = "y".repeat(25);
        assert!(matches!(
            validate_nickname(&name, 24, false),
            Err(NicknameError::TooLong { .. })
        ));
    }

    #[test]
    fn zero_max_length_is_unlimited() {
        let name = "z".repeat(100);
        assert!(validate_nickname(&name, 0, false).is_ok());
    }

    #[test]
    fn markup_rejected_when_formatting_disallowed() {
        assert_eq!(
            validate_nickname("<red>Illyrius", 24, false),
            Err(NicknameError::FormattingNotAllowed)
        );
    }

    #[test]
    fn markup_allowed_when_formatting_permitted() {
        assert_eq!(
            validate_nickname("<red>Illyrius", 24, true).as_deref(),
            Ok("<red>Illyrius")
        );
    }
}
