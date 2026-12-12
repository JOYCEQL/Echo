use crate::{
    doc_core::DocDocument,
    doc_editor::{DocSession, DocumentRowIndex},
};

#[derive(Default)]
pub struct Sessions {
    pub active: DocSession,
    recent: Vec<(String, DocumentRowIndex)>,
}

impl Sessions {
    pub fn clear(&mut self) {
        let previous = std::mem::take(&mut self.active);
        let index = previous.row_index.into_inner();
        // Keep only structural paths. Selection, live geometry and undo belong to
        // the outgoing editor. Each reused index checks the new tree before use.
        if !previous.note_id.is_empty() && index.cacheable() {
            self.recent.retain(|(id, _)| id != &previous.note_id);
            if self.recent.len() == 3 {
                self.recent.remove(0);
            }
            self.recent.push((previous.note_id, index));
        }
    }

    pub fn load_document(&mut self, note: &str, doc: DocDocument, focus: bool) {
        self.clear();
        self.active.load(note, doc, focus);
        if let Some(position) = self.recent.iter().position(|(id, _)| id == note) {
            *self.active.row_index.get_mut() = self.recent.remove(position).1;
        }
    }
}
