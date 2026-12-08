pub mod api;
pub mod drawer;
pub mod icons;
pub mod mushaf;
pub mod palette;
pub mod panel;
pub mod reading;
pub mod settings;
pub mod state;
pub mod topbar;

use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use quran_model::{AyahData, Divisions, Meta, PageData, Surah, SurahView};
use state::{storage_bool, storage_get, storage_num, storage_set, Ctx, DrawerTab, Mode, Theme};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

fn initial_hash() -> (Option<u16>, Option<(u8, u16)>) {
    let Some(hash) = web_sys::window()
        .map(|w| w.location().hash().ok())
        .flatten()
    else {
        return (None, None);
    };
    let rest = hash.trim_start_matches("#/");
    if let Some(p) = rest.strip_prefix("page/") {
        return (p.parse().ok(), None);
    }
    if let Some((s, a)) = rest.split_once(':') {
        if let (Ok(s), Ok(a)) = (s.parse::<u8>(), a.parse::<u16>()) {
            if (1..=114).contains(&s) {
                return (None, Some((s, a)));
            }
        }
    }
    (None, None)
}

#[component]
fn App() -> impl IntoView {
    let (hash_page, pending_ayah) = initial_hash();
    let initial_page = hash_page
        .or_else(|| storage_num("qr.page").map(|x| x as u16))
        .unwrap_or(1)
        .clamp(1, 604);
    let initial_mode = if storage_get("qr.mode").as_deref() == Some("reading") {
        Mode::Reading
    } else {
        Mode::Mushaf
    };
    let initial_surah = storage_num("qr.surah").unwrap_or(1.0) as u8;
    let initial_theme = match storage_get("qr.theme").as_deref() {
        Some("light") => Theme::Light,
        Some("dark") => Theme::Dark,
        _ => Theme::System,
    };
    let initial_scale = storage_num("qr.scale").unwrap_or(1.0).clamp(0.8, 1.3);
    let initial_tr = storage_num("qr.tr").unwrap_or(17.0).clamp(14.0, 22.0);
    let initial_spread = storage_bool("qr.spread").unwrap_or(false);
    let initial_bookmarks: Vec<(u8, u16)> =
        serde_json::from_str(&storage_get("qr.bookmarks").unwrap_or_else(|| "[]".into()))
            .unwrap_or_default();

    let ctx = Ctx {
        page: RwSignal::new(initial_page),
        total_pages: RwSignal::new(604),
        page_data: RwSignal::new(None),
        page_data2: RwSignal::new(None),
        page_loading: RwSignal::new(true),
        spread: RwSignal::new(initial_spread),
        surahs: RwSignal::new(Vec::new()),
        divisions: RwSignal::new(None),
        drawer_tab: RwSignal::new(DrawerTab::Surahs),
        mode: RwSignal::new(initial_mode),
        read_surah: RwSignal::new(initial_surah.max(1)),
        surah_view: RwSignal::new(None),
        selected: RwSignal::new(None),
        ayah_data: RwSignal::new(None),
        panel: RwSignal::new(false),
        drawer: RwSignal::new(false),
        drawer_filter: RwSignal::new(String::new()),
        palette: RwSignal::new(false),
        palette_q: RwSignal::new(String::new()),
        palette_sel: RwSignal::new(0),
        palette_items: RwSignal::new(Vec::new()),
        search_hits: RwSignal::new(Vec::new()),
        search_gen: RwSignal::new(0),
        settings: RwSignal::new(false),
        chrome: RwSignal::new(true),
        chrome_gen: RwSignal::new(0),
        theme: RwSignal::new(initial_theme),
        scale: RwSignal::new(initial_scale),
        tr_size: RwSignal::new(initial_tr),
        toast: RwSignal::new(None),
        toast_gen: RwSignal::new(0),
        bookmarks: RwSignal::new(initial_bookmarks),
        swipe_at: RwSignal::new(0.0),
        hint: RwSignal::new(true),
        back_stack: RwSignal::new(Vec::new()),
        pending_restore: RwSignal::new(None),
    };
    provide_context(ctx);

    // ---- one-time bootstrap ----
    {
        let this = ctx;
        spawn_local(async move {
            if let Some(meta) = api::get_json::<Meta>("/api/meta").await {
                this.total_pages.set(meta.total_pages);
            }
            if let Some(surahs) = api::get_json::<Vec<Surah>>("/api/surahs").await {
                this.surahs.set(surahs);
            }
            if let Some(divisions) = api::get_json::<Divisions>("/api/divisions").await {
                this.divisions.set(Some(divisions));
            }
            if let Some((s, a)) = pending_ayah {
                this.goto_ayah(s, a);
            }
        });
    }

    // page load (single page or a two-page spread)
    Effect::new(move |_| {
        let p = ctx.page.get();
        let spread = ctx.spread.get();
        let total = ctx.total_pages.get();
        let start = if spread && p % 2 == 0 { p - 1 } else { p };
        let end = if spread {
            (start + 1).min(total)
        } else {
            start
        };
        let loaded = ctx.page_data.get_untracked().map(|d| d.page);
        let loaded2 = ctx.page_data2.get_untracked().map(|d| d.page);
        if !spread && ctx.page_data2.get_untracked().is_some() {
            ctx.page_data2.set(None);
        }
        if loaded == Some(start) && (!spread || loaded2 == Some(end)) {
            return;
        }
        ctx.page_loading.set(true);
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            if let Ok(Some(stage)) = doc.query_selector(".mushaf-stage") {
                if let Ok(stage) = stage.dyn_into::<web_sys::HtmlElement>() {
                    stage.set_scroll_top(0);
                }
            }
        }
        let this = ctx;
        spawn_local(async move {
            let data = api::get_json::<PageData>(&format!("/api/page/{start}")).await;
            let data2 = if end != start {
                api::get_json::<PageData>(&format!("/api/page/{end}")).await
            } else {
                None
            };
            let cur = this.page.get_untracked();
            let cur_start = if this.spread.get_untracked() && cur % 2 == 0 {
                cur - 1
            } else {
                cur
            };
            if cur_start == start {
                this.page_data.set(data);
                this.page_data2.set(data2);
                this.page_loading.set(false);
            }
        });
    });

    // Restore the exact scroll position after an in-app back.
    Effect::new(move |_| {
        let Some(nav) = ctx.pending_restore.get() else {
            return;
        };
        let ready = if nav.reading {
            ctx.surah_view
                .get()
                .map(|v| v.surah.id == nav.read_surah)
                .unwrap_or(false)
        } else {
            let contains = |d: Option<PageData>| {
                d.map(|p| p.page == nav.page || p.page + 1 == nav.page)
                    .unwrap_or(false)
            };
            contains(ctx.page_data.get()) || contains(ctx.page_data2.get())
        };
        if !ready {
            return;
        }
        let this = ctx;
        spawn_local(async move {
            TimeoutFuture::new(320).await;
            if this.pending_restore.get_untracked().is_none() {
                return;
            }
            let selector = if nav.reading {
                ".reading-stage"
            } else {
                ".mushaf-stage"
            };
            if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                if let Ok(Some(el)) = doc.query_selector(selector) {
                    if let Ok(el) = el.dyn_into::<web_sys::HtmlElement>() {
                        el.set_scroll_top(nav.scroll.max(0.0) as i32);
                    }
                }
            }
            if nav.panel {
                if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                    if let Ok(Some(panel)) = doc.query_selector(".panel-inner") {
                        if let Ok(panel) = panel.dyn_into::<web_sys::HtmlElement>() {
                            panel.set_scroll_top(nav.panel_scroll.max(0.0) as i32);
                        }
                    }
                }
            }
            this.pending_restore.set(None);
        });
    });

    // surah load for reading mode
    Effect::new(move |_| {
        let mode = ctx.mode.get();
        let s = ctx.read_surah.get();
        if mode != Mode::Reading {
            return;
        }
        let this = ctx;
        spawn_local(async move {
            if let Some(view) = api::get_json::<SurahView>(&format!("/api/surah/{s}")).await {
                if this.mode.get_untracked() == Mode::Reading
                    && this.read_surah.get_untracked() == s
                {
                    this.surah_view.set(Some(view));
                }
            }
        });
    });

    // selected ayah load
    Effect::new(move |_| {
        let sel = ctx.selected.get();
        let Some((s, a)) = sel else {
            ctx.ayah_data.set(None);
            return;
        };
        let this = ctx;
        spawn_local(async move {
            if let Some(d) = api::get_json::<AyahData>(&format!("/api/ayah/{s}/{a}")).await {
                if this.selected.get_untracked() == Some((s, a)) {
                    this.ayah_data.set(Some(d));
                }
            }
        });
    });

    // theme + type scale
    Effect::new(move |_| {
        let theme = ctx.theme.get();
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            if let Some(root) = doc.document_element() {
                match theme {
                    Theme::System => {
                        let _ = root.remove_attribute("data-theme");
                    }
                    Theme::Light => {
                        let _ = root.set_attribute("data-theme", "light");
                    }
                    Theme::Dark => {
                        let _ = root.set_attribute("data-theme", "dark");
                    }
                }
                let _ = root.set_attribute(
                    "style",
                    &format!(
                        "--tr-size: {:.0}px; color-scheme: {};",
                        ctx.tr_size.get(),
                        match theme {
                            Theme::Dark => "dark",
                            Theme::Light => "light",
                            Theme::System => "light dark",
                        }
                    ),
                );
            }
        }
    });

    // persistence
    Effect::new(move |_| {
        storage_set("qr.page", &ctx.page.get().to_string());
    });
    Effect::new(move |_| {
        storage_set(
            "qr.mode",
            match ctx.mode.get() {
                Mode::Mushaf => "mushaf",
                Mode::Reading => "reading",
            },
        );
    });
    Effect::new(move |_| {
        storage_set("qr.surah", &ctx.read_surah.get().to_string());
    });
    Effect::new(move |_| {
        storage_set("qr.theme", ctx.theme.get().as_str());
    });
    Effect::new(move |_| {
        storage_set("qr.scale", &format!("{:.3}", ctx.scale.get()));
    });
    Effect::new(move |_| {
        storage_set("qr.tr", &format!("{:.0}", ctx.tr_size.get()));
    });
    Effect::new(move |_| {
        storage_set("qr.spread", if ctx.spread.get() { "1" } else { "0" });
    });
    Effect::new(move |_| {
        if let Ok(s) = serde_json::to_string(&ctx.bookmarks.get()) {
            storage_set("qr.bookmarks", &s);
        }
    });

    // shareable hash
    Effect::new(move |_| {
        let hash = if let Some((s, a)) = ctx.selected.get() {
            format!("#/{s}:{a}")
        } else {
            format!("#/page/{}", ctx.page.get())
        };
        if let Some(win) = web_sys::window() {
            if let Ok(hist) = win.history() {
                let _ = hist.replace_state_with_url(&JsValue::NULL, "", Some(&hash));
            }
        }
    });

    // auto-hide chrome + first-run hint
    {
        let this = ctx;
        this.poke();
        spawn_local(async move {
            TimeoutFuture::new(8000).await;
            this.hint.set(false);
        });
    }

    // keyboard
    {
        let cb =
            Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |e: web_sys::KeyboardEvent| {
                let key = e.key();
                let lower = key.to_lowercase();
                let meta = e.meta_key() || e.ctrl_key();
                let target = e
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok());
                let in_input = target
                    .as_ref()
                    .map(|t| {
                        let n = t.tag_name();
                        n == "INPUT" || n == "TEXTAREA"
                    })
                    .unwrap_or(false);

                if meta && lower == "k" {
                    e.prevent_default();
                    let open = ctx.palette.get_untracked();
                    ctx.palette.set(!open);
                    ctx.search_hits.set(Vec::new());
                    ctx.palette_q.set(String::new());
                    return;
                }

                if ctx.palette.get_untracked() {
                    match key.as_str() {
                        "Escape" => {
                            e.prevent_default();
                            ctx.palette.set(false);
                        }
                        "ArrowDown" => {
                            e.prevent_default();
                            palette::palette_move(ctx, 1);
                        }
                        "ArrowUp" => {
                            e.prevent_default();
                            palette::palette_move(ctx, -1);
                        }
                        "Enter" => {
                            e.prevent_default();
                            palette::palette_execute(ctx);
                        }
                        _ => {}
                    }
                    return;
                }

                if in_input {
                    if key == "Escape" {
                        if let Some(el) = target {
                            let _ = el.blur();
                        }
                    }
                    return;
                }

                if (e.alt_key() && key == "ArrowLeft") || key == "Backspace" {
                    if !ctx.back_stack.get_untracked().is_empty() {
                        e.prevent_default();
                        ctx.back();
                    }
                    return;
                }

                if meta {
                    match key.as_str() {
                        "\\" => {
                            e.prevent_default();
                            let v = ctx.drawer.get_untracked();
                            ctx.drawer.set(!v);
                        }
                        "," => {
                            e.prevent_default();
                            let v = ctx.settings.get_untracked();
                            ctx.settings.set(!v);
                        }
                        _ => {}
                    }
                    return;
                }

                match key.as_str() {
                    "Escape" => {
                        if ctx.settings.get_untracked() {
                            ctx.settings.set(false);
                        } else if ctx.drawer.get_untracked() {
                            ctx.drawer.set(false);
                        } else if ctx.panel.get_untracked() {
                            ctx.clear_selection();
                        } else if ctx.selected.get_untracked().is_some() {
                            ctx.clear_selection();
                        } else {
                            ctx.poke();
                        }
                    }
                    "ArrowLeft" if ctx.mode.get_untracked() == Mode::Mushaf => {
                        e.prevent_default();
                        ctx.next_page();
                    }
                    "ArrowRight" if ctx.mode.get_untracked() == Mode::Mushaf => {
                        e.prevent_default();
                        ctx.prev_page();
                    }
                    "ArrowDown" | "j" if !meta => {
                        e.prevent_default();
                        step_ayah(ctx, 1);
                    }
                    "ArrowUp" | "k" if !meta => {
                        e.prevent_default();
                        step_ayah(ctx, -1);
                    }
                    "Enter" => {
                        e.prevent_default();
                        let sel = ctx.selected.get_untracked();
                        if sel.is_some() {
                            let open = ctx.panel.get_untracked();
                            if open {
                                ctx.clear_selection();
                            } else {
                                ctx.panel.set(true);
                            }
                        } else {
                            step_ayah(ctx, 1);
                        }
                    }
                    "t" => {
                        let sel = ctx.selected.get_untracked();
                        if sel.is_some() {
                            let v = ctx.panel.get_untracked();
                            ctx.panel.set(!v);
                        }
                    }
                    "m" => ctx.toggle_mode(),
                    "b" => {
                        if let Some((s, a)) = ctx.selected.get_untracked() {
                            ctx.toggle_bookmark(s, a);
                        }
                    }
                    "c" => ctx.copy_selected(),
                    "g" => ctx.open_palette(),
                    "[" => {
                        let s = ctx.current_surah_id().saturating_sub(1).max(1);
                        ctx.open_surah(s);
                    }
                    "]" => {
                        let s = ctx.current_surah_id().saturating_add(1).min(114);
                        ctx.open_surah(s);
                    }
                    "+" | "=" => {
                        let v = (ctx.scale.get_untracked() + 0.05).min(1.3);
                        ctx.scale.set(v);
                    }
                    "-" => {
                        let v = (ctx.scale.get_untracked() - 0.05).max(0.8);
                        ctx.scale.set(v);
                    }
                    _ => {}
                }
                ctx.poke();
            });
        if let Some(win) = web_sys::window() {
            let _ = win.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
        }
        cb.forget();
    }

    // show chrome when the pointer reaches the top edge (as in the design model)
    {
        let cb = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |e: web_sys::MouseEvent| {
            if e.client_y() < 68 {
                ctx.poke();
            }
        });
        if let Some(win) = web_sys::window() {
            let _ = win.add_event_listener_with_callback("mousemove", cb.as_ref().unchecked_ref());
        }
        cb.forget();
    }

    // Browser/phone back: return to the previous ayah, not to the home page.
    {
        let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
            if !ctx.back_stack.get_untracked().is_empty() {
                ctx.go_back();
                return;
            }
            let (p, a) = initial_hash();
            if let Some((s, v)) = a {
                ctx.goto_ayah(s, v);
            } else if let Some(p) = p {
                if ctx.page.get_untracked() != p {
                    ctx.goto_page(p);
                }
            }
        });
        if let Some(win) = web_sys::window() {
            let _ = win.add_event_listener_with_callback("popstate", cb.as_ref().unchecked_ref());
        }
        cb.forget();
    }

    view! {
        <div
            class="app"
            class:ui=move || ctx.chrome.get()
            class:reading-mode=move || ctx.mode.get() == Mode::Reading
            class:panel-open=move || ctx.panel.get() && ctx.selected.get().is_some()
        >
            <topbar::TopBar />
            <button
                class="side-tab"
                aria-label="Навигация"
                title="Навигация (Ctrl+\\)"
                on:click=move |_| {
                    let v = ctx.drawer.get_untracked();
                    ctx.drawer.set(!v);
                }
            >
                {icons::icon("sidebar")}
            </button>
            <mushaf::Mushaf />
            <reading::Reading />
            <panel::Panel />
            <drawer::Drawer />
            <settings::Settings />
            <palette::Palette />

            <div class="progress">
                <i style=move || {
                    format!("width:{:.3}%", ctx.page.get() as f64 / ctx.total_pages.get().max(1) as f64 * 100.0)
                }></i>
            </div>

            <div class="toast" class:show=move || ctx.toast.get().is_some()>
                {move || ctx.toast.get().unwrap_or_default()}
            </div>

            <div class="hint" class:show=move || ctx.hint.get() && ctx.selected.get().is_none() && !ctx.palette.get() && !ctx.drawer.get()>
                "Ctrl+K поиск и переход · J K аяты · M режим · B закладка"
            </div>
        </div>
    }
}

fn step_ayah(ctx: Ctx, delta: i32) {
    let list: Vec<(u8, u16)> = match ctx.mode.get_untracked() {
        Mode::Reading => ctx
            .surah_view
            .get_untracked()
            .map(|v| v.verses.iter().map(|x| (x.surah, x.ayah)).collect())
            .unwrap_or_default(),
        Mode::Mushaf => ctx
            .page_data
            .get_untracked()
            .map(|p| {
                let mut out: Vec<(u8, u16)> = Vec::new();
                for seg in p.segments {
                    let k = (seg.surah, seg.ayah);
                    if out.last() != Some(&k) && !out.contains(&k) {
                        out.push(k);
                    }
                }
                out
            })
            .unwrap_or_default(),
    };
    if list.is_empty() {
        return;
    }
    let cur = ctx.selected.get_untracked();
    let idx = cur.and_then(|c| list.iter().position(|&x| x == c));
    let next = match idx {
        Some(i) => (i as i32 + delta).clamp(0, list.len() as i32 - 1) as usize,
        None => {
            if delta >= 0 {
                0
            } else {
                list.len() - 1
            }
        }
    };
    let (s, a) = list[next];
    if ctx.mode.get_untracked() == Mode::Reading {
        if let Some(view) = ctx.surah_view.get_untracked() {
            if let Some(v) = view.verses.iter().find(|v| v.surah == s && v.ayah == a) {
                ctx.page.set(v.page);
            }
        }
    }
    ctx.select(s, a);
}
