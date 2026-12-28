# Installation

## Table of Contents

- [Prerequisites](#prerequisites)
- [Download Nightly Build](#download-nightly-build)
- [Build from Source](#build-from-source)
- [Configuration](#configuration)
- [Installation](#installation-1)
- [Usage](#usage)
- [Commands & Permissions](#commands--permissions)
- [Troubleshooting](#troubleshooting)

---

## Prerequisites

- [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) Minecraft server
- The server must support WASM plugins (via the `wasm32-wasip3` target)

## Download Nightly Build

Download pre-built WASM binaries from GitHub releases.

### Setup

1. Download the latest nightly release:

    ```bash
    curl -L -o pumpkinplus.wasm https://github.com/XodiumSoftware/pumpkinplus/releases/download/nightly/pumpkinplus.wasm
    ```

2. Place the `.wasm` file in your Pumpkin server's `plugins/` directory

## Build from Source

Build the plugin yourself using Rust.

### Prerequisites

- [Rust](https://rustup.rs/) through `rustup`; `rust-toolchain.toml` pins Rust 1.101.0 and declares the `wasm32-wasip3` target, and rustup selects that toolchain automatically in this checkout
- [sccache](https://github.com/mozilla/sccache), used as the Rust compiler wrapper by `.cargo/config.toml`

### Setup

1. Clone the repository:

    ```bash
    git clone https://github.com/XodiumSoftware/pumpkinplus.git
    cd pumpkinplus
    ```

2. Build the plugin:

    ```bash
    cargo build --release --target wasm32-wasip3
    ```

3. The output file is at:
    ```
    target/wasm32-wasip3/release/pumpkinplus.wasm
    ```

## Configuration

Configuration lives in a single `config.toml` file in the plugin's data folder. It is created on first run with sensible defaults and holds one `[section]` per mechanic.

> **Note:** All gameplay mechanics are disabled by default. Enable the modules you want in `config.toml` and restart the server.

### `config.toml` (excerpt)

```toml
[messages]
enabled   = false
join_msg  = ""
leave_msg = ""
kick_msg  = ""
death_msg = ""

# ... one [section] per mechanic
```

### Configuration Options

| Module       | Description                                                                  | Default  |
| ------------ | ---------------------------------------------------------------------------- | -------- |
| `anvil`      | Stub for custom anvil operations; no anvil behavior is registered            | Disabled |
| `condense`   | Convert configured item/block pairs; the mapping list is empty by default    | Disabled |
| `enderchest` | Open personal enderchest by right-clicking air with an ender chest           | Disabled |
| `griefing`   | Cancel block-change and explosion events from configured mobs                | Disabled |
| `head`       | Stub for player head drops; no heads are currently dropped                   | Disabled |
| `locator`    | Validate locator color commands without reading or changing waypoint colors  | Disabled |
| `messages`   | Custom join/leave/login-kick/death messages                                  | Disabled |
| `nickname`   | Set a persistent nickname via `/nickname` or `/nick`                         | Disabled |
| `openable`   | Optional double-door sync and knocking, with separate feature toggles        | Disabled |
| `silence`    | Toggle a non-hostile living entity's silent state with a configurable item   | Disabled |
| `spawn_egg`  | Stub for spawn egg drops; no eggs are currently dropped                      | Disabled |
| `tablist`    | Custom tab-list header/footer with live placeholders                         | Disabled |
| `tameable`   | Partial pet-transfer interaction handling; ownership is not transferred      | Disabled |
| `xp`         | Convert 11 XP points and one glass bottle into an experience bottle          | Disabled |

### Placeholders

| Placeholder | Available in                                      | Description                   |
| ----------- | ------------------------------------------------- | ----------------------------- |
| `{player}`  | `messages.*`, `tablist.header`, `tablist.footer` | Player's display name         |
| `{online}`  | `tablist.header`, `tablist.footer` | Number of online players      |
| `{tps}`     | `tablist.header`, `tablist.footer` | Server TPS (ticks per second) |
| `{mspt}`    | `tablist.header`, `tablist.footer` | Milliseconds per tick         |

Messages, nicknames, and the tab-list header/footer also support [MiniMessage](https://docs.advntr.dev/minimessage/format.html) formatting tags (e.g. `<red>`, `<bold>`, `<hover:show_text:...>`). Tab-list placeholders are replaced before MiniMessage parsing; message `{player}` substitution happens after parsing to preserve the player's styled display-name component.

## Installation

1. Place `pumpkinplus.wasm` in your Pumpkin server's `plugins/` directory
2. Start the server
3. The plugin will load and create `config.toml` in the plugin data folder
4. Stop the server and edit the TOML file as needed
5. Restart the server

## Usage

Once installed, the plugin runs automatically. Available features depend on enabled modules.

### Condense Module

When enabled, `/condense` and `/uncondense` convert items using the configured `condensable` pairs. No pairs are configured by default. Add them as TOML arrays, for example `condensable = [["minecraft:coal", "minecraft:coal_block"]]` under `[condense]`. Items that do not fit back into the inventory are dropped at the player's feet.

### Enderchest Module

When enabled, right-clicking in the air while holding an ender chest opens the player's personal ender chest. Configurable by gamemode and interaction action.

### Griefing Module

When enabled, cancels `EntityChangeBlockEvent` and `EntityExplodeEvent` for the entity types listed in `cancelled_entities`. Add or remove vanilla entity type names as needed.

### Messages Module

When enabled, overrides the default join/leave/login-kick/death messages. Leave any message empty to keep the vanilla message for that event. Messages support MiniMessage formatting tags, e.g. `"<green><bold>{player}</bold> joined the game"`.

### Nickname Module

When enabled, players can use `/nickname <name>` or `/nick <name>` to set a nickname, or `/nickname` / `/nick` with no argument (or `/nickname clear`) to remove it. Nicknames are persisted across logins and support MiniMessage formatting tags, e.g. `/nick <red><bold>Illyrius</bold></red>`.

### Openable Module

Set `openable.enabled = true`, then enable `sync_enabled` and/or `knock_enabled` for the desired mechanics:

- Right-clicking one door of a double-door pair toggles both doors together when sync is enabled.
- Left-clicking a door, trapdoor, or fence gate with an empty main hand cancels the interaction and plays a knock sound when knocking is enabled. Sneaking is required by default.

### Tablist Module

When enabled, sets a custom header and footer for every player's tab list. The header/footer are refreshed on player join/leave and periodically so `{tps}` and `{mspt}` stay current. Header and footer support MiniMessage formatting tags.

## Commands & Permissions

| Command                      | Alias   | Permission                       | Description                                             |
| ---------------------------- | ------- | -------------------------------- | ------------------------------------------------------- |
| `/condense`                  | `/cn`   | `pumpkinplus:command.condense`   | Condense configured item pairs                          |
| `/uncondense`                | `/ucn`  | `pumpkinplus:command.uncondense` | Reverse configured item pairs                           |
| `/locator [color\|reset]`    | `/lc`   | `pumpkinplus:command.locator`    | Validate and acknowledge input; waypoint color is unchanged |
| `/nickname [name\|clear]`    | `/nick` | `pumpkinplus:command.nickname`   | Set or remove your nickname                             |

All command and mechanic permissions default to `Allow`. Event-driven mechanics use these nodes:

| Mechanic           | Permission                       |
| ------------------ | -------------------------------- |
| Enderchest         | `pumpkinplus:enderchest.use`     |
| Head (stub)        | `pumpkinplus:head.drop`          |
| Openable knock     | `pumpkinplus:openable.knock`     |
| Openable sync      | `pumpkinplus:openable.sync`      |
| Silence            | `pumpkinplus:silence.use`        |
| Tameable (partial) | `pumpkinplus:tameable.transfer` |
| XP                 | `pumpkinplus:xp.bottle`          |

### Notes on Unfinished Modules

`anvil`, `spawn_egg`, `head`, and `locator` are stubs. `tameable` resolves and validates player-to-player interactions but does not transfer or re-leash pets. Enabling these modules does not provide their planned final behavior.

## Troubleshooting

### "Plugin failed to load"

- Verify your Pumpkin server supports WASM plugins
- Check server logs for detailed error messages
- Ensure the `.wasm` file is not corrupted (re-download if needed)

### "Config not loading"

- Check that the offending `.toml` file is valid TOML
- Invalid TOML is logged; the plugin falls back to defaults and rewrites `config.toml` from the merged value, so back up the file before restarting if you need to recover its contents
- Stop the server before editing config files

### Commands not working

- Ensure the module is enabled in `config.toml`
- Check that you have the required permission node
- Verify the plugin loaded successfully in server logs

### Build errors

- Make sure you have the `wasm32-wasip3` target installed for the pinned Rust 1.101.0 toolchain:
    ```bash
    rustup target add wasm32-wasip3 --toolchain 1.101.0
    ```
- Let rustup use `rust-toolchain.toml` rather than selecting an arbitrary newer stable version
- After changing the `pumpkin-plugin-api` requirement in `Cargo.toml`, run `cargo update -p pumpkin-plugin-api`; API upgrades may require code changes

---

<p align="right"><a href="#readme-top">▲</a></p>
