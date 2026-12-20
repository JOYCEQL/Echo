//! Exercise durable edits against real files in disposable libraries.
use super::*;
use crate::doc_core::RichText;

fn page(id: &str, title: &str) -> Note {
    file_format::import_markdown(&format!("# {title}\n\nBody\n"), id, "工作", title).unwrap()
}

fn title(page: &mut Note, text: &str) {
    page.title = text.into();
    page.doc.as_mut().unwrap().title = RichText::plain(text);
}

#[test]
fn title_case_change_survives_the_next_save_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let mut doc = page("case-test", "echo");
    store.save(std::slice::from_ref(&doc), &doc.id).unwrap();
    title(&mut doc, "Echo");
    store.save_note(&doc).unwrap();
    doc.doc.as_mut().unwrap().blocks[0].text = RichText::plain("正文");
    store.save_note(&doc).unwrap();
    drop(store);
    let reopened = Store::open(dir.path().to_owned()).unwrap();
    assert_eq!(reopened.load().unwrap(), vec![doc]);
}

#[cfg(unix)]
#[test]
fn failed_move_preserves_the_source_until_retry_or_recovery() {
    use std::os::unix::fs::PermissionsExt;
    for block_source in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut store = Store::open(root.to_owned()).unwrap();
        let mut doc = page("move-test", "Draft");
        doc.notebook = "A".into();
        store.save(std::slice::from_ref(&doc), &doc.id).unwrap();
        let src = root.join(&store.index.borrow().entries[0].path);
        let index = root.join(".echo/index.json");
        let old = fs::read(&src).unwrap();
        let previous = fs::read(&index).unwrap();
        doc.notebook = "Z".into();
        let dst = root.join(Store::entry(&doc).path);
        fs::create_dir(dst.parent().unwrap()).unwrap();
        let blocked = if block_source { &src } else { &dst }.parent().unwrap();
        let permissions = fs::metadata(blocked).unwrap().permissions();
        fs::set_permissions(blocked, fs::Permissions::from_mode(0o555)).unwrap();
        if fs::File::create(blocked.join("probe")).is_ok() {
            // A privileged test account can bypass directory permissions.
            fs::set_permissions(blocked, permissions).unwrap();
            return;
        }
        let result = store.save_note(&doc);
        fs::set_permissions(blocked, permissions).unwrap();
        assert!(result.is_err());
        assert_eq!(fs::read(&src).unwrap(), old);
        assert_no_staging_files(root);
        if block_source {
            // The destination is already durable, only the unlink failed.
            assert!(root.join(JOURNAL).is_file() && dst.is_file());
        } else {
            // A failed preparation leaves no journal and can be retried live.
            assert_eq!(fs::read(&index).unwrap(), previous);
            assert!(!root.join(JOURNAL).exists() && !dst.exists());
            assert_eq!(store.load_note(&doc.id).unwrap().notebook, "A");
            store.save_note(&doc).unwrap();
        }
        drop(store);
        let reopened = Store::open(root.to_owned()).unwrap();
        assert_eq!(reopened.load().unwrap(), vec![doc]);
        assert!(!src.exists() && dst.is_file() && !root.join(JOURNAL).exists());
        assert_no_staging_files(root);
    }
}

#[cfg(unix)]
#[test]
fn recovery_never_uses_a_linked_journal() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("library");
    fs::create_dir_all(root.join(".echo")).unwrap();
    let external = dir.path().join("external");
    let bytes = br#"{"version":1,"changes":[{"path":"Documents/bad.md","before":null,"content":"outside"}]}"#;
    fs::write(&external, bytes).unwrap();
    std::os::unix::fs::symlink(&external, root.join(JOURNAL)).unwrap();
    assert!(Store::open(root.clone()).is_err());
    assert!(!root.join("Documents").exists());
    assert_eq!(fs::read(&external).unwrap(), bytes);
    assert!(root.join(JOURNAL).is_symlink());
}

#[test]
#[ignore = "release timing for durable multi-file note edits"]
fn profile_durable_writes() {
    use std::time::Instant;
    fn measure<T>(stage: &str, f: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let value = f();
        println!("DISK {stage} {:.4}", start.elapsed().as_secs_f64() * 1000.);
        value
    }
    let dir = tempfile::tempdir().unwrap();
    let mut store = measure("open", || Store::open(dir.path().to_owned()).unwrap());
    let mut notes = measure("seed", || {
        crate::welcome::initialize(&mut store, crate::i18n::Language::Chinese).unwrap()
    });
    notes.insert(0, page("day-one", "Draft"));
    measure("create", || store.save(&notes, &notes[0].id).unwrap());
    title(&mut notes[0], "First page");
    measure("rename", || store.save_note(&notes[0]).unwrap());
    notes[0].doc.as_mut().unwrap().blocks[0].text = RichText::plain("写第一篇笔记");
    measure("body", || store.save_note(&notes[0]).unwrap());
    assert_eq!(store.load_note(&notes[0].id).unwrap(), notes[0]);
    for i in 0..24 {
        notes.push(page(&format!("sample-{i}"), &format!("笔记 {i}")));
    }
    measure("add24", || store.save(&notes, &notes[0].id).unwrap());
    drop(store);
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    assert_eq!(store.load().unwrap(), notes);
    notes.truncate(3);
    measure("remove24", || store.save(&notes, &notes[0].id).unwrap());
    drop(store);
    assert_eq!(
        Store::open(dir.path().to_owned()).unwrap().load().unwrap(),
        notes
    );
}

fn assert_no_staging_files(root: &Path) {
    for entry in fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        assert!(
            !entry
                .file_name()
                .to_string_lossy()
                .starts_with(".echo-write-"),
            "{entry:?}"
        );
        if entry.file_type().unwrap().is_dir() {
            assert_no_staging_files(&entry.path());
        }
    }
}

#[test]
fn board_case_change_keeps_markdown_and_layout_together() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let mut board = crate::welcome::notes(crate::i18n::Language::English)
        .unwrap()
        .pop()
        .unwrap();
    board.title = "Walk".into();
    store.save(std::slice::from_ref(&board), &board.id).unwrap();
    board.title = "WALK".into();
    store.save(std::slice::from_ref(&board), &board.id).unwrap();
    let entry = store.index.borrow().entries[0].clone();
    assert!(dir.path().join(&entry.path).is_file());
    assert!(dir.path().join(entry.layout.unwrap()).is_file());
    drop(store);
    assert_eq!(
        Store::open(dir.path().to_owned()).unwrap().load().unwrap(),
        vec![board]
    );
    assert_no_staging_files(dir.path());
}

#[test]
fn distinct_destination_or_external_edit_still_blocks_rename() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let mut doc = page("conflict-test", "Draft");
    store.save(std::slice::from_ref(&doc), &doc.id).unwrap();
    let src = dir.path().join(&store.index.borrow().entries[0].path);
    let original = fs::read(&src).unwrap();
    title(&mut doc, "Different");
    let other = dir.path().join(Store::entry(&doc).path);
    fs::write(&other, &original).unwrap();
    assert!(store.save_note(&doc).is_err());
    assert_eq!(fs::read(&other).unwrap(), original);
    assert_eq!(fs::read(&src).unwrap(), original);
    fs::remove_file(&other).unwrap();
    title(&mut doc, "DRAFT");
    fs::write(&src, "external").unwrap();
    let error = store.save_note(&doc).unwrap_err();
    assert!(conflict_name(&error).is_some());
    assert_eq!(fs::read(&src).unwrap(), b"external");
    assert!(!dir.path().join(JOURNAL).exists());
    assert_no_staging_files(dir.path());
}

#[test]
fn missing_bundled_images_are_installed_without_replacing_user_files() {
    let dir = tempfile::tempdir().unwrap();
    let images = dir.path().join("images");
    fs::create_dir(&images).unwrap();
    let custom = images.join("echo-architecture.png");
    fs::write(&custom, "my picture").unwrap();
    Store::open(dir.path().to_owned()).unwrap();
    assert_eq!(fs::read(&custom).unwrap(), b"my picture");
    assert_eq!(
        fs::read(images.join("echo-handwritten.png"))
            .unwrap()
            .as_slice(),
        include_bytes!("../../assets/handwritten.png").as_slice()
    );
    assert_no_staging_files(dir.path());
}

#[test]
fn mixed_batch_replays_each_interruption_point_without_losing_either_version() {
    // The old path sorts first. It must outlive the destination even when
    // the transaction spans two staging batches and multiple directories.
    let changes: Vec<Change> = (0..8)
        .map(|i| Change {
            path: format!("images/{i}/file"),
            before: (i < 4).then(|| hash(b"old")),
            content: (i != 0 && i != 3).then(|| format!("new-{i}")),
        })
        .collect();
    let tx = Transaction {
        version: 1,
        changes,
    };
    for prefix in 0..=tx.changes.len() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join(".echo")).unwrap();
        for c in &tx.changes[..4] {
            let path = root.join(&c.path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "old").unwrap();
        }
        fs::write(root.join(JOURNAL), json(&tx).unwrap()).unwrap();
        let order = [1, 2, 4, 5, 6, 7, 0, 3];
        for &i in &order[..prefix] {
            let c = &tx.changes[i];
            let path = root.join(&c.path);
            if let Some(text) = &c.content {
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            } else {
                fs::remove_file(&path).unwrap();
                fs::remove_dir(path.parent().unwrap()).unwrap();
            }
        }
        Store::recover(root).unwrap();
        Store::recover(root).unwrap();
        assert!(!root.join(JOURNAL).exists());
        for c in &tx.changes {
            assert_eq!(
                read_optional(&root.join(&c.path)).unwrap().as_deref(),
                c.content.as_deref().map(str::as_bytes),
                "prefix {prefix}, path {}",
                c.path
            );
        }
        assert_no_staging_files(root);
    }
}

#[test]
fn only_recovery_of_new_sample_pages_restores_the_first_session() {
    for first_run in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut store = Store::open(root.to_owned()).unwrap();
        let notes = crate::welcome::initialize(&mut store, crate::i18n::Language::English).unwrap();
        let mut paths = vec![
            ".echo/index.json".to_owned(),
            ".echo/settings.json".to_owned(),
        ];
        if first_run {
            for entry in &store.index.borrow().entries {
                paths.push(entry.path.clone());
                paths.extend(entry.layout.clone());
            }
        }
        drop(store);
        let changes = paths
            .into_iter()
            .map(|path| Change {
                content: Some(fs::read_to_string(root.join(&path)).unwrap()),
                path,
                before: None,
            })
            .collect();
        fs::write(
            root.join(JOURNAL),
            json(&Transaction {
                version: 1,
                changes,
            })
            .unwrap(),
        )
        .unwrap();
        let recovered = crate::model::State::from_root(root.to_owned());
        assert_eq!(recovered.show_welcome_actions, first_run);
        assert_eq!(recovered.notes, notes);
        drop(recovered);
        assert!(!crate::model::State::from_root(root.to_owned()).show_welcome_actions);
    }
}

#[test]
fn disk_copy_is_only_needed_for_asset_rewrites_and_never_mutates_the_editor() {
    use crate::doc_core::DocBlockKind;
    use std::borrow::Cow;

    let mut note = page("relative-images", "Assets");
    assert!(matches!(disk_note(&note), Cow::Borrowed(_)));
    let board = crate::welcome::notes(crate::i18n::Language::Chinese)
        .unwrap()
        .pop()
        .unwrap();
    assert!(matches!(disk_note(&board), Cow::Borrowed(_)));

    let doc = note.doc.as_mut().unwrap();
    let mut link = doc.new_block(DocBlockKind::Text, "图片");
    link.text.runs[0].marks.link = Some("images/local.jpg".into());
    let mut table = crate::table_data::TableData::default();
    table.rows[0][0] = "[插图](<images/cover.png>)".into();
    for (child, rewritten) in [
        (link, "../../images/local.jpg"),
        (
            doc.new_block(DocBlockKind::Table(table), ""),
            "../../images/cover.png",
        ),
        (
            doc.new_block(
                DocBlockKind::Image {
                    src: "builtin:handwritten".into(),
                    caption: String::new(),
                    width: None,
                },
                "",
            ),
            "../../images/echo-handwritten.png",
        ),
    ] {
        let mut nested = note.clone();
        nested.doc.as_mut().unwrap().blocks[0].children.push(child);
        let original = nested.clone();
        let disk = disk_note(&nested);
        assert!(matches!(disk, Cow::Owned(_)));
        let (md, _) = file_format::encode(&disk).unwrap();
        assert!(md.contains(rewritten), "{md}");
        let mut read = file_format::decode(&md, None).unwrap();
        relocate_assets(&mut read, false);
        assert_eq!(read, original);
        assert_eq!(nested, original);
    }
}
