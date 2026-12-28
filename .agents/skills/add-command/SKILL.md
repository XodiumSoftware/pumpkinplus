---
name: add-command
description: Adds a slash command (with aliases, args, and permission wiring) to an existing PumpkinPlus mechanic module.
---

# Add a Command

Use this skill when the user wants to add a chat command to an existing PumpkinPlus mechanic. Commands live on feature modules under `src/modules/`.

Reference implementation: `src/modules/player/nickname.rs`.

## Before Writing Code

1. Ask the user which mechanic owns the command (or use the `add-module` skill first if the mechanic doesn't exist yet).
2. Ask for:
    - Command name and aliases (e.g. `["nickname", "nick"]`).
    - Argument shape: literals (`/cmd clear`) vs. arguments (`/cmd <name>`), and argument types (`ArgumentType::String(StringType::Greedy|Word|Phrase)`, integer, entity, etc.).
    - Whether an executor struct can be shared across subcommands or each needs its own.
    - Permission description text.

## Implementation

1. In the mechanic file, add to `cmds()`:
    ```rust
    fn cmds(&self) -> Vec<Command> {
        let command = Command::new(
            &["{name}".to_string(), "{alias}".to_string()],
            "{description}",
        )
        .then(
            CommandNode::argument("{arg}", &ArgumentType::String(StringType::Greedy))
                .execute({Name}Executor),
        )
        .then(CommandNode::literal("clear").execute({Name}Executor));
        vec![command]
    }
    ```
2. Implement a `struct {Name}Executor;` + `impl CommandHandler for {Name}Executor` below the `impl Module` block:
    ```rust
    impl CommandHandler for {Name}Executor {
        async fn handle(
            &self,
            sender: CommandSender,
            _server: Server,
            args: ConsumedArgs,
        ) -> Result<i32, CommandError> {
            if !sender.has_permission(PERM_NAME.to_string()).await {
                return Err(CommandError::PermissionDenied);
            }
            let player = sender.as_player().ok_or(CommandError::PermissionDenied)?;
            let value = match args.get_value("{arg}") {
                Arg::Simple(value) | Arg::Msg(value) => value.trim().to_string(),
                _ => return Ok(1),
            };
            player.send_system_message(TextComponent::text(&value), false);
            Ok(1)
        }
    }
    ```
3. Define a permission constant and add it in `perms()` using the helper — never hand-format the node at the call site:
    ```rust
    const PERM_NAME: &str = concat!(env!("CARGO_PKG_NAME"), ":command.{name}");

    fn perms(&self) -> Vec<Permission> {
        vec![allow_permission(
            PERM_NAME,
            "Allows using the /{name} command.",
        )]
    }
    ```
    Import `crate::modules::module::allow_permission`.

## Important Constraints

- `CommandHandler::handle` is `async` — `await` async host calls inside it (`sender.has_permission(node).await`, teleport, inventory writes, persistent-data reads/writes). `player.send_system_message(..)` is synchronous in the current API.
- `Module::register` registers permissions and commands independently; vec order does not associate a permission with a command. Each command handler must check its own permission with `sender.has_permission(..).await`.
- Reading an argument: `args.get_value("{arg_name}")` returns an enum; destructure with the `(Arg::Simple(x) | Arg::Msg(x))` or-pattern to treat both shapes the same.
- `sender.as_player()` returns `Option<Player>` — commands that require a player should return `CommandError::PermissionDenied` for console senders (existing convention).
- Handler return is `Ok(i32)` — existing modules return `Ok(1)`.
- `use pumpkin_plugin_api::command::{Command, CommandError, CommandNode, CommandSender, ConsumedArgs};`, `pumpkin_plugin_api::command_wit::{Arg, ArgumentType, StringType}`, `pumpkin_plugin_api::commands::CommandHandler`, and `pumpkin_plugin_api::permission::Permission` as needed.

## Docs & Verification

1. Update the module's `//!` header with a `## Commands` table (command, aliases, permission node, description) — copy the table style from `nickname.rs`.
2. Verify:
    - `cargo build --target wasm32-wasip3`
    - `cargo clippy --all-targets --all-features --target wasm32-wasip3 -- -W clippy::pedantic -D warnings` (warnings are errors)

After finishing, summarize the changes and ask the user if they want to commit.
