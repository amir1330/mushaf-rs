//! Ядро приложения без UI-зависимостей: база, настройки, палитра системы.

use std::path::PathBuf;

use quran_server::Db;

pub struct Palette {
    pub bg: (u8, u8, u8),
    pub surf: (u8, u8, u8),
    pub surf2: (u8, u8, u8),
    pub bd: (u8, u8, u8),
    pub bd2: (u8, u8, u8),
    pub tx: (u8, u8, u8),
    pub mu: (u8, u8, u8),
    pub mu2: (u8, u8, u8),
    pub acc: (u8, u8, u8),
    /// цвет текста поверх акцента (on_primary)
    pub acc_fg: (u8, u8, u8),
    pub dark: bool,
}

/// Обе палитры DMS Shell: тёмная и светлая, и текущий режим оболочки.
pub struct SysPalettes {
    pub dark: Palette,
    pub light: Palette,
    pub mode_dark: bool,
}

/// Открыть базу: сначала read-only (пакеты, read-only носители),
/// при неудаче — рабочая копия в ~/.local/share/mushaf.
pub fn open_db() -> Db {
    let path = quran_server::db_path();
    if let Ok(db) = Db::open_read(&path) {
        return db;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let dir = PathBuf::from(&home).join(".local/share/mushaf");
    let _ = std::fs::create_dir_all(&dir);
    let copy = dir.join("quran.db");
    let need = match (std::fs::metadata(&copy), std::fs::metadata(&path)) {
        (Ok(c), Ok(src)) => c.len() != src.len(),
        _ => true,
    };
    if need {
        std::fs::copy(&path, &copy).unwrap_or_else(|e| {
            panic!("не удалось открыть БД {}: {e}", path.display())
        });
    }
    Db::open(&copy).unwrap_or_else(|e| panic!("БД {}: {e}", copy.display()))
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct UIState {
    #[serde(default = "d42")]
    pub page: u16,
    #[serde(default = "yes")]
    pub dark: bool,
    #[serde(default)]
    pub bookmarks: Vec<(u8, u16)>,
}
fn d42() -> u16 {
    42
}
fn yes() -> bool {
    true
}

pub fn ui_path() -> PathBuf {
    if let Ok(p) = std::env::var("QURAN_STATE") {
        return PathBuf::from(p);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/mushaf/ui.json")
}

pub fn load_ui() -> UIState {
    std::fs::read_to_string(ui_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_ui(state: &UIState) {
    let path = ui_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(raw) = serde_json::to_string_pretty(state) {
        let _ = std::fs::write(path, raw);
    }
}

/// Все файлы палитры DMS Shell (state/cache/wal), свежие первыми.
/// QURAN_DMS_COLORS — переопределение для тестов и отладки.
fn palette_files() -> Vec<PathBuf> {
    let mut out: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    if let Ok(p) = std::env::var("QURAN_DMS_COLORS") {
        let p = PathBuf::from(p);
        if p.exists() {
            out.push((std::time::SystemTime::UNIX_EPOCH, p));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        for sub in [".local/state/dms", ".cache/dms", ".cache/wal"] {
            for name in ["dms-colors.json", "colors.json"] {
                let p = PathBuf::from(&home).join(sub).join(name);
                if let Ok(m) = std::fs::metadata(&p).and_then(|m| m.modified()) {
                    out.push((m, p));
                }
            }
        }
    }
    // свежие первыми; env-переопределение всегда первым
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, p)| p).collect()
}

/// Палитра текущего режима: первый файл, который удалось разобрать.
pub fn system_palette() -> Option<Palette> {
    for path in palette_files() {
        if let Some(p) = parse_single(&path) {
            return Some(p);
        }
    }
    None
}

fn parse_single(path: &PathBuf) -> Option<Palette> {
    let txt = std::fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
    let mode = v.get("mode").and_then(|m| m.as_str()).unwrap_or("dark");
    let c = v
        .get("colors")
        .and_then(|c| c.get(mode))
        .or_else(|| v.get("colors"))
        .unwrap_or(&v);
    palette_from(c)
}

/// Тёмная и светлая палитры DMS и текущий режим: первый файл,
/// в котором есть обе секции (например dms-colors.json, а не pywal).
pub fn system_palettes() -> Option<SysPalettes> {
    for path in palette_files() {
        if let Some(sp) = parse_palettes(&path) {
            return Some(sp);
        }
    }
    None
}

fn parse_palettes(path: &PathBuf) -> Option<SysPalettes> {
    let txt = std::fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
    let colors = v.get("colors")?;
    let dark = palette_from(colors.get("dark")?)?;
    let light = palette_from(colors.get("light").unwrap_or(colors.get("dark")?))?;
    let mode_dark = v
        .get("mode")
        .and_then(|m| m.as_str())
        .map(|m| m == "dark")
        .unwrap_or(false);
    Some(SysPalettes { dark, light, mode_dark })
}

fn hex(v: &serde_json::Value) -> Option<(u8, u8, u8)> {
    let s = v.as_str()?.trim_start_matches('#');
    if s.len() < 6 {
        return None;
    }
    Some((
        u8::from_str_radix(&s[0..2], 16).ok()?,
        u8::from_str_radix(&s[2..4], 16).ok()?,
        u8::from_str_radix(&s[4..6], 16).ok()?,
    ))
}

fn pick(v: &serde_json::Value, keys: &[&str]) -> Option<(u8, u8, u8)> {
    for k in keys {
        if let Some(c) = v.get(*k).and_then(hex) {
            return Some(c);
        }
    }
    None
}

fn palette_from(c: &serde_json::Value) -> Option<Palette> {
    let bg = pick(c, &["background", "surface", "base"])?;
    let tx = pick(c, &["on_background", "on_surface", "text", "foreground"])?;
    let acc = pick(c, &["primary", "accent", "blue"])?;
    let acc_fg = pick(c, &["on_primary", "on_accent", "primary_foreground"])
        .unwrap_or((255, 255, 255));
    let surf = pick(c, &["surface_container", "surface", "surface1"]).unwrap_or(bg);
    let surf2 = pick(
        c,
        &[
            "surface_container_high",
            "surface_container_highest",
            "surface2",
        ],
    )
    .unwrap_or(surf);
    let bd = pick(c, &["outline_variant", "outline", "border"]).unwrap_or(bg);
    let bd2 = pick(c, &["outline", "outline_variant"]).unwrap_or(bd);
    let mu = pick(c, &["on_surface_variant", "secondary"]).unwrap_or(tx);
    let dark = bg.0 as u32 * 30 + bg.1 as u32 * 59 + bg.2 as u32 * 11 < 12800;
    Some(Palette {
        bg,
        surf,
        surf2,
        bd,
        bd2,
        tx,
        mu,
        mu2: bd2,
        acc,
        acc_fg,
        dark,
    })
}

/// Текст для копирования аята: арабский → перевод → тафсир → источник.
pub fn ayah_clipboard(a: &quran_model::AyahData, surah_name: &str) -> String {
    let mut out = format!("{}\n\n{}", a.text, a.translation);
    if let Some(t) = a.tafsir.as_ref() {
        out.push_str(&format!("\n\n{t}"));
    }
    out.push_str(&format!(
        "\n\n— сура «{surah_name}», аят {}:{}",
        a.surah, a.ayah
    ));
    out
}
