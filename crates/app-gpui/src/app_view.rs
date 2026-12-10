//! Экран чтения (ТЗ §3): страница целиком, разворот без зазора с корешком,
//! свечение цвета кромки, пейджер, иммерсивный режим.

use std::{collections::HashMap, rc::Rc, sync::Arc, time::Duration, time::Instant};

use gpui_kit::component::input::InputState;
use gpui_kit::component::{h_flex, v_flex, WindowExt};
use gpui_kit::AnimationExt as _;
use gpui_kit::prelude::*;
use gpui_kit::Focusable as _;
use gpui_kit::{
    px, rems, AnyElement, ClickEvent, Context, Entity, FocusHandle, Hsla, MouseButton,
    MouseDownEvent, MouseMoveEvent, ObjectFit, Pixels, RenderImage, ScrollHandle, Size, Window,
    linear_color_stop, linear_gradient, rgba, size,
};

use quran_model::{Divisions, PageData, Surah};
use quran_server::Db;

use crate::layers::{Layer, Layers};
use crate::pages::{PageImg, Pages};
use crate::theme::{self, Tokens, R_POP, S1, S2, S3, S4, S5, S6};
use crate::{
    drawer, palette, Escape, FirstPage, LastPage, NextAyah, NextPage, OpenPalette, PrevAyah,
    PrevPage, ToggleFavorite, ToggleSidebar, ToggleTheme, CopyAyah, ZoomIn, ZoomOut, ZoomReset,
    DrawerDown, DrawerEnter, DrawerTab1, DrawerTab2, DrawerTab3, DrawerTab4, DrawerTabLeft,
    DrawerTabRight, DrawerUndoRemove, DrawerUp, PaletteDown, PaletteEnter, PaletteUp,
};

const TOTAL: u16 = 604;

/// Троттлинг автоповтора стрелок (ТЗ §10).
const REPEAT_MS: u128 = 60;

#[derive(Clone)]
pub struct PopoverData {
    pub key: (u8, u16),
    pub surah_name: String,
    pub arabic: String,
    pub translation: String,
    pub tafsir: Option<String>,
}

pub struct Mushaf {
    pub db: Db,
    pub surahs: Vec<Surah>,
    pub divisions: Divisions,
    pub total: u16,
    pub page: u16,
    /// множитель относительно «страницы целиком»
    pub zoom: f32,
    pub sel: Option<(u8, u16)>,
    pub hover: Option<(u8, u16)>,
    pub bookmarks: Vec<(u8, u16)>,
    pub pages: Entity<Pages>,
    pub page_data: HashMap<u16, Rc<PageData>>,
    pub ayahs: HashMap<u16, Rc<Vec<(u8, u16)>>>,
    pub focus: FocusHandle,

    // слои (ТЗ §5)
    pub layers: Layers,
    // сайдбар
    pub drawer: drawer::State,
    pub filter: Entity<InputState>,
    // палитра
    pub palette: palette::State,
    // скрол страниц при зуме
    pub pages_scroll: ScrollHandle,
    // поповер аята
    pub pop: Option<PopoverData>,
    pub pop_scroll: ScrollHandle,
    pub copied_until: Option<Instant>,
    // пейджер
    pub pager_until: Instant,
    // иммерсивный режим
    pub chrome_hidden: bool,
    // троттлинг
    pub last_flip: Instant,
    pub last_ayah: Instant,
    pub dms_dark: bool,
    pub _subs: Vec<gpui_kit::Subscription>,
}

impl Mushaf {
    pub fn new(
        ui: quran_core::UIState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let db = quran_core::open_db();
        let surahs = db.surahs().unwrap_or_default();
        let divisions = db
            .divisions()
            .unwrap_or(Divisions { juz: vec![], hizb: vec![] });
        let pages = Pages::new(TOTAL, cx);
        let page = ui.page.clamp(1, TOTAL);

        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Поиск суры, джуза, аята…"));
        let palette_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Аят 2:255, страница, сура или поиск…")
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        // ввод оповещает родителя через observe: надёжнее Change-событий
        let sub = cx.observe(&filter, |this, _input, cx| {
            let q = this.filter.read(cx).value().to_string();
            if this.drawer.filter_text != q {
                this.drawer.filter_text = q;
                this.drawer.active_row = 0;
                cx.notify();
            }
        });
        let sub2 = cx.observe(&palette_input, |this, _input, cx| {
            let q = this.palette.input.read(cx).value().to_string();
            palette::rebuild(this, &q, cx);
            cx.notify();
        });

        let mut this = Self {
            db,
            surahs,
            divisions,
            total: TOTAL,
            page,
            zoom: 1.0,
            sel: None,
            hover: None,
            bookmarks: ui.bookmarks,
            pages,
            page_data: HashMap::new(),
            ayahs: HashMap::new(),
            focus,
            layers: Layers::default(),
            drawer: drawer::State::new(),
            filter,
            palette: palette::State::new(palette_input),
            pages_scroll: ScrollHandle::default(),
            pop: None,
            pop_scroll: ScrollHandle::default(),
            copied_until: None,
            pager_until: Instant::now(),
            chrome_hidden: false,
            last_flip: Instant::now(),
            last_ayah: Instant::now(),
            dms_dark: Tokens::global(cx).dark,
            _subs: vec![sub, sub2],
        };
        this.load_page_data(page, cx);
        this.prefetch(cx);
        this
    }

    // ---------- данные ----------

    fn load_page_data(&mut self, page: u16, _cx: &mut Context<Self>) {
        if self.page_data.contains_key(&page) {
            return;
        }
        if let Some(d) = self.db.page(page).ok().flatten() {
            let mut order: Vec<(u8, u16)> = Vec::new();
            for s in &d.segments {
                let k = (s.surah, s.ayah);
                if order.last() != Some(&k) {
                    order.push(k);
                }
            }
            self.ayahs.insert(page, Rc::new(order));
            self.page_data.insert(page, Rc::new(d));
        }
    }

    fn prefetch(&mut self, cx: &mut Context<Self>) {
        // соседние страницы ±2 (в развороте ±3): растеризация заранее (ТЗ §13)
        let cur = self.page;
        let neighbor = cur ^ 1;
        let mut want: Vec<u16> = vec![cur, neighbor];
        let seed: Vec<u16> = want.clone();
        for p in seed {
            want.extend([p.saturating_sub(2), p + 1, p + 2]);
        }
        want.retain(|&p| (1..=self.total).contains(&p));
        let pages = self.pages.clone();
        pages.update(cx, |pc, cx| pc.prefetch(&want, cx));
    }

    pub fn surah_name(&self, id: u8) -> String {
        self.surahs
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.name_ru.clone())
            .unwrap_or_default()
    }

    /// Сура, открытая на текущей странице.
    pub fn active_surah(&self) -> Option<u8> {
        let d = self.page_data.get(&self.page)?;
        d.surahs.first().map(|s| s.id)
    }

    pub fn save(&self) {
        quran_core::save_ui(&quran_core::UIState {
            page: self.page,
            dark: self.dms_dark,
            bookmarks: self.bookmarks.clone(),
        });
    }

    /// Текст для копирования: арабский → перевод → источник (ТЗ §8).
    pub fn clipboard_text(&self, k: (u8, u16)) -> String {
        let name = self.surah_name(k.0);
        self.db
            .ayah(k.0, k.1)
            .ok()
            .flatten()
            .map(|a| quran_core::ayah_clipboard(&a, &name))
            .unwrap_or_default()
    }

    // ---------- навигация ----------

    pub fn go_page(&mut self, page: u16, cx: &mut Context<Self>) {
        let page = page.clamp(1, self.total);
        if page == self.page {
            return;
        }
        self.page = page;
        // подсветка не мигает: на новой странице выбор снимается (ТЗ §9)
        self.clear_selection(cx);
        self.load_page_data(page, cx);
        self.load_page_data(page ^ 1, cx);
        self.prefetch(cx);
        self.save();
        cx.notify();
    }

    /// Перейти и подсветить аят, не открывая окно (ТЗ §7).
    pub fn highlight_ayah(&mut self, k: (u8, u16), cx: &mut Context<Self>) {
        let page = self
            .db
            .page_of_ayah(k.0, k.1)
            .ok()
            .flatten()
            .unwrap_or(1);
        if page != self.page {
            self.go_page(page, cx);
        }
        self.sel = Some(k);
        self.request_bake(cx);
        cx.notify();
    }

    fn clear_selection(&mut self, cx: &mut Context<Self>) {
        if self.sel.is_some() {
            self.sel = None;
            self.pop = None;
            self.layers.close(Layer::AyahPopover);
            cx.notify();
        }
    }

    /// Запечь multiply-подсветку выбранного аята (ТЗ §9).
    fn request_bake(&mut self, cx: &mut Context<Self>) {
        let Some(k) = self.sel else { return };
        let Some(page) = self.sel_page() else { return };
        let Some(pd) = self.page_data.get(&page).cloned() else { return };
        let rects = merged_visual_rects(&pd.segments, k);
        if rects.is_empty() {
            return;
        }
        let pages = self.pages.clone();
        pages.update(cx, |pc, cx| pc.request_bake(page, k, &rects, cx));
    }

    fn sel_page(&self) -> Option<u16> {
        let k = self.sel?;
        self.page_data
            .iter()
            .find(|(_, d)| d.segments.iter().any(|s| (s.surah, s.ayah) == k))
            .map(|(p, _)| *p)
    }

    pub fn select_ayah(&mut self, k: (u8, u16), window: &mut Window, cx: &mut Context<Self>) {
        if self.sel == Some(k) && self.layers.contains(Layer::AyahPopover) {
            // повторный клик — закрыть (ТЗ §5.4)
            self.close_popover(cx);
            return;
        }
        let data = self.db.ayah(k.0, k.1).ok().flatten();
        self.sel = Some(k);
        self.layers.open(Layer::AyahPopover);
        // сайдбар и окно аята не открыты одновременно (ТЗ §5.5)
        if let Some(d) = data {
            self.pop = Some(PopoverData {
                key: k,
                surah_name: self.surah_name(k.0),
                arabic: d.text,
                translation: d.translation,
                tafsir: d.tafsir,
            });
        } else {
            self.pop = None;
        }
        self.request_bake(cx);
        cx.notify();
        let _ = window;
    }

    pub fn close_popover(&mut self, cx: &mut Context<Self>) {
        self.clear_selection(cx);
    }

    pub fn toggle_bookmark(&mut self, k: (u8, u16)) {
        if let Some(i) = self.bookmarks.iter().position(|&b| b == k) {
            self.bookmarks.remove(i);
        } else {
            self.bookmarks.push(k);
        }
        self.bookmarks.sort();
        self.save();
    }

    fn typing(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // одиночные клавиши отключены при вводе в поле (ТЗ §10)
        window.has_focused_input(cx)
    }

    // ---------- действия ----------

    fn on_next_page(&mut self, _: &NextPage, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        let now = Instant::now();
        if now.duration_since(self.last_flip).as_millis() < REPEAT_MS {
            return;
        }
        self.last_flip = now;
        self.go_page(self.page + 1, cx);
    }

    fn on_prev_page(&mut self, _: &PrevPage, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        let now = Instant::now();
        if now.duration_since(self.last_flip).as_millis() < REPEAT_MS {
            return;
        }
        self.last_flip = now;
        self.go_page(self.page.saturating_sub(1).max(1), cx);
    }

    fn on_first_page(&mut self, _: &FirstPage, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        self.go_page(1, cx);
    }

    fn on_last_page(&mut self, _: &LastPage, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        self.go_page(self.total, cx);
    }

    fn on_next_ayah(&mut self, _: &NextAyah, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        let now = Instant::now();
        if now.duration_since(self.last_ayah).as_millis() < REPEAT_MS {
            return;
        }
        self.last_ayah = now;
        let cur = self.sel.or(self.hover);
        let list = self.ayahs.get(&self.page).cloned().unwrap_or_default();
        let idx = cur.and_then(|k| list.iter().position(|&a| a == k));
        match idx {
            Some(i) if i + 1 < list.len() => {
                let k = list[i + 1];
                self.select_ayah(k, window, cx);
            }
            _ => {
                self.go_page(self.page + 1, cx);
            }
        }
    }

    fn on_prev_ayah(&mut self, _: &PrevAyah, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        let now = Instant::now();
        if now.duration_since(self.last_ayah).as_millis() < REPEAT_MS {
            return;
        }
        self.last_ayah = now;
        let cur = self.sel.or(self.hover);
        let list = self.ayahs.get(&self.page).cloned().unwrap_or_default();
        let idx = cur.and_then(|k| list.iter().position(|&a| a == k));
        match idx {
            Some(i) if i > 0 => {
                let k = list[i - 1];
                self.select_ayah(k, window, cx);
            }
            _ => {
                self.go_page(self.page.saturating_sub(1).max(1), cx);
            }
        }
    }

    pub fn open_drawer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // открытие сайдбара закрывает окно аята (ТЗ §5.5)
        self.clear_selection(cx);
        self.layers.open(Layer::Sidebar);
        self.drawer.open_seq += 1;
        self.drawer.applied_open.set(false);
        let filter = self.filter.clone();
        filter.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub fn close_drawer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drawer.save_offset(self.page);
        self.layers.close(Layer::Sidebar);
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn on_toggle_drawer(&mut self, _: &ToggleSidebar, window: &mut Window, cx: &mut Context<Self>) {
        if self.layers.contains(Layer::Palette) {
            return;
        }
        if self.layers.contains(Layer::Sidebar) {
            self.close_drawer(window, cx);
        } else {
            self.open_drawer(window, cx);
        }
    }

    fn on_toggle_theme(&mut self, _: &ToggleTheme, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        let dark = !Tokens::global(cx).dark;
        theme::set_dark(cx, dark);
        self.dms_dark = dark;
        self.save();
        cx.notify();
    }

    fn on_toggle_favorite(
        &mut self,
        _: &ToggleFavorite,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.typing(window, cx) {
            return;
        }
        if let Some(k) = self.sel {
            self.toggle_bookmark(k);
            cx.notify();
        }
    }

    fn on_copy_ayah(&mut self, _: &CopyAyah, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        self.copy_selected(window, cx);
    }

    pub fn copy_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(k) = self.sel else { return };
        let text = self.clipboard_text(k);
        if text.is_empty() {
            return;
        }
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
        self.copied_until = Some(Instant::now() + Duration::from_millis(1200));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1300))
                .await;
            let _ = this.update(cx, |m, cx| {
                m.copied_until = None;
                cx.notify();
            });
        })
        .detach();
        let _ = window;
    }

    fn on_open_palette(&mut self, _: &OpenPalette, window: &mut Window, cx: &mut Context<Self>) {
        // повторный Ctrl+K при открытой палитре закрывает её (ТЗ §5.4)
        if self.layers.contains(Layer::Palette) {
            self.close_palette(window, cx);
        } else {
            self.open_palette(window, cx);
        }
    }

    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // палитра закрывает окно аята, но может лежать поверх сайдбара (ТЗ §5.5)
        self.clear_selection(cx);
        self.layers.open(Layer::Palette);
        self.palette.open_seq += 1;
        let q = self.palette.input.clone();
        q.update(cx, |s, cx| s.set_value("", window, cx));
        palette::rebuild(self, "", cx);
        q.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.layers.close(Layer::Palette);
        self.palette.selected = 0;
        let q = self.palette.input.clone();
        q.update(cx, |s, cx| s.set_value("", window, cx));
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn on_escape(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        // Esc в поле поиска сайдбара: сначала очищает текст (ТЗ §6)
        if self.layers.top() == Some(Layer::Sidebar) {
            let q = self.filter.read(cx).value().to_string();
            if !q.is_empty() {
                self.filter.update(cx, |s, cx| s.set_value("", window, cx));
                self.drawer.filter_text.clear();
                cx.notify();
                return;
            }
        }
        // один Esc — один слой (ТЗ §5.1)
        if self.layers.close_top() {
            match self.layers.top() {
                None => {}
                _ => {}
            }
            if !self.layers.contains(Layer::Sidebar) {
                self.drawer.save_offset(self.page);
            }
            self.focus.focus(window, cx);
            self.sel = None;
            self.pop = None;
            cx.notify();
            return;
        }
        // слоёв нет: иммерсивный режим (ТЗ §5.6)
        if self.chrome_hidden {
            self.chrome_hidden = false;
            cx.notify();
        }
    }

    fn on_zoom_in(&mut self, _: &ZoomIn, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        self.zoom = (self.zoom * 1.25).min(2.5);
        cx.notify();
    }

    fn on_zoom_out(&mut self, _: &ZoomOut, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        self.zoom = (self.zoom / 1.25).max(0.6);
        cx.notify();
    }

    fn on_zoom_reset(&mut self, _: &ZoomReset, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom = 1.0;
        cx.notify();
    }

    // ---------- сайдбар: клавиатура (ТЗ §6) ----------

    fn drawer_move(&mut self, dir: i32, window: &mut Window, cx: &mut Context<Self>) {
        let rows = drawer::rows_for(self);
        if rows.is_empty() {
            return;
        }
        let cur = self.drawer.active_row.min(rows.len() - 1);
        let next = (cur as i64 + dir as i64).clamp(0, rows.len() as i64 - 1) as usize;
        self.drawer.active_row = next;
        self.drawer
            .handle
            .scroll_to_item(next, gpui_kit::ScrollStrategy::Nearest);
        cx.notify();
        let _ = window;
    }

    fn on_drawer_up(&mut self, _: &DrawerUp, window: &mut Window, cx: &mut Context<Self>) {
        self.drawer_move(-1, window, cx);
    }

    fn on_drawer_down(&mut self, _: &DrawerDown, window: &mut Window, cx: &mut Context<Self>) {
        self.drawer_move(1, window, cx);
    }

    fn on_drawer_enter(&mut self, _: &DrawerEnter, window: &mut Window, cx: &mut Context<Self>) {
        let rows = drawer::rows_for(self);
        let ix = self.drawer.active_row.min(rows.len().saturating_sub(1));
        let Some(row) = rows.get(ix) else { return };
        let page = match &row {
            drawer::Row::Surah { page, .. }
            | drawer::Row::Juz { page, .. }
            | drawer::Row::Hizb { page, .. }
            | drawer::Row::Mark { page, .. } => *page,
        };
        let mark = match &row {
            drawer::Row::Mark { surah, ayah, .. } => Some((*surah, *ayah)),
            _ => None,
        };
        self.drawer.save_offset(self.page);
        self.go_page(page, cx);
        if let Some(k) = mark {
            self.highlight_ayah(k, cx);
        }
        self.close_drawer(window, cx);
    }

    fn drawer_tab(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        // цифры 1–4 работают, когда фокус не в поле (ТЗ §6)
        if self.typing(window, cx) {
            return;
        }
        self.drawer.save_offset(self.page);
        self.drawer.tab = drawer::Tab::from_index(ix);
        self.drawer.active_row = 0;
        cx.notify();
    }

    fn on_drawer_tab1(&mut self, a: &DrawerTab1, w: &mut Window, c: &mut Context<Self>) {
        self.drawer_tab(0, w, c);
        let _ = a;
    }
    fn on_drawer_tab2(&mut self, a: &DrawerTab2, w: &mut Window, c: &mut Context<Self>) {
        self.drawer_tab(1, w, c);
        let _ = a;
    }
    fn on_drawer_tab3(&mut self, a: &DrawerTab3, w: &mut Window, c: &mut Context<Self>) {
        self.drawer_tab(2, w, c);
        let _ = a;
    }
    fn on_drawer_tab4(&mut self, a: &DrawerTab4, w: &mut Window, c: &mut Context<Self>) {
        self.drawer_tab(3, w, c);
        let _ = a;
    }

    fn drawer_tab_step(&mut self, dir: i32, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing(window, cx) {
            return;
        }
        let cur = self.drawer.tab.index() as i64 + dir as i64;
        let ix = cur.clamp(0, 3) as usize;
        self.drawer_tab(ix, window, cx);
    }

    fn on_drawer_tab_left(&mut self, a: &DrawerTabLeft, w: &mut Window, c: &mut Context<Self>) {
        self.drawer_tab_step(-1, w, c);
        let _ = a;
    }
    fn on_drawer_tab_right(&mut self, a: &DrawerTabRight, w: &mut Window, c: &mut Context<Self>) {
        self.drawer_tab_step(1, w, c);
        let _ = a;
    }

    fn on_drawer_undo(&mut self, _: &DrawerUndoRemove, _w: &mut Window, cx: &mut Context<Self>) {
        // Ctrl+Z возвращает последний удалённый аят (ТЗ §6)
        if let Some(k) = self.drawer.last_removed.take() {
            if !self.bookmarks.contains(&k) {
                self.bookmarks.push(k);
                self.bookmarks.sort();
                self.save();
            }
            cx.notify();
        }
    }

    // ---------- палитра: клавиатура (ТЗ §7) ----------

    fn on_palette_up(&mut self, _: &PaletteUp, _w: &mut Window, cx: &mut Context<Self>) {
        palette::move_selection(self, -1, cx);
    }

    fn on_palette_down(&mut self, _: &PaletteDown, _w: &mut Window, cx: &mut Context<Self>) {
        palette::move_selection(self, 1, cx);
    }

    fn on_palette_enter(&mut self, _: &PaletteEnter, window: &mut Window, cx: &mut Context<Self>) {
        palette::confirm(self, window, cx);
    }

    /// Пейджер по движению мыши, без лишних таймеров (ТЗ §3).
    pub fn show_pager_if_expired(&mut self, cx: &mut Context<Self>) {
        if self.pager_until < Instant::now() {
            self.show_pager(cx);
        }
    }

    pub fn show_pager(&mut self, cx: &mut Context<Self>) {
        self.pager_until = Instant::now() + Duration::from_millis(2200);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2300))
                .await;
            let _ = this.update(cx, |m, cx| {
                m.pager_until = Instant::now();
                cx.notify();
            });
        })
        .detach();
    }

    /// Клик по пустому месту (ТЗ §5.3, §5.6): закрыть верхний слой или хром.
    pub fn pointer_down_outside(&mut self, cx: &mut Context<Self>) -> bool {
        if self.layers.pointer_down_outside(true) {
            if !self.layers.contains(Layer::AyahPopover) {
                self.sel = None;
                self.pop = None;
            }
            cx.notify();
            return true;
        }
        false
    }

    // ---------- геометрия ----------

    pub fn avail(&self, window: &Window) -> Size<Pixels> {
        let s = window.viewport_size();
        size(s.width, (s.height - theme::HEADER_H).max(px(100.)))
    }

    /// Масштаб «страница целиком» и раскладка разворота (ТЗ §3).
    fn layout(&self, window: &Window, cx: &gpui_kit::App) -> Layout {
        let avail = self.avail(window);
        let (aw, ah) = (f32::from(avail.width), f32::from(avail.height));
        let native = self
            .pages
            .read(cx)
            .get(self.page)
            .map(|i| (i.w as f32, i.h as f32))
            .unwrap_or((1194., 1837.));
        let (nw, nh) = native;

        // поля вокруг страницы = ширина градиента + 8, но не меньше 24 (ТЗ §3)
        let pad = |pw: f32| (f32::from(theme::glow_width(px(pw))) + 8.).max(24.);
        let p0 = pad(nw * ((aw - 48.) / nw).min((ah - 48.) / nh));

        // одиночная страница целиком
        let single = ((aw - 2. * p0) / nw).min((ah - 2. * p0) / nh);

        // разворот: обе страницы влезают хотя бы в 85% одиночного масштаба (ТЗ §3)
        let pad_pair = pad(2. * nw * single);
        let spread = ((aw - 2. * pad_pair) / (2. * nw))
            .min((ah - 2. * pad_pair) / nh);
        let spread_on = self.zoom < 1.18 && spread >= 0.85 * single && self.page < self.total;

        let scale = if spread_on {
            spread.min(single * self.zoom)
        } else {
            single * self.zoom
        };
        let lay = Layout {
            avail,
            spread: spread_on,
            scale,
            pw: px(nw * scale),
            ph: px(nh * scale),
        };
        if std::env::var("QURAN_TRACE").is_ok() {
            eprintln!(
                "[layout] avail={}x{} nw={} nh={} p0={p0:.1} single={single:.3} spread={spread:.3} on={} scale={scale:.3} pw={:.0} ph={:.0}",
                f32::from(avail.width),
                f32::from(avail.height),
                nw,
                nh,
                spread_on as u8,
                f32::from(lay.pw),
                f32::from(lay.ph),
            );
        }
        lay
    }

    // ---------- отрисовка ----------

    fn render_header(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::global(cx);
        let (text, text2, chrome, border) = (t.text, t.text2, t.chrome, t.border);
        let sidebar_open = self.layers.contains(Layer::Sidebar);

        let name = self
            .active_surah()
            .map(|id| self.surah_name(id))
            .unwrap_or_else(|| "Коран".into());

        // шапка-минимум: сайдбар, сура и номер страницы, закрытие.
        // Поиск — Ctrl+K, тема — T или в футере сайдбара.
        gpui_kit::div()
            .id("header")
            .h(theme::HEADER_H)
            .flex_shrink_0()
            .flex()
            .items_center()
            .px(S3)
            .gap(S2)
            .bg(chrome)
            .border_b_1()
            .border_color(border)
            .window_control_area(gpui_kit::WindowControlArea::Drag)
            .child(crate::ui::icon_btn(
                "sidebar-btn",
                if sidebar_open {
                    gpui_kit::component::IconName::PanelLeftClose
                } else {
                    gpui_kit::component::IconName::PanelLeft
                },
                "Сайдбар · [",
                cx.listener(|m, _: &ClickEvent, window, cx| {
                    if m.layers.contains(Layer::Sidebar) {
                        m.close_drawer(window, cx);
                    } else {
                        m.open_drawer(window, cx);
                    }
                }),
                cx,
            ))
            .child(
                h_flex()
                    .gap(S1)
                    .text_size(px(13.))
                    .child(gpui_kit::component::label::Label::new(name).text_color(text))
                    .child(
                        gpui_kit::component::label::Label::new(format!("· стр. {}", self.page))
                            .text_color(text2)
                            .font_family("JetBrains Mono")
                            .text_size(px(12.)),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .justify_end()
                    .child(crate::ui::window_controls(cx)),
            )
    }

    fn render_reading(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = Tokens::global(cx).clone();
        let lay = self.layout(window, cx);

        // какие страницы на экране: нечётная справа, чётная слева (ТЗ §3)
        let (left_p, right_p) = if self.page % 2 == 1 {
            (self.page ^ 1, self.page) // текущая нечётная — справа
        } else {
            (self.page, self.page ^ 1) // текущая чётная — слева
        };
        let shown: Vec<(u16, bool)> = if lay.spread {
            let mut v = vec![(left_p, false)];
            if right_p >= 1 && right_p <= self.total {
                v.push((right_p, true));
            }
            v
        } else {
            vec![(self.page, true)]
        };

        // блок страниц: без зазора, свечение одно на весь блок (ТЗ §3, §4)
        let block_w = px(f32::from(lay.pw) * shown.len() as f32);
        let block_h = lay.ph;
        let paper = paper_color(self.pages.read(cx).get(shown[0].0));
        let edge = self
            .pages
            .read(cx)
            .get(shown[0].0)
            .map(|i| i.edge)
            .unwrap_or((250, 249, 246));
        let glow_w = theme::glow_width(block_w);

        let mut block = gpui_kit::div().relative().w(block_w).h(block_h);
        if t.dark {
            // тень цвета кромки под страницей: blur ≈ 2W, offset 0 (ТЗ §4)
            let glow = rgba(
                ((edge.0 as u32) << 24
                    | (edge.1 as u32) << 16
                    | (edge.2 as u32) << 8
                    | 0xE6) as u32,
            );
            block = block.shadow(vec![gpui_kit::BoxShadow::new(px(0.), px(0.), glow.into())
                .blur_radius(glow_w * 2.)]);
        } else {
            block = block.shadow(vec![
                gpui_kit::BoxShadow::new(px(0.), px(1.), paper_hsla(0x000000, 0x0F)).blur_radius(px(2.)),
                gpui_kit::BoxShadow::new(px(0.), px(8.), paper_hsla(0x101828, 0x14)).blur_radius(px(24.)),
            ]);
        }
        let _ = paper;

        for (i, &(p, _is_right)) in shown.iter().enumerate() {
            let pd = self.page_data.get(&p).cloned();
            let img = self.pages.read(cx).get(p);
            let baked = self.sel.map(|k| self.pages.read(cx).get_baked(p, k));
            block = block.child(self.page_div(
                p,
                lay.pw,
                lay.ph,
                pd,
                img,
                baked.flatten(),
                i == 0,
                window,
                cx,
            ));
        }

        // корешок: горизонтальный градиент 24px на стыке (ТЗ §3)
        let elem = if lay.spread {
            let seam_alpha = if t.dark { 0x59 } else { 0x2E }; // 0.35 / 0.18
            let dark_c = rgba(((seam_alpha as u32) << 24 | 0x000000) as u32);
            let half = S6; // 24 / 2
            block = block
                .child(
                    gpui_kit::div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(lay.pw - half)
                        .w(half)
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(rgba(0x00000000), 0.),
                            linear_color_stop(dark_c, 1.),
                        )),
                )
                .child(
                    gpui_kit::div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(lay.pw)
                        .w(half)
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(dark_c, 0.),
                            linear_color_stop(rgba(0x00000000), 1.),
                        )),
                );
            block
        } else {
            block
        };

        // контейнер (ТЗ §3): центрирование отступами — работает и когда
        // страница влезает, и когда при зуме нужен скролл
        let pad_l = ((f32::from(lay.avail.width) - f32::from(block_w)) / 2.).max(24.);
        let pad_t = ((f32::from(lay.avail.height) - f32::from(block_h)) / 2.).max(24.);
        if std::env::var("QURAN_TRACE").is_ok() {
            eprintln!("[host] avail {}x{} block {}x{} pad_l {pad_l:.1} pad_t {pad_t:.1}",
                f32::from(lay.avail.width), f32::from(lay.avail.height),
                f32::from(block_w), f32::from(block_h));
        }
        let host = gpui_kit::div()
            .id("pages-scroll")
            .size_full()
            .overflow_scroll()
            .track_scroll(&self.pages_scroll)
            .child(elem.ml(px(pad_l)).mt(px(pad_t)));
        let host = host
            .on_mouse_move(cx.listener(|m, _: &MouseMoveEvent, _window, cx| {
                // сюда событие доходит, только если ни одна зона аята
                // не перехватила его — курсор вне аятов
                if m.hover.take().is_some() {
                    m.show_pager_if_expired(cx);
                    cx.notify();
                } else {
                    m.show_pager_if_expired(cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|m, _: &MouseDownEvent, _window, cx| {
                    // клик по пустому месту (ТЗ §5): закрыть слой / переключить хром
                    if m.pointer_down_outside(cx) {
                        cx.stop_propagation();
                    }
                }),
            );

        // пейджер «N / 604» (ТЗ §3): отступ 16, высота 28, всегда внутри окна
        let chip = (Instant::now() < self.pager_until).then(|| {
            let chip_bd = t.border;
            let text2 = t.text2;
            gpui_kit::div()
                .absolute()
                .bottom(S4)
                .left(px((f32::from(lay.avail.width) / 2. - 52.).max(8.)))
                .w(px(104.))
                .h(theme::CONTROL_H)
                .rounded(R_POP)
                .bg(t.elevated.opacity(0.92))
                .border_1()
                .border_color(chip_bd)
                .shadow(t.shadow_pop.clone())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .text_color(text2)
                .font_family("JetBrains Mono")
                .child(format!("{} / {}", self.page, self.total))
        });

        let mut area = gpui_kit::div()
            .relative()
            .flex_1()
            .overflow_hidden()
            .bg(t.canvas)
            .child(host)
            .children(chip);

        // сайдбар и палитра — оверлеи (ТЗ §6, §7)
        area = crate::drawer::render(self, window, cx, area);
        area = crate::palette::render(self, window, cx, area);
        // поповер аята — последний (сверху) (ТЗ §8)
        area = self.render_popover(window, cx, area);
        area.into_any_element()
    }

    /// Поповер аята, привязанный к строкам выбранного аята (ТЗ §8).
    /// Модалка аята: всегда одинаковый размер (~65% страницы),
    /// действия справа сверху, сура и аят слева, затем аят и смысл (ТЗ §8).
    fn render_popover(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        area: gpui_kit::Div,
    ) -> gpui_kit::Div {
        if !self.layers.contains(Layer::AyahPopover) {
            return area;
        }
        let Some(pop) = self.pop.clone() else {
            return area;
        };
        let t = Tokens::global(cx).clone();
        let lay = self.layout(window, cx);

        // всегда примерно один размер: от окна, а не от страницы/зума
        let w = (f32::from(lay.avail.width) * 0.62).clamp(480., 720.);
        let h = (f32::from(lay.avail.height) * 0.62).clamp(360., 620.);
        let x = (f32::from(lay.avail.width) - w) / 2.;
        let y = (f32::from(lay.avail.height) - h) / 2.;

        let copied = self
            .copied_until
            .map(|u| Instant::now() < u)
            .unwrap_or(false);
        let marked = self.bookmarks.contains(&pop.key);

        // шапка: слева «Сура · аят N», справа действия
        let head = h_flex()
            .items_center()
            .justify_between()
            .px(S4)
            .py(S3)
            .border_b_1()
            .border_color(t.border)
            .child(
                gpui_kit::component::label::Label::new(format!(
                    "«{}» · аят {}",
                    pop.surah_name, pop.key.1
                ))
                .text_size(px(12.))
                .text_color(t.text2)
                .font_family("JetBrains Mono"),
            )
            .child(
                h_flex()
                    .gap(S1)
                    .child(crate::ui::icon_btn(
                        "pop-fav",
                        if marked {
                            gpui_kit::component::IconName::StarFill
                        } else {
                            gpui_kit::component::IconName::Star
                        },
                        if marked { "В избранном · F" } else { "В избранное · F" },
                        cx.listener(move |m, _: &ClickEvent, _window, cx| {
                            m.toggle_bookmark(pop.key);
                            cx.notify();
                        }),
                        cx,
                    ))
                    .child(crate::ui::icon_btn(
                        "pop-copy",
                        if copied {
                            gpui_kit::component::IconName::CircleCheck
                        } else {
                            gpui_kit::component::IconName::Copy
                        },
                        if copied { "Скопировано" } else { "Копировать · C" },
                        cx.listener(|m, _: &ClickEvent, window, cx| {
                            m.copy_selected(window, cx);
                        }),
                        cx,
                    ))
                    .child(crate::ui::icon_btn(
                        "pop-close",
                        gpui_kit::component::IconName::Close,
                        "Закрыть · Esc",
                        cx.listener(|m, _: &ClickEvent, _window, cx| {
                            m.close_popover(cx);
                        }),
                        cx,
                    )),
            );

        // тело: арабский → смысловой перевод → тафсир, скролл при длинном
        let body = v_flex()
            .id("pop-body")
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&self.pop_scroll)
            .px(S5)
            .py(S4)
            .gap(S4)
            .child(
                // арабский текст аята: RTL, крупно, с переносом и полями
                gpui_kit::div()
                    .w_full()
                    .flex()
                    .justify_end()
                    .child(
                        gpui_kit::component::label::Label::new(pop.arabic.clone())
                            .font_family("Amiri Quran")
                            .text_size(px(22.))
                            // у Amiri высокие огласовки: запас по высоте строки
                            .line_height(rems(2.2))
                            .text_align(gpui_kit::TextAlign::Right),
                    ),
            )
            .child(
                v_flex()
                    .gap(S1)
                    .child(
                        gpui_kit::component::label::Label::new("Смысловой перевод")
                            .text_size(px(12.))
                            .text_color(t.text2),
                    )
                    .child(
                        gpui_kit::component::label::Label::new(pop.translation.clone())
                            .text_size(px(14.))
                            .line_height(rems(1.6))
                            .text_color(t.text),
                    ),
            )
            .when_some(pop.tafsir.clone(), |el, tafsir| {
                el.child(
                    v_flex()
                        .gap(S1)
                        .child(
                            gpui_kit::component::label::Label::new("Тафсир ас-Саади")
                                .text_size(px(12.))
                                .text_color(t.text2),
                        )
                        .child(
                            gpui_kit::component::label::Label::new(tafsir)
                                .text_size(px(14.))
                                .line_height(rems(1.6))
                                .text_color(t.text),
                        ),
                )
            });

        let modal = v_flex()
            .absolute()
            .id("ayah-pop")
            .key_context("MushafPopover")
            .left(px(x))
            .top(px(y))
            .w(px(w))
            .h(px(h))
            .rounded(theme::R_POP)
            .bg(t.elevated)
            .border_1()
            .border_color(t.border)
            .shadow(t.shadow_pop.clone())
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                |_: &MouseDownEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                    // клик внутри модалки не закрывает и не уходит на страницу
                    cx.stop_propagation();
                },
            )
            .child(head)
            .child(body)
            .with_animation(
                ("modal-in", (pop.key.0 as usize * 3000 + pop.key.1 as usize)),
                gpui_kit::Animation::new(theme::T_BASE)
                    .with_easing(gpui_kit::ease_out_quint()),
                |el, delta| el.opacity(delta.max(0.05)),
            );

        area.child(modal)
    }

    /// Одна страница: бумага + hover-оверлеи; выбранное — запечённой текстурой (ТЗ §9).
    #[allow(clippy::too_many_arguments)]
    fn page_div(
        &mut self,
        p: u16,
        pw: Pixels,
        ph: Pixels,
        pd: Option<Rc<PageData>>,
        img: Option<Arc<PageImg>>,
        baked: Option<Arc<PageImg>>,
        is_left: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = Tokens::global(cx);
        let edge = img.as_ref().map(|i| i.edge).unwrap_or((250, 249, 246));
        let paper = rgba(
            ((edge.0 as u32) << 24 | (edge.1 as u32) << 16 | (edge.2 as u32) << 8 | 0xFF) as u32,
        );

        // скругляем только внешние углы: корешок прямой (ТЗ §3)
        let mut page = gpui_kit::div()
            .id(("page", p as usize))
            .relative()
            .w(pw)
            .h(ph)
            .bg(paper);
        page = if is_left {
            page.rounded_tl(px(2.)).rounded_bl(px(2.))
        } else {
            page.rounded_tr(px(2.)).rounded_br(px(2.))
        };
        page = page.overflow_hidden();

        // выбранное: multiply запечён в текстуру (ТЗ §9), fallback — оверлей
        let sel_here = self.sel.filter(|_| self.sel_page() == Some(p));
        let src: Option<Arc<RenderImage>> = match (&sel_here, &baked) {
            (Some(_), Some(b)) => Some(b.render.clone()),
            _ => img.as_ref().map(|i| i.render.clone()),
        };
        let content: AnyElement = match src {
            Some(s) => gpui_kit::img(s)
                .size_full()
                .object_fit(ObjectFit::Fill)
                .into_any_element(),
            None => gpui_kit::div().size_full().into_any_element(),
        };
        page = page.child(content);

        // хит-зоны аятов (ТЗ §9): строки одного аята смыкаются по
        // вертикали — каждая делит межстрочный зазор по середине, поэтому
        // внутри аята нет «мёртвых» полос, а с соседями наложений нет
        if let Some(pd) = pd {
            let segs = &pd.segments;
            let key = |s: &quran_model::Segment| (s.surah, s.ayah);
            let sel_here = self.sel.filter(|_| self.sel_page() == Some(p));

            let mut kids: Vec<AnyElement> = Vec::with_capacity(segs.len());
            for (ix, seg) in segs.iter().enumerate() {
                let k = key(seg);
                let prev_same = ix > 0 && key(&segs[ix - 1]) == k;
                let next_same = segs.get(ix + 1).map_or(false, |s| key(s) == k);
                let x0 = f32::from(pw) * seg.x0 as f32;
                let x1 = f32::from(pw) * seg.x1 as f32;
                let raw_y0 = f32::from(ph) * seg.y0 as f32;
                let raw_y1 = f32::from(ph) * seg.y1 as f32;
                // верх: к середине зазора с предыдущей строкой того же аята,
                // иначе небольшой запас 2px (не крадём у аята сверху)
                let y0 = if prev_same {
                    let prev_y1 = f32::from(ph) * segs[ix - 1].y1 as f32;
                    (prev_y1 + raw_y0) / 2.
                } else {
                    raw_y0 - 2.
                };
                let y1 = if next_same {
                    let next_y0 = f32::from(ph) * segs[ix + 1].y0 as f32;
                    (raw_y1 + next_y0) / 2.
                } else {
                    raw_y1 + 2.
                };

                let r = gpui_kit::div()
                    // уникальный id на каждый сегмент
                    .id(("ayah", ix))
                    .absolute()
                    .left(px(x0))
                    .top(px(y0))
                    .w(px((x1 - x0).max(2.)))
                    .h(px((y1 - y0).max(2.)))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |m, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            m.select_ayah(k, window, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(move |m, _: &MouseMoveEvent, _window, cx| {
                        cx.stop_propagation();
                        if m.hover != Some(k) {
                            m.hover = Some(k);
                            m.show_pager_if_expired(cx);
                            cx.notify();
                        }
                    }));
                kids.push(r.into_any_element());
            }
            page = page.children(kids);

            // визуальная подсветка — отдельный слой поверх: исходные полосы
            // аята с горизонтальным паддингом 4px и 1px просветом по
            // вертикали, чтобы соседние строки не сливались (ТЗ §9).
            // Выбранный остаётся видимым и при ховере другого аята
            let show_sel = sel_here.filter(|_| baked.is_none());
            let mut targets: Vec<((u8, u16), bool)> = Vec::new();
            if let Some(sk) = show_sel {
                targets.push((sk, true));
            }
            if let Some(hk) = self.hover {
                if Some(hk) != show_sel {
                    targets.push((hk, false));
                }
            }
            let mut vis: Vec<AnyElement> = Vec::new();
            for (vk, is_sel) in targets {
                let rects = merged_visual_rects(segs, vk);
                let n = rects.len();
                for (j, (x0, y0, x1, y1)) in rects.iter().enumerate() {
                    let first = j == 0;
                    let last = j == n - 1;
                    let mut v = gpui_kit::div()
                        .absolute()
                        .left(px(f32::from(pw) * *x0 as f32))
                        .top(px(f32::from(ph) * *y0 as f32))
                        .w(px((f32::from(pw) * (*x1 - *x0) as f32).max(2.)))
                        .h(px((f32::from(ph) * (*y1 - *y0) as f32).max(2.)))
                        .when(is_sel, |el| el.bg(t.hl_select))
                        .when(!is_sel, |el| el.bg(t.hl_hover));
                    // на стыке строк скругляем только внешние углы (ТЗ §9)
                    if first && last {
                        v = v.rounded(px(6.));
                    } else if first {
                        v = v.rounded_tl(px(6.)).rounded_tr(px(6.));
                    } else if last {
                        v = v.rounded_bl(px(6.)).rounded_br(px(6.));
                    }
                    vis.push(v.into_any_element());
                }
            }
            if !vis.is_empty() {
                page = page.children(vis);
            }
        }

        page
    }
}

/// Объединённые прямоугольники аята для ПОДСВЕТКИ (ТЗ §9): строки
/// смыкаются по середине межстрочного зазора — многострочный аят
/// подсвечен сплошным блоком; 1px просвет остаётся только с чужими аятами
/// (верх первой строки / низ последней). Горизонтальный паддинг 4px
/// в_native-координатах (4/1194), одинаков и для оверлея, и для запечки.
pub fn merged_visual_rects(
    segs: &[quran_model::Segment],
    k: (u8, u16),
) -> Vec<(f64, f64, f64, f64)> {
    const XPAD: f64 = 4.0 / 1194.0;
    const YINSET: f64 = 1.0 / 1837.0;
    let own: Vec<&quran_model::Segment> =
        segs.iter().filter(|s| (s.surah, s.ayah) == k).collect();
    let mut out = Vec::with_capacity(own.len());
    for (j, seg) in own.iter().enumerate() {
        let first = j == 0;
        let last = j == own.len() - 1;
        let y0 = if first {
            seg.y0 + YINSET
        } else {
            (own[j - 1].y1 + seg.y0) / 2.0
        };
        let y1 = if last {
            seg.y1 - YINSET
        } else {
            (seg.y1 + own[j + 1].y0) / 2.0
        };
        out.push((seg.x0 - XPAD, y0.min(seg.y1), seg.x1 + XPAD, y1.max(y0)));
    }
    out
}

/// rgba(hex+alpha) → Hsla одним вызовом.
fn paper_hsla(rgb: u32, alpha: u32) -> Hsla {
    rgba(((rgb << 8) | alpha) as u32).into()
}

fn paper_color(img: Option<Arc<PageImg>>) -> Hsla {
    let e = img.map(|i| i.edge).unwrap_or((250, 249, 246));
    rgba(((e.0 as u32) << 24 | (e.1 as u32) << 16 | (e.2 as u32) << 8 | 0xFF) as u32).into()
}

struct Layout {
    avail: Size<Pixels>,
    spread: bool,
    #[allow(dead_code)]
    scale: f32,
    pw: Pixels,
    ph: Pixels,
}

impl Render for Mushaf {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.load_page_data(self.page, cx);
        self.load_page_data(self.page ^ 1, cx);

        let (canvas, text) = {
            let t = Tokens::global(cx);
            (t.canvas, t.text)
        };

        let header = self.render_header(cx);
        let reading = self.render_reading(window, cx);

        let root = gpui_kit::div()
            .id("root")
            .size_full()
            .flex_col()
            .bg(canvas)
            .text_color(text)
            .font_family("Inter")
            .font_features(ui_features())
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_next_page))
            .on_action(cx.listener(Self::on_prev_page))
            .on_action(cx.listener(Self::on_first_page))
            .on_action(cx.listener(Self::on_last_page))
            .on_action(cx.listener(Self::on_next_ayah))
            .on_action(cx.listener(Self::on_prev_ayah))
            .on_action(cx.listener(Self::on_toggle_drawer))
            .on_action(cx.listener(Self::on_toggle_theme))
            .on_action(cx.listener(Self::on_toggle_favorite))
            .on_action(cx.listener(Self::on_copy_ayah))
            .on_action(cx.listener(Self::on_open_palette))
            .on_action(cx.listener(Self::on_escape))
            .on_action(cx.listener(Self::on_zoom_in))
            .on_action(cx.listener(Self::on_zoom_out))
            .on_action(cx.listener(Self::on_zoom_reset))
            .on_action(cx.listener(Self::on_drawer_up))
            .on_action(cx.listener(Self::on_drawer_down))
            .on_action(cx.listener(Self::on_drawer_enter))
            .on_action(cx.listener(Self::on_drawer_tab1))
            .on_action(cx.listener(Self::on_drawer_tab2))
            .on_action(cx.listener(Self::on_drawer_tab3))
            .on_action(cx.listener(Self::on_drawer_tab4))
            .on_action(cx.listener(Self::on_drawer_tab_left))
            .on_action(cx.listener(Self::on_drawer_tab_right))
            .on_action(cx.listener(Self::on_drawer_undo))
            .on_action(cx.listener(Self::on_palette_up))
            .on_action(cx.listener(Self::on_palette_down))
            .on_action(cx.listener(Self::on_palette_enter))
            .on_mouse_move(cx.listener(|m, _: &MouseMoveEvent, _window, cx| {
                // зоны аятов глушат событие; сюда доходим вне страницы
                if m.hover.take().is_some() {
                    cx.notify();
                }
            }))
            // иммерсивный режим: шапка не рисуется (ТЗ §5.6)
            // порядок важен: шапка сверху, область чтения под ней
            .map(|el| {
                if self.chrome_hidden {
                    el.child(reading)
                } else {
                    el.child(header).child(reading)
                }
            });
        root
    }
}

/// Inter: cv01, ss03, tnum (ТЗ §2).
pub fn ui_features() -> gpui_kit::FontFeatures {
    gpui_kit::FontFeatures(std::sync::Arc::new(vec![
        ("cv01".into(), 1),
        ("ss03".into(), 1),
        ("tnum".into(), 1),
    ]))
}

/// табличные цифры для отдельных мест
#[allow(dead_code)]
pub fn tnum() -> gpui_kit::FontFeatures {
    gpui_kit::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}
