#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR/apps/cloud-api"

if [ -n "${SSL_CERT_FILE:-}" ]; then
  export CARGO_HTTP_CAINFO="$SSL_CERT_FILE"
fi
export WASM_BINDGEN_BIN="$(which wasm-bindgen)"
export ESBUILD_BIN="$ROOT_DIR/node_modules/.bin/esbuild"

echo "[karsa-cloud-api] Building Rust Cloudflare Worker via worker-build..."
worker-build --release

echo "[karsa-cloud-api] Build output:"
ls -lh build/
