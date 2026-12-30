#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/marg-lite-target}"
OUT_DIR="$ROOT_DIR/web/src/wasm"

source "$HOME/.cargo/env"
export PATH="$HOME/.local/bin:$PATH"

cd "$ROOT_DIR"
cargo build --release --target wasm32-unknown-unknown -p marg-wasm

rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR"
wasm-bindgen --target web --out-dir "$OUT_DIR" "$TARGET_DIR/wasm32-unknown-unknown/release/marg_wasm.wasm"

if command -v wasm-opt >/dev/null 2>&1; then
  wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int "$OUT_DIR/marg_wasm_bg.wasm" -o "$OUT_DIR/marg_wasm_bg.wasm"
fi

echo "=== WASM Output Sizes ==="
for f in marg_wasm_bg.wasm marg_wasm.js; do
  p="$OUT_DIR/$f"
  raw=$(stat -c%s "$p")
  gz=$(gzip -9 -c "$p" | wc -c)
  printf "  %-20s raw=%7d B (%.1f KB)  gz=%7d B (%.1f KB)\n" \
    "$f" "$raw" "$(awk "BEGIN{print $raw/1024}")" "$gz" "$(awk "BEGIN{print $gz/1024}")"
done
