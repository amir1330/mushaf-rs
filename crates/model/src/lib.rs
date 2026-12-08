use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Surah {
    pub id: u8,
    pub name_ar: String,
    pub name_ru: String,
    pub name_en: String,
    pub meaning_ru: String,
    pub verses_count: u16,
    pub page_start: u16,
    pub page_end: u16,
    pub revelation: String,
    pub bismillah_pre: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Verse {
    pub surah: u8,
    pub ayah: u16,
    pub page: u16,
    pub text: String,
    pub translation: String,
    pub tafsir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurahView {
    pub surah: Surah,
    pub verses: Vec<Verse>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageSurah {
    pub id: u8,
    pub from_ayah: u16,
    pub to_ayah: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub surah: u8,
    pub ayah: u16,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageData {
    pub page: u16,
    pub total_pages: u16,
    pub juz: u8,
    pub hizb: u8,
    pub sajda: bool,
    pub segments: Vec<Segment>,
    pub surahs: Vec<PageSurah>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AyahData {
    pub surah: u8,
    pub ayah: u16,
    pub page: u16,
    pub text: String,
    pub translation: String,
    pub tafsir: Option<String>,
    pub tafsir_start: Option<(u8, u16)>,
    pub tafsir_end: Option<(u8, u16)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    pub surah: u8,
    pub ayah: u16,
    pub page: u16,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meta {
    pub total_pages: u16,
    pub total_ayahs: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Division {
    pub number: u16,
    pub page: u16,
    pub surah: u8,
    pub ayah: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Divisions {
    pub juz: Vec<Division>,
    pub hizb: Vec<Division>,
}
