use anyhow::{bail, Context, Result};
use quran_server::db::SCHEMA;
use quran_server::{db_path, root};
use rusqlite::{params, Connection};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const API: &str = "https://api.quran.com/api/v4";
const TRANSLATION_ID: u32 = 45; // Elmir Kuliev, Russian
const TAFSIR_ID: u32 = 170; // Al-Sa'di, Russian

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut raw = root().join("data/raw");
    let mut db_file = db_path();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--raw" => {
                raw = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            "--db" => {
                db_file = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            "--force" => {}
            "--help" | "-h" => {
                println!("usage: quran-seed [--raw DIR] [--db FILE]");
                return Ok(());
            }
            other => bail!("unknown argument: {other}"),
        }
        i += 1;
    }

    ensure_raw(&raw)?;

    if db_file.exists() {
        eprintln!("{} already exists, rebuilding", db_file.display());
        let _ = fs::remove_file(&db_file);
        let _ = fs::remove_file(db_file.with_extension("db-wal"));
        let _ = fs::remove_file(db_file.with_extension("db-shm"));
    }
    if let Some(parent) = db_file.parent() {
        fs::create_dir_all(parent)?;
    }

    let names: HashMap<u8, (String, String)> = {
        let v: Value = load_json(&root().join("data/surahs_ru.json"))?;
        v.as_array()
            .context("surahs_ru.json must be an array")?
            .iter()
            .filter_map(|x| {
                Some((
                    x["id"].as_u64()? as u8,
                    (
                        x["name_ru"].as_str()?.to_string(),
                        x["meaning_ru"].as_str().unwrap_or("").to_string(),
                    ),
                ))
            })
            .collect()
    };

    let chapters: Vec<Value> = load_json(&raw.join("chapters.json"))?["chapters"]
        .as_array()
        .context("chapters.json")?
        .clone();

    let mut conn = Connection::open(&db_file)?;
    conn.execute_batch(SCHEMA)?;

    struct SurahRow {
        id: u8,
        name_ar: String,
        name_ru: String,
        name_en: String,
        meaning_ru: String,
        verses_count: u16,
        page_start: u16,
        page_end: u16,
        revelation: String,
        bismillah_pre: bool,
    }
    let mut surahs: Vec<SurahRow> = Vec::new();
    for ch in &chapters {
        let id = ch["id"].as_u64().unwrap_or(0) as u8;
        let pages = ch["pages"].as_array().cloned().unwrap_or_default();
        let (name_ru, meaning_ru) = names.get(&id).cloned().unwrap_or_else(|| {
            (
                ch["name_simple"].as_str().unwrap_or("").to_string(),
                String::new(),
            )
        });
        surahs.push(SurahRow {
            id,
            name_ar: ch["name_arabic"].as_str().unwrap_or("").to_string(),
            name_ru,
            name_en: ch["name_simple"].as_str().unwrap_or("").to_string(),
            meaning_ru,
            verses_count: ch["verses_count"].as_u64().unwrap_or(0) as u16,
            page_start: pages.first().and_then(|x| x.as_u64()).unwrap_or(1) as u16,
            page_end: pages.get(1).and_then(|x| x.as_u64()).unwrap_or(1) as u16,
            revelation: ch["revelation_place"].as_str().unwrap_or("").to_string(),
            bismillah_pre: ch["bismillah_pre"].as_bool().unwrap_or(false),
        });
    }

    struct VerseRow {
        surah: u8,
        ayah: u16,
        page: u16,
        juz: u8,
        hizb: u8,
        sajda: bool,
        text: String,
        translation: String,
    }

    let mut verses: Vec<VerseRow> = Vec::with_capacity(6236);
    let mut page_meta: HashMap<u16, (u8, u8, bool)> = HashMap::new();
    let mut tafsir_text: HashMap<(u8, u16), String> = HashMap::new();

    for (idx, sm) in surahs.iter().enumerate() {
        let sid = sm.id;
        let n = idx + 1;
        let raw_verses: Vec<Value> = load_json(&raw.join(format!("v/{n}.json")))?["verses"]
            .as_array()
            .context("verses array")?
            .clone();
        let uthmani: Vec<Value> = load_json(&raw.join(format!("u/{n}.json")))?["verses"]
            .as_array()
            .context("uthmani array")?
            .clone();
        let translations: Vec<Value> = load_json(&raw.join(format!("tr/{n}.json")))?
            ["translations"]
            .as_array()
            .context("translations array")?
            .clone();
        let tafsirs: Vec<Value> = load_json(&raw.join(format!("tf/{n}.json")))?["tafsirs"]
            .as_array()
            .context("tafsirs array")?
            .clone();

        if raw_verses.len() != sm.verses_count as usize {
            bail!(
                "surah {sid}: {} verses from API, expected {}",
                raw_verses.len(),
                sm.verses_count
            );
        }
        if uthmani.len() != raw_verses.len() || translations.len() != raw_verses.len() {
            bail!("surah {sid}: text/translation count mismatch");
        }

        let mut uthmani_map: HashMap<String, String> = HashMap::new();
        for u in &uthmani {
            if let (Some(k), Some(t)) = (u["verse_key"].as_str(), u["text_uthmani"].as_str()) {
                uthmani_map.insert(k.to_string(), t.trim().to_string());
            }
        }
        for t in &tafsirs {
            if let (Some(k), Some(txt)) = (t["verse_key"].as_str(), t["text"].as_str()) {
                tafsir_text.insert((sid, parse_ayah(k)), txt.trim().to_string());
            }
        }

        for (vi, v) in raw_verses.iter().enumerate() {
            let ayah = v["verse_number"].as_u64().unwrap_or(0) as u16;
            let page = v["page_number"].as_u64().unwrap_or(0) as u16;
            let juz = v["juz_number"].as_u64().unwrap_or(0) as u8;
            let hizb = v["hizb_number"].as_u64().unwrap_or(0) as u8;
            let sajda = !v["sajdah_number"].is_null();
            let text = uthmani_map
                .get(&format!("{sid}:{ayah}"))
                .cloned()
                .unwrap_or_default();
            let translation = translations[vi]["text"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_string();

            let pm = page_meta.entry(page).or_insert((juz, hizb, false));
            if pm.0 == 0 {
                *pm = (juz, hizb, false);
            }
            if sajda {
                pm.2 = true;
            }

            verses.push(VerseRow {
                surah: sid,
                ayah,
                page,
                juz,
                hizb,
                sajda,
                text,
                translation,
            });
        }
    }

    // ---- tafsir groups: the text lives on the first ayah of a range ----
    struct Group {
        start: (u8, u16),
        end: (u8, u16),
        text: String,
    }
    let mut groups: Vec<Group> = Vec::new();
    let mut verse_group: HashMap<(u8, u16), i64> = HashMap::new();
    let mut current: Option<usize> = None;
    for sm in &surahs {
        for ayah in 1..=sm.verses_count {
            let key = (sm.id, ayah);
            let text = tafsir_text.get(&key).map(|s| s.as_str()).unwrap_or("");
            if !text.trim().is_empty() {
                groups.push(Group {
                    start: key,
                    end: key,
                    text: text.to_string(),
                });
                current = Some(groups.len() - 1);
            }
            if let Some(gi) = current {
                groups[gi].end = key;
                verse_group.insert(key, gi as i64 + 1);
            }
        }
    }

    // ---- write ----
    let tx = conn.transaction()?;
    {
        let mut st = tx.prepare(
            "INSERT INTO surahs (id,name_ar,name_ru,name_en,meaning_ru,verses_count,page_start,page_end,revelation,bismillah_pre)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        )?;
        for sm in &surahs {
            st.execute(params![
                sm.id,
                sm.name_ar,
                sm.name_ru,
                sm.name_en,
                sm.meaning_ru,
                sm.verses_count,
                sm.page_start,
                sm.page_end,
                sm.revelation,
                sm.bismillah_pre as i64
            ])?;
        }
    }
    {
        let mut st = tx.prepare(
            "INSERT INTO verses (surah,ayah,page,juz,hizb,sajda,text,translation,tafsir_group)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        )?;
        for v in &verses {
            st.execute(params![
                v.surah,
                v.ayah,
                v.page,
                v.juz,
                v.hizb,
                v.sajda as i64,
                v.text,
                v.translation,
                verse_group.get(&(v.surah, v.ayah)).copied()
            ])?;
        }
    }
    {
        let mut st = tx.prepare(
            "INSERT INTO tafsir_groups (id,text,start_surah,start_ayah,end_surah,end_ayah)
             VALUES (?1,?2,?3,?4,?5,?6)",
        )?;
        for (i, g) in groups.iter().enumerate() {
            st.execute(params![
                i as i64 + 1,
                g.text,
                g.start.0,
                g.start.1,
                g.end.0,
                g.end.1
            ])?;
        }
    }
    {
        let mut st = tx.prepare("INSERT INTO pages (page,juz,hizb,sajda) VALUES (?1,?2,?3,?4)")?;
        for page in 1..=604u16 {
            let (juz, hizb, sajda) = page_meta.get(&page).copied().unwrap_or((1, 1, false));
            st.execute(params![page, juz, hizb, sajda as i64])?;
        }
    }
    {
        let mut st =
            tx.prepare("INSERT INTO search (surah,ayah,page,text) VALUES (?1,?2,?3,?4)")?;
        for v in &verses {
            st.execute(params![v.surah, v.ayah, v.page, v.translation])?;
        }
    }
    tx.execute(
        "INSERT INTO meta (key,value) VALUES ('total_pages','604'), ('translation','Kuliev'), ('tafsir','As-Sadi')",
        [],
    )?;
    tx.commit()?;

    let total: i64 = conn.query_row("SELECT COUNT(*) FROM verses", [], |r| r.get(0))?;
    if total != 6236 {
        bail!("expected 6236 verses, got {total}");
    }
    let pages: i64 = conn.query_row("SELECT COUNT(*) FROM pages", [], |r| r.get(0))?;
    if pages != 604 {
        bail!("expected 604 pages, got {pages}");
    }

    install_ui_fonts()?;

    let size = fs::metadata(&db_file)?.len();
    println!(
        "database: {} ({:.1} MB)\nverses: {total}\npages: {pages}",
        db_file.display(),
        size as f64 / 1_048_576.0
    );
    println!("next: python3 scripts/build_mushaf.py   (official PDF pages + ayah hitboxes)");
    Ok(())
}

fn parse_ayah(key: &str) -> u16 {
    key.rsplit(':')
        .next()
        .and_then(|x| x.parse().ok())
        .unwrap_or(0)
}

fn load_json(path: &Path) -> Result<Value> {
    let data = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&data).with_context(|| format!("parse {}", path.display()))
}

fn ensure_raw(raw: &Path) -> Result<()> {
    for d in ["v", "u", "tr", "tf"] {
        fs::create_dir_all(raw.join(d))?;
    }
    let chapters = raw.join("chapters.json");
    if !chapters.exists() {
        fetch(&format!("{API}/chapters?language=ru"), &chapters)?;
    }
    let missing: Vec<u32> = (1..=114)
        .filter(|n| !raw.join(format!("v/{n}.json")).exists())
        .collect();
    if !missing.is_empty() {
        eprintln!("downloading verses for {} surahs…", missing.len());
    }
    for n in 1..=114u32 {
        let v = raw.join(format!("v/{n}.json"));
        if !v.exists() {
            fetch(
                &format!(
                    "{API}/verses/by_chapter/{n}?fields=page_number,juz_number,hizb_number,sajdah_number&per_page=300"
                ),
                &v,
            )?;
        }
        let u = raw.join(format!("u/{n}.json"));
        if !u.exists() {
            fetch(
                &format!("{API}/quran/verses/uthmani?chapter_number={n}"),
                &u,
            )?;
        }
        let tr = raw.join(format!("tr/{n}.json"));
        if !tr.exists() {
            fetch(
                &format!("{API}/quran/translations/{TRANSLATION_ID}?chapter_number={n}"),
                &tr,
            )?;
        }
        let tf = raw.join(format!("tf/{n}.json"));
        if !tf.exists() {
            fetch(
                &format!("{API}/tafsirs/{TAFSIR_ID}/by_chapter/{n}?per_page=300"),
                &tf,
            )?;
        }
    }
    Ok(())
}

fn install_ui_fonts() -> Result<()> {
    let dir = root().join("data/fonts");
    fs::create_dir_all(&dir)?;
    let ui_fonts: [(&str, &str); 5] = [
        (
            "amiri-quran.woff2",
            "https://fonts.gstatic.com/s/amiriquran/v19/_Xmo-Hk0rD6DbUL4_vH8Zp5v5i2ssg.woff2",
        ),
        (
            "inter-cyr.woff2",
            "https://fonts.gstatic.com/s/inter/v20/UcC73FwrK3iLTeHuS_nVMrMxCp50SjIa0ZL7SUc.woff2",
        ),
        (
            "inter-cyr-ext.woff2",
            "https://fonts.gstatic.com/s/inter/v20/UcC73FwrK3iLTeHuS_nVMrMxCp50SjIa2JL7SUc.woff2",
        ),
        (
            "inter-lat.woff2",
            "https://fonts.gstatic.com/s/inter/v20/UcC73FwrK3iLTeHuS_nVMrMxCp50SjIa1ZL7.woff2",
        ),
        (
            "inter-lat-ext.woff2",
            "https://fonts.gstatic.com/s/inter/v20/UcC73FwrK3iLTeHuS_nVMrMxCp50SjIa25L7SUc.woff2",
        ),
    ];
    for (name, url) in ui_fonts {
        let dest = dir.join(name);
        if !dest.exists() {
            fetch(url, &dest)?;
        }
    }
    Ok(())
}

fn fetch(url: &str, dest: &Path) -> Result<()> {
    eprintln!("  GET {url}");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .user_agent("quran-reader/0.2 (offline reader; data seed)")
        .build();
    let resp = agent
        .get(url)
        .call()
        .with_context(|| format!("fetch {url}"))?;
    let mut reader = resp.into_reader();
    let tmp = dest.with_extension("part");
    let mut out = File::create(&tmp)?;
    std::io::copy(&mut reader, &mut out)?;
    out.flush()?;
    fs::rename(tmp, dest)?;
    Ok(())
}
