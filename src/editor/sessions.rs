use crate::{
    doc_core::{DocCore, DocDocument},
    doc_editor::{DocSession, DocumentRowIndex},
};

const RECENT_DOCUMENTS: usize = 3;

struct Paused {
    note_id: String,
    core: DocCore,
    index: Option<DocumentRowIndex>,
    scroll: [f32; 2],
}

#[derive(Default)]
pub struct Sessions {
    pub active: DocSession,
    pub scroll: [f32; 2],
    recent: Vec<Paused>,
    // Reading positions outlive the much larger editing histories for this window.
    positions: std::collections::HashMap<String, [f32; 2]>,
}

impl Sessions {
    fn take_active(&mut self) -> DocSession {
        // Window focus is reported by the host, independently of the page.
        let previous = std::mem::take(&mut self.active);
        self.active.window_focused = previous.window_focused;
        previous
    }

    fn pause(&mut self) -> Option<Paused> {
        let mut previous = self.take_active();
        let scroll = std::mem::take(&mut self.scroll);
        if previous.note_id.is_empty() || previous.core.dirty {
            return None;
        }
        // Live geometry, IME composition and native fields belong to the old surface.
        previous.core.preedit = None;
        previous.core.pending_marks = None;
        previous.core.break_coalescing();
        let index = previous.row_index.into_inner();
        Some(Paused {
            note_id: previous.note_id,
            core: previous.core,
            index: index.cacheable().then_some(index),
            scroll,
        })
    }

    pub fn clear(&mut self) {
        if let Some(previous) = self.pause() {
            if self.recent.len() == RECENT_DOCUMENTS {
                let oldest = self.recent.remove(0);
                self.positions.insert(oldest.note_id, oldest.scroll);
            }
            self.recent.push(previous);
        }
    }

    pub fn forget(&mut self, note: &str) {
        self.positions.remove(note);
        self.recent.retain(|entry| entry.note_id != note);
        if self.active.note_id == note {
            self.take_active();
            self.scroll = [0., 0.];
        }
    }

    pub fn load_document(&mut self, note: &str, doc: &DocDocument, focus: bool, pan: [f32; 2]) {
        // Take the destination out of the LRU before inserting the outgoing document.
        let paused = if self.active.note_id == note {
            self.pause()
        } else {
            let previous = self.recent.iter().position(|entry| entry.note_id == note)
                .map(|i| self.recent.remove(i));
            self.clear();
            previous
        };
        // Library undo or a rename can change a document without changing its ID.
        if let Some(paused) = paused && paused.core.doc == *doc {
            self.scroll = paused.scroll;
            self.active.load_core(note, paused.core, focus);
            if let Some(index) = paused.index {
                *self.active.row_index.get_mut() = index;
            }
        } else {
            self.scroll = self.positions.remove(note).unwrap_or(pan);
            self.active.load(note, doc.clone(), focus);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_editors_are_bounded_and_evicted_pages_keep_only_their_scroll() {
        let mut sessions = Sessions::default();
        let mut documents = Vec::new();
        for i in 0..8 {
            sessions.load_document(&i.to_string(), &DocDocument::empty(), true, [0.; 2]);
            sessions.active.core.insert_text(&format!("正文 {i}"));
            sessions.active.core.dirty = false;
            sessions.scroll = [0., 100. + i as f32];
            documents.push(sessions.active.core.doc.clone());
            assert!(sessions.recent.len() <= RECENT_DOCUMENTS);
        }
        // Restoring the least recently used of the three must not evict it first.
        sessions.load_document("4", &documents[4], true, [0.; 2]);
        assert!(sessions.active.core.can_undo());
        assert_eq!(sessions.scroll[1], 104.);
        sessions.load_document("0", &documents[0], true, [0.; 2]);
        assert_eq!(sessions.scroll[1], 100.);
        assert!(!sessions.active.core.can_undo());
        assert_eq!(sessions.active.core.doc, documents[0]);
        sessions.forget("1");
        sessions.load_document("1", &documents[1], true, [0., 20.]);
        assert_eq!(sessions.scroll[1], 20.);
        sessions.forget("4");
        sessions.load_document("4", &documents[4], true, [0.; 2]);
        assert!(!sessions.active.core.can_undo());
        assert_eq!(sessions.scroll, [0.; 2]);
    }
}
