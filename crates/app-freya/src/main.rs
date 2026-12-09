//! Quran reader — native client on Freya (Skia).
//!
//! Port of `docs/quran-ui.html`: quiet shell, page only at rest, everything
//! else on demand.

mod pages;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use freya::animation::*;
use freya::elements::image::ImageHandle;
use freya::prelude::*;
use quran_model::{AyahData, Division, Divisions, PageData, Segment, Surah};
use quran_server::Db;
use skia_safe as sk;

const TOPBAR_H: f32 = 52.0;
const PANEL_W: f32 = 440.0;
const DRAWER_W: f32 = 400.0;
const PAGE_RATIO: f32 = 1200.0 / 1843.0;

const UI: &str = "Inter";
const UI_MID: &str = "Inter Medium";
const UI_SEMI: &str = "Inter SemiBold";
const AR: &str = "Amiri Quran";

type C = (u8, u8, u8);

// ---------------------------------------------------------------- tokens

#[derive(Clone, Copy)]
struct Pal {
    bg: C,
    surf: C,
    surf2: C,
    bd: C,
    bd2: C,
    tx: C,
    mu: C,
    mu2: C,
    ico: C,
    acc: C,
    acc_a: (u8, u8, u8, u8),
    hov: (u8, u8, u8, u8),
    sh: (u8, u8, u8, u8),
    scrim: (u8, u8, u8, u8),
}

impl Pal {
    const DARK: Pal = Pal {
        bg: (0x0F, 0x10, 0x11),
        surf: (0x16, 0x17, 0x1A),
        surf2: (0x1C, 0x1D, 0x21),
        bd: (0x26, 0x28, 0x2D),
        bd2: (0x2F, 0x32, 0x38),
        tx: (0xED, 0xEE, 0xF0),
        mu: (0x86, 0x8B, 0x94),
        mu2: (0x5E, 0x63, 0x6B),
        ico: (0xB6, 0xBB, 0xC4),
        acc: (0x6F, 0xB7, 0xA8),
        acc_a: (111, 183, 168, 54),
        hov: (255, 255, 255, 12),
        sh: (0, 0, 0, 110),
        scrim: (0, 0, 0, 150),
    };

    const LIGHT: Pal = Pal {
        bg: (0xF1, 0xEB, 0xDA),
        surf: (0xFF, 0xFF, 0xFF),
        surf2: (0xF4, 0xF4, 0xF2),
        bd: (0xE4, 0xE4, 0xE1),
        bd2: (0xD5, 0xD5, 0xD1),
        tx: (0x1A, 0x1B, 0x1D),
        mu: (0x6B, 0x70, 0x78),
        mu2: (0x92, 0x97, 0x9E),
        ico: (0x4B, 0x50, 0x58),
        acc: (0x2F, 0x84, 0x75),
        acc_a: (47, 132, 117, 46),
        hov: (0, 0, 0, 8),
        sh: (0, 0, 0, 45),
        scrim: (0, 0, 0, 90),
    };
}

// ---------------------------------------------------------------- main

fn main() {
    launch(
        LaunchConfig::new()
            .with_font(
                UI,
                Bytes::from_static(include_bytes!("../../../data/fonts/Inter-Regular.ttf")),
            )
            .with_font(
                UI_MID,
                Bytes::from_static(include_bytes!("../../../data/fonts/Inter-Medium.ttf")),
            )
            .with_font(
                UI_SEMI,
                Bytes::from_static(include_bytes!("../../../data/fonts/Inter-SemiBold.ttf")),
            )
            .with_font(
                AR,
                Bytes::from_static(include_bytes!("../../../data/fonts/amiri-quran.ttf")),
            )
            .with_window({
                let mut cfg = WindowConfig::new(app)
                    .with_title("Коран · Мусхаф Медины")
                    .with_size(1600.0, 1000.0)
                    .with_min_size(900.0, 640.0)
                    .with_app_id("org.quran.reader");
                if let Some(icon) = app_icon() {
                    cfg = cfg.with_icon(icon);
                }
                cfg
            }),
    );
}

/// База открывается только для чтения; если носитель не даёт даже этого
/// (WAL без -shm на read-only), делаем рабочую копию в домашнем каталоге.
fn open_db() -> Db {
    let path = quran_server::db_path();
    if let Ok(db) = Db::open_read(&path) {
        return db;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let dir = std::path::PathBuf::from(home).join(".local/share/mushaf");
    let _ = std::fs::create_dir_all(&dir);
    let copy = dir.join("quran.db");
    let need_copy = match (std::fs::metadata(&copy), std::fs::metadata(&path)) {
        (Ok(c), Ok(src)) => c.len() != src.len(),
        _ => true,
    };
    if need_copy {
        if let Err(e) = std::fs::copy(&path, &copy) {
            panic!(
                "не удалось открыть БД {} и скопировать её в {}: {e}",
                path.display(),
                copy.display()
            );
        }
    }
    Db::open(&copy).unwrap_or_else(|e| {
        panic!(
            "не удалось открыть БД {} (и копию {}): {e}",
            path.display(),
            copy.display()
        )
    })
}

fn app_icon() -> Option<freya::winit::window::Icon> {
    use freya::winit::window::Icon;
    let bytes = include_bytes!("../../../assets/mushaf.png");
    let img = sk::Image::from_encoded(sk::Data::new_copy(bytes))?;
    let (w, h) = (img.width(), img.height());
    let info = sk::ImageInfo::new(
        (w, h),
        sk::ColorType::RGBA8888,
        sk::AlphaType::Unpremul,
        None,
    );
    let mut px = vec![0u8; (w as usize) * (h as usize) * 4];
    img.read_pixels(
        &info,
        &mut px,
        (w as usize) * 4,
        (0, 0),
        sk::image::CachingHint::Disallow,
    );
    Icon::from_rgba(px, w as u32, h as u32).ok()
}


// ---------------------------------------------------------------- system palette

fn hex_c(v: &serde_json::Value) -> Option<C> {
    let s = v.as_str()?;
    let s = s.trim_start_matches('#');
    if s.len() < 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

fn pick(v: &serde_json::Value, keys: &[&str]) -> Option<C> {
    for k in keys {
        if let Some(c) = v.get(*k).and_then(hex_c) {
            return Some(c);
        }
        if let Some(c) = v.get("colors").and_then(|c| c.get(*k)).and_then(hex_c) {
            return Some(c);
        }
    }
    None
}

/// Палитра из DMS Shell / Quickshell, если она есть. Иначе — своя тема.
fn palette_mtime() -> u64 {
    let home = std::env::var("HOME").unwrap_or_default();
    let p = format!("{home}/.local/state/dms/dms-colors.json");
    std::fs::metadata(&p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn system_palette() -> Option<Pal> {
    // без кэша: читаем самый свежий файл при каждой отрисовке
    read_system_palette()
}

fn read_system_palette() -> Option<Pal> {
    {
        let home = std::env::var("HOME").ok()?;
        let candidates = [
            format!("{home}/.local/state/dms/dms-colors.json"),
            format!("{home}/.cache/dms/dms-colors.json"),
            format!("{home}/.config/DankMaterialShell/colors.json"),
            format!("{home}/.config/quickshell/colors.json"),
            format!("{home}/.cache/wal/colors.json"),
        ];
        let mut candidates: Vec<_> = candidates
            .into_iter()
            .filter_map(|p| {
                let m = std::fs::metadata(&p).ok()?.modified().ok()?;
                Some((m, p))
            })
            .collect();
        candidates.sort_by_key(|(m, _)| *m);
        for (_, path) in candidates.into_iter().rev() {
            let Ok(txt) = std::fs::read_to_string(&path) else { continue };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) else { continue };
            // DMS: { mode, colors: { dark: {...}, light: {...} } }
            let mode = v
                .get("mode")
                .and_then(|m| m.as_str())
                .unwrap_or("dark")
                .to_string();
            let c = v
                .get("colors")
                .and_then(|c| c.get(&mode))
                .or_else(|| v.get("colors"))
                .unwrap_or(&v);
            let bg = pick(c, &["background", "surface", "base"]);
            let tx = pick(c, &["on_background", "on_surface", "text", "foreground"]);
            let acc = pick(c, &["primary", "accent", "blue"]);
            let (Some(bg), Some(tx), Some(acc)) = (bg, tx, acc) else {
                if std::env::var_os("QURAN_TRACE").is_some() {
                    eprintln!("[palette] {path}: нет background/on_background/primary");
                }
                continue;
            };
            if std::env::var_os("QURAN_TRACE").is_some() {
                eprintln!("[palette] {path} mode={mode} bg={bg:?} acc={acc:?}");
            }
            let surf = pick(c, &["surface_container", "surface", "surface1"]).unwrap_or(bg);
            let surf2 =
                pick(c, &["surface_container_high", "surface_container_highest", "surface2"])
                    .unwrap_or(surf);
            let bd = pick(c, &["outline_variant", "outline", "border"]).unwrap_or(bg);
            let bd2 = pick(c, &["outline", "outline_variant"]).unwrap_or(bd);
            let mu = pick(c, &["on_surface_variant", "secondary"]).unwrap_or(tx);
            let lum = (bg.0 as u32 * 30 + bg.1 as u32 * 59 + bg.2 as u32 * 11) / 100;
            let dark = lum < 128;
            return Some(Pal {
                bg,
                surf,
                surf2,
                bd,
                bd2,
                tx,
                mu,
                mu2: bd2,
                ico: mu,
                acc,
                acc_a: (acc.0, acc.1, acc.2, if dark { 54 } else { 46 }),
                hov: if dark { (255, 255, 255, 12) } else { (0, 0, 0, 8) },
                sh: (0, 0, 0, if dark { 120 } else { 45 }),
                scrim: (0, 0, 0, if dark { 150 } else { 90 }),
            });
        }
        None
    }
}

// ---------------------------------------------------------------- state

pub fn app() -> impl IntoElement {
    let db = use_hook(|| Rc::new(open_db()));

    let page = use_state(|| {
        let total = Db::open(&quran_server::db_path())
            .map(|d| d.total_pages)
            .unwrap_or(604);
        load_ui().map(|u| u.page).unwrap_or(42).clamp(1, total)
    });
    let cache = use_hook(|| {
        let c = pages::PageCache::new(16);
        // первый кадр должен сразу содержать страницу, без «пустого» мигания
        c.load_now(*page.peek());
        c
    });
    let cache_rev = use_state(|| 0u64);
    let pic_cache = use_hook(|| {
        RefCell::new(std::collections::HashMap::<u16, (f32, f32, Element)>::new())
    });
    // кэш готовой карточки страницы: переключение вкладок не должно её пересобирать
    let card_cache = use_hook(|| {
        RefCell::new(std::collections::HashMap::<
            u16,
            ((u16, Option<(u8, u16)>, Option<(u8, u16)>, u32, u32), Element),
        >::new())
    });
    let shown = use_hook(|| RefCell::new(None::<(u16, pages::Sheet)>));

    let selected = use_state::<Option<(u8, u16)>>(|| {
        let v = std::env::var("QURAN_SEL").ok()?;
        let mut it = v.split(':');
        let s = it.next()?.parse::<u8>().ok()?;
        let a = it.next()?.parse::<u16>().ok()?;
        Some((s, a))
    });
    let hover = use_state::<Option<(u8, u16)>>(|| None);
    let win = use_state(|| {
        if let Ok(v) = std::env::var("QURAN_SIZE") {
            let mut it = v.split('x');
            if let (Some(w), Some(h)) = (it.next(), it.next()) {
                if let (Ok(w), Ok(h)) = (w.parse::<f32>(), h.parse::<f32>()) {
                    return (w, h);
                }
            }
        }
        (1600.0f32, 1000.0f32)
    });
    let dark = use_state(|| {
        std::env::var_os("QURAN_LIGHT").is_none() && load_ui().map(|u| u.dark).unwrap_or(true)
    });
    let drawer = use_state(|| std::env::var("QURAN_UI").as_deref() == Ok("drawer"));
    let tab = use_state(|| Tab::Surahs);
    let filter = use_state(String::new);
    let palette = use_state(|| std::env::var("QURAN_UI").as_deref() == Ok("palette"));
    let query = use_state(|| {
        if std::env::var("QURAN_UI").as_deref() == Ok("palette") {
            "милость".to_string()
        } else {
            String::new()
        }
    });
    let settings = use_state(|| false);
    let pal_idx = use_state(|| 0usize);
    let pager_until = use_state(|| Instant::now() + Duration::from_secs(2));
    let pal_rev = use_state(|| 0u64);
    // файловый watcher: событие, а не таймер
    let pal_rx = use_hook(|| {
        use std::sync::{Arc, Mutex};
        use notify::Watcher;
        let (tx, rx) = std::sync::mpsc::channel();
        let tx_file = tx.clone();
        let mut watcher = notify::recommended_watcher(move |_r: notify::Result<notify::Event>| {
            let _ = tx_file.send(());
        })
        .expect("watcher");
        let home = std::env::var("HOME").unwrap_or_default();
        for sub in [".local/state/dms", ".cache/dms", ".cache/wal"] {
            let dir = std::path::PathBuf::from(&home).join(sub);
            let _ = watcher.watch(&dir, notify::RecursiveMode::NonRecursive);
        }
        // org.freedesktop.portal.Settings: смена color-scheme приходит системным сигналом
        let tx_portal = tx.clone();
        std::thread::Builder::new()
            .name("theme-portal".into())
            .spawn(move || {
                let Ok(conn) = zbus::blocking::Connection::session() else { return };
                let portal = zbus::blocking::Proxy::new(
                    &conn,
                    "org.freedesktop.portal.Desktop",
                    "/org/freedesktop/portal/desktop",
                    "org.freedesktop.portal.Settings",
                );
                let portal = match portal {
                    Ok(p) => p,
                    Err(_) => return,
                };
                let Ok(mut sig) = portal.receive_signal("SettingChanged") else { return };
                while let Some(_) = sig.next() {
                    let _ = tx_portal.send(());
                }
            })
            .ok();
        Box::leak(Box::new(watcher));
        Arc::new(Mutex::new(rx))
    });

    let bookmarks = use_state::<Vec<(u8, u16)>>(|| {
        if let Ok(v) = std::env::var("QURAN_MARKS") {
            v.split(',')
                .filter_map(|item| {
                    let mut it = item.split(':');
                    let s = it.next()?.parse::<u8>().ok()?;
                    let a = it.next()?.parse::<u16>().ok()?;
                    Some((s, a))
                })
                .collect()
        } else {
            load_ui().map(|u| u.bookmarks).unwrap_or_default()
        }
    });
    let toast_text = use_state(String::new);
    let toast_on = use_state(|| false);
    let toast_until = use_state(Instant::now);
    let zoom = use_state(|| 1.0f32);
    let hover_id = use_state::<Option<u64>>(|| None);
    let hv = Hv { id: hover_id };
    let pager_on = use_state(|| true);

    // анимация только на открытие панели, а не на смену аята (иначе мигает)
    let panel_key = selected().is_some();
    let panel_anim = use_animation_with_dependencies(&panel_key, |conf, _| {
        conf.on_creation(OnCreation::Run);
        conf.on_change(OnChange::Rerun);
        AnimNum::new(0.0, 1.0).time(190).ease(Ease::Out)
    });
    let panel_v = 1.0f32;
    let _ = &panel_anim;

    let modal_key = (palette(), settings());
    let modal_anim = use_animation_with_dependencies(&modal_key, |conf, _| {
        conf.on_creation(OnCreation::Run);
        conf.on_change(OnChange::Rerun);
        AnimNum::new(0.0, 1.0).time(150).ease(Ease::Out)
    });
    let modal_v = modal_anim.read().value();

    let _pal = *pal_rev.read();
    let p = system_palette().unwrap_or(if dark() { Pal::DARK } else { Pal::LIGHT });
    let total = db.total_pages;

    let (ww, wh) = win();
    if std::env::var_os("QURAN_TRACE").is_some() {
        eprintln!("[win] {ww} x {wh}");
    }
    let sel = selected();
    let panel_open = sel.is_some();
    let drawer_open = drawer();
    // Боковые панели — оверлеи: страница не сдвигается и не уменьшается.
    let avail_w = ww;
    let _ = (panel_open, drawer_open);

    // Авто-разворот: две страницы, только если окно достаточно широкое.
    let zoom_v = zoom();
    let auto_spread = ww >= 1400.0 && zoom_v <= 1.01;
    let spread_on = match std::env::var("QURAN_PAGES").ok().as_deref() {
        Some("1") => false,
        Some("2") => true,
        _ => auto_spread,
    };
    let raw = (*page.read()).clamp(1, total);
    let cur = if spread_on && raw % 2 == 0 {
        (raw - 1).max(1)
    } else {
        raw
    };
    let pages: Vec<u16> = if spread_on && cur < total {
        vec![cur, cur + 1]
    } else {
        vec![cur]
    };
    // на экране: слева — следующая страница, справа — текущая (книга читается RTL)
    let display: Vec<u16> = if pages.len() == 2 {
        vec![pages[1], pages[0]]
    } else {
        pages.clone()
    };

    let data: Option<PageData> = db.page(cur).ok().flatten();
    let ayah: Option<AyahData> = match sel {
        Some((s, a)) => db.ayah(s, a).ok().flatten(),
        None => None,
    };
    let surahs: Rc<Vec<Surah>> = use_hook({
        let db = Rc::clone(&db);
        move || Rc::new(db.surahs().unwrap_or_default())
    });
    let divisions: Rc<Divisions> = use_hook({
        let db = Rc::clone(&db);
        move || {
            Rc::new(db.divisions().unwrap_or(Divisions {
                juz: Vec::new(),
                hizb: Vec::new(),
            }))
        }
    });

    // decode worker → redraw
    use_future({
        let cache = Rc::clone(&cache);
        let mut rev = cache_rev;
        let page = page;
        move || {
            let cache = Rc::clone(&cache);
            async move {
                loop {
                    timer(Duration::from_millis(40)).await;
                    let cur = *page.peek();
                    let keep = [cur, cur + 1, cur + 2, cur + 3];
                    if cache.pump(&keep) {
                        let n = *rev.peek() + 1;
                        rev.set(n);
                    }
                }
            }
        }
    });

    // persistence
    use_side_effect({
        let page = page;
        let dark = dark;
        move || {
            save_ui(UIState {
                page: *page.read(),
                dark: *dark.read(),
                bookmarks: bookmarks.read().clone(),
            });
        }
    });

    // pager auto-hide
    use_future({
        let until = pager_until;
        let mut on = pager_on;
        let mut pr = pal_rev;
        let rx_outer = std::sync::Arc::clone(&pal_rx);
        move || {
            let rx = std::sync::Arc::clone(&rx_outer);
            async move {
            loop {
                timer(Duration::from_millis(900)).await;
                if *on.peek() && Instant::now() > *until.peek() {
                    on.set(false);
                }
                if rx.lock().unwrap().try_recv().is_ok() {
                    let v = *pr.peek() + 1;
                    pr.set(v);
                    Platform::get().current_window().request_redraw();
                }
                if *toast_on.peek() && Instant::now() > *toast_until.peek() {
                    let mut on = toast_on;
                    on.set(false);
                }
            }
            }
        }
    });

    let _rev = *cache_rev.read();
    {
        for p in [
            cur,
            cur + 1,
            cur + 2,
            cur + 3,
            cur + 4,
            cur.saturating_sub(1),
        ] {
            if p >= 1 && p <= total {
                cache.request(p);
            }
        }
    }

    let gap = 18.0f32;
    let mut ph = (wh - TOPBAR_H - 56.0).max(180.0) * zoom_v;
    let mut pw = ph * PAGE_RATIO;
    let max_total = (avail_w - 112.0).max(200.0);
    let limit = if pages.len() == 2 {
        (max_total - gap) / 2.0
    } else {
        max_total
    };
    if pw > limit {
        pw = limit.max(120.0);
        ph = pw / PAGE_RATIO;
    }

    let ready = cache.get(*page.read());
    if std::env::var_os("QURAN_TRACE").is_some() && ready.is_none() {
        eprintln!("[page {}] MISS — showing previous", *page.read());
    }
    let current_handle = ready.or_else(|| {
        if let Some((p, h)) = shown.borrow().as_ref() {
            let _ = p;
            Some(h.clone())
        } else {
            None
        }
    });
    if let Some(h) = cache.get(*page.read()) {
        *shown.borrow_mut() = Some((*page.read(), h));
    }

    let cur_surah = data
        .as_ref()
        .and_then(|d| d.surahs.first())
        .map(|s| s.id)
        .unwrap_or(1);
    let surah_title = surahs
        .iter()
        .find(|s| s.id == cur_surah)
        .map(|s| s.name_ru.clone())
        .unwrap_or_default();

    let mut root = rect()
        .width(Size::fill())
        .height(Size::fill())
        .background(if dark() {
            Fill::LinearGradient(Box::new(
                LinearGradient::new()
                    .angle(90.0)
                    .stop(((0x1B, 0x1D, 0x20), 0.0))
                    .stop(((0x0D, 0x0E, 0x0F), 0.55))
                    .stop(((0x08, 0x09, 0x0A), 1.0)),
            ))
        } else {
            Fill::Color(p.bg.into())
        })
        .on_sized({
            let mut win = win;
            move |e: Event<SizedEventData>| {
                // inner_sizes — это «желаемый» размер содержимого, а не окно;
                // реальный размер элемента лежит в area.
                let (w, h) = (e.area.size.width, e.area.size.height);
                if std::env::var_os("QURAN_TRACE").is_some() {
                    eprintln!("[sized] area {w} x {h}");
                }
                let (ow, oh) = *win.peek();
                if (w - ow).abs() > 0.5 || (h - oh).abs() > 0.5 {
                    win.set((w, h));
                }
            }
        })
        .on_global_pointer_move({
            let mut pu = pager_until;
            let mut on = pager_on;
            move |_e: Event<PointerEventData>| {
                if Instant::now() > *pu.peek() - Duration::from_millis(1500) {
                    pu.set(Instant::now() + Duration::from_secs(2));
                    if !*on.peek() {
                        on.set(true);
                    }
                }
            }
        })
        .on_global_key_down({
            let db = Rc::clone(&db);
            let win = win;
            let mut page = page;
            let mut selected = selected;
            let mut drawer = drawer;
            let mut palette = palette;
            let mut settings = settings;
            let mut query = query;
            let mut filter = filter;
            let mut pal_idx = pal_idx;
            let mut zoom = zoom;
            move |e: Event<KeyboardEventData>| {
                let ctrl = e.modifiers.contains(Modifiers::CONTROL);
                let code = e.code;
                // горячие клавиши по физической клавише: работают и в русской раскладке
                if ctrl {
                    match code {
                        Code::KeyK => {
                            palette.toggle();
                            query.set(String::new());
                            pal_idx.set(0);
                            return;
                        }
                        Code::Backslash | Code::KeyB => {
                            drawer.toggle();
                            selected.set(None);
                            return;
                        }
                        Code::Comma => {
                            settings.toggle();
                            return;
                        }
                        Code::Equal | Code::NumpadAdd => {
                            let z = (*zoom.peek() + 0.1).min(2.5);
                            zoom.set(z);
                            return;
                        }
                        Code::Minus | Code::NumpadSubtract => {
                            let z = (*zoom.peek() - 0.1).max(0.6);
                            zoom.set(z);
                            return;
                        }
                        Code::Digit0 | Code::Numpad0 => {
                            zoom.set(1.0);
                            return;
                        }
                        _ => {}
                    }
                }
                if matches!(e.key, Key::Named(NamedKey::Escape)) {
                    palette.set(false);
                    settings.set(false);
                    drawer.set(false);
                    selected.set(None);
                    return;
                }
                if *palette.peek() {
                    match &e.key {
                        Key::Named(NamedKey::ArrowDown) => {
                            let n = *pal_idx.peek() + 1;
                            let len = db.search(&query.peek(), 6).map(|h| h.len()).unwrap_or(0);
                            if len > 0 {
                                pal_idx.set(n.min(len - 1));
                            }
                            return;
                        }
                        Key::Named(NamedKey::ArrowUp) => {
                            let n = pal_idx.peek().saturating_sub(1);
                            pal_idx.set(n);
                            return;
                        }
                        Key::Named(NamedKey::Enter) => {
                            let hits = db.search(&query.peek(), 6).unwrap_or_default();
                            if let Some(h) = hits.get(*pal_idx.peek()) {
                                page.set(h.page);
                                selected.set(Some((h.surah, h.ayah)));
                                palette.set(false);
                            }
                            return;
                        }
                        _ => {}
                    }
                }
                if *palette.peek() || *drawer.peek() {
                    let target = if *palette.peek() {
                        &mut query
                    } else {
                        &mut filter
                    };
                    if *palette.peek() {
                        pal_idx.set(0);
                    }
                    match &e.key {
                        Key::Character(c) => {
                            let mut s = target.read().clone();
                            s.push_str(c);
                            target.set(s);
                        }
                        Key::Named(NamedKey::Backspace) => {
                            let mut s = target.read().clone();
                            s.pop();
                            target.set(s);
                        }
                        _ => {}
                    }
                    return;
                }
                if ctrl {
                    return;
                }
                match &e.key {
                    // арабский читается справа налево: дальше — стрелка ВЛЕВО
                    Key::Named(NamedKey::ArrowLeft) => {
                        let step = page_step(&win);
                        let n = (*page.peek() + step).min(total);
                        page.set(n);
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        let step = page_step(&win);
                        let n = (*page.peek()).saturating_sub(step).max(1);
                        page.set(n);
                    }
                    // вверх/вниз — ходим по аятам страницы
                    Key::Named(NamedKey::ArrowDown) | Key::Named(NamedKey::ArrowUp) => {
                        let down = matches!(e.key, Key::Named(NamedKey::ArrowDown));
                        let cur = *page.peek();
                        let list: Vec<(u8, u16)> = db
                            .page(cur)
                            .ok()
                            .flatten()
                            .map(|d| {
                                let mut v: Vec<(u8, u16)> =
                                    d.segments.iter().map(|s| (s.surah, s.ayah)).collect();
                                v.sort();
                                v.dedup();
                                v
                            })
                            .unwrap_or_default();
                        if list.is_empty() {
                            return;
                        }
                        let idx = selected.peek().and_then(|k| list.iter().position(|x| *x == k));
                        let next = match (down, idx) {
                            (true, Some(i)) => (i + 1).min(list.len() - 1),
                            (true, None) => 0,
                            (false, Some(i)) => i.saturating_sub(1),
                            (false, None) => 0,
                        };
                        selected.set(Some(list[next]));
                        drawer.set(false);
                    }
                    _ => {}
                }
            }
        })

        .child(top_bar(
            &surah_title,
            *page.read(),
            ww,
            p,
            hv,
            drawer,
            selected,
        ))
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .height(Size::px(wh - TOPBAR_H))
                .overflow(Overflow::Clip)
                .child(
                    rect()
                        .width(Size::fill())
                        .height(Size::fill())
                        .horizontal()
                        .main_align(Alignment::Center)
                        .cross_align(Alignment::Center)
                        .spacing(gap)
                        .children(display.iter().enumerate().map(|(di, pg)| {
                            let is_first = di == 0;
                            let is_last = di == display.len() - 1;
                            let page_data = db.page(*pg).ok().flatten();
                            let handle = cache.get(*pg).or_else(|| {
                                if *pg == cur {
                                    current_handle.clone()
                                } else {
                                    None
                                }
                            });
                            let picture = {
                                let mut c = pic_cache.borrow_mut();
                                let hit = c.get(pg).filter(|(w0, h0, _)| {
                                    (*w0 - pw).abs() < 0.5 && (*h0 - ph).abs() < 0.5
                                });
                                match hit {
                                    Some((_, _, el)) => el.clone(),
                                    None => {
                                        let el = match handle {
                                            Some(img) => image(img)
                                                .aspect_ratio(AspectRatio::None)
                                                .image_cover(ImageCover::Fill)
                                                .sampling_mode(SamplingMode::Mitchell)
                                                .width(Size::px(pw))
                                                .height(Size::px(ph))
                                                .into_element(),
                                            None => rect()
                                                .width(Size::px(pw))
                                                .height(Size::px(ph))
                                                .background((241, 235, 218))
                                                .into_element(),
                                        };
                                        c.insert(*pg, (pw, ph, el.clone()));
                                        el
                                    }
                                }
                            };
                            let key = (
                                *pg,
                                sel,
                                hover(),
                                pw.to_bits(),
                                ph.to_bits(),
                            );
                            let mut cc = card_cache.borrow_mut();
                            match cc.get(pg) {
                                Some((k, el)) if *k == key => el.clone(),
                                _ => {
                                    let el = page_card(
                                        page_data.as_ref(),
                                        pw,
                                        ph,
                                        sel,
                                        hover(),
                                        p,
                                        Rc::clone(&db),
                                        page,
                                        selected,
                                        hover,
                                        drawer,
                                        is_first || display.len() == 1,
                                        is_last || display.len() == 1,
                                        picture,
                                    );
                                    if cc.len() > 4 {
                                        cc.clear();
                                    }
                                    cc.insert(*pg, (key, el.clone()));
                                    el
                                }
                            }
                        })),
                ),
        )
        .child(progress(*page.read(), total, ww, p))
        .maybe_child(pager_on().then(|| pager(*page.read(), total, ww, wh, p, page)))
        .maybe_child(toast_on().then(|| toast(&toast_text.read().clone(), ww, wh, p)));

    if let Some(a) = ayah.as_ref() {
        let mut selected_close = selected;
        let card_w = (ww * 0.52).clamp(560.0, 760.0);
        let card_h = (wh * 0.66).clamp(360.0, wh - 160.0);
        root = root.child(
            rect()
                .position(Position::new_absolute().top(0.0).left(0.0))
                .width(Size::px(ww))
                .height(Size::px(wh))
                .background(p.scrim)
                .layer(Layer::Overlay)
                .on_pointer_down(move |_| selected_close.set(None))
                .child(
                    rect()
                        .position(Position::new_absolute().top((wh - card_h) / 2.0).left((ww - card_w) / 2.0))
                        .width(Size::px(card_w))
                        .height(Size::px(card_h))
                        .child(panel(
                            a,
                            &surah_title,
                            p,
                            selected,
                            panel_v,
                            hv,
                            bookmarks,
                            toast_text,
                            toast_on,
                            toast_until,
                        )),
                ),
        );
    }

    if drawer() {
        root = root.child(DrawerProps {
            surahs: Shared(Rc::clone(&surahs)),
            divisions: Shared(Rc::clone(&divisions)),
            db: Shared(Rc::clone(&db)),
            bookmarks,
            page,
            selected,
            drawer,
            dark,
            hv,
            wh: wh.to_bits(),
        });
    }
    if palette() {
        root = root.child(palette_view(
            query, &db, p, page, selected, palette, &surahs, pal_idx, ww, wh, modal_v, hv,
        ));
    }

    root
}

// ---------------------------------------------------------------- page

fn page_step(win: &State<(f32, f32)>) -> u16 {
    if win.peek().0 >= 1400.0 {
        2
    } else {
        1
    }
}

#[allow(clippy::too_many_arguments)]
fn page_card(
    data: Option<&PageData>,
    w: f32,
    h: f32,
    sel: Option<(u8, u16)>,
    hov: Option<(u8, u16)>,
    p: Pal,
    db: Rc<Db>,
    mut page: State<u16>,
    mut selected: State<Option<(u8, u16)>>,
    mut hover: State<Option<(u8, u16)>>,
    mut drawer: State<bool>,
    fade_left: bool,
    fade_right: bool,
    picture: Element,
) -> Element {
    let Some(data) = data else {
        return rect().into_element();
    };

    let segs = data.segments.clone();
    let segs2 = data.segments.clone();
    let segs3 = data.segments.clone();
    let segs4 = data.segments.clone();

    let hover_fill = (p.acc.0, p.acc.1, p.acc.2, 34);
    let hover_ring = (p.acc.0, p.acc.1, p.acc.2, 120);
    let select_fill = p.acc_a;

    let overlay = rect()
        .width(Size::px(w))
        .height(Size::px(h))
        .position(Position::new_absolute().top(0.0).left(0.0))
        .layer(Layer::Relative(2))
        .background(RenderCallback::new(move |ctx| {
            let RenderTarget::Background { canvas, .. } = &mut ctx.target else {
                return;
            };
            if let Some(key) = sel {
                draw_ayah(canvas, &segs, key, select_fill, None, w, h);
            }
            if let Some(key) = hov {
                if Some(key) != sel {
                    draw_ayah(canvas, &segs2, key, hover_fill, Some(hover_ring), w, h);
                }
            }
        }))
        .on_pointer_move(move |e: Event<PointerEventData>| {
            let loc = e.element_location();
            let key = hit(&segs3, loc.x / w as f64, loc.y / h as f64);
            if *hover.peek() != key {
                hover.set(key);
            }
        })
        .on_pointer_leave(move |_| hover.set(None))
        .on_pointer_down(move |e: Event<PointerEventData>| {
            if !e.is_primary() {
                return;
            }
            let loc = e.element_location();
            let Some((s, a)) = hit(&segs4, loc.x / w as f64, loc.y / h as f64) else {
                selected.set(None);
                drawer.set(false);
                return;
            };
            if let Ok(Some(pg)) = db.page_of_ayah(s, a) {
                if pg != *page.peek() {
                    page.set(pg);
                }
            }
            if *selected.peek() == Some((s, a)) {
                selected.set(None);
            } else {
                selected.set(Some((s, a)));
            }
            hover.set(Some((s, a)));
            drawer.set(false);
        });

    // тёмная тема: тёплое свечение вокруг страницы, чтобы она не «висела» на чёрном
    let shadow = if p.bg == Pal::DARK.bg {
        (0.0, 0.0, 150.0, 26.0, (241, 235, 218, 34))
    } else {
        (0.0, 12.0, 44.0, 0.0, p.sh)
    };

    let lum = (p.bg.0 as u32 * 30 + p.bg.1 as u32 * 59 + p.bg.2 as u32 * 11) / 100;
    let dark_theme = lum < 128;
    let halo_w = (w * 0.075).clamp(24.0, 40.0);
    let halo = if dark_theme {
        rect()
            .position(Position::new_absolute().top(0.0).left(0.0))
            .layer(Layer::Relative(-1))
            .width(Size::px(w))
            .height(Size::px(h))
            .background((250, 249, 246, 255))
            .shadow((0.0, 0.0, halo_w * 2.0, 0.0, (250, 249, 246, 120)))
            .into_element()
    } else {
        rect()
            .position(Position::new_absolute().top(0.0).left(0.0))
            .layer(Layer::Relative(-1))
            .width(Size::px(w))
            .height(Size::px(h))
            .background((0, 0, 0, 0))
            .into_element()
    };

    rect()
        .width(Size::px(w))
        .height(Size::px(h))
        .corner_radius(2.0)
        .shadow(shadow)
        .child(halo)
        .child(picture)
        .child(overlay)

        .into_element()
}

fn hit(segs: &[Segment], x: f64, y: f64) -> Option<(u8, u16)> {
    segs.iter()
        .find(|s| x >= s.x0 && x <= s.x1 && y >= s.y0 && y <= s.y1)
        .map(|s| (s.surah, s.ayah))
}

fn draw_ayah(
    canvas: &sk::Canvas,
    segs: &[Segment],
    key: (u8, u16),
    fill: (u8, u8, u8, u8),
    ring: Option<(u8, u8, u8, u8)>,
    w: f32,
    h: f32,
) {
    let mut top = f64::INFINITY;
    let mut bottom = f64::NEG_INFINITY;
    for s in segs.iter().filter(|s| (s.surah, s.ayah) == key) {
        top = top.min(s.y0);
        bottom = bottom.max(s.y1);
    }
    if !top.is_finite() {
        return;
    }

    let mut paint = sk::Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(sk::Color::from_argb(fill.3, fill.0, fill.1, fill.2));

    let r = 5.0f32;
    for s in segs.iter().filter(|s| (s.surah, s.ayah) == key) {
        let first = (s.y0 - top).abs() < 0.001;
        let last = (s.y1 - bottom).abs() < 0.001;
        let rect = sk::Rect::new(
            s.x0 as f32 * w,
            s.y0 as f32 * h,
            s.x1 as f32 * w,
            s.y1 as f32 * h,
        );
        let radii = if first && last {
            [r, r, r, r]
        } else if first {
            [r, r, 0.0, 0.0]
        } else if last {
            [0.0, 0.0, r, r]
        } else {
            [0.0, 0.0, 0.0, 0.0]
        };
        let rr = sk::RRect::new_rect_xy(rect, radii[0], radii[0]);
        canvas.draw_rrect(rr, &paint);

        if let Some(ring) = ring {
            let mut sp = sk::Paint::default();
            sp.set_anti_alias(true);
            sp.set_style(sk::PaintStyle::Stroke);
            sp.set_stroke_width(1.0);
            sp.set_color(sk::Color::from_argb(ring.3, ring.0, ring.1, ring.2));
            canvas.draw_rrect(rr, &sp);
        }
    }
}

// ---------------------------------------------------------------- chrome

fn top_bar(
    surah: &str,
    page: u16,
    w: f32,
    p: Pal,
    hv: Hv,
    mut drawer: State<bool>,
    mut selected: State<Option<(u8, u16)>>,
) -> Element {
    rect()
        .width(Size::px(w))
        .height(Size::px(TOPBAR_H))
        .horizontal()
        .main_align(Alignment::SpaceBetween)
        .cross_align(Alignment::Center)
        .padding(Gaps::new(0.0, 14.0, 0.0, 12.0))
        .background(p.bg)
        .border(Border::new().fill(p.bd).width(BorderWidth {
            top: 0.0,
            right: 0.0,
            bottom: 1.0,
            left: 0.0,
        }))
        .child(
            rect()
                .horizontal()
                .cross_align(Alignment::Center)
                .spacing(6.0)
                .child(icon_button("list", p, 17.0, hv, 70, move |_| {
                    drawer.toggle();
                    selected.set(None);
                }))
                .child(
                    rect()
                        .horizontal()
                        .cross_align(Alignment::Center)
                        .child(
                            label()
                                .font_family(UI_MID)
                                .font_size(13.0)
                                .color(p.tx)
                                .text(surah.to_string()),
                        )
                        .child(
                            label()
                                .font_family(UI)
                                .font_size(13.0)
                                .color(p.mu2)
                                .text(format!("  ·  стр. {page}")),
                        ),
                ),
        )
        .into_element()
}

fn progress(page: u16, total: u16, w: f32, p: Pal) -> Element {
    let frac = page as f32 / total.max(1) as f32;
    rect()
        .position(Position::new_absolute().bottom(0.0).left(0.0))
        .width(Size::px(w))
        .height(Size::px(2.0))
        .child(
            rect()
                .width(Size::px(w * frac))
                .height(Size::px(2.0))
                .background((p.acc.0, p.acc.1, p.acc.2, 120)),
        )
        .into_element()
}

fn pager(page: u16, total: u16, w: f32, h: f32, p: Pal, mut state: State<u16>) -> Element {
    let pw = 132.0;
    rect()
        .position(Position::new_absolute().top(h - 46.0).left((w - pw) / 2.0))
        .width(Size::px(pw))
        .height(Size::px(30.0))
        .horizontal()
        .main_align(Alignment::Center)
        .cross_align(Alignment::Center)
        .spacing(2.0)
        .corner_radius(8.0)
        .background((p.surf.0, p.surf.1, p.surf.2, 240))
        .border(Border::new().fill(p.bd).width(1.0))
        .shadow((0.0, 6.0, 18.0, 0.0, p.sh))
        .layer(Layer::Overlay)
        .child(
            rect()
                .width(Size::px(26.0))
                .height(Size::px(26.0))
                .center()
                .corner_radius(5.0)
                .cursor(CursorIcon::Pointer)
                .on_pointer_down(move |_| {
                    let v = (*state.peek() + 1).min(total);
                    state.set(v);
                })
                .child(icon("chevron-left", 12.0, 1.4, p.mu)),
        )
        .child(
            label()
                .font_family(UI_MID)
                .font_size(11.5)
                .color(p.tx)
                .text(format!("{page} / {total}")),
        )
        .child(
            rect()
                .width(Size::px(26.0))
                .height(Size::px(26.0))
                .center()
                .corner_radius(5.0)
                .cursor(CursorIcon::Pointer)
                .on_pointer_down(move |_| {
                    let v = (*state.peek()).saturating_sub(1).max(1);
                    state.set(v);
                })
                .child(icon("chevron-right", 12.0, 1.4, p.mu)),
        )
        .into_element()
}

fn toast(text: &str, w: f32, h: f32, p: Pal) -> Element {
    let tw = (text.chars().count() as f32 * 7.2 + 36.0).clamp(140.0, 420.0);
    rect()
        .position(Position::new_absolute().top(h - 92.0).left((w - tw) / 2.0))
        .width(Size::px(tw))
        .height(Size::px(32.0))
        .center()
        .corner_radius(8.0)
        .background((p.surf2.0, p.surf2.1, p.surf2.2, 246))
        .border(Border::new().fill(p.bd).width(1.0))
        .shadow((0.0, 8.0, 24.0, 0.0, (0, 0, 0, 120)))
        .layer(Layer::Overlay)
        .child(
            label()
                .font_family(UI_MID)
                .font_size(12.0)
                .color(p.tx)
                .text(text.to_string()),
        )
        .into_element()
}

// ---------------------------------------------------------------- panel

fn panel(
    a: &AyahData,
    surah: &str,
    p: Pal,
    mut selected: State<Option<(u8, u16)>>,
    opacity: f32,
    hv: Hv,
    mut bookmarks: State<Vec<(u8, u16)>>,
    mut toast_text: State<String>,
    mut toast_on: State<bool>,
    mut toast_until: State<Instant>,
) -> Element {
    let marked = bookmarks.read().contains(&(a.surah, a.ayah));
    let key = (a.surah, a.ayah);
    // порядок: арабский → смысловой перевод → тафсир → откуда это
    let mut text_for_copy = format!("{}\n\n{}", a.text, a.translation);
    if let Some(t) = a.tafsir.as_ref() {
        text_for_copy.push_str(&format!("\n\n{t}"));
    }
    text_for_copy.push_str(&format!(
        "\n\n— сура «{}», аят {}:{}",
        surah, a.surah, a.ayah
    ));
    let mut notify = move |msg: &str| {
        toast_text.set(msg.to_string());
        toast_until.set(Instant::now() + Duration::from_millis(1600));
        toast_on.set(true);
    };

    let block = |t: String, size: f32, lh: f32, c: C| -> Element {
        label()
            .font_family(UI)
            .font_size(size)
            .line_height(lh)
            .color(c)
            .width(Size::fill())
            .text(t)
            .into_element()
    };

    let body = rect()
        .width(Size::fill())
        .padding(Gaps::new(20.0, 26.0, 30.0, 26.0))
        .spacing(18.0)
        .child(
            label()
                .font_family(AR)
                .font_size(31.0)
                .line_height(1.9)
                .text_align(TextAlign::Right)
                .color(p.tx)
                .width(Size::fill())
                .text(a.text.clone()),
        )
        .child(rule(p))
        .child(caption("Смысловой перевод", p))
        .child(block(a.translation.clone(), 17.0, 1.62, p.tx))
        .maybe_child(a.tafsir.as_ref().map(|t| {
            rect()
                .spacing(14.0)
                .child(rule(p))
                .child(caption("Тафсир · Ас-Саади", p))
                .child(block(t.clone(), 15.5, 1.68, p.mu))
        }))
        .into_element();

    rect()
        .width(Size::fill())
        .height(Size::fill())
        .opacity(opacity)
        .corner_radius(14.0)
        .background(p.surf)
        .border(Border::new().fill(p.bd2).width(1.0))
        .shadow((0.0, 26.0, 80.0, 0.0, (0, 0, 0, 170)))
        .on_pointer_down(|e: Event<PointerEventData>| e.stop_propagation())
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(60.0))
                .horizontal()
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .padding(Gaps::new(0.0, 12.0, 0.0, 22.0))
                .child(
                    rect()
                        .spacing(4.0)
                        .child(
                            label()
                                .font_family(UI_SEMI)
                                .font_size(14.5)
                                .color(p.tx)
                                .text(format!("Аят {}:{}", a.surah, a.ayah)),
                        )
                        .child(
                            label()
                                .font_family(UI)
                                .font_size(11.5)
                                .color(p.mu2)
                                .text(format!("{surah} · стр. {}", a.page)),
                        ),
                )
                .child(
                    rect()
                        .horizontal()
                        .cross_align(Alignment::Center)
                        .spacing(2.0)
                        .child(icon_button_tint("bookmark", p, 17.0, hv, 6, marked, move |_| {
                            let mut list = bookmarks.read().clone();
                            if list.contains(&key) {
                                list.retain(|k| *k != key);
                            } else {
                                list.push(key);
                            }
                            let now_marked = list.contains(&key);
                            bookmarks.set(list);
                            notify(if now_marked {
                                "Добавлено в закладки"
                            } else {
                                "Убрано из закладок"
                            });
                        }))
                        .child(icon_button("copy", p, 16.0, hv, 7, move |_| {
                            let _ = freya_clipboard::prelude::Clipboard::set(text_for_copy.clone());
                            notify("Аят скопирован");
                        }))
                        .child(icon_button("close", p, 16.0, hv, 3, move |_| selected.set(None))),
                ),
        )
        .child(rule(p))
        .child(
            ScrollView::new()
                .show_scrollbar(false)
                .width(Size::fill())
                .height(Size::fill())
                .child(body),
        )
        .into_element()
}

// ---------------------------------------------------------------- drawer

#[derive(Clone)]
struct Shared<T>(Rc<T>);
impl<T> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(PartialEq)]
struct DrawerProps {
    surahs: Shared<Vec<Surah>>,
    divisions: Shared<Divisions>,
    db: Shared<Db>,
    bookmarks: State<Vec<(u8, u16)>>,
    page: State<u16>,
    selected: State<Option<(u8, u16)>>,
    drawer: State<bool>,
    dark: State<bool>,
    hv: Hv,
    wh: u32,
}

impl Component for DrawerProps {
    fn render(&self) -> impl IntoElement {
        let tab = use_state(|| Tab::Surahs);
        let filter = use_state(String::new);
        drawer_view(
            &self.surahs.0,
            &self.divisions.0,
            &self.bookmarks.read().clone(),
            &self.db.0,
            tab,
            filter,
            self.page,
            self.selected,
            self.drawer,
            self.dark,
            self.hv,
            f32::from_bits(self.wh),
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Surahs,
    Juz,
    Hizb,
    Marks,
}

#[derive(Clone)]
struct Row {
    mark: bool,
    active: bool,
    num: u16,
    title: String,
    sub: String,
    page: u16,
    surah: Option<u8>,
    sub_ayah: u16,
}

#[allow(clippy::too_many_arguments, unused_mut)]
fn drawer_view(
    surahs: &[Surah],
    divisions: &Divisions,
    marks: &[(u8, u16)],
    db: &Db,
    tab: State<Tab>,
    filter: State<String>,
    page: State<u16>,
    selected: State<Option<(u8, u16)>>,
    drawer: State<bool>,
    dark: State<bool>,
    hv: Hv,
    wh: f32,
) -> Element {
    let p = system_palette().unwrap_or(if *dark.peek() { Pal::DARK } else { Pal::LIGHT });
    let q = filter.read().to_lowercase();
    let cur_page = *page.peek();
    let rows: Vec<Row> = match *tab.peek() {
        Tab::Surahs => surahs
            .iter()
            .filter(|s| {
                q.is_empty()
                    || s.name_ru.to_lowercase().contains(&q)
                    || s.name_en.to_lowercase().contains(&q)
                    || s.id.to_string() == q
            })
            .map(|s| Row {
                mark: false,
                active: cur_page >= s.page_start && cur_page <= s.page_end,
                num: s.id as u16,
                title: s.name_ru.clone(),
                sub: s.meaning_ru.clone(),
                page: s.page_start,
                surah: Some(s.id),
                sub_ayah: 1,
            })
            .collect(),
        Tab::Juz => divisions
            .juz
            .iter()
            .map(|d| div_row(d, "Джуз", cur_page))
            .collect(),
        Tab::Hizb => divisions
            .hizb
            .iter()
            .map(|d| div_row(d, "Хизб", cur_page))
            .collect(),
        Tab::Marks => marks
            .iter()
            .enumerate()
            .map(|(i, (s, a))| Row {
                mark: true,
                active: false,
                num: (i + 1) as u16,
                title: format!(
                    "{} · {}:{}",
                    surahs
                        .iter()
                        .find(|x| x.id == *s)
                        .map(|x| x.name_ru.clone())
                        .unwrap_or_default(),
                    s,
                    a
                ),
                sub: String::new(),
                page: db.page_of_ayah(*s, *a).ok().flatten().unwrap_or(1),
                surah: Some(*s),
                sub_ayah: *a,
            })
            .collect(),
    };

    // список не переставляем: просто прокручиваем к текущей суре
    let active_idx = rows.iter().position(|r| r.active).unwrap_or(0);
    // виртуализованный список: строятся только видимые строки
    let controller = use_scroll_controller(ScrollConfig::default);
    {
        let mut c = controller;
        let offset = (active_idx as f32 * 48.0) as i32;
        let did = use_hook(|| std::cell::Cell::new(false));
        use_side_effect(move || {
            if !did.get() {
                did.set(true);
                c.scroll_to_y(offset);
            }
        });
    }
    let rows_rc = std::rc::Rc::new(rows);
    let rows_v = std::rc::Rc::clone(&rows_rc);
    let list = VirtualScrollView::new_controlled(move |item, _| {
        let r = rows_v[item.index].clone();
        let rid = 100 + r.num as u64;
        let active = r.active;
        let mut page = page;
        let mut selected = selected;
        let mut drawer = drawer;
        drawer_row(r, p, active, hv, rid, move |row: Row| {
            page.set(row.page);
            if row.mark {
                // избранное: открыть и страницу, и модалку аята
                if let Some(s) = row.surah {
                    selected.set(Some((s, row.sub_ayah)));
                }
            } else {
                selected.set(None);
            }
            drawer.set(false);
        })
    }, controller)
    .length(rows_rc.len())
    .item_size(48.0);

    let mut drawer_state = drawer;
    let mut dark_state = dark;

    rect()
        .position(Position::new_absolute().top(TOPBAR_H).left(0.0))
        .width(Size::px(DRAWER_W))
        .height(Size::px(wh - TOPBAR_H))
        .background(p.surf)
        .border(Border::new().fill(p.bd).width(BorderWidth {
            top: 0.0,
            right: 1.0,
            bottom: 0.0,
            left: 0.0,
        }))
        .shadow((14.0, 0.0, 44.0, 0.0, p.sh))
        .layer(Layer::Overlay)
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(60.0))
                .horizontal()
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .padding(Gaps::new(0.0, 12.0, 0.0, 22.0))
                .child(
                    label()
                        .font_family(UI_SEMI)
                        .font_size(15.0)
                        .color(p.tx)
                        .text("Коран"),
                )
                .child(icon_button("close", p, 16.0, hv, 4, move |_| drawer_state.set(false))),
        )
        .child(
            rect()
                .padding(Gaps::new(0.0, 18.0, 14.0, 18.0))
                .child(
                    rect()
                        .horizontal()
                        .height(Size::px(30.0))
                        .padding(Gaps::new(3.0, 3.0, 3.0, 3.0))
                        .spacing(2.0)
                        .corner_radius(7.0)
                        .background(p.bg)
                        .border(Border::new().fill(p.bd).width(1.0))
                        .child(seg("Суры", Tab::Surahs, tab, p, hv))
                        .child(seg("Джузы", Tab::Juz, tab, p, hv))
                        .child(seg("Хизбы", Tab::Hizb, tab, p, hv))
                        .child(seg("Избранное", Tab::Marks, tab, p, hv)),
                ),
        )
        .child(
            rect()
                .padding(Gaps::new(0.0, 18.0, 12.0, 18.0))
                .child(search_box(filter, "Поиск суры", p)),
        )
        .child(
            rect()
                .padding(Gaps::new(0.0, 10.0, 12.0, 10.0))
                .child(
                    list.width(Size::fill())
                        .height(Size::px((wh - TOPBAR_H - 214.0).max(120.0))),
                ),
        )
        .child(rule(p))
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(52.0))
                .horizontal()
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .padding(Gaps::new(0.0, 16.0, 0.0, 16.0))
                .child(
                    label()
                        .font_family(UI)
                        .font_size(12.0)
                        .color(p.mu2)
                        .text(if *dark_state.peek() { "Тёмная тема" } else { "Светлая тема" }),
                )
                .child(
                    rect()
                        .horizontal()
                        .cross_align(Alignment::Center)
                        .spacing(2.0)
                        .child(icon_button(
                            if *dark_state.peek() { "moon" } else { "sun" },
                            p,
                            17.0,
                            hv,
                            1,
                            move |_| dark_state.toggle(),
                        ))
,
                ),
        )
        .into_element()
}

fn div_row(d: &Division, kind: &str, cur_page: u16) -> Row {
    Row {
        mark: false,
        active: d.page == cur_page,
        num: d.number,
        title: format!("{kind} {}", d.number),
        sub: format!("{}:{}", d.surah, d.ayah),
        page: d.page,
        surah: None,
        sub_ayah: 0,
    }
}

fn drawer_row<T>(r: Row, p: Pal, active: bool, hv: Hv, id: u64, mut on: T) -> Element
where
    T: FnMut(Row) + 'static,
{
    let r2 = Row {
        mark: r.mark,
        active: r.active,
        num: r.num,
        title: r.title.clone(),
        sub: r.sub.clone(),
        page: r.page,
        surah: r.surah,
        sub_ayah: r.sub_ayah,
    };
    rect()
        .width(Size::fill())
        .height(Size::px(46.0))
        .horizontal()
        .cross_align(Alignment::Center)
        .spacing(12.0)
        .padding(Gaps::new(0.0, 26.0, 0.0, 10.0))
        .corner_radius(7.0)
        .background(if active { p.hov } else { hv.bg(id, p) })
        .cursor(CursorIcon::Pointer)
        .on_pointer_enter(hv.enter(id))
        .on_pointer_leave(hv.leave(id))
        .on_pointer_down(move |_| on(r2.clone()))
        .child(
            rect()
                .width(Size::px(28.0))
                .height(Size::px(22.0))
                .center()
                .corner_radius(5.0)
                .background(p.surf2)
                .child(
                    label()
                        .font_family(UI_MID)
                        .font_size(10.5)
                        .color(p.mu2)
                        .text(r.num.to_string()),
                ),
        )
        .child(
            rect()
                .width(Size::px(290.0))
                .spacing(1.0)
                .child(
                    label()
                        .font_family(UI_MID)
                        .font_size(13.0)
                        .color(if active { p.acc } else { p.tx })
                        .text(r.title),
                )
                .child(
                    label()
                        .font_family(UI)
                        .font_size(11.0)
                        .color(p.mu2)
                        .text(r.sub),
                ),
        )
        .child(
            label()
                .font_family(UI)
                .font_size(11.0)
                .text_align(TextAlign::Right)
                .width(Size::px(34.0))
                .margin(Gaps::new(0.0, 18.0, 0.0, 0.0))
                .color(p.mu2)
                .text(r.page.to_string()),
        )
        .into_element()
}

fn seg(label_text: &'static str, which: Tab, tab: State<Tab>, p: Pal, hv: Hv) -> Element {
    let active = *tab.read() == which;
    let mut tab = tab;
    let id = 200 + which as u64;
    rect()
        .height(Size::fill())
        .padding(Gaps::new(0.0, 10.0, 0.0, 10.0))
        .center()
        .corner_radius(5.0)
        .background(if active {
            (p.surf2.0, p.surf2.1, p.surf2.2, 255)
        } else if hv.on(id) {
            p.hov
        } else {
            (p.surf.0, p.surf.1, p.surf.2, 0)
        })
        .cursor(CursorIcon::Pointer)
        .on_pointer_enter(hv.enter(id))
        .on_pointer_leave(hv.leave(id))
        .on_pointer_down(move |_| tab.set(which))
        .child(
            label()
                .font_family(if active { UI_MID } else { UI })
                .font_size(12.0)
                .color(if active { p.tx } else { p.mu2 })
                .text(label_text),
        )
        .into_element()
}

fn search_box(value: State<String>, placeholder: &'static str, p: Pal) -> Element {
    let shown = value.read().clone();
    rect()
        .width(Size::fill())
        .height(Size::px(38.0))
        .horizontal()
        .cross_align(Alignment::Center)
        .spacing(9.0)
        .padding(Gaps::new(0.0, 12.0, 0.0, 12.0))
        .corner_radius(7.0)
        .background(p.bg)
        .border(Border::new().fill(p.bd).width(1.0))
        .child(icon("search", 14.0, 1.5, p.mu2))
        .child(
            label()
                .font_family(UI)
                .font_size(12.5)
                .color(if shown.is_empty() { p.mu2 } else { p.tx })
                .text(if shown.is_empty() {
                    placeholder.to_string()
                } else {
                    shown
                }),
        )
        .into_element()
}

// ---------------------------------------------------------------- palette

#[derive(Clone)]
enum PHit {
    Ayah { s: u8, a: u16, page: u16, text: String },
    Page { page: u16, label: String },
    Surah { id: u8, name: String, page: u16 },
}

impl PHit {
    fn tag(&self) -> &'static str {
        match self {
            PHit::Ayah { .. } => "АЯТ",
            PHit::Page { .. } => "СТР",
            PHit::Surah { .. } => "СУРА",
        }
    }
    fn title(&self) -> String {
        match self {
            PHit::Ayah { s, a, .. } => format!("{s}:{a}"),
            PHit::Page { page, .. } => format!("{page}"),
            PHit::Surah { id, .. } => format!("{id}"),
        }
    }
    fn body(&self) -> String {
        match self {
            PHit::Ayah { text, .. } => text.clone(),
            PHit::Page { label, .. } => label.clone(),
            PHit::Surah { name, .. } => name.clone(),
        }
    }
    fn page(&self) -> u16 {
        match self {
            PHit::Ayah { page, .. } | PHit::Page { page, .. } | PHit::Surah { page, .. } => *page,
        }
    }
    fn target(&self) -> Option<(u8, u16)> {
        match self {
            PHit::Ayah { s, a, .. } => Some((*s, *a)),
            _ => None,
        }
    }
}

fn palette_hits(db: &Db, surahs: &[Surah], q: &str) -> Vec<PHit> {
    let q = q.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some((l, r)) = q.split_once(':') {
        if let (Ok(s), Ok(a)) = (l.parse::<u8>(), r.parse::<u16>()) {
            if let Ok(Some(ayah)) = db.ayah(s, a) {
                out.push(PHit::Ayah {
                    s,
                    a,
                    page: ayah.page,
                    text: ayah.translation,
                });
                return out;
            }
        }
    }
    if let Ok(n) = q.parse::<u16>() {
        if n >= 1 && n <= db.total_pages {
            out.push(PHit::Page {
                page: n,
                label: format!("Страница {n} из {}", db.total_pages),
            });
        }
    }
    for s in surahs {
        if out.len() >= 3 {
            break;
        }
        let hit = s.name_ru.to_lowercase().contains(&q.to_lowercase())
            || s.name_en.to_lowercase().contains(&q.to_lowercase())
            || s.id.to_string() == q;
        if hit {
            out.push(PHit::Surah {
                id: s.id,
                name: format!("{} · {}", s.name_ru, s.meaning_ru),
                page: s.page_start,
            });
        }
    }
    if q.chars().count() >= 2 {
        for h in db.search(q, 6).unwrap_or_default() {
            out.push(PHit::Ayah {
                s: h.surah,
                a: h.ayah,
                page: h.page,
                text: h.snippet,
            });
        }
    }
    out
}

#[allow(unused_mut)]
fn palette_view(
    query: State<String>,
    db: &Db,
    p: Pal,
    mut page: State<u16>,
    mut selected: State<Option<(u8, u16)>>,
    mut palette: State<bool>,
    surahs: &[Surah],
    pal_idx: State<usize>,
    w: f32,
    h: f32,
    opacity: f32,
    hv: Hv,
) -> Element {
    let q = query.read().clone();
    let hits = palette_hits(db, surahs, &q);
    let card_w = 720.0f32;

    let rows_n = hits.len();
    let empty = hits.is_empty();

    let rows = rect()
        .width(Size::fill())
        .children(hits.into_iter().enumerate().map(|(i, hit)| {
            let selected_row = *pal_idx.peek() == i;
            let mut page = page;
            let mut selected = selected;
            let mut palette = palette;
            let rid = 9000 + i as u64;
            let text = hit.body();
            let tag = hit.tag();
            let title = hit.title();
            let goto_page = hit.page();
            let target = hit.target();
            rect()
                .width(Size::fill())
                .height(Size::px(52.0))
                .horizontal()
                .cross_align(Alignment::Center)
                .spacing(10.0)
                .padding(Gaps::new(0.0, 16.0, 0.0, 16.0))
                .corner_radius(6.0)
                .background(if selected_row {
                    (p.surf2.0, p.surf2.1, p.surf2.2, 255)
                } else {
                    hv.bg(rid, p)
                })
                .cursor(CursorIcon::Pointer)
                .on_pointer_enter(hv.enter(rid))
                .on_pointer_leave(hv.leave(rid))
                .on_pointer_down(move |_| {
                    page.set(goto_page);
                    selected.set(target);
                    palette.set(false);
                })
                .child(
                    rect()
                        .width(Size::px(46.0))
                        .height(Size::px(22.0))
                        .center()
                        .corner_radius(5.0)
                        .background(p.surf2)
                        .child(
                            label()
                                .font_family(UI_MID)
                                .font_size(9.5)
                                .letter_spacing(0.6)
                                .color(p.mu2)
                                .text(tag),
                        ),
                )
                .child(
                    label()
                        .font_family(UI_MID)
                        .font_size(12.0)
                        .color(p.tx)
                        .text(title),
                )
                .child(
                    label()
                        .font_family(UI)
                        .font_size(12.5)
                        .color(p.mu)
                        .max_lines(1)
                        .width(Size::px(520.0))
                        .text(text),
                )
                .into_element()
        }));

    let card = rect()
        .width(Size::px(card_w))
        .height(Size::px(if rows_n == 0 {
            132.0
        } else {
            (60.0 + rows_n as f32 * 52.0 + 44.0).min(h - 120.0)
        }))
        .corner_radius(12.0)
        .background(p.surf)
        .border(Border::new().fill(p.bd2).width(1.0))
        .shadow((0.0, 24.0, 70.0, 0.0, (0, 0, 0, 160)))
        .child(rect().padding(Gaps::new(6.0, 18.0, 8.0, 18.0)).child(search_box(
            query,
            "Поиск по Корану и переводу…",
            p,
        )))
        .child(rule(p))
        .maybe_child(empty.then(|| {
            rect()
                .padding(Gaps::new(14.0, 18.0, 16.0, 18.0))
                .child(
                    label()
                        .font_family(UI)
                        .font_size(12.0)
                        .color(p.mu2)
                        .text(if q.trim().is_empty() {
                            "Аят (2:255), страница (42), сура или текст перевода"
                        } else {
                            "Ничего не найдено"
                        }),
                )
                .into_element()
        }))
        .maybe_child((!empty).then(|| {
            rect()
                .padding(Gaps::new(8.0, 6.0, 8.0, 6.0))
                .child(rows)
                .into_element()
        }))
        .child(rule(p))
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(40.0))
                .horizontal()
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .padding(Gaps::new(0.0, 16.0, 0.0, 16.0))
                .child(
                    rect()
                        .horizontal()
                        .cross_align(Alignment::Center)
                        .spacing(6.0)
                        .child(kbd("↑↓", p))
                        .child(
                            label()
                                .font_family(UI)
                                .font_size(11.0)
                                .color(p.mu2)
                                .text("выбрать"),
                        ),
                )
                .child(
                    rect()
                        .horizontal()
                        .cross_align(Alignment::Center)
                        .spacing(6.0)
                        .child(kbd("esc", p))
                        .child(
                            label()
                                .font_family(UI)
                                .font_size(11.0)
                                .color(p.mu2)
                                .text("закрыть"),
                        ),
                )
                .into_element(),
        )
        .into_element();

    rect()
        .position(Position::new_absolute().top(0.0).left(0.0))
        .width(Size::px(w))
        .height(Size::px(h))
        .background(p.scrim)
        .opacity(opacity)
        .layer(Layer::Overlay)
        .child(
            rect()
                .position(Position::new_absolute().top(h * 0.16).left((w - card_w) / 2.0))
                .child(card),
        )
        .into_element()
}

fn kbd(text: &'static str, p: Pal) -> Element {
    rect()
        .padding(Gaps::new(2.0, 6.0, 2.0, 6.0))
        .corner_radius(4.0)
        .background(p.surf2)
        .border(Border::new().fill(p.bd).width(1.0))
        .child(
            label()
                .font_family(UI_MID)
                .font_size(10.0)
                .color(p.mu2)
                .text(text),
        )
        .into_element()
}

// ---------------------------------------------------------------- settings

fn settings_view(
    p: Pal,
    dark: State<bool>,
    mut settings: State<bool>,
    w: f32,
    h: f32,
    opacity: f32,
    hv: Hv,
) -> Element {
    let card_h = 58.0 + 1.0 + 24.0 + 58.0 + 10.0 + 14.0 + 34.0 * 3.0 + 24.0;
    let card = rect()
        .width(Size::px(470.0))
        .height(Size::px(card_h))
        .corner_radius(12.0)
        .background(p.surf)
        .border(Border::new().fill(p.bd2).width(1.0))
        .shadow((0.0, 24.0, 70.0, 0.0, (0, 0, 0, 160)))
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(58.0))
                .horizontal()
                .main_align(Alignment::SpaceBetween)
                .cross_align(Alignment::Center)
                .padding(Gaps::new(0.0, 14.0, 0.0, 24.0))
                .child(
                    label()
                        .font_family(UI_SEMI)
                        .font_size(15.0)
                        .color(p.tx)
                        .text("Вид"),
                )
                .child(icon_button("close", p, 16.0, hv, 5, move |_| settings.set(false))),
        )
        .child(rule(p))
        .child(
            rect()
                .padding(Gaps::new(8.0, 24.0, 20.0, 24.0))
                .spacing(2.0)
                .child(setting_row(
                    "Тема",
                    "Тёмная или светлая",
                    p,
                    rect()
                        .horizontal()
                        .height(Size::px(28.0))
                        .padding(Gaps::new(2.0, 2.0, 2.0, 2.0))
                        .spacing(2.0)
                        .corner_radius(7.0)
                        .background(p.bg)
                        .child(theme_seg("Тьма", true, dark, p, hv))
                        .child(theme_seg("Свет", false, dark, p, hv))
                        .into_element(),
                ))
                .child(rect().height(Size::px(10.0)).into_element())
                .child(caption("КЛАВИШИ", p))
                .child(key_row("Поиск по Корану", &["Ctrl", "K"], p, hv))
                .child(key_row("Список", &["Ctrl", "\\"], p, hv))
                .child(key_row("Аяты на странице", &["↑", "↓"], p, hv))
                .child(key_row("Страницы", &["←", "→"], p, hv)),
        )
        .into_element();

    rect()
        .position(Position::new_absolute().top(0.0).left(0.0))
        .width(Size::px(w))
        .height(Size::px(h))
        .background(p.scrim)
        .opacity(opacity)
        .layer(Layer::Overlay)
        .child(
            rect()
                .position(Position::new_absolute().top(h * 0.18).left((w - 470.0) / 2.0))
                .child(card),
        )
        .into_element()
}

fn setting_row(title: &'static str, sub: &'static str, p: Pal, right: Element) -> Element {
    rect()
        .width(Size::fill())
        .height(Size::px(58.0))
        .horizontal()
        .main_align(Alignment::SpaceBetween)
        .cross_align(Alignment::Center)
        .child(
            rect()
                .spacing(2.0)
                .child(
                    label()
                        .font_family(UI_MID)
                        .font_size(13.0)
                        .color(p.tx)
                        .text(title),
                )
                .child(
                    label()
                        .font_family(UI)
                        .font_size(11.0)
                        .color(p.mu2)
                        .text(sub),
                ),
        )
        .child(right)
        .into_element()
}

fn key_row(title: &'static str, keys: &[&'static str], p: Pal, hv: Hv) -> Element {
    let id = 400 + keys.len() as u64 + title.len() as u64;
    rect()
        .width(Size::fill())
        .height(Size::px(34.0))
        .horizontal()
        .main_align(Alignment::SpaceBetween)
        .cross_align(Alignment::Center)
        .padding(Gaps::new(0.0, 6.0, 0.0, 6.0))
        .corner_radius(6.0)
        .background(hv.bg(id, p))
        .on_pointer_enter(hv.enter(id))
        .on_pointer_leave(hv.leave(id))
        .child(
            label()
                .font_family(UI)
                .font_size(12.5)
                .color(p.mu)
                .text(title),
        )
        .child(
            rect()
                .horizontal()
                .cross_align(Alignment::Center)
                .spacing(4.0)
                .children(keys.iter().map(|k| kbd(k, p))),
        )
        .into_element()
}

fn theme_seg(text: &'static str, is_dark: bool, dark: State<bool>, p: Pal, hv: Hv) -> Element {
    let active = *dark.peek() == is_dark;
    let mut dark = dark;
    let id = 300 + is_dark as u64;
    rect()
        .padding(Gaps::new(0.0, 12.0, 0.0, 12.0))
        .center()
        .corner_radius(5.0)
        .background(if active {
            (p.surf2.0, p.surf2.1, p.surf2.2, 255)
        } else if hv.on(id) {
            p.hov
        } else {
            (p.surf.0, p.surf.1, p.surf.2, 0)
        })
        .cursor(CursorIcon::Pointer)
        .on_pointer_enter(hv.enter(id))
        .on_pointer_leave(hv.leave(id))
        .on_pointer_down(move |_| dark.set(is_dark))
        .child(
            label()
                .font_family(if active { UI_MID } else { UI })
                .font_size(11.5)
                .color(if active { p.tx } else { p.mu2 })
                .text(text),
        )
        .into_element()
}

// ---------------------------------------------------------------- widgets

fn rule(p: Pal) -> Element {
    rect()
        .width(Size::fill())
        .height(Size::px(1.0))
        .background(p.bd)
        .into_element()
}

fn caption(s: &str, p: Pal) -> Element {
    label()
        .font_family(UI_MID)
        .font_size(10.0)
        .letter_spacing(0.9)
        .color(p.mu2)
        .text(s.to_uppercase())
        .into_element()
}

#[derive(Clone, Copy, PartialEq)]
struct Hv {
    id: State<Option<u64>>,
}

impl Hv {
    fn on(&self, id: u64) -> bool {
        // read(), а не peek(): иначе подписки нет и hover не перерисовывается
        *self.id.read() == Some(id)
    }
    fn enter(&self, id: u64) -> impl Fn(Event<PointerEventData>) + 'static {
        let state = self.id;
        move |_| {
            let mut s = state;
            s.set(Some(id))
        }
    }
    fn leave(&self, id: u64) -> impl Fn(Event<PointerEventData>) + 'static {
        let state = self.id;
        move |_| {
            if *state.peek() == Some(id) {
                let mut s = state;
                s.set(None);
            }
        }
    }
    fn bg(&self, id: u64, p: Pal) -> (u8, u8, u8, u8) {
        if self.on(id) {
            p.hov
        } else {
            (0, 0, 0, 0)
        }
    }
}

fn icon_button<F>(
    name: &'static str,
    p: Pal,
    size: f32,
    hv: Hv,
    id: u64,
    mut on: F,
) -> Element
where
    F: FnMut(()) + 'static,
{
    rect()
        .width(Size::px(32.0))
        .height(Size::px(32.0))
        .center()
        .corner_radius(7.0)
        .background(hv.bg(id, p))
        .cursor(CursorIcon::Pointer)
        .on_pointer_enter(hv.enter(id))
        .on_pointer_leave(hv.leave(id))
        .on_pointer_down(move |_| on(()))
        .child(icon(
            name,
            size,
            1.6,
            if hv.on(id) { p.tx } else { p.ico },
        ))
        .into_element()
}

#[allow(clippy::too_many_arguments)]
fn icon_button_tint<F>(
    name: &'static str,
    p: Pal,
    size: f32,
    hv: Hv,
    id: u64,
    tinted: bool,
    mut on: F,
) -> Element
where
    F: FnMut(()) + 'static,
{
    rect()
        .width(Size::px(32.0))
        .height(Size::px(32.0))
        .center()
        .corner_radius(7.0)
        .background(hv.bg(id, p))
        .cursor(CursorIcon::Pointer)
        .on_pointer_enter(hv.enter(id))
        .on_pointer_leave(hv.leave(id))
        .on_pointer_down(move |_| on(()))
        .child(icon(
            name,
            size,
            1.6,
            if tinted {
                p.acc
            } else if hv.on(id) {
                p.tx
            } else {
                p.ico
            },
        ))
        .into_element()
}

// ---------------------------------------------------------------- icons

fn icon(name: &'static str, px: f32, sw: f32, color: C) -> Element {
    let cb = RenderCallback::new(move |ctx| {
        let RenderTarget::Background { canvas, .. } = &mut ctx.target else {
            return;
        };
        let k = ctx.size.width / 16.0;
        canvas.save();
        canvas.scale((k, k));

        let mut paint = sk::Paint::default();
        paint.set_anti_alias(true);
        paint.set_style(sk::PaintStyle::Stroke);
        paint.set_stroke_width(sw);
        paint.set_stroke_cap(sk::PaintCap::Round);
        paint.set_stroke_join(sk::PaintJoin::Round);
        paint.set_color(sk::Color::from_argb(255, color.0, color.1, color.2));

        let mut pb = sk::PathBuilder::new();
        match name {
            "list" => {
                for y in [4.0f32, 8.0, 12.0] {
                    pb.move_to((3.0, y));
                    pb.line_to((13.0, y));
                }
            }
            "search" => {
                pb.add_circle((7.2, 7.2), 4.2, None);
                pb.move_to((10.6, 10.6));
                pb.line_to((13.2, 13.2));
            }
            "close" => {
                pb.move_to((4.0, 4.0));
                pb.line_to((12.0, 12.0));
                pb.move_to((12.0, 4.0));
                pb.line_to((4.0, 12.0));
            }
            "chevron-left" => {
                pb.move_to((10.0, 3.6));
                pb.line_to((5.6, 8.0));
                pb.line_to((10.0, 12.4));
            }
            "chevron-right" => {
                pb.move_to((6.0, 3.6));
                pb.line_to((10.4, 8.0));
                pb.line_to((6.0, 12.4));
            }
            "sun" => {
                pb.add_circle((8.0, 8.0), 3.3, None);
                for (dx, dy) in [
                    (0.0, -5.9),
                    (0.0, 5.9),
                    (-5.9, 0.0),
                    (5.9, 0.0),
                    (-4.2, -4.2),
                    (4.2, -4.2),
                    (-4.2, 4.2),
                    (4.2, 4.2),
                ] {
                    pb.move_to((8.0 + dx * 0.72, 8.0 + dy * 0.72));
                    pb.line_to((8.0 + dx, 8.0 + dy));
                }
            }
            "moon" => {
                pb.move_to((13.0, 9.4));
                pb.quad_to((12.2, 13.0), (8.0, 13.0));
                pb.quad_to((3.0, 13.0), (3.0, 8.0));
                pb.quad_to((3.0, 3.8), (6.9, 3.0));
                pb.quad_to((5.4, 6.4), (7.6, 8.6));
                pb.quad_to((9.8, 10.8), (13.0, 9.4));
                pb.close();
            }
            "sliders" => {
                for y in [4.4f32, 8.0, 11.6] {
                    pb.move_to((2.8, y));
                    pb.line_to((13.2, y));
                }
                pb.add_circle((6.0, 4.4), 1.5, None);
                pb.add_circle((10.2, 8.0), 1.5, None);
                pb.add_circle((5.4, 11.6), 1.5, None);
            }
            "bookmark" => {
                pb.move_to((4.2, 2.8));
                pb.line_to((11.8, 2.8));
                pb.line_to((11.8, 13.4));
                pb.line_to((8.0, 10.4));
                pb.line_to((4.2, 13.4));
                pb.close();
            }
            "copy" => {
                let a = sk::RRect::new_rect_xy(sk::Rect::new(5.6, 5.6, 13.2, 13.2), 2.0, 2.0);
                let b = sk::RRect::new_rect_xy(sk::Rect::new(2.8, 2.8, 10.4, 10.4), 2.0, 2.0);
                pb.add_rrect(a, None, None);
                pb.add_rrect(b, None, None);
            }
            _ => {}
        }
        let path = pb.snapshot();
        canvas.draw_path(&path, &paint);
        canvas.restore();
    });

    rect()
        .width(Size::px(px))
        .height(Size::px(px))
        .background(cb)
        .into_element()
}

// ---------------------------------------------------------------- persistence

#[derive(serde::Serialize, serde::Deserialize)]
struct UIState {
    page: u16,
    dark: bool,
    #[serde(default)]
    bookmarks: Vec<(u8, u16)>,
}

fn ui_path() -> std::path::PathBuf {
    if let Ok(p) = std::env::var("QURAN_STATE") {
        return std::path::PathBuf::from(p);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    std::path::PathBuf::from(home).join(".local/share/mushaf/ui.json")
}

fn load_ui() -> Option<UIState> {
    let raw = std::fs::read_to_string(ui_path()).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_ui(state: UIState) {
    let path = ui_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(raw) = serde_json::to_string_pretty(&state) {
        let _ = std::fs::write(path, raw);
    }
}
