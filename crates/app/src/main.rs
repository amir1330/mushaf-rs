mod icons;
mod page;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::font::{Family, Stretch, Style as FontStyle, Weight};
use iced::keyboard::key::Named;
use iced::keyboard::{Event as KeyEvent, Key};
use iced::widget::canvas::{self, Canvas};
use iced::widget::image::Handle;
use iced::widget::text::Span;
use iced::widget::{
    button, column, container, image, mouse_area, responsive, rich_text, row, scrollable, space,
    text, text_input, Column, Row, Stack,
};
use iced::{
    self, Alignment, Color, ContentFit, Element, Font, Length, Padding, Point, Rectangle, Shadow,
    Size, Subscription, Task, Theme, Vector,
};
use quran_model::{AyahData, Division, Divisions, PageData, SearchHit, Segment, Surah};
use quran_server::db_path;

const ARABIC: Font = Font {
    family: Family::Name("Amiri Quran"),
    weight: Weight::Normal,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

const UI: Font = Font {
    family: Family::Name("Inter"),
    weight: Weight::Normal,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};
const UI_MED: Font = Font {
    family: Family::Name("Inter"),
    weight: Weight::Medium,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};
const UI_SEMI: Font = Font {
    family: Family::Name("Inter"),
    weight: Weight::Semibold,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

const SEARCH_ID: &str = "palette-search";
const CARD_MAX: f32 = 900.0;
const TOPBAR_H: f32 = 52.0;
const PANEL_W: f32 = 440.0;
const DRAWER_W: f32 = 400.0;
const BAR_TIME: Duration = Duration::from_millis(2400);

// ---------------------------------------------------------------- palette

#[derive(Clone, Copy)]
struct Pal {
    bg: Color,
    surf: Color,
    surf2: Color,
    bd: Color,
    bd2: Color,
    tx: Color,
    mu: Color,
    mu2: Color,
    acc: Color,
    acc_a: Color,
    gold: Color,
    hov: Color,
    act: Color,
    scrim: Color,
    paper: Color,
}

fn c8(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba8(r, g, b, 1.0)
}
fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, a)
}

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: c8(0x0F, 0x10, 0x11),
            surf: c8(0x16, 0x17, 0x1A),
            surf2: c8(0x1C, 0x1D, 0x21),
            bd: c8(0x26, 0x28, 0x2D),
            bd2: c8(0x2F, 0x32, 0x38),
            tx: c8(0xED, 0xEE, 0xF0),
            mu: c8(0x86, 0x8B, 0x94),
            mu2: c8(0x5E, 0x63, 0x6B),
            acc: c8(0x6F, 0xB7, 0xA8),
            acc_a: rgba(0x6F, 0xB7, 0xA8, 0.22),
            gold: c8(0xC8, 0xA3, 0x4F),
            hov: rgba(0xFF, 0xFF, 0xFF, 0.045),
            act: rgba(0xFF, 0xFF, 0xFF, 0.08),
            scrim: rgba(0, 0, 0, 0.55),
            paper: c8(0xF1, 0xEB, 0xDA),
        }
    } else {
        Pal {
            bg: c8(0xED, 0xEC, 0xE8),
            surf: c8(0xFB, 0xFB, 0xF9),
            surf2: c8(0xF3, 0xF2, 0xEE),
            bd: c8(0xDE, 0xDC, 0xD6),
            bd2: c8(0xCF, 0xCD, 0xC6),
            tx: c8(0x1C, 0x1D, 0x1F),
            mu: c8(0x6B, 0x70, 0x78),
            mu2: c8(0x9A, 0x9E, 0xA5),
            acc: c8(0x2D, 0x7A, 0x6B),
            acc_a: rgba(0x2D, 0x7A, 0x6B, 0.20),
            gold: c8(0x98, 0x74, 0x1F),
            hov: rgba(0, 0, 0, 0.04),
            act: rgba(0, 0, 0, 0.07),
            scrim: rgba(18, 20, 22, 0.38),
            paper: c8(0xFF, 0xFC, 0xF2),
        }
    }
}

// ---------------------------------------------------------------- styles

fn flat(p: Pal) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_t, status| {
        let bg = match status {
            button::Status::Hovered => Some(p.hov.into()),
            button::Status::Pressed => Some(p.act.into()),
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: p.mu,
            border: iced::Border {
                radius: 7.0.into(),
                ..iced::Border::default()
            },
            ..button::Style::default()
        }
    }
}

fn side_tab_style(p: Pal) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_t, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => Some(p.surf.into()),
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: p.mu,
            border: iced::Border {
                radius: iced::border::Radius {
                    top_left: 0.0,
                    top_right: 8.0,
                    bottom_right: 8.0,
                    bottom_left: 0.0,
                },
                ..iced::Border::default()
            },
            ..button::Style::default()
        }
    }
}

fn page_card(p: Pal, dark: bool) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_t| container::Style {
        background: Some(p.paper.into()),
        border: iced::Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 2.0.into(),
        },
        shadow: Shadow {
            color: if dark {
                Color::from_rgba(0.0, 0.0, 0.0, 0.55)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.16)
            },
            offset: Vector::new(0.0, 14.0),
            blur_radius: 40.0,
        },
        ..container::Style::default()
    }
}

fn panel_style(p: Pal) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_t| container::Style {
        background: Some(p.surf.into()),
        text_color: Some(p.tx),
        border: iced::Border {
            color: p.bd,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

fn drawer_style(p: Pal) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_t| container::Style {
        background: Some(p.surf.into()),
        text_color: Some(p.tx),
        border: iced::Border {
            color: p.bd,
            width: 1.0,
            radius: 0.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: Vector::new(10.0, 0.0),
            blur_radius: 32.0,
        },
        ..container::Style::default()
    }
}

fn card_style(p: Pal) -> impl Fn(&Theme) -> container::Style + 'static {
    move |_t| container::Style {
        background: Some(p.surf.into()),
        text_color: Some(p.tx),
        border: iced::Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 32.0,
        },
        ..container::Style::default()
    }
}

fn input_style(
    p: Pal,
) -> impl Fn(&Theme, iced::widget::text_input::Status) -> iced::widget::text_input::Style + 'static
{
    move |_t, status| {
        let border = match status {
            iced::widget::text_input::Status::Focused { .. } => p.acc,
            _ => p.bd,
        };
        iced::widget::text_input::Style {
            background: p.bg.into(),
            border: iced::Border {
                color: border,
                width: 1.0,
                radius: 8.0.into(),
            },
            icon: p.mu,
            placeholder: p.mu2,
            value: p.tx,
            selection: p.acc_a,
        }
    }
}

// ---------------------------------------------------------------- state

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Surahs,
    Juz,
    Hizb,
}

#[derive(Debug, Clone)]
enum Msg {
    PrevPage,
    NextPage,
    GotoPage(u16),
    Select(u8, u16),
    GotoRef(u8, u16),
    Back,
    ClosePanel,
    ToggleDrawer,
    Tab(Tab),
    Filter(String),
    TogglePalette,
    Query(String),
    QuerySubmit,
    CloseModals,
    ToggleSettings,
    SetDark(bool),
    ToggleSpread,
    ToggleBookmark,
    Copy,
    Noop,
    StageClick,
    Cursor(Point),
    Tick,
    Window((iced::window::Id, iced::window::Event)),
    Key(KeyEvent),
}

#[derive(Clone, Copy)]
struct Nav {
    page: u16,
    selected: Option<(u8, u16)>,
}

struct App {
    db: quran_server::Db,
    surahs: Vec<Surah>,
    divisions: Divisions,
    total_pages: u16,

    page: u16,
    spread: bool,
    dark: bool,

    selected: Option<(u8, u16)>,
    ayah: Option<AyahData>,
    panel: bool,

    drawer: bool,
    tab: Tab,
    filter: String,

    palette: bool,
    query: String,
    hits: Vec<SearchHit>,

    settings: bool,

    pages: HashMap<u16, PageData>,
    images: HashMap<u16, Handle>,
    bookmarks: Vec<(u8, u16, u16)>,
    back: Vec<Nav>,

    cursor: Option<Point>,
    window: Size,
    bar_shown: bool,
    bar_until: Instant,
    pager_shown: bool,
    pager_until: Instant,
}

impl App {
    fn boot() -> App {
        let db = quran_server::Db::open(&db_path()).unwrap_or_else(|e| {
            panic!(
                "не удалось открыть {}: {e}\nзапустите quran-seed",
                db_path().display()
            )
        });
        let surahs = db.surahs().unwrap_or_default();
        let divisions = db.divisions().unwrap_or(Divisions {
            juz: Vec::new(),
            hizb: Vec::new(),
        });
        let total_pages = db.total_pages;
        let saved = load_state();
        let mut app = App {
            db,
            surahs,
            divisions,
            total_pages,
            page: saved.page.clamp(1, total_pages),
            spread: saved.spread,
            dark: saved.dark,
            selected: None,
            ayah: None,
            panel: false,
            drawer: false,
            tab: Tab::Surahs,
            filter: String::new(),
            palette: false,
            query: String::new(),
            hits: Vec::new(),
            settings: false,
            pages: HashMap::new(),
            images: HashMap::new(),
            bookmarks: saved.bookmarks,
            back: Vec::new(),
            cursor: None,
            window: Size::new(1360.0, 900.0),
            bar_shown: true,
            bar_until: Instant::now() + BAR_TIME,
            pager_shown: false,
            pager_until: Instant::now(),
        };
        app.ensure_page();
        app
    }

    fn pal(&self) -> Pal {
        pal(self.dark)
    }

    fn show_bar(&mut self) {
        self.bar_shown = true;
        self.bar_until = Instant::now() + BAR_TIME;
    }

    fn ensure_page(&mut self) {
        let page = self.page;
        self.ensure(page);
        if self.spread {
            let (a, b) = self.spread_pair();
            self.ensure(a);
            self.ensure(b);
        }
    }

    fn ensure(&mut self, page: u16) {
        if page == 0 || page > self.total_pages {
            return;
        }
        if !self.pages.contains_key(&page) {
            if let Ok(Some(d)) = self.db.page(page) {
                self.pages.insert(page, d);
            }
        }
        if !self.images.contains_key(&page) {
            if let Some(h) = load_page_image(page) {
                self.images.insert(page, h);
                self.evict_images();
            }
        }
    }

    fn evict_images(&mut self) {
        if self.images.len() <= 8 {
            return;
        }
        let current = self.page;
        let mut ids: Vec<u16> = self.images.keys().copied().collect();
        ids.sort_by_key(|p| p.abs_diff(current));
        for p in ids.into_iter().skip(6) {
            if p != current {
                self.images.remove(&p);
            }
        }
    }

    fn spread_pair(&self) -> (u16, u16) {
        let p = self.page;
        if self.total_pages < 2 {
            return (p, p);
        }
        if p == 1 {
            (1, 2)
        } else if p % 2 == 0 {
            (p, (p + 1).min(self.total_pages))
        } else {
            (p - 1, p)
        }
    }

    fn visible_pages(&self) -> Vec<u16> {
        if self.spread {
            let (a, b) = self.spread_pair();
            if a == b {
                vec![a]
            } else {
                vec![a, b]
            }
        } else {
            vec![self.page]
        }
    }

    fn data(&self, page: u16) -> Option<&PageData> {
        self.pages.get(&page)
    }

    fn surah_name(&self, id: u8) -> &str {
        self.surahs
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.name_ru.as_str())
            .unwrap_or("")
    }

    fn page_label(&self) -> String {
        let pages = self.visible_pages();
        if pages.len() == 2 {
            format!("стр. {}–{}", pages[0], pages[1])
        } else {
            format!("стр. {}", pages[0])
        }
    }

    fn surah_title(&self) -> String {
        let mut names: Vec<String> = Vec::new();
        for p in self.visible_pages() {
            if let Some(d) = self.data(p) {
                for ps in &d.surahs {
                    let name = self.surah_name(ps.id).to_string();
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
        }
        if names.is_empty() {
            "Коран".to_string()
        } else {
            names.join(", ")
        }
    }

    fn set_page(&mut self, page: u16) {
        let page = page.clamp(1, self.total_pages);
        if page == self.page {
            return;
        }
        self.page = page;
        self.selected = None;
        self.ayah = None;
        self.panel = false;
        self.ensure_page();
        self.save();
    }

    fn prev_page(&mut self) {
        let step = if self.spread { 2 } else { 1 };
        self.set_page(self.page.saturating_sub(step).max(1));
    }

    fn next_page(&mut self) {
        let step = if self.spread { 2 } else { 1 };
        self.set_page((self.page + step).min(self.total_pages));
    }

    fn select(&mut self, s: u8, a: u16) {
        if let Ok(Some(p)) = self.db.page_of_ayah(s, a) {
            if p != self.page {
                self.page = p.clamp(1, self.total_pages);
                self.ensure_page();
            }
        }
        self.selected = Some((s, a));
        self.panel = true;
        self.ayah = self.db.ayah(s, a).ok().flatten();
        self.save();
    }

    fn goto_ayah(&mut self, s: u8, a: u16) {
        if self.selected.is_some() {
            self.back.push(Nav {
                page: self.page,
                selected: self.selected,
            });
        }
        self.select(s, a);
    }

    fn go_back(&mut self) {
        if let Some(nav) = self.back.pop() {
            self.page = nav.page;
            self.ensure_page();
            if let Some((s, a)) = nav.selected {
                self.selected = Some((s, a));
                self.panel = true;
                self.ayah = self.db.ayah(s, a).ok().flatten();
            } else {
                self.selected = None;
                self.ayah = None;
                self.panel = false;
            }
            self.save();
        }
    }

    fn step_ayah(&mut self, dir: i32) {
        let pages = self.visible_pages();
        let mut seen: Vec<(u8, u16)> = Vec::new();
        for p in pages {
            if let Some(d) = self.data(p) {
                for seg in &d.segments {
                    let k = (seg.surah, seg.ayah);
                    if !seen.contains(&k) {
                        seen.push(k);
                    }
                }
            }
        }
        if seen.is_empty() {
            return;
        }
        let idx = self
            .selected
            .and_then(|sel| seen.iter().position(|k| *k == sel));
        let next = match (idx, dir) {
            (Some(i), 1) => (i + 1).min(seen.len() - 1),
            (Some(i), -1) => i.saturating_sub(1),
            (None, _) => 0,
            _ => 0,
        };
        let (s, a) = seen[next];
        self.select(s, a);
    }

    fn toggle_bookmark(&mut self) {
        let Some((s, a)) = self.selected else {
            return;
        };
        if let Some(i) = self
            .bookmarks
            .iter()
            .position(|&(bs, ba, _)| bs == s && ba == a)
        {
            self.bookmarks.remove(i);
        } else {
            self.bookmarks.push((s, a, self.page));
        }
        self.save();
    }

    fn is_bookmarked(&self) -> bool {
        match self.selected {
            Some((s, a)) => self.bookmarks.iter().any(|&(bs, ba, _)| bs == s && ba == a),
            None => false,
        }
    }

    fn copy(&self) -> Task<Msg> {
        let Some(ay) = &self.ayah else {
            return Task::none();
        };
        let mut out = format!("{}\n{}", ay.text, ay.translation);
        out.push_str(&format!("\nКоран, {}:{}", ay.surah, ay.ayah));
        iced::clipboard::write(out)
    }

    fn save(&self) {
        let state = Persist {
            page: self.page,
            dark: self.dark,
            spread: self.spread,
            bookmarks: self.bookmarks.clone(),
        };
        if let Some(path) = state_path() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(json) = serde_json::to_vec_pretty(&state) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    fn run_search(&mut self) {
        let q = self.query.trim();
        if q.chars().count() < 2 {
            self.hits.clear();
            return;
        }
        self.hits = self.db.search(q, 12).unwrap_or_default();
    }

    fn submit_query(&mut self) {
        let q = self.query.trim().to_string();
        if q.is_empty() {
            return;
        }
        if let Some((s, a)) = parse_ref(&q) {
            self.palette = false;
            self.goto_ayah(s, a);
            return;
        }
        let lower = q.to_lowercase();
        if let Some(rest) = lower
            .strip_prefix("page ")
            .or_else(|| lower.strip_prefix("стр "))
        {
            if let Ok(p) = rest.trim().parse::<u16>() {
                self.palette = false;
                self.set_page(p);
                return;
            }
        }
        if let Ok(p) = lower.parse::<u16>() {
            if p >= 1 && p <= self.total_pages {
                self.palette = false;
                self.set_page(p);
                return;
            }
        }
        if let Some(h) = self.hits.first() {
            let (s, a) = (h.surah, h.ayah);
            self.palette = false;
            self.goto_ayah(s, a);
            return;
        }
    }

    // ------------------------------------------------------------ view

    fn view(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let mut stage_stack = Stack::new().push(self.stage());
        if self.bar_shown {
            stage_stack = stage_stack.push(self.top_bar_layer());
        }
        stage_stack = stage_stack.push(self.side_tab_layer());
        stage_stack = stage_stack.push(self.progress_layer());
        if self.pager_shown {
            stage_stack = stage_stack.push(self.pager_layer());
        }
        let stage: Element<'_, Msg> = stage_stack.into();

        let base: Element<'_, Msg> = if self.panel && self.ayah.is_some() {
            container(
                row![stage, self.panel_view()]
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            stage
        };

        let mut layers = Stack::new().push(base);
        if self.drawer {
            layers = layers.push(self.drawer_layer());
        }
        if self.palette {
            layers = layers.push(self.palette_layer());
        }
        if self.settings {
            layers = layers.push(self.settings_layer());
        }
        let _ = p;
        layers.into()
    }

    fn stage(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let selected = self.selected;
        let pages = self.visible_pages();
        let loaded: Vec<(u16, &PageData, &Handle)> = pages
            .iter()
            .filter_map(|pg| Some((*pg, self.data(*pg)?, self.images.get(pg)?)))
            .collect();
        let count = loaded.len().max(1);
        let handles: Vec<(Handle, &[Segment])> = loaded
            .iter()
            .map(|(_, data, handle)| ((*handle).clone(), data.segments.as_slice()))
            .collect();

        let content = responsive(move |size| {
            let n = count as f32;
            let gap = if n > 1.0 { 18.0 } else { 0.0 };
            let max_w = (size.width - 32.0 - gap * (n - 1.0)) / n;
            let max_h = size.height - 56.0;
            let w = CARD_MAX
                .min(max_w)
                .min(max_h * page::PAGE_ASPECT)
                .max(160.0);
            let h = w / page::PAGE_ASPECT;

            let mut cards = Row::new().spacing(gap).align_y(Alignment::Center);
            for (handle, segments) in handles.iter().rev() {
                let sheet = image(handle.clone())
                    .content_fit(ContentFit::Fill)
                    .width(Length::Fill)
                    .height(Length::Fill);
                let overlay = Canvas::new(page::PageView {
                    segments,
                    selected,
                    select_fill: p.acc_a,
                    hover_fill: p.hov,
                    hover_ring: p.acc_a,
                })
                .width(Length::Fill)
                .height(Length::Fill);
                let card = container(Stack::with_children([sheet.into(), overlay.into()]))
                    .width(Length::Fixed(w))
                    .height(Length::Fixed(h))
                    .style(page_card(p, self.dark));
                cards = cards.push(card);
            }

            container(cards)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
        });

        mouse_area(container(content).width(Length::Fill).height(Length::Fill))
            .on_press(Msg::StageClick)
            .into()
    }

    fn top_bar_layer(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let crumb = button(
            row![
                text(self.surah_title()).font(UI_MED).size(16.5).color(p.tx),
                text("·").font(UI).size(16.5).color(p.mu2),
                text(self.page_label()).font(UI).size(16.5).color(p.mu),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(34.0))
        .padding(Padding::from([0, 10]))
        .style(flat(p))
        .on_press(Msg::TogglePalette);

        let bar = container(
            row![
                crumb,
                space::horizontal(),
                icon_btn("eye", Msg::ToggleSettings, p)
            ]
            .padding(Padding {
                top: 0.0,
                right: 16.0,
                bottom: 0.0,
                left: 16.0,
            })
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(TOPBAR_H));

        container(mouse_area(bar).on_press(Msg::Noop))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Alignment::Start)
            .into()
    }

    fn side_tab_layer(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let tab = button(icons::icon("list", p.mu.scale_alpha(0.55)))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(72.0))
            .padding(0)
            .style(side_tab_style(p))
            .on_press(Msg::ToggleDrawer);
        container(tab)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::Center)
            .into()
    }

    fn progress_layer(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let ratio = self.page as f32 / self.total_pages.max(1) as f32;
        let line = Canvas::new(Progress {
            ratio,
            track: p.bd,
            fill: p.acc,
        })
        .width(Length::Fill)
        .height(Length::Fixed(2.0));
        container(
            container(line)
                .width(Length::Fill)
                .height(Length::Fixed(2.0)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::End)
        .into()
    }

    fn pager_layer(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let pill = container(
            row![
                icon_btn("chevron-left", Msg::PrevPage, p),
                text(format!("{} / {}", self.page, self.total_pages))
                    .font(UI)
                    .size(13)
                    .color(p.mu),
                icon_btn("chevron-right", Msg::NextPage, p),
            ]
            .spacing(2)
            .align_y(Alignment::Center)
            .padding(Padding::from([2, 4])),
        )
        .style(card_style(p));

        container(pill)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: 14.0,
                left: 0.0,
            })
            .into()
    }

    fn drawer_layer(&self) -> Element<'_, Msg> {
        let shade: Element<'_, Msg> = mouse_area(
            Canvas::new(Shade(self.pal().scrim))
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Msg::ToggleDrawer)
        .into();
        let drawer = self.drawer_view();
        let layer: Element<'_, Msg> = container(mouse_area(drawer).on_press(Msg::Noop))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Start)
            .into();
        Stack::with_children([shade, layer]).into()
    }

    fn panel_view(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let Some(a) = &self.ayah else {
            return space::horizontal().into();
        };

        let mut head = Row::new().spacing(8).align_y(Alignment::Center);
        head = head.push(
            row![
                text(format!("Аят {}:{}", a.surah, a.ayah))
                    .font(UI_SEMI)
                    .size(18)
                    .color(p.tx),
                text(self.surah_name(a.surah)).font(UI).size(15).color(p.mu),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
        head = head.push(space::horizontal());
        if !self.back.is_empty() {
            head = head.push(icon_btn("back", Msg::Back, p));
        }
        head = head.push(icon_btn_color(
            "bookmark",
            Msg::ToggleBookmark,
            p,
            if self.is_bookmarked() { p.acc } else { p.mu },
        ));
        head = head.push(icon_btn("copy", Msg::Copy, p));
        head = head.push(icon_btn("close", Msg::ClosePanel, p));

        let mut body = Column::new()
            .spacing(0)
            .width(Length::Fixed(PANEL_W))
            .padding(Padding {
                top: 6.0,
                right: 26.0,
                bottom: 28.0,
                left: 26.0,
            });
        body = body.push(
            container(
                text(&a.text)
                    .font(ARABIC)
                    .size(33)
                    .line_height(2.25)
                    .width(Length::Fixed(PANEL_W - 52.0))
                    .color(p.tx),
            )
            .padding(Padding {
                top: 12.0,
                right: 0.0,
                bottom: 8.0,
                left: 0.0,
            }),
        );
        body = body.push(rule(p, 12.0));
        body = body.push(label("ПЕРЕВОД · Э. КУЛИЕВ", p));
        body = body.push(
            container(
                text(&a.translation)
                    .font(UI)
                    .size(18)
                    .line_height(1.6)
                    .color(p.tx),
            )
            .padding(Padding {
                top: 8.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            }),
        );
        if let Some(tafsir) = &a.tafsir {
            body = body.push(rule(p, 18.0));
            body = body.push(label("ТАФСИР · АС-СААДИ", p));
            body = body.push(container(self.tafsir_text(tafsir)).padding(Padding {
                top: 8.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            }));
        }

        container(column![
            container(head)
                .width(Length::Fill)
                .height(Length::Fixed(60.0))
                .padding(Padding {
                    top: 0.0,
                    right: 14.0,
                    bottom: 0.0,
                    left: 26.0,
                })
                .align_y(Alignment::Center),
            rule(p, 0.0),
            scrollable(body)
                .id(iced::widget::Id::from(format!(
                    "panel-{}-{}",
                    a.surah, a.ayah
                )))
                .style(scroll_style(p))
                .height(Length::Fill),
        ])
        .width(Length::Fixed(PANEL_W))
        .height(Length::Fill)
        .style(panel_style(p))
        .into()
    }

    fn tafsir_text<'a>(&self, tafsir: &'a str) -> Element<'a, Msg> {
        let p = self.pal();
        let mut spans: Vec<Span<'a, (u8, u16)>> = Vec::new();
        let mut last = 0usize;
        let bytes = tafsir.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'(' {
                if let Some(end_rel) = tafsir[i + 1..].find(')') {
                    let end = i + 1 + end_rel;
                    if let Some((s, a)) = parse_ref(&tafsir[i + 1..end]) {
                        if last < i {
                            spans.push(Span::new(&tafsir[last..i]));
                        }
                        spans.push(
                            Span::new(format!("{}:{}", s, a))
                                .link((s, a))
                                .color(p.acc)
                                .underline(true),
                        );
                        last = end + 1;
                        i = end + 1;
                        continue;
                    }
                }
            }
            i += 1;
        }
        if last < tafsir.len() {
            spans.push(Span::new(&tafsir[last..]));
        }
        if spans.is_empty() {
            spans.push(Span::new(tafsir));
        }
        rich_text(spans)
            .size(16)
            .line_height(1.65)
            .width(Length::Fill)
            .color(p.tx.scale_alpha(0.82))
            .on_link_click(|link: (u8, u16)| Msg::GotoRef(link.0, link.1))
            .into()
    }

    fn drawer_view(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let tabs = container(
            row![
                seg_btn("Суры", Tab::Surahs, self.tab, p),
                seg_btn("Джузы", Tab::Juz, self.tab, p),
                seg_btn("Хизбы", Tab::Hizb, self.tab, p),
            ]
            .spacing(2),
        )
        .width(Length::Fill)
        .padding(2)
        .style(move |_t| container::Style {
            background: Some(p.bg.into()),
            border: iced::Border {
                color: p.bd,
                width: 1.0,
                radius: 7.0.into(),
            },
            ..container::Style::default()
        });

        let filter = text_input("Фильтр", &self.filter)
            .on_input(Msg::Filter)
            .padding(Padding::from([10, 12]))
            .size(16)
            .font(UI)
            .style(input_style(p));

        let mut list = Column::new().spacing(1).padding(Padding {
            top: 4.0,
            right: 10.0,
            bottom: 12.0,
            left: 10.0,
        });
        match self.tab {
            Tab::Surahs => {
                for s in self.surahs.iter().filter(|s| self.matches_surah(s)) {
                    list = list.push(drawer_row(
                        format!("{:02}", s.id),
                        s.name_ru.clone(),
                        s.page_start.to_string(),
                        Msg::GotoPage(s.page_start),
                        s.page_start == self.page,
                        p,
                    ));
                }
            }
            Tab::Juz => {
                for d in self
                    .divisions
                    .juz
                    .iter()
                    .filter(|d| self.matches_div(d, "Джуз"))
                {
                    list = list.push(drawer_row(
                        format!("{:02}", d.number),
                        format!("Джуз {} · {}:{}", d.number, d.surah, d.ayah),
                        d.page.to_string(),
                        Msg::GotoPage(d.page),
                        d.page == self.page,
                        p,
                    ));
                }
            }
            Tab::Hizb => {
                for d in self
                    .divisions
                    .hizb
                    .iter()
                    .filter(|d| self.matches_div(d, "Хизб"))
                {
                    list = list.push(drawer_row(
                        format!("{:02}", d.number),
                        format!("Хизб {} · {}:{}", d.number, d.surah, d.ayah),
                        d.page.to_string(),
                        Msg::GotoPage(d.page),
                        d.page == self.page,
                        p,
                    ));
                }
            }
        }

        container(column![
            container(
                row![
                    text("Навигация").font(UI_SEMI).size(18).color(p.tx),
                    space::horizontal(),
                    icon_btn("close", Msg::ToggleDrawer, p),
                ]
                .padding(Padding {
                    top: 0.0,
                    right: 14.0,
                    bottom: 0.0,
                    left: 20.0,
                })
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(60.0))
            .width(Length::Fill),
            container(column![tabs, filter].spacing(8).padding(Padding {
                top: 0.0,
                right: 12.0,
                bottom: 8.0,
                left: 12.0,
            })),
            scrollable(list).style(scroll_style(p)).height(Length::Fill),
        ])
        .width(Length::Fixed(DRAWER_W))
        .height(Length::Fill)
        .style(drawer_style(p))
        .into()
    }

    fn matches_surah(&self, s: &Surah) -> bool {
        let f = self.filter.trim().to_lowercase();
        if f.is_empty() {
            return true;
        }
        s.name_ru.to_lowercase().contains(&f)
            || s.name_ar.contains(&f)
            || s.name_en.to_lowercase().contains(&f)
            || s.id.to_string() == f
    }

    fn matches_div(&self, d: &Division, kind: &str) -> bool {
        let f = self.filter.trim().to_lowercase();
        if f.is_empty() {
            return true;
        }
        d.number.to_string() == f || format!("{kind} {}", d.number).to_lowercase().contains(&f)
    }

    fn palette_layer(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let input = text_input("Аят, страница, сура или поиск…", &self.query)
            .id(SEARCH_ID)
            .on_input(Msg::Query)
            .on_submit(Msg::QuerySubmit)
            .padding(Padding::from([18, 20]))
            .size(19)
            .font(UI)
            .style(move |_t, _s| iced::widget::text_input::Style {
                background: p.surf.into(),
                border: iced::Border::default(),
                icon: p.mu,
                placeholder: p.mu2,
                value: p.tx,
                selection: p.acc_a,
            });

        let mut results = Column::new().spacing(0).padding(Padding {
            top: 8.0,
            right: 10.0,
            bottom: 8.0,
            left: 10.0,
        });
        let mut rows = 0usize;
        let q = self.query.trim();
        if q.is_empty() {
            results = results.push(
                container(
                    text("Например: 2:255, 42, «Милостивый»")
                        .size(14)
                        .color(p.mu2),
                )
                .padding(Padding::from([10, 14])),
            );
        } else {
            if let Some((s, a)) = parse_ref(q) {
                rows += 1;
                results = results.push(group_row("Аят", p));
                results = results.push(palette_row(
                    format!("{}:{}", s, a),
                    format!("Перейти к аяту {}:{}", s, a),
                    Msg::GotoRef(s, a),
                    p,
                ));
            }
            if let Ok(n) = q.parse::<u16>() {
                if n >= 1 && n <= self.total_pages {
                    rows += 1;
                    results = results.push(group_row("Страница", p));
                    results = results.push(palette_row(
                        format!("{n}"),
                        format!("Перейти к странице {n}"),
                        Msg::GotoPage(n),
                        p,
                    ));
                }
            }
            let surahs: Vec<&Surah> = self
                .surahs
                .iter()
                .filter(|s| {
                    s.name_ru.to_lowercase().contains(&q.to_lowercase())
                        || s.name_en.to_lowercase().contains(&q.to_lowercase())
                        || s.id.to_string().starts_with(q)
                })
                .take(5)
                .collect();
            if !surahs.is_empty() {
                results = results.push(group_row("Сура", p));
            }
            for s in surahs {
                rows += 1;
                results = results.push(palette_row(
                    format!("{:02}", s.id),
                    s.name_ru.clone(),
                    Msg::GotoPage(s.page_start),
                    p,
                ));
            }
            if !self.hits.is_empty() {
                results = results.push(group_row("Поиск по переводу", p));
            }
            for h in self.hits.iter().take(8) {
                rows += 1;
                results = results.push(palette_row(
                    format!("{}:{}", h.surah, h.ayah),
                    h.snippet.clone(),
                    Msg::GotoRef(h.surah, h.ayah),
                    p,
                ));
            }
        }

        let input_area = container(input).width(Length::Fill);
        let card = container(column![
            input_area,
            rule(p, 0.0),
            container(results)
                .width(Length::Fill)
                .height(Length::Fixed(
                    (rows as f32 * 52.0 + 48.0).clamp(90.0, 420.0),
                ))
                .clip(true),
            rule(p, 0.0),
            container(
                row![
                    kbd("Enter", p),
                    text("перейти").size(14).color(p.mu),
                    space::horizontal(),
                    kbd("Esc", p),
                    text("закрыть").size(14).color(p.mu),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .padding(Padding {
                    top: 0.0,
                    right: 20.0,
                    bottom: 0.0,
                    left: 20.0,
                }),
            )
            .height(Length::Fixed(50.0)),
        ])
        .width(Length::Fixed(720.0))
        .style(card_style(p));

        modal_at(card.into(), p, self.window.height * 0.16)
    }

    fn settings_layer(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let theme_seg = container(
            row![
                seg_theme("Тёмная", true, self.dark, p),
                seg_theme("Светлая", false, self.dark, p),
            ]
            .spacing(2),
        )
        .padding(2)
        .style(move |_t| container::Style {
            background: Some(p.bg.into()),
            border: iced::Border {
                color: p.bd,
                width: 1.0,
                radius: 7.0.into(),
            },
            ..container::Style::default()
        });

        let spread = iced::widget::toggler(self.spread).on_toggle(|_| Msg::ToggleSpread);

        let card = container(column![
            container(
                row![
                    text("Вид").font(UI_SEMI).size(18).color(p.tx),
                    space::horizontal(),
                    icon_btn("close", Msg::CloseModals, p),
                ]
                .padding(Padding {
                    top: 0.0,
                    right: 14.0,
                    bottom: 0.0,
                    left: 26.0,
                })
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(60.0))
            .width(Length::Fill),
            rule(p, 0.0),
            container(
                column![
                    row![
                        text("Тема").font(UI).size(17).color(p.tx),
                        space::horizontal(),
                        theme_seg
                    ]
                    .height(Length::Fixed(58.0))
                    .align_y(Alignment::Center),
                    row![
                        text("Разворот").font(UI).size(17).color(p.tx),
                        space::horizontal(),
                        spread
                    ]
                    .height(Length::Fixed(58.0))
                    .align_y(Alignment::Center),
                    rule(p, 8.0),
                    label("КЛАВИШИ", p),
                    key_row("Палитра", "Ctrl K", p),
                    key_row("Навигация", "Ctrl \\", p),
                    key_row("Страница", "← →", p),
                    key_row("Панель аята", "J / K", p),
                    key_row("Закрыть", "Esc", p),
                ]
                .spacing(0)
                .padding(Padding {
                    top: 6.0,
                    right: 26.0,
                    bottom: 16.0,
                    left: 26.0,
                })
            ),
        ])
        .width(Length::Fixed(470.0))
        .style(card_style(p));

        modal(card.into(), p)
    }

    fn subscription(&self) -> Subscription<Msg> {
        Subscription::batch([
            iced::keyboard::listen().map(Msg::Key),
            iced::event::listen_with(|event, _status, _id| match event {
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Msg::Cursor(position))
                }
                _ => None,
            }),
            iced::time::every(Duration::from_millis(200)).map(|_| Msg::Tick),
            iced::window::events().map(Msg::Window),
        ])
    }

    fn theme(&self) -> Theme {
        let p = self.pal();
        Theme::custom(
            if self.dark {
                "quran-dark"
            } else {
                "quran-light"
            },
            iced::theme::Palette {
                background: p.bg,
                text: p.tx,
                primary: p.acc,
                success: p.acc,
                warning: p.gold,
                danger: Color::from_rgb8(0xB0, 0x4A, 0x4A),
            },
        )
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::PrevPage => self.prev_page(),
            Msg::NextPage => self.next_page(),
            Msg::GotoPage(p) => {
                self.drawer = false;
                self.palette = false;
                self.set_page(p);
            }
            Msg::Select(s, a) => self.select(s, a),
            Msg::GotoRef(s, a) => {
                self.palette = false;
                self.goto_ayah(s, a);
            }
            Msg::Back => self.go_back(),
            Msg::ClosePanel => {
                self.panel = false;
                self.selected = None;
                self.ayah = None;
            }
            Msg::ToggleDrawer => self.drawer = !self.drawer,
            Msg::Tab(t) => self.tab = t,
            Msg::Filter(f) => self.filter = f,
            Msg::TogglePalette => {
                self.palette = !self.palette;
                if self.palette {
                    self.settings = false;
                    self.drawer = false;
                    self.hits.clear();
                    return iced::widget::operation::focus(SEARCH_ID);
                }
            }
            Msg::Query(q) => {
                self.query = q;
                self.run_search();
            }
            Msg::QuerySubmit => self.submit_query(),
            Msg::CloseModals => {
                self.palette = false;
                self.settings = false;
            }
            Msg::ToggleSettings => {
                self.settings = !self.settings;
                if self.settings {
                    self.palette = false;
                }
            }
            Msg::SetDark(dark) => {
                self.dark = dark;
                self.save();
            }
            Msg::ToggleSpread => {
                self.spread = !self.spread;
                self.ensure_page();
                self.save();
            }
            Msg::ToggleBookmark => self.toggle_bookmark(),
            Msg::Copy => return self.copy(),
            Msg::Noop => {}
            Msg::StageClick => {
                self.show_bar();
                if self.panel {
                    self.panel = false;
                    self.selected = None;
                    self.ayah = None;
                }
            }
            Msg::Cursor(p) => {
                self.cursor = Some(p);
                let now = Instant::now();
                self.pager_shown = true;
                self.pager_until = now + BAR_TIME;
                if p.y <= TOPBAR_H + 14.0 {
                    self.show_bar();
                }
            }
            Msg::Tick => {
                let now = Instant::now();
                if self.bar_shown && now >= self.bar_until {
                    self.bar_shown = false;
                }
                if self.pager_shown && now >= self.pager_until {
                    self.pager_shown = false;
                }
            }
            Msg::Window((_id, event)) => match event {
                iced::window::Event::Opened { size, .. } | iced::window::Event::Resized(size) => {
                    self.window = size;
                }
                _ => {}
            },
            Msg::Key(event) => return self.on_key(event),
        }
        Task::none()
    }

    fn on_key(&mut self, event: KeyEvent) -> Task<Msg> {
        let KeyEvent::KeyPressed {
            key,
            physical_key,
            modifiers,
            ..
        } = event
        else {
            return Task::none();
        };
        self.show_bar();
        let latin = key.to_latin(physical_key);

        if modifiers.command() {
            match latin {
                Some('k') => {
                    self.palette = !self.palette;
                    if self.palette {
                        self.settings = false;
                        self.drawer = false;
                        return iced::widget::operation::focus(SEARCH_ID);
                    }
                }
                Some('\\') => self.drawer = !self.drawer,
                Some(',') => {
                    self.settings = !self.settings;
                    self.palette = false;
                }
                _ => {}
            }
            return Task::none();
        }

        match key.as_ref() {
            Key::Named(Named::ArrowLeft) => self.prev_page(),
            Key::Named(Named::ArrowRight) => self.next_page(),
            Key::Named(Named::Escape) => {
                if self.palette || self.settings {
                    self.palette = false;
                    self.settings = false;
                } else if self.drawer {
                    self.drawer = false;
                } else if self.panel {
                    self.panel = false;
                    self.selected = None;
                    self.ayah = None;
                }
            }
            Key::Named(Named::Backspace) => self.go_back(),
            _ => match latin {
                Some('j') => self.step_ayah(1),
                Some('k') => self.step_ayah(-1),
                Some('b') => self.toggle_bookmark(),
                Some('c') => return self.copy(),
                Some('t') => {
                    if self.selected.is_some() {
                        self.panel = !self.panel;
                    }
                }
                _ => {}
            },
        }
        Task::none()
    }
}

// ---------------------------------------------------------------- pieces

struct Progress {
    ratio: f32,
    track: Color,
    fill: Color,
}

impl canvas::Program<Msg> for Progress {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.track);
        let w = (bounds.width * self.ratio.clamp(0.0, 1.0)).max(0.0);
        frame.fill_rectangle(Point::ORIGIN, Size::new(w, bounds.height), self.fill);
        vec![frame.into_geometry()]
    }
}

struct Shade(Color);

impl canvas::Program<Msg> for Shade {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.0);
        vec![frame.into_geometry()]
    }
}

fn icon_btn<'a>(name: &'a str, msg: Msg, p: Pal) -> Element<'a, Msg> {
    icon_btn_color(name, msg, p, p.mu)
}

fn icon_btn_color<'a>(name: &'a str, msg: Msg, p: Pal, color: Color) -> Element<'a, Msg> {
    button(
        container(icons::icon(name, color))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fixed(34.0))
    .height(Length::Fixed(34.0))
    .padding(0)
    .style(flat(p))
    .on_press(msg)
    .into()
}

fn seg_btn<'a>(label: &'a str, tab: Tab, current: Tab, p: Pal) -> Element<'a, Msg> {
    let on = tab == current;
    button(text(label).font(if on { UI_MED } else { UI }).size(15.5))
        .width(Length::Fill)
        .height(Length::Fixed(34.0))
        .padding(0)
        .style(move |_t, status| {
            let bg = if on {
                Some(p.surf2.into())
            } else {
                match status {
                    button::Status::Hovered | button::Status::Pressed => Some(p.hov.into()),
                    _ => None,
                }
            };
            button::Style {
                background: bg,
                text_color: if on { p.tx } else { p.mu },
                border: iced::Border {
                    color: if on { p.bd2 } else { Color::TRANSPARENT },
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..button::Style::default()
            }
        })
        .on_press(Msg::Tab(tab))
        .into()
}

fn seg_theme<'a>(label: &'a str, dark: bool, current: bool, p: Pal) -> Element<'a, Msg> {
    let on = dark == current;
    button(text(label).font(if on { UI_MED } else { UI }).size(15.5))
        .width(Length::Fixed(98.0))
        .height(Length::Fixed(34.0))
        .padding(0)
        .style(move |_t, status| {
            let bg = if on {
                Some(p.surf2.into())
            } else {
                match status {
                    button::Status::Hovered | button::Status::Pressed => Some(p.hov.into()),
                    _ => None,
                }
            };
            button::Style {
                background: bg,
                text_color: if on { p.tx } else { p.mu },
                border: iced::Border {
                    color: if on { p.bd2 } else { Color::TRANSPARENT },
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..button::Style::default()
            }
        })
        .on_press(Msg::SetDark(dark))
        .into()
}

fn drawer_row<'a>(
    num: String,
    name: String,
    page: String,
    msg: Msg,
    active: bool,
    p: Pal,
) -> Element<'a, Msg> {
    let row = button(
        row![
            text(num)
                .font(UI)
                .size(14)
                .color(p.mu2)
                .width(Length::Fixed(28.0)),
            text(name)
                .font(if active { UI_MED } else { UI })
                .size(17)
                .color(p.tx),
            space::horizontal(),
            text(page).font(UI).size(14).color(p.mu),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(46.0))
    .padding(Padding {
        top: 0.0,
        right: 14.0,
        bottom: 0.0,
        left: 14.0,
    })
    .style(move |_t, status| {
        let bg = if active {
            Some(p.act.into())
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => Some(p.hov.into()),
                _ => None,
            }
        };
        button::Style {
            background: bg,
            text_color: p.tx,
            border: iced::Border {
                radius: 7.0.into(),
                ..iced::Border::default()
            },
            ..button::Style::default()
        }
    })
    .on_press(msg);

    if active {
        let bar = container(
            container(space())
                .width(Length::Fixed(3.0))
                .height(Length::Fixed(24.0))
                .style(move |_t| container::Style {
                    background: Some(p.acc.into()),
                    ..container::Style::default()
                }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Start)
        .align_y(Alignment::Center);
        Stack::with_children([bar.into(), row.into()]).into()
    } else {
        row.into()
    }
}

fn palette_row<'a>(key: String, name: String, msg: Msg, p: Pal) -> Element<'a, Msg> {
    button(
        row![
            text(key)
                .font(UI)
                .size(14)
                .color(p.mu2)
                .width(Length::Fixed(52.0)),
            text(name).font(UI).size(17).color(p.tx),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(52.0))
    .padding(Padding {
        top: 0.0,
        right: 14.0,
        bottom: 0.0,
        left: 14.0,
    })
    .style(flat(p))
    .on_press(msg)
    .into()
}

fn group_row<'a>(name: &'a str, p: Pal) -> Element<'a, Msg> {
    container(text(name).font(UI).size(14).color(p.mu2))
        .padding(Padding {
            top: 14.0,
            right: 14.0,
            bottom: 6.0,
            left: 14.0,
        })
        .into()
}

fn kbd<'a>(label: &'a str, p: Pal) -> Element<'a, Msg> {
    container(text(label).font(UI_MED).size(13).color(p.mu))
        .height(Length::Fixed(24.0))
        .padding(Padding::from([0, 7]))
        .style(move |_t| container::Style {
            background: Some(p.surf2.into()),
            border: iced::Border {
                color: p.bd,
                width: 1.0,
                radius: 5.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn key_row<'a>(name: &'a str, keys: &'a str, p: Pal) -> Element<'a, Msg> {
    row![
        text(name).font(UI).size(16).color(p.mu),
        space::horizontal(),
        kbd(keys, p),
    ]
    .height(Length::Fixed(40.0))
    .align_y(Alignment::Center)
    .into()
}

fn scroll_style(
    p: Pal,
) -> impl Fn(&Theme, iced::widget::scrollable::Status) -> iced::widget::scrollable::Style + 'static
{
    use iced::widget::scrollable::{AutoScroll, Rail, Scroller};
    move |_t, _s| iced::widget::scrollable::Style {
        container: container::Style::default(),
        vertical_rail: Rail {
            background: None,
            border: iced::Border::default(),
            scroller: Scroller {
                background: Color::TRANSPARENT.into(),
                border: iced::Border::default(),
            },
        },
        horizontal_rail: Rail {
            background: None,
            border: iced::Border::default(),
            scroller: Scroller {
                background: Color::TRANSPARENT.into(),
                border: iced::Border::default(),
            },
        },
        gap: None,
        auto_scroll: AutoScroll {
            background: p.surf.into(),
            border: iced::Border::default(),
            shadow: Shadow::default(),
            icon: p.mu,
        },
    }
}

fn label<'a>(text_value: &'a str, p: Pal) -> Element<'a, Msg> {
    container(text(text_value).font(UI_SEMI).size(12).color(p.mu))
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 8.0,
            left: 0.0,
        })
        .into()
}

fn rule<'a>(p: Pal, margin: f32) -> Element<'a, Msg> {
    container(space::vertical().height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(move |_t| container::Style {
            background: Some(p.bd.into()),
            ..container::Style::default()
        })
        .padding(Padding {
            top: margin,
            right: 0.0,
            bottom: margin,
            left: 0.0,
        })
        .into()
}

fn modal<'a>(card: Element<'a, Msg>, p: Pal) -> Element<'a, Msg> {
    let shade: Element<'a, Msg> = mouse_area(
        Canvas::new(Shade(p.scrim))
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Msg::CloseModals)
    .into();
    let card: Element<'a, Msg> = mouse_area(card).on_press(Msg::Noop).into();
    let layer: Element<'a, Msg> = container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(24)
        .into();
    Stack::with_children([shade, layer]).into()
}

fn modal_at<'a>(card: Element<'a, Msg>, p: Pal, top: f32) -> Element<'a, Msg> {
    let shade: Element<'a, Msg> = mouse_area(
        Canvas::new(Shade(p.scrim))
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Msg::CloseModals)
    .into();
    let card: Element<'a, Msg> = mouse_area(card).on_press(Msg::Noop).into();
    let layer: Element<'a, Msg> = container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Start)
        .padding(Padding {
            top,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .into();
    Stack::with_children([shade, layer]).into()
}

// ---------------------------------------------------------------- helpers

fn parse_ref(s: &str) -> Option<(u8, u16)> {
    let s = s.trim();
    let (a, b) = s.split_once(':')?;
    let surah = a.trim().parse::<u8>().ok()?;
    let ayah = b.trim().parse::<u16>().ok()?;
    if (1..=114).contains(&surah) && ayah >= 1 {
        Some((surah, ayah))
    } else {
        None
    }
}

fn load_page_image(page: u16) -> Option<Handle> {
    let path = quran_server::root().join(format!("data/pages/{page:03}.webp"));
    let bytes = std::fs::read(path).ok()?;
    let img = ::image::load_from_memory(&bytes).ok()?.to_rgba8();
    Some(Handle::from_rgba(img.width(), img.height(), img.into_raw()))
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Persist {
    #[serde(default = "one")]
    page: u16,
    #[serde(default = "yes")]
    dark: bool,
    #[serde(default)]
    spread: bool,
    #[serde(default)]
    bookmarks: Vec<(u8, u16, u16)>,
}

fn one() -> u16 {
    1
}
fn yes() -> bool {
    true
}

impl Default for Persist {
    fn default() -> Self {
        Self {
            page: 1,
            dark: true,
            spread: false,
            bookmarks: Vec::new(),
        }
    }
}

fn state_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("quran-reader/state.json"))
}

fn load_state() -> Persist {
    state_path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title("Коран · Мусхаф Медины")
        .default_font(UI)
        .font(include_bytes!("../../../data/fonts/Inter-Regular.ttf").as_slice())
        .font(include_bytes!("../../../data/fonts/Inter-Medium.ttf").as_slice())
        .font(include_bytes!("../../../data/fonts/Inter-SemiBold.ttf").as_slice())
        .font(include_bytes!("../../../data/fonts/amiri-quran.ttf").as_slice())
        .theme(App::theme)
        .subscription(App::subscription)
        .window(iced::window::Settings {
            size: Size::new(1400.0, 940.0),
            maximized: true,
            ..iced::window::Settings::default()
        })
        .antialiasing(true)
        .run()
}
