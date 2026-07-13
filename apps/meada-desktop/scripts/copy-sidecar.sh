#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
TARGET_DIR="$ROOT/apps/meada-desktop/src-tauri/binaries"
mkdir -p "$TARGET_DIR"

cd "$ROOT"
if [ "${RELEASE:-0}" = "1" ]; then
  cargo build -p meada-server --release --bin meada-server
  PROFILE="release"
else
  cargo build -p meada-server --bin meada-server
  PROFILE="debug"
fi

CARGO_TARGET="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
BIN="$CARGO_TARGET/$PROFILE/meada-server"
TRIPLE="$(rustc -vV | awk '/host:/ {print $2}')"

cp "$BIN" "$TARGET_DIR/meada-server-$TRIPLE"
echo "Copied meada-server sidecar to $TARGET_DIR/meada-server-$TRIPLE"
