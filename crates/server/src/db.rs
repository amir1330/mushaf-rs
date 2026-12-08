use anyhow::{Context, Result};
use quran_model::*;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE surahs (
    id INTEGER PRIMARY KEY,
    name_ar TEXT NOT NULL,
    name_ru TEXT NOT NULL,
    name_en TEXT NOT NULL,
    meaning_ru TEXT NOT NULL,
    verses_count INTEGER NOT NULL,
    page_start INTEGER NOT NULL,
    page_end INTEGER NOT NULL,
    revelation TEXT NOT NULL,
    bismillah_pre INTEGER NOT NULL
);

CREATE TABLE verses (
    surah INTEGER NOT NULL,
    ayah INTEGER NOT NULL,
    page INTEGER NOT NULL,
    juz INTEGER NOT NULL,
    hizb INTEGER NOT NULL,
    sajda INTEGER NOT NULL DEFAULT 0,
    text TEXT NOT NULL,
    translation TEXT NOT NULL,
    tafsir_group INTEGER,
    PRIMARY KEY (surah, ayah)
);

CREATE TABLE tafsir_groups (
    id INTEGER PRIMARY KEY,
    text TEXT NOT NULL,
    start_surah INTEGER NOT NULL,
    start_ayah INTEGER NOT NULL,
    end_surah INTEGER NOT NULL,
    end_ayah INTEGER NOT NULL
);

CREATE TABLE pages (
    page INTEGER PRIMARY KEY,
    juz INTEGER NOT NULL,
    hizb INTEGER NOT NULL,
    sajda INTEGER NOT NULL DEFAULT 0
);

-- Filled by scripts/build_mushaf.py from the official page images and the
-- Quran for Android ayahinfo glyph database. Coordinates are page fractions.
CREATE TABLE ayah_segments (
    page INTEGER NOT NULL,
    surah INTEGER NOT NULL,
    ayah INTEGER NOT NULL,
    x0 REAL NOT NULL,
    y0 REAL NOT NULL,
    x1 REAL NOT NULL,
    y1 REAL NOT NULL
);
CREATE INDEX ayah_segments_page ON ayah_segments(page);
CREATE INDEX ayah_segments_ayah ON ayah_segments(surah, ayah);

CREATE TABLE meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE VIRTUAL TABLE search USING fts5(
    surah UNINDEXED,
    ayah UNINDEXED,
    page UNINDEXED,
    text,
    tokenize = 'unicode61 remove_diacritics 2'
);
"#;

/// Каталог с `data/` — ищется в рантайме, чтобы собранный пакет работал
/// без переменных окружения:
///
/// 1. `QURAN_ROOT`
/// 2. рядом с бинарником: `<exe>/data`
/// 3. префикс: `<exe>/../share/mushaf`
/// 4. `~/.local/share/mushaf`
/// 5. дерево репозитория (разработка)
pub fn root() -> PathBuf {
    if let Ok(p) = std::env::var("QURAN_ROOT") {
        return PathBuf::from(p);
    }

    let has_db = |dir: &Path| dir.join("data/quran.db").exists();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if has_db(dir) {
                return dir.to_path_buf();
            }
            if let Some(prefix) = dir.parent() {
                let shared = prefix.join("share/mushaf");
                if has_db(&shared) {
                    return shared;
                }
            }
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        let user = PathBuf::from(home).join(".local/share/mushaf");
        if has_db(&user) {
            return user;
        }
    }

    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn db_path() -> PathBuf {
    root().join("data/quran.db")
}

pub struct Db {
    conn: Mutex<Connection>,
    pub total_pages: u16,
    pub total_ayahs: u32,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path).with_context(|| format!("open {}", path.display()))?;
        conn.pragma_update(None, "journal_mode", "WAL").ok();
        Self::from_conn(conn)
    }

    /// Открыть только для чтения — так работают пакеты, где база лежит на
    /// read-only носителе (AppImage, squashfs, /usr/share).
    pub fn open_read(path: &Path) -> Result<Self> {
        let conn = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
                | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .with_context(|| format!("open read-only {}", path.display()))?;
        Self::from_conn(conn)
    }

    fn from_conn(conn: Connection) -> Result<Self> {
        let total_pages: u16 = conn.query_row("SELECT MAX(page) FROM pages", [], |r| r.get(0))?;
        let total_ayahs: u32 = conn.query_row("SELECT COUNT(*) FROM verses", [], |r| r.get(0))?;
        Ok(Self {
            conn: Mutex::new(conn),
            total_pages,
            total_ayahs,
        })
    }

    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().expect("db mutex")
    }

    pub fn surahs(&self) -> Result<Vec<Surah>> {
        let c = self.conn();
        let mut st = c.prepare(
            "SELECT id, name_ar, name_ru, name_en, meaning_ru, verses_count, page_start, page_end, revelation, bismillah_pre
             FROM surahs ORDER BY id",
        )?;
        let rows = st.query_map([], |r| {
            Ok(Surah {
                id: r.get(0)?,
                name_ar: r.get(1)?,
                name_ru: r.get(2)?,
                name_en: r.get(3)?,
                meaning_ru: r.get(4)?,
                verses_count: r.get(5)?,
                page_start: r.get(6)?,
                page_end: r.get(7)?,
                revelation: r.get(8)?,
                bismillah_pre: r.get::<_, i64>(9)? != 0,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn page(&self, page: u16) -> Result<Option<PageData>> {
        let c = self.conn();
        let meta = c
            .query_row(
                "SELECT juz, hizb, sajda FROM pages WHERE page = ?1",
                params![page],
                |r| {
                    Ok((
                        r.get::<_, u8>(0)?,
                        r.get::<_, u8>(1)?,
                        r.get::<_, i64>(2)? != 0,
                    ))
                },
            )
            .optional()?;
        let Some((juz, hizb, sajda)) = meta else {
            return Ok(None);
        };

        let mut st = c.prepare(
            "SELECT surah, ayah, x0, y0, x1, y1 FROM ayah_segments
             WHERE page = ?1 ORDER BY y0, x1 DESC",
        )?;
        let segments = st
            .query_map(params![page], |r| {
                Ok(Segment {
                    surah: r.get(0)?,
                    ayah: r.get(1)?,
                    x0: r.get(2)?,
                    y0: r.get(3)?,
                    x1: r.get(4)?,
                    y1: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        if segments.is_empty() {
            return Ok(None);
        }

        let mut st = c.prepare(
            "SELECT surah, MIN(ayah), MAX(ayah) FROM ayah_segments WHERE page = ?1
             GROUP BY surah ORDER BY MIN(y0), MAX(x1) DESC",
        )?;
        let surahs = st
            .query_map(params![page], |r| {
                Ok(PageSurah {
                    id: r.get(0)?,
                    from_ayah: r.get(1)?,
                    to_ayah: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        Ok(Some(PageData {
            page,
            total_pages: self.total_pages,
            juz,
            hizb,
            sajda,
            segments,
            surahs,
        }))
    }

    pub fn ayah(&self, surah: u8, ayah: u16) -> Result<Option<AyahData>> {
        let c = self.conn();
        let row = c
            .query_row(
                "SELECT v.page, v.text, v.translation, g.text, g.start_surah, g.start_ayah, g.end_surah, g.end_ayah
                 FROM verses v LEFT JOIN tafsir_groups g ON g.id = v.tafsir_group
                 WHERE v.surah = ?1 AND v.ayah = ?2",
                params![surah, ayah],
                |r| {
                    Ok(AyahData {
                        surah,
                        ayah,
                        page: r.get(0)?,
                        text: r.get(1)?,
                        translation: r.get(2)?,
                        tafsir: r.get(3)?,
                        tafsir_start: r.get::<_, Option<u8>>(4)?.zip(r.get::<_, Option<u16>>(5)?),
                        tafsir_end: r.get::<_, Option<u8>>(6)?.zip(r.get::<_, Option<u16>>(7)?),
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn surah(&self, id: u8) -> Result<Option<SurahView>> {
        let c = self.conn();
        let surah = c
            .query_row(
                "SELECT id, name_ar, name_ru, name_en, meaning_ru, verses_count, page_start, page_end, revelation, bismillah_pre
                 FROM surahs WHERE id = ?1",
                params![id],
                |r| {
                    Ok(Surah {
                        id: r.get(0)?,
                        name_ar: r.get(1)?,
                        name_ru: r.get(2)?,
                        name_en: r.get(3)?,
                        meaning_ru: r.get(4)?,
                        verses_count: r.get(5)?,
                        page_start: r.get(6)?,
                        page_end: r.get(7)?,
                        revelation: r.get(8)?,
                        bismillah_pre: r.get::<_, i64>(9)? != 0,
                    })
                },
            )
            .optional()?;
        let Some(surah) = surah else {
            return Ok(None);
        };
        let mut st = c.prepare(
            "SELECT v.surah, v.ayah, v.page, v.text, v.translation, g.text
             FROM verses v LEFT JOIN tafsir_groups g ON g.id = v.tafsir_group
             WHERE v.surah = ?1 ORDER BY v.ayah",
        )?;
        let verses = st
            .query_map(params![id], |r| {
                Ok(Verse {
                    surah: r.get(0)?,
                    ayah: r.get(1)?,
                    page: r.get(2)?,
                    text: r.get(3)?,
                    translation: r.get(4)?,
                    tafsir: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Some(SurahView { surah, verses }))
    }

    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|t| {
                t.chars()
                    .filter(|c| c.is_alphanumeric())
                    .collect::<String>()
            })
            .filter(|t| !t.is_empty())
            .map(|t| format!("{t}*"))
            .collect();
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let c = self.conn();
        let mut st = c.prepare(
            "SELECT surah, ayah, page, snippet(search, 3, '', '', ' … ', 14)
             FROM search WHERE search MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let rows = st.query_map(params![terms.join(" "), limit], |r| {
            Ok(SearchHit {
                surah: r.get(0)?,
                ayah: r.get(1)?,
                page: r.get(2)?,
                snippet: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn divisions(&self) -> Result<Divisions> {
        let c = self.conn();
        let juz = c
            .prepare(
                "SELECT number, page, surah, ayah FROM (
                    SELECT juz AS number, page, surah, ayah,
                           ROW_NUMBER() OVER (PARTITION BY juz ORDER BY surah, ayah) AS rn
                    FROM verses
                 ) WHERE rn = 1 ORDER BY number",
            )?
            .query_map([], |r| {
                Ok(Division {
                    number: r.get(0)?,
                    page: r.get(1)?,
                    surah: r.get(2)?,
                    ayah: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let hizb = c
            .prepare(
                "SELECT number, page, surah, ayah FROM (
                    SELECT hizb AS number, page, surah, ayah,
                           ROW_NUMBER() OVER (PARTITION BY hizb ORDER BY surah, ayah) AS rn
                    FROM verses
                 ) WHERE rn = 1 ORDER BY number",
            )?
            .query_map([], |r| {
                Ok(Division {
                    number: r.get(0)?,
                    page: r.get(1)?,
                    surah: r.get(2)?,
                    ayah: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Divisions { juz, hizb })
    }

    pub fn page_of_ayah(&self, surah: u8, ayah: u16) -> Result<Option<u16>> {
        let c = self.conn();
        Ok(c.query_row(
            "SELECT page FROM verses WHERE surah = ?1 AND ayah = ?2",
            params![surah, ayah],
            |r| r.get(0),
        )
        .optional()?)
    }
}
