#[path = "../src/main.rs"]
mod appmod;

use std::collections::HashMap;
use std::time::Duration;

use freya_testing::TestingRunner;

fn fonts() -> HashMap<&'static str, &'static [u8]> {
    let mut f = HashMap::new();
    f.insert(
        "Inter",
        include_bytes!("../../../data/fonts/Inter-Regular.ttf").as_slice(),
    );
    f.insert(
        "Inter Medium",
        include_bytes!("../../../data/fonts/Inter-Medium.ttf").as_slice(),
    );
    f.insert(
        "Inter SemiBold",
        include_bytes!("../../../data/fonts/Inter-SemiBold.ttf").as_slice(),
    );
    f.insert(
        "Amiri Quran",
        include_bytes!("../../../data/fonts/amiri-quran.ttf").as_slice(),
    );
    f
}

fn main() {
    std::env::set_var("QURAN_STATE", "/tmp/see-state2.json");
    std::env::set_var("QURAN_MARKS", "2:255,3:7,18:10");
    std::env::set_var("QURAN_UI", "drawer");

    let (mut test, _) = TestingRunner::new(appmod::app, (1920., 1200.).into(), |_r| {}, 1.);
    test.set_fonts(fonts());
    test.poll(Duration::from_millis(16), Duration::from_millis(2500));
    test.sync_and_update();
    test.render_to_file("/tmp/y1_drawer.png");

    // hover a surah row
    test.move_cursor((200., 150.));
    test.poll(Duration::from_millis(16), Duration::from_millis(60));
    test.sync_and_update();
    test.render_to_file("/tmp/y2_rowhover.png");

    // click the "Метки" tab
    test.click_cursor((215., 69.));
    test.poll(Duration::from_millis(16), Duration::from_millis(300));
    test.sync_and_update();
    test.render_to_file("/tmp/y3_marks.png");

    println!("ok");
}
