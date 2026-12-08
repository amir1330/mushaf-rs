#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

if [ ! -f web/dist/pkg/quran_web.js ]; then
  bash scripts/build-web.sh
fi
if [ ! -f data/quran.db ]; then
  echo "Нет data/quran.db — сначала выполните scripts/setup.sh" >&2
  exit 1
fi

exec cargo run --release -p quran-server --bin quran-server
