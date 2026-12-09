//! Mushaf — читалка Корана на GPUI.
//! Тёмная тема как у Linear, палитра DMS Shell, страницы 1441 H.

mod app_view;
mod drawer;
mod pages;
mod palette;
#[cfg(test)]
mod smoke;

use std::{borrow::Cow, path::PathBuf, rc::Rc};

use gpui_kit::{
    actions, application, init, open_window, point, px, size, App, AppContext, Bounds, WindowBounds, WindowDecorations, WindowOptions,
};
use gpui_kit::component::{ActiveTheme, Theme, ThemeConfig, ThemeConfigColors, ThemeMode, TitleBar};

actions!(quran, [
    NextPage, PrevPage, NextAyah, PrevAyah,
    ToggleDrawer, OpenPalette, Escape,
    ZoomIn, ZoomOut, ZoomReset,
]);

fn main() {
    application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            init(cx);
            load_fonts(cx);
            bind_keys(cx);

            // Тёмная тема — основная; палитра берётся из DMS Shell, если есть.
            let ui = quran_core::load_ui();
            let dms = quran_core::system_palettes();
            apply_theme(cx, dms.as_ref(), ui.dark);
            watch_dms(cx, dms.map(|d| d.mode_dark).unwrap_or(ui.dark));

            open_window(window_options(), cx, |window, cx| {
                window.activate_window();
                cx.new(|cx| app_view::Mushaf::new(ui, window, cx))
            })
            .expect("не удалось открыть окно");
        });
}

fn window_options() -> WindowOptions {
    let mut titlebar = TitleBar::title_bar_options();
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

/// Inter — основной, Amiri Quran — арабский текст.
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
    Theme::update(cx, |t| t.font_family = "Inter".into());
}

fn bind_keys(cx: &mut App) {
    use gpui_kit::KeyBinding;
    cx.bind_keys(vec![
        // арабская книга: дальше — влево
        KeyBinding::new("left", NextPage, None),
        KeyBinding::new("right", PrevPage, None),
        KeyBinding::new("pageup", PrevPage, None),
        KeyBinding::new("pagedown", NextPage, None),
        KeyBinding::new("up", PrevAyah, None),
        KeyBinding::new("down", NextAyah, None),
        KeyBinding::new("ctrl-b", ToggleDrawer, None),
        KeyBinding::new("ctrl-k", OpenPalette, None),
        KeyBinding::new("escape", Escape, None),
        KeyBinding::new("ctrl-=", ZoomIn, None),
        KeyBinding::new("ctrl--", ZoomOut, None),
        KeyBinding::new("ctrl-0", ZoomReset, None),
    ]);
}

/// Применить палитру DMS (или тему по умолчанию) и включить режим.
pub fn apply_theme(cx: &mut App, dms: Option<&quran_core::SysPalettes>, dark_pref: bool) {
    if let Some(dms) = dms {
        let dark = dms.mode_dark;
        let pal = if dark { &dms.dark } else { &dms.light };
        let mut cfg = dms_config(pal, dark);
        cfg.font_family = Some("Inter".into());
        Theme::update(cx, |t| t.apply_config(&Rc::new(cfg)));
    } else {
        Theme::change(
            if dark_pref {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
    }
}

/// Переключить светлый/тёмный вручную (тумблер в сайдбаре).
pub fn toggle_theme(cx: &mut App) -> bool {
    let dark = !cx.theme().mode.is_dark();
    if let Some(dms) = quran_core::system_palettes() {
        let pal = if dark { &dms.dark } else { &dms.light };
        let mut cfg = dms_config(pal, dark);
        cfg.font_family = Some("Inter".into());
        Theme::update(cx, |t| t.apply_config(&Rc::new(cfg)));
    } else {
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
    }
    dark
}

fn dms_config(pal: &quran_core::Palette, dark: bool) -> ThemeConfig {
    let hex = |c: (u8, u8, u8)| format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2).into();
    let mut colors = ThemeConfigColors::default();
    colors.background = Some(hex(pal.bg));
    colors.foreground = Some(hex(pal.tx));
    colors.border = Some(hex(pal.bd));
    colors.accent = Some(hex(pal.acc));
    colors.accent_foreground = Some(hex(pal.acc_fg));
    colors.muted_foreground = Some(hex(pal.mu));
    // фон наведения строк — тихий, от сурфаса
    let (hover_bg, hover_fg, sel) = if dark {
        (hex(pal.surf2), hex(pal.tx), hex(pal.acc))
    } else {
        (hex(pal.surf), hex(pal.tx), hex(pal.surf2))
    };
    colors.muted = Some(hover_bg.clone());
    colors.secondary = Some(hover_bg);
    colors.secondary_foreground = Some(hover_fg);
    colors.selection = Some(sel);
    colors.title_bar = Some(hex(pal.bg));
    colors.title_bar_border = Some(hex(pal.bd));
    colors.sidebar = Some(hex(pal.bg));
    colors.sidebar_foreground = Some(hex(pal.tx));
    colors.sidebar_border = Some(hex(pal.bd));
    colors.sidebar_accent = Some(hex(pal.acc));
    colors.popover = Some(hex(pal.surf));
    colors.popover_foreground = Some(hex(pal.tx));

    let mut cfg = ThemeConfig::default();
    cfg.name = "DMS Shell".into();
    cfg.mode = if dark { ThemeMode::Dark } else { ThemeMode::Light };
    cfg.colors = colors;
    cfg
}

/// Следим за палитрой DMS: watcher-поток пишет в канал, задача на главном
/// потоке применяет тему сразу, без опроса и перезапуска.
fn watch_dms(cx: &mut App, _dark: bool) {
    let (tx, rx) = async_channel::unbounded::<()>();
    std::thread::Builder::new()
        .name("dms-watch".into())
        .spawn(move || {
            use notify::Watcher;
            let home = std::env::var("HOME").unwrap_or_default();
            let Ok(mut w) =
                notify::recommended_watcher(move |_e: notify::Result<notify::Event>| {
                    let _ = tx.try_send(());
                })
            else {
                return;
            };
            for sub in [".local/state/dms", ".cache/dms", ".cache/wal"] {
                let dir = PathBuf::from(&home).join(sub);
                let _ = w.watch(&dir, notify::RecursiveMode::NonRecursive);
            }
            std::thread::park();
        })
        .ok();
    cx.spawn(async move |cx| {
        while rx.recv().await.is_ok() {
            let _ = cx.update(|cx: &mut App| {
                if let Some(dms) = quran_core::system_palettes() {
                    apply_theme(cx, Some(&dms), dms.mode_dark);
                }
            });
        }
    })
    .detach();
}
