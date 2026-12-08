use crate::api;
use crate::icons::icon;
use crate::state::{Command, Ctx, PaletteItem, Theme};
use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

fn parse_ayah(q: &str) -> Option<(u8, u16)> {
    let (a, b) = q.split_once(':').or_else(|| q.split_once('/'))?;
    let s: u8 = a.trim().parse().ok()?;
    let v: u16 = b.trim().parse().ok()?;
    if (1..=114).contains(&s) && v >= 1 {
        Some((s, v))
    } else {
        None
    }
}

pub fn run_item(ctx: Ctx, item: PaletteItem) {
    ctx.palette.set(false);
    ctx.palette_q.set(String::new());
    ctx.search_hits.set(Vec::new());
    match item {
        PaletteItem::Ayah(s, a)
        | PaletteItem::Hit(quran_model::SearchHit {
            surah: s, ayah: a, ..
        }) => ctx.goto_ayah(s, a),
        PaletteItem::Page(p) => ctx.goto_page(p),
        PaletteItem::Surah(id) => {
            ctx.open_surah(id);
            if ctx.mode.get_untracked() == crate::state::Mode::Reading {
                ctx.set_mode(crate::state::Mode::Reading);
            }
        }
        PaletteItem::Command(Command::Mushaf) => ctx.set_mode(crate::state::Mode::Mushaf),
        PaletteItem::Command(Command::Reading) => ctx.set_mode(crate::state::Mode::Reading),
        PaletteItem::Command(Command::Sidebar) => ctx.drawer.set(true),
        PaletteItem::Command(Command::Juz) => {
            ctx.drawer_tab.set(crate::state::DrawerTab::Juz);
            ctx.drawer.set(true);
        }
        PaletteItem::Command(Command::Hizb) => {
            ctx.drawer_tab.set(crate::state::DrawerTab::Hizb);
            ctx.drawer.set(true);
        }
        PaletteItem::Command(Command::Spread(on)) => ctx.spread.set(on),
        PaletteItem::Command(Command::Settings) => ctx.settings.set(true),
        PaletteItem::Command(Command::Theme(t)) => {
            ctx.theme.set(t);
            ctx.toast(format!("Тема: {}", t.label().to_lowercase()));
        }
        PaletteItem::Command(Command::Random) => {
            let surahs = ctx.surahs.get_untracked();
            if !surahs.is_empty() {
                let seed = (js_sys::Math::random() * surahs.len() as f64) as usize;
                let s = &surahs[seed.min(surahs.len() - 1)];
                let a = ((js_sys::Math::random() * s.verses_count as f64) as u16 + 1)
                    .min(s.verses_count);
                ctx.goto_ayah(s.id, a);
            }
        }
        PaletteItem::Command(Command::Bookmarks) | PaletteItem::Heading(_) => {}
    }
}

pub fn palette_move(ctx: Ctx, delta: i32) {
    let len = ctx.palette_items.get_untracked().len();
    if len == 0 {
        return;
    }
    let cur = ctx.palette_sel.get_untracked() as i32;
    let next = (cur + delta).clamp(0, len as i32 - 1) as usize;
    ctx.palette_sel.set(next);
}

pub fn palette_execute(ctx: Ctx) {
    let items = ctx.palette_items.get_untracked();
    let i = ctx.palette_sel.get_untracked();
    if let Some(item) = items.get(i) {
        run_item(ctx, item.clone());
    }
}

#[component]
pub fn Palette() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let input_ref = NodeRef::<leptos::html::Input>::new();

    Effect::new(move |_| {
        if ctx.palette.get() {
            ctx.palette_q.set(String::new());
            ctx.search_hits.set(Vec::new());
            ctx.palette_sel.set(0);
            let node = input_ref;
            leptos::prelude::request_animation_frame(move || {
                if let Some(el) = node.get_untracked() {
                    let _ = el.focus();
                }
            });
        }
    });

    // live search of the Kuliev translation
    Effect::new(move |_| {
        let q = ctx.palette_q.get();
        let gen = ctx.search_gen.get_untracked() + 1;
        ctx.search_gen.set(gen);
        let qt = q.trim();
        let reference = parse_ayah(qt).is_some()
            || qt.starts_with("page/")
            || (!qt.is_empty() && qt.chars().all(|c| c.is_ascii_digit()));
        if qt.chars().count() < 3 || reference {
            ctx.search_hits.set(Vec::new());
            return;
        }
        let this = ctx;
        spawn_local(async move {
            TimeoutFuture::new(180).await;
            if this.search_gen.get_untracked() != gen {
                return;
            }
            let enc = js_sys::encode_uri_component(&q)
                .as_string()
                .unwrap_or_default();
            if let Some(hits) = api::get_json::<Vec<quran_model::SearchHit>>(&format!(
                "/api/search?q={enc}&limit=12"
            ))
            .await
            {
                if this.search_gen.get_untracked() == gen {
                    this.search_hits.set(hits);
                }
            }
        });
    });

    // build the result list
    Effect::new(move |_| {
        let q = ctx.palette_q.get();
        let qt = q.trim().to_lowercase();
        let hits = ctx.search_hits.get();
        let surahs = ctx.surahs.get();
        let bookmarks = ctx.bookmarks.get();
        let mode = ctx.mode.get();
        let mut items: Vec<PaletteItem> = Vec::new();
        let first_cmds = if mode == crate::state::Mode::Reading {
            [Command::Reading, Command::Mushaf]
        } else {
            [Command::Mushaf, Command::Reading]
        };

        if qt.is_empty() {
            for c in [
                first_cmds[0],
                first_cmds[1],
                Command::Sidebar,
                Command::Juz,
                Command::Hizb,
                Command::Spread(!ctx.spread.get_untracked()),
                Command::Settings,
                Command::Theme(Theme::System),
                Command::Theme(Theme::Light),
                Command::Theme(Theme::Dark),
                Command::Random,
            ] {
                items.push(PaletteItem::Command(c));
            }
            if !bookmarks.is_empty() {
                items.push(PaletteItem::Heading("Закладки"));
                for &(s, a) in bookmarks.iter().take(8) {
                    items.push(PaletteItem::Ayah(s, a));
                }
            }
        } else {
            if let Some((s, a)) = parse_ayah(&qt) {
                items.push(PaletteItem::Ayah(s, a));
            }
            if let Some(rest) = qt.strip_prefix("page/") {
                if let Ok(p) = rest.parse::<u16>() {
                    if (1..=604).contains(&p) {
                        items.push(PaletteItem::Page(p));
                    }
                }
            } else if qt.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(n) = qt.parse::<u16>() {
                    if (115..=604).contains(&n) {
                        items.push(PaletteItem::Page(n));
                    }
                }
            }
            for c in [
                first_cmds[0],
                first_cmds[1],
                Command::Sidebar,
                Command::Juz,
                Command::Hizb,
                Command::Spread(!ctx.spread.get_untracked()),
                Command::Settings,
                Command::Theme(Theme::System),
                Command::Theme(Theme::Light),
                Command::Theme(Theme::Dark),
                Command::Random,
            ] {
                if c.label().to_lowercase().contains(&qt) {
                    items.push(PaletteItem::Command(c));
                }
            }
            let mut count = 0;
            for s in &surahs {
                if count >= 8 {
                    break;
                }
                let hit = s.name_ru.to_lowercase().contains(&qt)
                    || s.name_en.to_lowercase().contains(&qt)
                    || s.meaning_ru.to_lowercase().contains(&qt)
                    || s.id.to_string() == qt;
                if hit {
                    items.push(PaletteItem::Surah(s.id));
                    count += 1;
                }
            }
            if !hits.is_empty() {
                items.push(PaletteItem::Heading("Перевод"));
                for h in hits {
                    items.push(PaletteItem::Hit(h));
                }
            }
        }
        if ctx.palette_items.get_untracked() != items {
            ctx.palette_sel.set(0);
        }
        ctx.palette_items.set(items);
    });

    let label = move |item: &PaletteItem| -> (String, String) {
        let surahs = ctx.surahs.get();
        match item {
            PaletteItem::Ayah(s, a) => {
                let name = surahs
                    .iter()
                    .find(|x| x.id == *s)
                    .map(|x| x.name_ru.clone())
                    .unwrap_or_default();
                (format!("{}:{} · {}", s, a, name), "Enter".into())
            }
            PaletteItem::Hit(h) => (
                format!("{}:{} — {}", h.surah, h.ayah, h.snippet),
                format!("стр. {}", h.page),
            ),
            PaletteItem::Page(p) => (format!("Страница {p}"), "Enter".into()),
            PaletteItem::Surah(id) => {
                let s = surahs.iter().find(|x| x.id == *id);
                (
                    s.map(|x| format!("{} · {}", x.name_ru, x.meaning_ru))
                        .unwrap_or_default(),
                    s.map(|x| format!("стр. {}", x.page_start))
                        .unwrap_or_default(),
                )
            }
            PaletteItem::Command(c) => (c.label().to_string(), c.hint().to_string()),
            PaletteItem::Heading(h) => (h.to_string(), String::new()),
        }
    };

    view! {
        <div
            class="cmd-overlay"
            class:show=move || ctx.palette.get()
            on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    ctx.palette.set(false);
                }
            }
        >
            <div class="cmd-box" on:click=|ev| ev.stop_propagation()>
                <div class="cmd-input">
                    {icon("search")}
                    <input
                        node_ref=input_ref
                        type="text"
                        autocomplete="off"
                        spellcheck="false"
                        placeholder="Сура, страница (page/50), аят (2:255) или команда"
                        prop:value=move || ctx.palette_q.get()
                        on:input=move |ev| {
                            ctx.palette_q.set(leptos::prelude::event_target_value(&ev));
                        }
                    />
                    <span class="kbd">"esc"</span>
                </div>
                <div class="cmd-list">
                    {move || {
                        let items = ctx.palette_items.get();
                        let sel = ctx.palette_sel.get();
                        if items.is_empty() {
                            return view! { <div class="cmd-empty">"Ничего не найдено"</div> }.into_any();
                        }
                        items
                            .iter()
                            .enumerate()
                            .map(|(i, item)| {
                                if let PaletteItem::Heading(h) = item {
                                    return view! { <div class="cmd-head">{*h}</div> }.into_any();
                                }
                                let (label, hint) = label(item);
                                let item = item.clone();
                                view! {
                                    <button
                                        class="cmd-row"
                                        class:sel=i == sel
                                        on:mouseenter=move |_| ctx.palette_sel.set(i)
                                        on:click=move |_| run_item(ctx, item.clone())
                                    >
                                        <span class="cmd-label">{label}</span>
                                        <span class="cmd-hint">{hint}</span>
                                    </button>
                                }
                                .into_any()
                            })
                            .collect_view()
                            .into_any()
                    }}
                </div>
                <div class="cmd-foot">
                    <span>"↑↓ выбор"</span>
                    <span>"↵ перейти"</span>
                    <span class="grow"></span>
                    <span>"Мусхаф Медины"</span>
                </div>
            </div>
        </div>
    }
}
