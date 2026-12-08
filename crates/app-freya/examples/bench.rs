use skia_safe as sk;
use std::time::Instant;

fn main() {
    let root = quran_server::root();
    let t = Instant::now();
    let db = quran_server::Db::open(&quran_server::db_path()).unwrap();
    println!("db open: {:?}", t.elapsed());
    let t = Instant::now();
    let p = db.page(42).unwrap().unwrap();
    println!("page query: {:?} ({} segments)", t.elapsed(), p.segments.len());
    let t = Instant::now();
    let s = db.search("милость", 6).unwrap();
    println!("fts search: {:?} ({} hits)", t.elapsed(), s.len());

    let mut total_read = 0f64;
    let mut total_dec = 0f64;
    for page in 40..60 {
        let path = root.join(format!("data/pages/{page:03}.webp"));
        let t = Instant::now();
        let bytes = std::fs::read(&path).unwrap();
        total_read += t.elapsed().as_secs_f64();
        let t = Instant::now();
        let data = sk::Data::new_copy(&bytes);
        let img = sk::Image::from_encoded(data).unwrap();
        let (w, h) = (img.width(), img.height());
        let mut info = sk::ImageInfo::new(
            (w, h),
            sk::ColorType::RGBA8888,
            sk::AlphaType::Premul,
            None,
        );
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        img.read_pixels(&mut info, &mut pixels, (w * 4) as usize, (0, 0), sk::image::CachingHint::Allow);
        total_dec += t.elapsed().as_secs_f64();
    }
    println!(
        "20 pages: read avg {:.1} ms, decode avg {:.1} ms ({}x{})",
        total_read * 1000.0 / 20.0,
        total_dec * 1000.0 / 20.0,
        1391, 2166
    );
    println!("decoded page RAM: {:.1} MB", (1391.0 * 2166.0 * 4.0) / 1e6);
}
