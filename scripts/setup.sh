#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"

if ! rustup target list --installed | grep -q wasm32-unknown-unknown; then
  echo "→ adding wasm32 target"
  rustup target add wasm32-unknown-unknown
fi

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "→ installing wasm-bindgen-cli 0.2.130 (needed by crates/web)"
  cargo install wasm-bindgen-cli --version 0.2.130 --locked
fi

if [ ! -f data/quran.db ] || [ ! -f data/fonts/amiri-quran.woff2 ]; then
  echo "→ fetching Quran text, translation and tafsir"
  cargo run --release -p quran-server --bin quran-seed
fi

echo "→ preparing fonts and hitboxes"
python3 scripts/woff2ttf.py

echo "→ building official mushaf pages and ayah hitboxes"
if python3 -c "import PIL, numpy, cv2" 2>/dev/null; then
  python3 scripts/build_mushaf.py
else
  python3 -m venv .venv
  .venv/bin/pip install -q -r scripts/requirements.txt
  .venv/bin/python scripts/build_mushaf.py
fi

bash scripts/build-web.sh
echo
echo "Готово. Запуск: bash scripts/run.sh"
