use super::*;
use crate::{i18n::Language, welcome};
use tempfile::TempDir;

fn open(root: &Path) -> (Store, Vec<Note>) {
    let source = LibrarySource::read(root.to_owned()).unwrap();
    let settings = source.preferences().unwrap();
    source.load(&settings).unwrap()
}

fn sample() -> (TempDir, Vec<Note>) {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let mut pages = welcome::notes(Language::English).unwrap();
    pages.reverse();
    store
        .save_with_preferences(&pages, welcome::DOCUMENT_ID, &[("book_order", "Work,随笔")])
        .unwrap();
    (dir, pages)
}

#[test]
fn discovery_uses_ids_for_moved_pages_then_sorts_new_paths_and_keeps_image_links() {
    let (dir, expected) = sample();
    let root = dir.path();
    let document = Store::entry(&expected[1]);
    let moved = root.join("Documents/Work/旧书店.md");
    fs::rename(root.join(&document.path), &moved).unwrap();
    let other = root.join("Documents/随笔");
    fs::create_dir(&other).unwrap();
    for name in ["Z", "A"] {
        fs::write(
            other.join(format!("{name}.md")),
            format!("---\ntags: [test]\n---\n# {name}\n\n正文\n"),
        )
        .unwrap();
    }
    let original = fs::read(&moved).unwrap();
    let (mut store, notes) = open(root);
    assert_eq!(notes.len(), 4);
    assert_eq!(notes[..2], expected);
    assert_eq!(notes[2].title, "A");
    assert_eq!(notes[3].title, "Z");
    assert_eq!(notes[2].notebook, "随笔");
    assert_eq!(store.load().unwrap(), notes);
    store.save(&notes, welcome::DOCUMENT_ID).unwrap();
    assert_eq!(fs::read(&moved).unwrap(), original);
    assert!(!root.join(&document.path).exists());
    assert_eq!(open(root).1, notes);
    assert!(
        fs::read_to_string(other.join("A.md"))
            .unwrap()
            .contains("tags: [test]")
    );
}

#[test]
fn opening_keeps_the_index_and_settings_versions_it_actually_parsed() {
    for rel in [INDEX, SETTINGS] {
        let (dir, _) = sample();
        let root = dir.path();
        let source = LibrarySource::read(root.to_owned()).unwrap();
        let settings = source.preferences().unwrap();
        let file = root.join(rel);
        let mut external = fs::read(&file).unwrap();
        external.push(b' ');
        fs::write(&file, &external).unwrap();
        let (mut store, mut notes) = source.load(&settings).unwrap();
        notes.reverse();
        let error = store.save(&notes, welcome::BOARD_ID).unwrap_err();
        assert!(error.starts_with(EXTERNAL_EDIT), "{error}");
        assert_eq!(fs::read(&file).unwrap(), external);
        assert!(!root.join(".echo/transaction.json").exists());
    }
}

#[test]
fn a_changed_scene_alone_refreshes_and_a_bad_scene_never_advances_the_baseline() {
    let (dir, _) = sample();
    let root = dir.path();
    let (store, mut notes) = open(root);
    let board = &mut notes[0];
    let scene_path = root.join(Store::entry(board).layout.unwrap());
    let original = fs::read_to_string(&scene_path).unwrap();
    let before = board.clone();
    let mut scene: echo_board::Scene = serde_json::from_str(&original).unwrap();
    scene.zoom = 0.;
    fs::write(&scene_path, serde_json::to_vec(&scene).unwrap()).unwrap();
    assert!(store.refresh_note(board).is_err());
    assert_eq!(*board, before);
    fs::write(&scene_path, &original).unwrap();
    assert!(!store.refresh_note(board).unwrap());
    scene.zoom = 1.25;
    fs::write(&scene_path, serde_json::to_vec(&scene).unwrap()).unwrap();
    assert!(store.refresh_note(board).unwrap());
    assert_eq!(board.board.as_ref().unwrap(), &scene);
    assert!(!store.refresh_note(board).unwrap());
    assert_eq!(store.load_note(&board.id).unwrap(), *board);
}

#[test]
fn same_size_edits_with_unchanged_timestamp_reload_and_newer_edits_block_save() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let folder = root.join("Documents/工作");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("a.md");
    fs::write(&file, "# ABC\n\n111\n").unwrap();
    let stamp = fs::metadata(&file).unwrap().modified().unwrap();
    let (mut store, mut pages) = open(root);
    let page = &mut pages[0];
    fs::write(&file, "# ABC\n\n222\n").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(stamp)
        .unwrap();
    assert!(store.refresh_note(page).unwrap());
    assert_eq!(page.doc.as_ref().unwrap().blocks[0].text.text, "222");
    assert!(!store.refresh_note(page).unwrap());
    let external = "# ABC\n\n333\n";
    fs::write(&file, external).unwrap();
    let mut edit = page.clone();
    edit.doc.as_mut().unwrap().blocks[0].text = crate::doc_core::RichText::plain("444");
    assert!(
        store
            .save_note(&edit)
            .unwrap_err()
            .starts_with(EXTERNAL_EDIT)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), external);
    assert_eq!(
        store.load().unwrap()[0].doc.as_ref().unwrap().blocks[0]
            .text
            .text,
        "333"
    );
}

#[test]
fn migration_refuses_a_destination_whose_index_was_lost() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("已有笔记");
    let folder = target.join("Documents/工作");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("keep.md");
    fs::write(&file, "# Keep me\n").unwrap();
    let transfer = dir.path().join("transfer.json");
    fs::write(&transfer, r#"{"notes":[],"preferences":{}}"#).unwrap();
    let error = import_library(&transfer, &target).unwrap_err();
    assert!(error.contains("already contains notes"), "{error}");
    assert!(!target.join(INDEX).exists());
    assert!(!target.join(".echo/transaction.json").exists());
    assert_eq!(fs::read_to_string(&file).unwrap(), "# Keep me\n");
}

#[test]
fn refresh_rejects_replaced_identity_or_invalid_text_without_forgetting_the_original() {
    let (dir, _) = sample();
    let (store, mut notes) = open(dir.path());
    let page = &mut notes[1];
    let original = page.clone();
    let path = dir.path().join(Store::entry(page).path);
    let source = fs::read_to_string(&path).unwrap();
    for change in [
        source
            .replace(welcome::DOCUMENT_ID, "unrelated-id")
            .into_bytes(),
        vec![0xff],
    ] {
        fs::write(&path, change).unwrap();
        assert!(store.refresh_note(page).is_err());
        assert_eq!(*page, original);
        fs::write(&path, &source).unwrap();
        assert!(!store.refresh_note(page).unwrap());
    }
    fs::remove_file(&path).unwrap();
    assert!(store.refresh_note(page).is_err());
    assert_eq!(*page, original);
}

#[test]
fn discovery_rejects_duplicate_ids_and_unregistered_spaces() {
    let (dir, notes) = sample();
    let root = dir.path();
    let original = root.join(Store::entry(&notes[1]).path);
    let duplicate = root.join("Documents/Work/second.md");
    fs::copy(&original, &duplicate).unwrap();
    assert!(matches!(Store::open(root.to_owned()),Err(e) if e.contains("Duplicate note ID")));
    fs::remove_file(duplicate).unwrap();
    let unknown = root.join("Documents/Unknown");
    fs::create_dir(&unknown).unwrap();
    let file = unknown.join("draft.md");
    fs::write(&file, "# External").unwrap();
    assert!(matches!(Store::open(root.to_owned()),Err(e) if e.contains("Unknown space folder")));
    fs::remove_file(file).unwrap();
    assert_eq!(open(root).1, notes);
}

#[test]
fn board_names_ending_in_md_use_independent_scene_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let folder = root.join("Boards/Work");
    fs::create_dir_all(&folder).unwrap();
    let mut board = welcome::notes(Language::English).unwrap().remove(1);
    for (name, zoom) in [("Walk", 1.0), ("Walk.md", 2.0)] {
        board.id = name.to_owned();
        board.board = Some(echo_board::Scene {
            zoom,
            ..Default::default()
        });
        let (md, layout) = file_format::encode(&board).unwrap();
        fs::write(folder.join(format!("{name}.md")), md).unwrap();
        fs::write(folder.join(format!("{name}.board.json")), layout.unwrap()).unwrap();
    }
    let (mut store, mut notes) = open(root);
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].board.as_ref().unwrap().zoom, 1.0);
    assert_eq!(notes[1].board.as_ref().unwrap().zoom, 2.0);
    let original = fs::read(folder.join("Walk.board.json")).unwrap();
    notes[1].board.as_mut().unwrap().zoom = 1.5;
    store.save_note(&notes[1]).unwrap();
    assert_eq!(fs::read(folder.join("Walk.board.json")).unwrap(), original);
    assert_eq!(open(root).1, notes);
}

#[test]
fn board_camera_edits_and_renames_preserve_external_markdown_annotations() {
    let (dir, initial) = sample();
    let root = dir.path();
    let path = root.join(Store::entry(&initial[0]).path);
    let original = fs::read_to_string(&path).unwrap();
    let (header, _) = original.split_once("\n---\n").unwrap();
    let extra = "tags: [travel]\nowner: Echo\n";
    let tail = "\n## 旅途补记\n\n- [ ] 带伞 ☂️\n\n---\n\n# 另一个标题\n";
    let source =
        format!("{header}\n{extra}---\n\n\n# **五月**\n{tail}").replace("echo: {", "echo:   {");
    fs::write(&path, &source).unwrap();
    let (mut store, mut notes) = open(root);
    let page = &mut notes[0];
    assert_eq!(page.title, "五月");
    page.board.as_mut().unwrap().zoom = 1.25;
    store.save_note(page).unwrap();
    assert!(
        fs::read_to_string(&path).unwrap() == source,
        "zoom rewrote Markdown"
    );

    page.updated += 100;
    page.board.as_mut().unwrap().items.pop();
    store.save_note(page).unwrap();
    let edited = fs::read_to_string(&path).unwrap();
    assert!(edited.ends_with(&format!("{extra}---\n\n\n# **五月**\n{tail}")));
    page.title = "六月".into();
    let dest = root.join(Store::entry(page).path);
    store
        .save_with_preferences(&notes, welcome::BOARD_ID, &[])
        .unwrap();
    assert!(!path.exists());
    assert!(
        fs::read_to_string(dest)
            .unwrap()
            .ends_with(&format!("{extra}---\n\n\n# 六月\n{tail}"))
    );
    assert_eq!(open(root).1, notes);
}
