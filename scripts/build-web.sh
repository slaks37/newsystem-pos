#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
BUILD_COMMIT="$(git rev-parse HEAD)"
mkdir -p .wrangler
rm -f .wrangler/build-web.commit

if [ -n "${SSL_CERT_FILE:-}" ]; then
  export CARGO_HTTP_CAINFO="$SSL_CERT_FILE"
fi
PROFILE="${NEWSYSTEM_POS_BUILD_PROFILE:-release}"

echo "[newsystem-pos-web] Building Leptos CSR WASM ($PROFILE)..."
if [ "$PROFILE" = "release" ]; then
  cargo build -p newsystem-pos-web --target wasm32-unknown-unknown --release
  WASM_PATH="target/wasm32-unknown-unknown/release/newsystem_pos_web.wasm"
else
  cargo build -p newsystem-pos-web --target wasm32-unknown-unknown
  WASM_PATH="target/wasm32-unknown-unknown/debug/newsystem_pos_web.wasm"
fi

rm -rf apps/web/dist
mkdir -p apps/web/dist/pkg

echo "[newsystem-pos-web] Running wasm-bindgen..."
wasm-bindgen "$WASM_PATH" \
  --out-dir apps/web/dist/pkg \
  --target web \
  --no-typescript

if command -v wasm-opt >/dev/null 2>&1 && [ "$PROFILE" = "release" ]; then
  echo "[newsystem-pos-web] Optimizing WASM bundle with wasm-opt..."
  wasm-opt -Oz apps/web/dist/pkg/newsystem_pos_web_bg.wasm -o apps/web/dist/pkg/newsystem_pos_web_bg.wasm
elif [ "$PROFILE" = "release" ] && command -v python3 >/dev/null 2>&1; then
  echo "[newsystem-pos-web] Stripping WASM debug 'name' custom section for low-end mobile startup..."
  python3 - <<'PY'
p = "apps/web/dist/pkg/newsystem_pos_web_bg.wasm"
data = open(p, "rb").read()
out = bytearray(data[:8])
pos = 8
def read_leb(buf, idx):
    val = 0; shift = 0
    while True:
        b = buf[idx]; idx += 1
        val |= (b & 0x7f) << shift
        if not (b & 0x80): return val, idx
        shift += 7
while pos < len(data):
    sec_start = pos
    sec_id = data[pos]; pos += 1
    size, payload_start = read_leb(data, pos)
    end = payload_start + size
    keep = True
    if sec_id == 0:
        nlen, nstart = read_leb(data, payload_start)
        name = data[nstart:nstart+nlen].decode("utf-8", "replace")
        if name == "name":
            keep = False
    if keep:
        out.extend(data[sec_start:end])
    pos = end
open(p, "wb").write(out)
PY
fi

echo "[newsystem-pos-web] Copying PWA static assets..."
cp apps/web/static/index.html apps/web/dist/index.html
cp apps/web/static/manifest.webmanifest apps/web/dist/manifest.webmanifest
cp apps/web/static/sw.js apps/web/dist/sw.js
cp -R apps/web/static/site apps/web/dist/site
cp node_modules/@point-of-sale/receipt-printer-encoder/dist/receipt-printer-encoder.umd.js apps/web/dist/site/thermal-sdk.js
cp node_modules/@point-of-sale/receipt-printer-encoder/LICENSE apps/web/dist/site/thermal-sdk.LICENSE.txt
node scripts/build-cinematic.mjs
mkdir -p apps/web/dist/site/ocr
cp node_modules/tesseract.js/dist/{tesseract.min.js,worker.min.js,tesseract.min.js.LICENSE.txt,worker.min.js.LICENSE.txt} apps/web/dist/site/ocr/
cp node_modules/tesseract.js-core/tesseract-core-lstm.wasm.js apps/web/dist/site/ocr/
cp node_modules/@tesseract.js-data/ind/4.0.0_best_int/ind.traineddata.gz apps/web/dist/site/ocr/
cp node_modules/tesseract.js/LICENSE.md apps/web/dist/site/ocr/LICENSE.md
cp node_modules/tesseract.js-core/LICENSE apps/web/dist/site/ocr/LICENSE-core

echo "[newsystem-pos-web] Building Tailwind CSS..."
npx tailwindcss -i apps/web/styles/input.css -o apps/web/dist/styles.css --minify

WASM_SIZE=$(wc -c < apps/web/dist/pkg/newsystem_pos_web_bg.wasm | tr -d ' ')
echo "[newsystem-pos-web] Done! WASM size: ${WASM_SIZE} bytes -> apps/web/dist/"
if [ "$PROFILE" = "release" ] && [ "$BUILD_COMMIT" = "$(git rev-parse HEAD)" ] &&
  [ -z "$(git status --porcelain)" ]; then
  printf '%s\n' "$BUILD_COMMIT" > .wrangler/build-web.commit
fi
