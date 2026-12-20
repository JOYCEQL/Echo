//! Open the directory once. Each page contributes its model, index record and
//! conflict fingerprints from the same bytes. No page contents are cached here.
use super::*;

const INDEX: &str = ".echo/index.json";
const SETTINGS: &str = ".echo/settings.json";

/// The header can be checked before decoding notes or creating example files.
/// Only a completed discovery yields a writable store.
pub(crate) struct LibrarySource {
    root: PathBuf,
    order: HashMap<String, usize>,
    index_version: Option<u64>,
    pub(crate) recovered_new_library: bool,
    settings: Option<Vec<u8>>,
}

pub(super) fn parse_preferences(bytes: Option<&[u8]>) -> Result<BTreeMap<String, String>, String> {
    match bytes {
        None => Ok(BTreeMap::new()),
        Some(bytes) => serde_json::from_slice(bytes).map_err(|e| format!("Invalid settings: {e}")),
    }
}

impl LibrarySource {
    pub fn read(root: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(safe_path(&root, ".echo")?).map_err(|e| e.to_string())?;
        let created = Store::recover(&root)?;
        let mut recovered_new_library = false;
        let raw = read_optional(&safe_path(&root, INDEX)?)?;
        let order = match &raw {
            Some(bytes) => {
                let index: Index = serde_json::from_slice(bytes)
                    .map_err(|e| format!("Invalid library index (.echo/index.json): {e}"))?;
                if index.version != 1 {
                    return Err("Unsupported file library version in .echo/index.json".into());
                }
                // Rebuilding the index of an existing library must not
                // restart onboarding. All of its pages must be new as well.
                recovered_new_library = created.contains(INDEX)
                    && !index.entries.is_empty()
                    && index.entries.iter().all(|entry| {
                        created.contains(&entry.path)
                            && entry
                                .layout
                                .as_ref()
                                .is_none_or(|path| created.contains(path))
                    });
                index
                    .entries
                    .into_iter()
                    .filter(|e| e.path.starts_with("Documents/") || e.path.starts_with("Boards/"))
                    .enumerate()
                    .map(|(i, e)| (e.id, i))
                    .collect()
            }
            None => {
                if root.join("echo.sqlite3").exists() || root.join("noteflow.sqlite3").exists() {
                    return Err("This library requires the one-time scripts/migrate_sqlite.py migration. No data has been changed.".into());
                }
                HashMap::new()
            }
        };
        let settings = read_optional(&safe_path(&root, SETTINGS)?)?;
        Ok(Self {
            root,
            order,
            index_version: raw.as_deref().map(hash),
            recovered_new_library,
            settings,
        })
    }
    pub fn has_index(&self) -> bool {
        self.index_version.is_some()
    }
    pub fn preferences(&self) -> Result<BTreeMap<String, String>, String> {
        parse_preferences(self.settings.as_deref())
    }
    pub fn load(self, prefs: &BTreeMap<String, String>) -> Result<(Store, Vec<Note>), String> {
        let Self {
            root,
            order,
            index_version,
            settings,
            ..
        } = self;
        let mut store = Store {
            root,
            index: RefCell::new(Index {
                version: 1,
                entries: Vec::new(),
            }),
            baseline: RefCell::new(HashMap::from([
                (INDEX.to_owned(), index_version),
                (SETTINGS.to_owned(), settings.as_deref().map(hash)),
            ])),
            logical: Default::default(),
            locations: Default::default(),
            worker: Default::default(),
            pending: Default::default(),
        };
        drop(settings);
        let notes = store.discover(order, prefs)?;
        let root = &store.root;
        fs::create_dir_all(safe_path(root, "images")?).map_err(|e| e.to_string())?;
        writing::install_builtin_images(root)?;
        Ok((store, notes))
    }
}

/// A page is its Markdown plus the scene for a board. Check and decode exactly
/// this version, including when the user returns to a page after an external edit.
struct PageFile<'a> {
    path: &'a str,
    bytes: Vec<u8>,
    version: u64,
}
impl<'a> PageFile<'a> {
    fn read(root: &Path, path: &'a str) -> Result<Self, String> {
        let bytes = fs::read(safe_path(root, path)?).map_err(|e| format!("{path}: {e}"))?;
        let version = hash(&bytes);
        Ok(Self {
            path,
            bytes,
            version,
        })
    }

    // Unchanged pages already passed validation on load. Delay UTF-8 validation
    // until we know we are decoding a different version.
    fn text(&self) -> Result<&str, String> {
        std::str::from_utf8(&self.bytes).map_err(|e| format!("{}: {e}", self.path))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Echo,
    Markdown,
}

struct Page<'a> {
    md: PageFile<'a>,
    layout: Option<PageFile<'a>>,
}
impl<'a> Page<'a> {
    fn read(root: &Path, path: &'a str, layout: Option<&'a str>) -> Result<Self, String> {
        Ok(Self {
            md: PageFile::read(root, path)?,
            layout: layout.map(|p| PageFile::read(root, p)).transpose()?,
        })
    }

    fn files(&self) -> impl Iterator<Item = &PageFile<'a>> {
        std::iter::once(&self.md).chain(self.layout.iter())
    }

    fn decode(&self) -> Result<(Note, Origin), String> {
        let path = self.md.path;
        let md = self.md.text()?;
        if file_format::is_echo_file(md) {
            let layout = self.layout.as_ref().map(PageFile::text).transpose()?;
            let note = file_format::decode(md, layout).map_err(|e| match &self.layout {
                Some(scene) => format!("{path} + {}: {e}", scene.path),
                None => format!("{path}: {e}"),
            })?;
            // Only IDs go into the comma-separated order. Display names are
            // separate preferences and can contain arbitrary punctuation.
            if note.notebook.is_empty()
                || note.notebook.trim() != note.notebook
                || note.notebook.contains(',')
            {
                return Err(format!("{path}: Invalid notebook ID"));
            }
            return Ok((note, Origin::Echo));
        }
        if self.layout.is_some() {
            return Err(format!("{path}: Whiteboard metadata is missing"));
        }
        let (book, _) = path
            .strip_prefix("Documents/")
            .and_then(|relative| relative.split_once('/'))
            .ok_or_else(|| format!("{path}: A document must be inside a space folder"))?;
        let id = format!("file-{:016x}", hash(path.as_bytes()));
        let name = Path::new(path)
            .file_stem()
            .and_then(|n| n.to_str())
            .ok_or("Missing document name")?;
        let note = file_format::import_markdown(md, &id, book, name)
            .map_err(|e| format!("{path}: {e}"))?;
        Ok((note, Origin::Markdown))
    }
}

impl Store {
    pub fn open(root: PathBuf) -> Result<Self, String> {
        let source = LibrarySource::read(root)?;
        let prefs = source.preferences()?;
        source.load(&prefs).map(|(store, _)| store)
    }

    fn discover(
        &mut self,
        order: HashMap<String, usize>,
        prefs: &BTreeMap<String, String>,
    ) -> Result<Vec<Note>, String> {
        fn walk(root: &Path, dir: &Path, found: &mut Vec<String>) -> Result<(), String> {
            if !dir
                .try_exists()
                .map_err(|e| format!("{}: {e}", dir.display()))?
            {
                return Ok(());
            }
            for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
                let entry = entry.map_err(|e| e.to_string())?;
                let ty = entry.file_type().map_err(|e| e.to_string())?;
                if entry.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                if ty.is_symlink() {
                    return Err(format!(
                        "Symlink in note library: {}",
                        entry.path().display()
                    ));
                }
                if ty.is_dir() {
                    walk(root, &entry.path(), found)?;
                } else if entry.path().extension().is_some_and(|x| x == "md") {
                    // Index paths and Markdown image references always use `/`, even
                    // when read_dir returns Windows-native backslash separators.
                    let path = entry.path();
                    let parts = path
                        .strip_prefix(root)
                        .map_err(|e| e.to_string())?
                        .iter()
                        .map(|part| part.to_str().ok_or("Non-Unicode note filename"))
                        .collect::<Result<Vec<_>, _>>()?;
                    found.push(parts.join("/"));
                }
            }
            Ok(())
        }

        let mut paths = Vec::new();
        for dir in ["Documents", "Boards"] {
            walk(&self.root, &safe_path(&self.root, dir)?, &mut paths)?;
        }
        let mut registered: HashSet<_> =
            crate::library_data::configured_spaces(prefs.get("book_order").map(String::as_str))
                .chain(crate::library_data::BOOKS)
                .chain(crate::library_data::NOTEBOOKS.split(','))
                .map(str::to_owned)
                .collect();
        let mut plain_folders = HashSet::new();
        let mut discovered = Vec::with_capacity(paths.len());
        self.logical.get_mut().reserve(paths.len());
        self.locations.get_mut().reserve(paths.len());
        self.baseline.get_mut().reserve(paths.len());
        for path in paths {
            // Only replace the outer extension. Walk.md and Walk.md.md are
            // distinct boards, each with its own sidecar.
            let layout = if path.starts_with("Boards/") {
                let stem = path
                    .strip_suffix(".md")
                    .ok_or("Missing board file extension")?;
                Some(format!("{stem}.board.json"))
            } else {
                None
            };
            let page = Page::read(&self.root, &path, layout.as_deref())?;
            let (note, origin) = page.decode()?;
            // A plain file must never register its own folder. A native page
            // (including a board discovered later) carries its space ID.
            if !registered.contains(&note.notebook) {
                match origin {
                    Origin::Echo => registered.insert(note.notebook.clone()),
                    Origin::Markdown => plain_folders.insert(note.notebook.clone()),
                };
            }
            if self.logical.get_mut().contains_key(&note.id) {
                return Err(format!(
                    "Duplicate note ID in {path}; copies must have unique identities"
                ));
            }
            let note = self.accept_page(&page, note)?;
            let rank = order.get(&note.id).copied().unwrap_or(usize::MAX);
            let entry = Entry {
                id: note.id.clone(),
                path,
                layout,
            };
            discovered.push((rank, entry, note));
        }
        if let Some(book) = plain_folders.difference(&registered).min() {
            return Err(format!("Unknown space folder: {book}"));
        }
        // Disk order is authoritative for known IDs, even when their paths
        // changed. Newly discovered files follow in portable path order.
        discovered.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.path.cmp(&b.1.path)));
        let (entries, notes) = discovered
            .into_iter()
            .map(|(_, entry, note)| (entry, note))
            .unzip();
        self.index.get_mut().entries = entries;
        Ok(notes)
    }

    fn accept_page(&self, page: &Page<'_>, mut note: Note) -> Result<Note, String> {
        relocate_assets(&mut note, false);
        let logical = note_hash(&note)?;
        let mut baseline = self.baseline.borrow_mut();
        for file in page.files() {
            baseline.insert(file.path.to_owned(), Some(file.version));
        }
        self.logical.borrow_mut().insert(note.id.clone(), logical);
        self.locations
            .borrow_mut()
            .insert(note.id.clone(), (note.title.clone(), note.notebook.clone()));
        Ok(note)
    }

    /// An explicit reload and the migration verifier always read from disk.
    pub fn load(&self) -> Result<Vec<Note>, String> {
        // Verify the current settings as well as the already indexed pages.
        self.preferences()?;
        self.index
            .borrow()
            .entries
            .iter()
            .map(|entry| {
                let page = self.read_page(entry)?;
                self.load_entry(&page, &entry.id)
            })
            .collect()
    }

    fn read_page<'a>(&self, entry: &'a Entry) -> Result<Page<'a>, String> {
        Page::read(&self.root, &entry.path, entry.layout.as_deref())
    }

    fn load_entry(&self, page: &Page<'_>, id: &str) -> Result<Note, String> {
        let (note, origin) = page.decode()?;
        if note.id != id {
            return Err(format!("Note identity mismatch: {}", page.md.path));
        }
        // Only indexed paths validated during discovery can be refreshed.
        // Plain Markdown has no independent space ID and cannot change spaces.
        if origin == Origin::Markdown
            && !self
                .locations
                .borrow()
                .get(id)
                .is_some_and(|(_, space)| space == &note.notebook)
        {
            return Err(format!("Space mismatch: {}", page.md.path));
        }
        self.accept_page(page, note)
    }

    pub fn refresh_note(&self, note: &mut Note) -> Result<bool, String> {
        self.wait_for_background()?;
        let index = self.index.borrow();
        let entry = index
            .entries
            .iter()
            .find(|entry| entry.id == note.id)
            .ok_or("Document is not in the file library")?;
        let page = self.read_page(entry)?;
        {
            let baseline = self.baseline.borrow();
            if page
                .files()
                .all(|file| baseline.get(file.path) == Some(&Some(file.version)))
            {
                return Ok(false);
            }
        }
        *note = self.load_entry(&page, &note.id)?;
        Ok(true)
    }

    #[cfg(test)]
    pub fn load_note(&self, id: &str) -> Result<Note, String> {
        self.wait_for_background()?;
        let index = self.index.borrow();
        let entry = index
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .ok_or("Document is not in the file library")?;
        self.load_entry(&self.read_page(entry)?, id)
    }
}

#[cfg(test)]
#[path = "open_tests.rs"]
mod tests;
