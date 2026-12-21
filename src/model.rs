use crate::doc_core::NoteFormat;
use crate::storage::{Store, data_root};
use crate::startup::StartupError;
use rune::{Image, ImageCache, TextEdit};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};



pub use crate::identity::{now, uid};
pub use crate::library_data::Note;
#[cfg(test)]
use crate::library_data::BOOKS;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceMode {
    Whiteboard,
    Document,
}
impl WorkspaceMode {
    pub fn from_format(format: NoteFormat) -> Self {
        match format {
            NoteFormat::Document => Self::Document,
            NoteFormat::Whiteboard => Self::Whiteboard,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Whiteboard => "whiteboard",
            Self::Document => "document",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Whiteboard => "白板",
            Self::Document => "结构化文档",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}
impl Theme {
    pub fn is_dark(self) -> bool {
        self == Self::Dark
    }
    pub fn choose(self, light: u32, dark: u32) -> u32 {
        if self.is_dark() { dark } else { light }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    Appearance,
    Shortcuts,
    Data,
    Trash,
    Updates,
}
#[derive(Clone, PartialEq, Debug)]
pub enum RenameTarget {
    Book(usize),
    Note(String),
}
impl RenameTarget {
    pub fn row_key(&self) -> String {
        match self {
            Self::Book(i) => format!("book-{i}"),
            Self::Note(id) => format!("note-{id}"),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum NavDrag {
    Book {
        source_idx: usize,
        target_idx: usize,
        pointer: [f32; 2],
    },
    Note {
        note_id: String,
        book: String,
        parent_id: Option<String>,
        source_idx: usize,
        target_idx: usize,
        drop_into_book: Option<String>,
        valid_drop: bool,
        pointer: [f32; 2],
    },
}

enum WorkspaceFocus {
    Native(String),
    Editor {
        cell: Option<(u64, usize, usize)>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageMenu {
    pub note_id: String,
    pub point: [f32; 2],
    pub return_focus: Option<String>,
}

struct BoardImage {
    // Hold the allocation while its address is used as the cache key.
    _source: std::sync::Arc<echo_board::PictureData>,
    image: Image,
    loading: bool,
    visible: bool,
}

pub struct State {
    pub updater: crate::update::Updater,
    pub editor: crate::editor_sessions::Sessions,
    pub language: crate::i18n::Language,
    pub show_welcome_actions: bool,
    pub onboarding: Option<crate::onboarding::Intro>,
    pub(crate) welcome_after_install: bool,
    pub pending_document_save: Option<(std::time::Instant, std::time::Instant)>,
    pub document_save_failed: bool,
    pub external_conflict: bool,
    pub recent_libraries: Vec<PathBuf>,
    save_alert: Option<String>,
    pending_navigation: Option<std::time::Instant>,
    pub nav_focus: Option<String>,
    pub pane_widths: crate::panes::Widths,
    pub pane_resize: Option<crate::panes::Resize>,
    pub pane_hover: Option<crate::panes::Boundary>,
    pub renaming: Option<RenameTarget>,
    pub name_input: TextEdit,
    pub(crate) book_names: HashMap<String, String>,
    pub store: Store,
    pub notes: Vec<Note>,
    pub current: String,
    pub book: String,
    pub board: echo_board::Engine,
    pub board_text: TextEdit,
    pub board_query: TextEdit,
    board_images: std::cell::RefCell<HashMap<usize, BoardImage>>,
    pub scroll_pos: std::rc::Rc<std::cell::Cell<rune::ScrollPos>>,
    pub pending_scroll: Option<[f32; 2]>,

    pub query: TextEdit,
    pub last_search_query: String,
    pub search_open: bool,
    pub library_dialogs: crate::library_ui::Dialogs,
    pub cache: Option<ImageCache>,
    pub formulas: crate::rich_render::Formulas,
    pub page_icons: crate::page_icons::PageIcons,
    pending_images: std::cell::RefCell<HashMap<[u8; 32], Image>>,
    pub display_scale: std::cell::Cell<f32>,
    pub undo: Vec<Vec<std::sync::Arc<Note>>>,
    pub redo: Vec<Vec<std::sync::Arc<Note>>>,
    pub ui_scale: std::cell::Cell<f32>,
    pub window_chrome: std::cell::Cell<rune::ChromeInsets>,
    pub settings: Option<SettingsPage>,
    pub reader: Option<crate::reader::Reader>,
    workspace_focus: Option<WorkspaceFocus>,
    pub list_offset: std::rc::Rc<std::cell::Cell<[f32; 2]>>,
    pub native_ready: bool,
    #[cfg(target_os = "windows")]
    pub gpu_presented: bool,
    pub sidebar_material: crate::material::Settings,
    pub doc_options_open: bool,
    pub doc_options_anchor: [f32; 4],
    pub page_menu: Option<PageMenu>,
    pub system_dark: std::cell::Cell<bool>,
    pub message: Option<String>,
    pub clock: f64,
    pub mode: WorkspaceMode,
    pub tree_expanded: std::collections::HashSet<String>,
    doc_outlines: std::collections::BTreeSet<String>,
    pub hovered_nav: Option<String>,
    pub sidebar_collapsed: bool,
    pub book_order: Vec<String>,
    #[allow(dead_code)]
    #[allow(dead_code)]
    pub nav_drag: Option<NavDrag>,
    pub nav_row_rects: HashMap<String, [f32; 4]>,
    pub(crate) page_index: std::cell::RefCell<crate::page_tree::PageIndex>,
    pub just_dragged_nav: bool,
    pub window_waker: Option<rune::Waker>,
    pub nav_history: crate::split::NavHistory,
    pub split: Option<crate::split::SplitPane>,
}
impl Drop for State {
    fn drop(&mut self) {
        if self.pending_navigation.is_some() || self.pending_document_save.is_some() || self.store.saving() {
            self.save();
        }
    }
}

impl State {
    pub fn theme(&self) -> Theme {
        if self.sidebar_material.is_dark(self.system_dark.get()) {
            Theme::Dark
        } else {
            Theme::Light
        }
    }
    pub fn set_look_mode(&mut self, mode: crate::material::LookMode) {
        self.sidebar_material.mode = mode;
        #[cfg(target_os = "macos")]
        if self.native_ready {
            crate::appearance::apply(mode);
        }
        self.save_sidebar_material();
    }

    pub fn new() -> Self {
        let root = data_root();
        Self::try_from_root(root.clone()).unwrap_or_else(|error| error.exit(&root))
    }
    #[cfg(test)]
    pub fn from_root(root: PathBuf) -> Self {
        Self::try_from_root(root).expect("open isolated test library")
    }
    pub(crate) fn try_from_root(root: PathBuf) -> Result<Self, StartupError> {
        let source = crate::storage::LibrarySource::read(root).map_err(StartupError::Open)?;
        // Validate a single settings snapshot before writing any first-run examples.
        // In particular, a malformed file is never an indication of an empty library.
        let mut prefs = source.preferences().map_err(|e| StartupError::Settings(None, e))?;
        let preference = |key: &str| prefs.get(key).map(String::as_str);
        let language = crate::i18n::Language::from_preference(preference("ui_language"))
            .map_err(|e| StartupError::Settings(None, e.into()))?;
        let invalid = |key: &str, e: serde_json::Error| {
            StartupError::Settings(Some(language), format!("{key}: {e}"))
        };
        let sidebar_material: crate::material::Settings = preference("sidebar_material_light")
            .map(serde_json::from_str)
            .transpose()
            .map_err(|e| invalid("sidebar_material_light", e))?
            .unwrap_or_default();
        if sidebar_material.grain > 100 {
            return Err(StartupError::Settings(Some(language), "sidebar_material_light.grain must be in 0..=100".into()));
        }
        let pane_widths = preference("pane_widths_light")
            .map(serde_json::from_str)
            .transpose()
            .map_err(|e| invalid("pane_widths_light", e))?
            .unwrap_or_default();
        let doc_outlines = preference("document_outlines")
            .map(serde_json::from_str)
            .transpose()
            .map_err(|e| invalid("document_outlines", e))?
            .unwrap_or_default();
        // An empty index is still an existing library, including after the
        // last space was deleted and only the settings file went missing.
        let has_index = source.has_index();
        let recovered_new_library = source.recovered_new_library;
        let (mut store, mut notes) = source.load(&prefs).map_err(|e| StartupError::Read(language, e))?;
        let first_launch = !has_index && notes.is_empty() && !prefs.contains_key("book_order");
        if first_launch {
            notes = crate::welcome::initialize(&mut store, language)
                .map_err(|e| StartupError::Welcome(language, e))?;
            prefs = store.preferences().map_err(|e| StartupError::Settings(Some(language), e))?;
        }
        let preference = |key: &str| prefs.get(key).map(String::as_str);
        let book_order = crate::library_data::space_order(preference("book_order"), &notes);
        let (book, current) = crate::library_data::initial_selection(
            &notes,
            &book_order,
            preference("selected"),
            preference("selected_book"),
        );
        // Recovery finished creating the sample pages before the first window
        // could appear. Show the actions once without installing anything again.
        let recovered_welcome = recovered_new_library
            && current == crate::welcome::DOCUMENT_ID
            && notes.len() == 2
            && notes.iter().any(|n| n.id == crate::welcome::BOARD_ID);
        let sidebar_collapsed = matches!(preference("sidebar_collapsed"), Some("1" | "true"));
        let mut tree_expanded = std::collections::HashSet::new();
        if let Some(first) = book_order.first() {
            tree_expanded.insert(format!("book:{first}"));
        }
        if !book.is_empty() {
            tree_expanded.insert(format!("book:{book}"));
        }
        for note in &notes {
            if let Some(pid) = &note.parent_id {
                tree_expanded.insert(pid.clone());
            }
        }
        // Names are independent of membership. A page moved externally can
        // reveal an existing space on refresh, without a restart.
        let book_names = prefs
            .iter()
            .filter_map(|(field, value)| {
                let key = field.strip_prefix("book-name/")?;
                Some((key.to_owned(), value.clone()))
            })
            .collect();
        let mut state = Self {
            editor: Default::default(),
            language,
            onboarding: None,
            show_welcome_actions: first_launch || recovered_welcome,
            welcome_after_install: preference("welcome_after_install") == Some("1"),
            pane_widths,
            pane_resize: None,
            pane_hover: None,
            nav_focus: None,
            renaming: None,
            name_input: TextEdit::new(""),
            book_names,
            updater: crate::update::Updater::new(matches!(preference("automatic_updates"), None | Some("true"))),
            store,
            notes,
            current,
            book,
            board: Default::default(),
            board_text: Default::default(),
            board_query: Default::default(),
            board_images: Default::default(),
            scroll_pos: std::rc::Rc::new(std::cell::Cell::new(rune::ScrollPos::default())),
            pending_scroll: Some([0., 0.]),

            query: TextEdit::new(""),
            last_search_query: String::new(),
            search_open: false,
            library_dialogs: crate::library_ui::Dialogs::default(),
            cache: None,
            formulas: Default::default(),
            page_icons: Default::default(),
            pending_images: Default::default(),
            display_scale: std::cell::Cell::new(1.),
            undo: vec![],
            redo: vec![],
            ui_scale: std::cell::Cell::new(1.),
            window_chrome: std::cell::Cell::new(rune::ChromeInsets::default()),
            settings: None,
            reader: None,
            workspace_focus: None,
            list_offset: Default::default(),
            native_ready: false,
            #[cfg(target_os = "windows")]
            gpu_presented: false,
            sidebar_material,
            doc_options_open: false,
            doc_options_anchor: [0.; 4],
            page_menu: None,
            system_dark: std::cell::Cell::new(false),
            message: None,
            clock: 0.,
            pending_document_save: None,
            document_save_failed: false,
            external_conflict: false,
            recent_libraries: crate::storage::load_library_config().recent,
            save_alert: None,
            pending_navigation: None,
            mode: WorkspaceMode::Document,
            tree_expanded,
            doc_outlines,
            hovered_nav: None,
            sidebar_collapsed,
            book_order,
            nav_drag: None,
            nav_row_rects: HashMap::new(),
            page_index: Default::default(),
            just_dragged_nav: false,
            window_waker: None,
            nav_history: Default::default(),
            split: None,
        };
        state.ensure_selected_note();
        state.rebuild_editors();
        state.load_active_doc_session(false);
        Ok(state)
    }
    pub fn active_format(&self) -> crate::doc_core::NoteFormat {
        match self.mode {
            WorkspaceMode::Document => crate::doc_core::NoteFormat::Document,
            WorkspaceMode::Whiteboard => crate::doc_core::NoteFormat::Whiteboard,
        }
    }
    #[cfg(test)]
    pub fn seed_doc_notes_if_needed(&mut self) {
        use crate::doc_core::NoteFormat;
        if self.store.preference("document_seeded").as_deref() == Some("1")
            || self.notes.iter().any(|n| n.format == NoteFormat::Document)
        {
            return;
        }
        let seeded = crate::doc_core::seed_documents();
        let mut created_ids: Vec<String> = Vec::with_capacity(seeded.len());
        let base_ts = now();
        for (idx, (book, parent_idx, doc)) in seeded.into_iter().enumerate() {
            if !self.book_order.contains(&book) {
                created_ids.push(String::new());
                continue;
            }
            let id = uid();
            let parent_id =
                parent_idx.and_then(|pi| created_ids.get(pi).filter(|id| !id.is_empty()).cloned());
            let title_text = doc.title.text.trim();
            let title = if title_text.is_empty() {
                self.tr("无标题文档").to_owned()
            } else {
                title_text.to_owned()
            };
            let preview_text = doc.preview_text();
            let preview = if preview_text.is_empty() {
                self.tr("开始输入正文…").to_owned()
            } else {
                preview_text
            };
            self.tree_expanded.insert(format!("book:{book}"));
            if let Some(pid) = &parent_id {
                self.tree_expanded.insert(pid.clone());
            }
            self.notes.push(Note {
                id: id.clone(),
                notebook: book.clone(),
                original_book: book,
                parent_id,
                title,
                preview,
                stamp: "刚刚".into(),
                updated: base_ts - idx as i64,
                board: None,
                pan: [0., 0.],
                editor_version: 7,
                format: NoteFormat::Document,
                doc: Some(doc),
            });
            created_ids.push(id);
        }
        if let Err(error) = self.store.set_preference("document_seeded", "1") {
            self.message = Some(format!("{}: {error}", self.tr("保存失败")));
        }
    }
    pub fn ensure_selected_note(&mut self) {
        if self.book_order.is_empty() {
            self.book.clear();
            self.current.clear();
            self.mode = WorkspaceMode::Document;
            return;
        }
        if !self
            .notes
            .iter()
            .any(|n| n.id == self.current && n.notebook == self.book)
        {
            self.current = self
                .notes
                .iter()
                .find(|n| n.notebook == self.book)
                .map(|n| n.id.clone())
                .unwrap_or_default();
        }
        if let Some(note) = self.notes.iter().find(|n| n.id == self.current) {
            self.mode = WorkspaceMode::from_format(note.format);
            self.tree_expanded.insert(format!("book:{}", note.notebook));
            if let Some(pid) = &note.parent_id {
                self.tree_expanded.insert(pid.clone());
            }
        } else {
            self.mode = WorkspaceMode::Document;
        }
    }
    pub fn load_active_doc_session(&mut self, focus: bool) {
        if self.mode != WorkspaceMode::Document {
            self.editor.active.focused = false;
            return;
        }
        let fmt = crate::doc_core::NoteFormat::Document;
        if let Some(n) = self
            .notes
            .iter()
            .find(|n| n.id == self.current && n.format == fmt)
        {
            let doc = n.doc.as_ref().expect("document note has a document");
            self.editor.load_document(&n.id, doc, focus, n.pan);
            self.pending_scroll = Some(self.editor.scroll);
        } else {
            self.editor.clear();
        }
    }
    pub fn save_doc_image_bytes(&mut self, bytes: &[u8], ext: &str) -> Result<String, String> {
        let rel = format!("images/{}.{}", uid(), ext.trim_start_matches('.'));
        if let Some(parent) = self.store.root.join(&rel).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(self.store.root.join(&rel), bytes).map_err(|e| e.to_string())?;
        Ok(rel)
    }
    pub fn book_at(&self, slot: usize) -> &str {
        &self.book_order[slot]
    }
    pub fn delete_notebook(&mut self, book: &str) -> Result<(), String> {
        if !self.book_order.iter().any(|key| key == book) {
            return Err(self.tr("空间不存在").into());
        }
        self.finish_edit();
        if self.document_save_failed {
            return Err(self.tr("请先保存当前内容，再删除空间").into());
        }
        let mut notes = self.notes.clone();
        for note in notes.iter_mut().filter(|note| note.notebook == book) {
            note.original_book = book.into();
            note.notebook = "回收站".into();
            note.updated = now();
            note.stamp = "刚刚".into();
        }
        let order: Vec<_> = self
            .book_order
            .iter()
            .filter(|key| *key != book)
            .cloned()
            .collect();
        let next_book = if self.book == book {
            order.first().cloned().unwrap_or_default()
        } else {
            self.book.clone()
        };
        let current = if self.book == book {
            notes
                .iter()
                .find(|note| note.notebook == next_book)
                .map(|note| note.id.clone())
                .unwrap_or_default()
        } else {
            self.current.clone()
        };
        // Move Markdown, update the index and hide the notebook in one durable transaction.
        self.store.save_with_preferences(
            &notes,
            &current,
            &[
                ("book_order", &order.join(",")),
                ("selected_book", &next_book),
                ("document_seeded", "1"),
            ],
        )?;
        self.notes = notes;
        self.book_order = order;
        self.book = next_book;
        self.current = current;
        self.undo.clear();
        self.redo.clear();
        self.nav_drag = None;
        self.nav_focus = None;
        self.tree_expanded.remove(&format!("book:{book}"));
        self.ensure_selected_note();
        self.pending_scroll = Some(self.note().map(|n| n.pan).unwrap_or([0., 0.]));
        self.rebuild_editors();
        self.load_active_doc_session(false);
        Ok(())
    }
    pub fn move_book(&mut self, from_slot: usize, to_slot: usize) -> bool {
        if from_slot >= self.book_order.len() {
            return false;
        }
        let insert_at = if to_slot > from_slot {
            (to_slot - 1).min(self.book_order.len() - 1)
        } else {
            to_slot.min(self.book_order.len() - 1)
        };
        if insert_at == from_slot {
            return false;
        }
        let mut order = self.book_order.clone();
        let item = order.remove(from_slot);
        order.insert(insert_at, item);
        if let Err(e) = self.store.set_preference("book_order", &order.join(",")) {
            self.message = Some(format!("{}: {e}", self.tr("空间排序保存失败")));
            return false;
        }
        self.book_order = order;
        true
    }

    #[allow(dead_code)]
    #[allow(dead_code)]
    #[allow(dead_code)]
    #[allow(dead_code)]

    fn is_descendant_note(&self, candidate_id: &str, ancestor_id: &str) -> bool {
        let mut cursor = Some(candidate_id);
        let mut guard = 0;
        while let Some(cid) = cursor {
            if cid == ancestor_id {
                return true;
            }
            if guard > 24 {
                break;
            }
            guard += 1;
            cursor = self
                .notes
                .iter()
                .find(|n| n.id == cid)
                .and_then(|n| n.parent_id.as_deref());
        }
        false
    }
    pub fn move_note_to_book(&mut self, note_id: &str, target_book: &str) -> bool {
        let Some(idx) = self.notes.iter().position(|n| n.id == note_id) else {
            return false;
        };
        if self.notes[idx].notebook == target_book && self.notes[idx].parent_id.is_none() {
            return false;
        }
        self.finish_edit();
        if self.document_save_failed {
            return false;
        }
        self.remember();
        let mut tree_ids = vec![note_id.to_owned()];
        let mut changed = true;
        while changed {
            changed = false;
            for n in &self.notes {
                if let Some(pid) = &n.parent_id {
                    if tree_ids.contains(pid) && !tree_ids.contains(&n.id) {
                        tree_ids.push(n.id.clone());
                        changed = true;
                    }
                }
            }
        }
        for n in &mut self.notes {
            if n.id == note_id {
                n.parent_id = None;
                n.notebook = target_book.to_owned();
                n.original_book = target_book.to_owned();
            } else if tree_ids.contains(&n.id) {
                n.notebook = target_book.to_owned();
                n.original_book = target_book.to_owned();
            }
        }
        self.tree_expanded.insert(format!("book:{target_book}"));
        if self.note().is_some_and(|n| n.notebook == target_book) {
            self.book = target_book.to_owned();
        }
        self.save();
        true
    }
    pub fn reorder_note(
        &mut self,
        note_id: &str,
        target_book: &str,
        target_parent: Option<String>,
        target_sibling_slot: usize,
    ) -> bool {
        if !self.notes.iter().any(|n| n.id == note_id) {
            return false;
        }
        if target_parent
            .as_deref()
            .is_some_and(|pid| self.is_descendant_note(pid, note_id))
        {
            return false;
        }
        let siblings: Vec<String> = self
            .notes
            .iter()
            .filter(|n| n.notebook == target_book && n.parent_id == target_parent)
            .map(|n| n.id.clone())
            .collect();
        let current_slot = siblings.iter().position(|id| id == note_id);
        let insert_at = match current_slot {
            Some(src) if target_sibling_slot > src => {
                (target_sibling_slot - 1).min(siblings.len().saturating_sub(1))
            }
            Some(_) => target_sibling_slot.min(siblings.len().saturating_sub(1)),
            None => target_sibling_slot.min(siblings.len()),
        };
        if current_slot == Some(insert_at) {
            return false;
        }
        self.finish_edit();
        if self.document_save_failed {
            return false;
        }
        self.remember();
        let Some(note_pos) = self.notes.iter().position(|n| n.id == note_id) else {
            return false;
        };
        let mut moved = self.notes.remove(note_pos);
        let book_changed = moved.notebook != target_book;
        moved.notebook = target_book.to_owned();
        moved.original_book = target_book.to_owned();
        moved.parent_id = target_parent.clone();
        if book_changed {
            let mut tree_ids = vec![note_id.to_owned()];
            let mut grew = true;
            while grew {
                grew = false;
                for n in &self.notes {
                    if let Some(pid) = &n.parent_id {
                        if tree_ids.contains(pid) && !tree_ids.contains(&n.id) {
                            tree_ids.push(n.id.clone());
                            grew = true;
                        }
                    }
                }
            }
            for n in &mut self.notes {
                if tree_ids.contains(&n.id) {
                    n.notebook = target_book.to_owned();
                    n.original_book = target_book.to_owned();
                }
            }
        }
        let remaining_siblings: Vec<String> = self
            .notes
            .iter()
            .filter(|n| n.notebook == target_book && n.parent_id == target_parent)
            .map(|n| n.id.clone())
            .collect();
        if insert_at < remaining_siblings.len() {
            let anchor_id = &remaining_siblings[insert_at];
            let anchor_pos = self
                .notes
                .iter()
                .position(|n| &n.id == anchor_id)
                .unwrap_or(self.notes.len());
            self.notes.insert(anchor_pos, moved);
        } else if let Some(last_id) = remaining_siblings.last() {
            let last_pos = self
                .notes
                .iter()
                .position(|n| &n.id == last_id)
                .map_or(self.notes.len(), |p| p + 1);
            self.notes.insert(last_pos, moved);
        } else {
            self.notes.insert(0, moved);
        }
        self.tree_expanded.insert(format!("book:{target_book}"));
        if let Some(pid) = &target_parent {
            self.tree_expanded.insert(pid.clone());
        }
        if self.note().is_some_and(|n| n.notebook == target_book) {
            self.book = target_book.to_owned();
        }
        self.save();
        true
    }
    pub fn reorder_note_in_book(&mut self, note_id: &str, book: &str, target_slot: usize) -> bool {
        let book_ids: Vec<String> = self
            .notes
            .iter()
            .filter(|n| n.notebook == book)
            .map(|n| n.id.clone())
            .collect();
        let Some(src_idx) = book_ids.iter().position(|id| id == note_id) else {
            return false;
        };
        let insert_at = if target_slot > src_idx {
            (target_slot - 1).min(book_ids.len().saturating_sub(1))
        } else {
            target_slot.min(book_ids.len().saturating_sub(1))
        };
        if insert_at == src_idx {
            return false;
        }
        self.finish_edit();
        if self.document_save_failed { return false; }
        self.remember();
        let Some(note_pos) = self.notes.iter().position(|n| n.id == note_id) else {
            return false;
        };
        let moved = self.notes.remove(note_pos);
        let remaining: Vec<String> = self
            .notes
            .iter()
            .filter(|n| n.notebook == book)
            .map(|n| n.id.clone())
            .collect();
        if insert_at < remaining.len() {
            let anchor_id = &remaining[insert_at];
            let anchor_pos = self
                .notes
                .iter()
                .position(|n| &n.id == anchor_id)
                .unwrap_or(self.notes.len());
            self.notes.insert(anchor_pos, moved);
        } else if let Some(last_id) = remaining.last() {
            let last_pos = self
                .notes
                .iter()
                .position(|n| &n.id == last_id)
                .map_or(self.notes.len(), |p| p + 1);
            self.notes.insert(last_pos, moved);
        } else {
            self.notes.insert(0, moved);
        }
        self.save();
        true
    }
    pub fn empty_trash(&mut self) -> usize {
        self.clear_trash(Some(self.active_format()))
    }
    pub fn empty_all_trash(&mut self) -> usize {
        self.clear_trash(None)
    }
    fn clear_trash(&mut self, format: Option<NoteFormat>) -> usize {
        let trashed_ids: Vec<String> = self
            .notes
            .iter()
            .filter(|n| n.notebook == "回收站" && format.is_none_or(|f| n.format == f))
            .map(|n| n.id.clone())
            .collect();
        if trashed_ids.is_empty() {
            return 0;
        }
        let count = trashed_ids.len();
        self.finish_edit();
        if self.document_save_failed { return 0; }
        self.remember();
        for id in &trashed_ids {
            self.editor.forget(id);
        }
        self.notes
            .retain(|n| !(n.notebook == "回收站" && format.is_none_or(|f| n.format == f)));
        self.ensure_selected_note();
        self.rebuild_editors();
        self.load_active_doc_session(false);
        self.save();
        self.message = Some(if self.language.is_english() {
            format!("Trash emptied ({count} notes). Press ⌘Z to undo.")
        } else {
            format!("已清空回收站（共清理 {count} 篇内容，可按 ⌘Z 撤销）")
        });
        count
    }
    pub fn delete_note_permanently(&mut self, id: &str) {
        if !self.notes.iter().any(|n| n.id == id) {
            return;
        }
        self.finish_edit();
        if self.document_save_failed { return; }
        self.remember();
        self.editor.forget(id);
        self.notes.retain(|n| n.id != id);

        self.ensure_selected_note();
        self.rebuild_editors();
        self.load_active_doc_session(false);
        self.save();
    }
    pub fn restore_note_by_id(&mut self, id: &str) {
        let Some(idx) = self
            .notes
            .iter()
            .position(|n| n.id == id && n.notebook == "回收站")
        else {
            return;
        };
        self.finish_edit();
        if self.document_save_failed {
            return;
        }
        let restored_book = self.notes[idx].original_book.clone();
        if restored_book.is_empty() || restored_book == "回收站" {
            self.message = Some(self.tr("无法恢复：笔记缺少原空间信息").into());
            return;
        }
        let mut notes = self.notes.clone();
        notes[idx].notebook = restored_book.clone();
        notes[idx].updated = now();
        notes[idx].stamp = "刚刚".into();
        // A restored child needs its ancestors to be reachable in the page tree.
        let mut parent = notes[idx].parent_id.clone();
        let mut visited = std::collections::HashSet::from([id.to_owned()]);
        while let Some(parent_id) = parent {
            if !visited.insert(parent_id.clone()) {
                break;
            }
            let Some(ancestor) = notes
                .iter_mut()
                .find(|n| n.id == parent_id && n.original_book == restored_book)
            else {
                break;
            };
            if ancestor.notebook == "回收站" {
                ancestor.notebook = restored_book.clone();
                ancestor.updated = now();
                ancestor.stamp = "刚刚".into();
            }
            parent = ancestor.parent_id.clone();
        }
        let mut order = self.book_order.clone();
        if !order.contains(&restored_book) {
            order.push(restored_book.clone());
        }
        if let Err(error) = self.store.save_with_preferences(
            &notes,
            &self.current,
            &[("book_order", &order.join(","))],
        ) {
            self.message = Some(format!("{}: {error}", self.tr("保存失败")));
            return;
        }
        self.remember();
        self.notes = notes;
        self.book_order = order;
        self.workspace_focus = None;
        if self.book.is_empty() {
            self.book = restored_book.clone();
        }
        self.tree_expanded.insert(format!("book:{restored_book}"));
        if self.current == id || self.current.is_empty() {
            self.current = id.to_string();
            self.book = restored_book;
        }
        self.ensure_selected_note();
        self.rebuild_editors();
        self.load_active_doc_session(false);
        self.save();
    }
    pub fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        let val = if self.sidebar_collapsed { "1" } else { "0" };
        if let Err(e) = self.store.set_preference("sidebar_collapsed", val) {
            self.message = Some(format!("{}: {e}", self.tr("侧边栏状态保存失败")));
        }
    }
    fn capture_document_scroll(&mut self) {
        if self.mode == WorkspaceMode::Document
            && self.editor.active.note_id == self.current
            && self.settings.is_none()
            && self.reader.is_none()
            && self.pending_scroll.is_none()
        {
            self.editor.scroll = self.scroll_pos.get().offset;
        }
    }
    fn remember_document_scroll(&mut self) {
        self.capture_document_scroll();
        if self.mode == WorkspaceMode::Document && self.editor.active.note_id == self.current {
            let offset = self.editor.scroll;
            if let Some(note) = self.note_mut() { note.pan = offset; }
        }
    }
    fn leave_workspace(&mut self, tx: &mut rune::Tx) {
        // Scrolling alone does not trigger a save. Capture the last visible frame before leaving.
        self.remember_document_scroll();
        self.doc_options_open = false;
        self.page_menu = None;
        self.workspace_focus = if self.editor.active.focused {
            Some(WorkspaceFocus::Editor {
                cell: self
                    .editor
                    .active
                    .editing_cell
                    .as_ref()
                    .map(|(id, r, c, _)| (*id, *r, *c)),
            })
        } else {
            tx.focused()
                .map(|key| WorkspaceFocus::Native(key.to_owned()))
        };
        self.finish_edit();
        self.editor.active.focused = false;
    }
    pub fn open_settings(&mut self, tx: &mut rune::Tx) {
        self.leave_workspace(tx);
        self.settings = Some(SettingsPage::Appearance);
        tx.focus("settings-back", false);
    }
    pub fn close_settings(&mut self, tx: &mut rune::Tx) {
        self.settings = None;
        self.return_to_workspace(tx);
    }
    pub fn open_reader(&mut self, reader: crate::reader::Reader, tx: &mut rune::Tx) {
        if self.reader.is_none() {
            self.leave_workspace(tx);
        }
        self.reader = Some(reader);
        tx.blur();
        tx.scroll_to_instant("reader-scroll", 0., 0.);
        tx.instant();
    }
    pub fn close_reader(&mut self, tx: &mut rune::Tx) {
        self.reader = None;
        self.return_to_workspace(tx);
        tx.instant();
    }
    fn return_to_workspace(&mut self, tx: &mut rune::Tx) {
        if let Some(n) = self.note() {
            tx.scroll_to_instant(self.scroll_key(), n.pan[0], n.pan[1]);
        }
        let [x, y] = self.list_offset.get();
        tx.scroll_to_instant("notes-scroll", x, y);
        match self.workspace_focus.take() {
            Some(WorkspaceFocus::Native(key)) => tx.focus(key, false),
            Some(WorkspaceFocus::Editor { cell }) => {
                self.editor.active.focused = true;
                if let Some((id, r, c)) = cell {
                    crate::doc_tables::begin(self, id, r, c, tx);
                } else {
                    tx.blur();
                }
            }
            None => tx.blur(),
        }
    }
    pub fn save_sidebar_material(&mut self) {
        let value =
            serde_json::to_string(&self.sidebar_material).expect("sidebar settings serialize");
        if let Err(err) = self.store.set_preference("sidebar_material_light", &value) {
            self.message = Some(format!("{}: {err}", self.tr("侧栏外观保存失败")));
        }
    }
    // Test fixtures select an editor by opening a real file of the requested type.
    #[cfg(test)]
    pub fn choose_mode(&mut self, mode: WorkspaceMode) {
        self.finish_edit();
        if mode == WorkspaceMode::Document {
            self.seed_doc_notes_if_needed();
            self.save();
        }
        let id = self
            .notes
            .iter()
            .find(|n| WorkspaceMode::from_format(n.format) == mode && n.notebook == self.book)
            .expect("fixture contains the requested file type")
            .id
            .clone();
        self.select_note(&id);
    }
    pub fn note(&self) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == self.current)
    }
    pub fn note_mut(&mut self) -> Option<&mut Note> {
        self.notes.iter_mut().find(|n| n.id == self.current)
    }
    pub fn remember(&mut self) {
        let snapshot = self.history_snapshot(self.undo.last().map(Vec::as_slice));
        self.record_history(snapshot);
    }
    fn record_history(&mut self, snapshot: Vec<std::sync::Arc<Note>>) {
        self.undo.push(snapshot);
        if self.undo.len() > 80 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    fn history_snapshot(
        &self,
        previous: Option<&[std::sync::Arc<Note>]>,
    ) -> Vec<std::sync::Arc<Note>> {
        let old: HashMap<&str, &std::sync::Arc<Note>> = previous
            .into_iter()
            .flatten()
            .map(|n| (n.id.as_str(), n))
            .collect();
        self.notes
            .iter()
            .map(|value| {
                if let Some(old) = old
                    .get(value.id.as_str())
                    .filter(|old| old.as_ref() == value)
                {
                    std::sync::Arc::clone(old)
                } else {
                    std::sync::Arc::new(value.clone())
                }
            })
            .collect()
    }
    pub(crate) fn report_save_failure(&mut self, error: &str) {
        let is_conflict = crate::storage::conflict_name(error).is_some();
        let notice = if let Some(file) = crate::storage::conflict_name(error) {
            format!("{}\n{file}", self.tr("文件已在外部更改。关闭前，请先复制尚未保存的内容。"))
        } else {
            format!("{}: {error}", self.tr("保存失败"))
        };
        self.document_save_failed = true;
        if is_conflict {
            self.external_conflict = true;
        }
        self.save_alert = Some(notice.clone());
        self.message = Some(notice);
    }
    pub(crate) fn confirm_save(&mut self) {
        self.document_save_failed = false;
        self.external_conflict = false;
        if let Some(alert) = self.save_alert.take()
            && self.message.as_ref() == Some(&alert)
        {
            self.message = None;
        }
    }

    fn adopt_reloaded_state(&mut self, mut next: State, keep_settings: Option<SettingsPage>, prefer_note: Option<&str>) {
        // Carry over live window handles and caches from the active runtime.
        if let Some(waker) = self.window_waker.take() {
            let save_waker = waker.clone();
            next.store.set_waker(move || save_waker());
            next.formulas.set_waker(waker.clone());
            next.window_waker = Some(waker);
        }
        next.cache = self.cache.take();
        next.page_icons = std::mem::take(&mut self.page_icons);
        next.display_scale.set(self.display_scale.get());
        next.ui_scale.set(self.ui_scale.get());
        next.window_chrome.set(self.window_chrome.get());
        next.system_dark.set(self.system_dark.get());
        next.native_ready = self.native_ready;
        #[cfg(target_os = "windows")]
        {
            next.gpu_presented = self.gpu_presented;
        }
        next.clock = self.clock;
        next.settings = keep_settings;
        next.recent_libraries = crate::storage::load_library_config().recent;
        if let Some(id) = prefer_note
            && next.notes.iter().any(|n| n.id == id && n.notebook != "回收站")
        {
            next.activate_saved_note(id);
        }
        // Prevent the dropped old State from writing stale pending edits to disk.
        self.pending_document_save = None;
        self.pending_navigation = None;
        *self = next;
    }

    /// Switch to another library folder, optionally migrating the current library into it first.
    pub fn switch_library(&mut self, target: PathBuf, migrate_current: bool) -> Result<(), String> {
        self.finish_edit();
        self.save();
        if self.document_save_failed {
            return Err(self.tr("请先解决当前资料库的保存错误").into());
        }
        let prev_root = self.store.root.clone();
        if migrate_current {
            crate::storage::copy_library_contents(&prev_root, &target)?;
        } else {
            let prev_canon = std::fs::canonicalize(&prev_root).unwrap_or_else(|_| prev_root.clone());
            let target_canon = std::fs::canonicalize(&target).unwrap_or_else(|_| target.clone());
            if prev_canon == target_canon {
                return Err(self.tr("当前已在使用该资料库位置").into());
            }
        }
        let next = State::try_from_root(target.clone()).map_err(|e| format!("{e:?}"))?;
        crate::storage::record_library_root(Some(&prev_root), &target)?;
        let keep_settings = self.settings;
        self.adopt_reloaded_state(next, keep_settings, None);
        self.message = Some(if migrate_current {
            format!("{} {}", self.tr("已迁移资料库至"), self.store.root.display())
        } else {
            format!("{} {}", self.tr("已切换资料库至"), self.store.root.display())
        });
        Ok(())
    }

    /// Reload the active library cleanly from disk.
    pub fn reload_from_disk(&mut self) -> Result<(), String> {
        let root = self.store.root.clone();
        let current = self.current.clone();
        let keep_settings = self.settings;
        let next = State::try_from_root(root).map_err(|e| format!("{e:?}"))?;
        self.adopt_reloaded_state(next, keep_settings, Some(&current));
        Ok(())
    }

    /// Check for external filesystem changes (e.g. cloud sync or external editors).
    /// Silently hot-reloads when local state is clean; raises a non-destructive conflict
    /// banner if local unsaved edits exist.
    pub fn check_external_changes(&mut self) -> bool {
        if self.onboarding.is_some() || !self.store.has_external_changes() {
            return false;
        }
        let has_local_edits = self.pending_document_save.is_some()
            || self.editor.active.core.dirty
            || self.document_save_failed
            || self.board.busy();
        if has_local_edits {
            self.external_conflict = true;
            return true;
        }
        match self.reload_from_disk() {
            Ok(()) => {
                self.message = Some(self.tr("已同步外部更改").into());
                true
            }
            Err(err) => {
                self.message = Some(format!("{}: {err}", self.tr("外部更改同步失败")));
                true
            }
        }
    }

    pub fn resolve_conflict_reload(&mut self) {
        match self.reload_from_disk() {
            Ok(()) => {
                self.message = Some(self.tr("已采用外部版本").into());
            }
            Err(err) => {
                self.message = Some(format!("{}: {err}", self.tr("无法加载外部版本")));
            }
        }
    }

    pub fn resolve_conflict_keep_local(&mut self) {
        self.finish_edit();
        if let Err(err) = self.store.refresh_disk_baselines() {
            self.message = Some(format!("{}: {err}", self.tr("保存失败")));
            return;
        }
        self.document_save_failed = false;
        self.external_conflict = false;
        self.save();
        if !self.document_save_failed {
            self.message = Some(self.tr("已保留本地版本并保存").into());
        }
    }

    pub fn resolve_conflict_save_copy(&mut self) {
        self.finish_edit();
        let Some(mut local_copy) = self.note().cloned() else {
            self.resolve_conflict_reload();
            return;
        };
        let suffix = self.tr("本地副本");
        local_copy.id = uid();
        local_copy.title = format!("{} ({suffix})", local_copy.title);
        if let Some(doc) = &mut local_copy.doc {
            doc.title = crate::doc_core::RichText::plain(&local_copy.title);
        }
        local_copy.updated = now();
        local_copy.stamp = "刚刚".into();
        let copy_id = local_copy.id.clone();

        if let Err(err) = self.reload_from_disk() {
            self.message = Some(format!("{}: {err}", self.tr("无法另存为副本")));
            return;
        }
        self.notes.insert(0, local_copy);
        self.activate_saved_note(&copy_id);
        self.save();
        if !self.document_save_failed {
            self.message = Some(self.tr("已将本地修改另存为副本，原笔记已同步外部版本").into());
        }
    }
    pub fn save(&mut self) {
        self.remember_document_scroll();
        // Persist space membership with the pages. Moving the last page out
        // of a space must leave the empty space available on the next open.
        let result = self.store.save_with_preferences(
            &self.notes,
            &self.current,
            &[("selected_book", &self.book), ("book_order", &self.book_order.join(","))],
        );
        if let Err(e) = result {
            self.report_save_failure(&e);
        } else {
            self.pending_document_save = None;
            self.pending_navigation = None;
            self.confirm_save();
        }
    }
    pub fn queue_document_save(&mut self) {
        let now = std::time::Instant::now();
        let first = self.pending_document_save.map_or(now, |(first, _)| first);
        self.pending_document_save = Some((first, now));
        self.document_save_failed = false;
    }
    pub fn document_save_deadline(&self) -> Option<std::time::Instant> {
        if self.document_save_failed || self.board.busy() {
            return None;
        }
        self.pending_document_save.map(|(first, last)| {
            (last + std::time::Duration::from_millis(400))
                .min(first + std::time::Duration::from_secs(2))
        }).or_else(|| self.pending_navigation.map(|t| t + std::time::Duration::from_millis(400)))
    }
    pub fn save_current_document(&mut self) -> bool {
        let Some(note) = self.notes.iter().find(|n| n.id == self.current) else {
            self.message = Some(self.tr("保存失败：当前文档不存在").into());
            self.document_save_failed = true;
            return false;
        };
        match self.store.save_note(note) {
            Ok(()) => {
                self.pending_document_save = None;
                self.confirm_save();
                true
            }
            Err(e) => {
                self.report_save_failure(&e);
                false
            }
        }
    }
    pub fn start_document_save(&mut self) -> bool {
        let change = if self.pending_document_save.is_some() {
            let Some(note) = self.note() else { return false; };
            Some(note.clone())
        } else {
            None
        };
        if let Err(error) = self.store.save_background(change, self.current.clone(), self.book.clone()) {
            self.report_save_failure(&error);
            return false;
        }
        self.pending_document_save = None;
        self.pending_navigation = None;
        true
    }
    pub fn changed(&mut self) {
        if let Some(n) = self.note_mut() {
            n.updated = now();
            n.stamp = "刚刚".into();
        }
        self.save();
    }
    pub fn rebuild_editors(&mut self) {
        if self.mode != WorkspaceMode::Document {
            self.editor.clear();
        }
        self.board = Default::default();
        if self.current == crate::welcome::BOARD_ID
            && let Some(scene) = self.note().and_then(|n| n.board.as_ref())
            && scene.pan == [0., 0.] && scene.zoom == 1.
        {
            self.board.request_fit();
        }
        self.board_text = Default::default();
        self.board_query = Default::default();
        self.board_images.get_mut().clear();
    }
    pub fn toggle_tree(&mut self, key: &str) {
        if !self.tree_expanded.remove(key) {
            self.tree_expanded.insert(key.to_owned());
        }
    }
    pub fn create_doc_note(&mut self, book: &str, parent_id: Option<String>) -> String {
        self.finish_edit();
        if self.document_save_failed {
            return String::new();
        }
        let book = if book == "回收站" {
            let Some(first) = self.book_order.first() else { return String::new() };
            first.clone()
        } else {
            book.to_string()
        };
        self.remember();
        self.mode = WorkspaceMode::Document;
        self.tree_expanded.insert(format!("book:{book}"));
        if let Some(pid) = &parent_id {
            self.tree_expanded.insert(pid.clone());
        }
        let doc = crate::doc_core::DocDocument::empty();
        let id = uid();
        let note = Note {
            id: id.clone(),
            notebook: book.clone(),
            original_book: book.clone(),
            parent_id,
            title: self.tr("无标题文档").into(),
            preview: self.tr("开始输入正文…").into(),
            stamp: "刚刚".into(),
            updated: now(),
            board: None,
            pan: [0., 0.],
            editor_version: 7,
            format: crate::doc_core::NoteFormat::Document,
            doc: Some(doc),
        };
        let prev = self.current.clone();
        self.nav_history.record(&prev, &id);
        self.current = id.clone();
        self.nav_focus = Some(format!("note:{id}"));
        self.book = book;
        self.notes.insert(0, note);
        self.pending_scroll = Some([0., 0.]);
        self.rebuild_editors();
        self.load_active_doc_session(true);
        self.editor.active.focus_title_end();
        self.query.clear();
        self.save();
        id
    }
    pub fn promote_note(&mut self, id: &str) {
        let next_parent = self
            .notes
            .iter()
            .find(|n| n.id == id)
            .and_then(|n| n.parent_id.as_deref())
            .and_then(|pid| self.notes.iter().find(|p| p.id == pid))
            .and_then(|p| p.parent_id.clone());
        if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
            if n.parent_id != next_parent {
                self.remember();
                if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
                    n.parent_id = next_parent;
                    n.updated = now();
                    n.stamp = "刚刚".into();
                }
                self.save();
            }
        }
    }
    pub fn note_breadcrumbs(&self, id: &str) -> Vec<(String, String)> {
        let mut chain = Vec::new();
        let mut cursor = Some(id);
        let mut guard = 0;
        while let Some(cid) = cursor {
            if guard > 16 || chain.iter().any(|(seen, _)| seen == cid) {
                break;
            }
            guard += 1;
            if let Some(n) = self.notes.iter().find(|n| n.id == cid) {
                chain.push((n.id.clone(), n.title.clone()));
                cursor = n.parent_id.as_deref();
            } else {
                break;
            }
        }
        chain.reverse();
        chain
    }
    pub fn tr(&self, key: &str) -> &'static str {
        self.language.text(key)
    }
    pub fn document_outline_visible(&self) -> bool {
        self.doc_outlines.contains(&self.current)
    }
    pub fn toggle_document_outline(&mut self) {
        if self.mode != WorkspaceMode::Document || self.note().is_none() {
            return;
        }
        let mut outlines = self.doc_outlines.clone();
        if !outlines.remove(&self.current) {
            outlines.insert(self.current.clone());
        }
        let value = serde_json::to_string(&outlines).expect("document IDs serialize");
        match self.store.set_preference("document_outlines", &value) {
            Ok(()) => self.doc_outlines = outlines,
            Err(error) => self.message = Some(format!("{}: {error}", self.tr("保存失败"))),
        }
    }
    pub fn set_language(&mut self, language: crate::i18n::Language) {
        match self.store.set_preference("ui_language", language.key()) {
            Ok(()) => {
                if self.message.as_deref() == Some(self.tr(crate::startup::INSTALL_HINT)) {
                    self.message = Some(language.text(crate::startup::INSTALL_HINT).into());
                }
                self.language = language;
            }
            Err(error) => self.message = Some(format!("{}: {error}", self.tr("保存失败"))),
        }
    }
    pub fn book_name<'a>(&'a self, key: &'a str) -> &'a str {
        if let Some(name) = self.book_names.get(key) {
            return name;
        }
        if !self.language.is_english() {
            return key;
        }
        crate::library_data::english_space_name(key)
    }
    pub fn reveal_page(&mut self, id: &str, tx: &mut rune::Tx) {
        if self.sidebar_collapsed {
            self.toggle_sidebar();
        }
        self.reveal_page_in_tree(id, tx);
        tx.animated();
    }
    pub(crate) fn reveal_page_in_tree(&mut self, id: &str, tx: &mut rune::Tx) {
        for (ancestor, _) in self.note_breadcrumbs(id).into_iter().rev().skip(1) {
            self.tree_expanded.insert(ancestor);
        }
        if self.sidebar_collapsed { return; }
        if let Some(i) = self.book_order.iter().position(|book| book == &self.book) {
            tx.scroll_into_view(format!("book-{i}"));
        }
        tx.scroll_into_view(format!("page-row-{id}"));
    }
    pub fn focus_page_rename(&mut self, id: &str, tx: &mut rune::Tx) {
        self.reveal_page(id, tx);
        tx.focus("rename-field", false);
    }
    pub fn begin_rename(&mut self, target: RenameTarget) {
        self.finish_edit();
        if self.document_save_failed { return; }
        let name = match &target {
            RenameTarget::Book(i) => self.book_name(self.book_at(*i)),
            RenameTarget::Note(id) => match self.notes.iter().find(|n| &n.id == id) {
                Some(n) => &n.title,
                None => return,
            },
        };
        self.name_input = TextEdit::new(name);
        self.name_input.set_selection(0, self.name_input.text.len());
        self.name_input.focused = true;
        self.renaming = Some(target);
    }
    pub fn end_rename(&mut self, commit: bool) {
        let Some(target) = self.renaming.take() else {
            return;
        };
        self.name_input.focused = false;
        let name = self.name_input.text.trim().to_owned();
        if !commit || name.is_empty() {
            return;
        }
        match target {
            RenameTarget::Note(id) => {
                if let Some(i) = self
                    .notes
                    .iter()
                    .position(|n| n.id == id && n.title != name)
                {
                    self.remember();
                    self.notes[i].title = name.clone();
                    if let Some(doc) = &mut self.notes[i].doc {
                        doc.title = crate::doc_core::RichText::plain(&name);
                        if self.current == id {
                            self.editor.active.core.doc.title = doc.title.clone();
                        }
                    }
                    self.notes[i].updated = now();
                    self.notes[i].stamp = "刚刚".into();
                    if self.current == id {}
                    self.save();
                }
            }
            RenameTarget::Book(i) => {
                let key = self.book_at(i).to_owned();
                if self.book_name(&key) == name {
                    return;
                }
                if self
                    .book_order
                    .iter()
                    .map(String::as_str)
                    .chain(std::iter::once("回收站"))
                    .any(|other| self.book_name(other).to_lowercase() == name.to_lowercase())
                {
                    self.message = Some(self.tr("已有同名空间").into());
                    return;
                }
                match self
                    .store
                    .set_preference(&format!("book-name/{key}"), &name)
                {
                    Ok(()) => {
                        self.book_names.insert(key, name);
                    }
                    Err(e) => self.message = Some(format!("{}: {e}", self.tr("重命名失败"))),
                }
            }
        }
    }
    pub fn finish_edit(&mut self) {
        self.capture_document_scroll();
        self.end_rename(true);
        if self.mode == WorkspaceMode::Document {
            self.editor.active.commit_cell_edit();
            crate::doc_editor::sync_to_state(self);
            self.editor.active.slash = None;
            self.editor.active.popover = None;
            self.editor.active.core.preedit = None;
        } else {
            crate::board::finish(self);
        }
        if self.document_save_failed {
            // A failed background transaction can include navigation alone (empty book).
            // Retry all pending state before allowing a switch.
            self.save();
        } else if self.pending_document_save.is_some() {
            self.save_current_document();
        } else if self.store.saving() {
            match self.store.flush_background() {
                Ok(()) => self.confirm_save(),
                Err(error) => self.report_save_failure(&error),
            }
        }
    }
    pub fn scroll_key(&self) -> String {
        format!("page-viewport-{}", self.current)
    }
    /// Actions on a page must only proceed after that page was successfully opened.
    pub fn select_note(&mut self, id: &str) -> bool {
        self.finish_edit();
        if self.document_save_failed {
            return false;
        }
        let Some(existing) = self.notes.iter_mut().find(|n| n.id == id) else { return false };
        let refreshed = match self.store.refresh_note(existing) {
            Ok(changed) => changed,
            Err(error) => {
                self.message = Some(format!("{}: {error}", self.tr("无法读取笔记")));
                return false;
            }
        };
        if refreshed {
            if existing.notebook != "回收站" && !self.book_order.contains(&existing.notebook) {
                self.book_order.push(existing.notebook.clone());
            }
            self.editor.forget(id);
        } else if self.current == id && self.editor.active.note_id == id
            && self.mode == WorkspaceMode::Document && self.book == existing.notebook
        {
            self.nav_focus = Some(format!("note:{id}"));
            self.editor.active.focused = true;
            self.doc_options_open = false;
            self.page_menu = None;
            return true;
        }
        self.activate_saved_note(id);
        self.pending_navigation = Some(std::time::Instant::now());
        true
    }

    pub(crate) fn insert_imported_notes(&mut self, mut imported: Vec<Note>, book: &str) -> Result<(), String> {
        let selected = imported.first().expect("import batch has a page").id.clone();
        self.finish_edit();
        if self.document_save_failed {
            return Err(self.tr("保存失败").into());
        }
        imported.extend(self.notes.iter().cloned());
        self.store.save_with_preferences(&imported, &selected, &[("selected_book", book)])?;
        self.remember();
        self.reader = None;
        self.workspace_focus = None;
        self.notes = imported;
        self.query.clear();
        self.activate_saved_note(&selected);
        if self.mode == WorkspaceMode::Whiteboard {self.board.request_fit();}
        Ok(())
    }

    fn activate_saved_note(&mut self, id: &str) {
        let prev = self.current.clone();
        self.nav_history.record(&prev, id);
        let existing = self.notes.iter().find(|n| n.id == id).expect("saved note exists");
        self.current = id.into();
        self.book = existing.notebook.clone();
        self.mode = WorkspaceMode::from_format(existing.format);
        self.nav_focus = Some(format!("note:{id}"));
        self.tree_expanded.insert(format!("book:{}", self.book));
        if let Some(pid) = existing.parent_id.clone() {
            self.tree_expanded.insert(pid);
        }
        self.pending_scroll = Some([0., 0.]);
        self.doc_options_open = false;
        self.page_menu = None;
        self.rebuild_editors();
        self.load_active_doc_session(true);
    }
    pub fn select_book(&mut self, book: &str) {
        let id = self
            .notes
            .iter()
            .find(|n| n.notebook == book)
            .map(|n| n.id.clone());
        self.query.clear();
        if let Some(id) = id {
            if !self.select_note(&id) {
                return;
            }
        } else {
            self.finish_edit();
            if self.document_save_failed { return; }
            self.book = book.into();
            self.current.clear();
            self.mode = WorkspaceMode::Document;
            self.doc_options_open = false;
            self.page_menu = None;
            self.pending_scroll = Some([0., 0.]);
            self.rebuild_editors();
            self.load_active_doc_session(false);
            self.pending_navigation = Some(std::time::Instant::now());
        }
        self.nav_focus = Some(format!("book:{book}"));
    }
    pub fn new_note(&mut self) {
        if self.book_order.is_empty() {
            return;
        }
        let book = self.book.clone();
        if self.mode == WorkspaceMode::Document {
            self.create_doc_note(&book, None);
        } else {
            self.create_board(&book, None);
        }
    }
    pub fn create_board(&mut self, book: &str, parent_id: Option<String>) -> String {
        self.finish_edit();
        if self.document_save_failed {
            return String::new();
        }
        self.remember();
        self.mode = WorkspaceMode::Whiteboard;
        self.tree_expanded.insert(format!("book:{book}"));
        if let Some(parent) = &parent_id {
            self.tree_expanded.insert(parent.clone());
        }
        let book = book.to_owned();
        let note = Note {
            id: uid(),
            notebook: book.clone(),
            original_book: book.clone(),
            parent_id,
            title: self.tr("未命名笔记").into(),
            preview: self.tr("开始记录你的想法").into(),
            stamp: "刚刚".into(),
            updated: now(),
            board: Some(Default::default()),
            pan: [0., 0.],
            editor_version: 6,
            format: crate::doc_core::NoteFormat::Whiteboard,
            doc: None,
        };
        let prev = self.current.clone();
        self.nav_history.record(&prev, &note.id);
        self.current = note.id.clone();
        self.book = book;
        self.notes.insert(0, note);
        self.pending_scroll = Some([0., 0.]);
        self.rebuild_editors();
        self.query.clear();
        self.save();
        self.begin_rename(RenameTarget::Note(self.current.clone()));
        self.current.clone()
    }
    pub fn go_back(&mut self, tx: &mut rune::Tx) -> bool {
        let current = self.current.clone();
        let Some(target) = self.nav_history.pop_back(&self.notes, &current) else {
            return false;
        };
        self.nav_history.set_navigating(true);
        let ok = self.select_note(&target);
        self.nav_history.set_navigating(false);
        if ok {
            self.reveal_page_in_tree(&target, tx);
            tx.animated();
        }
        ok
    }

    pub fn go_forward(&mut self, tx: &mut rune::Tx) -> bool {
        let current = self.current.clone();
        let Some(target) = self.nav_history.pop_forward(&self.notes, &current) else {
            return false;
        };
        self.nav_history.set_navigating(true);
        let ok = self.select_note(&target);
        self.nav_history.set_navigating(false);
        if ok {
            self.reveal_page_in_tree(&target, tx);
            tx.animated();
        }
        ok
    }

    pub fn open_in_split(&mut self, id: &str) {
        if !self.notes.iter().any(|n| n.id == id && n.notebook != "回收站") {
            return;
        }
        if let Some(sp) = &mut self.split {
            sp.set_other_note(id.to_owned());
        } else {
            self.split = Some(crate::split::SplitPane::new(id.to_owned()));
        }
    }

    /// Transfer full editing focus to the inactive split pane in place without moving
    /// either pane's position on screen, preserving scroll and whiteboard camera state.
    pub fn focus_inactive_split_pane(&mut self, tx: &mut rune::Tx) {
        let Some(sp) = self.split.as_ref() else {
            return;
        };
        let target_id = sp.other_note_id.clone();
        let target_scroll_y = sp.scroll_y.get();
        let target_board_cam = (sp.board_fitted, sp.board_pan, sp.board_zoom);
        let prev_id = self.current.clone();
        let prev_scroll_y = self.scroll_pos.get().offset[1];
        let prev_board_cam = (self.mode == WorkspaceMode::Whiteboard)
            .then(|| self.note().and_then(|n| n.board.as_ref()).map(|sc| self.board.camera(sc)))
            .flatten();

        // Save pending edits on the outgoing active pane first.
        self.finish_edit();
        if self.document_save_failed {
            return;
        }

        // Flip active side BEFORE selecting target so layout stays fixed in place.
        if let Some(sp) = &mut self.split {
            sp.active = sp.active.opposite();
            sp.other_note_id = prev_id.clone();
            sp.scroll_y.set(prev_scroll_y);
            if let Some(cam) = prev_board_cam {
                sp.board_pan = cam.pan;
                sp.board_zoom = cam.zoom;
                sp.board_fitted = true;
            } else {
                sp.board_fitted = false;
            }
            sp.board_drag = None;
        }

        self.nav_history.set_navigating(true);
        let ok = if target_id == prev_id {
            true
        } else {
            self.select_note(&target_id)
        };
        self.nav_history.set_navigating(false);
        if !ok {
            return;
        }

        if self.mode == WorkspaceMode::Document {
            self.pending_scroll = Some([0., target_scroll_y]);
            self.editor.active.focused = true;
            self.editor.active.reset_caret_blink(self.clock);
        } else if target_board_cam.0
            && let Some(note) = self.notes.iter_mut().find(|n| n.id == target_id)
            && let Some(scene) = note.board.as_mut()
        {
            scene.pan = target_board_cam.1;
            scene.zoom = target_board_cam.2;
        }
        tx.scroll_to_y("split-doc-scroll", prev_scroll_y);
        self.reveal_page_in_tree(&target_id, tx);
        tx.blur();
        tx.instant();
    }

    pub fn trash_note(&mut self) {
        if self.note().is_some_and(|n| n.notebook == "回收站") {
            let id = self.current.clone();
            self.restore_note_by_id(&id);
            return;
        }
        self.finish_edit();
        if self.document_save_failed {
            return;
        }
        self.remember();
        if let Some(n) = self.note_mut() {
            n.original_book = n.notebook.clone();
            n.notebook = "回收站".into();
        }
        self.changed();
        let book = self.book.clone();
        self.select_book(&book);
    }
    pub fn undo(&mut self, redo: bool) {
        self.finish_edit();
        if self.document_save_failed { return; }
        let next = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some(next) = next {
            let current = self.history_snapshot(Some(&next));
            self.notes = next.iter().map(|n| n.as_ref().clone()).collect();
            if redo {
                self.undo.push(current)
            } else {
                self.redo.push(current)
            };
            self.ensure_selected_note();
            self.rebuild_editors();
            self.load_active_doc_session(false);
            self.save();
        }
    }
    /// Mounted rows own the pixels. Rune shares handles for repeated
    /// draws and releases decoded pixels once the last element using them goes away.
    pub(crate) fn note_image(&self, src: &str, column_width: f32) -> Option<Image> {
        let rel = match src {
            "builtin:architecture" => "images/echo-architecture.png",
            "builtin:handwritten" => "images/echo-handwritten.png",
            rel if rel.starts_with("images/") && Path::new(rel).components().all(|c| matches!(c, std::path::Component::Normal(_))) => rel,
            _ => return None,
        };
        let image = self.image_preview(&self.store.root.join(rel), column_width)?;
        if !image.is_ready() {
            self.pending_images.borrow_mut().entry(image.id()).or_insert_with(|| image.clone());
        }
        Some(image)
    }
    pub(crate) fn image_preview(&self, path: &Path, column_width: f32) -> Option<Image> {
        let cache = self.cache.as_ref()?;
        let pixels = (column_width * self.display_scale.get()).ceil() as u32;
        Some(cache.file_preview(path, pixels.clamp(1, 8192).next_multiple_of(128)))
    }
    #[cfg(test)]
    fn images_loading(&self) -> bool {
        !self.pending_images.borrow().is_empty()
            || self.reader.as_ref().is_some_and(crate::reader::Reader::images_loading)
            || self.board_images.borrow().values().any(|e| e.loading)
    }
    pub(crate) fn board_image(
        &self,
        pic: &std::sync::Arc<echo_board::PictureData>,
    ) -> Option<Image> {
        let cache = self.cache.as_ref()?;
        let mut images = self.board_images.borrow_mut();
        let entry = images
            .entry(std::sync::Arc::as_ptr(pic) as usize)
            .or_insert_with(|| {
                let image = cache.load(pic.bytes().expect("validated picture"));
                BoardImage {
                    _source: pic.clone(),
                    loading: !image.is_ready(),
                    image,
                    visible: false,
                }
            });
        entry.visible = true;
        Some(entry.image.clone())
    }
    pub(crate) fn release_hidden_board_images(&self) {
        self.board_images
            .borrow_mut()
            .retain(|_, entry| std::mem::take(&mut entry.visible));
    }
    pub fn poll_images(&mut self) -> bool {
        let mut error = None;
        let mut changed = false;
        let mut loading = |image: &Image| {
            if !image.is_ready() {
                return true;
            }
            changed = true;
            if let Some(reason) = image.error() {
                error = Some(reason.to_string());
            }
            false
        };
        self.pending_images
            .get_mut()
            .retain(|_, image| loading(image));
        // A pending decode belongs to the visible picture. Dropping its
        // entry also releases the last application-owned loading handle.
        for entry in self
            .board_images
            .get_mut()
            .values_mut()
            .filter(|e| e.loading)
        {
            entry.loading = loading(&entry.image);
        }
        if let Some(error) = error {
            self.message = Some(format!("{}: {error}", self.tr("图片无法读取")));
        }
        // Reader failures belong to the image row, not the workspace banner.
        let reader_changed = self.reader.as_mut().is_some_and(crate::reader::Reader::poll_images);
        changed || reader_changed
    }
}

#[cfg(test)]
pub fn seed() -> Vec<Note> {
    let content = [
        (
            "产品设计方案",
            "整体目标、核心流程、关键功能…",
            "今天 10:24",
        ),
        ("版本迭代计划", "v1.3 的功能范围与时间安排", "昨天 18:07"),
        ("用户访谈记录", "4 位用户的关键反馈与洞察", "9月15日"),
        ("设计评审要点", "界面、交互、可用性、性能", "9月12日"),
        ("需求收集", "下一阶段的功能候选清单", "9月10日"),
    ];
    let mut notes = vec![];
    for (i, (name, preview, stamp)) in content.into_iter().enumerate() {
        notes.push(Note {
            id: format!("sample-{i}"),
            notebook: "工作".into(),
            original_book: "工作".into(),
            parent_id: None,
            title: name.into(),
            preview: preview.into(),
            stamp: stamp.into(),
            updated: 100 - i as i64,
            board: Some(Default::default()),
            pan: [0., 0.],
            editor_version: 5,
            format: crate::doc_core::NoteFormat::Whiteboard,
            doc: None,
        });
    }
    notes
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
