//! Сайдбар (ТЗ §6): оверлей поверх страницы, подчёркнутые табы,
//! моно-колонки номеров, клавиатурная навигация, нормализация поиска.

use std::rc::Rc;

use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Icon, IconName, VirtualListScrollHandle, v_virtual_list};
use gpui_kit::AnimationExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, App, Div, ScrollStrategy, Window, point, size, FontFeatures, rems,
};

use crate::app_view::Mushaf;
use crate::layers::Layer;
use crate::theme::{self, Tokens, R_CONTROL, S2, S3, S4};

pub use crate::theme::ROW2_H as ROW_H;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Surahs,
    Juz,
    Hizb,
    Marks,
}

impl Tab {
    pub fn from_index(ix: usize) -> Self {
        match ix {
            0 => Tab::Surahs,
            1 => Tab::Juz,
            2 => Tab::Hizb,
            _ => Tab::Marks,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Tab::Surahs => 0,
            Tab::Juz => 1,
            Tab::Hizb => 2,
            Tab::Marks => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tab::Surahs => "Суры",
            Tab::Juz => "Джузы",
            Tab::Hizb => "Хизбы",
            Tab::Marks => "Избранное",
        }
    }
}

#[derive(Clone)]
pub enum Row {
    Surah {
        id: u8,
        name: String,
        name_ar: String,
        ayahs: u16,
        page: u16,
    },
    Juz {
        n: u16,
        page: u16,
        label: String,
    },
    Hizb {
        n: u16,
        page: u16,
        label: String,
    },
    Mark {
        surah: u8,
        ayah: u16,
        page: u16,
    },
}

impl Row {
    fn page(&self) -> u16 {
        match self {
            Row::Surah { page, .. }
            | Row::Juz { page, .. }
            | Row::Hizb { page, .. }
            | Row::Mark { page, .. } => *page,
        }
    }

    fn mark(&self) -> Option<(u8, u16)> {
        match self {
            Row::Mark { surah, ayah, .. } => Some((*surah, *ayah)),
            _ => None,
        }
    }
}

/// Состояние сайдбара: позиция прокрутки запоминается по вкладкам (ТЗ §6).
pub struct State {
    pub tab: Tab,
    pub handle: gpui_kit::component::VirtualListScrollHandle,
    /// (страница при сохранении, смещение) — для каждой вкладки
    mem: [Option<(u16, f32)>; 4],
    pub filter_text: String,
    /// активная строка для клавиатуры
    pub active_row: usize,
    /// последовательность открытий (для перезапуска анимации)
    pub open_seq: usize,
    /// панель уже собрана после открытия (одна-shot позиция)
    pub applied_open: std::cell::Cell<bool>,
    /// последний удалённый аят (Ctrl+Z, ТЗ §6)
    pub last_removed: Option<(u8, u16)>,
}

impl State {
    pub fn new() -> Self {
        Self {
            tab: Tab::Surahs,
            handle: VirtualListScrollHandle::new(),
            mem: [None; 4],
            filter_text: String::new(),
            active_row: 0,
            open_seq: 0,
            applied_open: std::cell::Cell::new(false),
            last_removed: None,
        }
    }

    pub fn save_offset(&mut self, page: u16) {
        let y = f32::from(self.handle.offset().y);
        self.mem[self.tab.index()] = Some((page, y.max(0.)));
    }

    /// При открытии: та же страница — вернуть позицию, иначе — к текущей суре.
    fn restore_or_seek(&self, m: &Mushaf, rows: &[Row]) {
        match self.mem[self.tab.index()] {
            Some((saved_page, y)) if saved_page == m.page && !rows.is_empty() => {
                self.handle.set_offset(point(px(0.), px(y)));
            }
            _ => {
                if self.tab == Tab::Surahs {
                    if let Some(ix) = current_surah_row(m, rows) {
                        self.handle
                            .scroll_to_item(ix, ScrollStrategy::Center);
                    }
                }
            }
        }
    }
}

fn current_surah_row(m: &Mushaf, rows: &[Row]) -> Option<usize> {
    let sid = m.active_surah()?;
    rows.iter().position(|r| match r {
        Row::Surah { id, .. } => *id == sid,
        _ => false,
    })
}

/// Нормализация поиска (ТЗ §6): регистр, ё→е, арабские огласовки,
/// приставки «Аль-/Ан-/Ас-…».
pub fn normalize_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = if c == 'ё' || c == 'Ё' { 'е' } else { c };
        // арабские огласовки и татвиль — выкинуть
        if ('\u{064B}'..='\u{0652}').contains(&c) || c == '\u{0670}' || c == '\u{0640}' {
            continue;
        }
        out.extend(c.to_lowercase());
    }
    out
}

fn strip_article(s: &str) -> &str {
    for p in ["аль-", "ан-", "ас-", "ат-", "ад-", "ар-", "аз-", "аш-", "аль "] {
        if let Some(rest) = s.strip_prefix(p) {
            return strip_article(rest);
        }
    }
    s
}

fn matches(haystack_norm: &str, q_norm: &str) -> bool {
    if q_norm.is_empty() {
        return true;
    }
    let hay = normalize_query(haystack_norm);
    let hay = strip_article(&hay);
    let q = strip_article(q_norm);
    hay.contains(q)
}

pub fn rows_for(m: &Mushaf) -> Vec<Row> {
    let q = m.drawer.filter_text.trim().to_string();
    let qn = normalize_query(&q);
    match m.drawer.tab {
        Tab::Surahs => m
            .surahs
            .iter()
            .filter(|s| {
                qn.is_empty()
                    || matches(&s.name_ru, &qn)
                    || matches(&s.name_en, &qn)
                    || matches(&s.name_ar, &qn)
                    || s.id.to_string() == q
            })
            .map(|s| Row::Surah {
                id: s.id,
                name: s.name_ru.clone(),
                name_ar: s.name_ar.clone(),
                ayahs: s.verses_count,
                page: s.page_start,
            })
            .collect(),
        Tab::Juz => m
            .divisions
            .juz
            .iter()
            .filter(|d| qn.is_empty() || d.number.to_string() == q)
            .map(|d| Row::Juz {
                n: d.number,
                page: d.page,
                label: format!("сура «{}»", m.surah_name(d.surah)),
            })
            .collect(),
        Tab::Hizb => m
            .divisions
            .hizb
            .iter()
            .filter(|d| qn.is_empty() || d.number.to_string() == q)
            .map(|d| Row::Hizb {
                n: d.number,
                page: d.page,
                label: format!("сура «{}», аят {}", m.surah_name(d.surah), d.ayah),
            })
            .collect(),
        Tab::Marks => m
            .bookmarks
            .iter()
            .filter(|&&(s, _)| {
                qn.is_empty() || matches(&m.surah_name(s), &qn) || s.to_string() == q
            })
            .map(|&(s, a)| Row::Mark {
                surah: s,
                ayah: a,
                page: m.db.page_of_ayah(s, a).ok().flatten().unwrap_or(1),
            })
            .collect(),
    }
}

/// Оверлей сайдбара (ТЗ §6): scrim + панель слева, въезд 240ms.
pub fn render(mushaf: &mut Mushaf, window: &mut Window, cx: &mut gpui_kit::Context<Mushaf>, area: Div) -> Div {
    let _ = window;
    if !mushaf.layers.contains(Layer::Sidebar) {
        return area;
    }
    let t = Tokens::global(cx).clone();
    let avail = mushaf.avail(window);
    let w = 320f32.min(f32::from(avail.width) - 48.);
    let this = cx.entity();

    // первая сборка после открытия: позиция списка (ТЗ §6)
    let rows = {
        let rows = rows_for(mushaf);
        if !mushaf.drawer.applied_open.replace(true) {
            mushaf.drawer.restore_or_seek(mushaf, &rows);
            // активная строка — текущая сура
            if let Some(ix) = current_surah_row(mushaf, &rows) {
                mushaf.drawer.active_row = ix;
            }
        }
        rows
    };
    let open_seq = mushaf.drawer.open_seq;
    let active_row = mushaf.drawer.active_row.min(rows.len().saturating_sub(1));
    let tab_ix = mushaf.drawer.tab.index();
    let filter = mushaf.filter.clone();
    let handle = mushaf.drawer.handle.clone();

    // scrim: клик по нему закрывает один верхний слой (ТЗ §5)
    let scrim = div()
        .absolute()
        .inset_0()
        .bg(t.scrim)
        .on_mouse_down(
            gpui_kit::MouseButton::Left,
            cx.listener(|m, _: &gpui_kit::MouseDownEvent, _window, cx| {
                cx.stop_propagation();
                if m.layers.top() == Some(Layer::Sidebar) {
                    m.drawer.save_offset(m.page);
                    m.layers.close(Layer::Sidebar);
                    cx.notify();
                }
            }),
        );

    let empty_state = {
        let q = mushaf.drawer.filter_text.trim().to_string();
        if q.is_empty() {
            if mushaf.drawer.tab == Tab::Marks {
                "Пока пусто. Выберите аят и нажмите F.".to_string()
            } else {
                String::new()
            }
        } else {
            format!("Ничего не найдено по «{q}»")
        }
    };
    let panel_inner = panel(
        this.clone(),
        rows,
        active_row,
        tab_ix,
        filter,
        handle,
        empty_state,
        cx,
    );
    let panel = div()
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .w(px(w))
        .bg(t.chrome)
        .border_r_1()
        .border_color(t.border)
        .shadow(t.shadow_pop.clone())
        .key_context("MushafSidebar")
        .on_mouse_down(
            gpui_kit::MouseButton::Left,
            |_: &gpui_kit::MouseDownEvent, _: &mut Window, cx: &mut App| {
                cx.stop_propagation();
            },
        )
        .with_animation(
            ("drawer-slide", open_seq),
            gpui_kit::Animation::new(theme::T_SLOW)
                .with_easing(gpui_kit::ease_out_quint()),
            move |el, delta| {
                let x = -w * (1. - delta);
                el.left(px(x)).opacity(delta.max(0.05))
            },
        )
        .child(panel_inner);

    area.child(scrim).child(panel)
}

/// Панель: поле поиска, табы, список, футер (ТЗ §6).
/// Панель: поле поиска, табы, список, футер (ТЗ §6).
#[allow(clippy::too_many_arguments)]
fn panel(
    this: gpui_kit::Entity<Mushaf>,
    rows: Vec<Row>,
    _active_row: usize,
    tab_ix: usize,
    filter: gpui_kit::Entity<gpui_kit::component::input::InputState>,
    handle: VirtualListScrollHandle,
    empty_state: String,
    cx: &mut gpui_kit::Context<Mushaf>,
) -> impl IntoElement {
    let t = Tokens::global(cx).clone();
    let list = this.clone();

    let sizes = Rc::new(
        rows.iter()
            .map(|_| size(px(320.), px(ROW_H)))
            .collect::<Vec<_>>(),
    );

    let tabs = h_flex()
        .gap(S4)
        .px(S3)
        .id("drawer-tabs")
        .on_mouse_down(
            gpui_kit::MouseButton::Left,
            |_: &gpui_kit::MouseDownEvent, _: &mut Window, cx: &mut App| {
                cx.stop_propagation();
            },
        )
        .children(
            [Tab::Surahs, Tab::Juz, Tab::Hizb, Tab::Marks].map(|tb| {
                let active = tb.index() == tab_ix;
                let this2 = this.clone();
                div()
                    .id(("tab", tb.index()))
                    .py(S2)
                    .text_size(px(13.))
                    .text_color(if active { t.text } else { t.text2 })
                    .when(active, |el| {
                        el.border_b_2().border_color(t.accent)
                    })
                    .hover(move |el| el.cursor_pointer())
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
                        move |_: &gpui_kit::MouseDownEvent,
                              _window: &mut Window,
                              cx: &mut App| {
                            cx.stop_propagation();
                            this2.update(cx, |m, cx| {
                                m.drawer.save_offset(m.page);
                                m.drawer.tab = tb;
                                m.drawer.active_row = 0;
                                cx.notify();
                            });
                        },
                    )
                    .child(tb.label())
            }),
        );

    let list_el: gpui_kit::AnyElement = if rows.is_empty() {
        let text = if empty_state.is_empty() {
            "Ничего не найдено".to_string()
        } else {
            empty_state.clone()
        };
        v_flex()
            .flex_1()
            .items_center()
            .justify_center()
            .child(Label::new(text).text_size(px(13.)).text_color(t.text2))
            .into_any_element()
    } else {
        v_virtual_list(
            list.clone(),
            "drawer-list",
            sizes,
            move |m, range, _window, cx| {
                range
                    .map(|ix| {
                        let row = &rows[ix];
                        let active = ix == m.drawer.active_row;
                        let current = is_current(m, ix, &rows);
                        row_el(list.clone(), ix, row, active, current, cx)
                    })
                    .collect()
            },
        )
        .track_scroll(&handle)
        .flex_1()
        .into_any_element()
    };

    let footer = h_flex()
        .items_center()
        .justify_between()
        .px(S3)
        .py(S2)
        .border_t_1()
        .border_color(t.border)
        .child(
            Label::new("Mushaf")
                .text_size(px(12.))
                .text_color(t.text3)
                .font_family("JetBrains Mono"),
        )
        .child(crate::ui::icon_btn(
            "drawer-theme",
            if t.dark {
                IconName::Moon
            } else {
                IconName::Sun
            },
            "Тема · T",
            cx.listener(|m, _: &gpui_kit::ClickEvent, _window, cx| {
                let dark = !Tokens::global(cx).dark;
                crate::theme::set_dark(cx, dark);
                m.dms_dark = dark;
                m.save();
                cx.notify();
            }),
            cx,
        ));

    v_flex()
        .size_full()
        .gap(S3)
        .pt(S3)
        .px(S3)
        .child(
            div()
                .id("drawer-search")
                .h(px(32.))
                .rounded(R_CONTROL)
                .child(Input::new(&filter)),
        )
        .child(tabs)
        .child(list_el)
        .child(footer)
}

fn is_current(m: &Mushaf, ix: usize, rows: &[Row]) -> bool {
    let pg = rows[ix].page();
    let next = rows.get(ix + 1).map(|r| r.page()).unwrap_or(605);
    m.page >= pg && m.page < next
}

#[allow(clippy::too_many_arguments)]
fn row_el(
    list: gpui_kit::Entity<Mushaf>,
    ix: usize,
    row: &Row,
    active: bool,
    current: bool,
    cx: &mut gpui_kit::Context<Mushaf>,
) -> impl IntoElement {
    let t = Tokens::global(cx).clone();
    let page = row.page();
    let mark = row.mark();
    let hover = t.hover;
    let active_c = t.active;
    let accent_bg = t.accent_bg;
    let text = t.text;
    let text2 = t.text2;
    let text3 = t.text3;
    let accent = t.accent;

    let (num, name, name_ar, sub, is_mark) = match row {
        Row::Surah { id, name, name_ar, ayahs, .. } => (
            Some(id.to_string()),
            name.clone(),
            Some(name_ar.clone()),
            format!("{ayahs} аятов"),
            false,
        ),
        Row::Juz { n, label, .. } => (Some(n.to_string()), format!("Джуз {n}"), None, label.clone(), false),
        Row::Hizb { n, label, .. } => (Some(n.to_string()), format!("Хизб {n}"), None, label.clone(), false),
        Row::Mark { surah, ayah, .. } => (
            None,
            format!("«{}»", list.read(cx).surah_name(*surah)),
            None,
            format!("Сура {surah}, аят {ayah}"),
            true,
        ),
    };

    div()
        .id(("row", ix))
        .h(px(ROW_H))
        .px(S2)
        .mb(px(1.))
        .flex_col()
        .justify_center()
        .gap(px(2.))
        .rounded(R_CONTROL)
        .when(current, |el| {
            el.bg(accent_bg).border_1().border_color(accent.opacity(0.4))
        })
        .when(active && !current, |el| el.bg(active_c))
        .hover(move |el| el.bg(hover))
        .on_mouse_down(
            gpui_kit::MouseButton::Left,
            cx.listener(move |m, _: &gpui_kit::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                m.drawer.save_offset(m.page);
                m.go_page(page, cx);
                if let Some(k) = mark {
                    // избранное: подсветить аят, окно не открывается само (ТЗ §7)
                    m.highlight_ayah(k, cx);
                } else {
                    m.close_drawer(window, cx);
                }
            }),
        )
        .on_hover(cx.listener(move |m, hovered: &bool, _, cx| {
            if *hovered && m.drawer.active_row != ix {
                m.drawer.active_row = ix;
                cx.notify();
            }
        }))
        .child(
            h_flex()
                .gap(S2)
                .items_baseline()
                .child(
                    div()
                        .w(px(28.))
                        .text_size(px(12.))
                        .text_color(text3)
                        .font_family("JetBrains Mono")
                        .font_features(mono_features())
                        .child(num.unwrap_or_default()),
                )
                .child(
                    Label::new(name)
                        .text_size(px(14.))
                        .text_color(if current { accent } else { text }),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .justify_end()
                        .when_some(name_ar, |el, ar| {
                            el.child(
                                Label::new(ar)
                                    .text_size(rems(1.0))
                                    .font_family("Amiri Quran")
                                    .text_color(text2),
                            )
                        })
                        .when(is_mark, |el| {
                            el.child(Icon::new(IconName::StarFill).size_3().text_color(accent))
                        }),
                ),
        )
        .child(
            h_flex()
                .justify_between()
                .pl(px(28. + 8.))
                .child(Label::new(sub).text_size(px(12.)).text_color(text2))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(text3)
                        .font_family("JetBrains Mono")
                        .font_features(mono_features())
                        .child(format!("стр. {page}")),
                ),
        )
}

pub fn mono_features() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}
