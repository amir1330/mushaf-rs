//! Единый стек оверлеев (ТЗ §5): Esc и клик по пустому месту закрывают
//! ровно один верхний слой; клик, закрывший слой, «съедается».

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Sidebar,
    AyahPopover,
    Palette,
}

#[derive(Default)]
pub struct Layers {
    stack: Vec<Layer>,
    /// режим чтения без интерфейса (клик по пустому месту)
    pub chrome_hidden: bool,
}

impl Layers {
    pub fn top(&self) -> Option<Layer> {
        self.stack.last().copied()
    }

    pub fn contains(&self, l: Layer) -> bool {
        self.stack.contains(&l)
    }

    pub fn open(&mut self, l: Layer) {
        // взаимоисключение (ТЗ §5.5): палитра может лежать поверх сайдбара
        match l {
            Layer::Sidebar => self.stack.retain(|x| *x != Layer::AyahPopover),
            Layer::AyahPopover => self.stack.retain(|x| *x != Layer::Sidebar),
            Layer::Palette => self.stack.retain(|x| *x != Layer::AyahPopover),
        }
        self.stack.retain(|x| *x != l);
        self.stack.push(l);
    }

    pub fn close(&mut self, l: Layer) {
        self.stack.retain(|x| *x != l);
    }

    /// Esc: закрыть верхний слой; если слоёв нет — вернуть интерфейс.
    pub fn close_top(&mut self) -> bool {
        if self.stack.pop().is_some() {
            return true;
        }
        if crate::theme::IMMERSIVE_ON_EMPTY_CLICK && self.chrome_hidden {
            self.chrome_hidden = false;
        }
        false
    }

    /// Нажатие мыши вне содержимого слоёв (scrim или пустое место).
    /// Возвращает true, если клик «съеден» (ТЗ §5.2–5.6).
    pub fn pointer_down_outside(&mut self, hit_is_empty_area: bool) -> bool {
        if self.close_top() {
            return true;
        }
        if crate::theme::IMMERSIVE_ON_EMPTY_CLICK && hit_is_empty_area {
            self.chrome_hidden = !self.chrome_hidden;
            return true;
        }
        false
    }
}
