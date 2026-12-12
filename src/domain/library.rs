//! Persisted library data; independent of the application and Rune.

use serde::{Deserialize, Serialize};

pub const BOOKS: [&str; 7] = ["工作", "产品", "设计", "学习", "生活", "灵感", "回收站"];
/// Built-in keys from older libraries keep their names on disk.
pub fn english_space_name(key: &str) -> &str {
    match key {
        "工作" => "Work",
        "产品" => "Product",
        "设计" => "Design",
        "学习" => "Study",
        "生活" => "Life",
        "灵感" => "Ideas",
        "回收站" => "Trash",
        name => name,
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Note {
    pub id: String,
    pub notebook: String,
    pub original_book: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub title: String,
    pub preview: String,
    pub stamp: String,
    pub updated: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<crate::board::Scene>,
    pub pan: [f32; 2],
    #[serde(default)]
    pub editor_version: u8,
    #[serde(default)]
    pub format: crate::doc_core::NoteFormat,
    #[serde(default)]
    pub doc: Option<crate::doc_core::DocDocument>,
}
