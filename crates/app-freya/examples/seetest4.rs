#[path = "../src/main.rs"]
mod appmod;

use std::collections::HashMap;
use std::time::Duration;

use freya::prelude::Key;
use freya_testing::TestingRunner;

fn main() {
    std::env::set_var("QURAN_STATE", "/tmp/see-state4.json");
    std::env::set_var("QURAN_UI", "drawer");

    let mut fonts: HashMap<&'static str, &'static [u8]> = HashMap::new();
    fonts.insert(
        "Inter",
        include_bytes!("../../../data/fonts/Inter-Regular.ttf").as_slice(),
    );
    fonts.insert(
        "Inter Medium",
        include_bytes!("../../../data/fonts/Inter-Medium.ttf").as_slice(),
    );
    fonts.insert(
        "Inter SemiBold",
        include_bytes!("../../../data/fonts/Inter-SemiBold.ttf").as_slice(),
    );
    fonts.insert(
        "Amiri Quran",
        include_bytes!("../../../data/fonts/amiri-quran.ttf").as_slice(),
    );

    let (mut test, _) = TestingRunner::new(appmod::app, (1920., 1200.).into(), |_r| {}, 1.);
    test.set_fonts(fonts);
    test.poll(Duration::from_millis(16), Duration::from_millis(2500));

    for ch in ["б", "а", "к"] {
        test.press_key(Key::Character(ch.to_string()));
        test.poll(Duration::from_millis(16), Duration::from_millis(60));
    }
    test.sync_and_update();
    test.render_to_file("/tmp/q1_filter.png");

    // clear and switch theme by clicking the moon in the top bar after closing drawer
    for _ in 0..3 {
        test.press_key(Key::Named(freya::prelude::NamedKey::Backspace));
        test.poll(Duration::from_millis(16), Duration::from_millis(60));
    }
    test.sync_and_update();
    test.render_to_file("/tmp/q2_clear.png");

    println!("ok");
}
