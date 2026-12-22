use super::*;
use crate::table_data;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

#[test]
fn update_settings_render_states_in_both_languages_and_persist_automatic_choice() {
    use crate::update::Status;
    for english in [false, true] {
        for dark in [false, true] {
            let f = Fixture::new();
            let mut s = State::from_root(f.0.clone());
            assert!(s.updater.automatic);
            s.language = if english { crate::i18n::Language::English } else { crate::i18n::Language::Chinese };
            s.sidebar_material.mode = if dark { crate::material::LookMode::Dark } else { crate::material::LookMode::Light };
            let mut rt = runtime(s, (1000., 736.));
            tap(&mut rt, "settings");
            tap(&mut rt, "settings-tab-updates");
            assert!(matches!(rt.state.settings, Some(crate::model::SettingsPage::Updates)));
            rt.update(|s, tx| { s.updater.status = Status::Idle; tx.instant(); });
            rt.frame(0.02);
            assert!(rt.find("update-action").is_some());
            tap(&mut rt, "update-automatic");
            assert!(!rt.state.updater.automatic);
            assert_eq!(rt.state.store.preference("automatic_updates").as_deref(), Some("false"));
            tap(&mut rt, "update-automatic");
            assert!(rt.state.updater.automatic);
            assert_eq!(rt.state.store.preference("automatic_updates").as_deref(), Some("true"));
            for status in [Status::Checking, Status::Downloading(47), Status::Verifying, Status::Preparing, Status::Installing, Status::Unavailable] {
                rt.update(move |s, tx| { s.updater.status = status; tx.instant(); });
                rt.frame(0.02);
                assert!(rt.find("update-action").is_none(), "busy/unavailable states must not accept another operation");
            }
            for status in [Status::Current, Status::CheckFailed("Offline".into()), Status::Failed("Verification failed".into())] {
                rt.update(move |s, tx| { s.updater.status = status; tx.instant(); });
                rt.frame(0.02);
                assert!(rt.find("update-action").is_some());
            }
            tap(&mut rt, "update-automatic");
            assert!(!rt.state.updater.automatic);
            press(&mut rt, Key::Escape);
            assert!(rt.state.settings.is_none());
            drop(rt);
            assert!(!State::from_root(f.0.clone()).updater.automatic);
        }
    }
}

#[test]
fn notebook_creation_follows_books_and_update_progress_stays_above_settings() {
    use crate::update::Status;
    let f = Fixture::new();
    let mut rt = runtime(f.three_columns(), (1000., 736.));
    for status in [Status::Unavailable, Status::Idle, Status::Checking, Status::Current, Status::CheckFailed("Offline".into())] {
        rt.update(move |s, tx| { s.updater.status = status; tx.instant(); });
        rt.frame(0.02);
        assert!(rt.find("editor-updates").is_none());
    }
    let idle_settings = rect(&rt, "settings");
    let idle_list = rect(&rt, "notebook-scroll");
    rt.update(|s, tx| { s.updater.status = Status::Downloading(0); tx.instant(); });
    rt.frame(1.);
    let bounds = rect(&rt, "editor-updates");
    let add = rect(&rt, "new-notebook");
    let settings = rect(&rt, "settings");
    assert_eq!(idle_settings, settings);
    assert!((idle_list[3] - rect(&rt, "notebook-scroll")[3] - bounds[3] - 2.).abs() < 0.1);
    assert_eq!(&bounds[2..], &add[2..]);
    let last_book = rect(&rt, &format!("book-{}", rt.state.book_order.len() - 1));
    assert_eq!(add[1] - (last_book[1] + last_book[3]), 6.);
    assert_eq!(settings[1] - (bounds[1] + bounds[3]), 2.);
    assert!((bounds[0] + bounds[2] / 2. - add[0] - add[2] / 2.).abs() < 0.1);
    assert!(add[1] + add[3] <= bounds[1]);
    for percent in [0, 9, 98, 100] {
        rt.update(move |s, tx| { s.updater.status = Status::Downloading(percent); tx.instant(); });
        rt.frame(0.02);
        assert_eq!(rect(&rt, "editor-updates"), bounds);
        assert_eq!(rt.find("update-wave").is_some(), percent > 0);
    }
    rt.update(|s, tx| { s.toggle_sidebar(); tx.instant(); });
    rt.frame(1.);
    assert!(rt.presented("editor-updates").is_none_or(|(r, _)| r[0] + r[2] <= 0.));
    rt.update(|s, tx| { s.toggle_sidebar(); tx.instant(); });
    rt.frame(1.);
    tap(&mut rt, "editor-updates");
    assert!(matches!(rt.state.updater.status, Status::Downloading(100)));
    assert!(rt.state.settings.is_none());
    rt.update(|s, tx| { s.updater.status = Status::Verifying; tx.instant(); });
    rt.frame(0.02);
    assert!(rt.find("update-wave").is_none());
    rt.update(|s, tx| { s.updater.status = Status::Failed("Verification failed".into()); tx.instant(); });
    rt.frame(0.02);
    assert_eq!(&rect(&rt, "update-disc")[2..], &[24., 24.]);
    assert_eq!(&rect(&rt, "editor-updates-glyph")[2..], &rect(&rt, "new-notebook-glyph")[2..]);
    tap(&mut rt, "editor-updates");
    assert!(matches!(rt.state.settings, Some(crate::model::SettingsPage::Updates)));
    assert!(rt.find("update-action").is_some());
}

#[test]
fn new_notebook_scrolls_with_a_long_list_while_footer_stays_fixed() {
    let f = Fixture::new();
    let mut s = f.three_columns();
    for n in 0..18 { s.book_order.push(format!("scroll-book-{n}")); }
    let last = format!("book-{}", s.book_order.len() - 1);
    let mut rt = runtime(s, (800., 600.));
    let footer = rect(&rt, "settings");
    rt.update(|_, tx| tx.scroll_into_view("new-notebook"));
    rt.frame(1.);
    let add = rect(&rt, "new-notebook");
    let book = rect(&rt, &last);
    assert!((add[1] - book[1] - book[3] - 6.).abs() < 0.1);
    assert!(add[1] >= 0. && add[1] + add[3] <= footer[1]);
    assert_eq!(rect(&rt, "settings"), footer);
    tap(&mut rt, "new-notebook");
    assert!(rt.state.library_dialogs.new_book_open);
}

#[test]
fn markdown_import_picker_preserves_formatting_local_images_and_source_on_reopen() {
    use crate::doc_core::DocBlockKind;
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let source = files.path().join("样稿.MD");
    let md = "\u{feff}# 会议记录\r\n\r\n**结论**与[资料][ref]\r\n\r\n[ref]: https://example.org/\r\n\r\n* [x] 已核对\r\n  第二行\r\n\r\n1) 回访\r\n\r\n见图 ![图示](a%20b.png) 后记\r\n";
    std::fs::write(&source, md).unwrap();
    std::fs::write(files.path().join("a b.png"), include_bytes!("../assets/architecture.png")).unwrap();
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    let book = rt.state.book.clone();
    let bounds = rect(&rt, "editor-import-markdown");
    assert_eq!(rect(&rt, "editor-new-page")[0] - bounds[0], 32.);
    let initial = rt.state.notes.len();
    tap(&mut rt, "editor-import-markdown");
    assert_eq!(rt.file_dialog().unwrap().0, rune::FileDialogKind::Open);
    rt.resolve_file_dialog(None).unwrap(); rt.frame(0.1);
    assert_eq!(rt.state.notes.len(), initial);
    tap(&mut rt, "editor-import-markdown");
    rt.resolve_file_dialog(Some(source.clone())).unwrap(); rt.frame(0.1);
    assert_eq!(rt.state.notes.len(), initial + 1, "{:?}", rt.state.message);
    assert_eq!(std::fs::read_to_string(source).unwrap(), md);
    drop(files);
    let reopened = State::from_root(f.0.clone());
    let note = reopened.note().unwrap();
    assert_eq!((&note.title, &note.notebook), (&"会议记录".to_string(), &book));
    let blocks = &note.doc.as_ref().unwrap().blocks;
    assert!(blocks[0].text.runs.iter().any(|r| r.marks.bold));
    assert!(blocks[0].text.runs.iter().any(|r| r.marks.link.as_deref() == Some("https://example.org/")));
    assert!(blocks.iter().any(|b| matches!(b.kind, DocBlockKind::Todo { done: true }) && b.text.text.contains("第二行")));
    assert!(blocks.iter().any(|b| matches!(b.kind, DocBlockKind::Ordered {..})));
    let asset = blocks.iter().find_map(|b| match &b.kind { DocBlockKind::Image { src, .. } => Some(src), _ => None }).unwrap();
    assert_eq!(std::fs::read(f.0.join(asset)).unwrap(), include_bytes!("../assets/architecture.png").as_slice());
    assert!(blocks.last().unwrap().text.text.contains("后记"));
}

#[test]
fn markdown_drop_is_read_only_and_never_creates_a_page_or_copies_images() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let source = files.path().join("外部文档.MD");
    let md = "\u{feff}# 只读样稿\r\n\r\n**内容**\r\n\r\n![示例](a%20b.png)\r\n";
    std::fs::write(&source, md).unwrap();
    std::fs::write(files.path().join("a b.png"), include_bytes!("../assets/architecture.png")).unwrap();
    let mut s = State::from_root(f.0.clone());
    s.create_doc_note("工作", None);
    s.editor.active.focused = true;
    s.cache = Some(rune::ImageCache::new(std::sync::Arc::new(|| {})));
    let mut rt = runtime(s, (1000., 736.));
    type_text(&mut rt, "原来的笔记");
    let original = rt.state.editor.active.core.doc.to_plain_text();
    assert!(original.contains("原来的笔记"));
    let id = rt.state.current.clone();
    let count = rt.state.notes.len();
    let images = || std::fs::read_dir(f.0.join("images")).unwrap().count();
    let before = images();
    let at = rt.find("editor-surface");
    rt.drop_files(vec![source.clone()], at);
    rt.frame(0.1);
    assert!(rt.find("markdown-reader").is_some(), "{:?}", rt.state.message);
    assert!(rt.find("editor-surface").is_none());
    assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("只读样稿") && e.visible[3] > 0.));
    let start = std::time::Instant::now();
    while rt.state.images_loading() {
        assert!(start.elapsed() < std::time::Duration::from_secs(5), "image decode never settled");
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(0.02);
    }
    assert!(rt.elements().iter().any(|e| e.label.as_deref() == Some("示例") && e.rect[3] > 100.));
    assert!(!rt.state.editor.active.focused);
    type_text(&mut rt, "不应写入");
    rt.paste("不要粘贴");
    command(&mut rt, 'n', false);
    command(&mut rt, 's', false);
    assert!(rt.state.library_dialogs.new_page.is_none());
    assert_eq!(rt.state.editor.active.core.doc.to_plain_text(), original);
    assert_eq!(rt.state.notes.len(), count);
    assert_eq!(rt.state.current, id);
    assert_eq!(images(), before);
    rt.state.save();
    let reopened = State::from_root(f.0.clone());
    assert!(reopened.reader.is_none());
    assert_eq!(reopened.current, id);
    assert_eq!(reopened.notes.len(), count);
    assert_eq!(reopened.editor.active.core.doc.to_plain_text(), original);
    press(&mut rt, Key::Escape);
    assert!(rt.find("editor-surface").is_some());
    assert!(rt.state.editor.active.focused);
    assert_eq!(std::fs::read_to_string(source).unwrap(), md);
}

#[test]
fn switching_pages_restores_scroll_selection_and_per_document_undo() {
    use crate::doc_core::{DocBlockKind, DocDocument, DocPos};
    for stacked in [false, true] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        state.pane_widths.stacked = stacked;
        if stacked {
            state.language = crate::i18n::Language::English;
            state.sidebar_material.mode = crate::material::LookMode::Dark;
        } else {
            state.sidebar_material.mode = crate::material::LookMode::Light;
        }
        let other = state.create_doc_note("工作", None);
        let main = state.create_doc_note("工作", None);
        let mut doc = DocDocument::empty();
        doc.blocks.clear();
        for i in 0..240 {
            let row = doc.new_block(DocBlockKind::Text, format!("正文第{i}段"));
            doc.blocks.push(row);
        }
        let row = doc.blocks[18].id;
        state.note_mut().unwrap().doc = Some(doc.clone());
        state.editor.active.load(&main, doc, true);
        state.save();
        let mut rt = runtime(state, (1000., 736.));
        rt.update(|s, tx| {
            s.editor.active.core.set_head(DocPos::new(row, "正文".len()), false);
            tx.scroll_to_instant(s.scroll_key(), 0., 490.);
        });
        rt.frame(0.1);
        type_text(&mut rt, "新增");
        rt.key(KeyEvent { key: Key::Left, mods: Mods { shift: true, ..Default::default() } });
        rt.frame(0.1);
        let selection = rt.state.editor.active.core.sel;
        let offset = rt.state.scroll_pos.get().offset;
        assert_eq!(rt.state.editor.active.core.selected_text(), "增");
        assert!(offset[1] > 300.);
        let switch = |rt: &mut Runtime<State>, id: &str| {
            rt.update(|s, tx| { s.select_note(id); tx.animated(); });
            rt.frame(0.016);
            assert_eq!(rt.state.current, id);
        };
        switch(&mut rt, &other);
        assert_eq!(rt.state.scroll_pos.get().offset, [0., 0.]);
        assert!(!rt.state.editor.active.core.can_undo());
        assert_eq!(rt.state.editor.active.core.sel.head.block, crate::doc_core::TITLE_ID);
        press(&mut rt, Key::Enter);
        type_text(&mut rt, "另一篇");
        switch(&mut rt, &main);
        assert_eq!(rt.state.scroll_pos.get().offset, offset, "first frame, stacked={stacked}");
        assert_eq!(rt.state.editor.active.core.sel, selection);
        for _ in 0..12 {
            rt.frame(0.05);
            assert_eq!(rt.state.scroll_pos.get().offset, offset);
        }
        assert!(rt.state.editor.active.core.can_undo());
        command(&mut rt, 'z', false);
        assert_eq!(rt.state.editor.active.core.text_of(row).unwrap().text, "正文第18段");
        switch(&mut rt, "sample-0");
        switch(&mut rt, &main);
        command(&mut rt, 'z', true);
        assert_eq!(rt.state.editor.active.core.text_of(row).unwrap().text, "正文新增第18段");
        switch(&mut rt, &other);
        assert_eq!(rt.state.editor.active.core.doc.blocks[0].text.text, "另一篇");
        command(&mut rt, 'z', false);
        assert!(rt.state.editor.active.core.doc.blocks[0].text.is_empty());
        rt.state.finish_edit();
        let reopened = State::from_root(f.0.clone());
        let saved = reopened.notes.iter().find(|note| note.id == main).unwrap();
        assert_eq!(saved.doc.as_ref().unwrap().blocks[18].text.text, "正文新增第18段");
    }
}

fn fixture_note_file(f: &Fixture, id: &str) -> PathBuf {
    let index: serde_json::Value = serde_json::from_slice(&std::fs::read(f.0.join(".echo/index.json")).unwrap()).unwrap();
    let entry = index["entries"].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap();
    f.0.join(entry["path"].as_str().unwrap())
}

#[test]
fn reselecting_an_unchanged_page_keeps_its_editor_but_reloads_an_external_edit() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    let id = state.create_doc_note("工作", None);
    let mut rt = runtime(state, (1000., 736.));
    press(&mut rt, Key::Enter);
    type_text(&mut rt, "旧文");
    let selection = rt.state.editor.active.core.sel;
    tap(&mut rt, &format!("note-{id}"));
    assert_eq!(rt.state.editor.active.core.sel, selection);
    assert!(rt.state.editor.active.core.can_undo());
    let file = fixture_note_file(&f, &id);
    let source = std::fs::read_to_string(&file).unwrap();
    let changed = source.replace("旧文", "新文");
    assert_ne!(source, changed);
    assert_eq!(source.len(), changed.len());
    std::fs::write(&file, &changed).unwrap();
    tap(&mut rt, &format!("note-{id}"));
    assert_eq!(rt.state.editor.active.core.doc.blocks[0].text.text, "新文");
    assert!(!rt.state.editor.active.core.can_undo());
    assert_eq!(std::fs::read_to_string(file).unwrap(), changed);
}

#[test]
fn failed_page_menu_navigation_never_trashes_the_open_page() {
    for already_open in [false, true] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        let other = state.create_doc_note("工作", None);
        let current = state.create_doc_note("工作", None);
        let target = if already_open { &current } else { &other };
        let mut rt = runtime(state, (1280., 943.));
        rt.update(|s, tx| crate::navigation::page_menu(s, target, [380., 210.], None, tx));
        rt.frame(0.3);
        let path = fixture_note_file(&f, target);
        std::fs::rename(&path, f.0.join("temporarily-missing.md")).unwrap();
        let before = rt.state.notes.clone();
        tap(&mut rt, "page-opt-trash");
        assert_eq!(rt.state.current, current);
        assert_eq!(rt.state.note().unwrap().notebook, "工作");
        assert_eq!(rt.state.notes, before);
        assert!(rt.state.message.is_some());
    }
}

#[test]
fn saved_scroll_survives_restart_and_rapid_switches_without_rewriting_other_pages() {
    use crate::doc_core::{DocBlockKind, DocDocument};
    let mut doc = DocDocument::empty();
    for _ in 0..180 {
        let block = doc.new_block(DocBlockKind::Text, "已保存的阅读位置");
        doc.blocks.push(block);
    }
    let (f, mut rt) = layout_test_runtime(doc, (1420., 1046.));
    let id = rt.state.current.clone();
    rt.update(|s, tx| tx.scroll_to_instant(s.scroll_key(), 0., 1350.));
    rt.frame(0.1);
    command(&mut rt, 's', false);
    assert_eq!(rt.state.note().unwrap().pan[1], 1350.);
    drop(rt);
    let state = State::from_root(f.0.clone());
    assert_eq!(state.current, id);
    let mut rt = runtime(state, (1420., 1046.));
    assert_eq!(rt.state.scroll_pos.get().offset[1], 1350.);
    let path = fixture_note_file(&f, &id);
    let contents = std::fs::read(&path).unwrap();
    rt.update(|s, tx| { s.create_doc_note("工作", None); tx.instant(); });
    rt.frame(0.016);
    let other = rt.state.current.clone();
    rt.update(|s, _| assert!(s.select_note(&id)));
    rt.frame(0.05);
    assert_eq!(rt.state.scroll_pos.get().offset[1], 1350.);
    rt.update(|s, tx| tx.scroll_to_instant(s.scroll_key(), 0., 950.));
    rt.frame(0.05);
    assert_eq!(rt.state.scroll_pos.get().offset[1], 950.);
    rt.update(|s, _| {
        assert!(s.select_note(&other));
        assert!(s.select_note("sample-0"));
        assert!(s.select_note(&id));
    });
    rt.frame(0.016);
    assert_eq!(rt.state.scroll_pos.get().offset[1], 950.);
    rt.update(|s, _| assert!(s.select_note(&other)));
    rt.frame(0.016);
    assert_eq!(rt.state.scroll_pos.get().offset[1], 0.);
    rt.state.save();
    assert_eq!(std::fs::read(&path).unwrap(), contents, "switching is not an edit");
}

#[test]
fn an_external_change_invalidates_a_parked_documents_undo() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    let id = state.create_doc_note("工作", None);
    let mut rt = runtime(state, (1280., 800.));
    press(&mut rt, Key::Enter);
    type_text(&mut rt, "本地正文");
    rt.update(|s, _| assert!(s.select_note("sample-0")));
    rt.frame(0.016);
    let file = fixture_note_file(&f, &id);
    let source = std::fs::read_to_string(&file).unwrap();
    let changed = source.replace("本地正文", "外部正文");
    assert_ne!(source, changed);
    std::fs::write(&file, &changed).unwrap();
    rt.update(|s, _| assert!(s.select_note(&id)));
    rt.frame(0.016);
    assert_eq!(rt.state.editor.active.core.doc.blocks[0].text.text, "外部正文");
    assert!(!rt.state.editor.active.core.can_undo());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), changed);
}

#[test]
fn workspace_scroll_survives_reader_and_settings() {
    use crate::doc_core::{DocBlockKind, DocDocument};
    let files = tempfile::tempdir().unwrap();
    let source = files.path().join("临时阅读.md");
    std::fs::write(&source, "# 外部文件\n\n段落\n\n".repeat(50)).unwrap();
    for stacked in [false, true] {
        let mut doc = DocDocument::empty();
        for i in 0..80 {
            let block = doc.new_block(DocBlockKind::Text, format!("原笔记第 {i} 段"));
            doc.blocks.push(block);
        }
        let (_fixture, mut rt) = layout_test_runtime(doc, (1000., 736.));
        rt.update(|s, tx| {
            s.pane_widths.stacked = stacked;
            s.book_order.extend((0..30).map(|i| format!("extra-{i}")));
            tx.instant();
        });
        rt.frame(0.1);
        for (reader, offset) in [(true, 650.), (false, 370.)] {
            rt.update(|s, tx| {
                tx.scroll_to_instant(s.scroll_key(), 0., offset);
                tx.scroll_to_instant("notebook-scroll", 0., 180.);
            });
            rt.frame(0.1);
            let positions = |rt: &Runtime<State>| (rt.state.scroll_pos.get().offset[1], rect(rt, "book-0")[1]);
            let before = positions(&rt);
            assert_eq!(before.0, offset);
            assert!(before.1 < 0.);
            if reader {
                rt.drop_files(vec![source.clone()], Some((760., 350.)));
                rt.frame(0.1);
                rt.wheel(760., 350., -280.);
                rt.frame(0.5);
                assert!(rect(&rt, "reader-page")[1] < 0.);
                press(&mut rt, Key::Escape);
            } else {
                tap(&mut rt, "settings");
                tap(&mut rt, "settings-back");
            }
            for _ in 0..12 {
                assert_eq!(positions(&rt), before, "reader={reader}, stacked={stacked}");
                rt.frame(0.05);
            }
        }
    }
}

#[test]
fn markdown_drop_can_page_through_files_and_keeps_the_reader_on_failure() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let a = files.path().join("one.md");
    let b = files.path().join("two.markdown");
    std::fs::write(&a, format!("# First\n\n{}", "- item\n".repeat(60))).unwrap();
    std::fs::write(&b, "# Second\n\nBody\n").unwrap();
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    let before = rt.state.notes.len();
    let at = Some((600., 320.));
    let shown = |rt: &Runtime<State>, title: &str| rt.elements().iter()
        .any(|e| e.text.as_deref() == Some(title) && e.visible[3] > 0.);
    rt.drop_files(vec![a.clone(), b.clone()], at);
    rt.frame(0.1);
    assert!(shown(&rt, "First"));
    rt.wheel(600., 320., -500.);
    rt.frame(0.5);
    let position = rect(&rt, "reader-page")[1];
    assert!(position < 0.);
    tap(&mut rt, "reader-next");
    assert!(shown(&rt, "Second"));
    tap(&mut rt, "reader-previous");
    assert!(shown(&rt, "one.md"));
    assert_eq!(rect(&rt, "reader-page")[1], position);
    rt.drop_files(vec![b.clone(), files.path().join("missing.md")], at);
    rt.frame(0.1);
    assert!(rt.state.message.as_deref().is_some_and(|s| s.contains("missing.md")));
    assert!(shown(&rt, "one.md"));
    assert_eq!(rect(&rt, "reader-page")[1], position);
    rt.drop_files(vec![b], at);
    rt.frame(0.1);
    assert!(shown(&rt, "Second"));
    assert!(rt.find("reader-next").is_none());
    tap(&mut rt, "reader-back");
    assert!(rt.state.reader.is_none());
    assert_eq!(rt.state.notes.len(), before);
}

#[test]
fn markdown_drop_mixed_with_excalidraw_only_imports_the_whiteboard() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let a = files.path().join("one.md");
    let b = files.path().join("drawing.excalidraw");
    std::fs::write(&a, "# First\n").unwrap();
    std::fs::write(&b, r#"{"type":"excalidraw","version":2,"elements":[]}"#).unwrap();
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    let before = rt.state.notes.len();
    let at = Some((600., 320.));
    rt.drop_files(vec![b.clone(), files.path().join("missing.md")], at);
    rt.frame(0.1);
    assert_eq!(rt.state.notes.len(), before);
    assert!(rt.state.reader.is_none());
    rt.drop_files(vec![a, b], at);
    rt.frame(0.1);
    assert!(rt.state.reader.is_some(), "{:?}", rt.state.message);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.mode, WorkspaceMode::Whiteboard);
    assert_eq!(rt.state.note().unwrap().title, "drawing");
    let reopened = State::from_root(f.0.clone());
    assert_eq!(reopened.notes.len(), before + 1);
    assert_eq!(reopened.note().unwrap().title, "drawing");
}

#[path = "performance_audit.rs"]
mod performance_audit;

#[path = "reader_tests.rs"]
mod reader_tests;
#[path = "idle_tests.rs"]
mod idle_tests;
#[path = "startup_tests.rs"]
mod startup_tests;

#[path = "board_tests.rs"]
mod board_tests;

#[path = "library/search_tests.rs"]
mod search_tests;
#[path = "library/space_tests.rs"]
mod space_tests;

fn choose_new_page(rt: &mut Runtime<State>, mode: WorkspaceMode) {
    rt.frame(0.02);
    assert!(rt.state.library_dialogs.new_page.is_some());
    tap(rt, &format!("new-page-{}", mode.key()));
}
fn create_same_type(rt: &mut Runtime<State>) {
    let mode = rt.state.mode;
    tap(rt, "editor-new-page");
    choose_new_page(rt, mode);
}

fn layout_test_runtime(doc: crate::doc_core::DocDocument, size: (f32, f32)) -> (Fixture, Runtime<State>) {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.choose_mode(WorkspaceMode::Document);
    s.create_doc_note("工作", None);
    s.note_mut().unwrap().doc = Some(doc.clone());
    s.editor.active.load(&s.current.clone(), doc, true);
    let mut rt = runtime(s, size);
    for _ in 0..10 { rt.frame(0.02); }
    (f, rt)
}

#[test]
fn slash_popovers_fade_without_moving() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    state.create_doc_note("工作", None);
    let mut doc = runtime(state, (1280., 943.));
    press(&mut doc, Key::Enter);
    let menu = |rt: &Runtime<State>, key: &str| rt.elements().into_iter().find(|el| el.key.as_deref() == Some(key));
    for (rt, key) in [(&mut doc, "doc-slash-menu")] {
        rt.frame(1.);
        type_text(rt, "/");
        rt.frame(0.04);
        let entering = menu(rt, key).expect("slash menu enters");
        assert!(entering.opacity > 0. && entering.opacity < 1., "{key}: entrance must have an intermediate opacity, got {}", entering.opacity);
        rt.frame(0.5);
        let settled = menu(rt, key).unwrap();
        assert!((settled.opacity - 1.).abs() < 0.01);
        assert!((entering.rect[1] - settled.rect[1]).abs() < 0.1, "slash menu must stay anchored while fading: {:?} -> {:?}", entering.rect, settled.rect);
        press(rt, Key::Escape);
        rt.frame(0.03);
        let exiting = menu(rt, key).expect("exit retains the menu for its fade");
        assert!(exiting.exiting && exiting.opacity > 0. && exiting.opacity < 1.);
        rt.frame(0.5);
        assert!(menu(rt, key).is_none());
        press(rt, Key::Backspace);
        type_text(rt, "、");
        rt.frame(0.5);
        press(rt, Key::Backspace);
        rt.frame(0.03);
        assert!(menu(rt, key).is_some_and(|e| e.exiting), "deleting trigger also fades out");
        rt.frame(0.5);
    }
}

#[test]
fn structured_interaction_colours_follow_theme_and_do_not_persist_command_marks() {
    for theme in [Theme::Light, Theme::Dark] {
        let f = Fixture::new();
        let mut s = State::from_root(f.0.clone());
        s.choose_mode(WorkspaceMode::Document);
        s.create_doc_note("工作", None);
        s.sidebar_material.mode = if theme.is_dark() { crate::material::LookMode::Dark } else { crate::material::LookMode::Light };
        let mut rt = runtime(s, (1280., 943.));
        press(&mut rt, Key::Enter);
        type_text(&mut rt, "/");
        rt.frame(0.5);
        let elements = rt.elements();
        let caret = elements.iter().find(|e| e.key.as_deref() == Some("doc-caret")).unwrap();
        assert_eq!(caret.fill, crate::ui::c(crate::doc_style::accent(&rt.state)));
        let selected = elements.iter().find(|e| e.key.as_deref() == Some("slash-item-text")).unwrap();
        assert_eq!(selected.fill, crate::ui::c(crate::ui::accent_soft(&rt.state)));
        let id = rt.state.editor.active.core.sel.head.block;
        let meta = rt.state.editor.active.text_layout(id).unwrap();
        assert!(meta.spans.iter().any(|span| span.color == Some(crate::ui::c(crate::doc_style::accent(&rt.state)))));
        assert!(rt.state.editor.active.core.text_of(id).unwrap().runs.iter().all(|r| r.marks.color.is_none()));
        let before = rt.state.editor.active.core.doc.clone();
        let old_accent = crate::doc_style::accent(&rt.state);
        rt.update(|s, tx| {
            s.set_look_mode(if theme.is_dark() { crate::material::LookMode::Light } else { crate::material::LookMode::Dark });
            tx.instant();
        });
        rt.frame(0.5);
        assert_ne!(old_accent, crate::doc_style::accent(&rt.state));
        assert_eq!(rt.elements().iter().find(|e| e.key.as_deref() == Some("slash-item-text")).unwrap().fill,
            crate::ui::c(crate::ui::accent_soft(&rt.state)));
        assert!(rt.state.editor.active.text_layout(id).unwrap().spans.iter()
            .any(|sp| sp.color == Some(crate::ui::c(crate::doc_style::accent(&rt.state)))));
        assert_eq!(before, rt.state.editor.active.core.doc, "appearance must not rewrite document content");
        press(&mut rt, Key::Escape);
        rt.frame(0.5);
        assert!(rt.state.editor.active.text_layout(id).unwrap().spans.is_empty());
    }
}
#[test]
fn structured_code_highlighting_tracks_language_unicode_and_composition() {
    use crate::doc_core::{DocBlockKind as K, DocDocument, DocPos};
    let mut doc = DocDocument::empty();
    let source = "const greeting = \"你好 🌱\"; // comment";
    let code = doc.new_block(K::Code { lang: "TypeScript".into(), wrap: true }, source);
    let id = code.id;
    doc.blocks = vec![code];
    let (_f, mut rt) = layout_test_runtime(doc, (1280., 943.));
    let meta = rt.state.editor.active.text_layout(id).unwrap();
    let token = |needle: &str| {
        let at = source.find(needle).unwrap() as u32;
        meta.spans.iter().find(|sp| sp.start <= at && sp.end > at).unwrap().color
    };
    assert_ne!(token("const"), token("你好"));
    assert_ne!(token("const"), token("//"));
    for sp in &meta.spans {
        assert!(source.is_char_boundary(sp.start as usize) && source.is_char_boundary(sp.end as usize));
        assert!(sp.weight.is_none(), "syntax colours must not change glyph advances");
    }
    let off = source.find(" 🌱").unwrap();
    let coloured = rune::text::doc_text::caret_rect(source, &meta.spans, meta.style, meta.max_width, meta.align, off);
    let plain = rune::text::doc_text::caret_rect(source, &[], meta.style, meta.max_width, meta.align, off);
    assert_eq!(coloured, plain);
    rt.update(|s, tx| {
        s.editor.active.core.set_head(DocPos::new(id, off), false);
        crate::doc_editor::on_ime(s, &rune::Ime::Preedit("中文".into(), Some((6, 6)), Vec::new()), tx);
    });
    rt.frame(0.02);
    let composing = rt.state.editor.active.text_layout(id).unwrap();
    assert!(composing.display_text.contains("你好中文 🌱"));
    assert!(composing.spans.iter().filter(|sp| sp.color.is_some()).count() > 3);
    rt.update(|s, tx| {
        crate::doc_editor::on_ime(s, &rune::Ime::Preedit(String::new(), None, Vec::new()), tx);
        if let K::Code { lang, .. } = &mut s.editor.active.core.block_mut(id).unwrap().kind {
            *lang = "Plain Text".into();
        }
    });
    rt.frame(0.02);
    assert!(rt.state.editor.active.text_layout(id).unwrap().spans.is_empty());
    let first = rune_kit::syntax::highlight(Some("TypeScript"), source);
    let second = rune_kit::syntax::highlight(Some("TypeScript"), source);
    assert!(std::rc::Rc::ptr_eq(&first, &second), "unchanged code reuses Rune's cached tokens");
}

#[test]
fn document_tree_selection_and_hover_follow_nested_widths() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let parent = state.create_doc_note("工作", None);
    let child = state.create_doc_note("工作", Some(parent.clone()));
    let grandchild = state.create_doc_note("工作", Some(child.clone()));
    state.tree_expanded.extend(["book:工作".into(), parent.clone(), child.clone()]);
    let mut rt = runtime(state, (1280., 943.));
    rt.set_system_reduced_motion(true);
    let mut widths = Vec::new();
    for id in [&parent, &child, &grandchild] {
        rt.update(|s, _| assert!(s.select_note(id)));
        rt.frame(1.);
        let row = rect(&rt, &format!("note-{id}"));
        assert_navigation_selected(&rt, &format!("note-{id}"));
        widths.push(row);
    }
    for pair in widths.windows(2) {
        assert!((pair[1][0] - pair[0][0] - 14.).abs() < 0.1);
        assert!((pair[1][0] + pair[1][2] - pair[0][0] - pair[0][2]).abs() < 0.1);
    }
    assert!(widths[0][2] < rect(&rt, "note-list")[2]);
}

#[test]
fn structured_layout_anchors_and_rhythm() {
    use crate::doc_core::{DocBlockKind as K, DocDocument};
    let mut doc = DocDocument::empty();
    doc.blocks.clear();
    let paragraph = doc.new_block(K::Text, "正文");
    let heading = doc.new_block(K::Heading { level: 2 }, "标题");
    let (pid, hid) = (paragraph.id, heading.id);
    doc.blocks.extend([paragraph, heading]);
    let mut ids = vec![];
    for kind in [K::Bullet, K::Todo { done: false }, K::Ordered { start: Some(1) },
        K::Ordered { start: Some(99) }, K::Ordered { start: None }, K::Bullet] {
        let b = doc.new_block(kind, "同级内容 Abc");
        ids.push(b.id);
        doc.blocks.push(b);
    }
    let (_f, mut rt) = layout_test_runtime(doc, (1280., 943.));
    let text = |id| rect(&rt, &format!("doc-text-{id}"));
    let origin = text(pid)[0];
    assert!((origin - text(hid)[0]).abs() < 0.1);
    for id in [ids[0], ids[1], ids[2], ids[5]] {
        assert!((text(id)[0] - origin - 24.).abs() < 0.1, "24pt reference list inset; large numbers must not move other rows");
    }
    assert!(text(ids[4])[0] > text(ids[3])[0], "number width grows per item");
    for pair in ids.windows(2) {
        assert!((text(pair[1])[1] - text(pair[0])[1] - 34.).abs() < 0.1, "26pt line plus one collapsed 8pt gap");
    }
    let dot = rect(&rt, &format!("doc-marker-{}", ids[0]));
    let checkbox = rect(&rt, &format!("doc-marker-{}", ids[1]));
    assert!((dot[0] - origin - 4.).abs() < 0.1);
    assert!((dot[2] - 5.5).abs() < 0.1);
    assert!((checkbox[0] - origin).abs() < 0.1, "checkbox begins at the paragraph edge");
    assert!((checkbox[1] + 8. - text(ids[1])[1] - 13.).abs() < 0.1);
    let body = rt.state.editor.active.text_layout(pid).unwrap();
    let heading = rt.state.editor.active.text_layout(hid).unwrap();
    assert_eq!(body.style.size, 16.);
    assert_eq!(heading.style.size, 22.);
    assert_eq!(heading.style.weight, 500.);
    assert!((text(hid)[1] - (text(pid)[1] + text(pid)[3]) - 22.).abs() < 0.1);
    let target = rect(&rt, &format!("todo-chk-{}", ids[1]));
    assert!(target[2] >= 24. && target[3] >= 26.);
    tap(&mut rt, &format!("todo-chk-{}", ids[1]));
    assert!(matches!(rt.state.editor.active.core.block(ids[1]).unwrap().kind, K::Todo { done: true }));
    tap(&mut rt, &format!("todo-chk-{}", ids[1]));
    assert!(matches!(rt.state.editor.active.core.block(ids[1]).unwrap().kind, K::Todo { done: false }));
}

#[test]
fn structured_layout_container_indent_is_local_at_every_depth() {
    use crate::doc_core::{DocBlockKind as K, DocDocument};
    let mut doc = DocDocument::empty();
    let a = doc.new_block(K::Text, "引用正文");
    let aid = a.id;
    let top = doc.new_container(K::Quote, a);
    let tid = top.id;
    let b = doc.new_block(K::Text, "引用正文");
    let bid = b.id;
    let deep = doc.new_container(K::Quote, b);
    let did = deep.id;
    let calltext = doc.new_block(K::Text, "高亮正文");
    let cid = calltext.id;
    let callout = doc.new_container(K::Callout { emoji: "💡".into(), palette: "blue".into() }, calltext);
    let coid = callout.id;
    let mut parent = doc.new_block(K::Bullet, "父级");
    let mut child = doc.new_block(K::Bullet, "子级");
    let mut grandchild = doc.new_block(K::Bullet, "孙级");
    grandchild.children = vec![deep, callout];
    child.children.push(grandchild);
    parent.children.push(child);
    doc.blocks = vec![top, parent];
    let (_f, rt) = layout_test_runtime(doc, (1000., 736.));
    let x = |key: String| rect(&rt, &key)[0];
    let top_inset = x(format!("doc-text-{aid}")) - x(format!("doc-blk-{tid}"));
    let deep_rect = rect(&rt, &format!("doc-blk-{did}"));
    // The virtual row owns depth-three padding; the container itself starts after it.
    let deep_inset = x(format!("doc-text-{bid}")) - deep_rect[0] - 75.;
    assert!((top_inset - 14.).abs() < 0.1);
    assert!((deep_inset - top_inset).abs() < 0.1, "no global depth applied inside quote");
    let call = rect(&rt, &format!("doc-blk-{coid}"));
    let txt = rect(&rt, &format!("doc-text-{cid}"));
    assert!((txt[0] - call[0] - 75. - 53.).abs() < 0.1);
    assert!(txt[0] + txt[2] <= call[0] + call[2] - 13.9);
}

#[test]
fn structured_layout_code_line_numbers_follow_wrap_and_horizontal_scroll() {
    use crate::doc_core::{DocBlockKind as K, DocDocument};
    let mut doc = DocDocument::empty();
    let first = format!("const data = \"{}END_MARKER\";", "abc_中文_".repeat(50));
    let content = format!("{first}\nconsole.log(data);\nreturn data;");
    let code = doc.new_block(K::Code { lang: "TypeScript".into(), wrap: true }, &content);
    let id = code.id;
    doc.blocks = vec![code];
    let (_f, mut rt) = layout_test_runtime(doc, (1280., 943.));
    let meta = rt.state.editor.active.text_layout(id).unwrap();
    let code_box = rect(&rt, &format!("doc-blk-{id}"));
    assert!((meta.rect[0] - code_box[0] - 60.).abs() < 0.1, "code block text inset");
    assert!((meta.rect[1] - code_box[1] - 41.).abs() < 0.1, "code content starts below header");
    let second = rune::text::doc_text::caret_rect(&meta.display_text, &meta.spans, meta.style,
        meta.max_width, meta.align, first.len() + 1);
    assert!(second[1] > 22.);
    assert!((rect(&rt, &format!("code-line-{id}-1"))[1] - meta.rect[1]).abs() < 0.1);
    assert!((rect(&rt, &format!("code-line-{id}-2"))[1] - meta.rect[1] - second[1]).abs() < 0.1);
    tap(&mut rt, &format!("code-wrap-{id}"));
    for _ in 0..30 { rt.frame(0.02); }
    let meta = rt.state.editor.active.text_layout(id).unwrap();
    assert_eq!(meta.max_width, None, "unwrapped text uses unbounded hit geometry");
    assert!((meta.rect[3] - 66.).abs() < 0.1);
    let viewport = rect(&rt, &format!("code-viewport-{id}"));
    assert!(meta.rect[2] > viewport[2]);
    let line_x = rect(&rt, &format!("code-line-{id}-1"))[0];
    rt.wheel_xy(viewport[0] + 40., viewport[1] + 12., -10000., 0.);
    for _ in 0..40 { rt.frame(0.02); }
    let moved = rt.state.editor.active.text_layout(id).unwrap();
    assert!(moved.rect[0] < meta.rect[0] - 100., "code really scrolls horizontally");
    assert_eq!(rect(&rt, &format!("code-line-{id}-1"))[0], line_x, "line numbers stay fixed");
    let off = first.len() - 2;
    let caret = rune::text::doc_text::caret_rect(&moved.display_text, &moved.spans,
        moved.style, moved.max_width, moved.align, off);
    let x = moved.rect[0] + caret[0];
    assert!(x >= viewport[0] && x < viewport[0] + viewport[2]);
    assert_eq!(rt.state.editor.active.hit_test_window(x, moved.rect[1] + 11.).offset, off);
    rt.update(|s, tx| {
        s.editor.active.core.set_head(crate::doc_core::DocPos::new(id, 0), false);
        tx.scroll_to_x(format!("code-viewport-{id}"), 0.);
    });
    rt.key(KeyEvent { key: Key::Right, mods: Mods { cmd: true, ..Default::default() } });
    for _ in 0..40 { rt.frame(0.02); }
    let caret = rect(&rt, "doc-caret");
    assert!(caret[0] >= viewport[0] && caret[0] + caret[2] <= viewport[0] + viewport[2] + 0.1,
        "keyboard navigation reveals the unwrapped code caret");
}

#[test]
fn editor_scrollbar_stays_on_the_outer_edge_and_drags_the_viewport() {
    use crate::doc_core::{DocBlockKind, DocDocument};
    let mut doc = DocDocument::empty();
    let heading = doc.new_block(DocBlockKind::Heading { level: 1 }, "目录");
    doc.blocks.push(heading);
    for _ in 0..55 {
        let block = doc.new_block(DocBlockKind::Text, "正文");
        doc.blocks.push(block);
    }
    let (_fixture, mut rt) = layout_test_runtime(doc, (1200., 800.));
    for outline in [false, true] {
        if outline {
            tap(&mut rt, "doc-outline-toggle");
        }
        rt.pointer_move(4., 4.);
        for _ in 0..80 { rt.frame(0.016); }
        let pane = rect(&rt, "document-pane");
        let thumb = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("thumb")).unwrap();
        let [x, y, w, h] = thumb.rect;
        assert!(thumb.opacity > 0.99 && h > 0.);
        assert_eq!(w, 3.);
        assert!((pane[0] + pane[2] - (x + w) - 2.).abs() < 1.);
        if outline {
            let rail = rect(&rt, "doc-outline-pane");
            assert!(rail[0] + rail[2] < x);
        }
        let start = rt.state.scroll_pos.get().offset[1];
        rt.pointer_down(x + 1., y + h * 0.5);
        rt.frame(0.016);
        rt.pointer_move(x + 1., y + h * 0.5 + 65.);
        rt.frame(0.016);
        rt.pointer_up(x + 1., y + h * 0.5 + 65.);
        rt.frame(0.016);
        assert!(rt.state.scroll_pos.get().offset[1] > start + 65.);
    }
    let (_short, short) = layout_test_runtime(DocDocument::empty(), (1200., 800.));
    assert_eq!(rect(&short, "scroll-bar")[3], 0.);
}

#[test]
fn document_drag_across_table_scrolls_and_copies_in_both_directions() {
    use crate::doc_core::{DocBlockKind as K, DocDocument};
    let mut doc = DocDocument::empty();
    doc.blocks.clear();
    for row in 0..45 {
        let block = doc.new_block(K::Text, &format!("正文 {row:02}"));
        doc.blocks.push(block);
    }
    let mut data = table_data::TableData::default();
    data.rows[0][0] = "表头 <预算>".into();
    data.rows[2][2] = "末格 128".into();
    let table = doc.new_block(K::Table(data), "");
    let id = table.id;
    let above = doc.blocks[21].id;
    let below = doc.blocks[22].id;
    doc.blocks.insert(22, table);
    for upwards in [true, false] {
        let (_fixture, mut rt) =
            layout_test_runtime(doc.clone(), (1100., 736.))
        ;
        for _ in 0..12 { rt.frame(1. / 60.); }
        rt.update(|s, tx| tx.scroll_to_instant(s.scroll_key(), 0., s.scroll_pos.get().max[1] * 0.46));
        for _ in 0..12 { rt.frame(1. / 60.); }
        let start = if upwards { below } else { above };
        let [x, y, _, h] = rect(&rt, &format!("doc-text-{start}"));
        let [_, top, _, height] = rt.state.editor.active.viewport_rect.unwrap();
        assert!((top..top + height).contains(&(y + h/2.)));
        let edge = if upwards { top + 2. } else { top + height - 2. };
        let original = rt.state.scroll_pos.get().offset[1];
        rt.pointer_down(x + 8., y + h/2.);
        rt.frame(0.016);
        rt.pointer_move(x + 8., edge);
        rt.frame(0.016);
        let cell_key = format!("doc-cell-box-{id}-1-1");
        let cell = rt.elements().into_iter().find(|e| e.key.as_ref() == Some(&cell_key)).unwrap();
        assert_eq!(cell.fill, crate::ui::c(crate::doc_style::soft(&rt.state)));
        let first_head = rt.state.editor.active.core.sel.head;
        for _ in 0..48 { rt.frame(1. / 60.); }
        let moved = rt.state.scroll_pos.get().offset[1] - original;
        assert!(if upwards { moved < -180. } else { moved > 180. }, ", upwards={upwards}, moved={moved}");
        assert_eq!(rt.state.editor.active.core.sel.anchor.block, start);
        assert_ne!(rt.state.editor.active.core.sel.head.block, first_head.block);
        rt.pointer_up(x + 8., edge);
        rt.frame(0.016);
        let offset = rt.state.scroll_pos.get().offset;
        for _ in 0..6 { rt.frame(0.016); }
        assert_eq!(rt.state.scroll_pos.get().offset, offset);
        command(&mut rt, 'c', false);
        let write = rt.copy_request.take().expect("跨表选区响应 Cmd+C");
        let copied = write.content();
        let plain = copied.text();
        assert!(plain.find("表头 <预算>").unwrap() < plain.find("末格 128").unwrap());
        let (first, last) = rt.state.editor.active.core.ordered();
        let first_text = &rt.state.editor.active.core.text_of(first.block).unwrap().text;
        let last_text = &rt.state.editor.active.core.text_of(last.block).unwrap().text;
        assert!(plain.starts_with(&first_text[first.offset..]));
        assert!(plain.ends_with(&last_text[..last.offset]));
        let html = copied.html().unwrap();
        assert!(html.contains("<td>表头 &lt;预算&gt;</td>"));
        assert!(html.contains("<td>末格 128</td>"));
    }
}

#[test]
fn structured_layout_table_read_and_edit_keep_geometry_and_alignment() {
    use crate::doc_core::{DocBlockKind as K, DocDocument};
    let mut doc = DocDocument::empty();
    let table = doc.new_block(K::Table(table_data::TableData {
        rows: vec![vec!["左".into(), "居中".into(), "右".into()],
            vec!["短".into(), "长文本 English mixed 中文测试 ".repeat(8), "123.45".into()]],
        widths: vec![1.; 3], align: vec![0, 1, 2],
    }), "");
    let id = table.id;
    let after = doc.new_block(K::Text, "下方内容");
    let afterid = after.id;
    doc.blocks = vec![table, after];
    let (_f, mut rt) = layout_test_runtime(doc, (1280., 943.));
    let before = rect(&rt, &format!("doc-cell-box-{id}-1-1"));
    let below = rect(&rt, &format!("doc-text-{afterid}"));
    assert!(before[3] > 100., "read mode wraps long content");
    tap(&mut rt, &format!("doc-cell-box-{id}-1-1"));
    for _ in 0..30 { rt.frame(0.02); }
    assert_eq!(rect(&rt, &format!("doc-cell-box-{id}-1-1")), before);
    assert_eq!(rect(&rt, &format!("doc-text-{afterid}")), below);
    press(&mut rt, Key::Escape);
    tap(&mut rt, &format!("doc-cell-box-{id}-1-2"));
    let input = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(&format!("doc-cell-{id}-1-2"))).unwrap();
    let caret = input.caret.expect("focused numeric cell has caret");
    assert!(caret[0] > input.rect[0] + input.rect[2] - 5., "numeric input caret aligns to the right edge");
}

#[test]
fn document_outline_visibility_follows_each_document_and_survives_restart() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let a = state.create_doc_note("工作", None);
    let b = state.create_doc_note("工作", None);
    for id in [&a, &b] {
        state.select_note(id);
        let doc = &mut state.editor.active.core.doc;
        let h = doc.new_block(crate::doc_core::DocBlockKind::Heading { level: 2 }, "章节");
        doc.blocks.push(h);
        state.editor.active.core.dirty = true;
        crate::doc_editor::sync_to_state(&mut state);
        state.finish_edit();
    }
    state.select_note(&a);
    let before = state.store.load_note(&a).unwrap();
    let mut rt = runtime(state, (1280., 943.));
    tap(&mut rt, "doc-outline-toggle");
    assert!(rt.state.document_outline_visible());
    assert_eq!(rt.state.store.load_note(&a).unwrap(), before, "outline is view state, not document content");
    rt.update(|s, _| assert!(s.select_note(&b)));
    assert!(!rt.state.document_outline_visible(), "new documents do not inherit another document's outline");
    tap(&mut rt, "doc-outline-toggle");
    assert!(rt.state.document_outline_visible());
    rt.update(|s, _| assert!(s.select_note(&a)));
    assert!(rt.state.document_outline_visible());
    tap(&mut rt, "doc-outline-toggle");
    assert!(!rt.state.document_outline_visible());
    drop(rt);
    let mut reopened = State::from_root(f.0.clone());
    reopened.select_note(&a);
    assert!(!reopened.document_outline_visible());
    reopened.select_note(&b);
    assert!(reopened.document_outline_visible());
    reopened.choose_mode(WorkspaceMode::Whiteboard);
    reopened.choose_mode(WorkspaceMode::Document);
    reopened.select_note(&b);
    assert!(reopened.document_outline_visible());
}

#[test]
fn structured_outline_pins_on_the_left_and_floats_in_narrow_windows() {
    use crate::doc_core::{DocBlockKind as K, DocDocument};
    let mut doc = DocDocument::empty();
    let heading = doc.new_block(K::Heading { level: 2 }, "目录项");
    let text = doc.new_block(K::Text, "内容不能被目录遮住。".repeat(50));
    let id = text.id;
    doc.blocks = vec![heading, text];
    let (_f, mut rt) = layout_test_runtime(doc, (1280., 943.));
    tap(&mut rt, "doc-outline-toggle");
    rt.frame(0.02);
    for (size, wide) in [((1440., 943.), true), ((1000., 736.), false)] {
        rt.update(|s, _| s.pane_widths.documents = Some(420.));
        rt.set_viewport(size, 1.);
        for _ in 0..30 { rt.frame(0.02); }
        let outline = rect(&rt, "doc-outline-pane");
        let _text = rect(&rt, &format!("doc-text-{id}"));
        let pane = rect(&rt, "document-pane");
        // Right-edge Notion/Feishu-style outline sits cleanly on the far right inside the pane.
        assert!(
            ((pane[0] + pane[2]) - (outline[0] + outline[2]) - 6.).abs() < 2.,
            "outline docks cleanly along the right edge beside the scrollbar"
        );
        let viewport = rect(&rt, &rt.state.scroll_key());
        assert_eq!(viewport[0] + viewport[2], pane[0] + pane[2], "scrollbar stays at the outer edge");
        let column = rect(&rt, "doc-page-column");
        assert_eq!(column[2], viewport[2], "right-edge outline preserves the centered writing column");
        assert!(outline[0] + outline[2] <= size.0);
        assert!(rt.find("outline-item-0").is_some(), "active outline remains visible in both layouts (wide={wide})");
        let more = rect(&rt, "doc-more");
        assert!(rect(&rt, "outline-item-0")[1] >= more[1] + more[3], "outline stays below document actions");
    }
}

#[test]
fn document_hit_geometry_refreshes_when_text_changes_without_resizing() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    state.new_note();
    let bid = state.editor.active.core.doc.blocks[0].id;
    state.editor.active.core.sel = crate::doc_core::DocSel::caret(crate::doc_core::DocPos::new(bid, 0));
    let mut rt = runtime(state, (1280., 943.));
    for _ in 0..5 { rt.frame(0.02); }
    type_text(&mut rt, "点击定位测试 abcdef");
    for _ in 0..5 { rt.frame(0.02); }
    let meta = rt.state.editor.active.text_layout(bid).unwrap();
    assert_eq!(meta.display_text, "点击定位测试 abcdef", "hit testing must use current text even when the box did not resize");
    let off = "点击定位测试 abc".len();
    let r = rune::text::doc_text::caret_rect(&meta.display_text, &meta.spans,
        meta.style, meta.max_width, meta.align, off);
    let (x, y) = (meta.rect[0] + r[0], meta.rect[1] + r[1] + r[3] / 2.);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.01);
    assert_eq!(rt.state.editor.active.core.sel.head, crate::doc_core::DocPos::new(bid, off));
}

#[test]
fn document_caret_blinks_without_rebuilding_and_stays_visible_during_ime() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.choose_mode(WorkspaceMode::Document);
    s.new_note();
    let mut rt = runtime(s, (1280., 943.));
    for _ in 0..10 { rt.frame(0.02); }
    let commits = rt.stats.commits;
    let mut shown = false;
    let mut hidden = false;
    for _ in 0..120 {
        rt.frame(1. / 60.);
        shown |= rt.state.editor.active.caret_opacity.get() == 1.;
        hidden |= rt.state.editor.active.caret_opacity.get() == 0.;
    }
    assert!(shown && hidden, "an idle insertion caret must blink");
    assert_eq!(rt.stats.commits, commits, "blink must not rebuild the document view");
    rt.update(|s, tx| { crate::doc_editor::on_ime(s, &rune::Ime::Preedit("nihao".into(), Some((5, 5)), Vec::new()), tx); });
    for _ in 0..90 {
        rt.frame(1. / 60.);
        assert_eq!(rt.state.editor.active.caret_opacity.get(), 1., "composition caret stays visible");
    }
    rt.update(|s, tx| {
        s.editor.active.window_focused = false;
        tx.live_only();
    });
    for _ in 0..5 { rt.frame(0.02); }
    assert_eq!(rt.state.editor.active.caret_opacity.get(), 0.);
    assert!(!rt.live_pending());
}

#[test]
fn document_hit_geometry_tracks_scrolling_resize_and_virtual_rows_at_2x() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.choose_mode(WorkspaceMode::Document);
    s.new_note();
    let mut doc = crate::doc_core::DocDocument::empty();
    doc.blocks.clear();
    for i in 0..300 {
        let b = doc.new_block(crate::doc_core::DocBlockKind::Text, &format!("第{i}段 中文 English 123 {}", "换行测试".repeat(40)));
        doc.blocks.push(b);
    }
    s.note_mut().unwrap().doc = Some(doc.clone());
    s.editor.active.load(&s.current.clone(), doc, true);
    let mut rt = Runtime::new(s, crate::ui::view, (1280., 800.), Env::new(false, 2.));
    rt.poll = Some(crate::poll);
    rt.on_key = Some(crate::key);
    for _ in 0..5 { rt.frame(0.02); }
    for step in 0..35 {
        if step == 20 { rt.set_viewport((1100., 800.), 2.); }
        rt.wheel(800., 400., -60.);
        rt.frame(1. / 60.);
        let els = rt.elements();
        let e = els.iter().find(|e| e.key.as_deref().is_some_and(|k| k.starts_with("doc-text-") && k != "doc-text-0")
            && e.rect[1] > 100. && e.rect[1] + e.rect[3] < 750.).unwrap();
        let id: u64 = e.key.as_ref().unwrap().strip_prefix("doc-text-").unwrap().parse().unwrap();
        let meta = rt.state.editor.active.text_layout(id).unwrap();
        for (a, b) in meta.rect.into_iter().zip(e.rect) {
            assert!((a - b).abs() < 0.1, "frame {step}: cached geometry must follow drawn pixels: {:?} != {:?}", meta.rect, e.rect);
        }
        let off = meta.display_text.char_indices().nth(5).unwrap().0;
        let cr = rune::text::doc_text::caret_rect(&meta.display_text, &meta.spans,
            meta.style, meta.max_width, meta.align, off);
        let hit = rt.state.editor.active.hit_test_window(meta.rect[0] + cr[0], meta.rect[1] + cr[1] + cr[3] / 2.);
        assert_eq!(hit, crate::doc_core::DocPos::new(id, off), "scroll frame {step}");
        assert!(!rt.state.editor.active.is_below_last_block(790.), "a virtual viewport's bottom is not the document end");
    }
    assert!(rt.state.editor.active.text_layouts.borrow().len() < 100,
        "scrolling must release the geometry of unmounted paragraphs");
}

#[test]
fn live_only_layout_without_bindings_returns_to_idle() {
    let mut rt = Runtime::new((), |_, _| {
        rune::el().size(100., 100.).on_layout_tx(|_: &mut (), _, tx| tx.live_only())
    }, (200., 200.), Env::new(false, 1.));
    rt.check_live_only(false);
    for _ in 0..5 { rt.frame(1. / 60.); }
    assert!(rt.live_only_events() > 0);
    assert!(!rt.live_pending(), "layout bookkeeping must not keep the native display link awake");
    assert!(!rt.has_pending_input());
    assert!(!rt.animating);
}

#[test]
fn incremental_storage_preserves_other_notes_order_and_deletions() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.save(); // Persist startup normalization before observing editing writes.
    let index: serde_json::Value = serde_json::from_slice(&std::fs::read(f.0.join(".echo/index.json")).unwrap()).unwrap();
    let other = f.0.join(index["entries"][1]["path"].as_str().unwrap());
    let modified = std::fs::metadata(&other).unwrap().modified().unwrap();
    let mut note = s.notes[0].clone();
    note.title = "只修改这一篇".into();
    s.store.save_note(&note).unwrap();
    assert_eq!(std::fs::metadata(&other).unwrap().modified().unwrap(), modified);
    s.notes[0] = note;
    s.store.save(&s.notes, &s.current).unwrap();
    assert_eq!(std::fs::metadata(&other).unwrap().modified().unwrap(), modified,
        "saving unchanged notes must not rewrite them");
    s.notes.reverse();
    let removed = s.notes.pop().unwrap();
    s.store.save(&s.notes, &s.current).unwrap();
    let loaded = s.store.load().unwrap();
    assert_eq!(loaded.iter().map(|n| &n.id).collect::<Vec<_>>(), s.notes.iter().map(|n| &n.id).collect::<Vec<_>>());
    assert!(loaded.iter().all(|n| n.id != removed.id));
    assert!(s.store.save_note(&removed).is_err(), "an absent note must not be reported saved");
}

#[test]
fn file_library_transfer_preserves_order_and_preferences() {
    let source = Fixture::new();
    let mut s = State::from_root(source.0.clone());
    s.save();
    let target = Fixture(std::env::temp_dir().join(format!("echo-import-{}",uid())));
    let transfer = source.0.join("transfer.json");
    let notes: Vec<_> = s.notes.iter().rev().cloned().collect();
    std::fs::write(&transfer, serde_json::to_vec(&serde_json::json!({"notes": notes, "preferences": {"ui_language":"en"}})).unwrap()).unwrap();
    crate::storage::import_library(&transfer, &target.0).unwrap();
    let store = crate::storage::Store::open(target.0.clone()).unwrap();
    assert_eq!(store.load().unwrap(), notes);
    assert_eq!(store.preference("ui_language").as_deref(), Some("en"));
    assert!(!target.0.join("echo.sqlite3").exists());
}

#[test]
fn autosave_status_tracks_the_writer_and_clears_only_its_own_alert() {
    for english in [false, true] {
        for dark in [false, true] {
            let f = Fixture::new();
            let mut s = State::from_root(f.0.clone());
            s.language = if english { crate::i18n::Language::English } else { crate::i18n::Language::Chinese };
            s.sidebar_material.mode = if dark { crate::material::LookMode::Dark } else { crate::material::LookMode::Light };
            let id = s.create_doc_note("工作", None);
            let path = fixture_note_file(&f, &id);
            let mut rt = runtime(s, (1000., 736.));
            press(&mut rt, Key::Enter);
            type_text(&mut rt, "正在写");
            let past = std::time::Instant::now() - std::time::Duration::from_secs(3);
            rt.state.pending_document_save = Some((past, past));
            rt.frame(0.01);
            assert!(rt.state.store.saving());
            assert!(rt.state.pending_document_save.is_none());
            let status = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("save-status")).unwrap();
            assert_eq!(status.label.as_deref(), Some(rt.state.tr("正在保存…")));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while rt.state.store.saving() && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(2));
                rt.frame(0.01);
            }
            assert!(!rt.state.store.saving());
            assert!(rt.find("save-status").is_none());
            let original = std::fs::read(&path).unwrap();
            type_text(&mut rt, "发生冲突");
            std::fs::write(&path, "外部更改").unwrap();
            command(&mut rt, 's', false);
            assert!(rt.state.document_save_failed);
            let alert = rt.state.message.as_deref().unwrap();
            assert!(alert.contains(if english { "before closing" } else { "关闭前" }), "{alert}");
            assert!(!alert.contains(f.0.to_str().unwrap()));
            for key in ["message", "message-close", "save-status"] {
                let [x, y, w, h] = rect(&rt, key);
                assert!(x >= 0. && y >= 0. && x + w <= 1000. && y + h <= 736., "{key} in window");
            }
            if dark {
                rt.state.message = Some("其他提示".into());
            }
            std::fs::write(&path, original).unwrap();
            command(&mut rt, 's', false);
            assert!(!rt.state.document_save_failed);
            assert!(rt.find("save-status").is_none());
            assert_eq!(rt.state.message.as_deref(), dark.then_some("其他提示"));
            assert_eq!(rt.state.store.load_note(&id).unwrap().doc, rt.state.note().unwrap().doc);
        }
    }
}

#[test]
fn autosave_conflict_stays_with_the_editor_when_a_preference_waits_for_the_writer() {
    for poll_first in [false, true] {
        let f = Fixture::new();
        let mut s = State::from_root(f.0.clone());
        let other = s.create_doc_note("工作", None);
        let id = s.create_doc_note("工作", None);
        let path = fixture_note_file(&f, &id);
        let original = std::fs::read(&path).unwrap();
        let mut rt = runtime(s, (1000., 736.));
        press(&mut rt, Key::Enter);
        type_text(&mut rt, "写了一半");
        let local = rt.state.note().unwrap().doc.clone();
        std::fs::write(&path, "外部改动").unwrap();
        assert!(rt.state.start_document_save());
        // A preference can need the same writer before Rune polls completion.
        rt.state.toggle_sidebar();
        assert!(rt.state.message.is_some());
        if poll_first {
            rt.frame(0.02);
            assert!(rt.state.document_save_failed);
            assert!(rt.state.document_save_deadline().is_none());
        }
        assert!(!rt.state.select_note(&other));
        assert_eq!(rt.state.current, id);
        assert!(rt.state.document_save_failed);
        assert_eq!(rt.state.note().unwrap().doc, local);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "外部改动");
        std::fs::write(&path, original).unwrap();
        assert!(rt.state.select_note(&other));
        assert_eq!(rt.state.store.load_note(&id).unwrap().doc, local);
    }
}

#[test]
fn autosave_conflict_does_not_consume_library_undo_or_discard_local_text() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    let id = s.create_doc_note("工作", None);
    let path = fixture_note_file(&f, &id);
    let original = std::fs::read(&path).unwrap();
    s.remember();
    let depth = s.undo.len();
    s.editor.active.core.insert_text("冲突时保留本地输入");
    crate::doc_editor::sync_to_state(&mut s);
    let local = s.note().unwrap().doc.clone();
    std::fs::write(&path, "外部改动").unwrap();
    s.undo(false);
    assert!(s.document_save_failed);
    assert_eq!(s.undo.len(), depth);
    assert_eq!(s.note().unwrap().doc, local);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "外部改动");
    std::fs::write(&path, original).unwrap();
    s.finish_edit();
    assert!(!s.document_save_failed);
    assert_eq!(s.store.load_note(&id).unwrap().doc, local);
}

#[test]
fn document_autosave_coalesces_flushes_and_keeps_errors_visible() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.choose_mode(WorkspaceMode::Document);
    s.new_note();
    let id = s.current.clone();
    let original = s.store.load().unwrap().into_iter().find(|n| n.id == id).unwrap();
    s.editor.active.core.insert_text("合并保存");
    crate::doc_editor::sync_to_state(&mut s);
    assert!(s.pending_document_save.is_some());
    assert_eq!(s.store.load().unwrap().into_iter().find(|n| n.id == id).unwrap(), original);
    let past = std::time::Instant::now() - std::time::Duration::from_secs(3);
    s.pending_document_save = Some((past, past));
    let mut rt = runtime(s, (1280., 800.));
    assert!(rt.state.pending_document_save.is_none());
    assert_eq!(rt.state.store.load().unwrap().into_iter().find(|n| n.id == id).unwrap().doc,
        rt.state.note().unwrap().doc);
    let index: serde_json::Value = serde_json::from_slice(&std::fs::read(f.0.join(".echo/index.json")).unwrap()).unwrap();
    let entry = index["entries"].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap();
    let path = f.0.join(entry["path"].as_str().unwrap());
    let original_file = std::fs::read(&path).unwrap();
    std::fs::write(&path, b"External editor change").unwrap();
    type_text(&mut rt, "错误可见");
    rt.state.pending_document_save = Some((past, past));
    rt.frame(0.01);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while rt.state.store.saving() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(2)); rt.frame(0.01);
    }
    assert!(rt.state.document_save_failed);
    assert!(rt.state.pending_document_save.is_some());
    assert!(rt.state.document_save_deadline().is_none(), "failure must not create a redraw/retry loop");
    std::fs::write(&path, original_file).unwrap();
    rt.state.finish_edit();
    assert!(!rt.state.document_save_failed);
    assert!(rt.state.pending_document_save.is_none());
    type_text(&mut rt, "退出落盘");
    let expected = rt.state.note().unwrap().doc.clone();
    drop(rt);
    let restored = State::from_root(f.0.clone());
    assert_eq!(restored.notes.iter().find(|n| n.id == id).unwrap().doc, expected);
}

#[test]
fn million_character_document_virtualizes_reveals_and_settles() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.choose_mode(WorkspaceMode::Document);
    s.new_note();
    let mut doc = crate::doc_core::DocDocument::empty();
    doc.blocks.clear();
    for i in 0..5000 {
        let b = doc.new_block(crate::doc_core::DocBlockKind::Text, &format!("第{i:05}段{}", "测试".repeat(97)));
        doc.blocks.push(b);
    }
    let first = doc.blocks[0].id;
    let last = doc.blocks.last().unwrap().id;
    s.note_mut().unwrap().doc = Some(doc.clone());
    s.editor.active.load(&s.current.clone(), doc, true);
    s.save();
    let mut rt = runtime(s, (1280., 800.));
    for _ in 0..120 { rt.frame(1. / 60.); }
    assert!(rt.find(&format!("doc-blk-{first}")).is_some());
    assert!(rt.find(&format!("doc-blk-{last}")).is_none());
    assert!(rt.elements().len() < 500, "only nearby rows should exist in the element tree");
    assert!(!rt.animating, "a stationary long document must settle");
    assert!(!rt.live_pending(), "no live update may keep an idle document redrawing");
    rt.key(KeyEvent { key: Key::Down, mods: Mods { cmd: true, ..Default::default() } });
    for _ in 0..60 { rt.frame(1. / 60.); }
    assert_eq!(rt.state.editor.active.core.sel.head.block, last);
    assert!(rt.find(&format!("doc-blk-{last}")).is_some(), "Cmd+Down must mount the last row");
    type_text(&mut rt, "尾部输入");
    assert!(rt.state.editor.active.core.block(last).unwrap().text.text.ends_with("尾部输入"));
    rt.key(KeyEvent { key: Key::Up, mods: Mods { cmd: true, ..Default::default() } });
    for _ in 0..60 { rt.frame(1. / 60.); }
    assert!(rt.find("doc-title").is_some());
    assert!(rt.elements().len() < 500);
}
struct Fixture(PathBuf);
impl Fixture {
    fn three_columns(&self) -> State {
        let mut state = State::from_root(self.0.clone());
        state.pane_widths.stacked = false;
        state
    }

    fn new() -> Self {
        let f = Self(std::env::temp_dir().join(format!("noteflow-test-{}", uid())));
        let mut store = crate::storage::Store::open(f.0.clone()).unwrap();
        let notes = seed();
        store.save(&notes, &notes[0].id).unwrap();
        store.set_preference("book_order", &BOOKS[..6].join(",")).unwrap();
        store.set_preference("ui_language", "zh-CN").unwrap();
        f
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn runtime(state: State, size: (f32, f32)) -> Runtime<State> {
    let mut rt = Runtime::new(state, crate::ui::view, size, Env::new(false, 1.));
    rt.poll = Some(crate::poll);
    rt.on_key = Some(crate::key);
    rt.frame(0.);
    rt.frame(0.);
    rt
}
fn tap(rt: &mut Runtime<State>, key: &str) {
    let (x,y)=rt.find(key).unwrap_or_else(||panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.01);
}
fn type_text(rt: &mut Runtime<State>, text: &str) {
    rt.key(KeyEvent {
        key: Key::Text(text.into()),
        mods: Mods::default(),
    });
    rt.frame(0.01);
}
fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.01);
}

#[test]
fn undo_new_note_does_not_resurrect_it_on_relaunch() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    let count = s.notes.len();
    s.new_note();
    s.undo(false);
    assert_eq!(s.notes.len(), count);
    drop(s);
    assert_eq!(State::from_root(f.0.clone()).notes.len(), count);
}
#[test]
fn trash_and_restore_preserve_whiteboard() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    let original = s.note().unwrap().clone();
    s.trash_note();
    s.select_book("回收站");
    assert_eq!(s.note().unwrap().board, original.board);
    s.trash_note();
    s.select_book("工作");
    assert!(
        s.notes
            .iter()
            .any(|n| n.id == original.id && n.notebook == "工作")
    );
}

fn command(rt: &mut Runtime<State>, ch: char, shift: bool) {
    rt.key(KeyEvent {
        key: Key::Command(ch),
        mods: Mods {
            cmd: true,
            shift,
            ..Default::default()
        },
    });
    rt.frame(0.01);
    rt.frame(0.01);
}
fn drag_key(rt: &mut Runtime<State>, key: &str, dx: f32, dy: f32) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_move(x, y);
    rt.frame(0.01);
    assert!(
        rt.find(key).is_some(),
        "control remains under the pointer: {key}"
    );
    rt.pointer_down(x, y);
    rt.frame(0.01);
    rt.pointer_move(x + dx, y + dy);
    rt.frame(0.01);
    rt.pointer_up(x + dx, y + dy);
    rt.frame(0.01);
    rt.frame(0.01);
}
fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}
fn assert_navigation_selected(rt: &Runtime<State>, key: &str) {
    let elements = rt.elements();
    let plate_key = if key.starts_with("book-") { "space-selection" } else { "page-selection" };
    let get = |key: &str| elements.iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap();
    let plate = get(plate_key);
    assert_eq!(plate.fill, crate::ui::nav_selection(&rt.state));
    assert_eq!(plate.target, get(key).target, "indicator targets {key}");
}
#[test]
fn navigation_backplates_slide_even_after_edit_focus() {
    let f = Fixture::new();
    let s = State::from_root(f.0.clone());
    let mut rt = runtime(s, (1420., 1046.));
    rt.frame(1.);
    for target in ["note-sample-4", "book-3", "book-5"] {
        let plate = if target.starts_with("book-") { "space-selection" } else { "page-selection" };
        let from = rect(&rt, plate)[1];
        let to = rect(&rt, target)[1];
        let (x, y) = rt.find(target).unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.04);
        assert_navigation_selected(&rt, target);
        let midway = rect(&rt, plate)[1];
        assert!(midway > from.min(to) && midway < from.max(to), "{target}: {from} -> {midway} -> {to}");
        rt.frame(0.8);
        assert_eq!(rect(&rt, plate), rect(&rt, target));
    }
}

#[test]
fn selection_retargets_and_stays_attached_when_list_scrolls() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    let template = s.notes[0].clone();
    for index in 0..20 {
        let mut n = template.clone();
        n.id = format!("extra-{index}");
        n.title = format!("笔记 {index}");
        s.notes.push(n);
    }
    let mut rt = runtime(s, (1420., 736.));
    rt.frame(1.);
    let (x, y) = rt.find("note-sample-4").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.05);
    let (x, y) = rt.find("note-sample-1").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.001);
    assert_navigation_selected(&rt, "note-sample-1");
    rt.frame(0.8);
    assert_navigation_selected(&rt, "note-sample-1");
    let [x, y, w, h] = rect(&rt, "notes-scroll");
    rt.wheel(x + w / 2., y + h / 2., -100.);
    rt.frame(0.02);
    assert_eq!(rt.state.current, "sample-1");
    assert_eq!(rect(&rt, "page-selection"), rect(&rt, "note-sample-1"));
}

#[test]
#[ignore = "manual navigation timing on an isolated data fixture"]
fn profile_navigation_switch_cpu() {
    let f = Fixture::new();
    let mut s = if let Ok(root) = std::env::var("NOTEFLOW_BENCH_ROOT") {
        State::from_root(PathBuf::from(root))
    } else {
        State::from_root(f.0.clone())
    };
    let ids = s
        .notes
        .iter()
        .filter(|n| n.notebook != "回收站")
        .take(6)
        .map(|n| n.id.clone())
        .collect::<Vec<_>>();
    let mut samples = vec![];
    for _ in 0..8 {
        for id in &ids {
            let start = std::time::Instant::now();
            s.select_note(id);
            samples.push(start.elapsed().as_secs_f64() * 1000.);
        }
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "NAV_CPU_MS count={} median={:.3} p95={:.3} max={:.3}",
        samples.len(),
        samples[samples.len() / 2],
        samples[samples.len() * 95 / 100],
        samples[samples.len() - 1]
    );
}
#[test]
fn navigation_motion_settles_without_an_idle_redraw_loop() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1420., 1046.));
    rt.frame(1.);
    tap(&mut rt, "note-sample-4");
    rt.pointer_move(150., 50.);
    rt.frame(1.);
    rt.frame(1.);
    assert!(
        !rt.animating,
        "a settled navigation marker must not keep drawing"
    );
    tap(&mut rt, "book-3");
    rt.pointer_move(150., 50.);
    rt.frame(1.);
    rt.frame(1.);
    assert!(!rt.animating, "an empty notebook must also become idle");
}

#[test]
fn unified_appearance_ignores_old_themes_and_preserves_notes() {
    let f = Fixture::new();
    let state = State::from_root(f.0.clone());
    state.store.set_preference("theme", "sky").unwrap();
    state.store.set_preference("sidebar_material", "{\"transparency\":83,\"grain\":66}").unwrap();
    drop(state);
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    let before = rt.state.notes.clone();
    assert_eq!(rt.state.sidebar_material.grain, 0);
    assert_eq!(crate::ui::editor_colors(rt.state.theme()).page, 0xffffff);
    tap(&mut rt, "settings");
    for key in ["theme-mist", "theme-sage", "theme-sky"] { assert!(rt.find(key).is_none()); }
    assert!(rt.find("mode-thumbnail-whiteboard").is_none());
    assert!(rt.find("mode-thumbnail-document").is_none());
    tap(&mut rt, "settings-tab-shortcuts");
    assert!(rt.find("settings-shortcuts-scroll").is_some());
    tap(&mut rt, "settings-tab-data");
    assert!(rt.find("export-markdown").is_none());
    assert!(rt.find("open-data-folder").is_some());
    tap(&mut rt, "settings-tab-trash");
    assert!(rt.find("trash-empty").is_some());
    press(&mut rt, Key::Escape);
    assert!(rt.state.settings.is_none());
    assert_eq!(State::from_root(f.0.clone()).notes, before);
}

#[test]
fn sidebar_palettes_apply_in_both_layouts_and_follow_system_without_changing_notes() {
    use crate::material::{LookMode, SidebarPalette};
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1280., 943.));
    let notes = rt.state.notes.clone();
    let rendered = |rt: &Runtime<State>| {
        let bounds = rect(rt, "sidebar-gradient");
        rt.instances.iter()
            .filter(|i| i.params[1] == rune::render::KIND_RADIAL && i.rect == bounds)
            .map(|i| (i.fill, i.border)).collect::<Vec<_>>()
    };
    tap(&mut rt, "settings");
    tap(&mut rt, "look-mode-auto");
    tap(&mut rt, "grain-preset-20");
    let mut day = Vec::new();
    let mut night = Vec::new();
    for (palette, _, key) in SidebarPalette::ALL {
        tap(&mut rt, key);
        assert_eq!(rt.state.sidebar_material.palette, palette);
        assert_eq!(rect(&rt, "sidebar-gradient"), rect(&rt, "settings-rail"));
        for (dark, samples) in [(false, &mut day), (true, &mut night)] {
            rt.set_system_dark(dark);
            rt.frame(1.);
            let colors = rendered(&rt);
            assert!(colors.len() >= 2 && !samples.contains(&colors), "{key} dark={dark}");
            samples.push(colors);
        }
        assert_ne!(day.last(), night.last());
        rt.set_system_dark(false);
        rt.frame(1.);
        assert_eq!(day.last(), Some(&rendered(&rt)));
    }
    tap(&mut rt, "settings-back");
    rt.frame(1.);
    assert_eq!(rendered(&rt), *day.last().unwrap());
    tap(&mut rt, "toggle-layout");
    rt.frame(1.);
    assert_eq!(rendered(&rt), *day.last().unwrap());
    drop(rt);
    let restored = State::from_root(f.0.clone());
    assert_eq!(restored.sidebar_material.palette, SidebarPalette::Cloud);
    assert_eq!(restored.sidebar_material.mode, LookMode::Auto);
    assert_eq!(restored.sidebar_material.grain, 20);
    assert_eq!(restored.notes, notes);
}

#[test]
fn grain_settings_preview_persist_and_keep_text_opaque() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1280., 943.));
    let before = rt.state.notes.clone();
    assert_eq!(rt.state.sidebar_material, crate::material::Settings::default());
    tap(&mut rt, "settings");
    rt.frame(1.);
    let [x, y, w, h] = rect(&rt, "sidebar-grain");
    let px = x + 8. + (w - 16.) * 0.7;
    rt.pointer_down(px, y + h / 2.); rt.frame(0.02);
    assert_eq!(rt.state.sidebar_material.grain, 70);
    assert!(rt.state.store.preference("sidebar_material_light").is_none(), "drag previews without disk writes");
    assert!(rt.find("sidebar-transparency").is_none());
    rt.pointer_up(px, y + h / 2.); rt.frame(0.02);
    assert_eq!(State::from_root(f.0.clone()).sidebar_material.grain, 70);
    // Grabbing the edge of the thumb must not reposition its centre.
    rt.frame(1.);
    rt.pointer_down(px + 5., y + h / 2.); rt.frame(0.02);
    assert_eq!(rt.state.sidebar_material.grain, 70);
    rt.pointer_move(px + 5. - (w - 16.) * 0.2, y + h / 2.); rt.frame(0.02);
    assert_eq!(rt.state.sidebar_material.grain, 50);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.sidebar_material.grain, 70, "Escape cancels the preview");
    assert_eq!(State::from_root(f.0.clone()).sidebar_material.grain, 70);
    let elements = rt.elements();
    assert_eq!(elements.iter().find(|e| e.key.as_deref() == Some("settings-page")).unwrap().fill.a, 0.);
    assert_eq!(elements.iter().find(|e| e.key.as_deref() == Some("settings-body")).unwrap().fill, crate::ui::content_sheet(&rt.state));
    assert_eq!(elements.iter().find(|e| e.key.as_deref() == Some("settings-rail")).unwrap().opacity, 1.);
    rt.update(|_, tx| tx.focus("sidebar-grain", false));
    press(&mut rt, Key::End); press(&mut rt, Key::Right);
    assert_eq!(rt.state.sidebar_material.grain, 100);
    press(&mut rt, Key::Home); press(&mut rt, Key::Left);
    assert_eq!(rt.state.sidebar_material.grain, 0);
    press(&mut rt, Key::PageUp);
    assert_eq!(rt.state.sidebar_material.grain, 10);
    press(&mut rt, Key::PageDown);
    assert_eq!(rt.state.sidebar_material.grain, 0);
    rt.update(|_, tx| tx.focus("sidebar-grain", false));
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.sidebar_material.grain, 0);
    let expected = rt.state.sidebar_material.clone();
    drop(rt);
    let restored = State::from_root(f.0.clone());
    assert_eq!(restored.sidebar_material, expected);
    assert_eq!(restored.notes, before);
}

#[test]
fn both_sidebar_columns_rename_with_enter_and_context_menu() {
    for menu in [false, true] {
        let f = Fixture::new();
        let mut rt = runtime(State::from_root(f.0.clone()), (1420., 1046.));
        for (key, name) in [("book-0", "项目笔记本"), ("note-sample-0", "第一周日志")] {
            if menu {
                let (x, y) = rt.find(key).unwrap();
                rt.secondary_down(x, y);
                rt.secondary_up(x, y);
                rt.frame(0.02);
                if key.starts_with("note-") {
                    assert!(rt.find("page-menu-popover").is_some());
                    tap(&mut rt, "page-opt-rename");
                } else {
                    rt.resolve_popup(Some("rename")).unwrap();
                }
                rt.frame(0.02);
            } else {
                tap(&mut rt, key);
                press(&mut rt, Key::Enter);
            }
            assert!(rt.find("rename-field").is_some(), "{key} menu={menu}");
            type_text(&mut rt, name);
            press(&mut rt, Key::Enter);
        }
        let restored = State::from_root(f.0.clone());
        assert_eq!(restored.book_name("工作"), "项目笔记本");
        assert_eq!(restored.note().unwrap().title, "第一周日志");
        assert_eq!(restored.note().unwrap().board, rt.state.note().unwrap().board);
    }
}

#[test]
fn new_note_names_in_sidebar_and_escape_cancels_a_later_rename() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1420., 1046.));
    tap(&mut rt, "board-surface");
    command(&mut rt, 'n', false);
    choose_new_page(&mut rt, WorkspaceMode::Whiteboard);
    assert!(rt.state.note().unwrap().board.as_ref().unwrap().items.is_empty());
    type_text(&mut rt, "会议笔记");
    press(&mut rt, Key::Enter);
    let key = format!("note-{}", rt.state.current);
    tap(&mut rt, &key);
    press(&mut rt, Key::Enter);
    type_text(&mut rt, "取消修改");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.note().unwrap().title, "会议笔记");
    assert!(rt.find("rename-field").is_none());
}

#[test]
fn legacy_database_requires_explicit_migration() {
    let f = Fixture(std::env::temp_dir().join(format!("echo-legacy-{}",uid())));
    std::fs::create_dir_all(&f.0).unwrap();
    std::fs::write(f.0.join("echo.sqlite3"), b"legacy database").unwrap();
    assert!(crate::storage::Store::open(f.0.clone()).is_err());
    assert_eq!(std::fs::read(f.0.join("echo.sqlite3")).unwrap(), b"legacy database");
}

#[test]
fn new_page_picker_creates_both_types_in_one_notebook_and_settings_has_no_mode_switch() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1280., 943.));
    let book = rt.state.book.clone();
    let existing = rt.state.current.clone();
    let count = rt.state.notes.len();
    tap(&mut rt, "editor-new-page");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.notes.len(), count);
    assert_eq!(rt.state.current, existing);
    command(&mut rt, 'n', false);
    choose_new_page(&mut rt, WorkspaceMode::Document);
    let doc = rt.state.current.clone();
    type_text(&mut rt, "Unified document"); press(&mut rt, Key::Enter);
    type_text(&mut rt, "Document stays intact");
    tap(&mut rt, "editor-new-page");
    choose_new_page(&mut rt, WorkspaceMode::Whiteboard);
    let whiteboard = rt.state.current.clone();
    type_text(&mut rt, "Unified whiteboard"); press(&mut rt, Key::Enter);
    assert_eq!(rt.state.book, book);
    assert!(rt.find(&format!("note-{doc}")).is_some());
    assert!(rt.find(&format!("note-{whiteboard}")).is_some());
    let edge = rect(&rt, "note-list");
    tap(&mut rt, &format!("note-{doc}"));
    assert_eq!(rt.state.mode, WorkspaceMode::Document);
    assert_eq!(rect(&rt, "note-list"), edge);
    assert!(rt.state.editor.active.core.doc.to_plain_text().contains("Document stays intact"));
    tap(&mut rt, "settings");
    assert!(rt.find("mode-whiteboard").is_none() && rt.find("mode-document").is_none());
    assert!(rt.find("mode-preview").is_none());
    tap(&mut rt, "settings-back");
    tap(&mut rt, &format!("note-{whiteboard}"));
    assert_eq!(rt.state.mode, WorkspaceMode::Whiteboard);
    let reopened = State::from_root(f.0.clone());
    assert_eq!(reopened.current, whiteboard);
    assert_eq!(reopened.mode, WorkspaceMode::Whiteboard);
    assert!(reopened.notes.iter().any(|n| n.id == doc && n.notebook == book));
}

#[test]
fn document_mode_supports_multi_level_tree_full_page_editor_outline_and_slash() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let mut rt = runtime(state, (1280., 943.));

    create_same_type(&mut rt);
    let root_id = rt.state.current.clone();
    assert!(rt.state.editor.active.focused);
    assert_eq!(rt.state.editor.active.core.sel.head.block, crate::doc_core::TITLE_ID);
    type_text(&mut rt, "结构化文档架构");
    rt.frame(0.02);
    assert_eq!(rt.state.note().unwrap().title, "结构化文档架构");
    assert!(rt.find("doc-outline-toggle").is_none(), "a title alone has no outline");

    press(&mut rt, Key::Enter);
    rt.frame(0.02);
    let body_id = rt.state.editor.active.core.doc.blocks[0].id;
    assert_eq!(rt.state.editor.active.core.sel.head.block, body_id);

    type_text(&mut rt, "#");
    type_text(&mut rt, " ");
    type_text(&mut rt, "核心设计");
    press(&mut rt, Key::Enter);
    type_text(&mut rt, "连续整页文档正文内容");
    rt.frame(0.04);
    assert!(
        rt.find("outline-item-0").is_none(),
        "Outline starts collapsed"
    );
    let before = rt.state.editor.active.text_layout(body_id).unwrap().rect;
    tap(&mut rt, "doc-outline-toggle");
    rt.frame(0.02);
    assert!(rt.find("outline-item-0").is_some());
    let after = rt.state.editor.active.text_layout(body_id).unwrap().rect;
    assert_eq!(after[2], before[2], "Right-edge outline does not squeeze the writing column");
    let outline = rect(&rt, "doc-outline-pane");
    let pane = rect(&rt, "document-pane");
    assert!(outline[0] >= pane[0] + pane[2] * 0.5, "Outline sits along the right edge");

    // Create a child document and a grandchild document in the multi-level tree
    tap(&mut rt, "doc-more");
    rt.frame(0.02);
    assert!(rt.find("doc-options-popover").is_some());
    tap(&mut rt, "doc-opt-new");
    choose_new_page(&mut rt, WorkspaceMode::Document);
    rt.frame(0.02);
    let child_id = rt.state.current.clone();
    assert_eq!(
        rt.state.note().unwrap().parent_id.as_deref(),
        Some(root_id.as_str())
    );
    type_text(&mut rt, "二级子文档");
    press(&mut rt, Key::Enter);
    rt.frame(0.02);

    tap(&mut rt, &format!("page-more-{child_id}"));
    rt.frame(0.02);
    assert!(rt.find("page-menu-popover").is_some());
    tap(&mut rt, "page-opt-new-child");
    choose_new_page(&mut rt, WorkspaceMode::Document);
    rt.frame(0.02);
    let grandchild_id = rt.state.current.clone();
    let crumbs: Vec<String> = rt
        .state
        .note_breadcrumbs(&grandchild_id)
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    assert_eq!(crumbs, vec!["结构化文档架构", "二级子文档", "无标题文档"]);

    // Promote grandchild up one level so its parent becomes root_id
    rt.update(|s, _| s.promote_note(&grandchild_id));
    assert_eq!(
        rt.state
            .notes
            .iter()
            .find(|n| n.id == grandchild_id)
            .and_then(|n| n.parent_id.as_deref()),
        Some(root_id.as_str())
    );

    // Ancestor navigation remains available in the document options popover.
    tap(&mut rt, "doc-more");
    rt.frame(0.02);
    tap(&mut rt, &format!("doc-opt-ancestor-{root_id}"));
    rt.frame(0.02);
    assert_eq!(rt.state.current, root_id);
    assert!(!rt.state.doc_options_open);
}

#[test]
fn doc_options_popover_stays_inside_window_and_switches_width_live() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let mut rt = runtime(state, (1280., 943.));

    tap(&mut rt, "doc-more");
    rt.frame(0.05);
    let more = rect(&rt, "doc-more");
    let panel = rect(&rt, "doc-options-popover");
    assert!(panel[0] >= 8.0, "popover stays inside left window edge");
    assert!(panel[0] + panel[2] <= 1280.0 - 8.0, "popover stays inside right window edge");
    assert!(
        (panel[0] + panel[2] - (more[0] + more[2])).abs() <= 1.0,
        "popover aligns to the right edge of doc-more"
    );
    assert!(panel[1] > more[1] + more[3], "popover opens below doc-more");

    assert_eq!(rt.state.editor.active.core.doc.page_width, crate::doc_core::PageWidth::Standard);
    tap(&mut rt, "doc-width-wide");
    rt.frame(0.02);
    assert_eq!(rt.state.editor.active.core.doc.page_width, crate::doc_core::PageWidth::Wide);
    assert!(rt.state.doc_options_open, "width switch keeps popover open for live comparison");

    tap(&mut rt, "doc-width-full");
    rt.frame(0.02);
    assert_eq!(rt.state.editor.active.core.doc.page_width, crate::doc_core::PageWidth::Full);
    assert!(rt.state.doc_options_open);

    press(&mut rt, Key::Escape);
    rt.frame(0.05);
    assert!(!rt.state.doc_options_open);
    assert!(rt.find("doc-options-popover").is_none());
}

#[test]
fn sidebar_collapses_and_expands_in_both_modes_and_persists() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let mut rt = runtime(state, (1280., 943.));

    assert!(!rt.state.sidebar_collapsed);
    assert!(rt.find("sidebar").is_some());
    assert!(rt.find("toggle-sidebar").is_some());
    assert!(rect(&rt, "toggle-sidebar")[1] < rect(&rt, "settings")[1]);
    assert!(rect(&rt, "toggle-sidebar")[0] < rect(&rt, "editor-surface")[0]);
    assert!(rt.find("sort-notes").is_none());
    assert!(rt.find("rail-new-page").is_none());

    tap(&mut rt, "toggle-sidebar");
    rt.frame(1.);
    assert!(rt.state.sidebar_collapsed);
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("sidebar") && e.inert && e.visible[2] < 0.1));
    assert!(rt.find("toggle-sidebar").is_some());
    assert_eq!(rect(&rt, "document-pane")[2], 1280.);

    // Reopen from disk and confirm collapsed state persists
    drop(rt);
    let reopened = State::from_root(f.0.clone());
    assert!(reopened.sidebar_collapsed);
    let mut rt = runtime(reopened, (1280., 943.));
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("sidebar") && e.inert && e.visible[2] < 0.1));

    // Pressing Cmd+\ expands the sidebar again
    command(&mut rt, '\\', false);
    rt.frame(1.);
    assert!(!rt.state.sidebar_collapsed);
    assert!(rt.find("sidebar").is_some());

    // Also works in Whiteboard mode
    rt.update(|s, _| s.choose_mode(WorkspaceMode::Whiteboard));
    assert!(rt.find("sidebar").is_some());
    tap(&mut rt, "toggle-sidebar");
    rt.frame(1.);
    assert!(rt.state.sidebar_collapsed);
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("sidebar") && e.inert && e.visible[2] < 0.1));
    assert_eq!(rect(&rt, "whiteboard")[2], 1280.);
    tap(&mut rt, "toggle-sidebar");
    rt.frame(1.);
    assert!(!rt.state.sidebar_collapsed);
    assert!(rt.find("sidebar").is_some());
}

#[test]
fn settings_trash_manages_both_formats_and_supports_undo() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    let whiteboard_id = state.current.clone();
    state.trash_note();
    state.choose_mode(WorkspaceMode::Document);
    state.new_note();
    let doc_id = state.current.clone();
    state.trash_note();
    let current = state.current.clone();
    let mut rt = runtime(state, (1280., 943.));
    assert!(rt.find("book-6-toggle").is_none());
    tap(&mut rt, "settings");
    tap(&mut rt, "settings-tab-trash");
    assert!(rt.find(&format!("trash-note-{whiteboard_id}")).is_some());
    assert!(rt.find(&format!("trash-note-{doc_id}")).is_some());
    tap(&mut rt, &format!("restore-note-{whiteboard_id}"));
    assert_eq!(rt.state.current, current, "restoring another format must preserve the current document");
    assert_ne!(rt.state.notes.iter().find(|n| n.id == whiteboard_id).unwrap().notebook, "回收站");
    command(&mut rt, 'z', false);
    assert_eq!(rt.state.notes.iter().find(|n| n.id == whiteboard_id).unwrap().notebook, "回收站");
    tap(&mut rt, &format!("delete-forever-{doc_id}"));
    assert!(!rt.state.notes.iter().any(|n| n.id == doc_id));
    command(&mut rt, 'z', false);
    assert!(rt.state.notes.iter().any(|n| n.id == doc_id));
    tap(&mut rt, "empty-trash");
    assert!(!rt.state.notes.iter().any(|n| n.notebook == "回收站"));
    assert!(rt.find("trash-empty").is_some());
    command(&mut rt, 'z', false);
    assert!(rt.find(&format!("trash-note-{whiteboard_id}")).is_some());
    assert!(rt.find(&format!("trash-note-{doc_id}")).is_some());
    tap(&mut rt, &format!("restore-note-{doc_id}"));
    assert_eq!(rt.state.current, current, "restoring a file preserves the open page regardless of type");
    tap(&mut rt, "settings-back");
    tap(&mut rt, &format!("note-{doc_id}"));
    assert_eq!(rt.state.note().unwrap().format, crate::doc_core::NoteFormat::Document);
    rt.update(|s, _| s.choose_mode(WorkspaceMode::Whiteboard));
    assert!(rt.find("book-6").is_none());
}

#[test]
fn document_mode_drag_handles_reorder_every_block_type_and_undo() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let mut rt = runtime(state, (1280., 943.));
    rt.frame(0.05);

    // Append an empty trailing paragraph block so we also verify the empty '+' capsule handle
    rt.update(|s, _| {
        let empty = s
            .editor.active
            .core
            .doc
            .new_block(crate::doc_core::DocBlockKind::Text, "");
        s.editor.active.core.doc.blocks.push(empty);
        crate::doc_editor::sync_to_state(s);
    });
    rt.frame(0.05);

    let initial_order: Vec<u64> = rt
        .state
        .editor.active
        .core
        .doc
        .blocks
        .iter()
        .map(|b| b.id)
        .collect();
    assert!(
        initial_order.len() >= 4,
        "Default note should have multiple block types"
    );
    let first_id = initial_order[0];
    let third_id = initial_order[2];
    let empty_tail_id = *initial_order.last().unwrap();

    // Hover first block to verify the handle capsule:
    // Non-empty block handle is a 42x26pt pill at left = -48pt, centered on the first line.
    let [bx, by, _, _] = rect(&rt, &format!("doc-blk-{first_id}"));
    rt.pointer_move(bx + 24., by + 12.);
    rt.frame(0.03);
    let [hx, hy, hw, hh] = rect(&rt, &format!("doc-handle-{first_id}"));
    assert!((hw - 42.).abs() < 0.5 && (hh - 26.).abs() < 0.5);
    assert!(
        (hx - (bx - 48.)).abs() < 0.5,
        "Non-empty block handle should sit at left = -48pt (got hx={hx}, bx={bx})"
    );
    assert!(
        (hy - rect(&rt, &format!("doc-text-{first_id}"))[1]).abs() < 0.5,
        "Non-empty text block handle should align with top margin + first line (got hy={hy}, by={by})"
    );

    // Hover empty trailing text block to verify its 28x26pt '+' pill at left = -34pt.
    let [tbx, tby, _, _] = rect(&rt, &format!("doc-blk-{empty_tail_id}"));
    rt.pointer_move(tbx + 24., tby + 10.);
    rt.frame(0.03);
    let [thx, thy, thw, thh] = rect(&rt, &format!("doc-handle-{empty_tail_id}"));
    assert!((thw - 28.).abs() < 0.5 && (thh - 26.).abs() < 0.5);
    assert!(
        (thx - (tbx - 34.)).abs() < 0.5,
        "Empty block '+' handle should sit at left = -34pt (got thx={thx}, tbx={tbx})"
    );
    assert!((thy - rect(&rt, &format!("doc-text-{empty_tail_id}"))[1]).abs() < 0.5);

    // Move pointer from block interior -> across the -3pt gap -> onto the handle center
    // without losing hover_block (real pointer traversal regression test).
    rt.pointer_move(bx + 24., by + 12.);
    rt.frame(0.03);
    let [_, ty, _, th] = rect(&rt, &format!("doc-blk-{third_id}"));
    let start_x = hx + hw * 0.5;
    let start_y = hy + hh * 0.5;
    rt.pointer_move(bx - 3., by + 12.);
    rt.frame(0.02);
    assert!(
        rt.find(&format!("doc-handle-{first_id}")).is_some(),
        "Handle must remain visible while pointer crosses gutter gap"
    );
    rt.pointer_move(start_x, start_y);
    rt.frame(0.02);
    assert!(
        rt.find(&format!("doc-handle-{first_id}")).is_some(),
        "Handle must remain visible when pointer rests directly over the handle"
    );
    let target_y = ty + th - 2.;

    rt.pointer_down(start_x, start_y);
    rt.pointer_move(start_x, target_y);
    rt.frame(0.03);
    assert!(
        rt.find("doc-drop-indicator").is_some(),
        "Dragging a document block should display the accent blue drop indicator line"
    );
    assert!(
        rt.find("doc-drag-ghost").is_some(),
        "Dragging a document block should display the floating drag ghost card following the pointer"
    );
    rt.pointer_up(start_x, target_y);
    rt.frame(0.05);

    let after_order: Vec<u64> = rt
        .state
        .editor.active
        .core
        .doc
        .blocks
        .iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(after_order[2], first_id);
    assert_ne!(after_order, initial_order);

    // Undo restores the exact previous block order
    command(&mut rt, 'z', false);
    rt.frame(0.05);
    let undone_order: Vec<u64> = rt
        .state
        .editor.active
        .core
        .doc
        .blocks
        .iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(undone_order, initial_order);
}

#[test]
fn folder_and_note_drag_reordering_persists_across_reopen() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let mut rt = runtime(state, (1280., 943.));
    rt.frame(0.05);

    create_same_type(&mut rt);
    type_text(&mut rt, "第一篇文档");
    press(&mut rt, Key::Enter);
    let note_a = rt.state.current.clone();

    create_same_type(&mut rt);
    type_text(&mut rt, "第二篇文档");
    press(&mut rt, Key::Enter);
    let note_b = rt.state.current.clone();
    rt.frame(0.05);

    let root_ids_before: Vec<String> = rt
        .state
        .notes
        .iter()
        .filter(|n| n.notebook == "工作" && n.parent_id.is_none())
        .map(|n| n.id.clone())
        .collect();
    let pos_a_before = root_ids_before.iter().position(|id| id == &note_a).unwrap();
    let pos_b_before = root_ids_before.iter().position(|id| id == &note_b).unwrap();
    assert!(pos_b_before < pos_a_before);

    // Drag note_a above note_b in the document tree
    let [nx, ny, nw, nh] = rect(&rt, &format!("note-{note_a}"));
    let [_, by, _, _] = rect(&rt, &format!("note-{note_b}"));
    rt.pointer_down(nx + nw * 0.5, ny + nh * 0.5);
    rt.pointer_move(nx + nw * 0.5, by + 2.);
    rt.frame(0.02);
    rt.pointer_up(nx + nw * 0.5, by + 2.);
    rt.frame(0.05);

    let root_ids_after: Vec<String> = rt
        .state
        .notes
        .iter()
        .filter(|n| n.notebook == "工作" && n.parent_id.is_none())
        .map(|n| n.id.clone())
        .collect();
    let pos_a_after = root_ids_after.iter().position(|id| id == &note_a).unwrap();
    let pos_b_after = root_ids_after.iter().position(|id| id == &note_b).unwrap();
    assert!(
        pos_a_after < pos_b_after,
        "Dragged note_a should now appear before note_b"
    );

    // Drag folder book-0 ("工作") below book-2 ("随笔")
    assert_eq!(rt.state.book_at(0), "工作");
    let [bx, by, bw, bh] = rect(&rt, "book-0");
    let [_, b2y, _, b2h] = rect(&rt, "book-2");
    rt.pointer_down(bx + bw * 0.5, by + bh * 0.5);
    rt.pointer_move(bx + bw * 0.5, b2y + b2h - 2.);
    rt.frame(0.02);
    assert!(rt.find("nav-drop-indicator").is_some());
    assert!(
        rt.find("nav-drag-ghost").is_some(),
        "Dragging a folder in sidebar should display the floating lifted row ghost card"
    );
    rt.pointer_up(bx + bw * 0.5, b2y + b2h - 2.);
    rt.frame(0.05);
    assert_eq!(rt.state.book_at(2), "工作");

    // Reopen from SQLite and verify both folder order and note order persisted
    drop(rt);
    let reopened = State::from_root(f.0.clone());
    assert_eq!(reopened.book_at(2), "工作");
    let reopened_ids: Vec<String> = reopened
        .notes
        .iter()
        .filter(|n| n.notebook == "工作" && n.parent_id.is_none())
        .map(|n| n.id.clone())
        .collect();
    assert_eq!(reopened_ids, root_ids_after);
}

#[test]
fn document_and_whiteboard_formats_stay_strictly_isolated_without_conversion() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    let whiteboard_ids: Vec<String> = state
        .notes
        .iter()
        .filter(|n| n.format == crate::doc_core::NoteFormat::Whiteboard)
        .map(|n| n.id.clone())
        .collect();
    assert!(!whiteboard_ids.is_empty());
    assert!(state.notes.iter().all(|n| {
        n.format != crate::doc_core::NoteFormat::Whiteboard || n.doc.is_none()
    }));

    // Switch to Document mode: existing Whiteboard notes must NOT be converted to Document format
    state.choose_mode(WorkspaceMode::Document);
    let whiteboard_after: Vec<String> = state
        .notes
        .iter()
        .filter(|n| n.format == crate::doc_core::NoteFormat::Whiteboard)
        .map(|n| n.id.clone())
        .collect();
    assert_eq!(whiteboard_after, whiteboard_ids);
    assert!(state.notes.iter().all(|n| {
        n.format != crate::doc_core::NoteFormat::Whiteboard || n.doc.is_none()
    }));

    // Document mode only sees Document-format notes, and switching back only sees Whiteboard notes
    let doc_ids: Vec<String> = state
        .notes
        .iter()
        .filter(|n| n.format == crate::doc_core::NoteFormat::Document)
        .map(|n| n.id.clone())
        .collect();
    assert!(!doc_ids.is_empty());
    assert!(doc_ids.contains(&state.current));

    state.choose_mode(WorkspaceMode::Whiteboard);
    assert!(whiteboard_ids.contains(&state.current));
    assert_eq!(state.active_format(), crate::doc_core::NoteFormat::Whiteboard);

    drop(state);
    let reopened = State::from_root(f.0.clone());
    assert!(reopened.notes.iter().all(|n| match n.format {
        crate::doc_core::NoteFormat::Whiteboard => n.doc.is_none(),
        crate::doc_core::NoteFormat::Document => n.doc.is_some(),
    }));
}

#[test]
fn document_mode_scheme_b_seamless_enter_cross_selection_slash_and_ime() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let mut rt = runtime(state, (1280., 943.));

    // Create fresh document, type title via IME composition + commit, then Enter into body
    create_same_type(&mut rt);
    rt.update(|s, tx| {
        assert!(crate::doc_editor::on_ime(
            s,
            &rune::Ime::Preedit("wendang".into(), Some((7, 7)), Vec::new()),
            tx
        ));
    });
    rt.frame(0.02);
    assert!(rt.find("doc-caret").is_some());
    assert!(rt.ime_area.is_some(), "doc-caret must expose ime_cursor area for OS IME candidate window");
    assert_eq!(rt.state.note().unwrap().title, "无标题文档");
    rt.update(|s, tx| {
        assert!(crate::doc_editor::on_ime(
            s,
            &rune::Ime::Commit("文档统一内核".into()),
            tx
        ));
    });
    rt.frame(0.02);
    assert_eq!(rt.state.note().unwrap().title, "文档统一内核");

    press(&mut rt, Key::Enter);
    type_text(&mut rt, "#");
    type_text(&mut rt, " ");
    type_text(&mut rt, "章节标题");
    assert!(matches!(
        rt.state.editor.active.core.doc.blocks[0].kind,
        crate::doc_core::DocBlockKind::Heading { level: 1 }
    ));

    // Shift+Enter soft break inside same block, Enter creates a new block
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods {
            shift: true,
            ..Default::default()
        },
    });
    rt.frame(0.01);
    type_text(&mut rt, "同块软换行");
    assert_eq!(rt.state.editor.active.core.doc.blocks.len(), 1);
    assert!(rt.state.editor.active.core.doc.blocks[0].text.text.contains('\n'));

    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.editor.active.core.doc.blocks.len(), 2);

    // Dual slash trigger with Chinese pause mark '、' + filter opens slash menu and inserts Callout
    type_text(&mut rt, "、");
    type_text(&mut rt, "callout");
    rt.frame(0.02);
    assert!(rt.find("doc-slash-menu").is_some());
    tap(&mut rt, "slash-item-callout");
    rt.frame(0.02);
    assert!(matches!(
        rt.state.editor.active.core.doc.blocks[1].kind,
        crate::doc_core::DocBlockKind::Callout { .. }
    ));

    // Cmd+A twice selects whole document (Title + body), Delete keeps empty document + Undo restores
    command(&mut rt, 'a', false);
    command(&mut rt, 'a', false);
    assert!(rt.state.editor.active.core.selected_text().contains("章节标题"));
    press(&mut rt, Key::Backspace);
    rt.frame(0.02);
    assert_eq!(rt.state.editor.active.core.doc.blocks.len(), 1);
    assert!(rt.state.editor.active.core.doc.blocks[0].text.is_empty());

    command(&mut rt, 'z', false);
    rt.frame(0.02);
    assert_eq!(rt.state.editor.active.core.doc.blocks.len(), 2);
}

#[test]
fn document_mode_escapes_trailing_code_block_on_external_click_and_instant_caret() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let mut rt = runtime(state, (1280., 943.));
    create_same_type(&mut rt);
    rt.frame(0.03);

    // Insert a trailing Code block via slash menu + Tab confirmation
    let bid = rt.state.editor.active.core.doc.blocks[0].id;
    let [bx, by, _, _] = rect(&rt, &format!("doc-blk-{bid}"));
    rt.pointer_down(bx + 20., by + 10.);
    rt.pointer_up(bx + 20., by + 10.);
    rt.frame(0.02);
    type_text(&mut rt, "/");
    type_text(&mut rt, "code");
    rt.frame(0.02);
    assert!(rt.find("doc-slash-menu").is_some());
    assert!(rt.find("slash-item-code").is_some());
    press(&mut rt, Key::Tab);
    rt.frame(0.02);

    assert!(matches!(
        rt.state.editor.active.core.doc.blocks.last().unwrap().kind,
        crate::doc_core::DocBlockKind::Code { .. }
    ));
    type_text(&mut rt, "let x = 1;");
    rt.frame(0.02);

    // Caret moves instantaneously with no glide animation (zero interpolation after key/click)
    let caret_before = rect(&rt, "doc-caret");
    press(&mut rt, Key::Home);
    rt.frame(0.001);
    let caret_after_home = rect(&rt, "doc-caret");
    rt.frame(0.10);
    let caret_settled = rect(&rt, "doc-caret");
    assert!(
        caret_after_home[0] < caret_before[0],
        "Home should jump caret leftward immediately"
    );
    assert!(
        (caret_after_home[0] - caret_settled[0]).abs() < 0.05,
        "Caret must not animate/glide between frames (immediate={}, settled={})",
        caret_after_home[0],
        caret_settled[0]
    );

    // Clicking blank space below the trailing Code block escapes Code and creates a trailing Text block
    let code_id = rt.state.editor.active.core.doc.blocks.last().unwrap().id;
    let [cx, cy, _, ch] = rect(&rt, &format!("doc-blk-{code_id}"));
    let count_before = rt.state.editor.active.core.doc.blocks.len();
    rt.pointer_down(cx + 40., cy + ch + 36.);
    rt.pointer_up(cx + 40., cy + ch + 36.);
    rt.frame(0.02);
    assert_eq!(
        rt.state.editor.active.core.doc.blocks.len(),
        count_before + 1,
        "Clicking below trailing Code block must create a trailing paragraph"
    );
    let tail_id = rt.state.editor.active.core.doc.blocks.last().unwrap().id;
    assert_ne!(tail_id, code_id);
    assert_eq!(rt.state.editor.active.core.sel.head.block, tail_id);

    // Clicking external blank space again reuses the empty trailing paragraph instead of duplicating
    rt.pointer_down(cx - 24., cy + ch + 90.);
    rt.pointer_up(cx - 24., cy + ch + 90.);
    rt.frame(0.02);
    assert_eq!(rt.state.editor.active.core.doc.blocks.len(), count_before + 1);
    type_text(&mut rt, "Escaped below code");
    assert_eq!(
        rt.state.editor.active.core.doc.blocks.last().unwrap().text.text,
        "Escaped below code"
    );

    // Slash empty search renders doc-slash-empty gracefully and Escape dismisses it
    press(&mut rt, Key::Enter);
    type_text(&mut rt, "/");
    type_text(&mut rt, "zzzznotfound");
    rt.frame(0.02);
    assert!(rt.find("doc-slash-empty").is_some());
    press(&mut rt, Key::Escape);
    rt.frame(0.02);
    assert!(rt.state.editor.active.slash.is_none());

    // Markdown hint query `/##` filters directly to h2
    press(&mut rt, Key::Enter);
    type_text(&mut rt, "/");
    type_text(&mut rt, "##");
    rt.frame(0.02);
    assert!(rt.find("slash-item-h2").is_some());
    press(&mut rt, Key::Escape);
    rt.frame(0.02);

    // Cmd+Enter inside Code block exits to a new paragraph directly below it
    let [code_x, code_y, _, _] = rect(&rt, &format!("doc-blk-{code_id}"));
    rt.pointer_down(code_x + 48., code_y + 42.);
    rt.pointer_up(code_x + 48., code_y + 42.);
    rt.frame(0.02);
    assert_eq!(rt.state.editor.active.core.sel.head.block, code_id);
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    });
    rt.frame(0.02);
    assert_ne!(rt.state.editor.active.core.sel.head.block, code_id);
}

#[test]
fn table_text_selection_starts_on_the_first_press() {
    use crate::doc_core::DocBlockKind;
    {
        let zoom = 1.;
        let fixture = Fixture::new();
        let mut state = State::from_root(fixture.0.clone());

            state.create_doc_note("工作", None);

        let mut table = table_data::TableData::default();
        table.rows[0][0] = "``abcdef`` 你好".into();
        table.rows[1][0] = "first word\n第二行".into();
        let block = state.editor.active.core.doc.new_block(DocBlockKind::Table(table), "");
        let id = block.id;
        state.editor.active.core.doc.blocks = vec![block];
        state.editor.active.core.dirty = true;
        crate::doc_editor::sync_to_state(&mut state);
        let mut rt = runtime(state, (1420., 1046.));
        let selected = |rt: &Runtime<State>| {
            let session = &rt.state.editor.active;
            let key = &session.editing_cell.as_ref().unwrap().3;
            session.cell_inputs[key].selected().to_string()
        };
        let [left, top, _, _] = rect(&rt, &format!("doc-cell-{id}-0-0"));
        let x = left + zoom;
        let y = top + 9. * zoom;
        rt.pointer_down(x, y);
        rt.frame(0.016);
        rt.pointer_move(x + 24. * zoom, y);
        rt.frame(0.016);
        rt.pointer_up(x + 24. * zoom, y);
        rt.frame(0.016);
        let dragged = selected(&rt);
        assert!(!dragged.is_empty() && "abcdef".starts_with(&dragged), ": {dragged:?}");
        rt.pointer_down(x + 24. * zoom, y);
        rt.frame(0.016);
        rt.pointer_move(x, y);
        rt.frame(0.016);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        assert_eq!(selected(&rt), dragged);
        let [left, top, _, _] = rect(&rt, &format!("doc-cell-{id}-1-0"));
        let (x, y) = (left + 7. * zoom, top + 9. * zoom);
        for count in 1..=3 {
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.016);
            let expected = ["", "first", "first word\n"][count - 1];
            assert_eq!(selected(&rt), expected, "click {count}, , ");
        }
        type_text(&mut rt, "替换");
        let DocBlockKind::Table(t) = &rt.state.editor.active.core.block(id).unwrap().kind else { panic!() };
        assert_eq!(t.rows[1][0], "替换第二行");
        assert_eq!(t.rows[0][0], "``abcdef`` 你好");
    }
}

#[test]
fn structured_table_multiline_navigation_undo_and_persistence() {
    use crate::doc_core::{DocBlockKind, DocPos};
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    state.create_doc_note("工作", None);
    let block = state
        .editor.active
        .core
        .doc
        .new_block(DocBlockKind::Table(table_data::TableData::default()), "");
    let bid = block.id;
    state.editor.active.core.doc.blocks = vec![block];
    state.editor.active.core.set_head(DocPos::new(bid, 0), false);
    let mut rt = runtime(state, (1280., 943.));
    tap(&mut rt, &format!("doc-cell-box-{bid}-0-0"));
    type_text(&mut rt, "第一行");
    press(&mut rt, Key::Enter);
    type_text(&mut rt, "第二行");
    press(&mut rt, Key::Tab);
    assert!(
        rt.state
            .editor.active
            .editing_cell
            .as_ref()
            .is_some_and(|(_, r, c, _)| (*r, *c) == (0, 1))
    );
    let DocBlockKind::Table(t) = &rt.state.editor.active.core.block(bid).unwrap().kind else {
        panic!()
    };
    assert_eq!(t.rows[0][0], "第一行\n第二行");
    press(&mut rt, Key::Escape);
    rt.update(|s, _| {
        assert!(s.editor.active.core.undo());
        crate::doc_editor::sync_to_state(s);
    });
    let DocBlockKind::Table(t) = &rt.state.editor.active.core.block(bid).unwrap().kind else {
        panic!()
    };
    assert_eq!(t.rows[0][0], "");
    rt.update(|s, tx| crate::doc_tables::begin(s, bid, 2, 2, tx));
    rt.frame(0.02);
    press(&mut rt, Key::Tab);
    let DocBlockKind::Table(t) = &rt.state.editor.active.core.block(bid).unwrap().kind else {
        panic!()
    };
    assert_eq!(t.rows.len(), 4);
    press(&mut rt, Key::Escape);
    rt.update(|s, _| crate::doc_tables::paste(s, bid, 0, 0, "甲\t乙\n丙\t丁"));
    rt.frame(0.02);
    let expected = rt.state.note().unwrap().doc.clone();
    let id = rt.state.current.clone();
    drop(rt);
    let restored = State::from_root(f.0.clone());
    assert_eq!(
        restored.notes.iter().find(|n| n.id == id).unwrap().doc,
        expected
    );
}

#[test]
fn structured_toolbar_alignment_links_and_menu_exclusion() {
    use crate::doc_core::{DocAlign, DocBlockKind, DocPos, DocSel};
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    state.create_doc_note("工作", None);
    let b = state
        .editor.active
        .core
        .doc
        .new_block(DocBlockKind::Text, "选中文字");
    let bid = b.id;
    let len = b.text.text.len();
    state.editor.active.core.doc.blocks = vec![b];
    state.editor.active.core.sel = DocSel {
        anchor: DocPos::new(bid, 0),
        head: DocPos::new(bid, len),
    };
    state.editor.active.focused = true;
    let mut rt = runtime(state, (1280., 943.));
    rt.update(|s, _| s.editor.active.typing = false);
    rt.frame(0.02);
    assert!(rt.find("doc-sel-toolbar").is_some());
    tap(&mut rt, "tb-align");
    tap(&mut rt, "居中对齐");
    assert_eq!(
        rt.state.editor.active.core.block(bid).unwrap().align,
        DocAlign::Center
    );
    rt.update(|s, _| {
        s.editor.active.popover = Some(crate::doc_editor::DocPopover::BlockMenu { block_id: bid })
    });
    rt.frame(0.02);
    assert!(rt.find("doc-block-menu").is_some());
    assert!(rt.find("doc-sel-toolbar").is_none());
    rt.update(|s, _| s.editor.active.popover = None);
    rt.frame(0.02);
    tap(&mut rt, "tb-link");
    type_text(&mut rt, "https://example.com");
    press(&mut rt, Key::Enter);
    assert!(
        rt.state
            .editor.active
            .core
            .block(bid)
            .unwrap()
            .text
            .runs
            .iter()
            .any(|r| r.marks.link.as_deref() == Some("https://example.com"))
    );
}

#[test]
fn structured_table_region_resize_and_undo_at_minimum_window() {
    use crate::doc_core::{DocBlockKind,DocPos};
    let f=Fixture::new();let mut state=State::from_root(f.0.clone());state.choose_mode(WorkspaceMode::Document);state.create_doc_note("工作",None);
    let block=state.editor.active.core.doc.new_block(DocBlockKind::Table(table_data::TableData::default()),"");let bid=block.id;state.editor.active.core.doc.blocks=vec![block];state.editor.active.core.set_head(DocPos::new(bid,0),false);
    let mut rt=runtime(state,(1000.,736.));
    tap(&mut rt,&format!("doc-cell-box-{bid}-0-0"));press(&mut rt,Key::Escape);
    rt.physical_input(rune::PhysicalInput::Modifiers(Mods{shift:true,..Mods::default()}));
    tap(&mut rt,&format!("doc-cell-box-{bid}-2-2"));
    rt.physical_input(rune::PhysicalInput::Modifiers(Mods::default()));
    let sel=rt.state.editor.active.table_selection.unwrap();assert_eq!(sel.anchor,(0,0));assert_eq!(sel.head,(2,2));assert!(rt.state.editor.active.editing_cell.is_none());
    let (x,y)=rt.find(&format!("doc-table-resize-{bid}-0-0")).unwrap();rt.pointer_down(x,y);rt.frame(0.02);rt.pointer_move(x+30.,y);rt.frame(0.02);rt.pointer_up(x+30.,y);rt.frame(0.02);
    let DocBlockKind::Table(t)=&rt.state.editor.active.core.block(bid).unwrap().kind else{panic!()};assert!(t.widths[0]>t.widths[1]);
    rt.update(|s,_|{s.editor.active.core.undo();});rt.frame(0.02);
    let DocBlockKind::Table(t)=&rt.state.editor.active.core.block(bid).unwrap().kind else{panic!()};assert_eq!(t.widths,vec![1.;3]);
    tap(&mut rt,&format!("doc-table-add-col-{bid}"));
    let DocBlockKind::Table(t)=&rt.state.editor.active.core.block(bid).unwrap().kind else{panic!()};assert_eq!(t.cols(),4);
    rt.update(|s,_|crate::doc_tables::paste(s,bid,0,0,"甲\t乙\n丙\t丁"));rt.frame(0.02);
    let DocBlockKind::Table(t) = &rt.state.editor.active.core.block(bid).unwrap().kind else { panic!() };
    assert_eq!(t.rows[0][..2], ["甲", "乙"]);
    assert_eq!(t.rows[1][..2], ["丙", "丁"]);
}

#[test]
fn insert_menu_accepts_chinese_trigger() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let mut doc = runtime(state, (1420., 1046.));
    create_same_type(&mut doc);
    press(&mut doc, Key::Enter);
    type_text(&mut doc, "/");
    let menu_keys = |rt: &Runtime<State>| -> Vec<String> {
        rt.elements().into_iter().filter_map(|e| e.key)
            .filter(|k| k.starts_with("slash-item-")).collect()
    };
    assert_eq!(menu_keys(&doc).len(), 20);
    assert!(menu_keys(&doc).contains(&"slash-item-mermaid".into()));
    assert!(menu_keys(&doc).contains(&"slash-item-math".into()));
    { let rt = &mut doc;
        press(rt, Key::Backspace);
        type_text(rt, "、");
        type_text(rt, "h2");
        assert_eq!(menu_keys(rt), vec!["slash-item-h2"], "mode={:?}", rt.state.mode);
        press(rt, Key::Enter);
        type_text(rt, "同一个二级标题");
    }
    assert!(matches!(doc.state.editor.active.core.doc.blocks[0].kind, crate::doc_core::DocBlockKind::Heading { level: 2 }));
}

#[test]
fn pane_dividers_resize_clamp_and_persist_in_both_modes() {
    use crate::panes::{pane_widths, document_width, Boundary};
    let f = Fixture::new();
    let mut rt = runtime(f.three_columns(), (1280., 943.));
    rt.frame(1.);
    let before = pane_widths(&rt.state, 1280.);
    let (x, y) = rt.find("split-notes").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.01);
    assert_eq!(rt.state.pane_hover, Some(Boundary::Notes));
    assert_eq!(before[0], crate::navigation::RAIL_WIDTH);
    assert!(rt.find("split-folders").is_none(), "the compact rail has a fixed width");
    drag_key(&mut rt, "split-notes", 60., 0.);
    assert!((pane_widths(&rt.state, 1280.)[1] - before[1] - 60.).abs() < 0.1);
    drag_key(&mut rt, "split-notes", 800., 0.);
    let widths = pane_widths(&rt.state, 1000.);
    assert!(1000. - widths[0] - widths[1] >= 379.99, "{widths:?}");
    rt.update(|s, _| { s.choose_mode(WorkspaceMode::Document); s.pane_widths.documents = None; });
    rt.frame(1.);
    let before = document_width(&rt.state, 1280.);
    drag_key(&mut rt, "split-documents", 70., 0.);
    assert!((document_width(&rt.state, 1280.) - before - 70.).abs() < 0.1);
    assert!(rt.state.pane_resize.is_none());
    let reopened = State::from_root(f.0.clone());
    assert_eq!(reopened.pane_widths, rt.state.pane_widths);
    let saved = rt.state.pane_widths;
    let (x, y) = rt.find("split-documents").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x - 45., y);
    rt.frame(0.01);
    press(&mut rt, Key::Escape);
    rt.frame(0.01);
    assert_eq!(rt.state.pane_widths, saved, "cancelled resize restores the original width");
    rt.frame(1.);
    tap(&mut rt, "split-documents");
    tap(&mut rt, "split-documents");
    assert_eq!(rt.state.pane_widths.documents, None, "double click restores adaptive width");
    rt.update(|_, tx| tx.focus("split-documents", false));
    let before = document_width(&rt.state, 1280.);
    press(&mut rt, Key::Right);
    assert!((document_width(&rt.state, 1280.) - before - 16.).abs() < 0.1);
}

#[test]
fn document_selection_plate_targets_notes_and_folders() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let first = state.create_doc_note("工作", None);
    let second = state.create_doc_note("工作", None);
    state.select_note(&second);
    let mut rt = runtime(state, (1280., 943.));
    rt.frame(1.);
    tap(&mut rt, &format!("note-{first}"));
    rt.frame(0.001);
    assert_navigation_selected(&rt, &format!("note-{first}"));
    rt.frame(0.8);
    assert_navigation_selected(&rt, &format!("note-{first}"));
    rt.set_system_reduced_motion(true);
    tap(&mut rt, "book-1");
    assert!(crate::page_tree::children_of(&rt.state, &rt.state.book, None).is_empty());
    assert!(rt.find("editor-new-page").is_some());
    assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("empty-folder")));
    tap(&mut rt, "book-5");
    assert_navigation_selected(&rt, "book-5");
    let book = rt.state.book.clone();
    assert!(rt.state.note().is_none_or(|n| n.notebook == book));
    let new_id = rt.state.create_doc_note(&book, None);
    assert_eq!(rt.state.nav_focus, Some(format!("note:{new_id}")));
}

#[test]
fn navigation_mouse_release_switches_selection_across_separate_frames() {
    for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        state.choose_mode(mode);
        let note_target = if mode == WorkspaceMode::Document {
            let id = state.create_doc_note("工作", None);
            state.select_book("工作");
            format!("note-{id}")
        } else {
            "note-sample-4".to_owned()
        };
        let mut rt = runtime(state, (1280., 943.));
        for target in [note_target, "book-5".to_owned()] {
            rt.frame(1.);
            let (x, y) = rt.find(&target).unwrap();
            rt.pointer_move(x, y);
            rt.frame(0.02);
            rt.pointer_down(x, y);
            rt.frame(0.02);
            rt.frame(0.10);
            // Real clicks can include a tiny pointer move in the release frame.
            rt.pointer_move(x + 1., y + 1.);
            rt.pointer_up(x + 1., y + 1.);
            rt.frame(0.016);
            assert_navigation_selected(&rt, &target);
            rt.frame(0.06);
            assert_navigation_selected(&rt, &target);
            rt.frame(0.8);
            assert_navigation_selected(&rt, &target);
        }
    }
}

#[test]
fn settings_cards_fit_compact_and_wide_windows() {
    for (w, h) in [(640., 600.), (800., 600.), (1000., 736.), (1280., 943.)] {
        let f = Fixture::new();
        let mut rt = runtime(State::from_root(f.0.clone()), (w, h));
        tap(&mut rt, "settings");
        let content = rect(&rt, "settings-content");
        let rail = rect(&rt, "settings-rail");
        for key in ["look-mode-auto", "language-select", "sidebar-grain"] {
            let r = rect(&rt, key);
            assert!(r[0] >= content[0] - 1. && r[0] + r[2] <= content[0] + content[2] + 1., "{key} overflows at {w}");
            assert!(r[0] >= rail[2] && r[0] + r[2] < w);
        }
        tap(&mut rt, "settings-tab-trash");
        assert!(rt.find("trash-empty").is_some());
    }
}

#[test]
fn shared_navigation_search_nested_pages_and_moves_work_in_both_modes() {
    for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
        let f = Fixture::new();
        let mut state = f.three_columns(); state.choose_mode(mode);
        let mut rt = runtime(state, (1000., 736.));
        create_same_type(&mut rt); type_text(&mut rt, "导航审查父页面"); press(&mut rt, Key::Enter);
        let parent = rt.state.current.clone();
        tap(&mut rt, &format!("page-more-{parent}"));
        rt.frame(0.02);
        assert!(rt.find("page-menu-popover").is_some());
        tap(&mut rt, "page-opt-new-child"); rt.frame(0.02);
        choose_new_page(&mut rt, mode);
        type_text(&mut rt, "导航审查子页面"); press(&mut rt, Key::Enter);
        let child = rt.state.current.clone();
        assert_eq!(rt.state.note().unwrap().parent_id.as_deref(), Some(parent.as_str()));
        assert!(rect(&rt, &format!("note-{child}"))[0] > rect(&rt, &format!("note-{parent}"))[0]);
        tap(&mut rt, &format!("tree-toggle-{parent}")); rt.frame(1.);
        assert!(rt.find(&format!("note-{child}")).is_none());
        tap(&mut rt, &format!("tree-toggle-{parent}"));
        command(&mut rt, 'k', false); type_text(&mut rt, "导航审查子页面");
        assert!(rt.find(&format!("search-result-{child}")).is_some());
        press(&mut rt, Key::Escape); assert!(!rt.state.search_open); assert!(rt.state.query.text.is_empty());
        tap(&mut rt, &format!("page-more-{parent}"));
        rt.frame(0.02);
        assert!(rt.find("page-menu-popover").is_some());
        assert!(rt.find("page-opt-promote").is_none());
        press(&mut rt, Key::Escape); rt.frame(0.05);
        assert!(rt.find("page-menu-popover").is_none());
        let [x, y, w, h] = rect(&rt, &format!("note-{parent}"));
        let [bx, by, bw, bh] = rect(&rt, "book-3");
        rt.pointer_down(x + w / 2., y + h / 2.);
        rt.pointer_move(bx + bw / 2., by + bh / 2.); rt.frame(0.02);
        assert!(matches!(&rt.state.nav_drag, Some(crate::model::NavDrag::Note {
            drop_into_book: Some(target), valid_drop: true, .. }) if target == "学习"));
        rt.pointer_up(bx + bw / 2., by + bh / 2.); rt.frame(0.02);
        assert!(rt.state.notes.iter().filter(|n| n.id == parent || n.id == child).all(|n| n.notebook == "学习"));
        let fmt = rt.state.active_format();
        assert!(rt.state.notes.iter().filter(|n| n.id == parent || n.id == child).all(|n| n.format == fmt));
        tap(&mut rt, "book-3");
        assert!(rt.find(&format!("note-{parent}")).is_some());
        assert_eq!(rect(&rt, "sidebar")[2], crate::navigation::RAIL_WIDTH);
    }
}
#[test]
fn page_reordering_does_not_count_pages_from_the_other_mode() {
    let f = Fixture::new(); let mut state = State::from_root(f.0.clone());
    let whiteboard_ids: Vec<_> = state.notes.iter().map(|n| n.id.clone()).collect();
    state.choose_mode(WorkspaceMode::Document);
    let a = state.create_doc_note("工作", None); let b = state.create_doc_note("工作", None);
    assert!(state.reorder_note(&a, "工作", None, 0));
    let docs: Vec<_> = crate::page_tree::children_of(&state, "工作", None).iter().map(|n| n.id.clone()).collect();
    assert!(docs.iter().position(|id| id == &a) < docs.iter().position(|id| id == &b));
    let after: Vec<_> = state.notes.iter().filter(|n| n.format == crate::doc_core::NoteFormat::Whiteboard).map(|n| n.id.clone()).collect();
    assert_eq!(whiteboard_ids, after);
}

#[test]
fn navigation_header_remains_usable_in_a_narrow_whiteboard() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.book_names.insert("工作".into(), "非常长的工作笔记本名称".repeat(8));
    state.note_mut().unwrap().title = "非常长的页面标题".repeat(20);
    let mut rt = runtime(state, (860., 660.));
    for collapsed in [false, true] {
        rt.update(|s, _| s.sidebar_collapsed = collapsed);
        rt.frame(1.);
        for key in ["toggle-sidebar", "board-more"] {
            let [hx, hy, hw, hh] = rect(&rt, if key == "toggle-sidebar" && !collapsed { "pages-header" } else { "editor-toolbar" });
            let [x, y, w, h] = rect(&rt, key);
            assert!(x >= hx && x + w <= hx + hw + 1. && y >= hy && y + h <= hy + hh + 1., "{key} must stay in its toolbar");
        }
    }
}

#[test]
fn language_switch_is_persistent_and_preserves_user_content() {
    use crate::i18n::Language;
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.book_names.insert("工作".into(), "正式工作".into());
    state.store.set_preference("book-name/工作", "正式工作").unwrap();
    let mut rt = runtime(state, (1000., 736.));
    tap(&mut rt, "settings");
    rt.state.save();
    let before = rt.state.notes.clone();
    rt.update(|_,tx|tx.scroll_into_view("language-select")); rt.frame(1.); tap(&mut rt, "language-select"); rt.resolve_popup(Some("en")).unwrap(); rt.frame(0.02);
    assert_eq!(rt.state.language, Language::English);
    assert_eq!(rt.state.book_name("工作"), "正式工作");
    assert_eq!(rt.state.book_name("产品"), "Product");
    assert_eq!(rt.state.tr("设置"), "Settings");
    assert_eq!(rt.state.notes, before);
    for section in ["shortcuts", "data", "trash", "appearance"] {
        tap(&mut rt, &format!("settings-tab-{section}"));
    }
    drop(rt);
    let restored = State::from_root(f.0.clone());
    assert_eq!(restored.language, Language::English);
    assert_eq!(restored.notes, before);
    let mut rt = runtime(restored, (1000., 736.));
    tap(&mut rt, "settings");
    rt.update(|_,tx|tx.scroll_into_view("language-select")); rt.frame(1.); tap(&mut rt, "language-select"); rt.resolve_popup(Some("zh-CN")).unwrap(); rt.frame(0.02);
    assert_eq!(rt.state.language, Language::Chinese);
    assert_eq!(rt.state.book_name("产品"), "产品");
    assert_eq!(rt.state.book_name("工作"), "正式工作");
    assert_eq!(rt.state.notes, before);
}

#[test]
fn english_navigation_search_and_new_pages_work_in_both_modes() {
    use crate::i18n::Language;
    for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        state.choose_mode(mode);
        state.set_language(Language::English);
        let mut rt = runtime(state, (860., 660.));
        let [x, y, w, h] = rect(&rt, "open-search");
        let toolbar = rect(&rt, "pages-header");
        assert!(x >= toolbar[0] && x + w <= toolbar[0] + toolbar[2]);
        assert!(y >= toolbar[1] && y + h <= toolbar[1] + toolbar[3] && h >= 28.);
        tap(&mut rt, "open-search");
        assert!(rt.state.search_open && rt.find("search-field").is_some());
        press(&mut rt, Key::Escape);
        create_same_type(&mut rt);
        assert_eq!(rt.state.note().unwrap().title, if mode == WorkspaceMode::Whiteboard { "Untitled note" } else { "Untitled document" });
        for cmd in crate::insert_menu::SLASH_CMDS {
            assert!(!Language::English.text(cmd.label).is_empty());
            assert!(!Language::English.text(cmd.desc).is_empty());
        }
        let menu = crate::insert_menu::filtered("Numbered list");
        assert!(menu.iter().any(|c| c.id == "ordered"));
        tap(&mut rt, "toggle-sidebar");
        command(&mut rt, 'k', false);
        assert!(rt.state.sidebar_collapsed && rt.state.search_open);
    }
}

#[test]
fn structured_rename_updates_markdown_title_and_file_path() {
    let f=Fixture::new();let mut state=State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);state.new_note();
    let id=state.current.clone();state.begin_rename(RenameTarget::Note(id.clone()));
    state.name_input=TextEdit::new("Renamed 中文");state.end_rename(true);
    assert!(!state.document_save_failed,"{:?}",state.message);
    let note=state.store.load_note(&id).unwrap();
    assert_eq!(note.title,"Renamed 中文");assert_eq!(note.doc.unwrap().title.text,"Renamed 中文");
    let index:serde_json::Value=serde_json::from_slice(&std::fs::read(f.0.join(".echo/index.json")).unwrap()).unwrap();
    let entry=index["entries"].as_array().unwrap().iter().find(|e|e["id"]==id).unwrap();
    assert!(entry["path"].as_str().unwrap().contains("Renamed 中文"));
}

#[test]
fn stacked_navigation_keeps_the_editor_and_remembers_each_layout_width() {
    for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
        let f = Fixture::new();
        let mut state = f.three_columns();
        state.choose_mode(mode);
        state.pane_widths.documents = Some(420.);
        let current = state.current.clone();
        let mut rt = runtime(state, (860., 660.));
        tap(&mut rt, "toggle-layout");
        rt.frame(1.);
        assert!(rt.state.pane_widths.stacked);
        assert_eq!(rt.state.current, current);
        let first = rect(&rt, "book-0");
        let second = rect(&rt, "book-1");
        assert_eq!(first[0], second[0]);
        assert_eq!(second[1] - first[1], crate::navigation::PAGE_ROW_PITCH);
        let spaces = rect(&rt, "notebook-scroll");
        let notes = rect(&rt, "note-list");
        assert_eq!(first[2], spaces[2]);
        assert!(spaces[1] + spaces[3] < notes[1]);
        assert_eq!(notes[2], rect(&rt, "editor-surface")[0]);
        assert_eq!(rect(&rt, "book-icon-0")[0], rect(&rt, &format!("page-marker-{current}"))[0]);
        let split = if mode == WorkspaceMode::Whiteboard { "split-notes" } else { "split-documents" };
        drag_key(&mut rt, split, 40., 0.);
        assert_eq!(rect(&rt, "editor-surface")[0], notes[2] + 40.);
        tap(&mut rt, "toggle-layout");
        rt.frame(1.);
        assert_eq!(rect(&rt, "editor-surface")[0], 420.);
        tap(&mut rt, "toggle-layout");
        rt.frame(1.);
        assert_eq!(rect(&rt, "editor-surface")[0], notes[2] + 40.);
        assert_eq!(State::from_root(f.0.clone()).pane_widths, rt.state.pane_widths);
        tap(&mut rt, "toggle-sidebar");
        rt.frame(1.);
        assert_eq!(rect(&rt, "editor-surface")[0], 0.);
        tap(&mut rt, "toggle-sidebar");
        rt.frame(1.);
        tap(&mut rt, "book-1");
        rt.frame(1.);
        assert_navigation_selected(&rt, "book-1");
        tap(&mut rt, "sidebar-new-note");
        assert_eq!(rt.state.library_dialogs.new_page.as_ref().unwrap().book, rt.state.book_order[1]);
    }
}

#[test]
fn sidebar_folder_colour_follows_the_space_through_rename_and_drag() {
    // A colour SVG has its own image in Rune's atlas. Compare the same image throughout the drag.
    let image = |rt: &Runtime<State>, key: &str| {
        let bounds = rect(rt, key);
        assert_eq!(&bounds[2..], &[18., 18.]);
        let icon = rt.instances.iter().find(|i| i.params[1] == rune::render::KIND_IMAGE && i.rect == bounds)
            .unwrap_or_else(|| panic!("missing colour icon for {key}"));
        (icon.params[0], icon.uv)
    };
    for mode in [crate::material::LookMode::Light, crate::material::LookMode::Dark] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        state.sidebar_material.mode = mode;
        let mut rt = runtime(state, (1280., 943.));
        rt.frame(1.);
        let icons: Vec<_> = (0..6).map(|i| image(&rt, &format!("book-icon-{i}"))).collect();
        for (i, icon) in icons.iter().enumerate() {
            assert!(!icons[..i].contains(icon));
        }
        rt.update(|s, tx| {
            s.begin_rename(RenameTarget::Book(0));
            s.name_input = rune::TextEdit::new("项目");
            s.end_rename(true);
            tx.instant();
        });
        rt.frame(0.1);
        assert_eq!(rt.state.book_name(rt.state.book_at(0)), "项目");
        assert_eq!(image(&rt, "book-icon-0"), icons[0]);
        let (x, y) = rt.find("book-0").unwrap();
        let target_y = y + crate::navigation::PAGE_ROW_PITCH + 8.;
        rt.pointer_down(x, y);
        rt.frame(0.01);
        rt.pointer_move(x, target_y);
        rt.frame(0.02);
        assert_eq!(image(&rt, "drag-space-icon"), icons[0]);
        rt.pointer_up(x, target_y);
        rt.frame(0.5);
        assert_eq!(image(&rt, "book-icon-1"), icons[0]);
        assert_eq!(image(&rt, "book-icon-0"), icons[1]);
    }
}

#[test]
fn stacked_navigation_scrolls_folders_separately_and_accepts_drops() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.pane_widths.stacked = true;
    state.sidebar_material.mode = crate::material::LookMode::Dark;
    for i in 0..21 { state.book_order.push(format!("book-extra-{i}")); }
    let last = format!("book-{}", state.book_order.len() - 1);
    let mut rt = runtime(state, (800., 600.));
    let notes = rect(&rt, "notes-scroll");
    let footer = rect(&rt, "settings");
    let first = rt.state.book_at(0).to_owned();
    drag_key(&mut rt, "book-0", 0., crate::navigation::PAGE_ROW_PITCH + 8.);
    assert_eq!(rt.state.book_at(1), first);
    rt.update(|_, tx| tx.scroll_into_view(&last));
    rt.frame(1.);
    rt.frame(0.02);
    assert_eq!(rect(&rt, "notes-scroll"), notes);
    assert_eq!(rect(&rt, "settings"), footer);
    let [x, y, w, h] = rect(&rt, &last);
    assert!(y + h <= notes[1]);
    let id = rt.state.current.clone();
    let [nx, ny, nw, nh] = rect(&rt, &format!("note-{id}"));
    rt.pointer_down(nx + nw / 2., ny + nh / 2.);
    rt.pointer_move(x + w / 2., y + h / 2.);
    rt.frame(0.02);
    rt.pointer_up(x + w / 2., y + h / 2.);
    rt.frame(0.02);
    assert_eq!(rt.state.notes.iter().find(|n| n.id == id).unwrap().notebook, "book-extra-20");
    tap(&mut rt, "new-notebook");
    assert!(rt.state.library_dialogs.new_book_open);
}

#[test]
fn unified_sidebar_places_labels_next_to_icons_and_notes_in_the_second_column() {
    for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
        for width in [860., 1280.] {
            let f = Fixture::new();
            let mut state = f.three_columns();
            state.choose_mode(mode);
            let current = state.current.clone();
            let other = state.book_order[1].clone();
            let expected = state.create_doc_note(&other, None);
            state.select_note(&current);
            state.book_names.insert("工作".into(), "一个很长的空间名称".repeat(10));
            let mut rt = runtime(state, (width, 736.));
            let space = rect(&rt, "book-0");
            let icon = rect(&rt, "book-icon-0");
            let name = rect(&rt, "book-label-0");
            assert_eq!(space[3], 30.);
            assert_eq!(rect(&rt, "book-1")[1] - space[1], 31.);
            assert_eq!(&icon[2..], &[18., 18.]);
            assert_eq!(name[0] - icon[0] - icon[2], 10.);
            let selection = crate::ui::nav_selection(&rt.state);
            assert!(selection.luminance() > 0.9 && selection.a > 0. && selection.a < 1.);
            let list = rect(&rt, "note-list");
            let center = |r: [f32; 4]| r[1] + r[3] * 0.5;
            assert!((center(icon) - center(name)).abs() < 1.);
            assert!(icon[0] + icon[2] < name[0]);
            assert!(name[0] + name[2] <= space[0] + space[2]);
            assert!(space[0] + space[2] < list[0]);
            assert_eq!(list[0] + list[2], rect(&rt, "editor-surface")[0]);
            assert!(list[2] >= 192.);
            assert!(rt.state.book_order.len() > 1);
            tap(&mut rt, "book-1");
            rt.frame(1.);
            assert_eq!(rt.state.book, rt.state.book_order[1]);
            assert_navigation_selected(&rt, "book-1");
            assert!(rt.state.notes.iter().any(|n| n.id == rt.state.current && n.notebook == other));
            let note = rect(&rt, &format!("note-{expected}"));
            assert!(note[0] >= list[0] && note[0] + note[2] <= list[0] + list[2]);
            assert_eq!(rect(&rt, &format!("note-{}", rt.state.current))[1], space[1]);
        }
    }
}

#[test]
fn editor_reaches_window_edges_and_reserves_navigation_traffic_lights() {
    for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
        for dark in [false, true] {
            for width in [860., 1280.] {
                let f = Fixture::new();
                let mut state = f.three_columns();
                state.choose_mode(mode);
                state.sidebar_material.mode = if dark { crate::material::LookMode::Dark } else { crate::material::LookMode::Light };
                let mut rt = runtime(state, (width, 660.));
                for collapsed in [false, true] {
                    rt.update(|s,_|s.sidebar_collapsed=collapsed); rt.frame(1.);
                    let toggle = rect(&rt, "toggle-sidebar");
                    let toolbar = rect(&rt, "editor-toolbar");
                    let pane = rect(&rt, "editor-surface");
                    let body = rect(&rt, if mode == WorkspaceMode::Whiteboard { "whiteboard" } else { "document-pane" });
                    assert_eq!(pane[1], 0.);
                    assert_eq!(pane[0] + pane[2], width);
                    assert_eq!(pane[3], 660.);
                    assert_eq!(body[1], crate::ui::editor_content_top(&rt.state));
                    assert_eq!(body[0] + body[2], width);
                    assert_eq!(body[1] + body[3], 660.);
                    assert_eq!(toolbar[1], 0.);
                    let search = rect(&rt, "open-search");
                    let more = rect(&rt, if mode == WorkspaceMode::Whiteboard { "board-more" } else { "doc-more" });
                    let native = rune::Chrome { traffic_lights: Some((14., crate::ui::TRAFFIC_LIGHT_Y)), ..Default::default() }.traffic_light_rects().unwrap()[0];
                    let center = native[1] + native[3] / 2.;
                    let space = rect(&rt, "breadcrumb-space");
                    let page = rect(&rt, "breadcrumb-page");
                    let import = rect(&rt, "editor-import-markdown");
                    let create = rect(&rt, "editor-new-page");
                    for r in [toggle, search, space, page, import, create, more] {
                        assert!((r[1] + r[3] / 2. - center).abs() < 0.1, "chrome must align with native lights: {r:?}");
                        assert!(r[1] + r[3] <= crate::ui::CHROME_HEIGHT);
                    }
                    assert!(search[0] + search[2] < more[0]);
                    assert!(more[0] >= pane[0] && more[0] + more[2] <= pane[0] + pane[2]);
                    if collapsed {
                        assert!(toggle[0] + toggle[2] < search[0]);
                    } else {
                        assert!(search[0] + search[2] < toggle[0]);
                        assert!(toggle[0] + toggle[2] < pane[0]);
                        assert_eq!(rect(&rt, "editor-viewport")[1], 44.);
                    }
                    if collapsed {
                        assert_eq!(pane[0], 0.);
                        assert!(toggle[0] >= crate::platform::CHROME_LEADING);
                    } else {
                        let header = rect(&rt, "pages-header");
                        assert_eq!(header[1] + header[3] / 2., center);
                        assert_eq!(rect(&rt, "book-0")[1], crate::ui::CHROME_HEIGHT + 6.);
                        assert!(rt.find("new-note").is_none());
                        assert!(rt.find("editor-new-page").is_some());
                    }
                    for key in ["editor-column", "editor-toolbar", "note-list", "sidebar"] {
                        assert_eq!(rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().fill.a, 0.);
                    }
                    assert!(space[0] > search[0] + search[2]);
                    assert!(space[0] + space[2] < page[0]);
                    assert!(page[0] + page[2] < import[0]);
                    assert!(rt.find("arrange-blocks").is_none());
                }
            }
        }
    }
}

#[test]
fn editor_breadcrumbs_reveal_the_current_space_and_page_without_switching_notes() {
    for stacked in [false, true] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        state.pane_widths.stacked = stacked;
        let book = state.book.clone();
        let parent = state.current.clone();
        let child = state.create_doc_note(&book, Some(parent.clone()));
        state.tree_expanded.remove(&parent);
        state.sidebar_collapsed = true;
        state.book_names.insert(book, "长空间名".repeat(40));
        state.note_mut().unwrap().title = "长文件名".repeat(60);
        let mut rt = runtime(state, (800., 600.));
        tap(&mut rt, "breadcrumb-space");
        rt.frame(1.);
        assert!(!rt.state.sidebar_collapsed);
        assert_eq!(rt.state.current, child);
        let page = rect(&rt, "breadcrumb-page");
        assert!(page[2] > 40. && page[0] + page[2] < rect(&rt, "editor-import-markdown")[0]);
        assert!(rt.find(&format!("note-{child}")).is_none());
        tap(&mut rt, "breadcrumb-page");
        rt.frame(1.);
        assert!(rt.state.tree_expanded.contains(&parent));
        assert!(rt.find(&format!("note-{child}")).is_some());
        assert_eq!(rt.state.current, child);
    }
}

#[test]
fn navigation_settings_and_collapse_preserve_content_edge_and_actions() {
    for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
        for width in [860., 1280.] {
            let f = Fixture::new();
            let mut state = State::from_root(f.0.clone());
            state.choose_mode(mode);
            state.language = crate::i18n::Language::English;
            let mut rt = runtime(state, (width, 760.));
            let pane_key = "editor-surface";
            let before = rect(&rt, pane_key);
            let toggle = rect(&rt, "toggle-sidebar");
            assert!(toggle[0] >= crate::navigation::RAIL_WIDTH && toggle[0] + toggle[2] < before[0]);
            assert!(toggle[2] >= 28. && toggle[3] >= 28.);
            tap(&mut rt, "settings");
            let settings = rect(&rt, "settings-body");
            assert_eq!(settings, before, "settings must fill the same area as the editor");
            tap(&mut rt, "settings-back");
            assert_eq!(rect(&rt, pane_key), before);
            tap(&mut rt, "toggle-sidebar");
            assert!(rt.state.sidebar_collapsed);
            rt.frame(1.);
            let restore = rect(&rt, "toggle-sidebar");
            let toolbar = rect(&rt, "editor-toolbar");
            assert!(restore[0] >= crate::platform::CHROME_LEADING && restore[1] + restore[3] <= toolbar[1] + toolbar[3]);
            tap(&mut rt, "toggle-sidebar");
            assert!(!rt.state.sidebar_collapsed);
            rt.frame(1.);
            assert_eq!(rect(&rt, pane_key), before);
            tap(&mut rt, "open-search");
            assert!(rt.find("search-field").is_some());
        }
    }
}

#[test]
fn legacy_material_keeps_mode_and_texture_preferences_without_changing_spaces() {
    let f = Fixture::new();
    let state = State::from_root(f.0.clone());
    let order = state.book_order.clone();
    state.store.set_preference("notebook_icon_style", "journal").unwrap();
    state.store.set_preference("sidebar_material_light",
        r#"{"transparency":29,"grain":5,"mode":"Dark","colors":[{"hue":211,"saturation":58}]}"#).unwrap();
    drop(state);
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    let notes = rt.state.notes.clone();
    assert!(rt.state.theme().is_dark());
    assert_eq!(rt.state.sidebar_material.tint(false), crate::ui::c(0x1f2022));
    tap(&mut rt, "settings");
    for key in ["notebook-style-select", "look-open", "material-gallery", "look-color-field"] {
        assert!(rt.find(key).is_none());
    }
    tap(&mut rt, "look-mode-light");
    assert_eq!(rt.state.sidebar_material.tint(false), crate::ui::c(0xfffeff));
    press(&mut rt, Key::Escape);
    assert!(rt.state.settings.is_none());
    drop(rt);
    let restored = State::from_root(f.0.clone());
    assert!(!restored.store.preference("sidebar_material_light").unwrap().contains("transparency"));
    assert_eq!(restored.sidebar_material.grain, 5);
    assert_eq!(restored.sidebar_material.palette, crate::material::SidebarPalette::Apricot);
    assert!(!restored.theme().is_dark());
    assert_eq!(restored.notes, notes);
    assert_eq!(restored.book_order, order);
}

#[test]
fn restored_document_outline_can_draw_before_the_gpu() {
    let library = tempfile::tempdir().unwrap();
    let mut state = State::from_root(library.path().to_owned());
    state.toggle_document_outline();
    drop(state);
    assert_cpu_first_frame(State::from_root(library.path().to_owned()), true);
}

#[cfg(target_os = "windows")]
#[test]
fn windows_welcome_frame_with_saved_grain_can_draw_before_the_gpu() {
    let library = tempfile::tempdir().unwrap();
    let mut state = State::from_root(library.path().to_owned());
    state.sidebar_material.grain = 65;
    assert_cpu_first_frame(state, false);
}

fn assert_cpu_first_frame(state: State, outline_open: bool) {
    let size = (1280., 943.);
    let spec = rune::AppSpec::new("Echo", size, State::new, crate::ui::view);
    let mut rt = rune::App::new(spec)
        .init(move || state)
        .chrome(crate::platform::chrome())
        .window_options(crate::platform::window_options())
        .titlebar(rune::Titlebar::new(crate::ui::CHROME_HEIGHT))
        .headless_runtime(size, Env::new(false, 1.));
    rt.set_font_smoothing(crate::platform::FONT_SMOOTHING);
    rt.frame(0.);
    assert!(rt.find("nav-back").is_some());
    assert_eq!(rt.find("doc-outline-pane").is_some(), outline_open);
    assert!(!rt.instances.is_empty());
    let needs_gpu = rune::render::cpu_boot::Scene::new(
        &rt.instances, &rt.text.atlas, &rt.images, (1280, 943), rt.clear_color(),
    )
    .srgb_blend(rt.srgb_blend())
    .native_surfaces(!rt.surfaces.is_empty())
    .compositor(true)
    .font_smoothing(rt.font_smoothing())
    .needs_gpu();
    assert_eq!(needs_gpu, None, "the welcome page must be drawable before GPU initialization");
}

#[test]
fn legacy_transparency_does_not_override_window_material() {
    let old = r#"{"transparency":75,"grain":3,"glass":true}"#;
    let material: crate::material::Settings = serde_json::from_str(old).unwrap();
    assert_eq!(material.grain, 3);
    assert_eq!(material.coating_opacity(false), 0.38);
    assert_eq!(material.sheet_opacity(false), 0.75);
    let saved = serde_json::to_value(&material).unwrap();
    assert!(saved.get("glass").is_none() && saved.get("transparency").is_none());
    assert_eq!(crate::platform::window_options().transparent, cfg!(target_os = "macos"));
}

fn assert_dark_surfaces(rt: &Runtime<State>) {
    for e in rt.elements() {
        if e.fill.a > 0.85 && e.rect[2] > 100. && e.rect[3] > 32. {
            let l = 0.2126 * e.fill.r + 0.7152 * e.fill.g + 0.0722 * e.fill.b;
            assert!(l < 0.25, "bright surface in dark mode: {:?} {}", e.key, e.path);
        }
    }
}

#[test]
fn appearance_follows_system_and_explicit_modes_override_it() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    rt.update(|s, _| s.set_look_mode(crate::material::LookMode::Auto));
    rt.set_system_dark(true); rt.frame(0.1);
    assert_eq!(rt.state.theme(), Theme::Dark);
    assert_dark_surfaces(&rt);
    rt.set_system_dark(false); rt.frame(0.1);
    assert_eq!(rt.state.theme(), Theme::Light);
    rt.update(|s, _| s.set_look_mode(crate::material::LookMode::Dark)); rt.frame(0.1);
    assert_eq!(rt.state.theme(), Theme::Dark);
    rt.update(|s, _| s.set_look_mode(crate::material::LookMode::Light));
    rt.set_system_dark(true); rt.frame(0.1);
    assert_eq!(rt.state.theme(), Theme::Light);
}

#[test]
fn dark_document_formatting_and_popovers_keep_contrast() {
    use crate::doc_core::{DocBlockKind, DocPos, DocSel};
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    state.create_doc_note("工作", None);
    let b=state.editor.active.core.doc.new_block(DocBlockKind::Text, "选中文字");
    let bid=b.id; let len=b.text.text.len();
    state.editor.active.core.doc.blocks=vec![b];
    state.editor.active.core.sel=DocSel {anchor:DocPos::new(bid,0),head:DocPos::new(bid,len)};
    state.editor.active.focused=true;
    state.set_look_mode(crate::material::LookMode::Dark);
    let mut rt=runtime(state,(1280.,943.));
    rt.update(|s,_|s.editor.active.typing=false); rt.frame(0.1);
    assert!(rt.find("doc-sel-toolbar").is_some());
    assert_dark_surfaces(&rt);
    rt.update(|s,_|s.editor.active.popover=Some(crate::doc_editor::DocPopover::BlockMenu{block_id:bid}));
    rt.frame(0.1); assert_dark_surfaces(&rt);
    for name in ["gray","red","orange","yellow","green","blue","purple"] {
        let fg=crate::ui::c(crate::editor_palette::text_color_hex(name,Theme::Dark).unwrap());
        let bg=crate::ui::c(crate::editor_palette::bg_color_hex(name,Theme::Dark).unwrap());
        let lum=|c:rune::Color|0.2126*c.r+0.7152*c.g+0.0722*c.b;
        assert!((lum(fg)+0.05)/(lum(bg)+0.05)>4.5,"low contrast for {name}");
    }
}

#[test]
fn custom_notebook_dialog_validates_and_persists_empty_books_and_pages() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    let count = rt.state.notes.len();
    tap(&mut rt, "new-notebook");
    press(&mut rt, Key::Enter);
    assert!(rt.state.library_dialogs.error.is_some());
    type_text(&mut rt, "工作");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.book_order.len(), 6);
    assert!(rt.state.library_dialogs.error.is_some());
    press(&mut rt, Key::Escape);
    assert!(!rt.state.library_dialogs.new_book_open);
    tap(&mut rt, "new-notebook");
    type_text(&mut rt, "研究计划");
    press(&mut rt, Key::Enter);
    assert!(!rt.state.library_dialogs.new_book_open);
    let book = rt.state.book.clone();
    assert_eq!(rt.state.book_name(&book), "研究计划");
    assert_eq!(rt.state.book_order.len(), 7);
    assert_eq!(rt.state.notes.len(), count, "creating a notebook must not create an empty note");
    drop(rt);
    let mut state = State::from_root(f.0.clone());
    assert_eq!(state.book, book);
    assert!(state.current.is_empty());
    assert_eq!(state.book_name(&book), "研究计划");
    assert!(state.move_book(6, 0));
    let id = state.create_doc_note(&book, None);
    state.save();
    drop(state);
    let restored = State::from_root(f.0.clone());
    assert_eq!(restored.book_order[0], book);
    assert_eq!(restored.book_name(&book), "研究计划");
    assert!(restored.notes.iter().any(|note| note.id == id && note.notebook == book));
}

#[test]
fn search_dialog_keyboard_opens_cross_mode_results_without_expanding_sidebar() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    let whiteboard = state.current.clone();
    state.note_mut().unwrap().title = "跨模式索引 Whiteboard".into();
    state.choose_mode(WorkspaceMode::Document);
    let doc = state.create_doc_note("产品", None);
    state.note_mut().unwrap().title = "跨模式索引 Document".into();
    state.save();
    state.sidebar_collapsed = true;
    let mut rt = runtime(state, (1000., 736.));
    command(&mut rt, 'k', false);
    assert!(rt.state.search_open);
    assert!(rt.state.sidebar_collapsed);
    type_text(&mut rt, "跨模式索引");
    let ids = crate::library_ui::search_ids(&rt.state);
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&whiteboard) && ids.contains(&doc));
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.current, ids[1]);
    assert!(!rt.state.search_open);
    assert!(rt.state.sidebar_collapsed);
    let expected_mode = if ids[1] == whiteboard { WorkspaceMode::Whiteboard } else { WorkspaceMode::Document };
    assert_eq!(rt.state.mode, expected_mode);
    command(&mut rt, 'k', false);
    type_text(&mut rt, "不存在的搜索词");
    assert!(crate::library_ui::search_ids(&rt.state).is_empty());
    press(&mut rt, Key::Escape);
    assert!(!rt.state.search_open);
    assert!(rt.state.query.text.is_empty());
    assert_eq!(rt.state.current, ids[1]);
}

#[test]
fn notebook_delete_requires_confirmation_and_moves_both_formats_to_trash() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);
    let doc = state.create_doc_note("工作", None);
    let child = state.create_doc_note("工作", Some(doc.clone()));
    let ids: Vec<_> = state.notes.iter().filter(|n| n.notebook == "工作").map(|n| n.id.clone()).collect();
    assert!(state.notes.iter().any(|n| n.notebook == "工作" && n.format == crate::doc_core::NoteFormat::Whiteboard));
    let mut rt = runtime(state, (1000., 736.));
    let open = |rt: &mut Runtime<State>| {
        let slot = rt.state.book_order.iter().position(|b| b == "工作").unwrap();
        let (x,y) = rt.find(&format!("book-{slot}")).unwrap();
        rt.secondary_down(x,y); rt.secondary_up(x,y); rt.frame(0.02);
        rt.resolve_popup(Some("delete")).unwrap(); rt.frame(0.02);
    };
    open(&mut rt);
    assert!(rt.find("delete-notebook-dialog").is_some());
    assert!(rt.state.book_order.iter().any(|b| b == "工作"));
    press(&mut rt, Key::Enter); // Default focus is Cancel, never the destructive action.
    assert!(rt.state.library_dialogs.delete_book.is_none());
    assert!(ids.iter().all(|id| rt.state.notes.iter().any(|n| &n.id == id && n.notebook == "工作")));
    open(&mut rt); press(&mut rt, Key::Escape);
    assert!(rt.state.book_order.iter().any(|b| b == "工作"));
    open(&mut rt); tap(&mut rt, "delete-notebook-confirm");
    assert!(rt.state.library_dialogs.delete_book.is_none());
    assert!(!rt.state.book_order.iter().any(|b| b == "工作"));
    assert_ne!(rt.state.book, "工作");
    assert!(ids.iter().all(|id| rt.state.notes.iter().any(|n| &n.id == id && n.notebook == "回收站" && n.original_book == "工作")));
    assert!(rt.state.undo.is_empty());
    drop(rt);
    let mut restored = State::from_root(f.0.clone());
    assert!(!restored.book_order.iter().any(|b| b == "工作"));
    assert_eq!(restored.notes.iter().find(|n| n.id == child).unwrap().parent_id.as_deref(), Some(doc.as_str()));
    restored.restore_note_by_id(&child);
    assert!(restored.book_order.iter().any(|b| b == "工作"));
    assert_eq!(restored.notes.iter().find(|n| n.id == doc).unwrap().notebook, "工作");
    restored.restore_note_by_id(&child);
    assert_eq!(restored.notes.iter().find(|n| n.id == child).unwrap().parent_id.as_deref(), Some(doc.as_str()));
}

#[test]
fn deleting_last_notebook_keeps_an_empty_library_after_relaunch() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    let original_count = state.notes.len();
    for book in state.book_order.clone() { state.delete_notebook(&book).unwrap(); }
    assert!(state.book_order.is_empty());
    assert!(state.current.is_empty() && state.book.is_empty());
    assert_eq!(state.notes.len(), original_count);
    drop(state);
    let mut state = State::from_root(f.0.clone());
    assert!(state.book_order.is_empty());
    assert!(state.current.is_empty() && state.book.is_empty());
    state.empty_all_trash();
    drop(state);
    let state = State::from_root(f.0.clone());
    assert!(state.notes.is_empty(), "deleting all content must not reseed sample notes");
    assert!(state.book_order.is_empty());
    let mut rt = runtime(state, (1000.,736.));
    assert!(rt.find("new-notebook").is_some());
    tap(&mut rt, "new-notebook");
    assert!(rt.state.library_dialogs.new_book_open);
    press(&mut rt, Key::Escape);
    tap(&mut rt, "toggle-layout");
    rt.frame(1.);
    assert!(rt.find("empty-new-notebook").is_some());
    command(&mut rt, 'n', false);
    assert!(rt.state.library_dialogs.new_book_open);
    type_text(&mut rt, "重新开始"); press(&mut rt, Key::Enter);
    assert_eq!(rt.state.book_order.len(), 1);
    create_same_type(&mut rt); type_text(&mut rt, "新的记录"); press(&mut rt, Key::Enter);
    assert_eq!(rt.state.notes.len(), 1);
    assert_eq!(rt.state.note().unwrap().title, "新的记录");
}

#[test]
fn deleted_custom_notebook_name_survives_restart_and_restore() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1000.,736.));
    tap(&mut rt,"new-notebook"); type_text(&mut rt,"阅读摘记"); press(&mut rt,Key::Enter);
    let book = rt.state.book.clone();
    create_same_type(&mut rt); type_text(&mut rt,"摘录一"); press(&mut rt,Key::Enter);
    let id = rt.state.current.clone();
    rt.state.delete_notebook(&book).unwrap();
    drop(rt);
    let mut state = State::from_root(f.0.clone());
    state.set_language(crate::i18n::Language::English);
    assert_eq!(state.book_name(&book), "阅读摘记");
    assert!(!state.book_order.contains(&book));
    state.restore_note_by_id(&id);
    assert!(state.book_order.contains(&book));
    assert_eq!(state.notes.iter().find(|n| n.id == id).unwrap().notebook,book);
    drop(state);
    let restored = State::from_root(f.0.clone());
    assert!(restored.book_order.contains(&book));
    assert_eq!(restored.book_name(&book),"阅读摘记");
}

#[test]
fn notebook_deletion_save_conflict_keeps_notebook_and_content() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    let before = state.notes.clone();
    let path = f.0.join(".echo/settings.json");
    std::fs::write(&path, "{\"external-change\":\"1\"}").unwrap();
    assert!(state.delete_notebook("工作").is_err());
    assert!(state.book_order.iter().any(|b| b == "工作"));
    assert_eq!(state.notes, before);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "{\"external-change\":\"1\"}");
}

#[cfg(target_os = "macos")]
#[test]
fn native_window_material_follows_appearance_without_rewriting_saved_colors() {
    let f = Fixture::new();
    let mut state = State::from_root(f.0.clone());
    state.sidebar_material.mode = crate::material::LookMode::Auto;
    let saved = state.sidebar_material.clone();
    let mut rt = runtime(state, (1280., 943.));
    let mut palettes = Vec::new();
    for dark in [true, false, true] {
        rt.set_system_dark(dark);
        rt.frame(1.);
        let rune::SystemMaterial::WindowBackdrop(native) = rt.state.sidebar_material.native_backdrop(dark) else { panic!("native window material") };
        assert_eq!(native.is_dark(), dark);
        assert_eq!(native.opacity(), if dark { 0.68 } else { 0.38 });
        assert_eq!(native.is_glass(), !dark && objc2::runtime::AnyClass::get(c"NSGlassEffectView").is_some());
        palettes.push(native.colors());
        assert_eq!(rt.state.sidebar_material, saved);
        assert!(rt.find("window-material-veil").is_none(), "the veil belongs to AppKit, not Metal");
    }
    assert_eq!(palettes[0], palettes[2]);
    assert_ne!(palettes[0], palettes[1]);
}

fn assert_sidebar_gradient(rt: &Runtime<State>, bounds: [f32; 4]) {
    assert_eq!(rect(rt, "sidebar-gradient"), bounds);
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("sidebar-gradient") && e.inert));
    // Rune paints each pair of linear gradient stops as a separate gradient instance.
    let segments: Vec<_> = rt.instances.iter()
        .filter(|i| i.params[1] == rune::render::KIND_RADIAL && i.rect == bounds)
        .collect();
    assert!(segments.len() >= 2);
    for segment in segments {
        assert_ne!(segment.fill, segment.border);
        for [red, _, blue, alpha] in [segment.fill, segment.border] {
            assert!(red > blue && alpha > 0. && alpha < 1., "expected a warm translucent stop");
        }
    }
}

fn assert_dark_sidebar(rt: &Runtime<State>) {
    assert!(rt.state.theme().is_dark());
    assert_eq!(crate::ui::nav_selection(&rt.state), crate::ui::c(0xffffff).alpha(0.12));
    assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("window-glow")));
    let paper = rect(rt, "sidebar-paper");
    if rt.state.sidebar_collapsed {
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("sidebar-gradient") && e.visible[2] < 0.1));
    } else {
        let width = if rt.state.settings.is_some() { rect(rt, "settings-rail")[2] } else { rect(rt, "editor-surface")[0] };
        assert_eq!(paper[2], width);
        assert_sidebar_gradient(rt, paper);
    }
}

#[test]
fn window_glow_stays_behind_translucent_sidebar_and_opaque_editor() {
    for mode in [WorkspaceMode::Document, WorkspaceMode::Whiteboard] {
        let f = Fixture::new();
        let mut state = f.three_columns();
        state.choose_mode(mode);
        let mut rt = runtime(state, (1280., 943.));
        let glow = rect(&rt, "window-glow");
        let editor = rect(&rt, "editor-surface");
        assert_sidebar_gradient(&rt, [0., 0., editor[0], editor[3]]);
        assert_eq!(rect(&rt, "sidebar-paper"), [0., 0., editor[0], editor[3]]);
        assert!(glow[2] > editor[0] && glow[2] < 1280.);
        assert!(rt.instances.iter().any(|i| i.params[1] == rune::render::KIND_RADIAL));
        let elements = rt.elements();
        let get = |key: &str| elements.iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
        let sheet = get("editor-surface");
        let paper = get("sidebar-paper");
        assert!(paper.inert && paper.fill.a > 0. && paper.fill.a < sheet.fill.a);
        assert_eq!(sheet.fill, crate::ui::c(0xffffff));
        assert_eq!(sheet.opacity, 1.);
        let inner = if mode == WorkspaceMode::Whiteboard { "whiteboard" } else { "document-pane" };
        for key in ["sidebar", "note-list", "editor-top-bar", inner] {
            assert_eq!(get(key).fill.a, 0., "{key} must not cover the shared backdrop");
        }
        rt.update(|s, tx| { s.pane_widths.documents = Some(440.); tx.instant(); });
        rt.frame(1.);
        assert_eq!(rect(&rt, "sidebar-paper")[2], rect(&rt, "editor-surface")[0]);
        assert_sidebar_gradient(&rt, rect(&rt, "sidebar-paper"));
        tap(&mut rt, "toggle-sidebar");
        rt.frame(1.);
        assert_eq!(rect(&rt, "window-glow"), glow);
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("sidebar-paper") && e.visible[2] < 0.1));
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("sidebar-gradient") && e.visible[2] < 0.1));
        rt.update(|s, tx| {
            s.set_look_mode(crate::material::LookMode::Dark);
            tx.instant();
        });
        rt.frame(1.);
        assert_dark_sidebar(&rt);
        let editor = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("editor-surface")).unwrap();
        assert_eq!(editor.fill, crate::ui::c(0x262625));
        tap(&mut rt, "toggle-sidebar");
        rt.frame(1.);
        assert_dark_sidebar(&rt);
        tap(&mut rt, "toggle-layout");
        rt.frame(1.);
        assert_dark_sidebar(&rt);
        tap(&mut rt, "settings");
        rt.frame(1.);
        assert_dark_sidebar(&rt);
        rt.update(|s, tx| {
            s.set_look_mode(crate::material::LookMode::Auto);
            tx.instant();
        });
        rt.set_system_dark(false);
        rt.frame(1.);
        assert_sidebar_gradient(&rt, rect(&rt, "settings-rail"));
        rt.set_system_dark(true);
        rt.frame(1.);
        assert_dark_sidebar(&rt);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn window_material_does_not_paint_a_second_coating_in_metal() {
    for dark in [false, true] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        state.sidebar_material.mode = if dark {crate::material::LookMode::Dark} else {crate::material::LookMode::Light};
        let mut rt = runtime(state, (1280., 943.));
        let no_coating = |rt: &Runtime<State>| {
            assert!(!rt.instances.iter().any(|i| i.params[1] == rune::render::KIND_RADIAL && i.rect == [0.,0.,1280.,943.]), "native colors must not be composited a second time by Metal");
        };
        rt.frame(1.); no_coating(&rt);
        rt.update(|s,tx| {s.pane_widths.documents=Some(440.);tx.instant();}); rt.frame(1.);
        no_coating(&rt);
        for mode in [WorkspaceMode::Document, WorkspaceMode::Whiteboard] {
            rt.update(move|s,tx| {s.mode=mode;tx.instant();});rt.frame(1.);
            for key in ["sidebar", "note-list", "pages-header"] {
                let e=rt.elements().into_iter().find(|e|e.key.as_deref()==Some(key)).unwrap();
                assert_eq!(e.fill.a,0.,"{key} must reveal the same native coating");
            }
            no_coating(&rt);
        }
        tap(&mut rt,"settings");rt.frame(1.);no_coating(&rt);
    }
}

#[test]
fn sidebar_toggle_animates_and_reverses_without_remounting_the_editor() {
    for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        state.choose_mode(mode);
        let mut rt = runtime(state, (1280., 943.));
        rt.frame(1.);
        let pane = if mode == WorkspaceMode::Whiteboard { "whiteboard" } else { "document-pane" };
        let before = rect(&rt, pane);
        let notes = rt.state.notes.clone();
        tap(&mut rt, "toggle-sidebar");
        rt.frame(0.05);
        let closing = rect(&rt, pane);
        assert!(closing[0] > 0. && closing[0] < before[0], "closing must be mid-flight: {before:?} -> {closing:?}");
        assert!(rt.animating);
        // Reverse with the same shortcut users can press while the button is moving.
        command(&mut rt, '\\', false);
        rt.frame(0.04);
        let reversing = rect(&rt, pane);
        assert!(reversing[0] > 0. && reversing[0] < before[0], "reversal must not snap: {reversing:?}");
        for _ in 0..30 { rt.frame(0.02); }
        assert!((rect(&rt, pane)[0] - before[0]).abs() < 0.1);
        tap(&mut rt, "toggle-sidebar");
        for _ in 0..30 { rt.frame(0.02); }
        assert!(rect(&rt, pane)[0].abs() < 0.1);
        let hidden = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("settings")).unwrap();
        assert!(hidden.visible[2] < 0.1, "hidden controls must be clipped");
        rt.update(|_, tx| tx.focus("settings", false));
        rt.frame(0.01);
        assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("settings") && e.focused), "hidden controls must not take focus");
        tap(&mut rt, "toggle-sidebar");
        rt.frame(0.05);
        let opening = rect(&rt, pane);
        assert!(opening[0] > 0. && opening[0] < before[0]);
        for _ in 0..30 { rt.frame(0.02); }
        assert!((rect(&rt, pane)[0] - before[0]).abs() < 0.1);
        assert_eq!(rt.state.notes, notes);
    }
}

#[test]
fn search_panel_animates_both_directions_and_keeps_typing_layout_stable() {
    for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
        for dark in [false, true] {
            let f = Fixture::new();
            let mut state = State::from_root(f.0.clone());
            state.choose_mode(mode);
            state.sidebar_material.mode = if dark { crate::material::LookMode::Dark } else { crate::material::LookMode::Light };
            let mut rt = runtime(state, (1000., 736.));
            rt.frame(1.);
            command(&mut rt, 'k', false);
            rt.frame(0.04);
            let entering = rt.elements().into_iter().find(|e|e.key.as_deref()==Some("library-search-dialog")).unwrap();
            assert!(entering.opacity > 0. && entering.opacity < 1.);
            rt.frame(0.6);
            let settled = rect(&rt, "library-search-dialog");
            assert!((entering.rect[1] - settled[1]).abs() > 0.1);
            assert!(settled[0] >= 0. && settled[1] >= 32. && settled[0]+settled[2]<=1000. && settled[1]+settled[3]<=736.);
            type_text(&mut rt, "no matching document 74631");
            assert_eq!(rect(&rt, "library-search-dialog"), settled);
            assert!(crate::library_ui::search_ids(&rt.state).is_empty());
            press(&mut rt, Key::Escape);
            rt.frame(0.03);
            let exiting = rt.elements().into_iter().find(|e|e.key.as_deref()==Some("library-search-dialog")).unwrap();
            assert!(exiting.exiting && exiting.opacity > 0. && exiting.opacity < 1.);
            rt.frame(0.6);
            assert!(rt.find("library-search-dialog").is_none());
            command(&mut rt, 'k', false);
            rt.frame(0.6);
            tap(&mut rt, "search-close");
            assert!(!rt.state.search_open);
            rt.frame(0.6);
            command(&mut rt, 'k', false);
            rt.frame(0.6);
            rt.pointer_down(12., 360.); rt.pointer_up(12., 360.); rt.frame(0.03);
            assert!(!rt.state.search_open, "clicking outside dismisses the modal");
        }
    }
}

#[test]
fn page_drag_tracks_pointer_without_reflow_and_cancels_outside_or_on_escape() {
    for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone()); state.choose_mode(mode);
        let mut rt = runtime(state, (1000., 736.));
        create_same_type(&mut rt); type_text(&mut rt, "Drag A"); press(&mut rt, Key::Enter);
        let a = rt.state.current.clone();
        create_same_type(&mut rt); type_text(&mut rt, "Drag B"); press(&mut rt, Key::Enter);
        let b = rt.state.current.clone(); rt.frame(1.);
        let before = rt.state.notes.clone();
        let ar = rect(&rt, &format!("note-{a}"));
        let br = rect(&rt, &format!("note-{b}"));
        let x = ar[0] + ar[2] / 2.;
        rt.pointer_down(x, ar[1] + ar[3] / 2.);
        rt.pointer_move(x, br[1] + 2.); rt.frame(0.02);
        assert_eq!(rect(&rt, &format!("note-{a}")), ar);
        assert_eq!(rect(&rt, &format!("note-{b}")), br);
        assert_eq!(rect(&rt, "nav-drop-indicator")[3], 2.);
        let ghost = rect(&rt, "nav-drag-ghost");
        assert!((ghost[0] - x - 14.).abs() < 1.);
        rt.pointer_move(800., 400.); rt.frame(0.02);
        assert!(rect(&rt, "nav-drag-ghost")[0] > ghost[0]);
        assert!(matches!(rt.state.nav_drag, Some(crate::model::NavDrag::Note { valid_drop: false, .. })));
        assert!(rt.find("nav-drop-indicator").is_none());
        rt.pointer_up(800., 400.); rt.frame(0.02);
        assert_eq!(rt.state.notes, before);
        assert!(rt.find("nav-drag-ghost").is_none());
        rt.pointer_down(x, ar[1] + ar[3] / 2.);
        rt.pointer_move(x, br[1] + 2.); rt.frame(0.02);
        press(&mut rt, Key::Escape);
        rt.pointer_move(x + 5., br[1] + 3.); rt.frame(0.02);
        assert!(rt.state.nav_drag.is_none());
        rt.pointer_up(x + 5., br[1] + 3.); rt.frame(0.02);
        assert_eq!(rt.state.notes, before);
    }
}

#[test]
fn mixed_page_tree_reorders_moves_subtrees_and_restores_file_types() {
    use crate::doc_core::NoteFormat;
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    let whiteboard = s.current.clone();
    let doc = s.create_doc_note("工作", None);
    let child = s.create_board("工作", Some(doc.clone()));
    s.end_rename(true);
    let grandchild = s.create_doc_note("工作", Some(child.clone()));
    assert!(crate::page_tree::children_of(&s, "工作", Some(&doc)).iter().any(|n| n.id == child));
    assert!(crate::page_tree::children_of(&s, "工作", Some(&child)).iter().any(|n| n.id == grandchild));
    assert!(!s.reorder_note(&doc, "工作", Some(grandchild.clone()), 0), "cycles are rejected across file types");
    assert!(s.reorder_note(&whiteboard, "工作", None, 0));
    assert_eq!(crate::page_tree::children_of(&s, "工作", None)[0].id, whiteboard);
    assert!(s.move_note_to_book(&doc, "学习"));
    assert_eq!(s.current, grandchild);
    assert_eq!(s.book, "学习", "moving an ancestor keeps its selected descendant in view");
    for id in [&doc, &child, &grandchild] { assert_eq!(s.notes.iter().find(|n| &n.id == id).unwrap().notebook, "学习"); }
    s.select_note(&child);
    assert_eq!(s.mode, WorkspaceMode::Whiteboard);
    s.store.set_preference("workspace_mode", "document").unwrap();
    drop(s);
    let mut s = State::from_root(f.0.clone());
    assert_eq!(s.current, child);
    assert_eq!(s.mode, WorkspaceMode::Whiteboard, "legacy global mode cannot override a file's type");
    assert_eq!(s.note().unwrap().format, NoteFormat::Whiteboard);
    s.select_note(&grandchild);
    assert_eq!(s.mode, WorkspaceMode::Document);
    assert_eq!(s.note().unwrap().parent_id.as_deref(), Some(child.as_str()));
}

#[test]
fn new_page_dialog_keyboard_works_in_english_and_dark_appearance() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.set_language(crate::i18n::Language::English);
    s.sidebar_material.mode = crate::material::LookMode::Dark;
    let mut rt = runtime(s, (800., 600.));
    command(&mut rt, 'n', false);
    assert!(rt.find("new-page-dialog").is_some());
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.mode, WorkspaceMode::Document);
    assert!(rt.state.library_dialogs.new_page.is_none());
    type_text(&mut rt, "Keyboard document");
    assert_eq!(rt.state.note().unwrap().title, "Keyboard document");
    command(&mut rt, 'n', false);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.mode, WorkspaceMode::Whiteboard);
    type_text(&mut rt, "Keyboard whiteboard");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.note().unwrap().title, "Keyboard whiteboard");
}

#[test]
#[ignore = "explicit ECHO_LIBRARY_AUDIT_SOURCE; opens an isolated copy, never the source library"]
fn existing_library_survives_unified_navigation_byte_for_byte() {
    use std::collections::BTreeMap;
    fn files(root: &std::path::Path, dir: &std::path::Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { files(root, &path, out); }
            else { out.insert(path.strip_prefix(root).unwrap().to_owned(), std::fs::read(path).unwrap()); }
        }
    }
    let source = PathBuf::from(std::env::var("ECHO_LIBRARY_AUDIT_SOURCE").expect("pass an explicit backup path"));
    let mut before = BTreeMap::new();
    files(&source, &source, &mut before);
    let f = Fixture(std::env::temp_dir().join(format!("echo-existing-library-audit-{}", uid())));
    for (path, bytes) in &before {
        let target = f.0.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, bytes).unwrap();
    }
    let store = crate::storage::Store::open(f.0.clone()).unwrap();
    let originals = store.load().unwrap();
    drop(store);
    let mut s = State::from_root(f.0.clone());
    assert_eq!(s.notes, originals, "startup preserves all note models, including trash");
    for original in originals.iter().filter(|n| n.notebook != "回收站") {
        s.select_note(&original.id);
        assert_eq!(s.current, original.id);
        assert_eq!(s.mode, WorkspaceMode::from_format(original.format));
        assert_eq!(s.note().unwrap(), original);
        assert!(!s.document_save_failed);
    }
    s.finish_edit();
    drop(s);
    let reopened = State::from_root(f.0.clone());
    assert_eq!(reopened.notes, originals);
    let mut after = BTreeMap::new(); files(&f.0, &f.0, &mut after);
    let content = |path: &PathBuf| path.extension().is_some_and(|ext| ext == "md")
        || path.to_string_lossy().ends_with(".board.json") || path.starts_with("images");
    let original_content: BTreeMap<_,_> = before.iter().filter(|(p,_)| content(p)).collect();
    let resulting_content: BTreeMap<_,_> = after.iter().filter(|(p,_)| content(p)).collect();
    assert_eq!(original_content.keys().collect::<Vec<_>>(), resulting_content.keys().collect::<Vec<_>>(), "content file list is unchanged");
    for (path, bytes) in &original_content {
        assert!(*bytes == resulting_content[path], "content bytes changed: {}", path.display());
    }
    eprintln!("Verified {} notes and {} content files on an isolated copy", originals.len(), original_content.len());
}

fn assert_overlay_entering(rt: &mut Runtime<State>, key: &str) {
    rt.frame(0.035);
    let entering = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).expect(key);
    assert!(entering.opacity > 0. && entering.opacity < 1., "{key} must enter progressively: {}", entering.opacity);
    let y = entering.rect[1];
    rt.frame(0.5);
    let settled = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap();
    assert!((settled.opacity - 1.).abs() < 0.01, "{key} must reach full opacity");
    assert!((settled.rect[1] - y).abs() > 0.1, "{key} has a restrained entrance offset");
}
fn assert_overlay_exiting(rt: &mut Runtime<State>, key: &str) {
    rt.frame(0.025);
    let exiting = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).expect(key);
    assert!(exiting.exiting && exiting.inert && exiting.opacity > 0. && exiting.opacity < 1., "{key} exits visibly but cannot intercept input: {:?}", (exiting.exiting,exiting.inert,exiting.opacity));
    rt.frame(0.5);
    assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some(key)), "{key} must unmount after exit");
}

#[test]
fn all_library_dialogs_animate_open_close_and_remain_keyboard_safe() {
    for dark in [false, true] {
        let f = Fixture::new(); let mut s = State::from_root(f.0.clone());
        s.sidebar_material.mode = if dark { crate::material::LookMode::Dark } else { crate::material::LookMode::Light };
        let mut rt = runtime(s, (1000.,736.)); rt.frame(1.);
        let before = rt.state.notes.clone();
        for key in ["new-page-dialog", "new-notebook-dialog", "delete-notebook-dialog", "library-search-dialog"] {
            match key {
                "new-page-dialog" => command(&mut rt, 'n', false),
                "new-notebook-dialog" => tap(&mut rt, "new-notebook"),
                "delete-notebook-dialog" => rt.update(|s,tx| crate::library_ui::open_delete_notebook(s, &s.book.clone(), tx)),
                _ => command(&mut rt, 'k', false),
            }
            assert_overlay_entering(&mut rt, key);
            if dark { assert_dark_surfaces(&rt); }
            if key == "new-notebook-dialog" {
                let outer = rect(&rt,"notebook-name-field"); let inner = rect(&rt,"notebook-name");
                assert!((outer[1]+outer[3]/2.-inner[1]-inner[3]/2.).abs()<1., "input aligns vertically");
            }
            if key == "delete-notebook-dialog" { press(&mut rt,Key::Enter); } else { press(&mut rt,Key::Escape); }
            assert_overlay_exiting(&mut rt,key);
            assert_eq!(rt.state.notes,before,"cancelling overlays never mutates documents");
        }
        tap(&mut rt,"settings"); rt.frame(1.);
        assert!(rt.find("look-open").is_none());
        press(&mut rt, Key::Escape);
        assert!(rt.state.settings.is_none());
    }
}

#[test]
fn document_overlay_family_animates_and_stays_inside_editor() {
    use crate::doc_core::{DocBlockKind as K, DocDocument, DocPos, DocSel};
    use crate::doc_editor::DocPopover as P;
    let mut doc = DocDocument::empty();
    let text = doc.new_block(K::Text,"A sentence to format."); let bid=text.id;
    let code = doc.new_block(K::Code{lang:"Rust".into(),wrap:true},"let x = 1;"); let cid=code.id;
    let callout = doc.new_block(K::Callout{emoji:"💡".into(),palette:"orange".into()},"An idea"); let aid=callout.id;
    doc.blocks=vec![text,code,callout];
    let (_f,mut rt)=layout_test_runtime(doc,(1000.,736.)); rt.frame(1.);
    rt.update(|s,tx|{s.editor.active.core.sel=DocSel{anchor:DocPos::new(bid,0),head:DocPos::new(bid,8)};tx.animated();});
    assert_overlay_entering(&mut rt,"doc-sel-toolbar");
    for (pop,key) in [
        (P::BlockMenu{block_id:bid},"doc-block-menu"), (P::HeadingMenu,"doc-heading-popover"),
        (P::ColorMenu,"doc-color-popover"), (P::AlignMenu,"doc-align-menu"),
        (P::MoreMenu,"doc-more-menu"), (P::LinkMenu,"doc-link-menu"),
        (P::CodeLang{block_id:cid},"doc-codelang-popover"), (P::CalloutStyle{block_id:aid},"doc-callout-popover"),
    ] {
        rt.update(move |s,tx|{s.editor.active.popover=Some(pop.clone());tx.animated();});
        assert_overlay_entering(&mut rt,key);
        let panel=rect(&rt,key); let viewport=rect(&rt,"doc-editor-stage");
        assert!(panel[0]>=viewport[0] && panel[1]>=viewport[1] && panel[0]+panel[2]<=1000. && panel[1]+panel[3]<=736.,"{key} fits: {panel:?}");
        press(&mut rt,Key::Escape); assert_overlay_exiting(&mut rt,key);
    }
    rt.update(|s,tx|{s.editor.active.core.sel=DocSel::caret(DocPos::new(bid,0)); tx.animated();});
    assert_overlay_exiting(&mut rt,"doc-sel-toolbar");
    rt.update(|s,tx|{s.message=Some("Changes saved".into());tx.animated();});
    assert_overlay_entering(&mut rt,"message"); tap(&mut rt,"message-close"); assert_overlay_exiting(&mut rt,"message");
}

#[test]
fn unified_appearance_controls_fit_both_languages_and_display_modes() {
    for english in [true, false] {
        for (width, stacked) in [(860., true), (1000., false), (1280., true)] {
            let f = Fixture::new();
            let mut state = State::from_root(f.0.clone());
            state.pane_widths.stacked = stacked;
            state.language = if english { crate::i18n::Language::English } else { crate::i18n::Language::Chinese };
            let mut rt = runtime(state, (width, 736.));
            tap(&mut rt, "settings");
            for key in ["look-mode-dark", "look-mode-light", "look-mode-auto"] {
                tap(&mut rt, key);
                let content = rect(&rt, "settings-content");
                let swatches = crate::material::SidebarPalette::ALL.map(|(_, _, key)| key);
                for control in [key, "sidebar-grain", "language-select"].into_iter().chain(swatches) {
                    let r = rect(&rt, control);
                    assert!(r[0] >= content[0] && r[0] + r[2] <= content[0] + content[2] + 1.);
                    assert!(r[2] > 0. && r[3] > 0.);
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn native_window_palette_is_independent_of_window_and_sidebar_size() {
    let material = crate::material::Settings::default();
    let original = material.native_backdrop(true);
    for (width, height) in [(1280., 943.), (943., 1280.), (1000., 1000.)] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        state.sidebar_material = material.clone();
        let mut rt = runtime(state, (width, height));
        rt.frame(1.);
        assert_eq!(rt.state.sidebar_material.native_backdrop(true), original);
        assert!(!rt.instances.iter().any(|i| i.params[1] == rune::render::KIND_RADIAL && i.rect == [0.,0.,width,height]));
    }
}

#[test]
fn document_blue_is_shared_with_temporary_reading_and_stays_out_of_boards() {
    use crate::{doc_style, material::LookMode, ui::c};
    let files = tempfile::tempdir().unwrap();
    let source = files.path().join("preview.md");
    std::fs::write(&source, "# Preview\n\n- [x] Read only").unwrap();
    let fill = |rt: &Runtime<State>, key: &str| {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().fill
    };
    for mode in [LookMode::Light, LookMode::Dark] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        state.choose_mode(WorkspaceMode::Document);
        state.sidebar_material.mode = mode;
        let mut rt = runtime(state, (1280., 943.));
        let accent = c(doc_style::accent(&rt.state));
        let chrome_soft = c(crate::ui::accent_soft(&rt.state));
        let create = fill(&rt, "editor-new-page");
        assert!(accent.b > accent.g && accent.g > accent.r);
        assert_eq!(create.a, 0.);
        let import = rect(&rt, "editor-import-markdown");
        let add = rect(&rt, "editor-new-page");
        let more = rect(&rt, "doc-more");
        assert_eq!(&import[1..], &add[1..]);
        assert_eq!(&add[1..], &more[1..]);
        assert_eq!(add[0] - import[0], more[0] - add[0]);
        let rule = fill(&rt, "doc-toolbar-rule");
        rt.drop_files(vec![source.clone()], Some((600., 320.)));
        rt.frame(0.2);
        assert_eq!(fill(&rt, "reader-mode"), chrome_soft);
        assert_eq!(fill(&rt, "doc-toolbar-rule"), rule);
        press(&mut rt, Key::Escape);
        rt.frame(0.5);
        assert_eq!(fill(&rt, "editor-new-page"), create);
        rt.update(|s, tx| {
            s.choose_mode(WorkspaceMode::Whiteboard);
            tx.instant();
        });
        rt.frame(0.5);
        assert!(rt.find("doc-toolbar-rule").is_none());
        assert_eq!(fill(&rt, "editor-new-page").a, 0.);
    }
}

#[test]
fn appearance_accents_keep_contrast_in_both_modes() {
    use crate::ui::{accent, accent_soft, c, editor_colors, theme_ink};
    use crate::material::LookMode;
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    let contrast = |a: rune::Color, b: rune::Color| {
        let (a, b) = (a.luminance(), b.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    for mode in [LookMode::Light, LookMode::Dark] {
        s.sidebar_material.mode = mode;
        let a = c(accent(&s));
        for surface in [editor_colors(s.theme()).page, editor_colors(s.theme()).raised, editor_colors(s.theme()).inset] {
            assert!(contrast(a,c(surface)) >= 4.5, "accent on {surface:x}");
        }
        assert!(contrast(a, c(accent_soft(&s))) >= 4.5, "selected menu text");
        assert!(contrast(c(theme_ink(s.theme())),c(accent_soft(&s))) >= 4.5);
        let doc = crate::doc_style::colors(s.theme());
        for surface in [doc.page, doc.raised, doc.inset, crate::doc_style::soft(&s)] {
            assert!(contrast(c(crate::doc_style::accent(&s)), c(surface)) >= 4.5, "document accent on {surface:x}");
        }
        let kit = crate::ui::kit(&s);
        assert_eq!(kit.c.border_focus, a);
        assert_eq!(kit.c.bg_accent, a);
        assert_eq!(kit.c.text_accent, a);
        let surface = s.sidebar_material.tint(false);
        assert!(contrast(c(crate::ui::nav_ink(&s)), surface) >= 4.5);
        assert!(contrast(c(crate::ui::nav_muted(&s)), surface) >= 4.5);
    }
}

#[test]
fn page_creation_toolbar_and_tree_disclosure_geometry() {
    for english in [false, true] {
        for mode in [WorkspaceMode::Whiteboard, WorkspaceMode::Document] {
            let f = Fixture::new();
            let mut s = f.three_columns();
            s.language = if english { crate::i18n::Language::English } else { crate::i18n::Language::Chinese };
            s.choose_mode(mode);
            let root = s.create_doc_note("工作", None);
            let child = s.create_doc_note("工作", Some(root.clone()));
            s.tree_expanded.insert(root.clone());
            s.select_note(&root);
            for i in 0..35 {
                let mut note = s.note().unwrap().clone();
                note.id = format!("navigation-overflow-{i}");
                s.notes.push(note);
            }
            if mode == WorkspaceMode::Whiteboard { s.select_note("sample-0"); }
            let mut rt = runtime(s, (860., 660.));
            rt.frame(0.5);
            let center = |r: [f32; 4]| r[0] + r[2] / 2.;
            let search = rect(&rt, "open-search");
            let create = rect(&rt, "editor-new-page");
            let marker = rect(&rt, &format!("page-marker-{root}"));
            let nested = rect(&rt, &format!("page-marker-{child}"));
            let heading = rect(&rt, "notes-heading");
            assert_eq!(heading[0], marker[0]);
            assert_eq!(&marker[2..], &[18., 18.]);
            assert_eq!(nested[1] - marker[1], 31.);
            assert!(heading[0] + heading[2] <= search[0]);
            assert!(rt.find("new-page-inline").is_none());
            let more = rect(&rt, if mode == WorkspaceMode::Whiteboard { "board-more" } else { "doc-more" });
            assert!(create[0] + create[2] < more[0]);
            assert!((create[1] + create[3]/2. - more[1] - more[3]/2.).abs() < 0.1);
            assert!((center(nested) - center(marker) - 14.).abs() < 0.1);
            let parent_row = rect(&rt, &format!("note-{root}"));
            let toggle = rect(&rt, &format!("tree-toggle-{root}"));
            assert!(toggle[0] >= parent_row[0] + 2.);
            assert!(toggle[0] + toggle[2] <= marker[0] - 2., "disclosure cannot overlap the page icon");
            assert!(toggle[1] >= parent_row[1] && toggle[1] + toggle[3] <= parent_row[1] + parent_row[3],
                "the complete disclosure target stays inside its selection background");
            tap(&mut rt, &format!("tree-toggle-{root}"));
            assert!(!rt.state.tree_expanded.contains(&root));
            tap(&mut rt, &format!("tree-toggle-{root}"));
            assert!(rt.state.tree_expanded.contains(&root));
            let viewport = rect(&rt,"notes-scroll");

            rt.wheel(viewport[0]+viewport[2]/2.,viewport[1]+80.,-600.);
            rt.frame(0.2);
            assert!(rt.state.list_offset.get()[1] > 0.);
            assert_eq!(rect(&rt,"editor-new-page"),create,"creation stays available while browsing long notebooks");
            assert_eq!(rect(&rt,"open-search"),search);
            tap(&mut rt,"editor-new-page");
            assert!(rt.state.library_dialogs.new_page.is_some());
            assert!(rt.find("new-page-document").is_some());
            assert!(rt.find("new-page-whiteboard").is_some());
        }
    }
}

#[test]
fn new_page_notebook_select_routes_creation_and_preserves_cancel() {
    for dark in [false, true] {
        for mode in [WorkspaceMode::Document, WorkspaceMode::Whiteboard] {
            let f = Fixture::new();
            let mut s = State::from_root(f.0.clone());
            s.sidebar_material.mode = if dark { crate::material::LookMode::Dark } else { crate::material::LookMode::Light };
            let parent = s.create_doc_note("工作", None);
            let mut rt = runtime(s, (800., 600.));
            let count = rt.state.notes.len();
            tap(&mut rt, "editor-new-page");
            assert_eq!(rt.state.library_dialogs.new_page.as_ref().unwrap().book, "工作");
            let field = rect(&rt, "new-page-notebook-trigger");
            let document = rect(&rt, "new-page-document");
            let whiteboard = rect(&rt, "new-page-whiteboard");
            assert!((document[0] - field[0]).abs() < 1.);
            assert!((document[2] - whiteboard[2]).abs() < 1.);
            assert!((document[1] - whiteboard[1]).abs() < 1.);
            assert!((whiteboard[0] + whiteboard[2] - field[0] - field[2]).abs() < 1.);
            tap(&mut rt, "new-page-notebook-trigger");
            assert!(rt.find("new-page-notebook-content").is_some());
            let listbox = rect(&rt, "new-page-notebook-content");
            assert!((listbox[0] - field[0]).abs() < 1. && (listbox[2] - field[2]).abs() < 1.,
                "trigger={field:?}, listbox={listbox:?}");
            press(&mut rt, Key::Escape);
            assert!(!rt.state.library_dialogs.new_page.as_ref().unwrap().book_select_open);
            assert!(rt.find("new-page-dialog").is_some());
            press(&mut rt, Key::Escape);
            assert!(rt.state.library_dialogs.new_page.is_none());
            assert_eq!(rt.state.notes.len(), count);
            rt.update(|s, tx| crate::library_ui::open_new_page(s, "工作", Some(parent.clone()), tx));
            rt.frame(0.3);
            tap(&mut rt, "new-page-notebook-trigger");
            tap(&mut rt, "option1");
            let target = rt.state.library_dialogs.new_page.as_ref().unwrap();
            assert_eq!(target.book, "产品");
            assert!(target.parent.is_none());
            assert_eq!(rt.state.book, "工作", "choosing a destination must not navigate before creation");
            tap(&mut rt, &format!("new-page-{}", mode.key()));
            assert_eq!(rt.state.book, "产品");
            assert_eq!(rt.state.mode, mode);
            assert!(rt.state.note().unwrap().parent_id.is_none());
            assert_eq!(rt.state.notes.len(), count + 1);
            assert_eq!(State::from_root(f.0.clone()).note().unwrap().notebook, "产品");
        }
    }
}

#[test]
fn sidebar_footer_and_settings_return_keep_bottom_padding() {
    for size in [(800., 600.), (1420., 1046.)] {
        let f = Fixture::new();
        let mut s = f.three_columns();
        let doc = s.create_doc_note("工作", None);
        let mut rt = runtime(s, size);
        let bottom = |r: [f32;4]| r[1] + r[3];
        for note in [doc.as_str(), "sample-0"] {
            rt.update(|s, _| assert!(s.select_note(note)));
            rt.frame(0.5);
            let edge = bottom(rect(&rt, "editor-surface"));
            assert_eq!(bottom(rect(&rt, "settings")), edge - crate::ui::WINDOW_INSET);
            for key in ["settings", "new-notebook"] {
                let button = rect(&rt, key);
                let glyph = rect(&rt, &format!("{key}-glyph"));
                let caption = rect(&rt, &format!("{key}-label"));
                assert!(glyph[0] + glyph[2] < caption[0]);
                assert!((button[1] + button[3] / 2. - glyph[1] - glyph[3] / 2.).abs() < 0.1);
            }
            assert_eq!(edge, size.1);
        }
        tap(&mut rt,"settings");
        rt.frame(0.5);
        assert_eq!(bottom(rect(&rt, "settings-body")), size.1);
        assert_eq!(bottom(rect(&rt, "settings-back")), size.1 - crate::ui::WINDOW_INSET);
        tap(&mut rt,"settings-back");
        rt.frame(0.5);
        assert!(rt.state.settings.is_none());
    }
}

#[test]
fn shared_inline_toolbar_structured_colours_clear_and_undo() {
    use crate::doc_core::{DocBlockKind,DocPos,DocSel};
    let f=Fixture::new();let mut state=State::from_root(f.0.clone());
    state.choose_mode(WorkspaceMode::Document);state.create_doc_note("工作",None);
    let block=state.editor.active.core.doc.new_block(DocBlockKind::Text,"中文 format 😀");let bid=block.id;let len=block.text.len();
    state.editor.active.core.doc.blocks=vec![block];state.editor.active.core.sel=DocSel{anchor:DocPos::new(bid,0),head:DocPos::new(bid,len)};
    state.editor.active.focused=true;state.editor.active.typing=false;
    let mut rt=runtime(state,(1280.,943.));rt.update(|s,_|s.editor.active.typing=false);rt.frame(0.5);
    tap(&mut rt,"tb-color");rt.frame(0.5);tap(&mut rt,"text-color-red");rt.frame(0.5);
    assert!(rt.state.editor.active.core.text_of(bid).unwrap().all_have(0..len,|m|m.color.as_deref()==Some("red")));
    tap(&mut rt,"tb-color");rt.frame(0.5);tap(&mut rt,"highlight-color-yellow");rt.frame(0.5);
    assert!(rt.state.editor.active.core.text_of(bid).unwrap().all_have(0..len,|m|m.bg.as_deref()==Some("yellow")));
    tap(&mut rt,"tb-more");rt.frame(0.5);tap(&mut rt,"selection-clear");rt.frame(0.5);
    assert!(rt.state.editor.active.core.text_of(bid).unwrap().all_have(0..len,|m|m.color.is_none()&&m.bg.is_none()));
    command(&mut rt,'z',false);
    assert!(rt.state.editor.active.core.text_of(bid).unwrap().all_have(0..len,|m|m.bg.as_deref()==Some("yellow")));
}

#[test]
fn code_copy_preserves_source_from_button_and_keyboard() {
    use crate::doc_core::{DocBlockKind, DocDocument, DocPos, DocSel};
    let mut doc = DocDocument::empty();
    let code = "type Note = { title: string; done: boolean };\n\nconst today: Note = {\n  title: \"记录一个好想法\",\n  done: false,\n};\n\nconsole.log(today.title);";
    let block = doc.new_block(DocBlockKind::Code { lang: "TypeScript".into(), wrap: true }, code);
    let note = "说明：a & b < c. color:red;";
    let paragraph = doc.new_block(DocBlockKind::Text, note);
    let (id, after) = (block.id, paragraph.id);
    doc.blocks = vec![block, paragraph];
    let (_f, mut rt) = layout_test_runtime(doc, (1280., 943.));
    tap(&mut rt, &format!("code-copy-{id}"));
    assert_eq!(rt.copy_request.take().unwrap().content().text(), code);
    for range in [0..code.len(), code.find("  title:").unwrap()..code.find("};\n\nconsole").unwrap()] {
        rt.update(|s, _| {
            s.editor.active.core.sel = DocSel { anchor: DocPos::new(id, range.end), head: DocPos::new(id, range.start) };
        });
        command(&mut rt, 'c', false);
        let copied = rt.copy_request.take().unwrap();
        assert_eq!(copied.content().text(), &code[range]);
        assert!(copied.content().html().is_none());
    }
    rt.update(|s, _| {
        s.editor.active.core.sel = DocSel { anchor: DocPos::new(id, 0), head: DocPos::new(after, note.len()) };
    });
    command(&mut rt, 'c', false);
    let copied = rt.copy_request.take().unwrap();
    assert_eq!(copied.content().text(), format!("{code}\n{note}"));
    let fragment = format!("<root>{}</root>", copied.content().html().unwrap());
    let doc = roxmltree::Document::parse(&fragment).unwrap();
    assert_eq!(doc.descendants().find(|n| n.has_tag_name("code")).unwrap().text(), Some(code));
    assert_eq!(doc.descendants().find(|n| n.has_tag_name("p")).unwrap().text(), Some(note));
}

#[test]
fn navigation_destinations_fade_as_one_surface_and_remain_responsive() {
    for dark in [false, true] {
        let f = Fixture::new();
        let mut state = State::from_root(f.0.clone());
        state.sidebar_material.mode = if dark { crate::material::LookMode::Dark } else { crate::material::LookMode::Light };
        let second_book = state.book_at(1).to_owned();
        let other = state.create_doc_note(&second_book, None);
        let document = state.create_doc_note("工作", None);
        state.select_note("sample-0");
        let mut rt = runtime(state, (1280., 943.));
        rt.frame(1.);
        let surface = |rt: &Runtime<State>, key: &str| rt.elements().into_iter()
            .find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap();
        // A focused editor used to turn the whole navigation commit into an instant cut.
        tap(&mut rt, "board-surface");
        for id in [document.as_str(), "sample-4", document.as_str()] {
            let (x, y) = rt.find(&format!("note-{id}")).unwrap();
            rt.pointer_down(x, y);
            rt.frame(0.02);
            rt.pointer_move(x + 1., y + 1.);
            rt.pointer_up(x + 1., y + 1.);
            rt.frame(0.03);
            assert_eq!(rt.state.current, id, "destination is active immediately");
            assert_navigation_selected(&rt, &format!("note-{id}"));
            let key = format!("page-content-{id}");
            let midway = surface(&rt, &key);
            assert!(midway.opacity > 0. && midway.opacity < 0.99,
                "page must fade, got {}", midway.opacity);
            let fixed = midway.rect;
            rt.frame(0.7);
            let final_frame = surface(&rt, &key);
            assert!((final_frame.opacity - 1.).abs() < 0.01);
            assert_eq!(final_frame.rect, fixed, "reading surface does not slide or resize");
        }
        tap(&mut rt, "book-1");
        rt.frame(0.03);
        assert_eq!(rt.state.current, other);
        let list_key = format!("notebook-content-{second_book}");
        assert!(surface(&rt, &list_key).opacity < 0.99, "new notebook list fades as a group");
        // Reverse before the first transition finishes; never block or queue the click.
        tap(&mut rt, "book-0");
        tap(&mut rt, &format!("note-{document}"));
        assert_eq!(rt.state.current, document);
        rt.pointer_move(140., 40.);
        rt.frame(1.);
        rt.frame(1.);
        assert!(!rt.animating, "navigation must return to idle");
        assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref()
            .is_some_and(|k| k.starts_with("page-content-"))).count(), 1,
            "outgoing surfaces must be released");
        assert_eq!(rt.state.mode, WorkspaceMode::Document);
    }
}

#[test]
fn navigation_destination_fade_respects_reduced_motion_and_empty_books() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    rt.set_system_reduced_motion(true);
    rt.frame(1.);
    for target in ["book-1", "book-0", "note-sample-4"] {
        tap(&mut rt, target);
        let plate = if target.starts_with("book-") { "space-selection" } else { "page-selection" };
        assert_eq!(rect(&rt, plate), rect(&rt, target));
        rt.frame(0.5);
        let key = format!("page-content-{}", rt.state.current);
        let e = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(&key) && !e.exiting).unwrap();
        assert!((e.opacity - 1.).abs() < 0.01);
        assert!(rt.find("editor-new-page").is_some());
        assert_navigation_selected(&rt, target);
    }
}

#[test]
fn welcome_shortcuts_start_writing_in_one_click_and_keep_the_sample_intact() {
    use crate::{i18n::Language, material::LookMode, welcome};
    for (width, mode) in [(1280., LookMode::Light), (1000., LookMode::Dark)] {
        let f = tempfile::tempdir().unwrap();
        let mut s = State::from_root(f.path().to_owned());
        s.sidebar_material.mode = mode;
        s.pane_widths.documents = Some(540.);
        let sample = s.note().unwrap().doc.clone();
        let mut rt = runtime(s, (width, 736.));
        rt.frame(0.4);
        for language in [Language::English, Language::Chinese] {
            if language == Language::Chinese {
                tap(&mut rt, "welcome-language");
            }
            assert_eq!(rt.state.language, language);
            let [x, y, w, h] = rect(&rt, "welcome-actions");
            for key in ["welcome-write", "welcome-board-link", "welcome-language", "welcome-dismiss"] {
                let [bx, by, bw, bh] = rect(&rt, key);
                assert!(bx >= x && bx + bw <= x + w && by >= y && by + bh <= y + h, "{key}");
            }
        }
        tap(&mut rt, "welcome-write");
        assert!(rt.state.library_dialogs.new_page.is_none());
        assert_eq!(rt.state.notes.len(), 3);
        assert!(rt.state.editor.active.focused);
        type_text(&mut rt, "第一篇笔记");
        press(&mut rt, Key::Enter);
        type_text(&mut rt, "第一行正文");
        assert_eq!(rt.state.note().unwrap().title, "第一篇笔记");
        rt.update(|s, tx| {
            s.select_note(welcome::DOCUMENT_ID);
            tx.instant();
        });
        rt.frame(0.1);
        assert!(rt.find("welcome-actions").is_none());
        assert_eq!(rt.state.note().unwrap().doc, sample);
        drop(rt);
        let reopened = State::from_root(f.path().to_owned());
        assert_eq!(reopened.language, Language::Chinese);
        assert!(!reopened.show_welcome_actions);
        let note = reopened.notes.iter().find(|n| n.title == "第一篇笔记").unwrap();
        assert!(note.doc.as_ref().unwrap().to_plain_text().contains("第一行正文"));
    }
}

#[test]
fn welcome_board_and_dismiss_keep_the_original_two_pages() {
    let f = tempfile::tempdir().unwrap();
    let mut rt = runtime(State::from_root(f.path().to_owned()), (1000., 736.));
    tap(&mut rt, "welcome-board-link");
    assert_eq!(rt.state.current, crate::welcome::BOARD_ID);
    assert!(rt.find("board-surface").is_some());
    rt.update(|s, tx| {
        s.select_note(crate::welcome::DOCUMENT_ID);
        tx.instant();
    });
    rt.frame(0.1);
    tap(&mut rt, "welcome-dismiss");
    assert!(rt.find("welcome-actions").is_none());
    assert_eq!(rt.state.notes.len(), 2);
    assert_eq!(rt.state.current, crate::welcome::DOCUMENT_ID);
    drop(rt);
    let reopened = runtime(State::from_root(f.path().to_owned()), (1000., 736.));
    assert!(reopened.find("welcome-actions").is_none());
}

#[test]
fn welcome_library_initializes_once_and_deleted_examples_stay_deleted() {
    let root=std::env::temp_dir().join(format!("echo-welcome-ui-{}",uid()));
    let s=State::from_root(root.clone());
    assert_eq!(s.book_order, crate::welcome::NOTEBOOKS.split(',').collect::<Vec<_>>());
    assert_eq!(s.notes.len(),2);
    assert_eq!(s.current,"welcome-document");
    assert_eq!(s.language, crate::i18n::Language::English);
    let reopened=State::from_root(root.clone());
    assert_eq!(reopened.notes.len(),2);
    assert_eq!(reopened.notes[0].doc,s.notes[0].doc);
    assert_eq!(reopened.notes[1],s.notes[1]);
    let mut rt=runtime(s,(1280.,943.));
    rt.frame(0.4);
    assert!(rt.find("doc-text-0").is_some());
    rt.update(|s, _| assert!(s.select_note("welcome-board")));
    for _ in 0..30 { rt.frame(1./60.); }
    assert!(rt.find("board-surface").is_some());
    rt.update(|s,_| {
        s.finish_edit();
        s.notes.clear();s.book_order.clear();s.current.clear();
        s.store.save_with_preferences(&[], "", &[("book_order","")]).unwrap();
    });
    let reopened=State::from_root(root.clone());
    assert!(reopened.notes.is_empty());assert!(reopened.book_order.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn heading_drag_keeps_sections() {
    use crate::doc_core::DocBlockKind::{Heading, Text};
    for folded in [false, true] {
        let fixture = Fixture::new();
        let mut state = State::from_root(fixture.0.clone());

            state.choose_mode(WorkspaceMode::Document);

        let doc = &mut state.editor.active.core.doc;
        let mut a = doc.new_block(Heading { level: 1 }, "甲");
        a.folded = folded;
        let mut b = doc.new_block(Heading { level: 1 }, "乙");
        b.folded = folded;
        let block_a = a.id;
        let block_b = b.id;
        doc.blocks = vec![a, doc.new_block(Text, "甲正文"), doc.new_block(Heading { level: 2 }, "甲子节"),
            doc.new_block(Text, "子节正文"), b, doc.new_block(Text, "乙正文")];
        state.editor.active.core.dirty = true;
        crate::doc_editor::sync_to_state(&mut state);
        let mut rt = runtime(state, (1420., 1046.));
        let order = |rt: &Runtime<State>| rt.state.editor.active.core.doc.blocks.iter()
            .map(|b| b.text.text.clone()).collect::<Vec<_>>();
        let before = order(&rt);
        let end_b = rt.state.editor.active.core.doc.blocks[5].id;
        let grip_key = format!("doc-handle-{block_a}");
        let (x, y) = rt.find(&format!("doc-text-{block_a}")).unwrap();
        rt.pointer_move(x, y);
        rt.frame(0.1);
        let control = if folded { grip_key } else { format!("fold-{block_a}") };
        let (sx, sy) = rt.find(&control).unwrap();
        let target = rect(&rt, &format!("doc-blk-{block_b}"));
        let (tx, ty) = (target[0] + 8., target[1] + target[3] * 0.85);
        let boundary = rect(&rt, &format!("doc-blk-{}", if folded { block_b } else { end_b }));
        rt.pointer_down(sx, sy);
        rt.pointer_move(tx, ty);
        rt.frame(0.05);
        assert!(rt.find("doc-drop-indicator").is_some(), " folded={folded}");
        let line = rect(&rt, "doc-drop-indicator");
        assert!((line[1] + line[3] - boundary[1] - boundary[3]).abs() < 1.5);
        assert_eq!(rect(&rt, &format!("doc-blk-{block_b}")), target, "indicator moved the text");
        press(&mut rt, Key::Escape);
        rt.pointer_up(tx, ty);
        rt.frame(0.05);
        assert_eq!(order(&rt), before);
        assert!(rt.state.editor.active.popover.is_none());
        rt.pointer_move(x, y);
        rt.frame(0.05);
        rt.pointer_down(sx, sy);
        rt.pointer_move(tx, ty);
        rt.frame(0.05);
        rt.pointer_up(0., ty);
        rt.frame(0.05);
        assert_eq!(order(&rt), before);
        rt.pointer_move(x, y);
        rt.frame(0.05);
        rt.pointer_down(sx, sy);
        rt.pointer_move(tx, ty);
        rt.frame(0.05);
        rt.pointer_up(tx, ty);
        rt.frame(0.05);
        assert_eq!(order(&rt), ["乙", "乙正文", "甲", "甲正文", "甲子节", "子节正文"]);
        assert_eq!(rt.state.editor.active.core.block(block_a).unwrap().folded, folded);
        command(&mut rt, 'z', false);
        assert_eq!(order(&rt), before);
    }
}

#[test]
fn editor_audit_folded_heading_enter_keeps_body_and_visible_caret() {
    use crate::doc_core::{DocBlockKind as K, DocDocument, DocPos, DocSel};
    for offset in [0, "甲".len(), "甲乙".len()] {
        let mut doc = DocDocument::empty();
        let mut title = doc.new_block(K::Heading { level: 2 }, "甲乙");
        title.folded = true;
        let id = title.id;
        let body = doc.new_block(K::Todo { done: true }, "原有待办");
        let body_id = body.id;
        let next = doc.new_block(K::Heading { level: 2 }, "下一节");
        doc.blocks = vec![title, body, next];
        let (_fixture, mut rt) = layout_test_runtime(doc.clone(), (1280., 943.));
        rt.update(|s, _| s.editor.active.core.set_head(DocPos::new(id, offset), false));
        press(&mut rt, Key::Enter);
        let core = &rt.state.editor.active.core;
        let head = core.sel.head;
        assert_eq!(core.sel, DocSel::caret(DocPos::new(head.block, 0)));
        assert!(rt.find("doc-caret").is_some(), "offset {offset}: caret must be mounted");
        let row = rect(&rt, &format!("doc-text-{}", head.block));
        let caret = rect(&rt, "doc-caret");
        assert!((row[1] - caret[1]).abs() < 2., "offset {offset}: {row:?} {caret:?}");
        if offset == "甲乙".len() {
            assert_eq!(core.doc.blocks[1].id, body_id, "folded section keeps its original body");
            assert_eq!(core.doc.blocks[2].id, head.block);
            assert_eq!(core.block(head.block).unwrap().kind, K::Heading { level: 2 });
        }
        let expected = format!("新{}", &"甲乙"[offset..]);
        type_text(&mut rt, "新");
        assert_eq!(rt.state.editor.active.core.block(head.block).unwrap().text.text, expected);
        command(&mut rt, 'z', false);
        command(&mut rt, 'z', false);
        assert_eq!(rt.state.editor.active.core.doc, doc);
        assert_eq!(rt.state.editor.active.core.sel.head, DocPos::new(id, offset));
    }
}

#[test]
fn editor_audit_drag_then_enter_edits_moved_block_in_both_modes() {
    use crate::doc_core::{DocBlockKind as K, DocPos};
    {
        let fixture = Fixture::new();
        let mut state = State::from_root(fixture.0.clone());

            state.choose_mode(WorkspaceMode::Document);

        let doc = &mut state.editor.active.core.doc;
        let table = doc.new_block(K::Table(crate::table_data::TableData::default()), "");
        let source = doc.new_block(K::Todo { done: true }, "拖走的待办");
        let target = doc.new_block(K::Bullet, "目标");
        let (table_id, source_id, target_id) = (table.id, source.id, target.id);
        doc.blocks = vec![table, source.clone(), target.clone()];
        state.editor.active.core.dirty = true;
        crate::doc_editor::sync_to_state(&mut state);
        let mut rt = runtime(state, (1420., 1046.));
        rt.update(|s, tx| crate::doc_tables::begin(s, table_id, 0, 0, tx));
        let (x, y) = rt.find(&format!("doc-text-{source_id}")).unwrap();
        rt.pointer_move(x, y);
        rt.frame(0.05);
        let (sx, sy) = rt.find(&format!("doc-handle-{source_id}")).unwrap();
        let [x, y, _, h] = rect(&rt, &format!("doc-blk-{target_id}"));
        rt.pointer_down(sx, sy);
        rt.pointer_move(x + 16., y + h * 0.8);
        rt.frame(0.05);
        rt.pointer_up(x + 16., y + h * 0.8);
        rt.frame(0.05);
        let core = &rt.state.editor.active.core;
        assert_eq!(core.doc.blocks[1..], [target, source.clone()]);
        assert_eq!(core.sel.head, DocPos::new(source_id, source.text.len()), "");
        press(&mut rt, Key::Enter);
        type_text(&mut rt, "继续");
        let next = &rt.state.editor.active.core.doc.blocks[3];
        assert_eq!(next.kind, K::Todo { done: false });
        assert_eq!(next.text.text, "继续");
    }
}

#[test]
fn editor_audit_every_kind_moves_with_its_payload_and_round_trips() {
    use crate::doc_core::{DocBlockKind as K, DocCore, DocDocument, DocPos};
    for kind in [
        K::Text, K::Heading { level: 1 }, K::Heading { level: 3 }, K::Bullet,
        K::Ordered { start: Some(7) }, K::Todo { done: true }, K::Quote,
        K::Callout { emoji: "💡".into(), palette: "blue".into() },
        K::Code { lang: "Rust".into(), wrap: false }, K::Divider,
        K::Image { src: "img.png".into(), caption: "图".into(), width: Some(42.) },
        K::Table(crate::table_data::TableData::default()),
    ] {
        for after in [false, true] {
            let mut doc = DocDocument::empty();
            let mut moved = doc.new_block(kind.clone(), if kind.has_text() { "待移动📝" } else { "" });
            if kind.can_nest() || kind.is_container() {
                moved.children.push(doc.new_block(K::Todo { done: false }, "子待办"));
            }
            let dest = doc.new_block(K::Heading { level: 1 }, "目标节");
            let moved_id = moved.id;
            let dest_id = dest.id;
            let boundary = doc.new_block(K::Heading { level: 1 }, "边界");
            doc.blocks = if after { vec![moved.clone(), dest, boundary] }
                else { vec![dest, boundary, moved.clone()] };
            let mut core = DocCore::new(doc.clone());
            core.set_head(DocPos::new(dest_id, 0), false);
            assert!(core.move_block(moved_id, dest_id, after), "{kind:?}, after={after}");
            assert_eq!(core.doc.blocks[usize::from(after)], moved);
            let changed = core.doc.clone();
            let serialized = crate::file_format::write_document_body(&changed).unwrap();
            let mut reopened = DocDocument::empty();
            reopened.blocks.clear();
            crate::file_format::read_document_body(&serialized, &mut reopened).unwrap();
            assert_eq!(reopened.blocks, changed.blocks);
            assert!(core.undo());
            assert_eq!(core.doc, doc);
            assert!(core.redo());
            assert_eq!(core.doc, changed);
        }
    }
}

#[test]
fn editor_audit_enter_at_unicode_boundaries_and_rendered_line_breaks() {
    use crate::doc_core::{DocBlockKind as K, DocDocument, DocPos};
    for kind in [K::Text, K::Heading { level: 1 }, K::Bullet, K::Ordered { start: Some(8) },
        K::Todo { done: true }, K::Code { lang: "Rust".into(), wrap: true }, K::Quote,
        K::Callout { emoji: "💡".into(), palette: "blue".into() }] {
        for offset in [0, "甲".len(), "甲📝".len()] {
            let mut doc = DocDocument::empty();
            let block = doc.new_block(if kind.is_container() { K::Text } else { kind.clone() }, "甲📝");
            let id = block.id;
            doc.blocks = vec![if kind.is_container() { doc.new_container(kind.clone(), block) } else { block }];
            let (_fixture, mut rt) = layout_test_runtime(doc.clone(), (1000., 736.));
            rt.update(|s, _| s.editor.active.core.set_head(DocPos::new(id, offset), false));
            press(&mut rt, Key::Enter);
            let core = &rt.state.editor.active.core;
            let head = core.sel.head;
            let row = rect(&rt, &format!("doc-text-{}", head.block));
            let caret = rect(&rt, "doc-caret");
            if matches!(kind, K::Code { .. }) {
                assert_eq!(head, DocPos::new(id, offset + 1));
                assert!(caret[1] >= row[1] + caret[3] - 2., "{kind:?}/{offset}: {caret:?}, {row:?}");
            } else {
                assert_eq!(head.offset, 0);
                assert_eq!(core.block(head.block).unwrap().text.text, &"甲📝"[offset..]);
                let expected_kind = if kind.is_container() { K::Text }
                    else if offset == 0 { kind.clone() } else { kind.resets_on_enter_split() };
                assert_eq!(core.block(head.block).unwrap().kind, expected_kind);
                assert!((caret[1] - row[1]).abs() < 2., "{kind:?}/{offset}");
                if kind.is_container() { assert_eq!(core.parent_of(head.block).unwrap().kind, kind); }
            }
            assert!((caret[0] - row[0]).abs() < 2., "{kind:?}/{offset}");
            type_text(&mut rt, "续");
            let text = &rt.state.editor.active.core.block(head.block).unwrap().text.text;
            assert!(text[head.offset..].starts_with("续"));
            command(&mut rt, 'z', false);
            command(&mut rt, 'z', false);
            assert_eq!(rt.state.editor.active.core.doc, doc, "{kind:?}/{offset}");
        }
    }
}

#[test]
fn editor_audit_repeated_breaks_keep_caret_inside_viewport() {
    use crate::doc_core::{DocBlockKind as K, DocPos};
    {
        for code in [false, true] {
            let fixture = Fixture::new();
            let mut state = State::from_root(fixture.0.clone());

                state.choose_mode(WorkspaceMode::Document);

            let doc = &mut state.editor.active.core.doc;
            let kind = if code { K::Code { lang: "Rust".into(), wrap: true } } else { K::Text };
            let b = doc.new_block(kind, "字");
            let id = b.id;
            doc.blocks = vec![b];
            state.editor.active.focused = true;
            state.editor.active.core.set_head(DocPos::new(id, "字".len()), false);
            let mut rt = runtime(state, (1100., 530.));
            for _ in 0..25 {
                rt.key(KeyEvent { key: Key::Enter, mods: Mods { shift: !code, ..Default::default() } });
                rt.frame(0.02);
            }
            for _ in 0..20 { rt.frame(1./60.); }
            let caret = rect(&rt, "doc-caret");
            let vp = rt.state.editor.active.viewport_rect.unwrap();
            assert!(caret[1] >= vp[1] - 1. && caret[1] + caret[3] <= vp[1] + vp[3] + 1.,
                ", code={code}, caret={caret:?}, viewport={vp:?}");
        }
    }
}

#[test]
fn editor_audit_heading_drop_respects_foreign_sections_and_indicator() {
    use crate::doc_core::{DocBlockKind as K, DocDocument, DocPos};
    let mut doc = DocDocument::empty();
    let source = doc.new_block(K::Heading { level: 1 }, "源");
    let destination = doc.new_block(K::Heading { level: 2 }, "目标");
    let body = doc.new_block(K::Bullet, "目标正文");
    let (src, dst, text) = (source.id, destination.id, body.id);
    let caret = DocPos::new(text, "目标".len());
    doc.blocks = vec![destination, body, doc.new_block(K::Heading { level: 1 }, "分隔"),
        source, doc.new_block(K::Todo { done: true }, "源待办")];
    let (_fixture, mut rt) = layout_test_runtime(doc.clone(), (1280., 943.));
    rt.update(|s, _| s.editor.active.core.set_head(caret, false));
    let (x, y) = rt.find(&format!("doc-text-{src}")).unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.05);
    let (sx, sy) = rt.find(&format!("doc-handle-{src}")).unwrap();
    let [bx, by, _, bh] = rect(&rt, &format!("doc-blk-{text}"));
    rt.pointer_down(sx, sy);
    rt.pointer_move(bx + 8., by + bh * 0.2);
    rt.frame(0.05);
    assert!(rt.find("doc-drop-indicator").is_none(), "cannot claim the target heading's body");
    rt.pointer_up(bx + 8., by + bh * 0.2);
    assert_eq!(rt.state.editor.active.core.doc, doc);
    assert_eq!(rt.state.editor.active.core.sel.head, caret);
    let [dx, dy, _, dh] = rect(&rt, &format!("doc-blk-{dst}"));
    rt.pointer_move(x, y);
    rt.frame(0.05);
    rt.pointer_down(sx, sy);
    rt.pointer_move(dx + 8., dy + dh * 0.8);
    rt.frame(0.05);
    let indicator = rect(&rt, "doc-drop-indicator");
    assert!((indicator[1] + indicator[3] - by - bh).abs() < 1.5);
    rt.pointer_up(dx + 8., dy + dh * 0.8);
    rt.frame(0.05);
    assert_eq!(rt.state.editor.active.core.doc.blocks.iter().map(|b| b.id).collect::<Vec<_>>(),
        [dst, text, src, doc.blocks[4].id, doc.blocks[2].id]);
    command(&mut rt, 'z', false);
    assert_eq!(rt.state.editor.active.core.doc, doc);
    assert_eq!(rt.state.editor.active.core.sel.head, caret);
}

#[test]
fn editor_audit_nested_caret_remains_visible_after_move_fold_and_enter() {
    use crate::doc_core::{DocBlockKind as K, DocCore, DocDocument, DocPos};
    let mut doc = DocDocument::empty();
    let item = doc.new_block(K::Bullet, "要移动");
    let mut target = doc.new_block(K::Heading { level: 1 }, "折叠目标");
    target.folded = true;
    let last = doc.new_block(K::Text, "");
    let (src, dst, tail) = (item.id, target.id, last.id);
    doc.blocks = vec![item, target, last];
    let mut core = DocCore::new(doc.clone());
    let midway = DocPos::new(src, "要".len());
    core.set_head(midway, false);
    assert!(core.move_block(src, dst, true));
    assert_eq!(core.sel.head, midway);
    assert!(core.units().iter().any(|u| u.id == src));
    assert!(core.undo());
    assert_eq!(core.doc, doc);
    assert_eq!(core.ensure_trailing_empty_paragraph(), DocPos::new(tail, 0));
    assert!(core.units().iter().any(|u| u.id == tail));
    core.set_head(DocPos::new(tail, 0), false);
    core.toggle_fold(dst);
    assert_eq!(core.sel.head, DocPos::new(dst, core.len_of(dst)));
    assert!(core.exit_block_below());
    assert!(core.units().iter().any(|u| u.id == core.sel.head.block));

    let mut parent = core.doc.new_block(K::Bullet, "上级");
    let child = core.doc.new_block(K::Todo { done: false }, "");
    let id = child.id;
    parent.children.push(child);
    core.doc.blocks = vec![parent];
    core.set_head(DocPos::new(id, 0), false);
    let original = core.doc.clone();
    core.enter();
    assert_eq!(core.sel.head, DocPos::new(id, 0));
    assert!(core.parent_of(id).is_none());
    assert!(core.undo());
    assert_eq!(core.doc, original);
    assert!(core.redo());
    assert!(core.parent_of(id).is_none());
}

#[test]
fn editor_audit_folded_rows_release_their_drag_handles() {
    use crate::doc_core::DocBlockKind as K;
    {
        let fixture = Fixture::new();
        let mut state = State::from_root(fixture.0.clone());

            state.choose_mode(WorkspaceMode::Document);

        let doc = &mut state.editor.active.core.doc;
        let title = doc.new_block(K::Heading { level: 2 }, "折叠");
        let next = doc.new_block(K::Heading { level: 2 }, "另一节");
        let (fold, next_id) = (title.id, next.id);
        doc.blocks = vec![title, doc.new_block(K::Todo { done: true }, "隐藏"), doc.new_block(K::Text, "隐藏"), next];
        state.editor.active.core.dirty = true;
        crate::doc_editor::sync_to_state(&mut state);
        let mut rt = runtime(state, (1420., 1046.));
        let arrow = format!("fold-{fold}");
        let opacity = |rt: &Runtime<State>| rt.elements().into_iter()
            .find(|element| element.key.as_deref() == Some(&arrow)).unwrap().opacity;
        assert!(opacity(&rt) < 0.01, "");
        let (x, y) = rt.find(&format!("doc-text-{fold}")).unwrap();
        rt.pointer_move(x, y);
        for _ in 0..12 { rt.frame(1. / 60.); }
        assert!(opacity(&rt) > 0.99, "悬停标题时应显示箭头，");
        let [left, top, width, height] = rect(&rt, &arrow);
        let mid_y = top + height / 2.;
        let text_left = rect(&rt, &format!("doc-text-{fold}"))[0];
        for x in [(left + width + text_left) / 2., left + width / 2.] {
            rt.pointer_move(x, mid_y);
            for _ in 0..12 { rt.frame(1. / 60.); }
            assert!(opacity(&rt) > 0.99, ", x={x}");
        }
        tap(&mut rt, &arrow);
        assert!(rt.state.editor.active.core.block(fold).unwrap().folded);
        let (x, y) = rt.find(&format!("doc-text-{next_id}")).unwrap();
        rt.pointer_move(x, y);
        for _ in 0..12 { rt.frame(1. / 60.); }
        assert!(opacity(&rt) < 0.01, "");
        assert!(rt.find(&format!("doc-handle-{next_id}")).is_some(), "");
    }
}

#[test]
fn container_conversion_preserves_rich_text_tables_and_nested_children() {
    use crate::doc_core::{DocBlockKind as K, DocCore, DocDocument, DocPos, DocSel};
    let mut doc = DocDocument::empty();
    let mut first = doc.new_block(K::Text, "保留格式");
    first.text.runs[0].marks.bold = true;
    let nested = doc.new_block(K::Bullet, "嵌套列表");
    first.children.push(nested);
    let second = doc.new_block(K::Text, "第二段");
    let table = doc.new_block(K::Table(crate::table_data::TableData::default()), "");
    let original_children = vec![first.clone(), table, second];
    let mut quote = doc.new_container(K::Quote, first.clone());
    quote.children = original_children.clone();
    let outer = quote.id;
    doc.blocks = vec![quote];
    let mut core = DocCore::new(doc);
    core.include_title = false;
    core.sel = DocSel::caret(DocPos::new(first.id, "保留".len()));
    let before = core.doc.clone();
    let selection = core.sel;
    core.turn_into(&[outer], K::Callout { emoji: "💡".into(), palette: "orange".into() });
    assert_eq!(core.doc.blocks[0].children, original_children);
    core.turn_into(&[outer], K::Text);
    assert_eq!(core.doc.blocks, original_children);
    assert_eq!(core.sel, selection);
    assert!(core.undo());
    assert!(core.undo());
    assert_eq!(core.doc, before);
}

#[path = "editor_regression.rs"]
mod editor_regression;

#[test]
fn integrated_windows_chrome_reserves_caption_space_and_keeps_toolbar_actions() {
    for mode in [WorkspaceMode::Document, WorkspaceMode::Whiteboard] {
        for width in [1000., 1280.] {
            for scale in [1_f32, 1.25, 1.5, 2.] {
                let f = Fixture::new();
                let mut state = State::from_root(f.0.clone());
                state.choose_mode(mode);
                let mut rt = runtime(state, (width, 736.));
                let mut chrome = rune::ChromeInsets::default();
                chrome.height = crate::ui::CHROME_HEIGHT;
                chrome.trailing = (rune::Titlebar::CAPTION_BUTTON_WIDTH * scale).round() / scale * 3.;
                rt.set_chrome_insets(chrome);
                for collapsed in [false, true] {
                    rt.update(|s, tx| { s.sidebar_collapsed = collapsed; tx.instant(); });
                    rt.frame(1.);
                    let page = rect(&rt, "editor-surface");
                    assert_eq!(page[1], 0.);
                    assert_eq!(page[0] + page[2], width);
                    assert_eq!(page[3], 736.);
                    assert!(rect(&rt, "editor-viewport")[1] >= chrome.height);
                    for key in ["editor-new-page", if mode == WorkspaceMode::Document { "doc-more" } else { "board-more" }] {
                        let r = rect(&rt, key);
                        assert!(r[0] + r[2] < width - chrome.trailing, "{key}: {r:?}");
                        assert!(r[1] >= 0. && r[1] + r[3] <= chrome.height);
                    }
                    let bar = rect(&rt, "editor-toolbar");
                    let x = rect(&rt, "editor-new-page")[0] - 40.;
                    rt.pointer_down(x, bar[1] + 17.);
                    assert!(rt.take_titlebar_action().is_some(), "empty toolbar must drag the window");
                    rt.pointer_up(x, bar[1] + 17.);
                    rt.frame(0.5);
                    tap(&mut rt, "editor-new-page");
                    assert!(rt.take_titlebar_action().is_none(), "new page must not drag the window");
                    assert!(rt.state.library_dialogs.new_page.is_some());
                    press(&mut rt, Key::Escape);
                    rt.frame(0.5);
                    if collapsed {
                        tap(&mut rt, "toggle-sidebar");
                        assert!(!rt.state.sidebar_collapsed, "caption drag regions must not cover the restore button");
                        rt.frame(1.);
                    }
                }
                rt.update(|s, tx| { s.sidebar_collapsed = false; tx.instant(); });
                rt.frame(1.);
                tap(&mut rt, "settings");
                rt.frame(1.);
                assert_eq!(rect(&rt, "settings-body")[1], 0.);
                assert!(rect(&rt, "settings-content")[1] >= chrome.height);
                assert!(rect(&rt, "settings-toolbar")[3] >= chrome.height);
            }
        }
    }
}

#[test]
fn whiteboard_draw_edit_and_reopen() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1280., 943.));
    rt.frame(1.);
    let [x, y, _, _] = rect(&rt, "board-surface");
    let scene = |rt: &Runtime<State>| rt.state.note().unwrap().board.clone().unwrap();
    let panels = |rt: &Runtime<State>| {
        assert!(rt.find("board-tools").is_some());
        assert!(rt.find("board-properties").is_some());
    };
    let idle = |rt: &Runtime<State>| {
        assert!(rt.find("board-tools").is_some());
        assert!(rt.find("board-properties").is_none());
    };
    idle(&rt);
    let draw = |rt: &mut Runtime<State>, a: f32, b: f32, c: f32, d: f32| {
        rt.pointer_down(x + a, y + b);
        rt.frame(0.02);
        let style_tool = rt.state.board.tool() != echo_board::Tool::Eraser;
        if style_tool { panels(rt); } else { idle(rt); }
        rt.pointer_move(x + c, y + d);
        rt.frame(0.02);
        if style_tool { panels(rt); } else { idle(rt); }
        rt.pointer_up(x + c, y + d);
        rt.frame(0.02);
    };
    tap(&mut rt, "tool-r");
    let [left, _, width, _] = rect(&rt, "board-properties");
    let start = left + width - x + 40.;
    draw(&mut rt, start, 210., start + 160., 300.);
    assert_eq!(scene(&rt).items.len(), 1);
    tap(&mut rt, "ink-2");
    tap(&mut rt, "board-fill");
    let rectangle = scene(&rt);
    draw(&mut rt, start + 70., 250., start + 120., 350.);
    assert_ne!(scene(&rt), rectangle);
    tap(&mut rt, "board-undo");
    assert_eq!(scene(&rt), rectangle);
    tap(&mut rt, "board-redo");
    press(&mut rt, Key::Escape);
    tap(&mut rt, "tool-t");
    draw(&mut rt, 450., 220., 450., 220.);
    assert_eq!(rect(&rt, "board-text")[0], x + 450.);
    type_text(&mut rt, "沿河");
    tap(&mut rt, "ink-3");
    tap(&mut rt, "board-size-2");
    panels(&rt);
    assert!(rt.state.board_text.focused);
    type_text(&mut rt, "散步");
    press(&mut rt, Key::Enter);
    assert!(rt.state.board_text.focused);
    assert_eq!(rt.state.board_text.text, "沿河散步\n");
    press(&mut rt, Key::Backspace);
    press(&mut rt, Key::Escape);
    assert_eq!(scene(&rt).items[1].text, "沿河散步");
    assert_eq!(scene(&rt).items[1].ink, 3);
    assert_eq!(scene(&rt).items[1].font, 28.);
    rt.pointer_down(x + 530., y + 370.);
    rt.frame(0.02);
    assert!(rt.state.board.marquee().is_none());
    assert!(rt.state.board.selected().is_empty());
    idle(&rt);
    rt.pointer_up(x + 530., y + 370.);
    rt.frame(0.02);
    idle(&rt);
    tap(&mut rt, "tool-p");
    draw(&mut rt, 220., 480., 400., 620.);
    assert_eq!(scene(&rt).items.len(), 3);
    tap(&mut rt, "tool-e");
    draw(&mut rt, 310., 540., 310., 570.);
    assert_eq!(scene(&rt).items.len(), 2);
    tap(&mut rt, "zoom-in");
    let saved = scene(&rt);
    let svg = saved.svg();
    assert!(svg.contains("<polygon") && svg.contains("沿河散步</text>"));
    let board = rt.state.current.clone();
    rt.update(|s, _| { s.create_doc_note("工作", None); });
    assert_eq!(rt.state.mode, WorkspaceMode::Document);
    rt.update(|s, _| assert!(s.select_note(&board)));
    assert_eq!(scene(&rt), saved);
    // Run the same edit flush and library save as the window close handler.
    rt.update(|s, _| {
        s.finish_edit();
        s.save();
        assert!(!s.document_save_failed);
    });
    drop(rt);
    let reopened = State::from_root(f.0.clone());
    assert_eq!(reopened.current, board);
    assert_eq!(reopened.note().unwrap().board.as_ref(), Some(&saved));
}
