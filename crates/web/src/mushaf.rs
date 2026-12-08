use crate::icons::icon;
use crate::state::Ctx;
use leptos::prelude::*;
use quran_model::{PageData, Segment};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

fn in_range(ctx: Ctx, surah: u8, ayah: u16) -> bool {
    if !ctx.panel.get() {
        return false;
    }
    let Some(d) = ctx.ayah_data.get() else {
        return false;
    };
    let (Some(st), Some(en)) = (d.tafsir_start, d.tafsir_end) else {
        return false;
    };
    (surah, ayah) >= st && (surah, ayah) <= en
}

fn preload(page: u16) {
    if !(1..=604).contains(&page) {
        return;
    }
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Ok(img) = doc.create_element("img") else {
        return;
    };
    let Ok(img) = img.dyn_into::<web_sys::HtmlImageElement>() else {
        return;
    };
    img.set_src(&format!("/pages/{page:03}.webp?v=2"));
}

fn clear_hover() {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Ok(nodes) = doc.query_selector_all(".ayah-seg.hov") else {
        return;
    };
    for i in 0..nodes.length() {
        if let Some(el) = nodes
            .item(i)
            .and_then(|n| n.dyn_into::<web_sys::Element>().ok())
        {
            let _ = el.class_list().remove_1("hov");
        }
    }
}

/// Hover is resolved per ayah, not per segment: an ayah that wraps over
/// several lines lights up on all of them at once.
fn hover_ayah(surah: &str, ayah: &str) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    clear_hover();
    let Ok(nodes) =
        doc.query_selector_all(&format!(".ayah-seg[data-s=\"{surah}\"][data-a=\"{ayah}\"]"))
    else {
        return;
    };
    for i in 0..nodes.length() {
        if let Some(el) = nodes
            .item(i)
            .and_then(|n| n.dyn_into::<web_sys::Element>().ok())
        {
            let _ = el.class_list().add_1("hov");
        }
    }
}

fn segment_style(s: &Segment) -> String {
    format!(
        "left:{:.4}%;top:{:.4}%;width:{:.4}%;height:{:.4}%",
        s.x0 * 100.0,
        s.y0 * 100.0,
        (s.x1 - s.x0) * 100.0,
        (s.y1 - s.y0) * 100.0
    )
}

#[component]
pub fn Mushaf() -> impl IntoView {
    let ctx = expect_context::<Ctx>();

    Effect::new(move |_| {
        let p = ctx.page.get();
        let spread = ctx.spread.get();
        preload(p.saturating_sub(1));
        preload(p + 1);
        if spread {
            preload(p.saturating_sub(2));
            preload(p + 2);
        }
    });

    // Keep the selected ayah on screen after page jumps and J/K.
    Effect::new(move |_| {
        let sel = ctx.selected.get();
        let _page = ctx.page_data.get();
        let Some((s, a)) = sel else {
            return;
        };
        spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(110).await;
            let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
                return;
            };
            let Ok(nodes) =
                doc.query_selector_all(&format!(".ayah-seg.sel[data-s=\"{s}\"][data-a=\"{a}\"]"))
            else {
                return;
            };
            let mut first: Option<web_sys::Element> = None;
            let mut top = f64::INFINITY;
            let mut bottom = f64::NEG_INFINITY;
            for i in 0..nodes.length() {
                if let Some(node) = nodes.item(i) {
                    if let Ok(el) = node.dyn_into::<web_sys::Element>() {
                        let r = el.get_bounding_client_rect();
                        top = top.min(r.top());
                        bottom = bottom.max(r.bottom());
                        if first.is_none() {
                            first = Some(el);
                        }
                    }
                }
            }
            let Some(first) = first else {
                return;
            };
            let win_h = web_sys::window()
                .and_then(|w| w.inner_height().ok())
                .and_then(|v| v.as_f64())
                .unwrap_or(800.0);
            if top < 62.0 || bottom > win_h - 22.0 {
                let opts = web_sys::ScrollIntoViewOptions::new();
                opts.set_behavior(web_sys::ScrollBehavior::Smooth);
                opts.set_block(web_sys::ScrollLogicalPosition::Start);
                first.scroll_into_view_with_scroll_into_view_options(&opts);
            }
        });
    });

    let stage_click = move |_ev: web_sys::MouseEvent| {
        if js_sys::Date::now() - ctx.swipe_at.get_untracked() < 350.0 {
            return;
        }
        if ctx.selected.get_untracked().is_some() {
            ctx.clear_selection();
        } else {
            ctx.poke();
        }
    };

    let pointer = RwSignal::new((0.0f64, 0.0f64, 0.0f64));
    let on_down = move |ev: web_sys::PointerEvent| {
        pointer.set((
            ev.client_x() as f64,
            ev.client_y() as f64,
            js_sys::Date::now(),
        ));
    };
    let on_up = move |ev: web_sys::PointerEvent| {
        let (x, y, t) = pointer.get_untracked();
        let dx = ev.client_x() as f64 - x;
        let dy = ev.client_y() as f64 - y;
        if js_sys::Date::now() - t < 900.0 && dx.abs() > 72.0 && dy.abs() < 64.0 {
            ctx.swipe_at.set(js_sys::Date::now());
            if dx < 0.0 {
                ctx.next_page();
            } else {
                ctx.prev_page();
            }
        }
    };

    view! {
        <div class="stage mushaf-stage" on:click=stage_click on:pointerdown=on_down on:pointerup=on_up>
            <button
                class="edge l"
                aria-label="Следующая страница"
                title="Следующая страница (←)"
                on:click=move |ev| {
                    ev.stop_propagation();
                    ctx.next_page();
                }
            >
                {icon("left")}
            </button>
            <button
                class="edge r"
                aria-label="Предыдущая страница"
                title="Предыдущая страница (→)"
                on:click=move |ev| {
                    ev.stop_propagation();
                    ctx.prev_page();
                }
            >
                {icon("right")}
            </button>

            {move || {
                let scale = ctx.scale.get();
                let style = format!("--page-scale:{scale}");
                match (ctx.page_data.get(), ctx.spread.get(), ctx.page_data2.get()) {
                    (Some(right), true, Some(left)) => view! {
                        <div class="mushaf spread" style=style>
                            <PageBody data=left />
                            <PageBody data=right />
                        </div>
                    }
                    .into_any(),
                    (Some(data), _, _) => view! {
                        <div class="mushaf" style=style>
                            <PageBody data=data />
                        </div>
                    }
                    .into_any(),
                    _ => view! {
                        <div class="mushaf" style=style>
                            <div class="page-frame">
                                <div class="page skeleton-page"></div>
                            </div>
                        </div>
                    }
                    .into_any(),
                }
            }}

            <div class="pager" class:show=move || ctx.chrome.get() && !ctx.hint.get()>
                <button
                    class="pg-btn"
                    aria-label="Предыдущая страница"
                    on:click=move |ev| {
                        ev.stop_propagation();
                        ctx.prev_page();
                    }
                >
                    {icon("right")}
                </button>
                <span class="pg-label">
                    {move || {
                        let a = ctx.page_data.get().map(|d| d.page).unwrap_or(ctx.page.get());
                        match ctx.page_data2.get() {
                            Some(b) if ctx.spread.get() => {
                                format!("{}–{} / {}", a, b.page, ctx.total_pages.get())
                            }
                            _ => format!("{} / {}", a, ctx.total_pages.get()),
                        }
                    }}
                </span>
                <button
                    class="pg-btn"
                    aria-label="Следующая страница"
                    on:click=move |ev| {
                        ev.stop_propagation();
                        ctx.next_page();
                    }
                >
                    {icon("left")}
                </button>
            </div>
        </div>
    }
}

#[component]
fn PageBody(data: PageData) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let page = data.page;
    let segments = data
        .segments
        .iter()
        .map(|seg| {
            let s = seg.surah;
            let a = seg.ayah;
            let style = segment_style(seg);
            let (style, surah, ayah) = (style, s, a);
            view! {
                <button
                    class="ayah-seg"
                    data-s=s.to_string()
                    data-a=a.to_string()
                    style=style
                    aria-label=format!("Аят {s}:{a}")
                    class:sel=move || ctx.selected.get() == Some((surah, ayah))
                    class:rng=move || in_range(ctx, surah, ayah)
                    on:click=move |ev| {
                        ev.stop_propagation();
                        if js_sys::Date::now() - ctx.swipe_at.get_untracked() < 350.0 {
                            return;
                        }
                        clear_hover();
                        ctx.page.set(page);
                        ctx.select(s, a);
                    }
                ></button>
            }
        })
        .collect_view();

    let hover = move |ev: web_sys::MouseEvent| {
        let target = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
        let Some(target) = target else {
            return;
        };
        match target
            .closest(".ayah-seg")
            .ok()
            .flatten()
            .and_then(|seg| Some((seg.get_attribute("data-s")?, seg.get_attribute("data-a")?)))
        {
            Some((s, a)) => hover_ayah(&s, &a),
            None => clear_hover(),
        }
    };
    let unhover = move |_ev: web_sys::MouseEvent| clear_hover();

    view! {
        <div class="page-frame">
            <div class="page" on:mouseover=hover on:mouseout=unhover>
                <img
                    class="sheet"
                    src=format!("/pages/{page:03}.webp?v=2")
                    alt=format!("Страница {page} мусхафа Медины")
                    draggable="false"
                />
                {segments}
            </div>
        </div>
    }
}
