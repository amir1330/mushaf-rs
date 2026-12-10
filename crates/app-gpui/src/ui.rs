//! Мелкие UI-элементы по ТЗ: иконка-кнопка 28×28 с тултипом,
//! кнопка действия с плашкой клавиши, window controls.

use gpui_kit::component::button::ButtonVariants;

use gpui_kit::component::button::Button;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::{div, App, ClickEvent, Context, Window};

use crate::theme::{self, Tokens, CONTROL_H, S2};

/// Иконка-кнопка: зона 28×28, иконка 16 (ТЗ §2), ghost, тултип.
pub fn icon_btn<M: 'static>(
    id: &'static str,
    icon: IconName,
    tooltip: &str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    _cx: &mut Context<M>,
) -> Button {
    Button::new(id)
        .ghost()
        .icon(Icon::new(icon).size_4())
        .tooltip(tooltip)
        .on_click(on_click)
}

/// Кнопка окна (minimize / maximize / close): 28×28, ghost (ТЗ §3).
pub fn win_btn(
    id: &'static str,
    icon: IconName,
    cx: &App,
) -> impl IntoElement {
    let t = Tokens::global(cx);
    let hover = t.hover;
    let text2 = t.text2;
    div()
        .id(id)
        .w(CONTROL_H)
        .h(CONTROL_H)
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::R_CONTROL)
        .hover(move |el| el.bg(hover))
        .on_mouse_down(
            gpui_kit::MouseButton::Left,
            move |ev: &gpui_kit::MouseDownEvent, window: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                match id {
                    "win-min" => window.minimize_window(),
                    "win-max" => window.zoom_window(),
                    "win-close" => window.remove_window(),
                    _ => {}
                }
                let _ = ev;
            },
        )
        .child(Icon::new(icon).size_3p5().text_color(text2))
}

/// Кнопки окна: только закрытие (минимум хрома — Linear).
pub fn window_controls<M: 'static>(cx: &mut Context<M>) -> impl IntoElement {
    h_flex().gap(S2).child(win_btn("win-close", IconName::Close, cx))
}

/// Плашка клавиши (kbd) для тултипов и подписей.
pub fn kbd_badge(key: &str, cx: &App) -> impl IntoElement {
    let t = Tokens::global(cx);
    div()
        .px(gpui_kit::px(4.))
        .py(gpui_kit::px(1.))
        .rounded(gpui_kit::px(4.))
        .border_1()
        .border_color(t.border)
        .text_size(gpui_kit::px(11.))
        .text_color(t.text2)
        .font_family("JetBrains Mono")
        .child(key.to_string())
}
