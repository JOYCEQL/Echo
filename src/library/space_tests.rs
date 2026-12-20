//! Reopening a library must never hide an active page behind an empty sidebar.
use super::*;
use crate::welcome;
use std::{fs, path::Path};
use tempfile::TempDir;

fn library() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut pages = welcome::notes(crate::i18n::Language::English).unwrap();
    let mut deleted = pages[0].clone();
    deleted.id = "deleted".into();
    deleted.notebook = "回收站".into();
    deleted.original_book = "removed".into();
    let mut board = pages.pop().unwrap();
    board.notebook = "sketches".into();
    board.original_book = "sketches".into();
    let doc = pages.pop().unwrap();
    Store::open(dir.path().to_owned())
        .unwrap()
        .save_with_preferences(
            &[deleted, board, doc],
            welcome::DOCUMENT_ID,
            &[
                ("book_order", "empty,Work,sketches"),
                ("book-name/sketches", "草图, Sketches"),
                ("book-name/removed", "已删除的空间"),
                ("selected_book", "Work"),
            ],
        )
        .unwrap();
    dir
}

fn open(root: &Path) -> State {
    State::from_root(root.to_owned())
}

#[test]
fn missing_settings_and_index_do_not_hide_existing_active_pages() {
    for remove_index in [false, true] {
        let dir = library();
        let root = dir.path();
        let settings = root.join(".echo/settings.json");
        fs::remove_file(&settings).unwrap();
        if remove_index {
            fs::remove_file(root.join(".echo/index.json")).unwrap();
        }
        let mut state = open(root);
        assert!(!state.show_welcome_actions);
        assert_eq!(state.notes.len(), 3);
        assert_eq!(state.book_order, ["sketches", "Work"]);
        assert_eq!(state.current, welcome::BOARD_ID);
        assert_eq!(state.mode, WorkspaceMode::Whiteboard);
        assert!(!settings.exists());
        state.select_book("Work");
        assert_eq!(state.current, welcome::DOCUMENT_ID);
        assert_eq!(state.editor.active.note_id, welcome::DOCUMENT_ID);
        state.save();
        assert!(!state.document_save_failed);
        assert_eq!(
            state.store.preference("book_order").as_deref(),
            Some("sketches,Work")
        );
        drop(state);
        let reopened = open(root);
        assert_eq!(reopened.current, welcome::DOCUMENT_ID);
        assert_eq!(reopened.book_order, ["sketches", "Work"]);
    }
}

#[test]
fn partial_space_order_preserves_empty_spaces_names_selection_and_disk_bytes() {
    let dir = library();
    let root = dir.path();
    let store = Store::open(root.to_owned()).unwrap();
    let file = root.join(".echo/settings.json");
    for (order, expected) in [
        ("", vec!["sketches", "Work"]),
        (
            " empty, ,Work, Work,回收站, ",
            vec!["empty", "Work", "sketches"],
        ),
        ("empty", vec!["empty", "sketches", "Work"]),
    ] {
        store
            .set_preferences(&[("book_order", order), ("selected", welcome::BOARD_ID)])
            .unwrap();
        let original = fs::read(&file).unwrap();
        let s = open(root);
        assert_eq!(s.book_order, expected);
        assert_eq!(s.book_name("sketches"), "草图, Sketches");
        assert_eq!(s.book_name("removed"), "已删除的空间");
        assert_eq!(s.book, "sketches");
        assert_eq!(s.current, welcome::BOARD_ID);
        assert_eq!(s.mode, WorkspaceMode::Whiteboard);
        assert!(s.tree_expanded.contains("book:sketches"));
        drop(s);
        assert_eq!(fs::read(&file).unwrap(), original);
    }
}

#[test]
fn initial_selection_ignores_trash_and_honors_a_deliberately_empty_space() {
    let dir = library();
    let root = dir.path();
    let store = Store::open(root.to_owned()).unwrap();
    for id in ["deleted", "no-longer-present"] {
        store.set_preference("selected", id).unwrap();
        let s = open(root);
        assert_eq!(s.current, welcome::DOCUMENT_ID);
        assert_eq!(s.book, "Work");
        assert_eq!(s.editor.active.note_id, s.current);
    }
    store
        .set_preferences(&[("selected", ""), ("selected_book", "empty")])
        .unwrap();
    let s = open(root);
    assert_eq!(s.book, "empty");
    assert!(s.current.is_empty() && s.editor.active.note_id.is_empty());
    assert!(s.pending_navigation.is_none());
    assert!(s.document_save_deadline().is_none());
}

#[test]
fn lost_order_does_not_restore_deleted_spaces_or_reseed_an_existing_empty_index() {
    let dir = library();
    let root = dir.path();
    let mut state = open(root);
    for key in state.book_order.clone() {
        state.delete_notebook(&key).unwrap();
    }
    drop(state);
    let settings = root.join(".echo/settings.json");
    fs::remove_file(&settings).unwrap();
    let mut state = open(root);
    assert!(state.book_order.is_empty() && state.current.is_empty());
    assert!(state.notes.iter().all(|p| p.notebook == "回收站"));
    assert_eq!(state.empty_all_trash(), 3);
    drop(state);
    fs::remove_file(&settings).unwrap();
    let state = open(root);
    assert!(state.notes.is_empty() && state.book_order.is_empty());
    assert!(!state.show_welcome_actions);
    assert!(!settings.exists());
}

#[test]
fn moving_the_last_page_to_trash_keeps_its_recovered_space_empty() {
    let dir = library();
    let root = dir.path();
    let store = Store::open(root.to_owned()).unwrap();
    store.set_preference("book_order", "empty").unwrap();
    let mut state = open(root);
    state.trash_note();
    assert_eq!(state.book, "Work");
    assert!(state.current.is_empty());
    drop(state);
    let reopened = open(root);
    assert_eq!(reopened.book_order, ["empty", "sketches", "Work"]);
    assert_eq!(reopened.book, "Work");
    assert!(reopened.current.is_empty());
    assert!(!reopened.show_welcome_actions);
}

#[test]
fn a_failed_space_reorder_keeps_navigation_and_external_settings_intact() {
    let dir = library();
    let root = dir.path();
    let mut s = open(root);
    let expected = s.book_order.clone();
    let settings = root.join(".echo/settings.json");
    let external = br#"{"book_order":"sketches,Work,empty"}"#;
    fs::write(&settings, external).unwrap();
    assert!(!s.move_book(0, 3));
    assert_eq!(s.book_order, expected);
    assert!(s.message.is_some());
    assert_eq!(fs::read(settings).unwrap(), external);
}

#[test]
fn plain_markdown_in_builtin_spaces_can_open_and_refresh_without_settings() {
    for book in ["工作", "Work", "Ideas"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let folder = root.join("Documents").join(book);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("旅行计划.md");
        fs::write(&path, "# 旅行计划\n\n上午").unwrap();
        let mut s = open(root);
        assert_eq!(s.book_order, [book]);
        assert_eq!(s.book, book);
        assert!(!s.show_welcome_actions);
        fs::write(&path, "# 旅行计划\n\n下午").unwrap();
        let id = s.current.clone();
        assert!(s.select_note(&id));
        assert_eq!(s.editor.active.core.doc.blocks[0].text.text, "下午");
        assert_eq!(s.store.load().unwrap().len(), 1);
        assert_eq!(fs::read_to_string(path).unwrap(), "# 旅行计划\n\n下午");
    }
}

#[test]
fn native_board_registers_its_actual_space_for_plain_markdown_but_trash_does_not() {
    let dir = library();
    let root = dir.path();
    fs::remove_file(root.join(".echo/settings.json")).unwrap();
    // Documents are scanned before Boards. A custom space must work in either order.
    let folder = root.join("Documents/sketches");
    fs::create_dir_all(&folder).unwrap();
    let page = folder.join("ideas.md");
    fs::write(&page, "# Idea\n\nOne").unwrap();
    let mut s = open(root);
    assert_eq!(s.book_order, ["sketches", "Work"]);
    let id = s
        .notes
        .iter()
        .find(|p| p.title == "Idea")
        .unwrap()
        .id
        .clone();
    fs::write(&page, "# Idea\n\nTwo").unwrap();
    assert!(s.select_note(&id));
    assert_eq!(s.editor.active.core.doc.blocks[0].text.text, "Two");
    assert_eq!(s.store.load().unwrap().len(), 4);
    drop(s);

    let removed = root.join("Documents/removed");
    fs::create_dir(&removed).unwrap();
    fs::write(removed.join("a.md"), "# A").unwrap();
    fs::write(removed.join("b.md"), "# B").unwrap();
    // A leftover label and a deleted page are not evidence of a live space.
    fs::write(
        root.join(".echo/settings.json"),
        r#"{"book-name/removed":"Old name"}"#,
    )
    .unwrap();
    assert!(
        matches!(State::try_from_root(root.to_owned()),Err(StartupError::Read(_,e)) if e.contains("Unknown space folder: removed"))
    );
}

fn page_path(root: &Path, id: &str) -> std::path::PathBuf {
    let index: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join(".echo/index.json")).unwrap()).unwrap();
    let entry = index["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap();
    root.join(entry["path"].as_str().unwrap())
}

#[test]
fn an_external_space_change_is_reachable_immediately_and_after_relaunch() {
    let dir = library();
    let root = dir.path();
    Store::open(root.to_owned())
        .unwrap()
        .set_preference("book-name/research", "实验, Research")
        .unwrap();
    let mut s = open(root);
    assert!(!s.book_order.iter().any(|book| book == "research"));
    let path = page_path(root, welcome::DOCUMENT_ID);
    let original = fs::read_to_string(&path).unwrap();
    let changed = original.replace(r#""notebook":"Work""#, r#""notebook":"research""#);
    assert_ne!(original, changed);
    fs::write(&path, &changed).unwrap();
    assert!(s.select_note(welcome::DOCUMENT_ID));
    assert_eq!(s.book, "research");
    assert_eq!(s.book_name(&s.book), "实验, Research");
    assert_eq!(s.book_order, ["empty", "Work", "sketches", "research"]);
    s.save();
    assert!(!s.document_save_failed);
    drop(s);
    let reopened = open(root);
    assert_eq!(
        reopened.book_order,
        ["empty", "Work", "sketches", "research"]
    );
    assert_eq!(reopened.current, welcome::DOCUMENT_ID);
    assert_eq!(fs::read_to_string(&path).unwrap(), changed);
}

#[test]
fn invalid_internal_space_keys_never_generate_phantom_entries() {
    let dir = library();
    let root = dir.path();
    let path = page_path(root, welcome::DOCUMENT_ID);
    let original = fs::read_to_string(&path).unwrap();
    let metadata = root.join(".echo/settings.json");
    let before = fs::read(&metadata).unwrap();
    let mut s = open(root);
    for invalid in ["", " Work ", "A,B"] {
        let bad = original.replace(
            r#""notebook":"Work""#,
            &format!(r#""notebook":"{invalid}""#),
        );
        fs::write(&path, &bad).unwrap();
        assert!(!s.select_note(welcome::DOCUMENT_ID));
        assert_eq!(s.book, "Work");
        assert!(
            matches!(State::try_from_root(root.to_owned()),Err(StartupError::Read(_,e)) if e.contains("notebook") && e.contains(".md"))
        );
        assert_eq!(fs::read(&metadata).unwrap(), before);
        assert_eq!(fs::read_to_string(&path).unwrap(), bad);
    }
    fs::write(&path, original).unwrap();
    assert!(s.select_note(welcome::DOCUMENT_ID));
}

#[test]
fn a_plain_filename_cannot_impersonate_a_registered_folder() {
    let dir = library();
    let root = dir.path();
    fs::write(
        root.join(".echo/settings.json"),
        r#"{"book_order":"Work.md"}"#,
    )
    .unwrap();
    let path = root.join("Documents/Work.md");
    fs::write(&path, "# Plan").unwrap();
    assert!(
        matches!(State::try_from_root(root.to_owned()), Err(StartupError::Read(_, e)) if e.contains("space folder"))
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "# Plan");
}

#[test]
fn explicit_library_reload_checks_the_settings_on_disk() {
    let dir = library();
    let root = dir.path();
    let s = open(root);
    let path = root.join(".echo/settings.json");
    let original = fs::read(&path).unwrap();
    fs::write(&path, "{").unwrap();
    assert!(matches!(s.store.load(), Err(e) if e.contains("Invalid settings")));
    assert_eq!(fs::read_to_string(&path).unwrap(), "{");
    fs::write(&path, original).unwrap();
    assert_eq!(s.store.load().unwrap(), s.notes);
}
