//! Дизайн-токены (ТЗ §2). Единственный источник цветов, размеров и таймингов.
//! DMS Shell — только источник значений слотов; всё чтение — отсюда.

use std::time::Duration;

use gpui_kit::{App, Global, Hsla, BoxShadow, Pixels, px, rgba};

/// Отступы, кратные 4 (ТЗ: space).
#[allow(dead_code)]
pub const S1: Pixels = px(4.);
pub const S2: Pixels = px(8.);
pub const S3: Pixels = px(12.);
pub const S4: Pixels = px(16.);
#[allow(dead_code)]
pub const S5: Pixels = px(20.);
pub const S6: Pixels = px(24.);
#[allow(dead_code)]
pub const S8: Pixels = px(32.);

/// Радиусы (ТЗ).
#[allow(dead_code)]
pub const R_CONTROL: Pixels = px(6.); // кнопки, строки, поля
pub const R_POP: Pixels = px(8.); // поповер, палитра, окно аята

/// Высоты (ТЗ).
#[allow(dead_code)]
pub const HEADER_H: Pixels = px(40.);
#[allow(dead_code)]
pub const CONTROL_H: Pixels = px(28.);
#[allow(dead_code)]
pub const ROW_H: f32 = 36.;
#[allow(dead_code)]
pub const ROW2_H: f32 = 44.;

/// Тайминги анимации (ТЗ §2).
#[allow(dead_code)]
pub const T_FAST: Duration = Duration::from_millis(100); // hover, тултипы
pub const T_BASE: Duration = Duration::from_millis(160); // поповеры, scrim
pub const T_SLOW: Duration = Duration::from_millis(240); // въезд сайдбара
#[allow(dead_code)]
pub const T_EXIT: Duration = Duration::from_millis(120); // выход, ease-in

/// Свечение вокруг страницы: W = clamp(0.06 * page_w, 24, 40) (ТЗ §4).
pub fn glow_width(page_w: Pixels) -> Pixels {
    px((f32::from(page_w) * 0.06).clamp(24., 40.))
}

/// Режим чтения без интерфейса: клик по пустому месту прячет хром.
pub const IMMERSIVE_ON_EMPTY_CLICK: bool = true;

#[derive(Clone)]
pub struct Tokens {
    /// фон вокруг страницы
    pub canvas: Hsla,
    /// шапка, сайдбар
    pub chrome: Hsla,
    /// поповер, палитра, окно аята
    pub elevated: Hsla,
    pub hover: Hsla,
    pub active: Hsla,
    /// hairline 1px
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text2: Hsla,
    /// только необязательное: подсказки, номера страниц
    pub text3: Hsla,
    /// зелёная рамка мусхафа
    pub accent: Hsla,
    pub accent_bg: Hsla,
    pub scrim: Hsla,
    pub shadow_pop: Vec<BoxShadow>,
    /// подсветка выбранного аята — тёплый жёлтый, multiply (ТЗ §9)
    pub hl_select: Hsla,
    /// hover аята
    pub hl_hover: Hsla,
    pub dark: bool,
}

impl Global for Tokens {}

impl Tokens {
    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    pub fn global_mut(cx: &mut App) -> &mut Self {
        cx.global_mut::<Self>()
    }

    /// ТЁМНАЯ (основная). Не чисто чёрная (ТЗ §2).
    pub fn dark() -> Self {
        let accent = hsla_from_hex(0x9B, 0xD3, 0xAE);
        Self {
            canvas: hsla_from_hex(0x10, 0x11, 0x14),
            chrome: hsla_from_hex(0x14, 0x15, 0x19),
            elevated: hsla_from_hex(0x1A, 0x1C, 0x21),
            hover: hsla_from_hex(0x1F, 0x21, 0x27),
            active: hsla_from_hex(0x26, 0x29, 0x32),
            border: hsla_u32(0xFFFFFF12),
            border_strong: hsla_u32(0xFFFFFF1F),
            text: hsla_from_hex(0xE6, 0xE7, 0xEA),
            text2: hsla_from_hex(0xA0, 0xA3, 0xAB),
            text3: hsla_from_hex(0x6F, 0x72, 0x7B),
            accent,
            accent_bg: accent.opacity(0.14),
            scrim: hsla_u32(0x0000008C),
            shadow_pop: vec![
                BoxShadow::new(px(0.), px(8.), hsla_u32(0x00000080)).blur_radius(px(24.)),
                BoxShadow::new(px(0.), px(0.), hsla_u32(0xFFFFFF12)).spread_radius(px(1.)),
            ],
            hl_select: hsla_u32(0xF5C54259), // #F5C542 @ 0.35
            hl_hover: hsla_u32(0xF5C54224), // @ 0.14
            dark: true,
        }
    }

    /// СВЕТЛАЯ (ТЗ §2).
    pub fn light() -> Self {
        let accent = hsla_from_hex(0x3F, 0x8F, 0x5F);
        Self {
            canvas: hsla_from_hex(0xF1, 0xF1, 0xF3),
            chrome: hsla_from_hex(0xF7, 0xF7, 0xF8),
            elevated: hsla_from_hex(0xFF, 0xFF, 0xFF),
            hover: hsla_from_hex(0xED, 0xED, 0xF0),
            active: hsla_from_hex(0xE4, 0xE4, 0xE8),
            border: hsla_u32(0x00000014),
            border_strong: hsla_u32(0x00000024),
            text: hsla_from_hex(0x1C, 0x1D, 0x21),
            text2: hsla_from_hex(0x5B, 0x5E, 0x66),
            text3: hsla_from_hex(0x8A, 0x8D, 0x95),
            accent,
            accent_bg: accent.opacity(0.12),
            scrim: hsla_u32(0x00000052),
            shadow_pop: vec![
                BoxShadow::new(px(0.), px(8.), hsla_u32(0x1018281F)).blur_radius(px(24.)),
                BoxShadow::new(px(0.), px(0.), hsla_u32(0x00000014)).spread_radius(px(1.)),
            ],
            // страница всегда светлая: подсветка одинакова в обеих темах (ТЗ §9)
            hl_select: hsla_u32(0xF5C54259),
            hl_hover: hsla_u32(0xF5C54224),
            dark: false,
        }
    }

    /// Слотная перезапись из палитры DMS Shell: значения приходят снаружи,
    /// семантика токенов не меняется.
    pub fn apply_dms(&mut self, pal: &quran_core::Palette) {
        self.canvas = hsla_from_rgb(pal.bg);
        self.chrome = hsla_from_rgb(pal.bg);
        self.elevated = hsla_from_rgb(pal.surf);
        self.hover = hsla_from_rgb(pal.surf2);
        self.active = hsla_from_rgb(pal.bd2);
        self.border = hsla_from_rgb(pal.bd).opacity(0.35);
        self.border_strong = hsla_from_rgb(pal.bd).opacity(0.6);
        self.text = hsla_from_rgb(pal.tx);
        self.text2 = hsla_from_rgb(pal.mu);
        self.text3 = hsla_from_rgb(pal.mu).opacity(0.6);
        let acc = hsla_from_rgb(pal.acc);
        self.accent = acc;
        self.accent_bg = acc.opacity(if self.dark { 0.14 } else { 0.12 });
        self.dark = pal.dark;
    }
}

/// rgba(0xRRGGBBAA) → Hsla одним вызовом.
pub fn hsla_u32(v: u32) -> Hsla {
    rgba(v).into()
}

pub fn hsla_from_hex(r: u8, g: u8, b: u8) -> Hsla {
    hsla_from_rgb((r, g, b))
}

pub fn hsla_from_rgb(c: (u8, u8, u8)) -> Hsla {
    rgba(((c.0 as u32) << 24 | (c.1 as u32) << 16 | (c.2 as u32) << 8 | 0xFF) as u32).into()
}

/// Режим: портал (xdg color-scheme) главнее файлов DMS, затем файлы,
/// затем сохранённое предпочтение.
pub fn system_mode(cx: &App, fallback: bool) -> bool {
    if let Some(dark) = crate::portal::PortalScheme::mode(cx) {
        return dark;
    }
    quran_core::system_palettes()
        .map(|d| d.mode_dark)
        .unwrap_or(fallback)
}

/// Включить токены и синхронизировать тему gpui-kit, чтобы компоненты
/// (кнопки, поля, скроллбары) совпадали с остальным UI.
pub fn init(cx: &mut App, dark: bool) {
    let dark = system_mode(cx, dark);
    let mut t = if dark { Tokens::dark() } else { Tokens::light() };
    if let Some(dms) = quran_core::system_palettes() {
        let pal = if dark { &dms.dark } else { &dms.light };
        t.apply_dms(pal);
    }
    cx.set_global(t);
    sync_kit_theme(cx);
}

/// Смена темы: токены обновляются мгновенно, окна перерисовываются
/// сразу же (Theme::edit у gpui-kit делает то же самое — refresh_windows).
pub fn set_dark(cx: &mut App, dark: bool) {
    {
        let t = Tokens::global_mut(cx);
        *t = if dark { Tokens::dark() } else { Tokens::light() };
        // если DMS живёт в этом режиме — переложить его значения в слоты
        if let Some(dms) = quran_core::system_palettes() {
            let pal = if dark { &dms.dark } else { &dms.light };
            t.apply_dms(pal);
        }
    }
    sync_kit_theme(cx);
    // БЕЗ ЭТОГО глобалы меняются, а окна остаются в старой теме
    cx.refresh_windows();
}

/// Тема поменялась снаружи (DMS/портал): обновить слоты и режим.
pub fn refresh_from_dms(cx: &mut App) {
    let cur = Tokens::global(cx).dark;
    let mode_dark = system_mode(cx, cur);
    set_dark(cx, mode_dark);
}

/// Скопировать токены в ThemeColor gpui-component.
fn sync_kit_theme(cx: &mut App) {
    use gpui_kit::component::{Theme, ThemeColor, ThemeMode};
    let t = Tokens::global(cx);
    let mut colors = if t.dark {
        *ThemeColor::dark()
    } else {
        *ThemeColor::light()
    };
    colors.background = t.canvas;
    colors.foreground = t.text;
    colors.border = t.border;
    colors.accent = t.accent;
    colors.accent_foreground = if t.dark { t.canvas } else { hsla_from_hex(0xFF, 0xFF, 0xFF) };
    colors.muted = t.hover;
    colors.muted_foreground = t.text2;
    colors.selection = t.accent_bg;
    colors.title_bar = t.chrome;
    colors.title_bar_border = t.border;
    colors.sidebar = t.chrome;
    colors.sidebar_foreground = t.text;
    colors.sidebar_border = t.border;
    colors.sidebar_accent = t.accent;
    colors.popover = t.elevated;
    colors.popover_foreground = t.text;

    let mut theme = Theme::from(&colors);
    theme.mode = if t.dark { ThemeMode::Dark } else { ThemeMode::Light };
    theme.font_family = "Inter".into();
    theme.mono_font_family = "JetBrains Mono".into();
    theme.radius = R_CONTROL;
    theme.radius_lg = R_POP;
    theme.shadow = false; // плоский Linear: тени рисуем сами через shadow-pop
    theme.focus_ring = true;
    cx.set_global(theme);
}
