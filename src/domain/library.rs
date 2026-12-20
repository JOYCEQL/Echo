//! Persisted library data; independent of the application and Rune.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const BOOKS: [&str; 7] = ["工作", "产品", "设计", "学习", "生活", "灵感", "回收站"];
pub const NOTEBOOKS: &str = "Work,Product,Design,Study,Life,Ideas";

pub fn configured_spaces(order: Option<&str>) -> impl Iterator<Item = &str> {
    order
        .into_iter()
        .flat_map(|s| s.split(','))
        .map(str::trim)
        .filter(|key| !key.is_empty() && *key != "回收站")
}

/// Settings record the user's ordering and empty spaces. Active pages also
/// establish membership, even if only part of a library has been copied.
pub fn space_order(saved: Option<&str>, pages: &[Note]) -> Vec<String> {
    let mut seen = HashSet::new();
    let active = pages
        .iter()
        .map(|page| page.notebook.as_str())
        .filter(|key| *key != "回收站");
    configured_spaces(saved)
        .chain(active)
        .filter(|key| seen.insert(*key))
        .map(str::to_owned)
        .collect()
}

/// Select once, before creating an editor. An empty selection is how Echo
/// records an intentional visit to an empty space.
pub fn initial_selection(
    pages: &[Note],
    spaces: &[String],
    selected: Option<&str>,
    selected_book: Option<&str>,
) -> (String, String) {
    if selected == Some("")
        && let Some(book) = spaces.iter().find(|s| Some(s.as_str()) == selected_book)
    {
        return (book.clone(), String::new());
    }
    // Within each priority, keep the library's page order. A page may have
    // moved since the selection was saved, so its current space wins.
    let page = pages
        .iter()
        .filter(|page| page.notebook != "回收站")
        .min_by_key(|page| {
            (
                Some(page.id.as_str()) != selected,
                Some(page.notebook.as_str()) != selected_book,
            )
        });
    match (page, spaces.first()) {
        (Some(page), _) => (page.notebook.clone(), page.id.clone()),
        (None, Some(book)) => (book.clone(), String::new()),
        (None, None) => (String::new(), String::new()),
    }
}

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
    pub board: Option<echo_board::Scene>,
    pub pan: [f32; 2],
    #[serde(default)]
    pub editor_version: u8,
    #[serde(default)]
    pub format: crate::doc_core::NoteFormat,
    #[serde(default)]
    pub doc: Option<crate::doc_core::DocDocument>,
}
