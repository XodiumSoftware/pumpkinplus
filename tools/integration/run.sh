#!/usr/bin/env bash
# Integration smoke harness: boots a pinned Pumpkin server with the release plugin
# and asserts it loads, writes its default config, and produces no load errors.
#
# This exercises the real host — the part the host-side unit tests cannot reach
# (plugin loading, scheduler registration, config persistence). It is intentionally
# separate from `just test` so routine builds stay fast.
#
# Requirements: curl, tar, a release WASM built with `just build`, and a POSIX shell.
# Run from the repository root: `just integration`.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
MANIFEST="$ROOT/tools/integration/server.toml"
WORK="$ROOT/target/integration"
LOGS="$WORK/logs"
PLUGIN_NAME="pumpkinplus"

# Reads a `key = "value"` line from the pinned-server manifest.
manifest_value() {
    grep -E "^$1" "$MANIFEST" | head -n1 | sed -E 's/^[^=]*=\s*"?([^"]*)"?.*/\1/'
}

TAG="$(manifest_value tag)"
TIMEOUT="$(manifest_value startup_timeout_secs)"

# Picks the server asset name for this platform.
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64)  ASSET="pumpkin-X64-Linux" ;;
    Linux-aarch64) ASSET="pumpkin-ARM64-Linux" ;;
    Darwin-arm64)  ASSET="pumpkin-ARM64-macOS" ;;
    *) echo "Unsupported host: $(uname -s)-$(uname -m)" >&2; exit 2 ;;
esac

WASM="$ROOT/target/wasm32-wasip3/release/$PLUGIN_NAME.wasm"
if [ ! -f "$WASM" ]; then
    echo "Release WASM not found at $WASM. Run 'just build' first." >&2
    exit 1
fi

rm -rf "$WORK"
mkdir -p "$WORK/server/plugins" "$LOGS"

BASE_URL="https://github.com/Pumpkin-MC/Pumpkin/releases/download/$(echo "$TAG" | sed 's/+/%2B/g')"
CACHE="$ROOT/target/integration-cache/$TAG"
CACHED_BIN="$CACHE/$ASSET"
SERVER_BIN="$WORK/server/pumpkin"

if [ -f "$CACHED_BIN" ]; then
    echo "Using cached Pumpkin $TAG ($ASSET)..."
else
    echo "Downloading Pumpkin $TAG ($ASSET)..."
    mkdir -p "$CACHE"
    curl -fsSL -o "$CACHED_BIN.tmp" "$BASE_URL/$ASSET"
    mv "$CACHED_BIN.tmp" "$CACHED_BIN"
fi
cp "$CACHED_BIN" "$SERVER_BIN"
chmod +x "$SERVER_BIN"

cp "$WASM" "$WORK/server/plugins/$PLUGIN_NAME.wasm"

# The headless server cannot confirm permissions interactively.
cat >"$WORK/server/pumpkin.toml" <<'EOF'
[plugins.overrides."pumpkinplus"]
allowed_permissions = ["fs.read.data", "fs.write.data"]
EOF

echo "Starting server (timeout ${TIMEOUT}s)..."
pushd "$WORK/server" >/dev/null
# The server runs until the timeout kills it; output is captured for assertions.
set +e
timeout "$TIMEOUT" "$SERVER_BIN" >"$LOGS/server.log" 2>&1 &
SERVER_PID=$!

# Poll the log for the plugin's load marker rather than sleeping a fixed time.
loaded=0
for _ in $(seq 1 "$TIMEOUT"); do
    if grep -q "Pumpkin+ loaded" "$LOGS/server.log" 2>/dev/null; then
        loaded=1
        break
    fi
    if ! kill -0 "$SERVER_PID" 2>/dev/null; then
        break
    fi
    sleep 1
done

kill "$SERVER_PID" 2>/dev/null
wait "$SERVER_PID" 2>/dev/null
popd >/dev/null
set -e

fail() {
    echo "FAIL: $1" >&2
    echo "Server log retained at $LOGS/server.log" >&2
    tail -n 40 "$LOGS/server.log" >&2
    exit 1
}

[ "$loaded" -eq 1 ] || fail "plugin did not report a successful load"

# Config must be generated on first run.
CONFIG="$(find "$WORK/server" -name config.toml -path "*$PLUGIN_NAME*" | head -n1)"
[ -n "$CONFIG" ] || fail "default config.toml was not generated"
grep -q "\[condense\]" "$CONFIG" || fail "config is missing module sections"

# No panics or plugin errors during a clean boot.
if grep -qiE "panic|plugin error|failed to load plugin" "$LOGS/server.log"; then
    fail "server log contains a panic or plugin load error"
fi

echo "PASS: plugin loaded, config generated, no load errors."
echo "Logs: $LOGS/server.log"
