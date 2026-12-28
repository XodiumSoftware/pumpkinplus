---
name: bootstrap-audit
description: Audits PumpkinPlus registration wiring so every module file is declared in lib.rs, has a config toggle, and is actually registered.
---

# Bootstrap Audit

Use this skill when the user asks to verify the plugin wiring, when modules appear to be missing at runtime, or after adding/renaming several modules. A module file can exist and compile without being reachable if its declaration, config field, or `register_modules!` entry is missing.

## What To Check

Run this read-only audit and report a table of findings. Only fix things if the user asks.

### 1. Module declaration vs. file existence

For each of these folders, list the `.rs` files (excluding the trait file) and check each has a matching `pub(crate) mod {name};` in `src/lib.rs` under the right `mod modules { ... }` branch:

- `src/modules/entity|player|server|world/` → `mod modules { mod {category} { ... } }`

### 2. Registration vs. declaration

Each declared module whose trait has server-side registration must appear in the right place in `src/lib.rs`:

- Modules → an entry in the `register_modules!` invocation inside `PumpkinPlus::register_modules`; the macro performs the enabled check, increments the count, and awaits registration. There is no `modules` vec.

Flag any declared-but-unregistered module, and any registered-but-nonexistent import (stale wiring).

### 3. Config toggle coverage

- Every module must have a `{Name}Config` field in `MechanicsConfig` (`src/modules/module.rs`), a matching `pub(crate) use` at the top of that file, and its `enabled()` must read `ConfigManager::is_enabled(|m| m.{snake}.enabled)`.
- Cross-check that no _extra_ config fields exist without a corresponding registered module (orphaned toggles), and no registered module is missing its toggle.

### 4. Command/permission wiring

`Module::register` registers every node from `perms()` and every command from `cmds()` independently; they are not paired by index. Check that every command handler enforces the intended node with `sender.has_permission(..).await` and that the same node is returned by `perms()`.

### 5. Module docs

Check each module's rustdoc configuration, command, permission, and placeholder tables against its implementation. Mark stubs and partial implementations instead of describing their planned behavior as complete.

## How To Report

Present a table:

| Check              | Module      | Status | Issue                                       |
| ------------------ | ----------- | ------ | ------------------------------------------- |
| Declared in lib.rs | `{Name}`    | ❌     | File exists but its module declaration is missing |
| Config toggle      | `{name}`    | ✅     |                                                   |
| Registered         | `{Name}`    | ❌     | Missing from the `register_modules!` invocation   |

End with a short summary: N modules found, N warnings, N errors. Ask whether the user wants the mismatches fixed before editing anything.
