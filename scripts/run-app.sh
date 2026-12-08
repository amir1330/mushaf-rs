#!/usr/bin/env bash
# Собирает и запускает Freya-клиент (по умолчанию).
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
exec cargo run --release -p quran-app-freya
