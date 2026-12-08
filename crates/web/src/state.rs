use crate::api;
use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use quran_model::{AyahData, Divisions, PageData, SearchHit, Surah, SurahView};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Mushaf,
    Reading,
}

#[derive(Clone, Copy)]
pub struct NavState {
    pub page: u16,
    pub selected: Option<(u8, u16)>,
    pub panel: bool,
    pub reading: bool,
    pub read_surah: u8,
    pub scroll: f64,
    pub panel_scroll: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerTab {
    Surahs,
    Juz,
    Hizb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Theme::System => "Системная",
            Theme::Light => "Светлая",
            Theme::Dark => "Тёмная",
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum PaletteItem {
    Ayah(u8, u16),
    Page(u16),
    Surah(u8),
    Command(Command),
    Hit(SearchHit),
    Heading(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Mushaf,
    Reading,
    Sidebar,
    Juz,
    Hizb,
    Spread(bool),
    Bookmarks,
    Settings,
    Theme(Theme),
    Random,
}

impl Command {
    pub fn label(self) -> &'static str {
        match self {
            Command::Mushaf => "Режим: Мусхаф",
            Command::Reading => "Режим: Чтение",
            Command::Sidebar => "Список сур",
            Command::Juz => "Джузы",
            Command::Hizb => "Хизбы",
            Command::Spread(true) => "Вид: разворот",
            Command::Spread(false) => "Вид: одна страница",
            Command::Bookmarks => "Закладки",
            Command::Settings => "Внешний вид",
            Command::Theme(Theme::System) => "Тема: системная",
            Command::Theme(Theme::Light) => "Тема: светлая",
            Command::Theme(Theme::Dark) => "Тема: тёмная",
            Command::Random => "Случайный аят",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Command::Mushaf | Command::Reading => "M",
            Command::Sidebar => "Ctrl+\\",
            Command::Juz | Command::Hizb => "",
            Command::Spread(_) => "",
            Command::Bookmarks => "",
            Command::Settings => "Ctrl+,",
            Command::Theme(_) => "",
            Command::Random => "",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Ctx {
    pub page: RwSignal<u16>,
    pub total_pages: RwSignal<u16>,
    pub page_data: RwSignal<Option<PageData>>,
    pub page_data2: RwSignal<Option<PageData>>,
    pub page_loading: RwSignal<bool>,
    pub spread: RwSignal<bool>,
    pub surahs: RwSignal<Vec<Surah>>,
    pub divisions: RwSignal<Option<Divisions>>,
    pub drawer_tab: RwSignal<DrawerTab>,

    pub mode: RwSignal<Mode>,
    pub read_surah: RwSignal<u8>,
    pub surah_view: RwSignal<Option<SurahView>>,

    pub selected: RwSignal<Option<(u8, u16)>>,
    pub ayah_data: RwSignal<Option<AyahData>>,
    pub panel: RwSignal<bool>,

    pub drawer: RwSignal<bool>,
    pub drawer_filter: RwSignal<String>,
    pub palette: RwSignal<bool>,
    pub palette_q: RwSignal<String>,
    pub palette_sel: RwSignal<usize>,
    pub palette_items: RwSignal<Vec<PaletteItem>>,
    pub search_hits: RwSignal<Vec<SearchHit>>,
    pub search_gen: RwSignal<u32>,
    pub settings: RwSignal<bool>,

    pub chrome: RwSignal<bool>,
    pub chrome_gen: RwSignal<u32>,
    pub theme: RwSignal<Theme>,
    pub scale: RwSignal<f64>,
    pub tr_size: RwSignal<f64>,
    pub toast: RwSignal<Option<String>>,
    pub toast_gen: RwSignal<u32>,
    pub bookmarks: RwSignal<Vec<(u8, u16)>>,
    pub swipe_at: RwSignal<f64>,
    pub hint: RwSignal<bool>,
    pub back_stack: RwSignal<Vec<NavState>>,
    pub pending_restore: RwSignal<Option<NavState>>,
}

impl Ctx {
    pub fn toast(&self, msg: impl Into<String>) {
        let msg = msg.into();
        self.toast.set(Some(msg));
        let gen = self.toast_gen.get_untracked() + 1;
        self.toast_gen.set(gen);
        let this = *self;
        spawn_local(async move {
            TimeoutFuture::new(2100).await;
            if this.toast_gen.get_untracked() == gen {
                this.toast.set(None);
            }
        });
    }

    pub fn poke(&self) {
        self.chrome.set(true);
        let gen = self.chrome_gen.get_untracked() + 1;
        self.chrome_gen.set(gen);
        let this = *self;
        spawn_local(async move {
            TimeoutFuture::new(2600).await;
            if this.chrome_gen.get_untracked() == gen
                && !this.palette.get_untracked()
                && !this.settings.get_untracked()
                && !this.drawer.get_untracked()
            {
                this.chrome.set(false);
            }
        });
    }

    pub fn open_palette(&self) {
        self.palette.set(true);
        self.palette_q.set(String::new());
        self.search_hits.set(Vec::new());
        self.palette_sel.set(0);
        let this = *self;
        spawn_local(async move {
            for delay in [20u32, 140] {
                TimeoutFuture::new(delay).await;
                if !this.palette.get_untracked() {
                    return;
                }
                if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                    if let Ok(Some(el)) = doc.query_selector(".cmd-input input") {
                        if let Ok(el) = el.dyn_into::<web_sys::HtmlInputElement>() {
                            let _ = el.focus();
                        }
                    }
                }
            }
        });
    }

    pub fn goto_page(&self, p: u16) {
        self.pending_restore.set(None);
        self.back_stack.set(Vec::new());
        let total = self.total_pages.get_untracked().max(1);
        let p = p.clamp(1, total);
        self.page.set(p);
        self.selected.set(None);
        self.ayah_data.set(None);
        self.panel.set(false);
        self.drawer.set(false);
        self.palette.set(false);
        self.poke();
    }

    pub fn next_page(&self) {
        let p = self.page.get_untracked();
        if self.spread.get_untracked() {
            let start = if p % 2 == 0 { p - 1 } else { p };
            if start + 1 < self.total_pages.get_untracked() {
                self.goto_page(start + 2);
            }
        } else if p < self.total_pages.get_untracked() {
            self.goto_page(p + 1);
        }
    }

    pub fn prev_page(&self) {
        let p = self.page.get_untracked();
        if self.spread.get_untracked() {
            let start = if p % 2 == 0 { p - 1 } else { p };
            if start > 2 {
                self.goto_page(start - 2);
            }
        } else if p > 1 {
            self.goto_page(p - 1);
        }
    }

    pub fn select(&self, surah: u8, ayah: u16) {
        self.pending_restore.set(None);
        self.selected.set(Some((surah, ayah)));
        self.panel.set(true);
        self.palette.set(false);
        self.drawer.set(false);
        self.poke();
    }

    pub fn clear_selection(&self) {
        self.selected.set(None);
        self.ayah_data.set(None);
        self.panel.set(false);
    }

    /// Jump to any ayah: resolves its page and selects it.
    pub fn goto_ayah(&self, surah: u8, ayah: u16) {
        self.pending_restore.set(None);
        self.back_stack.set(Vec::new());
        let this = *self;
        spawn_local(async move {
            if let Some(d) = api::get_json::<AyahData>(&format!("/api/ayah/{surah}/{ayah}")).await {
                this.mode.set(Mode::Mushaf);
                this.page.set(d.page);
                this.selected.set(Some((surah, ayah)));
                this.ayah_data.set(Some(d));
                this.panel.set(true);
                this.palette.set(false);
                this.drawer.set(false);
                this.poke();
            } else {
                this.toast("Аят не найден");
            }
        });
    }

    fn stage_scroll(&self) -> f64 {
        let sel = if self.mode.get_untracked() == Mode::Reading {
            ".reading-stage"
        } else {
            ".mushaf-stage"
        };
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.query_selector(sel).ok().flatten())
            .map(|e| e.scroll_top() as f64)
            .unwrap_or(0.0)
    }

    /// Follow an ayah reference from the tafsir. Keeps the reading mode and
    /// remembers the exact place so `go_back` can restore it.
    pub fn goto_ref(&self, surah: u8, ayah: u16) {
        let this = *self;
        let nav = NavState {
            page: self.page.get_untracked(),
            selected: self.selected.get_untracked(),
            panel: self.panel.get_untracked(),
            reading: self.mode.get_untracked() == Mode::Reading,
            read_surah: self.read_surah.get_untracked(),
            scroll: self.stage_scroll(),
            panel_scroll: web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.query_selector(".panel-inner").ok().flatten())
                .map(|e| e.scroll_top() as f64)
                .unwrap_or(0.0),
        };
        let mut stack = self.back_stack.get_untracked();
        stack.push(nav);
        self.back_stack.set(stack);
        self.pending_restore.set(None);
        // A new browser history entry: the browser/phone back gesture returns
        // to this page instead of leaving the reader.
        if let Some(win) = web_sys::window() {
            if let Ok(hist) = win.history() {
                let _ = hist.push_state_with_url(&wasm_bindgen::JsValue::NULL, "", None);
            }
        }
        spawn_local(async move {
            if let Some(d) = api::get_json::<AyahData>(&format!("/api/ayah/{surah}/{ayah}")).await {
                this.page.set(d.page);
                this.selected.set(Some((surah, ayah)));
                this.ayah_data.set(Some(d));
                this.panel.set(true);
                if this.mode.get_untracked() == Mode::Reading {
                    this.read_surah.set(surah);
                }
                this.settings.set(false);
                this.drawer.set(false);
                this.palette.set(false);
                this.poke();
            }
        });
    }

    pub fn back(&self) {
        if self.back_stack.get_untracked().is_empty() {
            return;
        }
        if let Some(win) = web_sys::window() {
            if let Ok(hist) = win.history() {
                let _ = hist.back();
                return;
            }
        }
        self.go_back();
    }

    pub fn go_back(&self) {
        let mut stack = self.back_stack.get_untracked();
        let Some(nav) = stack.pop() else {
            return;
        };
        self.back_stack.set(stack);
        self.pending_restore.set(Some(nav));
        self.mode.set(if nav.reading {
            Mode::Reading
        } else {
            Mode::Mushaf
        });
        self.read_surah.set(nav.read_surah);
        self.page.set(nav.page);
        self.selected.set(nav.selected);
        self.panel.set(nav.panel);
        self.settings.set(false);
        self.drawer.set(false);
        self.palette.set(false);
    }

    pub fn open_surah(&self, id: u8) {
        self.pending_restore.set(None);
        self.back_stack.set(Vec::new());
        self.read_surah.set(id);
        if let Some(s) = self.surahs.get_untracked().iter().find(|s| s.id == id) {
            self.page.set(s.page_start);
            self.selected.set(None);
            self.ayah_data.set(None);
            self.panel.set(false);
            self.drawer.set(false);
            self.palette.set(false);
            self.poke();
        }
    }

    pub fn set_mode(&self, mode: Mode) {
        if mode == Mode::Reading && self.mode.get_untracked() != Mode::Reading {
            let s = self
                .selected
                .get_untracked()
                .map(|x| x.0)
                .or_else(|| {
                    self.page_data
                        .get_untracked()
                        .and_then(|p| p.surahs.first().map(|s| s.id))
                })
                .unwrap_or(1);
            self.read_surah.set(s);
        }
        if mode == Mode::Mushaf {
            if let Some((s, a)) = self.selected.get_untracked() {
                if let Some(d) = self.ayah_data.get_untracked() {
                    if d.surah == s && d.ayah == a {
                        self.page.set(d.page);
                    }
                }
            }
        }
        self.settings.set(false);
        self.drawer.set(false);
        self.palette.set(false);
        self.mode.set(mode);
        self.poke();
    }

    pub fn toggle_mode(&self) {
        let next = match self.mode.get_untracked() {
            Mode::Mushaf => Mode::Reading,
            Mode::Reading => Mode::Mushaf,
        };
        self.set_mode(next);
    }

    pub fn is_bookmarked(&self, surah: u8, ayah: u16) -> bool {
        self.bookmarks
            .get_untracked()
            .iter()
            .any(|&(s, a)| s == surah && a == ayah)
    }

    pub fn toggle_bookmark(&self, surah: u8, ayah: u16) {
        let mut list = self.bookmarks.get_untracked();
        let on = if let Some(pos) = list.iter().position(|&(s, a)| s == surah && a == ayah) {
            list.remove(pos);
            false
        } else {
            list.push((surah, ayah));
            list.sort_by_key(|&(s, a)| (s, a));
            true
        };
        self.bookmarks.set(list);
        self.toast(if on {
            "Добавлено в закладки"
        } else {
            "Убрано из закладок"
        });
    }

    pub fn copy_selected(&self) {
        let Some((s, a)) = self.selected.get_untracked() else {
            return;
        };
        let Some(d) = self.ayah_data.get_untracked() else {
            return;
        };
        let text = format!(
            "{s}:{a} · Э. Кулиев\n\n{}\n\n{}",
            d.text.trim(),
            d.translation.trim()
        );
        if let Some(win) = web_sys::window() {
            let nav = win.navigator();
            let clipboard = nav.clipboard();
            let promise = clipboard.write_text(&text);
            let this = *self;
            spawn_local(async move {
                match wasm_bindgen_futures::JsFuture::from(promise).await {
                    Ok(_) => this.toast("Скопировано"),
                    Err(_) => this.toast("Буфер обмена недоступен"),
                }
            });
        }
    }

    pub fn first_surah_of_page(&self) -> Option<u8> {
        self.page_data
            .get_untracked()
            .and_then(|p| p.surahs.first().map(|s| s.id))
    }

    pub fn current_surah_id(&self) -> u8 {
        if self.mode.get_untracked() == Mode::Reading {
            return self.read_surah.get_untracked();
        }
        self.selected
            .get_untracked()
            .map(|x| x.0)
            .or_else(|| self.first_surah_of_page())
            .unwrap_or(1)
    }

    pub fn surah_name(&self, id: u8) -> String {
        self.surahs
            .get_untracked()
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.name_ru.clone())
            .unwrap_or_default()
    }

    pub fn share_url(&self) -> String {
        if let Some((s, a)) = self.selected.get_untracked() {
            format!("/#/{s}:{a}")
        } else {
            format!("/#/page/{}", self.page.get_untracked())
        }
    }
}

// ---------- localStorage ----------

pub fn storage_get(key: &str) -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(key)
        .ok()?
}

pub fn storage_set(key: &str, value: &str) {
    if let Some(Ok(Some(s))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = s.set_item(key, value);
    }
}

pub fn storage_num(key: &str) -> Option<f64> {
    storage_get(key)?.parse().ok()
}

pub fn storage_bool(key: &str) -> Option<bool> {
    storage_get(key).map(|v| v == "1" || v == "true")
}
