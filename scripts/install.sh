#!/usr/bin/env bash
# Ставит Mushaf в систему пользователя: бинарь в PATH, данные, иконку и
# .desktop — после этого приложение видно в любом лаунчере (rofi/wofi/dms/gnome).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
PREFIX="${PREFIX:-$HOME/.local}"
DATA="$HOME/.local/share/mushaf"
BIN="$PREFIX/bin/mushaf"

echo "→ сборка release"
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release -p quran-app-freya

echo "→ бинарь: $BIN"
mkdir -p "$PREFIX/bin"
install -m 0755 target/release/quran-app-freya "$BIN"

echo "→ данные: $DATA"
mkdir -p "$DATA/data"
if [ ! -d data/pages ] && [ -n "${MUSHAF_DATA_URL:-}" ]; then
  echo "→ качаю данные: $MUSHAF_DATA_URL"
  mkdir -p data
  curl -fL "$MUSHAF_DATA_URL" -o /tmp/mushaf-data.tar.zst
  tar --zstd -xf /tmp/mushaf-data.tar.zst -C data
fi
if [ -d data/pages ] && [ -f data/quran.db ]; then
  rm -rf "$DATA/data/pages"
  cp -r data/pages "$DATA/data/pages"
  cp -r data/fonts "$DATA/data/fonts"
  cp data/quran.db "$DATA/data/quran.db"
else
  echo "  (нет data/pages или data/quran.db — собери их скриптами в scripts/)" >&2
fi

echo "→ иконка и .desktop"
ICON_DIR="$HOME/.local/share/icons/hicolor/512x512/apps"
mkdir -p "$ICON_DIR" "$HOME/.local/share/applications"
install -m 0644 assets/mushaf.png "$ICON_DIR/mushaf.png"
cat > "$HOME/.local/share/applications/mushaf.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Mushaf
Name[ru]=Мусхаф
Comment=Мусхаф Медины, перевод Кулиева, тафсир ас-Саади
Comment[en]=Madinah mushaf with Kuliev translation and As-Saadi tafsir
Exec=$BIN
Icon=mushaf
Terminal=false
Categories=Education;Literature;
Keywords=quran;коран;мусхаф;قرآن;
StartupWMClass=org.quran.reader
DESKTOP
command -v update-desktop-database >/dev/null && update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo
echo "готово:"
echo "  запуск из терминала: mushaf"
echo "  в лаунчере: ищи «Mushaf» / «Сухуф»"
