#[path = "../src/main.rs"]
mod appmod;

use std::collections::HashMap;
use std::time::Duration;

use freya::prelude::{Key, NamedKey};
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
    std::env::set_var("QURAN_STATE", "/tmp/see-state.json");

    // 1. rest → hover on an ayah → click → panel
    let (mut test, _) = TestingRunner::new(appmod::app, (1920., 1200.).into(), |_r| {}, 1.);
    test.set_fonts(fonts());
    test.poll(Duration::from_millis(16), Duration::from_millis(3000));
    test.sync_and_update();
    test.render_to_file("/tmp/s_1_rest.png");

    test.move_cursor((950., 260.));
    test.poll(Duration::from_millis(16), Duration::from_millis(80));
    test.sync_and_update();
    test.render_to_file("/tmp/s_2_hover.png");

    test.click_cursor((950., 260.));
    test.poll(Duration::from_millis(16), Duration::from_millis(400));
    test.sync_and_update();
    test.render_to_file("/tmp/s_3_panel.png");

    // 2. page turns
    for i in 0..3 {
        test.press_key(Key::Named(NamedKey::ArrowRight));
        test.poll(Duration::from_millis(16), Duration::from_millis(120));
        test.sync_and_update();
        test.render_to_file(format!("/tmp/s_4_flip{i}.png"));
    }

    println!("ok");
}
