use freya::prelude::*;

fn main() {
    launch(
        LaunchConfig::new().with_window(
            WindowConfig::new(app)
                .with_title("probe")
                .with_size(800.0, 600.0),
        ),
    );
}

fn app() -> impl IntoElement {
    rect()
        .width(Size::fill())
        .height(Size::fill())
        .background((20, 120, 60))
        .child(
            // scrim
            rect()
                .position(Position::new_absolute().top(0.0).left(0.0))
                .width(Size::fill())
                .height(Size::fill())
                .background((0, 0, 0, 150))
                .child(
                    rect()
                        .position(Position::new_absolute().top(100.0).left(100.0))
                        .width(Size::px(400.0))
                        .height(Size::px(200.0))
                        .corner_radius(12.0)
                        .background((22, 23, 26))
                        .border(Border::new().fill((60, 62, 70)).width(1.0))
                        .shadow((0.0, 20.0, 60.0, 0.0, (0, 0, 0, 160)))
                        .center()
                        .child(
                            label()
                                .font_size(16.0)
                                .color((240, 240, 240))
                                .text("card with fixed size"),
                        ),
                ),
        )
        .child(
            rect()
                .position(Position::new_absolute().top(340.0).left(100.0))
                .child(
                    rect()
                        .width(Size::px(400.0))
                        .corner_radius(12.0)
                        .background((22, 23, 26))
                        .border(Border::new().fill((60, 62, 70)).width(1.0))
                        .padding(Gaps::new(16.0, 16.0, 16.0, 16.0))
                        .child(
                            label()
                                .font_size(16.0)
                                .color((240, 240, 240))
                                .text("card with auto height"),
                        ),
                ),
        )
}
