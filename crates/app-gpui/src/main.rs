//! Mushaf — читалка Корана на GPUI.
//! Токены ТЗ, тёмная тема основная, раскладко-независимые хоткеи.

mod app_view;
mod drawer;
mod layers;
mod pages;
mod palette;
mod portal;
mod theme;
mod ui;
#[cfg(test)]
mod smoke;

use std::{borrow::Cow, path::PathBuf};

use gpui_kit::{
    actions, application, init, open_window, point, px, size, App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions,
};

use crate::app_view::Mushaf;
use crate::layers::Layer;

actions!(quran, [
    NextPage, PrevPage, FirstPage, LastPage,
    NextAyah, PrevAyah,
    ToggleSidebar, ToggleTheme, ToggleFavorite, CopyAyah,
    OpenPalette, Escape,
    ZoomIn, ZoomOut, ZoomReset,
    // сайдбар (контекст MushafSidebar)
    DrawerUp, DrawerDown, DrawerEnter, DrawerTab1, DrawerTab2, DrawerTab3, DrawerTab4,
    DrawerTabLeft, DrawerTabRight, DrawerUndoRemove,
    // палитра (контекст MushafPalette)
    PaletteUp, PaletteDown, PaletteEnter,
]);

fn main() {
    application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            init(cx);
            load_fonts(cx);
            bind_keys(cx);

            // тёмная тема — основная; режим из портала/DMS, цвета из DMS
            let ui = quran_core::load_ui();
            let (tx, rx) = async_channel::unbounded::<()>();
            portal::spawn(cx, tx.clone());
            theme::init(cx, ui.dark);
            watch_dms(cx, rx, tx);

            open_window(window_options(), cx, |window, cx| {
                window.activate_window();
                cx.new(|cx| Mushaf::new(ui, window, cx))
            })
            .expect("не удалось открыть окно");
        });
}

fn window_options() -> WindowOptions {
    let mut titlebar = TitlebarOptions::default();
    titlebar.title = Some("Mushaf".into());
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(120.), px(60.)),
            size: size(px(1600.), px(1000.)),
        })),
        titlebar: Some(titlebar),
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some("mushaf".into()),
        ..Default::default()
    }
}

/// Inter — основной, Amiri Quran — арабский; моно берём системный JetBrains Mono.
fn load_fonts(cx: &mut App) {
    let dir = quran_server::root().join("data/fonts");
    let mut fonts = Vec::new();
    for name in [
        "Inter-Regular.ttf",
        "Inter-Medium.ttf",
        "Inter-SemiBold.ttf",
        "amiri-quran.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(dir.join(name)) {
            fonts.push(Cow::Owned(bytes));
        }
    }
    let _ = cx.text_system().add_fonts(fonts);
}

/// Хоткеи по физическим клавишам (ТЗ §10): gpui нормализует клавишу к
/// ASCII-эквиваленту — работает на любой раскладке.
fn bind_keys(cx: &mut App) {
    use gpui_kit::KeyBinding;
    let sidebar = Some("MushafSidebar");
    let palette = Some("MushafPalette");
    cx.bind_keys(vec![
        // книга читается справа налево: ← дальше
        KeyBinding::new("left", NextPage, None),
        KeyBinding::new("pagedown", NextPage, None),
        KeyBinding::new("space", NextPage, None),
        KeyBinding::new("right", PrevPage, None),
        KeyBinding::new("pageup", PrevPage, None),
        KeyBinding::new("shift-space", PrevPage, None),
        KeyBinding::new("home", FirstPage, None),
        KeyBinding::new("end", LastPage, None),
        KeyBinding::new("up", PrevAyah, None),
        KeyBinding::new("down", NextAyah, None),
        // одиночные клавиши (отключены при вводе — гвард в обработчиках)
        KeyBinding::new("[", ToggleSidebar, None),
        KeyBinding::new("t", ToggleTheme, None),
        KeyBinding::new("f", ToggleFavorite, None),
        KeyBinding::new("c", CopyAyah, None),
        KeyBinding::new("ctrl-c", CopyAyah, None),
        // всегда работают
        KeyBinding::new("escape", Escape, None),
        KeyBinding::new("ctrl-k", OpenPalette, None),
        // зум
        KeyBinding::new("ctrl-=", ZoomIn, None),
        KeyBinding::new("ctrl--", ZoomOut, None),
        KeyBinding::new("ctrl-0", ZoomReset, None),
        // сайдбар: ↑↓ Enter 1–4 ←→ и Ctrl+Z (контекст панели)
        KeyBinding::new("up", DrawerUp, sidebar),
        KeyBinding::new("down", DrawerDown, sidebar),
        KeyBinding::new("enter", DrawerEnter, sidebar),
        KeyBinding::new("1", DrawerTab1, sidebar),
        KeyBinding::new("2", DrawerTab2, sidebar),
        KeyBinding::new("3", DrawerTab3, sidebar),
        KeyBinding::new("4", DrawerTab4, sidebar),
        KeyBinding::new("left", DrawerTabLeft, sidebar),
        KeyBinding::new("right", DrawerTabRight, sidebar),
        KeyBinding::new("ctrl-z", DrawerUndoRemove, sidebar),
        // палитра: ↑↓ Enter (контекст палитры)
        KeyBinding::new("up", PaletteUp, palette),
        KeyBinding::new("down", PaletteDown, palette),
        KeyBinding::new("enter", PaletteEnter, palette),
    ]);
}

/// Смена темы из сайдбара/шапки.
pub fn toggle_theme_now(cx: &mut App) -> bool {
    let dark = !theme::Tokens::global(cx).dark;
    theme::set_dark(cx, dark);
    dark
}

/// Следим за палитрой DMS: watcher-поток пишет в канал, задача на главном
/// потоке перезаливает слоты токенов сразу, без опроса и перезапуска.
fn watch_dms(cx: &mut App, rx: async_channel::Receiver<()>, tx: async_channel::Sender<()>) {
    let spawned = std::thread::Builder::new()
        .name("dms-watch".into())
        .spawn(move || {
            use notify::Watcher;
            let home = std::env::var("HOME").unwrap_or_default();
            let mut w = match notify::recommended_watcher(
                move |_e: notify::Result<notify::Event>| {
                    let _ = tx.try_send(());
                },
            ) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("[dms-watch] recommended_watcher ОШИБКА: {e}");
                    return;
                }
            };
            let mut watched = 0;
            for sub in [".local/state/dms", ".cache/dms", ".cache/wal"] {
                let dir = PathBuf::from(&home).join(sub);
                if w.watch(&dir, notify::RecursiveMode::NonRecursive).is_ok() {
                    watched += 1;
                }
            }
            // тестовое переопределение QURAN_DMS_COLORS — следить и за ним
            if let Ok(p) = std::env::var("QURAN_DMS_COLORS") {
                if let Some(dir) = PathBuf::from(p).parent() {
                    let _ = w.watch(dir, notify::RecursiveMode::NonRecursive);
                }
            }
            if std::env::var("QURAN_TRACE").is_ok() {
                eprintln!("[dms-watch] поток запущен, каталогов: {watched}");
            }
            std::thread::park();
        });
    if let Err(e) = spawned {
        eprintln!("[dms-watch] поток не создан: {e}");
    }
    cx.spawn(async move |cx| {
        while rx.recv().await.is_ok() {
            let _ = cx.update(|cx: &mut App| {
                if std::env::var("QURAN_TRACE").is_ok() {
                    eprintln!("[dms-watch] событие: перечитываю палитру DMS");
                }
                theme::refresh_from_dms(cx);
            });
        }
    })
    .detach();
}

/// Слои: удобные константы для остальных модулей.
pub fn layer_sidebar() -> Layer {
    Layer::Sidebar
}
