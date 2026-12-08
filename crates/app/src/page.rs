use iced::mouse;
use iced::widget::canvas::{self, Action, Frame, Geometry, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};
use quran_model::Segment;

/// Aspect ratio of the rendered Madinah pages (1391 x 2166).
pub const PAGE_ASPECT: f32 = 1391.0 / 2166.0;

#[derive(Default)]
pub struct PageState {
    pub hover: Option<(u8, u16)>,
}

pub struct PageView<'a> {
    pub segments: &'a [Segment],
    pub selected: Option<(u8, u16)>,
    pub select_fill: Color,
    pub hover_fill: Color,
    pub hover_ring: Color,
}

impl PageView<'_> {
    fn hit(&self, p: Point) -> Option<(u8, u16)> {
        let fx = p.x as f64;
        let fy = p.y as f64;
        if !(0.0..=1.0).contains(&fx) || !(0.0..=1.0).contains(&fy) {
            return None;
        }
        self.segments
            .iter()
            .find(|s| fx >= s.x0 && fx <= s.x1 && fy >= s.y0 && fy <= s.y1)
            .map(|s| (s.surah, s.ayah))
    }

    fn block(&self, key: (u8, u16)) -> Option<(f64, f64)> {
        let mut top = f64::INFINITY;
        let mut bottom = f64::NEG_INFINITY;
        for s in self.segments {
            if (s.surah, s.ayah) == key {
                top = top.min(s.y0);
                bottom = bottom.max(s.y1);
            }
        }
        if top.is_finite() {
            Some((top, bottom))
        } else {
            None
        }
    }

    fn segment_rect(&self, page: Rectangle, s: &Segment) -> Rectangle {
        // Half-pixel overlap keeps adjacent line bands from showing a seam.
        Rectangle::new(
            Point::new(
                page.x + s.x0 as f32 * page.width - 0.5,
                page.y + s.y0 as f32 * page.height - 0.5,
            ),
            Size::new(
                ((s.x1 - s.x0) as f32 * page.width + 1.0).max(1.0),
                ((s.y1 - s.y0) as f32 * page.height + 1.0).max(1.0),
            ),
        )
    }
}

impl canvas::Program<crate::Msg> for PageView<'_> {
    type State = PageState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<crate::Msg>> {
        match event {
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. })
            | canvas::Event::Mouse(mouse::Event::CursorLeft) => {
                let hovered = cursor.position_in(bounds).and_then(|p| {
                    let rel = Point::new(p.x / bounds.width, p.y / bounds.height);
                    self.hit(rel)
                });
                if hovered != state.hover {
                    state.hover = hovered;
                    return Some(Action::request_redraw());
                }
                None
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                let rel = Point::new(p.x / bounds.width, p.y / bounds.height);
                let seg = self.hit(rel)?;
                Some(Action::publish(crate::Msg::Select(seg.0, seg.1)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let page = Rectangle::new(Point::ORIGIN, bounds.size());

        let eps = 0.0005;
        let selected_block = self.selected.and_then(|k| self.block(k));
        let hovered_block = state.hover.and_then(|k| self.block(k));

        for seg in self.segments {
            let key = (seg.surah, seg.ayah);
            let rect = self.segment_rect(page, seg);
            let is_selected = self.selected == Some(key);
            let is_hovered = state.hover == Some(key);

            if is_selected {
                if let Some((top, bottom)) = selected_block {
                    let first = seg.y0 <= top + eps;
                    let last = seg.y1 >= bottom - eps;
                    let r = 4.0;
                    let radius = if first && last {
                        iced::border::Radius {
                            top_left: r,
                            top_right: r,
                            bottom_right: r,
                            bottom_left: r,
                        }
                    } else if first {
                        iced::border::Radius {
                            top_left: 0.0,
                            top_right: r,
                            bottom_right: r,
                            bottom_left: 0.0,
                        }
                    } else if last {
                        iced::border::Radius {
                            top_left: r,
                            top_right: 0.0,
                            bottom_right: 0.0,
                            bottom_left: r,
                        }
                    } else {
                        iced::border::Radius::default()
                    };
                    let path =
                        Path::rounded_rectangle(Point::new(rect.x, rect.y), rect.size(), radius);
                    frame.fill(&path, self.select_fill);
                }
            } else if is_hovered {
                if let Some((top, bottom)) = hovered_block {
                    let first = seg.y0 <= top + eps;
                    let last = seg.y1 >= bottom - eps;
                    let r = 4.0;
                    let radius = if first && last {
                        iced::border::Radius {
                            top_left: r,
                            top_right: r,
                            bottom_right: r,
                            bottom_left: r,
                        }
                    } else if first {
                        iced::border::Radius {
                            top_left: 0.0,
                            top_right: r,
                            bottom_right: r,
                            bottom_left: 0.0,
                        }
                    } else if last {
                        iced::border::Radius {
                            top_left: r,
                            top_right: 0.0,
                            bottom_right: 0.0,
                            bottom_left: r,
                        }
                    } else {
                        iced::border::Radius::default()
                    };
                    let path =
                        Path::rounded_rectangle(Point::new(rect.x, rect.y), rect.size(), radius);
                    frame.fill(&path, self.hover_fill);
                    frame.stroke(
                        &path,
                        Stroke::default()
                            .with_color(self.hover_ring)
                            .with_width(1.0),
                    );
                }
            }
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match cursor.position_in(bounds) {
            Some(p) => {
                let rel = Point::new(p.x / bounds.width, p.y / bounds.height);
                match self.hit(rel) {
                    Some(_) => mouse::Interaction::Pointer,
                    None => mouse::Interaction::default(),
                }
            }
            None => mouse::Interaction::default(),
        }
    }
}
