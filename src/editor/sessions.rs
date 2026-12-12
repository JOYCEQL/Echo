use crate::{doc_core::DocDocument, doc_editor::DocSession};

#[derive(Default)]
pub struct Sessions {
    pub active: DocSession,
}

impl Sessions {
    pub fn clear(&mut self) {
        self.active = DocSession::default();
    }

    pub fn load_document(&mut self, note: &str, doc: DocDocument, focus: bool) {
        self.clear();
        self.active.load(note, doc, focus);
    }
}
