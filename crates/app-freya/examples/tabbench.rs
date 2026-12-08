#[path = "../src/main.rs"]
mod appmod;
use std::{collections::HashMap, time::{Duration, Instant}};
use freya_testing::TestingRunner;

fn main() {
    std::env::set_var("QURAN_STATE", "/tmp/tb.json");
    std::env::set_var("QURAN_UI", "drawer");
    std::env::set_var("QURAN_MARKS", "2:255,3:7,18:10,36:1");
    let mut fonts: HashMap<&'static str, &'static [u8]> = HashMap::new();
    fonts.insert("Inter", include_bytes!("../../../data/fonts/Inter-Regular.ttf"));
    fonts.insert("Inter Medium", include_bytes!("../../../data/fonts/Inter-Medium.ttf"));
    fonts.insert("Inter SemiBold", include_bytes!("../../../data/fonts/Inter-SemiBold.ttf"));
    fonts.insert("Amiri Quran", include_bytes!("../../../data/fonts/amiri-quran.ttf"));
    let (mut test, _) = TestingRunner::new(appmod::app, (1920., 1200.).into(), |_r| {}, 1.);
    test.set_fonts(fonts);
    test.poll(Duration::from_millis(16), Duration::from_millis(2500));
    test.sync_and_update();
    for (name, x) in [("juz", 92.), ("hizb", 140.), ("marks", 190.), ("surahs", 45.)] {
        let t = Instant::now();
        test.click_cursor((x, 69.));
        test.poll(Duration::from_millis(16), Duration::from_millis(50));
        test.sync_and_update();
        println!("{name}: {:?}", t.elapsed());
    }
}
