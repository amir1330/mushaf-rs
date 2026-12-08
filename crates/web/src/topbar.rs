use crate::icons::icon;
use crate::state::Ctx;
use leptos::prelude::*;

#[component]
pub fn TopBar() -> impl IntoView {
    let ctx = expect_context::<Ctx>();

    let crumb = move || {
        let Some(data) = ctx.page_data.get() else {
            return ("Коран".to_string(), String::new());
        };
        let mut pages = vec![data.page];
        let mut ids: Vec<u8> = data.surahs.iter().map(|s| s.id).collect();
        if let Some(second) = ctx.page_data2.get() {
            pages.push(second.page);
            for s in second.surahs {
                ids.push(s.id);
            }
        }
        ids.sort_unstable();
        ids.dedup();
        let surahs = ctx.surahs.get();
        let mut names: Vec<String> = ids
            .iter()
            .filter_map(|id| {
                surahs
                    .iter()
                    .find(|x| x.id == *id)
                    .map(|x| x.name_ru.clone())
            })
            .collect();
        names.dedup();
        let title = match names.len() {
            0 => "Коран".to_string(),
            1 => names[0].clone(),
            n => format!("{} — {}", names[0], names[n - 1]),
        };
        pages.sort_unstable();
        let label = if pages.len() > 1 {
            format!("стр. {}–{}", pages[0], pages[1])
        } else {
            format!("стр. {}", pages[0])
        };
        (title, label)
    };

    view! {
        <header class="topbar">
            <button class="crumb" on:click=move |_| ctx.open_palette()>
                <b>{move || crumb().0}</b>
                <span class="crumb-dot">"·"</span>
                <span>{move || crumb().1}</span>
            </button>
            <span class="grow"></span>
            <button
                class="ib top-ib menu-ib"
                aria-label="Список сур"
                title="Список сур (Ctrl+\\)"
                on:click=move |_| ctx.drawer.set(true)
            >
                {icon("sidebar")}
            </button>
            <button
                class="ib top-ib"
                class:on=move || ctx.settings.get()
                aria-label="Вид"
                title="Вид"
                on:click=move |_| {
                    let v = ctx.settings.get_untracked();
                    ctx.settings.set(!v);
                }
            >
                {icon("sliders")}
            </button>
        </header>
    }
}
