use crate::icons::icon;
use crate::state::{Ctx, DrawerTab};
use leptos::prelude::*;
use quran_model::Division;

fn division_label(ctx: Ctx, kind: DrawerTab, d: &Division) -> String {
    let name = ctx
        .surahs
        .get_untracked()
        .iter()
        .find(|s| s.id == d.surah)
        .map(|s| s.name_ru.clone())
        .unwrap_or_default();
    let prefix = if kind == DrawerTab::Juz {
        "Джуз"
    } else {
        "Хизб"
    };
    if name.is_empty() {
        format!("{prefix} {} · {}:{}", d.number, d.surah, d.ayah)
    } else {
        format!("{prefix} {} · {name}", d.number)
    }
}

#[component]
pub fn Drawer() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let filter = ctx.drawer_filter;
    let tab = ctx.drawer_tab;

    let current_juz = move || {
        let p = ctx.page.get();
        let right = ctx.page_data.get();
        let left = ctx.page_data2.get();
        if right.as_ref().map(|d| d.page) == Some(p) {
            right.as_ref().map(|d| d.juz)
        } else if left.as_ref().map(|d| d.page) == Some(p) {
            left.as_ref().map(|d| d.juz)
        } else {
            right.as_ref().map(|d| d.juz)
        }
    };
    let current_hizb = move || {
        let p = ctx.page.get();
        let right = ctx.page_data.get();
        let left = ctx.page_data2.get();
        if right.as_ref().map(|d| d.page) == Some(p) {
            right.as_ref().map(|d| d.hizb)
        } else if left.as_ref().map(|d| d.page) == Some(p) {
            left.as_ref().map(|d| d.hizb)
        } else {
            right.as_ref().map(|d| d.hizb)
        }
    };

    let rows = move || {
        let q = filter.get().trim().to_lowercase();
        match tab.get() {
            DrawerTab::Surahs => {
                let current = if ctx.mode.get() == crate::state::Mode::Reading {
                    Some(ctx.read_surah.get())
                } else {
                    ctx.selected.get().map(|x| x.0).or_else(|| {
                        ctx.page_data
                            .get()
                            .and_then(|p| p.surahs.first().map(|s| s.id))
                    })
                };
                ctx.surahs
                    .get()
                    .into_iter()
                    .filter(|s| {
                        q.is_empty()
                            || s.name_ru.to_lowercase().contains(&q)
                            || s.name_en.to_lowercase().contains(&q)
                            || s.meaning_ru.to_lowercase().contains(&q)
                            || s.id.to_string() == q
                    })
                    .map(|s| {
                        let id = s.id;
                        view! {
                            <button
                                class="srow"
                                class:cur=current == Some(id)
                                on:click=move |_| ctx.open_surah(id)
                            >
                                <span class="snum">{format!("{id:02}")}</span>
                                <span class="sname">{s.name_ru.clone()}</span>
                                <span class="spage">{s.page_start}</span>
                            </button>
                        }
                    })
                    .collect_view()
                    .into_any()
            }
            DrawerTab::Juz | DrawerTab::Hizb => {
                let kind = tab.get();
                let list = ctx.divisions.get();
                let items: Vec<Division> = match (kind, list) {
                    (DrawerTab::Juz, Some(d)) => d.juz,
                    (DrawerTab::Hizb, Some(d)) => d.hizb,
                    _ => Vec::new(),
                };
                let current = if kind == DrawerTab::Juz {
                    current_juz()
                } else {
                    current_hizb()
                };
                items
                    .into_iter()
                    .filter(|d| {
                        q.is_empty()
                            || d.number.to_string() == q
                            || division_label(ctx, kind, d).to_lowercase().contains(&q)
                    })
                    .map(|d| {
                        let page = d.page;
                        let label = division_label(ctx, kind, &d);
                        let num = d.number;
                        view! {
                            <button
                                class="srow"
                                class:cur=current == Some(num as u8)
                                on:click=move |_| ctx.goto_page(page)
                            >
                                <span class="snum">{format!("{num:02}")}</span>
                                <span class="sname">{label}</span>
                                <span class="spage">{page}</span>
                            </button>
                        }
                    })
                    .collect_view()
                    .into_any()
            }
        }
    };

    let tab_btn = move |which: DrawerTab, label: &'static str| {
        view! {
            <button
                class="dtab"
                class:on=move || tab.get() == which
                on:click=move |_| tab.set(which)
            >
                {label}
            </button>
        }
    };

    view! {
        <>
            <div
                class="scrim"
                class:show=move || ctx.drawer.get()
                on:click=move |_| ctx.drawer.set(false)
            ></div>
            <aside class="drawer" class:open=move || ctx.drawer.get()>
                <div class="drawer-head">
                    <span>"Навигация"</span>
                    <button
                        class="ib"
                        aria-label="Закрыть"
                        on:click=move |_| ctx.drawer.set(false)
                    >
                        {icon("close")}
                    </button>
                </div>
                <div class="dtabs">
                    {tab_btn(DrawerTab::Surahs, "Суры")}
                    {tab_btn(DrawerTab::Juz, "Джузы")}
                    {tab_btn(DrawerTab::Hizb, "Хизбы")}
                </div>
                <input
                    class="filter"
                    type="text"
                    placeholder="Фильтр"
                    prop:value=move || filter.get()
                    on:input=move |ev| {
                        filter.set(leptos::prelude::event_target_value(&ev));
                    }
                />
                <div class="surahs">{rows}</div>
                <div class="drawer-foot">
                    "Мусхаф Медины · перевод Э. Кулиева · тафсир ас-Саади"
                </div>
            </aside>
        </>
    }
}
