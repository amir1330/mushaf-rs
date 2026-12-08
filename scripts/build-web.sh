#!/usr/bin/env bash
export PATH="$HOME/.cargo/bin:$PATH"
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p quran-web --target wasm32-unknown-unknown --release
rm -rf web/dist/pkg
mkdir -p web/dist
wasm-bindgen --target web --no-typescript --out-dir web/dist/pkg \
  target/wasm32-unknown-unknown/release/quran_web.wasm
cp web/index.html web/style.css web/dist/
echo "web/dist ready"
