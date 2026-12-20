use super::*;
use crate::doc_core::{DocBlockKind, DocDocument, RichText};

fn library() -> (Fixture, State) {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.create_doc_note("工作", None);
    let template = s.note().unwrap().clone();
    for i in 0..42 {
        let mut page = template.clone();
        page.id = format!("found-{i:02}");
        page.title = format!("命中集合 {i:02}");
        page.updated = 50_000 - i;
        let doc = page.doc.as_mut().unwrap();
        doc.title = RichText::plain(&page.title);
        doc.blocks[0].text = RichText::plain("共享内容");
        s.notes.push(page);
    }
    s.save();
    assert!(!s.document_save_failed, "{:?}", s.message);
    (f, s)
}

fn matches(s: &mut State, query: &str) -> Vec<String> {
    s.query = TextEdit::new(query);
    crate::library_ui::search_ids(s)
}

#[test]
fn search_covers_container_text_folded_children_tables_and_boards() {
    let (_fixture, mut s) = library();
    let mut doc = DocDocument::empty();
    let mut quote = doc.new_block(DocBlockKind::Quote, "引文的独立内容");
    quote.folded = true;
    quote
        .children
        .push(doc.new_block(DocBlockKind::Text, "折叠段落 Résumé"));
    doc.blocks.push(quote);
    let callout = doc.new_block(
        DocBlockKind::Callout {
            emoji: "💡".into(),
            palette: "blue".into(),
        },
        "提示框中隐藏的关键字",
    );
    doc.blocks.push(callout);
    let mut table = crate::table_data::TableData::default();
    table.rows[2][2] = "字段编号 AaB123".into();
    let block = doc.new_block(DocBlockKind::Table(table), "");
    doc.blocks.push(block);
    let page = s.notes.iter_mut().find(|n| n.id == "found-01").unwrap();
    page.doc = Some(doc);
    page.preview = "摘要不含正文".into();
    let board = s.notes.iter_mut().find(|n| n.board.is_some()).unwrap();
    let board_id = board.id.clone();
    let mut item = echo_board::Item::new(echo_board::Kind::Text, [0., 0.], [200., 80.]);
    item.text = "Board 蓝图唯一".into();
    board.board.as_mut().unwrap().items.push(item);
    for query in [
        "引文的独立",
        "提示框中隐藏",
        "折叠段落 RÉSUMÉ",
        "  aAb123  ",
    ] {
        assert_eq!(matches(&mut s, query), ["found-01"], "{query}");
    }
    assert_eq!(matches(&mut s, "board 蓝图"), [board_id]);
    let trash = s.notes.iter_mut().find(|n| n.id == "found-00").unwrap();
    trash.notebook = "回收站".into();
    let last = s.notes.iter_mut().find(|n| n.id == "found-41").unwrap();
    last.title = "共享内容".into();
    let hits = matches(&mut s, "共享内容");
    assert_eq!(&hits[..2], ["found-41", "found-02"]);
    assert!(!hits.iter().any(|id| id == "found-00"));
}

#[test]
fn search_ime_and_arrow_keys_leave_document_text_and_selection_alone() {
    let (fixture, state) = library();
    drop(state);
    for english in [false, true] {
        for dark in [false, true] {
            let root = fixture.0.clone();
            let size = (900., 520.);
            let spec = rune::AppSpec {
                on_key: Some(crate::key),
                poll: Some(crate::poll),
                ..rune::AppSpec::new("Search IME", size, State::new, crate::ui::view)
            };
            let mut rt = rune::App::new(spec)
                .init(move || {
                    let mut s = State::from_root(root);
                    s.language = if english {
                        crate::i18n::Language::English
                    } else {
                        crate::i18n::Language::Chinese
                    };
                    s.sidebar_material.mode = if dark {
                        crate::material::LookMode::Dark
                    } else {
                        crate::material::LookMode::Light
                    };
                    s
                })
                .on_ime(crate::doc_editor::on_ime)
                .headless_runtime(size, Env::new(false, 1.));
            rt.frame(0.1);
            assert_eq!(rt.state.mode, WorkspaceMode::Document);
            let original = rt.state.editor.active.core.doc.clone();
            let caret = rt.state.editor.active.core.sel;
            command(&mut rt, 'k', false);
            rt.frame(0.4);
            let panel = rect(&rt, "library-search-dialog");
            assert!(
                panel[0] >= 0.
                    && panel[1] >= 0.
                    && panel[0] + panel[2] <= 900.
                    && panel[1] + panel[3] <= 520.
            );
            rt.ime(rune::Ime::Preedit("ming".into(), Some((4, 4)), Vec::new()));
            rt.frame(0.02);
            assert!(rt.state.query.is_composing());
            assert!(rt.state.query.text.is_empty());
            press(&mut rt, Key::Down);
            rt.ime(rune::Ime::Commit("命中".into()));
            rt.frame(0.02);
            assert_eq!(rt.state.query.text, "命中");
            assert_eq!(crate::library_ui::search_ids(&rt.state).len(), 42);
            assert_eq!(rect(&rt, "library-search-dialog"), panel);
            assert_eq!(rt.state.editor.active.core.doc, original);
            assert_eq!(rt.state.editor.active.core.sel, caret);
            press(&mut rt, Key::Escape);
            assert!(!rt.state.search_open);
            assert!(rt.state.query.text.is_empty());
        }
    }
}

#[test]
fn new_search_term_resets_the_scrolled_selection_even_when_matches_stay_the_same() {
    let (_fixture, s) = library();
    let mut rt = runtime(s, (1000., 736.));
    command(&mut rt, 'k', false);
    type_text(&mut rt, "命中");
    rt.frame(0.5);
    for _ in 0..18 {
        press(&mut rt, Key::Down);
    }
    rt.frame(0.5);
    let [_, top, _, h] = rect(&rt, "search-results");
    let [_, selected, _, row] = rect(&rt, "search-result-found-18");
    assert!(
        selected >= top - 0.1 && selected + row <= top + h + 0.1,
        "keyboard selection on screen"
    );
    type_text(&mut rt, "集");
    rt.frame(0.5);
    let first = rect(&rt, "search-result-found-00");
    assert!(
        (first[1] - top).abs() < 0.1,
        "first row {} vs viewport {top}",
        first[1]
    );
    press(&mut rt, Key::PageDown);
    press(&mut rt, Key::PageDown);
    type_text(&mut rt, " ");
    rt.frame(0.3);
    assert!((rect(&rt, "search-result-found-00")[1] - top).abs() < 0.1);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.current, "found-00");
}

#[test]
fn search_row_keys_survive_replacing_the_query_and_scrolling_by_mouse() {
    let (_fixture, s) = library();
    let mut rt = runtime(s, (1000., 736.));
    command(&mut rt, 'k', false);
    type_text(&mut rt, "命中集合 1");
    rt.frame(0.5);
    assert_eq!(crate::library_ui::search_ids(&rt.state).len(), 10);
    assert!(rt.find("search-result-found-10").is_some());
    command(&mut rt, 'a', false);
    type_text(&mut rt, "命中集合 2");
    rt.frame(0.5);
    assert_eq!(crate::library_ui::search_ids(&rt.state).len(), 10);
    assert!(rt.find("search-result-found-10").is_none());
    let [x, y, w, h] = rect(&rt, "search-results");
    rt.wheel(x + w / 2., y + h / 2., -600.);
    rt.frame(0.5);
    let last = rect(&rt, "search-result-found-29");
    assert!(last[1] + last[3] <= y + h + 0.1);
    tap(&mut rt, "search-result-found-29");
    assert!(!rt.state.search_open);
    assert_eq!(rt.state.current, "found-29");
    command(&mut rt, 'k', false);
    rt.frame(0.5);
    assert!(rt.state.query.text.is_empty());
    let first = crate::library_ui::search_ids(&rt.state)[0].clone();
    assert!((rect(&rt, &format!("search-result-{first}"))[1] - y).abs() < 0.1);
}

#[test]
fn search_and_copy_use_the_same_ordered_numbers_and_container_text() {
    let mut doc = DocDocument::empty();
    let mut container = doc.new_block(DocBlockKind::Quote, "自己的内容");
    for (start, text) in [(Some(8), "甲"), (None, "乙"), (Some(4), "丙"), (None, "丁")] {
        container
            .children
            .push(doc.new_block(DocBlockKind::Ordered { start }, text));
    }
    let expected = "自己的内容\n8. 甲\n9. 乙\n4. 丙\n5. 丁";
    assert_eq!(crate::doc_core::block_plain_text(&container), expected);
    doc.blocks = vec![container];
    for line in expected.lines() {
        assert!(doc.any_plain_line(|candidate| candidate == line));
    }
}

#[test]
fn search_opens_an_offscreen_child_in_its_tree_without_expanding_the_child_itself() {
    for stacked in [false, true] {
        let (_fixture, mut s) = library();
        s.pane_widths.stacked = stacked;
        s.notes
            .iter_mut()
            .find(|n| n.id == "found-40")
            .unwrap()
            .parent_id = Some("found-39".into());
        s.notes
            .iter_mut()
            .find(|n| n.id == "found-41")
            .unwrap()
            .parent_id = Some("found-40".into());
        s.save();
        let mut rt = runtime(s, (1000., 736.));
        command(&mut rt, 'k', false);
        type_text(&mut rt, "命中集合 40");
        press(&mut rt, Key::Enter);
        rt.frame(0.5);
        assert_eq!(rt.state.current, "found-40");
        assert!(rt.state.tree_expanded.contains("found-39"));
        assert!(!rt.state.tree_expanded.contains("found-40"));
        let [_, top, _, height] = rect(&rt, "notes-scroll");
        let [_, y, _, h] = rect(&rt, "note-found-40");
        assert!(
            y >= top - 0.1 && y + h <= top + height + 0.1,
            "selected page offscreen {y}"
        );
        assert!(rt.find("note-found-41").is_none());
    }
}

#[test]
fn search_mounts_only_the_viewport_and_pages_by_keyboard() {
    let (_fixture, s) = library();
    let mut rt = runtime(s, (900., 520.));
    command(&mut rt, 'k', false);
    type_text(&mut rt, "命中");
    rt.frame(0.5);
    let row = rect(&rt, "search-result-found-00")[3];
    let [_, top, _, height] = rect(&rt, "search-results");
    let size = (height / row).round() as usize;
    let mounted = rt
        .elements()
        .iter()
        .filter(|el| {
            el.key
                .as_deref()
                .is_some_and(|key| key.starts_with("search-result-"))
        })
        .count();
    assert!(mounted <= size * 3 + 2, "mounted {mounted} for {size} rows");
    for _ in 0..4 {
        press(&mut rt, Key::PageDown);
    }
    press(&mut rt, Key::PageUp);
    rt.frame(0.4);
    let target = format!("found-{:02}", size * 3);
    let [_, y, _, h] = rect(&rt, &format!("search-result-{target}"));
    assert!(y >= top - 0.1 && y + h <= top + height + 0.1);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.current, target);
}

#[test]
fn search_keeps_the_query_when_a_file_moves_and_clears_the_alert_on_retry() {
    let (f, _state) = library();
    for english in [false, true] {
        for dark in [false, true] {
            let mut state = State::from_root(f.0.clone());
            state.language = if english {
                crate::i18n::Language::English
            } else {
                crate::i18n::Language::Chinese
            };
            state.sidebar_material.mode = if dark {
                crate::material::LookMode::Dark
            } else {
                crate::material::LookMode::Light
            };
            assert!(state.select_note("found-04"));
            let original = state.current.clone();
            let mut rt = runtime(state, (900., 520.));
            command(&mut rt, 'k', false);
            type_text(&mut rt, "命中集合 32");
            rt.frame(0.4);
            let panel = rect(&rt, "library-search-dialog");
            let path = fixture_note_file(&f, "found-32");
            let moved = f.0.join("moved.md");
            std::fs::rename(&path, &moved).unwrap();
            press(&mut rt, Key::Enter);
            assert!(rt.state.search_open);
            assert_eq!(rt.state.current, original);
            assert_eq!(rt.state.query.text, "命中集合 32");
            let alert = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("search-open-error"))
                .expect("failure inside search dialog");
            assert_eq!(alert.role, "alert");
            assert!(alert.label.as_deref().unwrap().contains(if english {
                "file"
            } else {
                "文件"
            }));
            assert!(
                alert.rect[1] >= panel[1]
                    && alert.rect[1] + alert.rect[3] <= panel[1] + panel[3] + 0.1
            );
            assert_eq!(rect(&rt, "library-search-dialog"), panel);
            std::fs::rename(&moved, &path).unwrap();
            press(&mut rt, Key::Enter);
            assert_eq!(rt.state.current, "found-32");
            assert!(!rt.state.search_open);
            assert!(rt.state.message.is_none());
            drop(rt);
        }
    }
}
