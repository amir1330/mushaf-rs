use crate::state::Ctx;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

#[component]
pub fn Reading() -> impl IntoView {
    let ctx = expect_context::<Ctx>();

    Effect::new(move |_| {
        let sel = ctx.selected.get();
        let view = ctx.surah_view.get();
        let Some(((s, a), view)) = sel.zip(view) else {
            return;
        };
        if view.surah.id != s {
            return;
        }
        wasm_bindgen_futures::spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(140).await;
            let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
                return;
            };
            let Ok(Some(el)) = doc.query_selector(&format!("[data-key=\"{s}:{a}\"]")) else {
                return;
            };
            if let Ok(el) = el.dyn_into::<web_sys::HtmlElement>() {
                let opts = web_sys::ScrollIntoViewOptions::new();
                opts.set_behavior(web_sys::ScrollBehavior::Smooth);
                opts.set_block(web_sys::ScrollLogicalPosition::Center);
                el.scroll_into_view_with_scroll_into_view_options(&opts);
            }
        });
    });

    view! {
        <div class="stage reading-stage">
            {move || {
                if ctx.mode.get() != crate::state::Mode::Reading {
                    return ().into_any();
                }
                match ctx.surah_view.get() {
                    None => view! { <div class="reading"><div class="reading-sk">"…"</div></div> }.into_any(),
                    Some(view) => {
                        let surah = view.surah.clone();
                        let verses = view
                            .verses
                            .iter()
                            .map(|v| {
                                let s = v.surah;
                                let a = v.ayah;
                                let text = v.text.clone();
                                let tr = v.translation.clone();
                                let page = v.page;
                                view! {
                                    <article
                                        class="verse"
                                        data-key=format!("{s}:{a}")
                                        class:sel=move || ctx.selected.get() == Some((s, a))
                                        on:click=move |ev| {
                                            ev.stop_propagation();
                                            ctx.select(s, a);
                                            ctx.page.set(page);
                                        }
                                    >
                                        <div class="vnum">{format!("{s}:{a}")}</div>
                                        <div class="var">{text}</div>
                                        <div class="vtr">{tr}</div>
                                    </article>
                                }
                            })
                            .collect_view();
                        view! {
                            <div class="reading">
                                <header class="surah-head">
                                    <div class="surah-ar">{surah.name_ar.clone()}</div>
                                    <div class="surah-ru">{surah.name_ru.clone()}</div>
                                    <div class="surah-meta">
                                        {surah.meaning_ru.clone()}
                                        " · "
                                        {format!("{} аятов", surah.verses_count)}
                                        " · "
                                        {if surah.revelation == "makkah" { "Мекка" } else { "Медина" }}
                                    </div>
                                </header>
                                {if surah.bismillah_pre && surah.id != 1 {
                                    view! {
                                        <div class="reading-basmala">
                                            "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ"
                                        </div>
                                    }.into_any()
                                } else {
                                    ().into_any()
                                }}
                                {verses}
                            </div>
                        }
                        .into_any()
                    }
                }
            }}
        </div>
    }
}
