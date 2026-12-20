//! Search is scoped to an open dialog. Pages stay in the library, only their
//! positions are shared with the result list. Actions always capture page IDs.
use crate::model::{Note, State};
use std::{
    hash::{Hash, Hasher},
    rc::Rc,
};

#[derive(Default)]
pub(super) struct SearchResults {
    query: Option<String>,
    page_count: usize,
    pub(super) rows: Rc<[usize]>,
    pub(super) version: u64,
    pub(super) selected: usize,
    pub(super) open_error: Option<String>,
}

struct Term<'a> {
    lower: &'a str,
    literal: &'a str,
    ascii: Option<u8>,
}

impl<'a> Term<'a> {
    fn new(lower: &'a str) -> Self {
        // A run without case, such as a Chinese word, must occur literally even
        // in a mixed query. U+0130 can add a combining dot when lowercased.
        let literal = lower
            .split(|c: char| c.is_lowercase() || c.is_uppercase() || c == '\u{307}')
            .max_by_key(|part| part.len())
            .expect("split includes the empty string");
        // Check one necessary byte before allocating a lowercase copy of a
        // paragraph. U+0130 and the Kelvin sign also lowercase to i and k.
        let ascii = lower
            .bytes()
            .find(|b| b.is_ascii_lowercase() && !matches!(b, b'i' | b'k'));
        Self {
            lower,
            literal,
            ascii,
        }
    }
    fn matches(&self, text: &str) -> bool {
        if self.literal.len() == self.lower.len() {
            return text.contains(self.lower);
        }
        if let Some(byte) = self.ascii
            && !text.as_bytes().contains(&byte)
            && !text.as_bytes().contains(&byte.to_ascii_uppercase())
        {
            return false;
        }
        (self.literal.is_empty() || text.contains(self.literal))
            && text.to_lowercase().contains(self.lower)
    }
    fn in_body(&self, note: &Note) -> bool {
        self.matches(&note.preview)
            || note
                .board
                .as_ref()
                .is_some_and(|scene| scene.items.iter().any(|item| self.matches(&item.text)))
            || note
                .doc
                .as_ref()
                .is_some_and(|doc| doc.any_plain_line(|text| self.matches(text)))
    }
}

impl SearchResults {
    pub(super) fn update(&mut self, s: &State) {
        let query = s.query.text.trim().to_lowercase();
        let same_library = self.page_count == s.notes.len();
        if same_library && self.query.as_ref() == Some(&query) {
            return;
        }
        let term = Term::new(&query);
        let mut hits = Vec::new();
        let check = |index: usize| {
            let note = &s.notes[index];
            if note.notebook == "回收站" {
                return;
            }
            let title_match = query.is_empty() || term.matches(&note.title);
            if title_match || term.in_body(note) {
                hits.push((index, title_match));
            }
        };
        // Extending a keyword can only remove matches. A deletion, replacement
        // or newly opened dialog starts from the complete library.
        if same_library && self.query.as_ref().is_some_and(|q| query.starts_with(q)) {
            self.rows.iter().copied().for_each(check);
        } else {
            (0..s.notes.len()).for_each(check);
        }
        hits.sort_unstable_by(|&(i, a), &(j, b)| {
            let (left, right) = (&s.notes[i], &s.notes[j]);
            b.cmp(&a)
                .then_with(|| right.updated.cmp(&left.updated))
                .then_with(|| left.id.cmp(&right.id))
        });
        let mut version = std::collections::hash_map::DefaultHasher::new();
        self.rows = hits
            .into_iter()
            .map(|(i, _)| {
                s.notes[i].id.hash(&mut version);
                i
            })
            .collect();
        self.version = version.finish();
        self.query = Some(query);
        self.page_count = s.notes.len();
        self.selected = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::Term;

    #[test]
    fn search_filters_keep_unicode_case_matches() {
        for c in char::MIN..=char::MAX {
            if !c.is_uppercase() {
                continue;
            }
            let source = c.to_string();
            for part in source.to_lowercase().chars() {
                assert!(
                    Term::new(&part.to_string()).matches(&source),
                    "{c} -> {part}"
                );
            }
        }
        for (text, query) in [
            ("İstanbul", "i\u{307}stanbul"),
            ("Kelvin", "kelvin"),
            ("中文 ÉCHO", "中文 écho"),
            ("Σχολή", "σχολή"),
            ("123. ABC", "123. abc"),
        ] {
            assert_eq!(
                Term::new(query).matches(text),
                text.to_lowercase().contains(query)
            );
        }
    }
}
