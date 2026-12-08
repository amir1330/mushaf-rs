#!/usr/bin/env bash
# Собирает один самодостаточный файл AppImage: приложение + все 604 страницы,
# база, шрифты. Ставится и запускается без Python, PDF и setup.sh.
#
#   bash scripts/package-appimage.sh            # -> dist/QuranReader-x86_64.AppImage
#
# Нужен appimagetool: положите его в .tools/appimagetool или задайте APPIMAGETOOL.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

OUT="$ROOT/dist"
APPDIR="$OUT/QuranReader.AppDir"
BIN="$ROOT/target/release/quran-app-freya"
TOOL="${APPIMAGETOOL:-$ROOT/.tools/appimagetool}"
if [ ! -x "$TOOL" ] && [ -x "$ROOT/.tools/appimagetool-dir/AppRun" ]; then
  TOOL="$ROOT/.tools/appimagetool-dir/AppRun"
fi

if [ ! -x "$TOOL" ]; then
  echo "→ appimagetool не найден: $TOOL" >&2
  echo "  скачать: https://github.com/AppImage/appimagetool/releases" >&2
  exit 1
fi

echo "→ release build"
cargo build --release -p quran-app-freya

for need in data/quran.db data/pages/001.webp data/pages/604.webp; do
  [ -e "$ROOT/$need" ] || { echo "нет $need — сначала scripts/setup.sh" >&2; exit 1; }
done

echo "→ AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/quran-reader" \
         "$APPDIR/usr/share/icons/hicolor/512x512/apps" \
         "$APPDIR/usr/share/applications"

install -m 0755 "$BIN" "$APPDIR/usr/bin/quran-reader"

# только рантайм-данные: без data/raw (PDF и промежуточные рендеры)
mkdir -p "$APPDIR/usr/share/quran-reader/data"
cp -r data/pages "$APPDIR/usr/share/quran-reader/data/pages"
cp -r data/fonts "$APPDIR/usr/share/quran-reader/data/fonts"
# база едет в journal_mode=DELETE и без -wal/-shm: так она открывается
# read-only прямо из squashfs (WAL на read-only носителе не открывается)
python3 - "$ROOT/data/quran.db" "$APPDIR/usr/share/quran-reader/data/quran.db" <<'PYEOF'
import shutil, sqlite3, sys
src, dst = sys.argv[1], sys.argv[2]
shutil.copyfile(src, dst)
con = sqlite3.connect(dst)
con.execute("PRAGMA wal_checkpoint(TRUNCATE)")
con.execute("PRAGMA journal_mode=DELETE")
con.close()
PYEOF

install -m 0644 "$ROOT/assets/mushaf.png" \
  "$APPDIR/usr/share/icons/hicolor/512x512/apps/quran-reader.png"
cp "$APPDIR/usr/share/icons/hicolor/512x512/apps/quran-reader.png" "$APPDIR/quran-reader.png"

cat > "$APPDIR/quran-reader.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Коран
Name[en]=Quran
Comment=Мусхаф Медины, перевод Кулиева, тафсир ас-Саади
Exec=quran-reader
Icon=quran-reader
Terminal=false
Categories=Education;Literature;
Keywords=quran;коран;мусхаф;قرآن;
StartupWMClass=org.quran.reader
DESKTOP
cp "$APPDIR/quran-reader.desktop" "$APPDIR/usr/share/applications/quran-reader.desktop"

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export APPDIR="$HERE"
exec "$HERE/usr/bin/quran-reader" "$@"
APPRUN
chmod +x "$APPDIR/AppRun"

echo "→ AppImage"
ARCH=x86_64 "$TOOL" "$APPDIR" "$OUT/QuranReader-x86_64.AppImage"

ls -lh "$OUT/QuranReader-x86_64.AppImage"
echo "готово: $OUT/QuranReader-x86_64.AppImage"
