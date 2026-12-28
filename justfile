# Install `just` once: https://github.com/casey/just

[windows]
set shell := ["powershell.exe", "-NoProfile", "-Command"]

_default:
    @just --list

# Host target used to execute tests despite the default WASI build target.
_host := `rustc --print host-tuple`

lint:
    cargo clippy --all-targets --all-features --target wasm32-wasip3 -- -W clippy::pedantic -D warnings

fmt-check:
    cargo fmt --all -- --check

fmt:
    cargo fmt --all

# Unit tests run on the host target: `.cargo/config.toml` pins the build target to
# wasm32-wasip3, whose binaries can't execute natively.
test:
    cargo test --target {{ _host }}

build:
    cargo build --release

[unix]
build-copy: build
    mkdir -p .server/plugins
    sh -c 'set -- target/wasm32-wasip3/release/*.wasm; if [ "$#" -ne 1 ]; then echo "expected exactly one *.wasm in target/wasm32-wasip3/release, found $#" >&2; exit 1; fi; cp "$1" .server/plugins/; echo "Copied $1 -> .server/plugins/"'

[windows]
build-copy: build
    New-Item -ItemType Directory -Force -Path .server/plugins | Out-Null; & { $wasm = @(Get-ChildItem target/wasm32-wasip3/release/*.wasm); if ($wasm.Count -ne 1) { throw "expected exactly one *.wasm in target/wasm32-wasip3/release, found $($wasm.Count)" }; Copy-Item $wasm[0].FullName .server/plugins/ -Force; Write-Host "Copied $($wasm[0].FullName) -> .server/plugins/$($wasm[0].Name)" }

doc:
    cargo doc --no-deps --target wasm32-wasip3

# Integration smoke test: boots a pinned Pumpkin server with the release plugin.
# Separate from `validate` so routine builds stay fast; requires `just build` first.
[unix]
integration: build
    bash tools/integration/run.sh

[windows]
integration: build
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/integration/run.ps1

validate: lint fmt-check test deps-audit build

deps-audit:
    cargo deny check
