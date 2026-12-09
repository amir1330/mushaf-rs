//! Палитра Ctrl+K: аят «2:255», номер страницы, сура, полнотекстовый поиск.

use gpui_kit::component::command::{Command, CommandItem};

use gpui_kit::component::{IconName, WindowExt};
use gpui_kit::{prelude::*, px, App, Window};

use crate::app_view::Mushaf;

#[derive(Clone)]
pub enum Item {
    Page(u16),
    Ayah(u8, u16),
    Surah(u8),
    Search(u8, u16, u16, String),
}

impl Item {
    fn label(&self, m: &Mushaf) -> String {
        match self {
            Item::Page(p) => format!("Страница {p}"),
            Item::Ayah(s, a) => format!("Сура «{}», аят {}:{}", m.surah_name(*s), s, a),
            Item::Surah(s) => format!("Сура «{}»", m.surah_name(*s)),
            Item::Search(_, _, _, snip) => snip.clone(),
        }
    }

    fn icon(&self) -> IconName {
        match self {
            Item::Page(_) => IconName::BookOpen,
            Item::Ayah(..) => IconName::CircleCheck,
            Item::Surah(_) => IconName::Menu,
            Item::Search(..) => IconName::Search,
        }
    }
}

/// Собрать пункты под запрос.
pub fn rebuild(m: &mut Mushaf, q: &str) {
    let q = q.trim();
    let mut items: Vec<Item> = Vec::new();

    // «2:255» / «2.255» — прямой переход к аяту
    let mut parsed = false;
    if let Some((s, a)) = parse_ayah(q) {
        if m.surahs.iter().any(|surah| surah.id == s) {
            items.push(Item::Ayah(s, a));
            parsed = true;
        }
    }

    if !parsed {
        if let Ok(n) = q.parse::<u16>() {
            if (1..=m.total).contains(&n) {
                items.push(Item::Page(n));
                parsed = true;
            }
        }
    }

    let ql = q.to_lowercase();
    if !ql.is_empty() {
        for s in m.surahs.iter() {
            if s.name_ru.to_lowercase().contains(&ql) {
                items.push(Item::Surah(s.id));
                if items.len() > 12 {
                    break;
                }
            }
        }
    }

    if !parsed && !q.is_empty() && items.len() < 8 {
        if let Ok(hits) = m.db.search(q, 8) {
            for h in hits {
                items.push(Item::Search(h.surah, h.ayah, h.page, h.snippet));
            }
        }
    }

    if items.is_empty() {
        // подсказки по умолчанию
        items.push(Item::Page(m.page));
        if let Some(sid) = m.active_surah() {
            items.push(Item::Surah(sid));
        }
    }
    m.palette_items = items;
}

fn parse_ayah(q: &str) -> Option<(u8, u16)> {
    let q = q.replace('№', "");
    let mut parts = q.split(|c| c == ':' || c == '.' || c == ' ');
    let s: u8 = parts.next()?.trim().parse().ok()?;
    let a: u16 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((s, a))
}

/// Открыть палитру в диалоге по центру.
pub fn open(m: &mut Mushaf, window: &mut Window, cx: &mut gpui_kit::Context<Mushaf>) {
    if window.has_active_dialog(cx) {
        window.close_dialog(cx);
        return;
    }
    rebuild(m, "");
    let this = cx.entity();
    let state = m.cmd.clone();
    state.update(cx, |s, cx| {
        s.set_query("", window, cx);
    });

    window.open_dialog(cx, move |dialog, _window, cx| {
        let items: Vec<CommandItem> = this
            .read(cx)
            .palette_items
            .iter()
            .map(|it| {
                let label = it.label(this.read(cx));
                CommandItem::new().label(label).icon(it.icon())
            })
            .collect();

        dialog.width(px(620.)).child({
            // билдер диалога может вызываться повторно — клонируем на каждый вызов
            let this_q = this.clone();
            let this_c = this.clone();
            let state = state.clone();
            Command::new(&state)
                .filterable(false)
                .placeholder("Аят 2:255, страница, сура или поиск…")
                .max_h(px(430.))
                .items(items)
                .on_query(move |q: &str, _window, cx: &mut App| {
                    this_q.update(cx, |m, cx| {
                        rebuild(m, q);
                        cx.notify();
                    });
                })
                .on_confirm(
                    move |path: gpui_kit::component::IndexPath,
                          window: &mut Window,
                          cx: &mut App| {
                        let row = path.row;
                        let mut run: Option<Item> = None;
                        this_c.update(cx, |m, _cx| {
                            run = m.palette_items.get(row).cloned();
                        });
                        if let Some(it) = run {
                            this_c.update(cx, |m, cx| run_item(m, it, window, cx));
                        }
                    },
                )
                .on_cancel(|window, cx| {
                    window.close_dialog(cx);
                })
        })
    });
}

fn run_item(m: &mut Mushaf, it: Item, window: &mut Window, cx: &mut gpui_kit::Context<Mushaf>) {
    window.close_dialog(cx);
    match it {
        Item::Page(p) => {
            m.go_page(p, cx);
        }
        Item::Surah(s) => {
            if let Some(surah) = m.surahs.iter().find(|x| x.id == s) {
                m.go_page(surah.page_start, cx);
            }
        }
        Item::Ayah(s, a) => {
            let page = m.db.page_of_ayah(s, a).ok().flatten().unwrap_or(1);
            m.go_page(page, cx);
            m.select_ayah((s, a), window, cx);
        }
        Item::Search(s, a, page, _) => {
            m.go_page(page, cx);
            m.select_ayah((s, a), window, cx);
        }
    }
    cx.notify();
}
