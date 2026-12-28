# Integration harness

Boots a pinned, compatible Pumpkin server with the release `pumpkinplus.wasm` and
asserts the plugin loads, generates its default config, and logs no errors. This is
the layer the host-side unit tests cannot cover: real plugin loading, scheduler
registration, and config persistence against the actual host.

## What it covers today

- The release WASM loads into a real server (`Pumpkin+ loaded` appears).
- First-run `config.toml` is generated with the expected module sections.
- A clean boot produces no panics or plugin-load errors, with logs retained on failure.

## Running it

Build the release plugin first, then run the harness:

```bash
just build
just integration
```

Or invoke the runner directly:

- Linux/macOS: `bash tools/integration/run.sh`
- Windows: `just integration` (or `powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/integration/run.ps1`)

The harness pre-approves the plugin's data-folder read/write permissions for the
headless server, which cannot answer Pumpkin's interactive permission prompt.

Artifacts and logs land in `target/integration/`; a failing run prints the last 40
lines of the server log and keeps the full log for diagnosis. Server binaries are
cached by pinned release in `target/integration-cache/`, so only a version or
platform change downloads a new binary.

## Pinning

`server.toml` pins the compatible server release. The tag must share the version
prefix of the `pumpkin-plugin-api` dependency in `Cargo.toml` (the API release
encodes the supported Minecraft/Pumpkin range). Bump both together when adopting a
newer API.

## CI

The `integration` job in `.github/workflows/general.yml` runs the harness on demand
(`workflow_dispatch`) and on nightly releases, not on every push or pull request, so
routine builds stay fast. Logs upload as an artifact on failure.

## Roadmap

The unit suite already covers the pure logic (condense ratios and conservation,
config merge/preservation, double-door pair planning). Driving inventory mutations,
block-state updates, and event cancellation end-to-end needs a scripted client or an
RCON/MSMP driver against the live server. That driver is the next increment; the
harness here is the reproducible foundation it plugs into.
