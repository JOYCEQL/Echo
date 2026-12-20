use super::*;
use crate::{doc_core::TITLE_ID, i18n::Language, material::LookMode, welcome};
use std::{fs, path::Path};

fn launch_error(root: &Path) -> StartupError {
    match State::try_from_root(root.to_owned()) {
        Ok(_) => panic!("a damaged library must not start a new session"),
        Err(error) => error,
    }
}

#[test]
fn invalid_settings_never_seed_or_overwrite_a_library() {
    for (settings, key) in [
        ("{", "Invalid settings"),
        (r#"{"ui_language":"?"}"#, "ui_language"),
        (
            r#"{"sidebar_material_light":"{"}"#,
            "sidebar_material_light",
        ),
        (
            r#"{"ui_language":"zh-CN","sidebar_material_light":"{\"grain\":101}"}"#,
            "grain",
        ),
        (r#"{"document_outlines":"{}"}"#, "document_outlines"),
        (r#"{"pane_widths_light":"bad"}"#, "pane_widths_light"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("首次 打开");
        let metadata = root.join(".echo");
        fs::create_dir_all(&metadata).unwrap();
        let file = metadata.join("settings.json");
        fs::write(&file, settings).unwrap();
        let error = launch_error(&root);
        assert!(matches!(error, StartupError::Settings(_, _)));
        let (title, message) = error.description(&root);
        assert!(message.contains(key), "{message}");
        assert!(message.contains(".echo/settings.json"));
        assert!(message.contains("首次 打开"));
        if settings.contains("zh-CN") {
            assert_eq!(title, "Echo 无法打开资料库");
        }
        assert_eq!(fs::read_to_string(file).unwrap(), settings);
        for rel in [
            ".echo/index.json",
            ".echo/transaction.json",
            "Documents",
            "Boards",
            "images/welcome-walk.png",
            "images/welcome-coast.jpg",
        ] {
            assert!(!root.join(rel).exists(), "{rel}");
        }
    }
}

#[test]
fn startup_failure_preserves_existing_notes_and_can_be_retried_after_repair() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("中文 空格 📖");
    let id = {
        let mut s = State::from_root(root.clone());
        let id = s.create_doc_note("Work", None);
        s.editor.active.core.insert_text("Keep me");
        crate::doc_editor::sync_to_state(&mut s);
        id
    };
    let index = root.join(".echo/index.json");
    let content = fs::read(&index).unwrap();
    fs::write(&index, "{").unwrap();
    let error = launch_error(&root);
    assert!(matches!(error, StartupError::Open(_)));
    let (_, message) = error.description(&root);
    assert!(message.contains("Invalid library index"));
    assert!(message.contains("中文 空格 📖"));
    assert_eq!(fs::read(&index).unwrap(), b"{");
    fs::write(&index, content).unwrap();
    let reopened = State::from_root(root);
    assert_eq!(reopened.current, id);
    assert_eq!(reopened.note().unwrap().title, "Keep me");
    assert!(!reopened.show_welcome_actions);
}

#[test]
fn interrupted_setup_accepts_matching_artwork_but_preserves_conflicting_files() {
    for (language, name, bytes) in [
        (
            "en",
            "welcome-walk.png",
            include_bytes!("../assets/welcome-walk.png").as_slice(),
        ),
        (
            "zh-CN",
            "welcome-coast.jpg",
            include_bytes!("../assets/welcome-coast.jpg").as_slice(),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let store = Store::open(root.to_owned()).unwrap();
        store.set_preference("ui_language", language).unwrap();
        drop(store);
        let img = root.join("images").join(name);
        let mut other = bytes.to_vec();
        other[10] ^= 1;
        fs::write(&img, &other).unwrap();
        let error = launch_error(root);
        assert!(matches!(error, StartupError::Welcome(_, _)));
        assert!(error.description(root).1.contains(name));
        assert_eq!(fs::read(&img).unwrap(), other);
        assert!(!root.join(".echo/index.json").exists());
        fs::write(&img, bytes).unwrap();
        let fresh = State::from_root(root.to_owned());
        assert!(fresh.show_welcome_actions);
        assert_eq!(fresh.language.key(), language);
        assert_eq!(fresh.notes.len(), 2);
        assert_eq!(fresh.current, welcome::DOCUMENT_ID);
        assert_eq!(fs::read(&img).unwrap(), bytes);
    }
}

#[cfg(unix)]
#[test]
fn startup_artwork_never_follows_a_symlink_outside_the_library() {
    use std::os::unix::fs::symlink;
    for rel in [".echo", "images", "images/welcome-walk.png"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("library");
        let link = root.join(rel);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        let target = dir.path().join("external");
        if rel.ends_with(".png") {
            fs::write(&target, b"original").unwrap();
        } else {
            fs::create_dir(&target).unwrap();
        }
        symlink(&target, link).unwrap();
        let error = launch_error(&root);
        assert!(error.description(&root).1.contains("Symlinks"));
        if target.is_file() {
            assert_eq!(fs::read(&target).unwrap(), b"original");
        } else {
            assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
        }
    }
}

#[test]
fn first_page_guidance_is_a_placeholder_and_never_becomes_note_content() {
    for language in [Language::Chinese, Language::English] {
        for look in [LookMode::Light, LookMode::Dark] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("新建 笔记");
            let mut state = State::from_root(root.clone());
            state.sidebar_material.mode = look;
            state.pane_widths.documents = Some(540.);
            let mut rt = runtime(state, (1000., 736.));
            if language == Language::Chinese {
                tap(&mut rt, "welcome-language");
            }
            tap(&mut rt, "welcome-write");
            let id = rt.state.current.clone();
            let first = rt.state.editor.active.core.doc.blocks[0].id;
            let hint = language.text("按 Enter 写正文，笔记自动保存到本机。");
            let meta = rt.state.editor.active.text_layout(first).unwrap();
            assert!(meta.is_placeholder);
            assert_eq!(meta.display_text, hint);
            assert_eq!(meta.raw_len, 0);
            assert_eq!(rt.state.editor.active.core.sel.head.block, TITLE_ID);
            assert!(rt.ime_area.is_some());
            let title = if language == Language::Chinese {
                rt.update(|s, tx| {
                    assert!(crate::doc_editor::on_ime(
                        s,
                        &rune::Ime::Preedit("riji".into(), Some((4, 4)), vec![]),
                        tx
                    ));
                });
                rt.frame(0.02);
                assert!(rt.ime_area.is_some());
                rt.update(|s, tx| {
                    assert!(crate::doc_editor::on_ime(
                        s,
                        &rune::Ime::Commit("日记".into()),
                        tx
                    ));
                });
                rt.frame(0.02);
                "日记"
            } else {
                type_text(&mut rt, "My first note");
                "My first note"
            };
            assert_eq!(
                rt.state
                    .editor
                    .active
                    .text_layout(first)
                    .unwrap()
                    .display_text,
                hint
            );
            press(&mut rt, Key::Enter);
            assert_eq!(rt.state.editor.active.core.sel.head.block, first);
            let body = rt.state.editor.active.text_layout(first).unwrap();
            assert!(body.is_placeholder);
            assert_eq!(body.display_text, language.text("输入 / 或 、 插入模块"));
            assert!((body.rect[1] - meta.rect[1]).abs() < 0.5);
            assert!(rt.ime_area.is_some());
            let line = if language == Language::Chinese {
                "今天开始写作。"
            } else {
                "The first line."
            };
            type_text(&mut rt, line);
            assert!(!rt.state.editor.active.first_page_hint);
            drop(rt);
            let state = State::from_root(root.clone());
            assert_eq!(state.current, id);
            assert!(!state.show_welcome_actions);
            assert!(!state.editor.active.first_page_hint);
            assert_eq!(state.language, language);
            let doc = state.note().unwrap().doc.as_ref().unwrap();
            assert_eq!(doc.title.text, title);
            assert_eq!(doc.blocks.len(), 1);
            assert_eq!(doc.blocks[0].text.text, line);
            assert!(!doc.to_plain_text().contains(hint));
        }
    }
}

#[test]
fn first_page_hint_is_not_reused_when_returning_to_an_empty_draft() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = runtime(State::from_root(dir.path().to_owned()), (1000., 736.));
    tap(&mut rt, "welcome-write");
    let draft = rt.state.current.clone();
    assert!(rt.state.editor.active.first_page_hint);
    rt.update(|s, tx| {
        assert!(s.select_note(welcome::DOCUMENT_ID));
        assert!(s.select_note(&draft));
        assert!(!s.editor.active.first_page_hint);
        s.create_doc_note("Work", None);
        assert!(!s.editor.active.first_page_hint);
        tx.instant();
    });
}

#[test]
fn installer_open_does_not_consume_the_first_installed_session() {
    for action in ["install", "dismiss", "write", "board"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let mut state = State::from_root(root.clone());
        state.prepare_installation(true);
        let mut rt = runtime(state, (1000., 736.));
        assert!(rt.state.message.as_ref().unwrap().contains("Applications"));
        tap(&mut rt, "welcome-language");
        assert!(rt.state.message.as_ref().unwrap().contains("应用程序"));
        match action {
            "install" => {}
            "dismiss" => tap(&mut rt, "welcome-dismiss"),
            "write" => {
                tap(&mut rt, "welcome-write");
                type_text(&mut rt, "第一篇");
                press(&mut rt, Key::Enter);
                // Quit the installer copy while the next word is still being composed.
                for event in [
                    rune::Ime::Commit("路灯亮了。".into()),
                    rune::Ime::Preedit("wan".into(), Some((3, 3)), vec![]),
                ] {
                    rt.update(|s, tx| assert!(crate::doc_editor::on_ime(s, &event, tx)));
                    rt.frame(0.02);
                }
            }
            "board" => tap(&mut rt, "welcome-board-link"),
            _ => unreachable!(),
        }
        let selected = rt.state.current.clone();
        drop(rt);
        let mut installed = State::from_root(root.clone());
        installed.prepare_installation(false);
        assert_eq!(installed.current, selected);
        assert_eq!(installed.language, Language::Chinese);
        assert_eq!(installed.show_welcome_actions, action == "install");
        assert!(installed.message.is_none());
        assert!(!installed.welcome_after_install);
        drop(installed);
        let mut next = State::from_root(root);
        next.prepare_installation(false);
        assert!(!next.show_welcome_actions);
        if action == "write" {
            assert_eq!(next.current, selected);
            assert_eq!(next.notes.len(), 3);
            let doc = next.note().unwrap().doc.as_ref().unwrap();
            assert_eq!(doc.title.text, "第一篇");
            assert_eq!(doc.blocks.len(), 1);
            assert_eq!(doc.blocks[0].text.text, "路灯亮了。");
        }
    }
}

#[test]
fn changing_language_only_updates_the_active_installation_notice() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = State::from_root(dir.path().to_owned());
    s.message = Some("An unrelated error".into());
    s.prepare_installation(true);
    s.set_language(Language::Chinese);
    assert_eq!(s.message.as_deref(), Some("An unrelated error"));
    s.message = None;
    s.set_language(Language::English);
    assert!(s.message.is_none());
}
