use crate::icons::icon;
use crate::state::Ctx;
use leptos::prelude::*;

fn range_label(s: u8, a: u16, d: &quran_model::AyahData) -> Option<String> {
    let st = d.tafsir_start?;
    let en = d.tafsir_end?;
    if st == (s, a) && en == (s, a) {
        return None;
    }
    if st.0 == en.0 {
        Some(format!("Аяты {}:{}–{}", st.0, st.1, en.1))
    } else {
        Some(format!("Аяты {}:{}–{}:{}", st.0, st.1, en.0, en.1))
    }
}

fn tafsir_view(ctx: Ctx, text: &str) -> AnyView {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut parts: Vec<AnyView> = Vec::new();
    let mut i = 0usize;
    let mut last = 0usize;
    while i < len {
        if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_digit()) {
            let mut j = i;
            while j < len && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j < len && bytes[j] == b':' {
                let mut k = j + 1;
                while k < len && bytes[k].is_ascii_digit() {
                    k += 1;
                }
                if k > j + 1 {
                    let surah: u16 = text[i..j].parse().unwrap_or(0);
                    let ayah: u16 = text[j + 1..k].parse().unwrap_or(0);
                    let bounded = k == len || !bytes[k].is_ascii_digit();
                    if (1..=114).contains(&surah) && (1..=286).contains(&ayah) && bounded {
                        if last < i {
                            parts.push(text[last..i].to_string().into_any());
                        }
                        let label = format!("{surah}:{ayah}");
                        let s = surah as u8;
                        parts.push(
                            view! {
                                <button
                                    class="tref"
                                    on:click=move |ev| {
                                        ev.stop_propagation();
                                        ctx.goto_ref(s, ayah);
                                    }
                                >
                                    {label}
                                </button>
                            }
                            .into_any(),
                        );
                        last = k;
                        i = k;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    if last < len {
        parts.push(text[last..].to_string().into_any());
    }
    if parts.is_empty() {
        parts.push(text.to_string().into_any());
    }
    parts.collect_view().into_any()
}

#[component]
pub fn Panel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let touch = RwSignal::new((0.0f64, 0.0f64));
    let on_down = move |ev: web_sys::PointerEvent| {
        touch.set((ev.client_x() as f64, ev.client_y() as f64));
    };
    let on_up = move |ev: web_sys::PointerEvent| {
        let (x, y) = touch.get_untracked();
        let dx = ev.client_x() as f64 - x;
        let dy = ev.client_y() as f64 - y;
        if dx > 64.0 && dy.abs() < 48.0 && !ctx.back_stack.get_untracked().is_empty() {
            ctx.back();
        }
    };
    view! {
        <aside
            class="panel"
            class:open=move || ctx.panel.get() && ctx.selected.get().is_some()
            on:pointerdown=on_down
            on:pointerup=on_up
        >
            <div class="panel-inner">
                {move || {
                    let Some((s, a)) = ctx.selected.get() else {
                        return None::<AnyView>;
                    };
                    let name = ctx.surah_name(s);
                    let bookmarked = ctx.bookmarks.get().contains(&(s, a));
                    let data = ctx.ayah_data.get();
                    Some(view! {
                        <header class="panel-head">
                            <div class="panel-title">
                                <div class="panel-key">{format!("Аят {s}:{a}")}</div>
                                <div class="panel-surah">{name}</div>
                            </div>
                            <div class="panel-actions">
                                <button
                                    class="ib"
                                    class:on=bookmarked
                                    aria-label="Закладка"
                                    aria-pressed=if bookmarked { "true" } else { "false" }
                                    title="Закладка (B)"
                                    on:click=move |_| ctx.toggle_bookmark(s, a)
                                >
                                    {icon("bookmark")}
                                </button>
                                <button
                                    class="ib"
                                    aria-label="Копировать"
                                    title="Копировать (C)"
                                    on:click=move |_| ctx.copy_selected()
                                >
                                    {icon("copy")}
                                </button>
                                <button
                                    class="ib"
                                    aria-label="Закрыть"
                                    title="Закрыть (Esc)"
                                    on:click=move |_| ctx.clear_selection()
                                >
                                    {icon("close")}
                                </button>
                            </div>
                        </header>

                        {move || {
                            let stack = ctx.back_stack.get();
                            if stack.is_empty() {
                                return None::<AnyView>;
                            }
                            let label = stack
                                .last()
                                .and_then(|n| n.selected)
                                .map(|(s, a)| format!("Вернуться к {s}:{a}"))
                                .unwrap_or_else(|| "Вернуться".into());
                            Some(
                                view! {
                                    <button
                                        class="back-row"
                                        title="Назад (Alt+←)"
                                        on:click=move |_| ctx.back()
                                    >
                                        {icon("left")}
                                        <span>{label}</span>
                                    </button>
                                }
                                .into_any(),
                            )
                        }}

                        {match data {
                            None => view! {
                                <div class="panel-body">
                                    <div class="sk sk-ar"></div>
                                    <div class="sk"></div>
                                    <div class="sk"></div>
                                    <div class="sk w60"></div>
                                </div>
                            }.into_any(),
                            Some(d) => {
                                let range = range_label(s, a, &d);
                                view! {
                                    <div class="panel-body">
                                        <div class="ayah-ar">{d.text.clone()}</div>
                                        <div class="src">
                                            <b>"Перевод"</b>
                                            <span>" · Э. Кулиев"</span>
                                        </div>
                                        <p class="translation">{d.translation.clone()}</p>
                                        <div class="panel-rule"></div>
                                        <div class="src">
                                            <b>"Тафсир"</b>
                                            <span>" · ас-Саади"</span>
                                            {range.map(|r| view! { <span class="range">{r}</span> })}
                                        </div>
                                        {match d.tafsir.clone() {
                                            Some(t) if !t.trim().is_empty() => {
                                                view! { <div class="tafsir">{tafsir_view(ctx, &t)}</div> }.into_any()
                                            }
                                            _ => view! {
                                                <div class="muted small">
                                                    "Для этого аята тафсир включён в соседний раздел."
                                                </div>
                                            }.into_any(),
                                        }}
                                    </div>
                                }.into_any()
                            }
                        }}
                    }.into_any())
                }}
            </div>
        </aside>
    }
}
