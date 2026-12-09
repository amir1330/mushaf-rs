//! Экран чтения: страницы мусхафа, подсветка аятов, топбар, пейджер, тосты.

use std::{collections::HashMap, rc::Rc, sync::Arc, time::Duration, time::Instant};

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::command::CommandState;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme, Icon, IconName, TitleBar, WindowExt};
use gpui_kit::{
    prelude::*, px, rems, Animation, AnyElement, AppContext, ClickEvent, Context,
    DefiniteLength, div, ease_out_quint, Entity, FocusHandle, FontFeatures, Hsla, MouseButton,
    MouseDownEvent, MouseMoveEvent, ObjectFit, Pixels, Rgba, RenderImage, Size, Window, rgba,
    size, AnimationExt,
};

use quran_model::{Divisions, PageData, Surah};
use quran_server::Db;

use crate::{
    drawer,
    pages::{PageImg, Pages},
    palette, Escape, NextAyah, NextPage, OpenPalette, PrevAyah, PrevPage, ToggleDrawer, ZoomIn,
    ZoomOut, ZoomReset,
};

const TOTAL: u16 = 604;
/// высота TitleBar из gpui-kit
const TOPBAR: Pixels = px(34.);
/// Разворот включается на широких окнах при обычном масштабе.
const SPREAD_MIN_W: f32 = 1400.;
/// Насколько мягкое свечение вокруг страницы (доля её ширины).
const GLOW_FRACTION: f32 = 0.075;

pub struct Mushaf {
    pub db: Db,
    pub surahs: Vec<Surah>,
    pub divisions: Divisions,
    pub total: u16,
    pub page: u16,
    pub zoom: f32,
    /// выбранный аят (открытая модалка)
    pub sel: Option<(u8, u16)>,
    pub hover: Option<(u8, u16)>,
    pub bookmarks: Vec<(u8, u16)>,
    pages: Entity<Pages>,
    pub page_data: HashMap<u16, Rc<PageData>>,
    /// аяты страницы в порядке чтения
    pub ayahs: HashMap<u16, Rc<Vec<(u8, u16)>>>,
    pub focus: FocusHandle,
    // сайдбар
    pub filter: Entity<InputState>,
    pub drawer: drawer::State,
    // палитра
    pub cmd: Entity<CommandState>,
    pub palette_items: Vec<palette::Item>,
    // пейджер: показывать до этого момента
    pager_until: Instant,
    _sub: gpui_kit::Subscription,
    pub dms_dark: bool,
}

impl Mushaf {
    pub fn new(
        ui: quran_core::UIState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let db = quran_core::open_db();
        let surahs = db.surahs().unwrap_or_default();
        let divisions = db.divisions().unwrap_or(quran_model::Divisions {
            juz: vec![],
            hizb: vec![],
        });
        let total = TOTAL;
        let pages = Pages::new(total, cx);
        let page = ui.page.clamp(1, total);

        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Поиск…"));
        let cmd = cx.new(|cx| CommandState::new(window, cx));

        let focus = cx.focus_handle();
        focus.focus(window, cx);

        let sub = cx.subscribe_in(&filter, window, |this, _, ev, _window, cx| {
            if matches!(ev, InputEvent::Change) {
                let q = this.filter.read(cx).value().to_string();
                this.drawer.filter_text = q;
                cx.notify();
            }
        });

        let mut this = Self {
            _sub: sub,
            db,
            surahs,
            divisions,
            total,
            page,
            zoom: 1.0,
            sel: None,
            hover: None,
            bookmarks: ui.bookmarks,
            pages,
            page_data: HashMap::new(),
            ayahs: HashMap::new(),
            focus,
            filter,
            drawer: drawer::State::new(),
            cmd,
            palette_items: Vec::new(),
            pager_until: Instant::now(),
            dms_dark: ui.dark,
        };
        this.load_page_data(this.page, cx);
        this.prefetch_visible(cx);
        this
    }

    // ---------- данные ----------

    fn visible_pages(&self) -> Vec<u16> {
        let mut v = vec![self.page];
        if self.spread_w() && self.page < self.total {
            v.push(self.page + 1);
        }
        v
    }

    /// Ширина доступной области (без топбара).
    fn avail(&self, window: &Window) -> Size<Pixels> {
        let s = window.viewport_size();
        size(s.width, (s.height - TOPBAR).max(px(100.)))
    }

    fn spread_w(&self) -> bool {
        // разворот решается в render по фактической ширине окна
        true
    }

    fn spread_on(&self, window: &Window) -> bool {
        self.zoom == 1.0 && f32::from(self.avail(window).width) >= SPREAD_MIN_W
    }

    pub fn step(&self, window: &Window) -> u16 {
        if self.spread_on(window) {
            2
        } else {
            1
        }
    }

    pub fn load_page_data(&mut self, page: u16, cx: &mut Context<Self>) {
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
            cx.notify();
        }
    }

    fn prefetch_visible(&mut self, cx: &mut Context<Self>) {
        let pages = self.pages.clone();
        let mut want: Vec<u16> = Vec::new();
        for p in self.visible_pages() {
            want.extend([p.saturating_sub(2), p, p + 1, p + 2]);
        }
        want.retain(|&p| (1..=self.total).contains(&p));
        pages.update(cx, |pc, cx| pc.prefetch(&want, cx));
    }

    #[cfg(test)]
    pub fn pages_handle(&self) -> &Entity<Pages> {
        &self.pages
    }

    pub fn surah_name(&self, id: u8) -> String {
        self.surahs
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.name_ru.clone())
            .unwrap_or_default()
    }

    /// Сура, которая открыта на текущей странице.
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

    // ---------- действия ----------

    pub fn go_page(&mut self, page: u16, cx: &mut Context<Self>) {
        let page = page.clamp(1, self.total);
        if page == self.page {
            return;
        }
        self.page = page;
        self.sel = None;
        self.load_page_data(page, cx);
        if self.spread_w() && page < self.total {
            self.load_page_data(page + 1, cx);
        }
        self.prefetch_visible(cx);
        self.save();
        cx.notify();
    }

    fn on_next_page(&mut self, _: &NextPage, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.step(window);
        let n = (self.page + step).min(self.total);
        self.go_page(n, cx);
    }

    fn on_prev_page(&mut self, _: &PrevPage, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.step(window);
        let n = self.page.saturating_sub(step).max(1);
        self.go_page(n, cx);
    }

    fn on_next_ayah(&mut self, _: &NextAyah, window: &mut Window, cx: &mut Context<Self>) {
        let cur = self.sel.or(self.hover);
        let list = self.ayahs.get(&self.page).cloned().unwrap_or_default();
        let idx = cur.and_then(|k| list.iter().position(|&a| a == k));
        match idx {
            Some(i) if i + 1 < list.len() => {
                let k = list[i + 1];
                self.select_ayah(k, window, cx);
            }
            _ => {
                self.on_next_page(&NextPage, window, cx);
            }
        }
    }

    fn on_prev_ayah(&mut self, _: &PrevAyah, window: &mut Window, cx: &mut Context<Self>) {
        let cur = self.sel.or(self.hover);
        let list = self.ayahs.get(&self.page).cloned().unwrap_or_default();
        let idx = cur.and_then(|k| list.iter().position(|&a| a == k));
        match idx {
            Some(i) if i > 0 => {
                let k = list[i - 1];
                self.select_ayah(k, window, cx);
            }
            _ => {
                self.on_prev_page(&PrevPage, window, cx);
            }
        }
    }

    pub fn select_ayah(
        &mut self,
        k: (u8, u16),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.sel == Some(k) {
            // повторный клик — закрыть
            window.close_dialog(cx);
            self.sel = None;
            cx.notify();
            return;
        }
        self.sel = Some(k);
        self.show_ayah_modal(k, window, cx);
        cx.notify();
    }

    /// Модалка аята по центру: арабский → смысловой перевод → тафсир.
    pub fn show_ayah_modal(
        &mut self,
        k: (u8, u16),
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        // клик по аяту закрывает сайдбар
        if window.has_active_sheet(_cx) {
            window.close_sheet(_cx);
        }
        let data = self.db.ayah(k.0, k.1).ok().flatten();
        let Some(data) = data else { return };
        let _name = self.surah_name(k.0);
        let marked = self.bookmarks.contains(&k);
        let this = _cx.entity();

        window.open_dialog(_cx, move |dialog, _window, cx| {
            let acc = cx.theme().accent;
            let muted = cx.theme().muted_foreground;
            let t = this.read(cx);
            let marked_now = t.bookmarks.contains(&k);
            dialog
                .width(px(560.))
                .on_close({
                    let this = this.clone();
                    move |_, _, cx| {
                        this.update(cx, |m, cx| {
                            m.sel = None;
                            cx.notify();
                        });
                    }
                })
                .child(
                    v_flex()
                        .id("ayah-scroll")
                        .gap_4()
                        .max_h(px(540.))
                        .overflow_y_scroll()
                        .child(
                            // арабский — Amiri, справа налево
                            v_flex()
                                .items_end()
                                .text_size(rems(1.55))
                                .line_height(rems(2.4))
                                .child(Label::new(data.text.clone()).font_family("Amiri Quran")),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    Label::new("Смысловой перевод")
                                        .text_size(px(10.))
                                        .text_color(acc),
                                )
                                .child(Label::new(data.translation.clone()).text_color(muted)),
                        )
                        .when_some(data.tafsir.clone(), |el, tafsir| {
                            el.child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        Label::new("Тафсир ас-Саади")
                                            .text_size(px(10.))
                                            .text_color(acc),
                                    )
                                    .child(Label::new(tafsir).text_color(muted)),
                            )
                        }),
                )
                .child(
                    h_flex().gap_2().child(
                        h_flex()
                            .flex_1()
                            .gap_2()
                            .child(
                                Button::new("mark")
                                    .ghost()
                                    .icon(Icon::new(if marked_now {
                                        IconName::StarFill
                                    } else {
                                        IconName::Star
                                    }))
                                    .label(if marked_now { "В избранном" } else { "В избранное" })
                                    .on_click({
                                        let this = this.clone();
                                        move |_, window, cx| {
                                            this.update(cx, |m, cx| {
                                                m.toggle_bookmark(k);
                                                cx.notify();
                                            });
                                            window.push_notification(
                                                Notification::new().title(
                                                    if marked { "Убрано из избранного" } else { "Добавлено в избранное" },
                                                ),
                                                cx,
                                            );
                                        }
                                    }),
                            )
                            .child(
                                Button::new("copy")
                                    .ghost()
                                    .icon(Icon::new(IconName::Copy))
                                    .label("Скопировать")
                                    .on_click({
                                        let this = this.clone();
                                        move |_, window, cx| {
                                            let text = this.read(cx).clipboard_text(k);
                                            cx.write_to_clipboard(
                                                gpui_kit::ClipboardItem::new_string(text),
                                            );
                                            window.push_notification(
                                                Notification::new().title("Скопировано"),
                                                cx,
                                            );
                                        }
                                    }),
                            ),
                    )
                    .child(
                        Button::new("close")
                            .label("Закрыть")
                            .on_click({
                                let this = this.clone();
                                move |_, window, cx| {
                                    this.update(cx, |m, cx| {
                                        m.sel = None;
                                        cx.notify();
                                    });
                                    window.close_dialog(cx);
                                }
                            }),
                    ),
                )
        });
    }

    pub fn clipboard_text(&self, k: (u8, u16)) -> String {
        let name = self.surah_name(k.0);
        self.db
            .ayah(k.0, k.1)
            .ok()
            .flatten()
            .map(|a| quran_core::ayah_clipboard(&a, &name))
            .unwrap_or_default()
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

    fn on_toggle_drawer(
        &mut self,
        _: &ToggleDrawer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_sheet(cx) {
            self.close_drawer(window, cx);
        } else {
            self.open_drawer(window, cx);
        }
    }

    pub fn open_drawer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // открытие сайдбара закрывает модалку аята
        if window.has_active_dialog(cx) {
            window.close_dialog(cx);
            self.sel = None;
        }
        let this = cx.entity();
        drawer::open(&this, window, cx);
        cx.notify();
    }

    pub fn close_drawer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drawer.save_offset(self.page);
        window.close_sheet(cx);
        cx.notify();
    }

    fn on_escape(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            window.close_dialog(cx);
            self.sel = None;
            cx.notify();
        } else if window.has_active_sheet(cx) {
            self.close_drawer(window, cx);
        } else if self.sel.is_some() {
            window.close_dialog(cx);
            self.sel = None;
            cx.notify();
        }
    }

    fn on_open_palette(
        &mut self,
        _: &OpenPalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        palette::open(self, window, cx);
    }

    fn on_zoom_in(&mut self, _: &ZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom = (self.zoom + 0.15).min(2.5);
        cx.notify();
    }

    fn on_zoom_out(&mut self, _: &ZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom = (self.zoom - 0.15).max(0.6);
        cx.notify();
    }

    fn on_zoom_reset(&mut self, _: &ZoomReset, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom = 1.0;
        cx.notify();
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

    // ---------- отрисовка ----------

    fn render_titlebar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let dark = cx.theme().mode.is_dark();

        let name = self
            .active_surah()
            .map(|id| self.surah_name(id))
            .unwrap_or_else(|| "Коран".into());

        TitleBar::new().child(
            h_flex()
                .flex_1()
                .items_center()
                .gap_2()
                .px_2()
                .child(
                    Button::new("drawer-toggle")
                        .ghost()
                        .icon(Icon::new(IconName::PanelLeft))
                        .tooltip("Сайдбар · Ctrl+B")
                        .on_click(cx.listener(|m, _: &ClickEvent, window, cx| {
                            if window.has_active_sheet(cx) {
                                m.close_drawer(window, cx);
                            } else {
                                m.open_drawer(window, cx);
                            }
                        })),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .text_size(px(12.5))
                        .child(Label::new(name).text_color(fg))
                        .child(
                            Label::new(format!("· стр. {}", self.page))
                                .text_color(muted)
                                .font_features(tnum()),
                        ),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("palette")
                                .ghost()
                                .icon(Icon::new(IconName::Search))
                                .tooltip("Поиск · Ctrl+K")
                                .on_click(cx.listener(|m, _: &ClickEvent, window, cx| {
                                    palette::open(m, window, cx);
                                })),
                        )
                        .child(
                            Button::new("theme")
                                .ghost()
                                .icon(Icon::new(if dark {
                                    IconName::Moon
                                } else {
                                    IconName::Sun
                                }))
                                .tooltip(if dark { "Тёмная тема" } else { "Светлая тема" })
                                .on_click(cx.listener(|m, _: &ClickEvent, _window, cx| {
                                    let dark = crate::toggle_theme(cx);
                                    m.dms_dark = dark;
                                    m.save();
                                    cx.notify();
                                })),
                        ),
                ),
        )
    }

    fn render_reading(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let bg = cx.theme().background;
        let accent = cx.theme().accent;
        let avail = self.avail(window);
        let spread = self.spread_on(window);

        // какие страницы на экране: текущая СПРАВА, следующая СЛЕВА (RTL-книга)
        let pages: Vec<u16> = if spread && self.page < self.total {
            vec![self.page + 1, self.page]
        } else {
            vec![self.page]
        };

        let img = self.pages.read(cx).get(self.page);
        let aspect = img
            .as_ref()
            .map(|i| i.w as f32 / i.h as f32)
            .unwrap_or(1200. / 1837.);

        let gap = px(28.);
        let mut ph = avail.height * 0.92 * self.zoom;
        let max_by_w = if spread {
            (avail.width - gap * 3.) / 2. / aspect
        } else {
            avail.width * 0.94 / aspect
        };
        ph = ph.min(max_by_w);
        let pw = ph * aspect;

        let hover = self.hover;
        let sel = self.sel;
        let pager_visible = Instant::now() < self.pager_until;

        let mut area = h_flex()
            .id("reading")
            .flex_1()
            .relative()
            .overflow_hidden()
            .bg(bg)
            .on_mouse_move(cx.listener(|m, _: &MouseMoveEvent, _window, cx| {
                m.show_pager(cx);
            }))
            .justify_center()
            .items_center()
            .gap(gap);

        for &p in pages.iter() {
            let pd = self.page_data.get(&p).cloned();
            let img = self.pages.read(cx).get(p);
            area = area.child(self.page_div(p, pw, ph, pd, img, hover, sel, accent, window, cx));
        }

        // прогресс чтения — тонкая линия внизу
        let progress = self.page as f32 / self.total as f32;
        let bottom = v_flex()
            .absolute()
            .bottom_0()
            .left_0()
            .w(DefiniteLength::Fraction(progress))
            .h(px(2.))
            .bg(accent.opacity(0.85));

        // пейджер поверх всего: «587 / 604» — появляется с мягким всплытием
        let chip = pager_visible.then(|| {
            let muted = cx.theme().muted_foreground;
            let chip_bg = cx.theme().popover;
            let chip_bd = cx.theme().border;
            div()
                .absolute()
                .bottom_4()
                .left(px((f32::from(avail.width) / 2. - 52.).max(8.)))
                .w(px(104.))
                .py_1()
                .rounded(px(6.))
                .bg(chip_bg)
                .border_1()
                .border_color(chip_bd)
                .flex()
                .justify_center()
                .text_size(px(12.))
                .text_color(muted)
                .font_features(tnum())
                .child(format!("{} / {}", self.page, self.total))
                .with_animation(
                    "pager",
                    Animation::new(Duration::from_millis(180))
                        .with_easing(ease_out_quint()),
                    |el, delta| {
                        el.opacity(delta)
                            .bottom(px(16. + 4. * (1. - delta)))
                    },
                )
        });

        div()
            .relative()
            .size_full()
            .child(area)
            .child(bottom)
            .when_some(chip, |el, c| el.child(c))
    }
}

impl Render for Mushaf {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.load_page_data(self.page, cx);
        let spread = self.spread_on(window);
        if spread && self.page < self.total {
            self.load_page_data(self.page + 1, cx);
        }

        let bg = cx.theme().background;
        let fg = cx.theme().foreground;
        div()
            .id("root")
            .size_full()
            .flex_col()
            .bg(bg)
            .text_color(fg)
            .font_family("Inter")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_next_page))
            .on_action(cx.listener(Self::on_prev_page))
            .on_action(cx.listener(Self::on_next_ayah))
            .on_action(cx.listener(Self::on_prev_ayah))
            .on_action(cx.listener(Self::on_toggle_drawer))
            .on_action(cx.listener(Self::on_open_palette))
            .on_action(cx.listener(Self::on_escape))
            .on_action(cx.listener(Self::on_zoom_in))
            .on_action(cx.listener(Self::on_zoom_out))
            .on_action(cx.listener(Self::on_zoom_reset))
            .child(self.render_titlebar(window, cx))
            .child(self.render_reading(window, cx))
    }
}

impl Mushaf {
    /// Одна страница: бумага, свечение в тёмной теме, подсветка аятов.
    #[allow(clippy::too_many_arguments)]
    fn page_div(
        &mut self,
        p: u16,
        pw: Pixels,
        ph: Pixels,
        pd: Option<Rc<PageData>>,
        img: Option<Arc<PageImg>>,
        hover: Option<(u8, u16)>,
        sel: Option<(u8, u16)>,
        accent: Hsla,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let dark = cx.theme().mode.is_dark();
        let edge = img.as_ref().map(|i| i.edge).unwrap_or((250, 249, 246));
        let paper = Rgba {
            r: edge.0 as f32 / 255.,
            g: edge.1 as f32 / 255.,
            b: edge.2 as f32 / 255.,
            a: 1.0,
        };
        // свечение: тень цвета кромки под страницей, снаружи её границ
        let glow_blur = pw * GLOW_FRACTION;

        let mut page = div()
            .id(("page", p as usize))
            .relative()
            .w(pw).h(ph)
            .rounded(px(2.))
            .bg(paper)
            .overflow_hidden();

        if dark {
            // тёмная тема: страница мягко сливается с фоном через свечение
            page = page.shadow(vec![
                gpui_kit::BoxShadow::new(px(0.), px(0.), paper.into())
                    .blur_radius(glow_blur)
                    .spread_radius(px(2.)),
                gpui_kit::BoxShadow::new(px(0.), px(6.), paper.opacity(0.55).into())
                    .blur_radius(glow_blur * 0.5)
                    .spread_radius(px(1.)),
            ]);
        } else {
            // светлая тема: только тихая тень, без свечения
            page = page.shadow(vec![gpui_kit::BoxShadow::new(
                px(0.),
                px(2.),
                rgba(0x00000040).into(),
            )
            .blur_radius(px(8.))
            .spread_radius(px(-4.))]);
        }

        // сама страница — картинка не меняется и не перекрывается
        let content: AnyElement = match &img {
            Some(i) => {
                let src: Arc<RenderImage> = i.render.clone();
                img_el(src)
            }
            None => div().size_full().into_any_element(),
        };
        page = page.child(content);

        // клик по пустому месту страницы закрывает модалку
        page = page.on_mouse_down(
            MouseButton::Left,
            cx.listener(|m, _: &MouseDownEvent, window, cx| {
                if m.sel.is_some() {
                    window.close_dialog(cx);
                    m.sel = None;
                    cx.notify();
                }
            }),
        );

        // подсветка аятов поверх бумаги
        if let Some(pd) = pd {
            let mut kids: Vec<AnyElement> = Vec::with_capacity(pd.segments.len());
            for seg in &pd.segments {
                let k = (seg.surah, seg.ayah);
                let is_sel = sel == Some(k);
                let is_hover = hover == Some(k) && !is_sel;
                let x0 = pw * seg.x0 as f32;
                let y0 = ph * seg.y0 as f32;
                let x1 = pw * seg.x1 as f32;
                let y1 = ph * seg.y1 as f32;
                let r = div()
                    .id(("ayah", (k.0 as usize * 3000 + k.1 as usize)))
                    .absolute()
                    .left(x0)
                    .top(y0)
                    .w((x1 - x0).max(px(2.)))
                    .h((y1 - y0).max(px(2.)))
                    .rounded(px(3.))
                    .when(is_sel, |el| {
                        el.bg(accent.opacity(0.16))
                            .border_1()
                            .border_color(accent.opacity(0.55))
                    })
                    .when(is_hover, |el| el.bg(accent.opacity(0.07)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |m, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            m.select_ayah(k, window, cx);
                        }),
                    )
                    .on_hover(cx.listener(move |m, hovered: &bool, _, cx| {
                        let h = if *hovered { Some(k) } else { None };
                        if m.hover != h {
                            m.hover = h;
                            cx.notify();
                        }
                    }));
                kids.push(r.into_any_element());
            }
            page = page.children(kids);
        }

        page
    }
}

/// Tabular figures: числа в столбик не «пляшут» (Inter `tnum`).
pub fn tnum() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}

/// Картинка страницы: точный размер, без искажений.
fn img_el(src: Arc<RenderImage>) -> AnyElement {
    gpui_kit::img(src)
        .size_full()
        .object_fit(ObjectFit::Fill)
        .into_any_element()
}
