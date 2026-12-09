//! Палитра команд (ТЗ §7): Ctrl+K, разбор «2:255»/«584»/«фатиха»,
//! группы «Недавние», круговая навигация ↑↓.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Icon, IconName};
use gpui_kit::AnimationExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App, Div, Window};

use crate::app_view::Mushaf;
use crate::drawer::normalize_query;
use crate::layers::Layer;
use crate::theme::{self, Tokens, S2, S3};

#[derive(Clone, PartialEq)]
pub enum Item {
    Page(u16),
    Surah(u8),
    Juz(u16),
    Hizb(u16),
    Ayah(u8, u16),
    /// текстовый поиск: (сура, аят, страница, фрагмент)
    Search(u8, u16, u16, String),
}

impl Item {
    fn title_with(&self, names: &std::collections::HashMap<u8, String>) -> String {
        match self {
            Item::Page(p) => format!("Страница {p}"),
            Item::Surah(s) => format!("Сура «{}»", names.get(s).cloned().unwrap_or_default()),
            Item::Juz(n) => format!("Джуз {n}"),
            Item::Hizb(n) => format!("Хизб {n}"),
            Item::Ayah(s, a) => format!(
                "Аят {}:{} — «{}»",
                s,
                a,
                names.get(s).cloned().unwrap_or_default()
            ),
            Item::Search(_, _, _, snip) => snip.clone(),
        }
    }

    fn icon(&self) -> IconName {
        match self {
            Item::Page(_) => IconName::BookOpen,
            Item::Surah(_) => IconName::Menu,
            Item::Juz(_) => IconName::CircleCheck,
            Item::Hizb(_) => IconName::CircleCheck,
            Item::Ayah(..) => IconName::Star,
            Item::Search(..) => IconName::Search,
        }
    }

    fn group(&self) -> Option<&'static str> {
        match self {
            Item::Search(..) => Some("По переводу"),
            _ => None,
        }
    }
}

pub struct State {
    pub input: gpui_kit::Entity<InputState>,
    pub items: Vec<Item>,
    pub selected: usize,
    /// последние места (ТЗ §7: группа «Недавние», 5 штук)
    pub recents: Vec<Item>,
    /// последовательность открытий (анимация)
    pub open_seq: usize,
}

impl State {
    pub fn new(input: gpui_kit::Entity<InputState>) -> Self {
        Self {
            input,
            items: Vec::new(),
            selected: 0,
            recents: Vec::new(),
            open_seq: 0,
        }
    }
}

/// Собрать пункты под запрос (ТЗ §7).
pub fn rebuild(m: &mut Mushaf, q: &str, cx: &mut gpui_kit::Context<Mushaf>) {
    let q = q.trim();
    let mut items: Vec<Item> = Vec::new();

    // «2:255» / «2 255» — аят
    if let Some((s, a)) = parse_ayah(q) {
        if m.surahs.iter().any(|surah| surah.id == s) {
            items.push(Item::Ayah(s, a));
        }
    }

    // одно число N: страница / сура / джуз / хизб (ТЗ §7)
    if !q.is_empty() && !q.contains(|c: char| !c.is_ascii_digit()) {
        if let Ok(n) = q.parse::<u16>() {
            if n >= 1 && n <= m.total {
                items.push(Item::Page(n));
            }
            if n >= 1 && n <= 114 {
                items.push(Item::Surah(n as u8));
            }
            if n >= 1 && n <= 30 {
                items.push(Item::Juz(n));
            }
            if n >= 1 && n <= 60 {
                items.push(Item::Hizb(n));
            }
        }
    }

    // текст: суры с той же нормализацией, затем перевод
    let qn = normalize_query(q);
    if !qn.is_empty() {
        for s in m.surahs.iter() {
            let hit = crate::drawer::normalize_query(&s.name_ru).contains(&qn)
                || crate::drawer::normalize_query(&s.name_en).to_lowercase().contains(&qn)
                || crate::drawer::normalize_query(&s.name_ar).contains(&qn);
            if hit {
                items.push(Item::Surah(s.id));
                if items.len() > 10 {
                    break;
                }
            }
        }
        if items.len() < 8 {
            if let Ok(hits) = m.db.search(q, 8) {
                for h in hits {
                    items.push(Item::Search(h.surah, h.ayah, h.page, h.snippet));
                }
            }
        }
    }

    // пустой запрос: «Недавние» + текущая страница (ТЗ §7)
    if items.is_empty() && q.is_empty() {
        items.extend(m.palette.recents.iter().cloned());
        items.push(Item::Page(m.page));
    }
    m.palette.items = items;
    m.palette.selected = 0;
    let _ = cx;
}

fn parse_ayah(q: &str) -> Option<(u8, u16)> {
    let mut parts = q.split(|c| c == ':' || c == '.' || c == ' ');
    let s: u8 = parts.next()?.trim().parse().ok()?;
    let a: u16 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((s, a))
}

/// Выполнить выбранный пункт (ТЗ §7): закрыть, перейти, вернуть фокус.
pub fn run_item(m: &mut Mushaf, it: Item, window: &mut Window, cx: &mut gpui_kit::Context<Mushaf>) {
    // недавние (ТЗ §7)
    m.palette.recents.retain(|r| *r != it);
    m.palette.recents.insert(0, it.clone());
    m.palette.recents.truncate(5);

    let k = match it {
        Item::Page(p) => {
            m.go_page(p, cx);
            None
        }
        Item::Surah(s) => {
            if let Some(surah) = m.surahs.iter().find(|x| x.id == s) {
                m.go_page(surah.page_start, cx);
            }
            None
        }
        Item::Juz(n) => {
            if let Some(d) = m.divisions.juz.iter().find(|d| d.number == n) {
                m.go_page(d.page, cx);
            }
            None
        }
        Item::Hizb(n) => {
            if let Some(d) = m.divisions.hizb.iter().find(|d| d.number == n) {
                m.go_page(d.page, cx);
            }
            None
        }
        Item::Ayah(s, a) => Some((s, a)),
        Item::Search(s, a, _, _) => Some((s, a)),
    };
    if let Some(k) = k {
        // подсветить, окно аята само не открывается (ТЗ §7)
        m.highlight_ayah(k, cx);
    }
    m.close_palette(window, cx);
}

/// Клавиатура палитры: ↑↓ по кругу, Enter выполняет (ТЗ §7).
pub fn move_selection(m: &mut Mushaf, dir: i32, cx: &mut gpui_kit::Context<Mushaf>) {
    let len = m.palette.items.len();
    if len == 0 {
        return;
    }
    let cur = m.palette.selected as i64;
    let next = (cur + dir as i64).rem_euclid(len as i64) as usize;
    m.palette.selected = next;
    cx.notify();
}

pub fn confirm(m: &mut Mushaf, window: &mut Window, cx: &mut gpui_kit::Context<Mushaf>) {
    let it = m.palette.items.get(m.palette.selected).cloned();
    if let Some(it) = it {
        run_item(m, it, window, cx);
    }
}

/// Оверлей палитры (ТЗ §7): scrim + панель у верха.
pub fn render(mushaf: &mut Mushaf, window: &mut Window, cx: &mut gpui_kit::Context<Mushaf>, area: Div) -> Div {
    if !mushaf.layers.contains(Layer::Palette) {
        return area;
    }
    let t = Tokens::global(cx).clone();
    let avail = mushaf.avail(window);
    let w = 560f32.min(f32::from(avail.width) - 32.);
    let top = f32::from(avail.height) * 0.14;

    let items: Vec<Item> = mushaf.palette.items.clone();
    let selected = mushaf.palette.selected.min(items.len().saturating_sub(1));
    let open_seq = mushaf.palette.open_seq;
    let query = mushaf.palette.input.clone();
    let query_text = mushaf
        .palette
        .input
        .read(cx)
        .value()
        .to_string();

    // scrim (ТЗ §7)
    let scrim = div()
        .absolute()
        .inset_0()
        .bg(t.scrim)
        .on_mouse_down(
            gpui_kit::MouseButton::Left,
            cx.listener(|m, _: &gpui_kit::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                if m.layers.top() == Some(Layer::Palette) {
                    m.close_palette(window, cx);
                }
            }),
        );

    // ряд ввода: иконка слева, поле без рамки, справа Esc (ТЗ §7)
    let input_row = h_flex()
        .h(px(48.))
        .px(S3)
        .gap(S2)
        .items_center()
        .border_b_1()
        .border_color(t.border)
        .child(Icon::new(IconName::Search).size_4().text_color(t.text3))
        .child(
            div()
                .flex_1()
                .child(Input::new(&query).border_0().bg(t.elevated)),
        )
        .child(crate::ui::kbd_badge("Esc", cx));

    // список: строки 36, названия групп 12 text-3 (ТЗ §7)
    // названия сур — заранее, без чтения entity внутри цикла
    let surah_names: std::collections::HashMap<u8, String> = {
        let mut hm = std::collections::HashMap::new();
        for it in items.iter() {
            let sid = match it {
                Item::Surah(s) | Item::Ayah(s, _) => Some(*s),
                Item::Search(s, _, _, _) => Some(*s),
                _ => None,
            };
            if let Some(sid) = sid {
                hm.entry(sid)
                    .or_insert_with(|| mushaf.surah_name(sid));
            }
        }
        hm
    };
    let mut rows: Vec<gpui_kit::AnyElement> = Vec::with_capacity(items.len() + 2);
    let mut last_group: Option<&'static str> = None;
    for (ix, it) in items.iter().enumerate() {
        if let Some(g) = it.group() {
            if last_group != Some(g) {
                last_group = Some(g);
                rows.push(
                    div()
                        .px(S3)
                        .pt(S2)
                        .pb(S2)
                        .text_size(px(12.))
                        .text_color(t.text3)
                        .child(g.to_string())
                        .into_any_element(),
                );
            }
        }
        let is_sel = ix == selected;
        let title = it.title_with(&surah_names);
        let hover = t.hover;
        let active = t.active;
        let text = t.text;
        let text3 = t.text3;
        let accent = t.accent;
        let qn = normalize_query(&query_text);

        let label_row: gpui_kit::AnyElement = if qn.len() >= 2 && it.group().is_some() {
            highlight_label(&title, &qn, text, accent)
        } else {
            Label::new(title.clone())
                .text_size(px(14.))
                .text_color(text)
                .into_any_element()
        };

        let row = h_flex()
            .id(("pal", ix))
            .h(px(crate::theme::ROW_H))
            .px(S3)
            .gap(S2)
            .items_center()
            .rounded(theme::R_CONTROL)
            .when(is_sel, move |el| el.bg(active))
            .hover(move |el| el.bg(hover))
            .on_mouse_down(
                gpui_kit::MouseButton::Left,
                cx.listener(move |m, _: &gpui_kit::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    m.palette.selected = ix;
                    confirm(m, window, cx);
                }),
            )
            .on_hover(cx.listener(move |m, hovered: &bool, _, cx| {
                if *hovered && m.palette.selected != ix {
                    m.palette.selected = ix;
                    cx.notify();
                }
            }))
            .child(Icon::new(it.icon()).size_4().text_color(text3))
            .child(label_row)
            .when(is_sel, |el| {
                el.child(
                    h_flex()
                        .flex_1()
                        .justify_end()
                        .child(Label::new("↵").text_size(px(12.)).text_color(text3)),
                )
            });
        rows.push(row.into_any_element());
    }

    let panel = v_flex()
        .key_context("MushafPalette")
        .absolute()
        .left(px((f32::from(avail.width) - w) / 2.))
        .top(px(top))
        .w(px(w))
        .rounded(theme::R_POP)
        .bg(t.elevated)
        .border_1()
        .border_color(t.border)
        .shadow(t.shadow_pop.clone())
        .overflow_hidden()
        .on_mouse_down(
            gpui_kit::MouseButton::Left,
            |_: &gpui_kit::MouseDownEvent, _: &mut Window, cx: &mut App| {
                cx.stop_propagation();
            },
        )
        .child(input_row)
        .children(rows)
        .with_animation(
            ("palette-in", open_seq),
            gpui_kit::Animation::new(theme::T_BASE)
                .with_easing(gpui_kit::ease_out_quint()),
            move |el, delta| {
                el.opacity(delta).top(px(top - 4. * (1. - delta)))
            },
        );

    area.child(scrim).child(panel)
}

/// Подсветка совпадения в фрагменте (ТЗ §7).
fn highlight_label(title: &str, qn: &str, text: gpui_kit::Hsla, accent: gpui_kit::Hsla) -> gpui_kit::AnyElement {
    let tn = normalize_query(title);
    let pos = tn.find(qn).unwrap_or(usize::MAX);
    if pos == usize::MAX {
        return Label::new(title.to_string())
            .text_size(px(14.))
            .text_color(text)
            .into_any_element();
    }
    // позиции в нормализованной строке могут отличаться от исходной
    // (diacritics выкинуты) — ищем по длине префикса в оригинале
    let mut consumed = 0usize;
    let mut char_idx = 0usize;
    for c in title.chars() {
        if char_idx == pos {
            break;
        }
        let cc = if c == 'ё' { 'е' } else { c };
        if !('\u{064B}'..='\u{0652}').contains(&cc) && cc != '\u{0670}' && cc != '\u{0640}' {
            consumed += c.len_utf8();
        }
        char_idx += 1;
    }
    let head = &title[..consumed];
    let matched: String = title[consumed..]
        .chars()
        .take(qn.chars().count())
        .collect();
    let tail: String = title[consumed..]
        .chars()
        .skip(qn.chars().count())
        .collect();
    h_flex()
        .gap(px(0.))
        .items_baseline()
        .child(Label::new(head.to_string()).text_size(px(14.)).text_color(text))
        .child(Label::new(matched).text_size(px(14.)).text_color(accent))
        .child(Label::new(tail).text_size(px(14.)).text_color(text))
        .into_any_element()
}


