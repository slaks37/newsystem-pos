#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR/apps/cloud-api"
mkdir -p "$ROOT_DIR/.wrangler"
rm -f "$ROOT_DIR/.wrangler/build-worker.commit"

if [ -n "${SSL_CERT_FILE:-}" ]; then
  export CARGO_HTTP_CAINFO="$SSL_CERT_FILE"
fi
export WASM_BINDGEN_BIN="$(which wasm-bindgen)"
export ESBUILD_BIN="$ROOT_DIR/node_modules/.bin/esbuild"
export NEWSYSTEM_POS_BUILD_COMMIT="$(git -C "$ROOT_DIR" rev-parse HEAD)"

echo "[newsystem-pos-cloud-api] Building Rust Cloudflare Worker via worker-build..."
worker-build --release

echo "[newsystem-pos-cloud-api] Build output:"
ls -lh build/
if [ "$NEWSYSTEM_POS_BUILD_COMMIT" = "$(git -C "$ROOT_DIR" rev-parse HEAD)" ] &&
  [ -z "$(git -C "$ROOT_DIR" status --porcelain)" ]; then
  printf '%s\n' "$NEWSYSTEM_POS_BUILD_COMMIT" > "$ROOT_DIR/.wrangler/build-worker.commit"
fi
