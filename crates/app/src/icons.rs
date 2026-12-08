//! Minimal stroke icons drawn on a 16x16 grid.

use iced::widget::canvas::{self, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

pub struct Icon<'a> {
    name: &'a str,
    color: Color,
}

impl canvas::Program<crate::Msg> for Icon<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let s = bounds.width.min(bounds.height) / 16.0;
        let p = |x: f32, y: f32| Point::new(x * s, y * s);
        let stroke = Stroke::default()
            .with_color(self.color)
            .with_width(1.5)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round);
        let line = |a: (f32, f32), b: (f32, f32)| {
            Path::new(|path| {
                path.move_to(p(a.0, a.1));
                path.line_to(p(b.0, b.1));
            })
        };

        match self.name {
            "sidebar" => {
                frame.stroke(
                    &Path::rounded_rectangle(
                        p(2.0, 3.0),
                        Size::new(12.0 * s, 10.0 * s),
                        2.5.into(),
                    ),
                    stroke,
                );
                frame.stroke(&line((6.2, 3.0), (6.2, 13.0)), stroke);
            }
            "search" => {
                frame.stroke(&Path::circle(p(6.7, 6.7), 4.2 * s), stroke);
                frame.stroke(&line((9.9, 9.9), (13.8, 13.8)), stroke);
            }
            "sliders" => {
                frame.stroke(&line((2.5, 4.5), (13.5, 4.5)), stroke);
                frame.stroke(&line((2.5, 11.5), (13.5, 11.5)), stroke);
                frame.stroke(&line((2.5, 8.0), (13.5, 8.0)), stroke);
                frame.fill(&Path::circle(p(10.5, 4.5), 1.6 * s), self.color);
                frame.fill(&Path::circle(p(5.5, 8.0), 1.6 * s), self.color);
                frame.fill(&Path::circle(p(10.5, 11.5), 1.6 * s), self.color);
            }
            "bookmark" => {
                let path = Path::new(|path| {
                    path.move_to(p(4.0, 2.8));
                    path.line_to(p(12.0, 2.8));
                    path.line_to(p(12.0, 13.4));
                    path.line_to(p(8.0, 10.4));
                    path.line_to(p(4.0, 13.4));
                    path.close();
                });
                frame.stroke(&path, stroke);
            }
            "copy" => {
                frame.stroke(
                    &Path::rounded_rectangle(p(2.8, 2.8), Size::new(7.6 * s, 9.4 * s), 1.6.into()),
                    stroke.clone(),
                );
                frame.stroke(
                    &Path::rounded_rectangle(p(5.6, 5.2), Size::new(7.6 * s, 9.4 * s), 1.6.into()),
                    stroke,
                );
            }
            "close" => {
                frame.stroke(&line((4.5, 4.5), (11.5, 11.5)), stroke.clone());
                frame.stroke(&line((11.5, 4.5), (4.5, 11.5)), stroke);
            }
            "back" => {
                frame.stroke(&line((13.0, 8.0), (3.4, 8.0)), stroke.clone());
                frame.stroke(&line((3.4, 8.0), (7.0, 4.4)), stroke.clone());
                frame.stroke(&line((3.4, 8.0), (7.0, 11.6)), stroke);
            }
            "chevron-left" => {
                frame.stroke(
                    &Path::new(|path| {
                        path.move_to(p(10.0, 3.0));
                        path.line_to(p(5.2, 8.0));
                        path.line_to(p(10.0, 13.0));
                    }),
                    stroke,
                );
            }
            "eye" => {
                let path = Path::new(|path| {
                    path.move_to(p(1.6, 8.0));
                    path.quadratic_curve_to(p(4.8, 3.4), p(8.0, 3.4));
                    path.quadratic_curve_to(p(11.2, 3.4), p(14.4, 8.0));
                    path.quadratic_curve_to(p(11.2, 12.6), p(8.0, 12.6));
                    path.quadratic_curve_to(p(4.8, 12.6), p(1.6, 8.0));
                    path.close();
                });
                frame.stroke(&path, stroke.clone());
                frame.stroke(&Path::circle(p(8.0, 8.0), 1.9 * s), stroke);
            }
            "list" => {
                frame.stroke(&line((2.8, 4.2), (13.2, 4.2)), stroke.clone());
                frame.stroke(&line((2.8, 8.0), (13.2, 8.0)), stroke.clone());
                frame.stroke(&line((2.8, 11.8), (13.2, 11.8)), stroke);
            }
            "chevron-right" => {
                frame.stroke(
                    &Path::new(|path| {
                        path.move_to(p(6.0, 3.0));
                        path.line_to(p(10.8, 8.0));
                        path.line_to(p(6.0, 13.0));
                    }),
                    stroke,
                );
            }
            _ => {}
        }

        vec![frame.into_geometry()]
    }
}

pub fn icon<'a>(name: &'a str, color: Color) -> Element<'a, crate::Msg> {
    canvas::Canvas::new(Icon { name, color })
        .width(Length::Fixed(20.0))
        .height(Length::Fixed(20.0))
        .into()
}
