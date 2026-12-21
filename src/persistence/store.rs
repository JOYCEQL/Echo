//! File library. Markdown contains the text; JSON contains settings, order and
//! whiteboard scenes. A durable write-ahead file makes multi-file edits resumable.
#[path = "open.rs"]
mod opening;
#[path = "write.rs"]
mod writing;
pub(crate) use opening::LibrarySource;
use writing::{JOURNAL, atomic};

use crate::{file_format, library_data::Note};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    hash::{Hash, Hasher},
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    id: String,
    path: String,
    layout: Option<String>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
struct Index {
    version: u32,
    entries: Vec<Entry>,
}
#[derive(Serialize, Deserialize)]
struct Change {
    path: String,
    before: Option<u64>,
    content: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Transaction {
    version: u32,
    changes: Vec<Change>,
}
pub struct Store {
    pub root: PathBuf,
    index: RefCell<Index>,
    baseline: RefCell<HashMap<String, Option<u64>>>,
    logical: RefCell<HashMap<String, u64>>,
    locations: RefCell<HashMap<String, (String, String)>>,
    worker: crate::save_writer::Writer,
    pending: RefCell<Option<PendingSave>>,
}
enum PendingSave {
    Writing {
        receiver: std::sync::mpsc::Receiver<(Snapshot, Result<(), String>)>,
        includes_note: bool,
    },
    Failed(String),
}
struct Snapshot {
    index: Index,
    baseline: HashMap<String, Option<u64>>,
    logical: HashMap<String, u64>,
    locations: HashMap<String, (String, String)>,
}
impl Drop for Store {
    fn drop(&mut self) {
        if let Err(error) = self.flush_background() {
            eprintln!("Echo pending save: {error}");
        }
    }
}
fn hash(bytes: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}
fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}
fn fingerprint(path: &Path) -> Result<Option<u64>, String> {
    Ok(read_optional(path)?.map(|b| hash(&b)))
}
pub(crate) fn safe_path(root: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.is_empty()
        || Path::new(rel)
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(format!("Invalid library path: {rel}"));
    }
    let path = root.join(rel);
    // A symlink must never turn a library edit into a write outside the library.
    let mut at = root.to_path_buf();
    for c in Path::new(rel).components() {
        at.push(c);
        if let Ok(meta) = fs::symlink_metadata(&at) {
            if meta.file_type().is_symlink() {
                return Err(format!("Symlinks are not writable library files: {rel}"));
            }
        }
    }
    Ok(path)
}
const EXTERNAL_EDIT: &str = "File changed outside Echo: ";

pub(crate) fn conflict_name(error: &str) -> Option<&str> {
    Path::new(error.strip_prefix(EXTERNAL_EDIT)?).file_name()?.to_str()
}

fn check_version(path: &Path, expected: Option<u64>) -> Result<(), String> {
    if fingerprint(path)? != expected {
        return Err(format!("{EXTERNAL_EDIT}{}", path.display()));
    }
    Ok(())
}
impl Entry {
    // A new spelling can name the same file on case- or normalization-insensitive
    // volumes. Keep its existing disk spelling only if every file matches.
    // Separate destinations, even with identical contents, are conflicts.
    fn same_files(&self, root: &Path, other: &Self) -> Result<bool, String> {
        let same = |old: &str, new: &str| -> Result<bool, String> {
            if old == new {
                return Ok(true);
            }
            let target = safe_path(root, new)?;
            if !target.try_exists().map_err(|e| e.to_string())? {
                return Ok(false);
            }
            let source = safe_path(root, old)?;
            Ok(source.canonicalize().map_err(|e| e.to_string())?
                == target.canonicalize().map_err(|e| e.to_string())?)
        };
        if !same(&self.path, &other.path)? {
            return Ok(false);
        }
        match (&self.layout, &other.layout) {
            (None, None) => Ok(true),
            (Some(a), Some(b)) => same(a, b),
            _ => Ok(false),
        }
    }
}

fn json<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|e| e.to_string())
}
fn file_name(s: &str) -> String {
    let s: String = s
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(70)
        .collect();
    let s = s.trim_matches([' ', '.']);
    let stem = s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|number| {
                matches!(number, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
            })
        });
    if s.is_empty() {
        "Untitled".into()
    } else if reserved {
        format!("_{s}")
    } else {
        s.into()
    }
}
fn difference(a: &serde_json::Value, b: &serde_json::Value, path: &str) -> String {
    if let (Some(a), Some(b)) = (a.as_object(), b.as_object()) {
        for (k, v) in a {
            if b.get(k) != Some(v) {
                return difference(
                    v,
                    b.get(k).unwrap_or(&serde_json::Value::Null),
                    &format!("{path}.{k}"),
                );
            }
        }
    }
    if let (Some(a), Some(b)) = (a.as_array(), b.as_array()) {
        if a.len() != b.len() {
            return format!("{path}.length ({} -> {})", a.len(), b.len());
        }
        for (i, (a, b)) in a.iter().zip(b).enumerate() {
            if a != b {
                return difference(a, b, &format!("{path}[{i}]"));
            }
        }
    }
    path.into()
}
fn note_hash(note: &Note) -> Result<u64, String> {
    Ok(hash(&serde_json::to_vec(note).map_err(|e| e.to_string())?))
}
// Most pages have nothing that can refer to an asset. Only make a mutable
// copy when relative image paths or links may have to be adjusted for disk.
fn disk_note(note: &Note) -> std::borrow::Cow<'_, Note> {
    fn has_references(blocks: &[crate::doc_core::DocBlock]) -> bool {
        use crate::doc_core::DocBlockKind;
        blocks.iter().any(|block| {
            matches!(block.kind, DocBlockKind::Image { .. } | DocBlockKind::Table(_))
                || block.text.runs.iter().any(|run| run.marks.link.is_some())
                || has_references(&block.children)
        })
    }
    if note.doc.as_ref().is_some_and(|doc| has_references(&doc.blocks)) {
        let mut copy = note.clone();
        relocate_assets(&mut copy, true);
        std::borrow::Cow::Owned(copy)
    } else {
        std::borrow::Cow::Borrowed(note)
    }
}

fn relocate_assets(note: &mut Note, disk: bool) {
    fn path(s: &mut String, disk: bool) {
        if disk {
            if s == "builtin:architecture" {
                *s = "../../images/echo-architecture.png".into();
            } else if s == "builtin:handwritten" {
                *s = "../../images/echo-handwritten.png".into();
            } else if s.starts_with("images/") {
                *s = format!("../../{s}");
            }
        } else if s == "../../images/echo-architecture.png" {
            *s = "builtin:architecture".into();
        } else if s == "../../images/echo-handwritten.png" {
            *s = "builtin:handwritten".into();
        } else if let Some(t) = s.strip_prefix("../../images/") {
            *s = format!("images/{t}");
        }
    }
    fn md(s: &mut String, disk: bool) {
        let (a, b) = if disk {
            ("](images/", "](../../images/")
        } else {
            ("](../../images/", "](images/")
        };
        *s = s.replace(a, b);
        let (a, b) = if disk {
            ("](<images/", "](<../../images/")
        } else {
            ("](<../../images/", "](<images/")
        };
        *s = s.replace(a, b);
    }
    fn blocks(bs: &mut [crate::doc_core::DocBlock], disk: bool) {
        for b in bs {
            if let crate::doc_core::DocBlockKind::Image { src, .. } = &mut b.kind {
                path(src, disk);
            }
            for r in &mut b.text.runs {
                if let Some(l) = &mut r.marks.link {
                    path(l, disk);
                }
            }
            if let crate::doc_core::DocBlockKind::Table(t) = &mut b.kind {
                for row in &mut t.rows {
                    for c in row {
                        md(c, disk);
                    }
                }
            }
            blocks(&mut b.children, disk);
        }
    }
    if let Some(d) = &mut note.doc {
        blocks(&mut d.blocks, disk);
    }
}
impl Store {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            index: self.index.borrow().clone(),
            baseline: self.baseline.borrow().clone(),
            logical: self.logical.borrow().clone(),
            locations: self.locations.borrow().clone(),
        }
    }
    fn accept(&self, (state, result): (Snapshot, Result<(), String>)) -> Result<(), String> {
        *self.index.borrow_mut() = state.index;
        *self.baseline.borrow_mut() = state.baseline;
        *self.logical.borrow_mut() = state.logical;
        *self.locations.borrow_mut() = state.locations;
        result
    }
    pub fn set_waker(&self, wake: impl Fn() + Send + Sync + 'static) {
        self.worker.set_waker(wake);
    }
    pub fn saving(&self) -> bool {
        self.pending.borrow().is_some()
    }
    pub fn saving_document(&self) -> bool {
        matches!(self.pending.borrow().as_ref(), Some(PendingSave::Writing { includes_note: true, .. }))
    }
    pub fn poll_save(&self) -> Option<Result<(), String>> {
        let result = match self.pending.borrow().as_ref()? {
            PendingSave::Failed(error) => Err(error.clone()),
            PendingSave::Writing { receiver, .. } => match receiver.try_recv() {
                Ok(answer) => self.accept(answer),
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Err("Background save worker stopped".into())
                }
            },
        };
        self.pending.borrow_mut().take();
        Some(result)
    }
    pub fn flush_background(&self) -> Result<(), String> {
        match self.pending.borrow_mut().take() {
            None => Ok(()),
            Some(PendingSave::Failed(error)) => Err(error),
            Some(PendingSave::Writing { receiver, .. }) => self.accept(
                receiver.recv().map_err(|_| "Background save worker stopped".to_string())?,
            ),
        }
    }
    // A preference write or a read can wait on an autosave, but only the editor's
    // poll or save barrier may acknowledge its failure and decide when to retry.
    fn wait_for_background(&self) -> Result<(), String> {
        self.flush_background().inspect_err(|error| {
            *self.pending.borrow_mut() = Some(PendingSave::Failed(error.clone()));
        })
    }
    /// Submit one durable write. No newer request can cancel this transaction.
    /// The channel is the durability barrier for explicit save, reads, structural edits and drop.
    pub fn save_background(&self, note: Option<Note>, selected: String, book: String) -> Result<(), String> {
        assert!(!self.saving(), "one durable writer per library");
        let includes_note = note.is_some();
        let state = self.snapshot();
        let root = self.root.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        self.worker.submit(move || {
            let mut disk = Store {
                root,
                index: RefCell::new(state.index),
                baseline: RefCell::new(state.baseline),
                logical: RefCell::new(state.logical),
                locations: RefCell::new(state.locations),
                worker: Default::default(),
                pending: RefCell::new(None),
            };
            let result = note.as_ref().map(|page| disk.save_note(page)).transpose()
                .and_then(|_| disk.set_preferences(&[("selected", &selected), ("selected_book", &book)]));
            let _ = sender.send((disk.snapshot(), result));
        })?;
        *self.pending.borrow_mut() = Some(PendingSave::Writing { receiver, includes_note });
        Ok(())
    }
    fn recover(root: &Path) -> Result<HashSet<String>, String> {
        let journal = safe_path(root, JOURNAL)?;
        let Some(bytes) = read_optional(&journal)? else {
            return Ok(HashSet::new());
        };
        let tx: Transaction =
            serde_json::from_slice(&bytes).map_err(|e| format!("Invalid write journal: {e}"))?;
        if tx.version != 1 {
            return Err("Unsupported transaction version".into());
        }
        // Check all targets before replaying any part of an interrupted transaction.
        let mut remaining = vec![];
        for c in &tx.changes {
            let current = fingerprint(&safe_path(root, &c.path)?)?;
            let after = c.content.as_ref().map(|s| hash(s.as_bytes()));
            if current == after {
                continue;
            }
            if current != c.before {
                return Err(format!(
                    "External edit conflicts with interrupted save: {}",
                    c.path
                ));
            }
            remaining.push(c);
        }
        tx.replay(root, &remaining, &bytes)?;
        // Count already-applied creations too. A crash can happen after the
        // last rename but before the journal is removed.
        Ok(tx.changes.into_iter()
            .filter(|change| change.before.is_none() && change.content.is_some())
            .map(|change| change.path)
            .collect())
    }
    fn commit(&self, desired: BTreeMap<String, Option<String>>) -> Result<(), String> {
        if safe_path(&self.root, JOURNAL)?
            .try_exists()
            .map_err(|e| e.to_string())?
        {
            return Err("An interrupted save is pending; reopen the library to complete it".into());
        }
        let mut changes = vec![];
        let mut written = Vec::new();
        for (path, content) in desired {
            let absolute = safe_path(&self.root, &path)?;
            let expected = self.baseline.borrow().get(&path).copied().unwrap_or(None);
            check_version(&absolute, expected)?;
            let after = content.as_ref().map(|s| hash(s.as_bytes()));
            if expected != after {
                written.push((path.clone(), after));
                changes.push(Change {
                    path,
                    before: expected,
                    content,
                });
            }
        }
        match changes.as_slice() {
            [] => return Ok(()),
            // A single file has one commit point. Sync the replacement in the same
            // directory and atomically rename it. No other file needs replaying.
            [Change { path, before, content: Some(body) }] => {
                atomic(&safe_path(&self.root, path)?, body.as_bytes(), *before)?;
            }
            _ => {
                let tx = Transaction { version: 1, changes };
                tx.persist(&self.root)?;
            }
        }
        // Track exactly what we wrote. A later external edit is not our baseline.
        self.baseline.borrow_mut().extend(written);
        Ok(())
    }
    fn entry(note: &Note) -> Entry {
        let mode = match note.format {
            crate::doc_core::NoteFormat::Document => "Documents",
            crate::doc_core::NoteFormat::Whiteboard => "Boards",
        };
        let stem = format!(
            "{}/{}/{}--{}",
            mode,
            file_name(&note.notebook),
            file_name(&note.title),
            file_name(&note.id)
        );
        Entry {
            id: note.id.clone(),
            path: format!("{stem}.md"),
            layout: if note.format == crate::doc_core::NoteFormat::Whiteboard {
                Some(format!("{stem}.board.json"))
            } else {
                None
            },
        }
    }
    fn plan_note(
        &self,
        note: &Note,
        logical: u64,
        desired: &mut BTreeMap<String, Option<String>>,
    ) -> Result<Entry, String> {
        let mut entry = Self::entry(note);
        let old = self
            .index
            .borrow()
            .entries
            .iter()
            .find(|e| e.id == note.id)
            .cloned();
        if let Some(previous) = &old {
            let unchanged = self.locations.borrow().get(&note.id)
                .is_some_and(|(title, book)| *title == note.title && *book == note.notebook);
            if unchanged || previous.same_files(&self.root, &entry)? {
                entry = previous.clone();
            }
        }
        if self.logical.borrow().get(&note.id) == Some(&logical)
            && old.as_ref().is_some_and(|e| e.path == entry.path)
        {
            return Ok(entry);
        }
        let disk = disk_note(note);
        let (mut md, layout) = file_format::encode(&disk)?;
        if let Some(previous) = &old {
            let source = fs::read_to_string(safe_path(&self.root, &previous.path)?)
                .map_err(|e| e.to_string())?;
            md = if entry.layout.is_some() {
                file_format::merge_board_markdown(&md, source)?
            } else {
                file_format::preserve_frontmatter(md, &source)?
            };
        }
        // A codec error must fail before touching any file.
        let read = file_format::decode(&md, layout.as_deref())?;
        if read != *disk {
            return Err(format!(
                "Markdown round-trip validation failed for {} at {}",
                note.title,
                difference(
                    &serde_json::to_value(&disk).unwrap(),
                    &serde_json::to_value(&read).unwrap(),
                    "note"
                )
            ));
        }
        desired.insert(entry.path.clone(), Some(md));
        if let Some(path) = &entry.layout {
            desired.insert(path.clone(), layout);
        }
        if let Some(old) = old {
            for p in std::iter::once(old.path).chain(old.layout) {
                if p != entry.path && Some(&p) != entry.layout.as_ref() {
                    desired.insert(p, None);
                }
            }
        }
        Ok(entry)
    }
    pub fn save(&mut self, notes: &[Note], selected: &str) -> Result<(), String> {
        self.save_with_preferences(notes, selected, &[])
    }
    pub fn save_with_preferences(
        &mut self,
        notes: &[Note],
        selected: &str,
        changes: &[(&str, &str)],
    ) -> Result<(), String> {
        self.flush_background()?;
        let mut desired = BTreeMap::new();
        let mut logical = HashMap::with_capacity(notes.len());
        let mut entries = vec![];
        for note in notes {
            let digest = note_hash(note)?;
            if logical.insert(note.id.clone(), digest).is_some() {
                return Err("Duplicate note ID".into());
            }
            entries.push(self.plan_note(note, digest, &mut desired)?);
        }
        for old in &self.index.borrow().entries {
            if !logical.contains_key(&old.id) {
                desired.insert(old.path.clone(), None);
                if let Some(p) = &old.layout {
                    desired.insert(p.clone(), None);
                }
            }
        }
        let index = Index {
            version: 1,
            entries,
        };
        desired.insert(".echo/index.json".into(), Some(json(&index)?));
        let mut prefs = self.preferences()?;
        prefs.insert("selected".into(), selected.into());
        for (key, value) in changes {
            prefs.insert((*key).into(), (*value).into());
        }
        desired.insert(".echo/settings.json".into(), Some(json(&prefs)?));
        self.commit(desired)?;
        *self.index.borrow_mut() = index;
        *self.locations.borrow_mut() = notes
            .iter()
            .map(|n| (n.id.clone(), (n.title.clone(), n.notebook.clone())))
            .collect();
        *self.logical.borrow_mut() = logical;
        Ok(())
    }
    pub fn save_note(&mut self, note: &Note) -> Result<(), String> {
        self.flush_background()?;
        let Some(idx) = self
            .index
            .borrow()
            .entries
            .iter()
            .position(|e| e.id == note.id)
        else {
            return Err(format!("Document {} has not been created", note.id));
        };
        let mut desired = BTreeMap::new();
        let digest = note_hash(note)?;
        let entry = self.plan_note(note, digest, &mut desired)?;
        let moved = self.index.borrow().entries[idx].path != entry.path;
        if moved {
            let mut index = self.index.borrow().clone();
            index.entries[idx] = entry.clone();
            desired.insert(".echo/index.json".into(), Some(json(&index)?));
        }
        self.commit(desired)?;
        if moved {
            self.index.borrow_mut().entries[idx] = entry;
        }
        self.logical.borrow_mut().insert(note.id.clone(), digest);
        self.locations
            .borrow_mut()
            .insert(note.id.clone(), (note.title.clone(), note.notebook.clone()));
        Ok(())
    }
    /// A previous first launch may have written the artwork but not the notes yet.
    /// Reuse identical bytes, never overwrite a different file in the library.
    pub(crate) fn install_example_image(&self, rel: &str, bytes: &[u8]) -> Result<(), String> {
        let path = safe_path(&self.root, rel)?;
        match fs::metadata(&path) {
            Ok(meta) => {
                if meta.is_file() && meta.len() == bytes.len() as u64
                    && fs::read(&path).map_err(|e| format!("{rel}: {e}"))? == bytes
                {
                    Ok(())
                } else {
                    Err(format!("A different file already exists at {rel}"))
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                atomic(&path, bytes, None).map_err(|e| format!("{rel}: {e}"))
            }
            Err(e) => Err(format!("{rel}: {e}")),
        }
    }
    pub(crate) fn preferences(&self) -> Result<BTreeMap<String, String>, String> {
        self.wait_for_background()?;
        let bytes = read_optional(&safe_path(&self.root, ".echo/settings.json")?)?;
        opening::parse_preferences(bytes.as_deref())
    }
    pub fn set_preference(&self, key: &str, value: &str) -> Result<(), String> {
        self.set_preferences(&[(key, value)])
    }
    pub fn set_preferences(&self, changes: &[(&str, &str)]) -> Result<(), String> {
        let mut prefs = self.preferences()?;
        for (key, value) in changes {
            prefs.insert((*key).into(), (*value).into());
        }
        self.commit(BTreeMap::from([(
            ".echo/settings.json".into(),
            Some(json(&prefs)?),
        )]))
    }
    /// Detect whether any tracked library file changed on disk, or new page files appeared
    /// outside Echo (e.g., via iCloud Drive, Dropbox, OneDrive, or Git sync).
    pub fn has_external_changes(&self) -> bool {
        if self.pending.borrow().is_some() {
            return false;
        }
        let baseline = self.baseline.borrow();
        for (rel, expected) in baseline.iter() {
            let Ok(path) = safe_path(&self.root, rel) else {
                continue;
            };
            match fingerprint(&path) {
                Ok(current) if current != *expected => return true,
                _ => {}
            }
        }
        for folder in ["Documents", "Boards"] {
            let dir = self.root.join(folder);
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(name) = name.to_str() else { continue };
                if !name.ends_with(".md") || name.starts_with('.') {
                    continue;
                }
                let rel = format!("{folder}/{name}");
                if !baseline.contains_key(&rel) {
                    return true;
                }
            }
        }
        false
    }

    /// Re-sync in-memory disk fingerprints to current disk contents so a user-confirmed
    /// "keep local" save can intentionally overwrite conflicting external edits.
    pub fn refresh_disk_baselines(&self) -> Result<(), String> {
        let _ = self.wait_for_background();
        let mut baseline = self.baseline.borrow_mut();
        let keys: Vec<String> = baseline.keys().cloned().collect();
        for rel in keys {
            if let Ok(path) = safe_path(&self.root, &rel) {
                if let Ok(fp) = fingerprint(&path) {
                    baseline.insert(rel, fp);
                }
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn preference(&self, key: &str) -> Option<String> {
        self.preferences()
            .expect("library settings must be valid JSON")
            .get(key)
            .cloned()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryConfig {
    pub active: Option<PathBuf>,
    #[serde(default)]
    pub recent: Vec<PathBuf>,
}

const MAX_RECENT_LIBRARIES: usize = 5;

pub fn default_data_root() -> PathBuf {
    crate::platform::data_root()
}

fn library_config_path() -> PathBuf {
    default_data_root().join(".echo-library.json")
}

pub fn load_library_config() -> LibraryConfig {
    let path = library_config_path();
    fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<LibraryConfig>(&bytes).ok())
        .unwrap_or_default()
}

pub fn save_library_config(cfg: &LibraryConfig) -> Result<(), String> {
    if std::env::var_os("ECHO_DATA_DIR").is_some() {
        return Ok(());
    }
    let path = library_config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let data = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    atomic(&path, data.as_bytes(), None).map_err(|e| e.to_string())
}

pub fn record_library_root(previous: Option<&Path>, next: &Path) -> Result<(), String> {
    let default_root = default_data_root();
    let mut cfg = load_library_config();
    cfg.active = if next == default_root {
        None
    } else {
        Some(next.to_path_buf())
    };
    let mut recent = Vec::new();
    for candidate in previous
        .into_iter()
        .map(Path::to_path_buf)
        .chain(cfg.recent.into_iter())
    {
        if candidate != next && !recent.contains(&candidate) && candidate.exists() {
            recent.push(candidate);
            if recent.len() >= MAX_RECENT_LIBRARIES {
                break;
            }
        }
    }
    cfg.recent = recent;
    save_library_config(&cfg)
}

pub fn data_root() -> PathBuf {
    if let Some(root) = std::env::var_os("ECHO_DATA_DIR") {
        return PathBuf::from(root);
    }
    let cfg = load_library_config();
    if let Some(active) = cfg.active {
        if active.is_dir() || active.parent().is_some_and(Path::is_dir) {
            return active;
        }
    }
    default_data_root()
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else { continue };
        if name_str.ends_with(".tmp") || name_str == ".echo-library.json" {
            continue;
        }
        let from = entry.path();
        let meta = fs::symlink_metadata(&from).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let to = dst.join(&name);
        if meta.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if meta.is_file() {
            fs::copy(&from, &to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
    }
    Ok(())
}

/// Safely migrate Echo library folders (`Documents`, `Boards`, `images`, `.echo`)
/// into a fresh target directory without touching existing source files.
pub fn copy_library_contents(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    let src_canon = fs::canonicalize(src).map_err(|e| e.to_string())?;
    let dst_canon = fs::canonicalize(dst).map_err(|e| e.to_string())?;
    if dst_canon == src_canon || dst_canon.starts_with(&src_canon) {
        return Err("目标目录不能是当前资料库或其子目录".into());
    }
    if dst_canon.join(".echo/index.json").exists()
        || dst_canon.join("Documents").exists()
        || dst_canon.join("Boards").exists()
    {
        return Err("目标目录已包含 Echo 资料库，请改用「打开其他资料库」".into());
    }
    for sub in ["Documents", "Boards", "images", ".echo"] {
        let from = src_canon.join(sub);
        if from.is_dir() {
            copy_dir_recursive(&from, &dst_canon.join(sub))?;
        }
    }
    // Verify the migrated copy opens cleanly before switching.
    let _ = LibrarySource::read(dst_canon)?;
    Ok(())
}

#[derive(Deserialize)]
struct Import {
    notes: Vec<Note>,
    preferences: BTreeMap<String, String>,
}
/// One-time transfer input produced by the migration script. The application has
/// no database driver and never uses the legacy database as a live backend.
pub fn import_library(input: &Path, target: &Path) -> Result<(), String> {
    if target.join(".echo/index.json").exists() {
        return Err("Import target already contains a library".into());
    }
    let input: Import = serde_json::from_slice(&fs::read(input).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let mut store = Store::open(target.into())?;
    // A library with a missing index can still have documents and boards.
    if !store.index.borrow().entries.is_empty() {
        return Err("Import target already contains notes".into());
    }
    let selected = input
        .preferences
        .get("selected")
        .map(String::as_str)
        .unwrap_or("");
    store.save(&input.notes, selected)?;
    for (key, value) in &input.preferences {
        store.set_preference(key, value)?;
    }
    if store.load()? != input.notes {
        return Err("Migration verification failed; original library remains intact".into());
    }
    println!(
        "Verified {} notes in Markdown file storage",
        input.notes.len()
    );
    Ok(())
}

#[cfg(test)]
mod file_tests {
    use super::*;
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("echo-file-test-{}", crate::identity::uid())))
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn note() -> Note {
        file_format::import_markdown("# Note\n\nBody\n", "test-note", "工作", "Note").unwrap()
    }
    #[test]
    fn files_survive_index_loss_and_external_markdown_is_discovered() {
        let temp = Temp::new();
        let mut store = Store::open(temp.0.clone()).unwrap();
        let note = note();
        store.save(&[note.clone()], &note.id).unwrap();
        drop(store);
        fs::remove_file(temp.0.join(".echo/index.json")).unwrap();
        let external = temp.0.join("Documents/工作/External.md");
        fs::write(
            &external,
            "---\ntags: [work, test]\ncustom: value\n---\n# External\n\n*   Keep this bullet\n",
        )
        .unwrap();
        let mut store = Store::open(temp.0.clone()).unwrap();
        let notes = store.load().unwrap();
        assert_eq!(notes.len(), 2);
        assert!(notes.iter().any(|n| n.id == note.id));
        let original = fs::read(&external).unwrap();
        store.save(&notes, &note.id).unwrap();
        assert_eq!(fs::read(&external).unwrap(), original);
        let mut edited = notes
            .iter()
            .find(|n| n.title == "External")
            .unwrap()
            .clone();
        edited.doc.as_mut().unwrap().blocks[0].text = crate::doc_core::RichText::plain("Changed");
        store.save_note(&edited).unwrap();
        let output = fs::read_to_string(&external).unwrap();
        assert!(output.contains("tags: [work, test]\ncustom: value"));
        assert_eq!(store.load_note(&edited.id).unwrap(), edited);
    }
    #[test]
    fn reserved_notebook_names_save_and_reopen_with_portable_index_paths() {
        let temp = Temp::new();
        let mut store = Store::open(temp.0.clone()).unwrap();
        let note = file_format::import_markdown("# 中文 笔记\n\nBody\n", "reserved-note", "CON", "中文 笔记").unwrap();
        store.save(&[note.clone()], &note.id).unwrap();
        drop(store);
        let reopened = Store::open(temp.0.clone()).unwrap();
        assert_eq!(reopened.load().unwrap(), vec![note]);
        assert!(reopened.index.borrow().entries.iter().all(|e| {
            e.path.starts_with("Documents/_CON/") && !e.path.contains('\\')
        }));
    }
    #[test]
    fn interrupted_multi_file_save_is_completed_on_reopen() {
        let temp = Temp::new();
        let mut store = Store::open(temp.0.clone()).unwrap();
        let note = note();
        store.save(&[note.clone()], &note.id).unwrap();
        let path = store.index.borrow().entries[0].path.clone();
        let original = fs::read_to_string(temp.0.join(&path)).unwrap();
        let modified = original.replace("Body", "Recovered");
        let tx = Transaction {
            version: 1,
            changes: vec![
                Change {
                    path: path.clone(),
                    before: Some(hash(original.as_bytes())),
                    content: Some(modified.clone()),
                },
                Change {
                    path: ".echo/settings.json".into(),
                    before: fingerprint(&temp.0.join(".echo/settings.json")).unwrap(),
                    content: Some("{\"ui_language\":\"en\"}".into()),
                },
            ],
        };
        atomic(
            &temp.0.join(".echo/transaction.json"),
            json(&tx).unwrap().as_bytes(),
            None,
        )
        .unwrap();
        atomic(&temp.0.join(&path), modified.as_bytes(), Some(hash(original.as_bytes()))).unwrap();
        drop(store);
        let store = Store::open(temp.0.clone()).unwrap();
        assert_eq!(store.preference("ui_language").as_deref(), Some("en"));
        assert!(!temp.0.join(".echo/transaction.json").exists());
        assert_eq!(
            store.load().unwrap()[0].doc.as_ref().unwrap().blocks[0]
                .text
                .text,
            "Recovered"
        );
    }
    #[test]
    fn replacement_rechecks_the_previous_version_and_leaves_no_partial_file() {
        let temp = Temp::new();
        fs::create_dir_all(&temp.0).unwrap();
        let path = temp.0.join("笔记.md");
        atomic(&path, b"first", None).unwrap();
        let before = fingerprint(&path).unwrap();
        fs::write(&path, b"other").unwrap();
        assert!(atomic(&path, b"local", before).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"other");
        assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 1);
        fs::remove_file(&path).unwrap();
        assert!(atomic(&path, b"local", before).is_err());
        assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 0);
    }

    #[test]
    fn interrupted_save_checks_later_conflicts_before_replacing_or_deleting_any_file() {
        let temp = Temp::new();
        let mut store = Store::open(temp.0.clone()).unwrap();
        let note = note();
        store.save(std::slice::from_ref(&note), &note.id).unwrap();
        let relative = store.index.borrow().entries[0].path.clone();
        let path = temp.0.join(&relative);
        let original = fs::read_to_string(&path).unwrap();
        let settings = temp.0.join(".echo/settings.json");
        let preferences = fs::read(&settings).unwrap();
        let obsolete = temp.0.join(".echo/obsolete");
        fs::write(&obsolete, "old").unwrap();
        let tx = Transaction {
            version: 1,
            changes: vec![
                Change {
                    path: relative,
                    before: Some(hash(original.as_bytes())),
                    content: Some(original.replace("Body", "Recovered")),
                },
                Change {
                    path: ".echo/obsolete".into(),
                    before: fingerprint(&obsolete).unwrap(),
                    content: None,
                },
                Change {
                    path: ".echo/settings.json".into(),
                    before: Some(hash(&preferences)),
                    content: Some("{\"ui_language\":\"en\"}".into()),
                },
            ],
        };
        let journal = temp.0.join(".echo/transaction.json");
        atomic(&journal, json(&tx).unwrap().as_bytes(), None).unwrap();
        assert!(store.set_preference("ui_language", "zh").is_err());
        drop(store);
        fs::write(&settings, "{}").unwrap();
        assert!(Store::open(temp.0.clone()).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert_eq!(fs::read_to_string(&settings).unwrap(), "{}");
        assert!(obsolete.exists() && journal.exists());
        fs::write(&settings, preferences).unwrap();
        let recovered = Store::open(temp.0.clone()).unwrap();
        assert_eq!(recovered.preference("ui_language").as_deref(), Some("en"));
        assert_eq!(fs::read_to_string(&path).unwrap(), original.replace("Body", "Recovered"));
        assert!(!obsolete.exists() && !journal.exists());
        drop(recovered);
        assert!(Store::open(temp.0.clone()).unwrap().load().is_ok());
    }

    #[test]
    fn a_partial_staging_file_never_replaces_the_last_completed_document() {
        let temp = Temp::new();
        let mut store = Store::open(temp.0.clone()).unwrap();
        let mut note = note();
        store.save(std::slice::from_ref(&note), &note.id).unwrap();
        note.doc.as_mut().unwrap().blocks[0].text = crate::doc_core::RichText::plain("已保存");
        store.save_note(&note).unwrap();
        let path = temp.0.join(&store.index.borrow().entries[0].path);
        let partial = path.with_file_name(".echo-write-interrupted");
        fs::write(partial, "---\necho: {").unwrap();
        drop(store);
        let mut reopened = Store::open(temp.0.clone()).unwrap();
        assert_eq!(reopened.load().unwrap(), vec![note.clone()]);
        note.doc.as_mut().unwrap().blocks[0].text = crate::doc_core::RichText::plain("继续编辑");
        reopened.save_note(&note).unwrap();
        assert_eq!(reopened.load_note(&note.id).unwrap(), note);
    }

    #[test]
    fn conflicting_external_edits_are_never_overwritten() {
        let temp = Temp::new();
        let mut store = Store::open(temp.0.clone()).unwrap();
        let mut note = note();
        store.save(&[note.clone()], &note.id).unwrap();
        let path = store.index.borrow().entries[0].path.clone();
        let external = fs::read_to_string(temp.0.join(&path))
            .unwrap()
            .replace("Body", "External");
        fs::write(temp.0.join(&path), &external).unwrap();
        note.doc.as_mut().unwrap().blocks[0].text = crate::doc_core::RichText::plain("Local");
        assert!(store.save_note(&note).is_err());
        assert_eq!(fs::read_to_string(temp.0.join(&path)).unwrap(), external);
        assert!(!temp.0.join(".echo/transaction.json").exists());
    }
}

#[cfg(test)]
mod portable_names {
    #[test]
    fn device_names_are_safe_in_notebook_directories_on_every_platform() {
        for name in ["CON", "nul", "Aux.txt", "COM1", "LPT9.log", "COM¹", "CONIN$"] {
            assert!(super::file_name(name).starts_with('_'), "{name}");
        }
        assert_eq!(super::file_name("  中文:笔记. "), "中文_笔记");
        assert_eq!(super::file_name("COM10"), "COM10");
        assert_eq!(super::file_name(" . "), "Untitled");
    }
}

#[cfg(test)]
mod sync_and_migration_tests {
    use super::*;
    use crate::model::State;

    #[test]
    fn migrate_library_and_detect_external_hot_reload_and_conflict() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        let mut state = State::try_from_root(src.path().to_path_buf()).unwrap();
        let doc_id = state.create_doc_note(&state.book.clone(), None);
        state.editor.active.core.doc.blocks[0].text = crate::doc_core::RichText::plain("Origin body");
        state.editor.active.core.dirty = true;
        crate::doc_editor::sync_to_state(&mut state);
        state.save();

        // 1. Migrate current library to a brand new directory.
        copy_library_contents(src.path(), dst.path()).unwrap();
        let mut migrated = State::try_from_root(dst.path().to_path_buf()).unwrap();
        assert!(migrated.notes.iter().any(|n| n.id == doc_id));
        assert!(!migrated.store.has_external_changes());

        // 2. External modification while local state is clean -> silent hot reload.
        let doc_path = migrated
            .store
            .index
            .borrow()
            .entries
            .iter()
            .find(|e| e.id == doc_id)
            .unwrap()
            .path
            .clone();
        let full = dst.path().join(&doc_path);
        let updated_disk = fs::read_to_string(&full)
            .unwrap()
            .replace("Origin body", "Synced from iCloud");
        fs::write(&full, &updated_disk).unwrap();

        assert!(migrated.store.has_external_changes());
        assert!(migrated.check_external_changes());
        assert!(!migrated.external_conflict);
        let reloaded = migrated.notes.iter().find(|n| n.id == doc_id).unwrap();
        assert!(reloaded
            .doc
            .as_ref()
            .unwrap()
            .blocks
            .iter()
            .any(|b| b.text.text.contains("Synced from iCloud")));

        // 3. External modification while local edits are pending -> triggers conflict banner,
        //    and "save copy" preserves both versions without data loss.
        assert!(migrated.select_note(&doc_id));
        migrated.editor.active.core.doc.blocks[0].text =
            crate::doc_core::RichText::plain("Local unsaved draft");
        migrated.editor.active.core.dirty = true;
        crate::doc_editor::sync_to_state(&mut migrated);
        let another_disk = fs::read_to_string(&full)
            .unwrap()
            .replace("Synced from iCloud", "Remote v2");
        fs::write(&full, &another_disk).unwrap();

        assert!(migrated.check_external_changes());
        assert!(migrated.external_conflict);
        let count_before = migrated.notes.len();
        migrated.resolve_conflict_save_copy();
        assert!(!migrated.external_conflict);
        assert_eq!(migrated.notes.len(), count_before + 1);
        let orig = migrated.notes.iter().find(|n| n.id == doc_id).unwrap();
        assert!(orig
            .doc
            .as_ref()
            .unwrap()
            .blocks
            .iter()
            .any(|b| b.text.text.contains("Remote v2")));
        assert!(migrated.note().unwrap().doc.as_ref().unwrap().blocks.iter().any(|b| b.text.text.contains("Local unsaved draft")));
    }
}

#[cfg(test)]
#[path = "write_tests.rs"]
mod write_tests;
