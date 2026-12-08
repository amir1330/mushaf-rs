use crate::icons::icon;
use crate::state::{Ctx, Theme};
use leptos::prelude::*;

#[component]
pub fn Settings() -> impl IntoView {
    let ctx = expect_context::<Ctx>();

    let theme_btn = move |t: Theme| {
        view! {
            <button
                class="seg-btn"
                class:on=move || ctx.theme.get() == t
                on:click=move |_| ctx.theme.set(t)
            >
                {t.label()}
            </button>
        }
    };

    view! {
        <>
            <div
                class="pop-scrim"
                class:show=move || ctx.settings.get()
                on:click=move |_| ctx.settings.set(false)
            ></div>
            <div class="popover" class:show=move || ctx.settings.get()>
                <div class="pop-head">
                    <span>"Вид"</span>
                    <button
                        class="ib"
                        aria-label="Закрыть"
                        on:click=move |_| ctx.settings.set(false)
                    >
                        {icon("close")}
                    </button>
                </div>

                <div class="pop-label">
                    <span>"Размер страницы"</span>
                    <span class="pop-val">
                        {move || format!("{:.0}%", ctx.scale.get() * 100.0)}
                    </span>
                </div>
                <input
                    class="range"
                    type="range"
                    min="0.80"
                    max="1.30"
                    step="0.02"
                    prop:value=move || format!("{:.2}", ctx.scale.get())
                    on:input=move |ev| {
                        if let Ok(v) = leptos::prelude::event_target_value(&ev).parse::<f64>() {
                            ctx.scale.set(v);
                        }
                    }
                />

                <div class="pop-label">
                    <span>"Размер перевода"</span>
                    <span class="pop-val">{move || format!("{:.0}", ctx.tr_size.get())}</span>
                </div>
                <input
                    class="range"
                    type="range"
                    min="14"
                    max="22"
                    step="1"
                    prop:value=move || format!("{:.0}", ctx.tr_size.get())
                    on:input=move |ev| {
                        if let Ok(v) = leptos::prelude::event_target_value(&ev).parse::<f64>() {
                            ctx.tr_size.set(v);
                        }
                    }
                />

                <div class="pop-label">
                    <span>"Страницы"</span>
                    <span class="pop-val">
                        {move || if ctx.spread.get() { "разворот" } else { "одна" }}
                    </span>
                </div>
                <div class="seg">
                    <button
                        class="seg-btn"
                        class:on=move || !ctx.spread.get()
                        on:click=move |_| ctx.spread.set(false)
                    >
                        "Одна"
                    </button>
                    <button
                        class="seg-btn"
                        class:on=move || ctx.spread.get()
                        on:click=move |_| ctx.spread.set(true)
                    >
                        "Разворот"
                    </button>
                </div>

                <div class="pop-label">
                    <span>"Тема"</span>
                </div>
                <div class="seg">
                    {theme_btn(Theme::System)}
                    {theme_btn(Theme::Light)}
                    {theme_btn(Theme::Dark)}
                </div>

                <div class="pop-foot">
                    <span>"Ctrl+K — поиск и переход"</span>
                    <span>"J K — аяты · M — режим"</span>
                </div>
            </div>
        </>
    }
}
