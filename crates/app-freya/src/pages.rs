//! Decoded page cache with background prefetch.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};

use freya::elements::image::ImageHandle;
use freya::prelude::Bytes;
use skia_safe as sk;

type Decoded = (u16, u32, u32, Vec<u8>);

pub type Sheet = ImageHandle;

pub struct PageCache {
    pages: RefCell<HashMap<u16, ImageHandle>>,
    order: RefCell<VecDeque<u16>>,
    pending: RefCell<HashSet<u16>>,
    req: Sender<u16>,
    res: RefCell<Receiver<Decoded>>,
    cap: usize,
}

impl PageCache {
    pub fn new(cap: usize) -> Rc<Self> {
        let (req, req_rx) = channel::<u16>();
        let (res_tx, res_rx) = channel::<Decoded>();
        std::thread::Builder::new()
            .name("page-decode".into())
            .spawn(move || {
                while let Ok(page) = req_rx.recv() {
                    let t = std::time::Instant::now();
                    if let Some((w, h, px)) = decode(page) {
                        let _ = res_tx.send((page, w, h, px));
                        if std::env::var_os("QURAN_TRACE").is_some() {
                            eprintln!(
                                "[page {page}] decoded in {:.1} ms",
                                t.elapsed().as_secs_f64() * 1000.0
                            );
                        }
                    }
                }
            })
            .expect("page decode thread");

        Rc::new(Self {
            pages: RefCell::new(HashMap::new()),
            order: RefCell::new(VecDeque::new()),
            pending: RefCell::new(HashSet::new()),
            req,
            res: RefCell::new(res_rx),
            cap,
        })
    }

    pub fn get(&self, page: u16) -> Option<ImageHandle> {
        self.pages.borrow().get(&page).cloned()
    }

    pub fn request(&self, page: u16) {
        if page == 0 || self.pages.borrow().contains_key(&page) {
            return;
        }
        if self.pending.borrow_mut().insert(page) {
            let _ = self.req.send(page);
        }
    }

    pub fn load_now(&self, page: u16) {
        if let Some((w, h, px)) = decode(page) {
            self.insert(page, w, h, px);
        }
    }

    pub fn pump(&self, keep: &[u16]) -> bool {
        let mut changed = false;
        loop {
            let next = self.res.borrow().try_recv();
            match next {
                Ok((page, w, h, px)) => {
                    self.pending.borrow_mut().remove(&page);
                    self.insert(page, w, h, px);
                    changed = true;
                }
                Err(_) => break,
            }
        }
        if changed {
            self.evict(keep);
        }
        changed
    }

    fn insert(&self, page: u16, w: u32, h: u32, px: Vec<u8>) {
        let Some(handle) =
            ImageHandle::from_rgba(w, h, Bytes::from(px), sk::AlphaType::Premul)
        else {
            return;
        };
        self.pages.borrow_mut().insert(page, handle);
        let mut order = self.order.borrow_mut();
        order.retain(|p| *p != page);
        order.push_back(page);
    }

    fn evict(&self, keep: &[u16]) {
        let mut order = self.order.borrow_mut();
        let mut pages = self.pages.borrow_mut();
        while order.len() > self.cap {
            let Some(victim) = order.front().copied() else {
                break;
            };
            if keep.contains(&victim) {
                order.pop_front();
                order.push_back(victim);
                let pinned = order.iter().filter(|p| keep.contains(p)).count();
                if pinned >= order.len() {
                    break;
                }
                continue;
            }
            order.pop_front();
            pages.remove(&victim);
        }
    }
}

fn decode(page: u16) -> Option<(u32, u32, Vec<u8>)> {
    let path = quran_server::root().join(format!("data/pages/{page:03}.webp"));
    let bytes = std::fs::read(path).ok()?;
    let img = sk::Image::from_encoded(sk::Data::new_copy(&bytes))?;
    let (w, h) = (img.width(), img.height());
    let info = sk::ImageInfo::new(
        (w, h),
        sk::ColorType::RGBA8888,
        sk::AlphaType::Premul,
        None,
    );
    let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
    img.read_pixels(
        &info,
        &mut pixels,
        (w as usize) * 4,
        (0, 0),
        sk::image::CachingHint::Disallow,
    );
    Some((w as u32, h as u32, pixels))
}
