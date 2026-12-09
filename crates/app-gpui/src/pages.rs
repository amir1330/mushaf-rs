//! Фоновое декодирование страниц мусхафа: LRU-кэш + предзагрузка соседних.

use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_kit::{App, AppContext, Context, Entity, RenderImage};
use image::{Frame, ImageBuffer, Rgba};
use smallvec::SmallVec;

/// Сколько пикселей срезаем по периметру: у краёв PDF-страницы тёмные полосы.
const TRIM: u32 = 3;

/// Готовая к отрисовке страница.
pub struct PageImg {
    pub render: Arc<RenderImage>,
    pub w: u32,
    pub h: u32,
    /// Цвет внешней кромки бумаги — для мягкого свечения вокруг страницы.
    pub edge: (u8, u8, u8),
}

pub struct Pages {
    dir: PathBuf,
    cache: HashMap<u16, Option<Arc<PageImg>>>,
    order: VecDeque<u16>,
    total: u16,
    /// запечённые multiply-подсветки: (страница, аят) → картинка (ТЗ §9)
    baked: HashMap<(u16, (u8, u16)), Option<Arc<PageImg>>>,
    baking: std::collections::HashSet<(u16, (u8, u16))>,
}

impl Pages {
    pub fn new(total: u16, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            dir: quran_server::root().join("data/pages"),
            cache: HashMap::new(),
            order: VecDeque::new(),
            total,
            baked: HashMap::new(),
            baking: std::collections::HashSet::new(),
        })
    }

    pub fn get(&self, page: u16) -> Option<Arc<PageImg>> {
        self.cache.get(&page).and_then(|o| o.clone())
    }

    /// Запросить страницу и её соседей.
    pub fn prefetch(&mut self, pages: &[u16], cx: &mut Context<Self>) {
        for &p in pages {
            self.request(p, cx);
        }
        // LRU: держим ~18 страниц, но не выкидываем только что запрошенные.
        while self.order.len() > 18 {
            let Some(p) = self.order.pop_front() else { break };
            if !pages.contains(&p) {
                self.cache.remove(&p);
            } else {
                self.order.push_back(p);
                if self.order.len() > 18 + pages.len() {
                    break;
                }
            }
        }
    }

    pub fn request(&mut self, page: u16, cx: &mut Context<Self>) {
        if !(1..=self.total).contains(&page) || self.cache.contains_key(&page) {
            return;
        }
        self.cache.insert(page, None);
        self.order.push_back(page);
        let path = self.dir.join(format!("{page:03}.webp"));
        cx.spawn(async move |this, cx| {
            let img = cx
                .background_spawn(async move { decode_page(&path) })
                .await;
            let _ = this.update(cx, |pages, cx| {
                pages.cache.insert(page, img);
                cx.notify();
            });
        })
        .detach();
    }

    /// Запечённая multiply-подсветка выбранного аята (ТЗ §9):
    /// жёлтый #F5C542 @ 0.35 умножается в пиксели страницы в фоне.
    pub fn request_bake(
        &mut self,
        page: u16,
        k: (u8, u16),
        rects: &[(f64, f64, f64, f64)],
        cx: &mut Context<Self>,
    ) {
        let key = (page, k);
        if self.baked.contains_key(&key) || self.baking.contains(&key) {
            return;
        }
        self.baked.insert(key, None);
        self.baking.insert(key);
        // держим не больше 2 запечённых вариантов
        while self.baked.len() > 2 {
            let first = *self.baked.keys().next().unwrap();
            self.baked.remove(&first);
            self.baking.remove(&first);
        }
        let path = self.dir.join(format!("{page:03}.webp"));
        let rects = rects.to_vec();
        cx.spawn(async move |this, cx| {
            let img = cx.background_spawn(async move {
                bake_page(&path, &rects)
            })
            .await;
            let _ = this.update(cx, |pages, cx| {
                pages.baking.remove(&key);
                pages.baked.insert(key, img);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn get_baked(&self, page: u16, k: (u8, u16)) -> Option<Arc<PageImg>> {
        self.baked.get(&(page, k)).and_then(|o| o.clone())
    }
}

/// Декодирование вне UI-потока: webp → RGBA → обрезка полос → RenderImage.
fn decode_page(path: &Path) -> Option<Arc<PageImg>> {
    let dynimg = image::ImageReader::open(path).ok()?.decode().ok()?;
    let rgba = dynimg.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w < 2 * TRIM + 8 || h < 2 * TRIM + 8 {
        return None;
    }

    // Цвет кромки: внешняя полоса 2-3 px, тёмные пиксели (полосы от соседних
    // страниц) игнорируем.
    let mut rs: u32 = 0;
    let mut gs: u32 = 0;
    let mut bs: u32 = 0;
    let mut n: u32 = 0;
    let mut acc = |p: Rgba<u8>| {
        if p.0[0] as u32 + p.0[1] as u32 + p.0[2] as u32 > 600 {
            rs += p.0[0] as u32;
            gs += p.0[1] as u32;
            bs += p.0[2] as u32;
            n += 1;
        }
    };
    for y in 0..h {
        for x in 0..TRIM {
            acc(*rgba.get_pixel(x, y));
        }
        for x in (w - TRIM)..w {
            acc(*rgba.get_pixel(x, y));
        }
    }
    for y in 0..TRIM {
        for x in TRIM..(w - TRIM) {
            acc(*rgba.get_pixel(x, y));
        }
    }
    for y in (h - TRIM)..h {
        for x in TRIM..(w - TRIM) {
            acc(*rgba.get_pixel(x, y));
        }
    }
    let edge = if n > 0 {
        ((rs / n) as u8, (gs / n) as u8, (bs / n) as u8)
    } else {
        (250, 249, 246)
    };

    // Обрезаем тёмные полосы по периметру.
    let (cw, ch) = (w - 2 * TRIM, h - 2 * TRIM);
    let mut cropped: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let p = *rgba.get_pixel(x + TRIM, y + TRIM);
            cropped.put_pixel(x, y, p);
        }
    }

    let frame = Frame::new(cropped);
    Some(Arc::new(PageImg {
        render: Arc::new(RenderImage::new(SmallVec::from_elem(frame, 1))),
        w: cw,
        h: ch,
        edge,
    }))
}

/// Перемножить жёлтый #F5C542 @ 0.35 с пикселями прямоугольников аята (ТЗ §9):
/// чернила остаются чёрными — точный multiply, страница не меняется.
fn bake_page(path: &Path, rects: &[(f64, f64, f64, f64)]) -> Option<Arc<PageImg>> {
    let base = decode_page(path)?;
    let dynimg = image::ImageReader::open(path).ok()?.decode().ok()?;
    let rgba = dynimg.to_rgba8();
    let (w, h) = rgba.dimensions();
    let (cw, ch) = (base.w, base.h);

    let (br, bg_, bb, ba) = (0xF5 as f32, 0xC5 as f32, 0x42 as f32, 0.35);
    let mut out: ImageBuffer<Rgba<u8>, Vec<u8>> = rgba.clone();
    for &(x0, y0, x1, y1) in rects {
        let (sx, sy, ex, ey) = (
            (x0 * cw as f64) as u32,
            (y0 * ch as f64) as u32,
            (x1 * cw as f64).ceil() as u32,
            (y1 * ch as f64).ceil() as u32,
        );
        for y in sy..ey.min(ch) {
            for x in sx..ex.min(cw) {
                let p = *out.get_pixel(x, y);
                // multiply с alpha-композитом: base*(1-a) + (base*blend)*a
                let m = |b: u8, bl: f32| -> f32 {
                    let b = b as f32 / 255.;
                    (b * (1. - ba) + b * (bl / 255.) * ba).clamp(0., 1.)
                };
                out.put_pixel(
                    x,
                    y,
                    Rgba([
                        (m(p.0[0], br) * 255.) as u8,
                        (m(p.0[1], bg_) * 255.) as u8,
                        (m(p.0[2], bb) * 255.) as u8,
                        p.0[3],
                    ]),
                );
            }
        }
    }
    let _ = (w, h);

    // обрезка, как в decode_page
    let mut cropped: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let p = *out.get_pixel(x + TRIM, y + TRIM);
            cropped.put_pixel(x, y, p);
        }
    }
    let frame = Frame::new(cropped);
    Some(Arc::new(PageImg {
        render: Arc::new(RenderImage::new(SmallVec::from_elem(frame, 1))),
        w: cw,
        h: ch,
        edge: base.edge,
    }))
}
