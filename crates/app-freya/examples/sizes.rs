#[path = "../src/main.rs"]
mod appmod;

use std::collections::HashMap;
use std::time::Duration;

use freya_testing::TestingRunner;

fn fonts() -> HashMap<&'static str, &'static [u8]> {
    let mut f = HashMap::new();
    f.insert("Inter", include_bytes!("../../../data/fonts/Inter-Regular.ttf").as_slice());
    f.insert("Inter Medium", include_bytes!("../../../data/fonts/Inter-Medium.ttf").as_slice());
    f.insert("Inter SemiBold", include_bytes!("../../../data/fonts/Inter-SemiBold.ttf").as_slice());
    f.insert("Amiri Quran", include_bytes!("../../../data/fonts/amiri-quran.ttf").as_slice());
    f
}

fn shot(w: f32, h: f32, out: &str) {
    std::env::set_var("QURAN_STATE", "/tmp/sizes-state.json");
    std::env::remove_var("QURAN_PAGES");
    std::env::set_var("QURAN_SIZE", format!("{w}x{h}"));
    let (mut test, _) = TestingRunner::new(appmod::app, (w, h).into(), |_r| {}, 1.);
    test.set_fonts(fonts());
    test.poll(Duration::from_millis(16), Duration::from_millis(2500));
    test.sync_and_update();
    test.render_to_file(out);
}

fn main() {
    std::env::remove_var("QURAN_SEL");
    std::env::remove_var("QURAN_UI");
    shot(1920.0, 1200.0, "/tmp/sz_1920.png");
    shot(1440.0, 900.0, "/tmp/sz_1440.png");
    shot(1280.0, 900.0, "/tmp/sz_1280.png");
    std::env::set_var("QURAN_SEL", "2:255");
    shot(1920.0, 1200.0, "/tmp/sz_panel.png");
    std::env::remove_var("QURAN_SEL");
    std::env::set_var("QURAN_UI", "settings");
    shot(1920.0, 1200.0, "/tmp/sz_settings.png");
    println!("ok");
}
