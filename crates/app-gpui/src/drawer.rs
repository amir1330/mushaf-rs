//! Левый сайдбар: Суры / Джузы / Хизбы / Избранное — Sheet поверх страницы,
//! позиция прокрутки запоминается на каждой вкладке.

use std::{cell::Cell, rc::Rc};

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::tab::{Tab as TabEl, TabBar};
use gpui_kit::component::{
    h_flex, v_flex, ActiveTheme, Icon, IconName, Placement, VirtualListScrollHandle,
    WindowExt, v_virtual_list,
};
use gpui_kit::{
    prelude::*, px, div, App, Focusable as _, ScrollStrategy, Window, point, size,
};

use crate::app_view::Mushaf;
use crate::app_view::tnum;

pub const ROW_H: f32 = 44.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Surahs,
    Juz,
    Hizb,
    Marks,
}

impl Tab {
    fn from_index(ix: usize) -> Self {
        match ix {
            0 => Tab::Surahs,
            1 => Tab::Juz,
            2 => Tab::Hizb,
            _ => Tab::Marks,
        }
    }

    fn index(self) -> usize {
        match self {
            Tab::Surahs => 0,
            Tab::Juz => 1,
            Tab::Hizb => 2,
            Tab::Marks => 3,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Tab::Surahs => "Суры",
            Tab::Juz => "Джузы",
            Tab::Hizb => "Хизбы",
            Tab::Marks => "Избранное",
        }
    }
}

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
        label: String,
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

    fn title(&self) -> String {
        match self {
            Row::Surah { id, name, .. } => format!("{id}. {name}"),
            Row::Juz { n, .. } => format!("Джуз {n}"),
            Row::Hizb { n, .. } => format!("Хизб {n}"),
            Row::Mark { label, .. } => label.clone(),
        }
    }

    fn sub(&self) -> String {
        match self {
            Row::Surah {
                name_ar, ayahs, ..
            } => format!("{name_ar} · {ayahs} аятов"),
            Row::Juz { label, .. } | Row::Hizb { label, .. } => label.clone(),
            Row::Mark { surah, ayah, .. } => format!("Сура {surah}, аят {ayah}"),
        }
    }
}

/// Состояние сайдбара. Прокрутка запоминается по вкладкам: где остановился —
/// там и откроется, пока не ушёл с той же страницы.
pub struct State {
    pub tab: Tab,
    pub handle: gpui_kit::component::VirtualListScrollHandle,
    /// (страница при сохранении, смещение по вертикали) — для каждой вкладки
    mem: [Option<(u16, f32)>; 4],
    pub filter_text: String,
}

impl State {
    pub fn new() -> Self {
        Self {
            tab: Tab::Surahs,
            handle: VirtualListScrollHandle::new(),
            mem: [None; 4],
            filter_text: String::new(),
        }
    }

    /// Запомнить, где остановился (вызывается при закрытии).
    pub fn save_offset(&mut self, page: u16) {
        let y = f32::from(self.handle.offset().y);
        self.mem[self.tab.index()] = Some((page, y.max(0.)));
    }

    /// Открытие: если всё ещё на той же странице — вернуть позицию, где был;
    /// если ушёл — прокрутить к текущей суре.
    fn restore_or_seek(&self, m: &Mushaf, rows: &[Row]) {
        match self.mem[self.tab.index()] {
            Some((saved_page, y)) if saved_page == m.page && rows.len() > 1 => {
                self.handle.set_offset(point(px(0.), px(y)));
            }
            _ => {
                if self.tab == Tab::Surahs {
                    if let Some(sid) = m.active_surah() {
                        if let Some(ix) = rows.iter().position(|r| match r {
                            Row::Surah { id, .. } => *id == sid,
                            _ => false,
                        }) {
                            self.handle
                                .scroll_to_item(ix, ScrollStrategy::Center);
                        }
                    }
                }
            }
        }
    }
}

/// Открыть сайдбар (Sheet слева, поверх страницы).
pub fn open(this: &gpui_kit::Entity<Mushaf>, window: &mut Window, cx: &mut App) {
    let this = this.clone();
    let applied = Rc::new(Cell::new(false));

    window.open_sheet_at(Placement::Left, cx, move |sheet, window, cx| {
        let first = !applied.replace(true);
        let rows = {
            let m = this.read(cx);
            let rows = rows_for(m);
            if first {
                m.drawer.restore_or_seek(m, &rows);
            }
            rows
        };
        if first {
            // Linear: фильтр сразу в фокусе — можно печатать без мыши
            let filter = this.read(cx).filter.clone();
            filter.read(cx).focus_handle(cx).focus(window, cx);
        }

        // короткие заимствования для остальной сборки
        let (tab_index, handle, filter) = {
            let m = this.read(cx);
            (
                m.drawer.tab.index(),
                m.drawer.handle.clone(),
                m.filter.clone(),
            )
        };

        let acc = cx.theme().accent;
        let muted = cx.theme().muted_foreground;
        let hover_bg = cx.theme().muted;
        let list = this.clone();

        let sizes = Rc::new(
            rows.iter()
                .map(|_| size(px(320.), px(ROW_H)))
                .collect::<Vec<_>>(),
        );
        let rows_len = rows.len();

        let tabs = TabBar::new("drawer-tabs")
            .children(
                [Tab::Surahs, Tab::Juz, Tab::Hizb, Tab::Marks].map(|t| {
                    TabEl::new().label(t.label())
                }),
            )
            .selected_index(tab_index)
            .on_click({
                let this = this.clone();
                move |ix, _window, cx| {
                    this.update(cx, |m, cx| {
                        m.drawer.save_offset(m.page);
                        m.drawer.tab = Tab::from_index(*ix);
                        cx.notify();
                    });
                }
            });

        let list_el = if rows_len == 0 {
            v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .child(
                    Label::new("Ничего не найдено")
                        .text_color(muted)
                        .text_size(px(13.)),
                )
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
                            let active = {
                                let pg = row.page();
                                m.page >= pg && (m.page < next_page(&rows, ix))
                            };
                            row_el(
                                list.clone(),
                                ix,
                                row,
                                active,
                                acc,
                                muted,
                                hover_bg,
                                cx,
                            )
                        })
                        .collect()
                },
            )
            .track_scroll(&handle)
            .flex_1()
            .into_any_element()
        };

        let footer = h_flex()
            .gap_2()
            .items_center()
            .justify_between()
            .pt_2()
            .child(
                h_flex().gap_1().child(
                    Label::new("Mushaf")
                        .text_size(px(11.))
                        .text_color(muted),
                ),
            )
            .child({
                let this = this.clone();
                let dark = cx.theme().mode.is_dark();
                Button::new("drawer-theme")
                    .ghost()
                    .icon(Icon::new(if dark {
                        IconName::Moon
                    } else {
                        IconName::Sun
                    }))
                    .on_click(move |_, _, cx| {
                        this.update(cx, |m, cx| {
                            let dark = crate::toggle_theme(cx);
                            m.dms_dark = dark;
                            m.save();
                            cx.notify();
                        });
                    })
            });

        sheet
            .size(px(320.))
            .resizable(false)
            .overlay(true)
            .overlay_closable(true)
            .on_close({
                let this = this.clone();
                move |_, _window, cx| {
                    this.update(cx, |m, cx| {
                        m.drawer.save_offset(m.page);
                        cx.notify();
                    });
                }
            })
            .child(
                v_flex()
                    .size_full()
                    .gap_3()
                    .child(Input::new(&filter))
                    .child(tabs)
                    .child(list_el)
                    .child(footer),
            )
    });
}

fn next_page(rows: &[Row], ix: usize) -> u16 {
    rows.get(ix + 1).map(|r| r.page()).unwrap_or(605)
}

fn rows_for(m: &Mushaf) -> Vec<Row> {
    let q = m.drawer.filter_text.trim().to_lowercase();
    match m.drawer.tab {
        Tab::Surahs => m
            .surahs
            .iter()
            .filter(|s| {
                q.is_empty()
                    || s.name_ru.to_lowercase().contains(&q)
                    || s.name_en.to_lowercase().contains(&q)
                    || s.name_ar.contains(&m.drawer.filter_text.trim())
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
            .filter(|d| q.is_empty() || d.number.to_string() == q)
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
            .filter(|d| q.is_empty() || d.number.to_string() == q)
            .map(|d| Row::Hizb {
                n: d.number,
                page: d.page,
                label: format!("сура «{}», аят {}", m.surah_name(d.surah), d.ayah),
            })
            .collect(),
        Tab::Marks => m
            .bookmarks
            .iter()
            .filter(|(s, _)| {
                q.is_empty()
                    || m.surah_name(*s).to_lowercase().contains(&q)
                    || s.to_string() == q
            })
            .map(|&(s, a)| {
                let page = m
                    .db
                    .page_of_ayah(s, a)
                    .ok()
                    .flatten()
                    .unwrap_or(1);
                Row::Mark {
                    surah: s,
                    ayah: a,
                    page,
                    label: format!("«{}» — аят {}", m.surah_name(s), a),
                }
            })
            .collect(),
    }
}

#[allow(clippy::too_many_arguments)]
fn row_el(
    this: gpui_kit::Entity<Mushaf>,
    ix: usize,
    row: &Row,
    active: bool,
    acc: gpui_kit::Hsla,
    muted: gpui_kit::Hsla,
    hover_bg: gpui_kit::Hsla,
    cx: &mut gpui_kit::Context<Mushaf>,
) -> impl IntoElement {
    let row = row;
    let page = row.page();
    let is_mark = matches!(row, Row::Mark { .. });
    let mark = match &row {
        Row::Mark { surah, ayah, .. } => Some((*surah, *ayah)),
        _ => None,
    };
    let fg = cx.theme().foreground;

    div()
        .id(("row", ix))
        .h(px(ROW_H))
        .px_3()
        .flex()
        .items_center()
        .gap_3()
        .rounded(px(6.))
        .when(active, |el| {
            el.bg(acc.opacity(0.12)).border_1().border_color(acc.opacity(0.35))
        })
        .hover(|el| el.bg(hover_bg))
        .on_mouse_down(
            gpui_kit::MouseButton::Left,
            cx.listener(move |m, _, window, cx| {
                m.drawer.save_offset(m.page);
                m.go_page(page, cx);
                if let Some(k) = mark {
                    // избранное: открыть страницу и аят
                    m.select_ayah(k, window, cx);
                } else {
                    m.sel = None;
                }
                let _ = is_mark;
                let _ = this;
                m.close_drawer(window, cx);
            }),
        )
        .child(
            h_flex()
                .flex_1()
                .gap_2()
                .items_center()
                .justify_between()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            Label::new(row.title())
                                .text_size(px(13.))
                                .text_color(if active { acc } else { fg }),
                        )
                        .child(
                            Label::new(row.sub())
                                .text_size(px(12.))
                                .text_color(muted),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .when(is_mark, |el| {
                            el.child(Icon::new(IconName::StarFill).size_3().text_color(acc))
                        })
                        .child(
                            Label::new(format!("стр. {}", row.page()))
                                .text_size(px(12.))
                                .text_color(muted)
                                .font_features(tnum()),
                        ),
                ),
        )
}
