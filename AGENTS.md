# pumpkinplus — Claude Code Context

## Project at a Glance

- **Name:** pumpkinplus
- **Type:** Pumpkin Minecraft plugin (WASM)
- **MC Version:** Latest Pumpkin (tracks nightly)
- **Language:** Rust (Edition 2024)
- **Build Tool:** Cargo
- **Output:** `pumpkinplus.wasm` (WASI Preview 3)
- **Target:** `wasm32-wasip3`

## APIs & Tools

| Category          | Technology                                                  | Purpose                          |
| ----------------- | ----------------------------------------------------------- | -------------------------------- |
| **Core API**      | [pumpkin-plugin-api](https://crates.io/crates/pumpkin-plugin-api) | Minecraft server plugin API (crates.io) |
| **Language**      | Rust 2024                                                   | Systems language                 |
| **Build Tool**    | Cargo                                                       | Build automation                 |
| **Serialization** | serde + json                                                | Config serialization             |
| **Config**        | config                                                      | JSON config with merge semantics |
| **Logging**       | tracing                                                     | Structured logging               |
| **Docs**          | rustdoc (via `cargo doc`)                                   | API documentation                |

### Pumpkin API Resources

- **Repository**: https://github.com/Pumpkin-MC/Pumpkin
- **Plugin API**: https://github.com/Pumpkin-MC/Pumpkin/tree/master/pumpkin-plugin-api
- **Plugin Knowledge Base**: https://book.vypal.me/

### Pumpkin API Notes

- Plugin entry point implements `Plugin` trait
- Events use `EventHandler<T>` trait with `EventPriority`
- Commands use `CommandHandler` trait with `CommandNode` builder pattern
- Plugin registered via `register_plugin!(PluginName)` macro
- WASM target requires `wasm32-wasip3` toolchain
- `pumpkin-plugin-api` is a **crates.io** dependency (not a git checkout). To adopt a newer API, bump the version in `Cargo.toml` and run `cargo update -p pumpkin-plugin-api`; the release version encodes the supported MC/Pumpkin range (e.g. `0.3.0+26.4-26.70`)

## Quick Commands

Build tasks run through [just](https://github.com/casey/just) (cross-platform; see the `justfile` for all recipes).

```bash
# Build the WASM plugin (debug), fetch the Pumpkin nightly server, and copy to .server/plugins/
just build-copy

# Build the WASM plugin (release)
just build

# Check dependency licenses, advisories, bans, and sources.
just deps-audit

# Generate documentation
cargo doc --no-deps --target wasm32-wasip3

# Lint with pedantic lints enabled; every warning is treated as an error.
cargo clippy --all-targets --all-features --target wasm32-wasip3 -- -W clippy::pedantic -D warnings
```

Builds go through `sccache`, set as `rustc-wrapper` in `.cargo/config.toml`. It
caches `cargo build`, `cargo clippy` and `cargo test` across `cargo clean` and
new worktrees; `sccache --show-stats` reports the hit rate and
`sccache --stop-server` releases the daemon. The wrapper needs the server
running, so a build that warns it cannot connect wants `sccache --start-server`.

## Architecture Overview

### Entry Point

**`PumpkinPlus`** — implements `Plugin` from `pumpkin_plugin_api`:

1. **Registration**: Via `register_plugin!(PumpkinPlus)` macro
2. **`on_load`** (async):
    - Initializes `ConfigManager` (loads/creates `config.toml`)
    - Registers all module configs
    - `await`s `Module::register` for each enabled module
3. **`on_unload`** (async): Logs farewell message

### Module System

Every feature implements the **`Module`** trait (`src/modules/module.rs`):

| Method       | Purpose                                          | Default     |
| ------------ | ------------------------------------------------ | ----------- |
| `enabled()`  | Returns whether module is active                 | Required    |
| `cmds()`     | Returns `Vec<Command>` to register               | Empty vec   |
| `perms()`    | Returns `Vec<Permission>` nodes to register      | Empty vec   |
| `events()`   | Registers event handlers via `Context`           | No-op       |
| `register()` | Async; calls `events()`, registers perms/commands | Implemented |

Modules are plain structs (not singletons), registered by calling `.register(context).await` on each in `on_load`. The trait is **not dyn-compatible** (its `register` is async), so `register_modules` lists the modules inline rather than holding a `Vec<&dyn Module>`.

### Configuration

**`ConfigManager`** (`src/config.rs`) — TOML-backed config using the [`config`](https://crates.io/crates/config) crate:

- The whole configuration lives in a single `{data_folder}/config.toml` file
- Each mechanic gets its own `[section]` with an `enabled` flag
- On first load: creates the file with module defaults
- On subsequent loads: merges user values with defaults and preserves extra fields
- All module configs live in a single `PluginConfig` struct in memory; modules read their section with `ConfigManager::is_enabled(|m| m.{section}.enabled)` (no clone) or `ConfigManager::section(|m| &m.{section})` (clones only that section)

### Active Modules

| Module      | File                             | Description                                                                    |
| ----------- | -------------------------------- | ------------------------------------------------------------------------------ |
| `Griefing`  | `src/modules/entity/griefing.rs` | Prevents mob griefing (block changes and explosions) for configured entities   |
| `Silence`   | `src/modules/entity/silence.rs`  | Toggles mob silent state with an amethyst shard                                |
| `SpawnEgg`  | `src/modules/entity/spawn_egg.rs`| Rare spawn egg drops from mob deaths                                           |
| `Tameable`  | `src/modules/entity/tameable.rs` | Pet ownership transfer between players using a lead                            |
| `Anvil`     | `src/modules/player/anvil.rs`    | Custom anvil operations (disenchant, cost bypass)                              |
| `Condense`  | `src/modules/player/condense.rs` | Condense/uncondense items and their block forms (`/condense`, `/uncondense`)   |
| `Enderchest`| `src/modules/player/enderchest.rs`| Portable per-player enderchest via right-click                                |
| `Head`      | `src/modules/player/head.rs`     | Rare player head drops on death                                                |
| `Locator`   | `src/modules/player/locator.rs`  | Locator bar color customization (`/locator` command)                           |
| `Nickname`  | `src/modules/player/nickname.rs` | Player nicknames (`/nickname` command)                                         |
| `Xp`        | `src/modules/player/xp.rs`       | Convert experience into experience bottles                                     |
| `Messages`  | `src/modules/server/messages.rs` | Custom join/leave/kick/death messages                                          |
| `Tablist`   | `src/modules/server/tablist.rs`  | Dynamic tab list header/footer with `{player}`, `{online}`, `{tps}`, `{mspt}`  |
| `Openable`  | `src/modules/world/openable.rs`  | Double-door synchronization and a knock mechanic                               |

### Placeholders

| Placeholder | Available in       | Description                   |
| ----------- | ------------------ | ----------------------------- |
| `{player}`  | All message fields | Player's display name         |
| `{online}`  | `header`, `footer` | Number of online players      |
| `{tps}`     | `header`, `footer` | Server TPS (ticks per second) |
| `{mspt}`    | `header`, `footer` | Milliseconds per tick         |

### Project Structure

```
src/
├── lib.rs                    # Plugin entry point, `PumpkinPlus` struct
├── config.rs                 # `ConfigManager` — TOML config load/save
├── mirror_types/             # Config-friendly mirrors of API enums (serde remote)
│   ├── macros.rs             # `mirror_enum!` — generates mirrors + `From` impls
│   ├── entity_type.rs        # `EntityType` serde remote definition
│   ├── gamemode.rs           # `GameMode` mirror
│   ├── hand.rs               # `Hand` mirror
│   └── interaction.rs        # `InteractAction` mirror
├── utils/                    # Shared helpers
│   ├── block.rs              # Block/door helpers
│   ├── entity.rs             # Entity-type lookup
│   ├── placeholders.rs       # `{player}`/`{online}`/`{tps}`/`{mspt}` substitution
│   └── text.rs               # MiniMessage parsing
└── modules/
    ├── module.rs             # `Module` trait, `MechanicsConfig`, `allow_permission`
    ├── entity/
    │   ├── griefing.rs       # Mob griefing prevention
    │   ├── silence.rs        # Mob silencing
    │   ├── spawn_egg.rs      # Spawn egg drops
    │   └── tameable.rs       # Pet ownership transfer
    ├── player/
    │   ├── anvil.rs          # Custom anvil operations
    │   ├── condense.rs       # Item condensing
    │   ├── enderchest.rs     # Enderchest sharing
    │   ├── head.rs           # Player head drops
    │   ├── locator.rs        # Locator bar commands
    │   ├── nickname.rs       # Nicknames
    │   └── xp.rs             # XP to bottle
    ├── server/
    │   ├── messages.rs       # Join/leave/kick/death messages
    │   └── tablist.rs        # Tab list header/footer
    └── world/
        └── openable.rs       # Double door sync
```

### Key Conventions

- `unsafe_code` forbidden project-wide (`[lints.rust] unsafe_code = "forbid"`)
- All Clippy warnings enabled; run with `-W clippy::pedantic -D warnings` to catch pedantic lints as errors. (`[lints.clippy] all = "warn"`)
- Config structs: `Debug`, `Clone`, `Default`, `Serialize`, `Deserialize`
- Config fields documented with `///` comments
- Permission pattern: `{PLUGIN_ID}:command.{name}` (e.g., `pumpkinplus:command.locator`)
- Module configs accessed via `ConfigManager::is_enabled(|m| m.x.enabled)` and `ConfigManager::section(|m| &m.x)` (borrow-scoped; avoid cloning the whole config)
- Event handlers are `async fn handle(&self, server: Server, event: EventRef<'_, T>)`; read the record with `event.get()` and write it back with `event.set(..)` (there is no `EventData<T>` wrapper any more)
- The plugin API is **async**: `Plugin::on_load`/`on_unload`, `Module::register`, event handlers, command handlers, and the host setters they call (`has_permission`, `teleport`, `set_item`, `set_count`, `get_count`, `open_ender_chest`, persistent-data reads/writes, block setters) all `.await`
- Release profile: LTO + strip for minimal WASM size
- **Before checking API availability, run `cargo update -p pumpkin-plugin-api`.** The API is published to crates.io (not git-tracked), so only new published releases expose new events or types; the release version encodes the supported MC/Pumpkin range.

### Code Style

**Order of items in modules:**

1. **`//!`** — Module-level documentation
2. **`use`** — imports (external, crate, std)
3. **`const`** — module constants (e.g., `PLUGIN_ID`)
4. **`struct`**/`enum`** definitions (documented fields)
5. **`impl Module`** — module trait implementation
6. **`impl EventHandler<T>`** — event handler implementations
7. **`impl OtherTrait`** — other trait implementations
8. **Type alias** — `pub type ModuleConfig = Config;`
9. **`Config` struct** — module config (at bottom)

**Documentation:**

- Module-level docs with `//!` describing module purpose and config table
- All `pub` items have `///` rustdoc comments
- Config fields documented inline
- Placeholder tables for user-facing strings

**Error Handling:**

- Use `tracing::error!` for logging, not `println!`
- Event handler failures use `.expect()` for critical registrations
- Config parsing errors logged gracefully, fall back to defaults

## Testing

- Unit tests live in `src/config.rs` under `#[cfg(test)]` (config merge semantics: `merge_config`)
- Run with `cargo test --target x86_64-unknown-linux-gnu`: `.cargo/config.toml` pins the build target to `wasm32-wasip3`, whose binaries can't execute natively, so the host target must be passed explicitly
- Integration testing: build WASM and load in Pumpkin server

## Important Notes

- All modules disabled by default (`enabled: false`)
- Config file auto-created with defaults on first load
- WASM output must be copied to server's `plugins/` folder
- Pumpkin server must support WASM plugins (WASI Preview 2)
- Plugin API is unstable and may change

## Claude Code Workflow

### Task Management

**When creating tasks:**

- Number tasks in the name (e.g., "1. Add MOTD module", "2. Fix chat filter")

**After completing each task:**

- Ask the user if they want to git commit the changes or adjust before committing

**When all tasks in a worktree are complete:**

- Ask the user if they want to git publish (push) the changes or adjust before publishing

### After Making Edits

**Always update documentation when code changes:**

1. **rustdoc comments** — Add/update if you:
    - Add new modules or public APIs
    - Change config fields or placeholders
    - Add commands or events
    - **Run `cargo doc --no-deps --target wasm32-wasip3`** to verify

**Rule of thumb:** If a code change would confuse someone reading the docs, update the docs.

## CI/CD

GitHub Actions workflows in `.github/workflows/`:

- **rust.yml** — Lints and builds the WASM plugin on push/PR, publishes the nightly release
- **enforce_pr_title.yml** — Validates PR titles follow conventional commits

## Adding a New Module

To add a new module, follow these steps:

1. Create new file in `src/modules/{category}/{module}.rs`
2. Add module-level docs `//!` with description and config table
3. Define `{Module}Config` struct with `enabled: bool` + module fields
4. Implement `Default` for config with sensible defaults
5. Create `{Module}` struct deriving `Default`
6. Implement `Module` trait:
    - `enabled()` — check config via `ConfigManager::is_enabled(|m| m.{section}.enabled)`
    - `events()` — register event handlers (if needed)
    - `cmds()` — return commands (if needed)
    - `perms()` — return permission nodes via `allow_permission({NODE}, "description")` (if commands)
7. Implement `EventHandler<T>` for each event (if needed)
8. In `src/modules/module.rs`:
    - Add `pub(crate) use crate::modules::{category}::{module}::{Module}Config;`
    - Add a `pub {section}: {Module}Config` field to `MechanicsConfig`
9. In `src/lib.rs`:
    - Add `pub(crate) mod {module}` under the matching `modules::{category}` block
    - Add a `{Module}.register(context).await;` line (and its `enabled()` in the count array) in `register_modules`
10. Run `cargo build --target wasm32-wasip3` to verify

## Memory System

This project uses Claude Code's persistent memory in `.claude/memory/`. These files persist across sessions and different PCs. Review `MEMORY.md` for existing context about the user and project.
