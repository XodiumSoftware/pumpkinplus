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
//! ## Configuration
//!
//! | Field       | Default | Description                                         |
//! |-------------|---------|-----------------------------------------------------|
//! | `enabled`   | `false` | Whether this module is active                       |
//!
//! ## Mechanics
//!
//! - `/nickname <text>` — sets your nickname (supports
//!   [MiniMessage](https://docs.advntr.dev/minimessage/format.html) tags, e.g.
//!   `/nick <red><bold>Illyrius`).
//! - `/nickname` with no argument, or `/nickname clear`, removes your nickname.
//! - Nicknames are persisted on the player's entity via `PersistentDataHolder`.
//! - On join, the stored nickname is applied to the player's display name and tab list name.

use crate::utils::text::parse_minimessage;
use crate::{config::ConfigManager, modules::module::Module};
use pumpkin_plugin_api::{
    Context, PersistentDataHolder, Server,
    command::{Command, CommandError, CommandNode, CommandSender, ConsumedArgs},
    command_wit::{Arg, ArgumentType, StringType},
    commands::CommandHandler,
    events::{EventHandler, EventPriority, EventRef, PlayerJoinEvent},
    permission::{Permission, PermissionDefault},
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

/// Handles player nicknames.
#[derive(Default)]
pub(crate) struct Nickname;

impl Module for Nickname {
    fn enabled(&self) -> bool {
        ConfigManager::get().is_some_and(|cm| cm.mechanics.nickname.enabled)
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
        vec![Permission {
            node: PERM_NICKNAME.into(),
            description: "Allows using the /nickname and /nick commands.".into(),
            default: PermissionDefault::Allow,
            children: Vec::new(),
        }]
    }

    fn events(&self, context: &Context) {
        self.register_event::<PlayerJoinEvent>(context, EventPriority::Normal, true);
    }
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

        let nickname = match args.get_value("name") {
            Arg::Simple(value) | Arg::Msg(value) => value.trim().to_string(),
            _ => String::new(),
        };

        if nickname.is_empty() || nickname.eq_ignore_ascii_case("clear") {
            player
                .remove_custom_data(DATA_NAMESPACE, NICKNAME_KEY)
                .await;
            update_player(&player, None);
            player.send_system_message(
                parse_minimessage("<yellow>Nickname cleared.</yellow>"),
                false,
            );
        } else {
            player
                .set_string(DATA_NAMESPACE, NICKNAME_KEY, &nickname)
                .await;
            update_player(&player, Some(&nickname));
            player.send_system_message(
                parse_minimessage(&format!("<yellow>Nickname updated to:</yellow> {nickname}")),
                false,
            );
        }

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

        if let Some(nickname) = data.player.get_string(DATA_NAMESPACE, NICKNAME_KEY).await {
            update_player(&data.player, Some(&nickname));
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
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct NicknameConfig {
    /// Whether this module is active.
    pub enabled: bool,
}
