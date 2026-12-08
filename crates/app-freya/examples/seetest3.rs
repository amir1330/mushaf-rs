#[path = "../src/main.rs"]
mod appmod;

use std::collections::HashMap;
use std::time::Duration;

use freya_testing::TestingRunner;

fn main() {
    std::env::set_var("QURAN_STATE", "/tmp/see-state3.json");
    std::env::set_var("QURAN_SEL", "2:255");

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
    test.sync_and_update();
    test.render_to_file("/tmp/p1_panel.png");

    // bookmark button in the panel header
    test.click_cursor((1790., 27.));
    test.poll(Duration::from_millis(16), Duration::from_millis(200));
    test.sync_and_update();
    test.render_to_file("/tmp/p2_toast.png");

    // copy button
    test.click_cursor((1860., 27.));
    test.poll(Duration::from_millis(16), Duration::from_millis(200));
    test.sync_and_update();
    test.render_to_file("/tmp/p3_toast2.png");

    println!("ok");
}
