//! Opt-in, isolated release measurements. Never opens the user's library.
use super::*;
use crate::doc_core::{DocBlockKind, DocDocument, DocPos, DocSel, NoteFormat};
use std::time::Instant;

fn report(label: &str, mut samples: Vec<f64>) {
    samples.sort_by(f64::total_cmp);
    println!("AUDIT {label} n={} median_ms={:.3} p95_ms={:.3} max_ms={:.3}",
        samples.len(), samples[samples.len()/2], samples[(samples.len()-1)*95/100], samples[samples.len()-1]);
}

fn isolated_library(count: usize) -> (Fixture, State) {
    let f = Fixture(std::env::temp_dir().join(format!("echo-perf-audit-{}", uid())));
    let mut store = crate::storage::Store::open(f.0.clone()).unwrap();
    let mut notes = crate::welcome::notes(crate::i18n::Language::English).unwrap();
    notes[0].doc.as_mut().unwrap().blocks.retain(|b| matches!(b.kind, DocBlockKind::Text));
    for i in 2..count {
        let mut n = notes[0].clone();
        n.id = format!("audit-{i}");
        n.title = format!("笔记 {i}");
        let doc = n.doc.as_mut().unwrap();
        doc.title = crate::doc_core::RichText::plain(&n.title);
        doc.blocks = vec![doc.new_block(DocBlockKind::Text, "用于测量实际笔记库的保存与导航开销。".repeat(40))];
        notes.push(n);
    }
    store.save_with_preferences(&notes, &notes[0].id, &[("book_order", notes[0].notebook.as_str())]).unwrap();
    (f, State::from_root(store.root.clone()))
}

#[test]
#[ignore = "release timing for paging through and scrolling temporary Markdown files"]
fn profile_reader_navigation() {
    for paragraphs in [20, 200, 1000] {
        let (_fixture, s) = isolated_library(2);
        let folder = tempfile::tempdir().unwrap();
        let paths = ["A", "B"].map(|name| {
            let path = folder.path().join(format!("{name}.md"));
            let mut source = format!("# {name}\n\n");
            for i in 0..paragraphs {
                source.push_str(&format!("{name} 第 {i} 段，**临时阅读** [链接](https://example.org/) 和 `code`。\n\n"));
            }
            std::fs::write(&path, source).unwrap();
            path
        });
        let mut rt = runtime(s, (1000., 736.));
        rt.drop_files(paths.into(), Some((600., 320.)));
        rt.frame(0.1);
        let mut timings: [Vec<f64>; 3] = Default::default();
        for i in 0..24 {
            let mut measure = |index: usize, event: fn(&mut Runtime<State>)| {
                let start = Instant::now();
                event(&mut rt);
                if i >= 4 { timings[index].push(start.elapsed().as_secs_f64() * 1000.); }
            };
            measure(0, |rt| tap(rt, "reader-next"));
            measure(1, |rt| { rt.update(|_, tx| tx.instant()); rt.frame(0.016); });
            measure(2, |rt| { rt.wheel(500., 320., -96.); rt.frame(0.016); });
            if i == 2 || i == 3 {
                let name = if i == 2 { "B.md" } else { "A.md" };
                let elements = rt.elements();
                assert!(elements.iter().any(|e| e.text.as_deref() == Some(name) && e.visible[3] > 0.));
                assert!(rect(&rt, "reader-page")[1] < 0.);
                if i == 2 { println!("MOUNT paragraphs={paragraphs} nodes={}", elements.len()); }
            }
            // Start each trip at the top, including when the reader remembers each file.
            rt.update(|_, tx| tx.scroll_to_instant("reader-scroll", 0., 0.));
            rt.frame(0.016);
        }
        for (event, times) in ["next", "frame", "wheel"].into_iter().zip(timings) {
            report(&format!("reader_{event} paragraphs={paragraphs}"), times);
        }
    }
}

#[test]
#[ignore = "release timing for first opening and continuous scrolling in the temporary reader"]
fn profile_reader_scrolling() {
    let (_fixture, s) = isolated_library(2);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("long.md");
    let source: String = (0..3000).map(|i|
        format!("第 {i} 行，**临时阅读** [链接](https://example.org/) 和 `code`。\n\n")
    ).collect();
    std::fs::write(&path, source).unwrap();
    let mut rt = runtime(s, (1000., 736.));
    let start = Instant::now();
    rt.drop_files(vec![path], Some((500., 320.)));
    rt.frame(0.016);
    report("reader_first paragraphs=3000", vec![start.elapsed().as_secs_f64() * 1000.]);
    let mut times = Vec::new();
    for i in 0..300 {
        let start = Instant::now();
        rt.wheel(500., 320., -152.);
        rt.frame(0.016);
        let ms = start.elapsed().as_secs_f64() * 1000.;
        if i >= 20 { times.push(ms); }
    }
    assert!(rect(&rt, "reader-page")[1] < -40_000.);
    assert!(rt.elements().iter().any(|e| e.visible[3] > 0. &&
        e.text.as_ref().is_some_and(|t| t.starts_with("第 1200 行"))));
    report("reader_continuous paragraphs=3000", times);
}

#[test]
#[ignore = "release timing for search results, keyboard navigation and long documents"]
fn profile_library_search() {
    for (pages, blocks) in [(20, 10), (500, 10), (2000, 2), (2, 10_000)] {
        let (_fixture, mut s) = isolated_library(2);
        // The library is already resident when search opens. Only the two starter
        // pages need files here. The test never selects or saves a generated page.
        let mut template = s.notes[0].clone();
        template.preview = "开头摘要".into();
        let doc = template.doc.as_mut().unwrap();
        doc.blocks.clear();
        for _ in 0..blocks {
            let row = doc.new_block(DocBlockKind::Text, "长文末尾连续输入测试".repeat(10));
            doc.blocks.push(row);
        }
        doc.blocks.last_mut().unwrap().text = crate::doc_core::RichText::plain("琥珀 Amber");
        for i in 0..pages {
            let mut page = template.clone();
            page.id = format!("search-{i}");
            page.title = format!("样本 {i:04}");
            page.doc.as_mut().unwrap().title = crate::doc_core::RichText::plain(&page.title);
            page.updated = i as i64;
            s.notes.push(page);
        }
        let mut rt = runtime(s, (1000., 736.));
        let mut timings: [Vec<f64>; 6] = Default::default();
        for i in 0..14 {
            let mut measure = |index: usize, event: fn(&mut Runtime<State>)| {
                let start = Instant::now();
                event(&mut rt);
                if i >= 2 { timings[index].push(start.elapsed().as_secs_f64() * 1000.); }
            };
            measure(0, |rt| command(rt, 'k', false));
            measure(1, |rt| type_text(rt, "琥"));
            measure(2, |rt| type_text(rt, "珀"));
            measure(3, |rt| press(rt, Key::Down));
            assert_eq!(crate::library_ui::search_ids(&rt.state).len(), pages);
            if i == 2 {
                rt.frame(0.5);
                let mounted = rt.elements().iter().filter(|el| el.key.as_deref()
                    .is_some_and(|key| key.starts_with("search-result-"))).count();
                println!("MOUNT pages={pages} blocks={blocks} rows={mounted}");
            }
            let start = Instant::now();
            type_text(&mut rt, "Z");
            if i >= 2 { timings[4].push(start.elapsed().as_secs_f64() * 1000.); }
            assert!(crate::library_ui::search_ids(&rt.state).is_empty());
            command(&mut rt, 'a', false);
            let start = Instant::now();
            type_text(&mut rt, "amBER");
            if i >= 2 { timings[5].push(start.elapsed().as_secs_f64() * 1000.); }
            assert_eq!(crate::library_ui::search_ids(&rt.state).len(), pages);
            press(&mut rt, Key::Escape);
            rt.frame(0.5);
            assert!(!rt.state.search_open);
        }
        for (event, times) in ["open", "first", "refine", "down", "miss", "english"].into_iter().zip(timings) {
            report(&format!("search_{event} pages={pages} blocks={blocks}"), times);
        }
    }
}

#[test]
fn background_save_orders_edits_flushes_on_close_and_preserves_external_conflicts() {
    let (f, mut s) = isolated_library(2);
    s.select_note("welcome-document");
    let id = s.editor.active.core.doc.blocks[0].id;
    s.editor.active.core.sel = DocSel::caret(DocPos::new(id, 0));
    s.editor.active.core.insert_text("甲");
    crate::doc_editor::sync_to_state(&mut s);
    s.start_document_save();
    assert!(s.store.saving());
    s.editor.active.core.insert_text("乙");
    crate::doc_editor::sync_to_state(&mut s);
    let expected = s.note().unwrap().clone();
    drop(s); // Must join the older save and persist the newer edit before returning.
    let mut s = State::from_root(f.0.clone());
    assert_eq!(s.store.load_note("welcome-document").unwrap().doc, expected.doc);
    let index: serde_json::Value = serde_json::from_slice(&std::fs::read(f.0.join(".echo/index.json")).unwrap()).unwrap();
    let path = index["entries"].as_array().unwrap().iter().find(|e| e["id"] == "welcome-document").unwrap()["path"].as_str().unwrap();
    let path = f.0.join(path);
    std::fs::write(&path, "external content must survive").unwrap();
    s.editor.active.core.insert_text("丙");
    crate::doc_editor::sync_to_state(&mut s);
    s.start_document_save();
    assert!(s.store.flush_background().is_err());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "external content must survive");
}

#[test]
fn sidebar_mounts_visible_rows_and_hover_does_not_rebuild_the_view() {
    let (_f, s) = isolated_library(500);
    let mut rt = runtime(s,(1280.,943.));
    for _ in 0..30 { rt.frame(1./60.); }
    let mounted = rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("page-row-"))).count();
    let viewport_height = rect(&rt,"notes-scroll")[3];
    let pitch = crate::navigation::PAGE_ROW_PITCH;
    assert!(mounted <= (viewport_height / pitch).ceil() as usize * 3 + 2,"mounted {mounted} rows");
    let [x,y,_,_] = rect(&rt,"notes-scroll");
    rt.pointer_move(x+100.,y+20.); rt.frame(0.3);
    let commits = rt.stats.commits;
    for i in 0..12 { rt.pointer_move(x+100.,y+20.+i as f32*pitch); rt.frame(0.03); }
    assert!(rt.stats.commits - commits <= 2,"hover committed {} times",rt.stats.commits-commits);
    rt.update(|_,tx| tx.scroll_to_instant("notes-scroll",0.,414. * pitch));
    for _ in 0..20 { rt.frame(1./60.); }
    assert!(rt.find("note-audit-420").is_some());
}

#[test]
fn library_undo_shares_unchanged_notes_without_losing_history() {
    let (_f, mut s) = isolated_library(100);
    s.remember();
    s.note_mut().unwrap().preview = "changed".into();
    s.remember();
    assert!(std::sync::Arc::ptr_eq(&s.undo[0][50],&s.undo[1][50]));
    assert!(!std::sync::Arc::ptr_eq(&s.undo[0][0],&s.undo[1][0]));
    s.undo(false);
    s.undo(false);
    assert_ne!(s.note().unwrap().preview,"changed");
    s.undo(true);
    assert_eq!(s.note().unwrap().preview,"changed");
}

#[test]
#[ignore = "manual release audit; isolated generated fixtures only"]
fn profile_current_editor_performance() {
    for count in [2, 100, 500] {
        let (_f, mut s) = isolated_library(count);
        for (name, id) in [("document", "welcome-document")] {
            s.select_note(id);
            let block = s.editor.active.core.doc.blocks[0].id;
            s.editor.active.core.sel = DocSel::caret(DocPos::new(block, 0));
            let mut samples = vec![];
            for _ in 0..20 {
                let start = Instant::now();
                s.editor.active.core.insert_text("字");
                crate::doc_editor::sync_to_state(&mut s);
                samples.push(start.elapsed().as_secs_f64()*1000.);
                assert!(!s.document_save_failed);
            }
            report(&format!("edit_sync mode={name} library_notes={count}"), samples);
            s.finish_edit();
        }
        let mut nav = vec![];
        for i in 0..20 {
            let start = Instant::now();
            s.select_note(if i%2 == 0 { "welcome-document" } else { "welcome-board" });
            nav.push(start.elapsed().as_secs_f64()*1000.);
        }
        report(&format!("select_note library_notes={count}"), nav);
    }
    for count in [20, 200, 1000] {
        for format in [NoteFormat::Document] {
            let (_f, mut s) = isolated_library(2);
            let mut doc = DocDocument::empty();
            doc.blocks.clear();
            for _ in 0..count { let b = doc.new_block(DocBlockKind::Text, "这是用于性能检查的段落，检查视口外内容是否仍然参与构建。"); doc.blocks.push(b); }
            let id = "welcome-document";
            s.select_note(id);
                s.note_mut().unwrap().doc = Some(doc.clone());
                s.editor.active.load(id, doc, false);
            let start = Instant::now();
            let mut rt = runtime(s, (1280.,943.));
            for _ in 0..5 { rt.frame(1./60.); }
            println!("AUDIT mount mode={format:?} blocks={count} elapsed_ms={:.3} elements={}", start.elapsed().as_secs_f64()*1000., rt.elements().len());
            let mut commits = vec![];
            for _ in 0..12 {
                let start = Instant::now();
                rt.update(|s, tx| { s.hovered_nav = None; tx.instant(); });
                rt.frame(1./60.);
                commits.push(start.elapsed().as_secs_f64()*1000.);
            }
            report(&format!("view_commit mode={format:?} blocks={count}"), commits);
        }
    }
}

fn navigation_fixture(count: usize, mixed: bool) -> (Fixture, Runtime<State>) {
    let (fixture, mut state) = isolated_library(4);
    for id in ["audit-2", "audit-3"] {
        let doc = state.notes.iter_mut().find(|n| n.id == id).unwrap().doc.as_mut().unwrap();
        doc.blocks.clear();
        for i in 0..count {
            let row = if mixed {
                let kind = match i % 10 {
                    1 => DocBlockKind::Heading { level: 2 },
                    2 => DocBlockKind::Todo { done: false },
                    3 => DocBlockKind::Bullet,
                    _ => DocBlockKind::Text,
                };
                let mut row = doc.new_block(kind, "记录 2026-12-20 的想法。Notes & plans: 继续写，检查标点、选区和格式。".repeat(2));
                if i % 5 == 0 {
                    row.text.push("重要", crate::doc_core::TextMarks { bold: true, ..Default::default() });
                }
                row
            } else {
                doc.new_block(DocBlockKind::Text, "长文末尾连续输入测试".repeat(10))
            };
            doc.blocks.push(row);
        }
    }
    state.save();
    assert!(!state.document_save_failed, "{:?}", state.message);
    assert!(state.select_note("audit-2"));
    (fixture, runtime(state, (1280., 943.)))
}

#[test]
#[ignore = "release timing for switching between two isolated documents"]
fn profile_document_switches() {
    let ids = ["audit-2", "audit-3"];
    for count in [20, 1000, 10_000] {
        let (_fixture, mut rt) = navigation_fixture(count, false);
        for same in [false, true] {
            let mut selection = Vec::new();
            let mut frame = Vec::new();
            for i in 0..24 {
                let target = if same { ids[0] } else { ids[1 - i % 2] };
                let start = Instant::now();
                rt.update(|s, tx| { assert!(s.select_note(target)); tx.animated(); });
                let selected = start.elapsed().as_secs_f64() * 1000.;
                rt.frame(1./60.);
                if i >= 4 {
                    selection.push(selected);
                    frame.push(start.elapsed().as_secs_f64() * 1000.);
                }
                assert_eq!(rt.state.current, target);
                assert_eq!(rt.state.editor.active.note_id, target);
                assert_eq!(rt.state.editor.active.core.doc.blocks.len(), count);
                rt.frame(0.4);
            }
            report(&format!("select blocks={count} same={same}"), selection);
            report(&format!("select_frame blocks={count} same={same}"), frame);
        }
    }
}

#[test]
#[ignore = "release timing for leaving a page before the next autosave"]
fn profile_switch_after_typing() {
    let ids = ["audit-2", "audit-3"];
    for (count, mixed) in [(20, false), (1000, false), (10_000, false), (1000, true), (10_000, true)] {
        let (_fixture, mut rt) = navigation_fixture(count, mixed);
        let mut samples = Vec::new();
        for i in 0..14 {
            let target = ids[1 - i % 2];
            let row = rt.state.editor.active.core.doc.blocks[0].id;
            rt.update(|s, _| s.editor.active.core.set_head(DocPos::new(row, 0), false));
            type_text(&mut rt, "字");
            assert!(rt.state.pending_document_save.is_some());
            let start = Instant::now();
            rt.update(|s, tx| { assert!(s.select_note(target)); tx.animated(); });
            rt.frame(1./60.);
            if i >= 2 { samples.push(start.elapsed().as_secs_f64() * 1000.); }
            assert_eq!(rt.state.current, target);
            rt.frame(0.4);
        }
        rt.state.finish_edit();
        for id in ids {
            let note = rt.state.store.load_note(id).unwrap();
            assert!(note.doc.unwrap().blocks[0].text.text.starts_with(&"字".repeat(7)));
        }
        report(&format!("switch_after_typing blocks={count} mixed={mixed}"), samples);
    }
}

#[test]
#[ignore = "release timing for pasting generated Markdown and updating the document view"]
fn profile_structured_document_paste() {
    for count in [20, 200, 2000] {
        let (_fixture, mut state) = isolated_library(2);
        let mut doc = DocDocument::empty();
        doc.blocks[0].text = crate::doc_core::RichText::plain("前后");
        let start = DocPos::new(doc.blocks[0].id, "前".len());
        state.note_mut().unwrap().doc = Some(doc.clone());
        let note = state.current.clone();
        state.editor.active.load(&note, doc, true);
        state.editor.active.core.set_head(start, false);
        let mut rt = runtime(state, (1280., 943.));
        let text = (0..count).map(|i| format!("第 **{i}** 段，粘贴富文本和中文。"))
            .collect::<Vec<_>>().join("\n\n");
        let mut samples = Vec::new();
        for i in 0..24 {
            let now = Instant::now();
            rt.paste(&text);
            rt.frame(1./60.);
            if i >= 4 { samples.push(now.elapsed().as_secs_f64() * 1000.); }
            let blocks = &rt.state.editor.active.core.doc.blocks;
            assert_eq!(blocks.len(), count);
            assert!(blocks[0].text.text.starts_with("前第 0 段"));
            assert!(blocks[count - 1].text.text.ends_with("。后"));
            command(&mut rt, 'z', false);
            assert_eq!(rt.state.editor.active.core.sel, DocSel::caret(start));
            assert_eq!(rt.state.editor.active.core.doc.blocks[0].text.text, "前后");
        }
        report(&format!("paste blocks={count}"), samples);
    }
}

#[test]
#[ignore = "release timing for interactive typing on isolated documents"]
fn profile_continuous_document_input() {
    for (count, repetitions, at_end) in [(20, 1, false), (1000, 1, false), (20, 80, false), (10_000, 1, true)] {
        let (_fixture, mut state) = isolated_library(2);
        let mut doc = DocDocument::empty();
        doc.blocks.clear();
        for i in 0..count {
            let kind = if at_end || i % 8 < 4 { DocBlockKind::Text } else { DocBlockKind::Ordered { start: None } };
            let text = if at_end { "长文末尾连续输入测试".repeat(10) } else { format!("第 {i} 段，测量连续输入和中文候选词更新。") };
            let block = doc.new_block(kind, text);
            doc.blocks.push(block);
        }
        doc.blocks[0].text = crate::doc_core::RichText::plain(doc.blocks[0].text.text.repeat(repetitions));
        let block = doc.blocks[if at_end { count - 1 } else { 0 }].id;
        state.note_mut().unwrap().doc = Some(doc.clone());
        let note = state.current.clone();
        state.editor.active.load(&note, doc, true);
        let offset = if at_end { state.editor.active.core.len_of(block) } else { 0 };
        state.editor.active.core.set_head(DocPos::new(block, offset), false);
        let mut rt = runtime(state, (1280.,943.));
        if at_end {
            rt.update(|s, tx| tx.scroll_to_bottom_instant(s.scroll_key()));
        }
        for _ in 0..8 { rt.frame(1./60.); }
        assert!(rt.find(&format!("doc-blk-{block}")).is_some());
        let mut horizontal = Vec::new();
        for i in 0..88 {
            let right = (i % 2 == 0) != at_end;
            let key = if right { Key::Right } else { Key::Left };
            let now = Instant::now();
            press(&mut rt, key);
            if i >= 8 { horizontal.push(now.elapsed().as_secs_f64() * 1000.); }
            let head = rt.state.editor.active.core.sel.head;
            assert_eq!(head.block, block);
            assert_eq!(head.offset == offset, i % 2 == 1);
        }
        let mut typing = Vec::new();
        let mut preedit = Vec::new();
        let mut commit = Vec::new();
        for _ in 0..40 {
            let now = Instant::now();
            type_text(&mut rt, "a");
            typing.push(now.elapsed().as_secs_f64() * 1000.);
            for pinyin in ["z", "zh", "zho", "zhon", "zhong"] {
                let event = rune::Ime::Preedit(pinyin.into(), Some((pinyin.len(), pinyin.len())), Vec::new());
                let now = Instant::now();
                rt.update(|s, tx| { assert!(crate::doc_editor::on_ime(s, &event, tx)); });
                rt.frame(1./60.);
                preedit.push(now.elapsed().as_secs_f64() * 1000.);
            }
            let now = Instant::now();
            rt.update(|s, tx| { assert!(crate::doc_editor::on_ime(s, &rune::Ime::Commit("中".into()), tx)); });
            rt.frame(1./60.);
            commit.push(now.elapsed().as_secs_f64() * 1000.);
        }
        assert!(rt.state.editor.active.core.text_of(block).unwrap().text[offset..].starts_with(&"a中".repeat(40)));
        let mut backspace = Vec::new();
        for _ in 0..80 {
            let now = Instant::now();
            press(&mut rt, Key::Backspace);
            backspace.push(now.elapsed().as_secs_f64() * 1000.);
        }
        assert_eq!(rt.state.editor.active.core.sel.head, DocPos::new(block, offset));
        assert_eq!(rt.state.note().unwrap().doc.as_ref(), Some(&rt.state.editor.active.core.doc));
        let scene = format!("blocks={count} paragraph_repetitions={repetitions} at_end={at_end}");
        report(&format!("horizontal {scene}"), horizontal);
        report(&format!("backspace {scene}"), backspace);
        report(&format!("typing {scene}"), typing);
        report(&format!("preedit {scene}"), preedit);
        report(&format!("commit {scene}"), commit);
    }
}

fn pen_sample(index: usize, points: usize, offscreen: bool) -> echo_board::Item {
    let x = 36.
        + (index % 12) as f32 * 42.
        + if !offscreen {
            0.
        } else if index % 2 == 0 {
            5000.
        } else {
            -5000.
        };
    let y = 180. + (index / 12 % 20) as f32 * 16.;
    let mut item = echo_board::Item::new(echo_board::Kind::Pen, [x, y], [x, y]);
    item.points = (0..points)
        .map(|j| [x + (j % 32) as f32, y + (j as f32 * 0.52).sin() * 8.])
        .collect();
    item
}

#[test]
#[ignore = "release board press, stroke, lift, pan and zoom with one Rune frame per event"]
fn profile_board_drawing() {
    for (name, count, points) in [
        ("blank", 0, 0),
        ("long", 1, 3000),
        ("dense", 180, 32),
        ("piled", 1200, 32),
        ("outside", 3000, 32),
    ] {
        let f = Fixture::new();
        let mut s = State::from_root(f.0.clone());
        let scene = s.note_mut().unwrap().board.as_mut().unwrap();
        scene.items = (0..count)
            .map(|i| pen_sample(i, points, name == "outside"))
            .collect();
        let mut rt = runtime(s, (1280., 943.));
        rt.poll = None; // exclude the asynchronous save timer
        rt.frame(1.);
        tap(&mut rt, "tool-p");
        let [left, top, w, h] = rect(&rt, "board-surface");
        let x = left + w * 0.62;
        let y = top + h * 0.65;
        let mut timings: [Vec<f64>; 5] = Default::default();
        for i in 0..12 {
            let yy = y + i as f32 * 3.;
            let mut measure =
                |kind: usize, rt: &mut Runtime<State>, event: &dyn Fn(&mut Runtime<State>)| {
                    let start = Instant::now();
                    event(rt);
                    rt.frame(1. / 120.);
                    if i >= 2 {
                        timings[kind].push(start.elapsed().as_secs_f64() * 1000.);
                    }
                };
            measure(0, &mut rt, &|rt| rt.pointer_down(x, yy));
            assert!(rt.state.board.dragging());
            for j in 1..=10 {
                measure(1, &mut rt, &|rt| {
                    rt.pointer_move(x + j as f32 * 4., yy + (j % 2) as f32 * 5.)
                });
            }
            measure(2, &mut rt, &|rt| rt.pointer_up(x + 44., yy));
            assert!(!rt.state.board.dragging());
            let board = rt.state.note().unwrap().board.as_ref().unwrap();
            assert_eq!(board.items.len(), count + i + 1);
            assert!(board.items.last().unwrap().points.len() >= 11);
            if name == "outside" {
                assert!(board.items[..count].iter().all(|a| {
                    let x = board.screen(a.points[0])[0];
                    x < -100. || x > w + 100.
                }));
            }
            let z = board.zoom;
            let old_pan = board.pan;
            let dir = if i % 2 == 0 { 1. } else { -1. };
            measure(3, &mut rt, &|rt| rt.wheel_xy(x, y, 0., dir * 4.));
            let pan = rt.state.note().unwrap().board.as_ref().unwrap().pan;
            assert_ne!(old_pan, pan, "{name} iteration {i}");
            let delta = if i % 2 == 0 { 0.04 } else { 1. / 1.04 - 1. };
            measure(4, &mut rt, &|rt| {
                rt.magnify_event(rune::MagnifyEvent::new(delta).at(x, y))
            });
            assert_ne!(rt.state.note().unwrap().board.as_ref().unwrap().zoom, z);
        }
        for (event, times) in ["down", "move", "up", "pan", "zoom"]
            .into_iter()
            .zip(timings)
        {
            report(&format!("board_{event} case={name}"), times);
        }
    }
}

#[test]
#[ignore = "release engine-only pen history timings and process memory"]
fn profile_board_drawing_history() {
    let mut scene = echo_board::Scene::default();
    scene.items = (0..3000).map(|i| pen_sample(i, 32, false)).collect();
    let mut engine = echo_board::Engine::default();
    engine.set_tool(echo_board::Tool::Draw(echo_board::Kind::Pen));
    let mut timings: [Vec<f64>; 2] = Default::default();
    for i in 0..84 {
        let y = i as f32 * 2.;
        let start = Instant::now();
        engine.begin(&mut scene, [100., y], 1, false);
        for j in 1..=32 {
            engine.motion(&mut scene, [100. + 2. * j as f32, y], [2., 0.], false);
        }
        engine.end(&mut scene, false);
        if i >= 4 {
            timings[0].push(start.elapsed().as_secs_f64() * 1000.);
        }
    }
    assert_eq!(scene.items.len(), 3084);
    for _ in 0..20 {
        let start = Instant::now();
        for _ in 0..80 {
            engine.undo(&mut scene, false);
        }
        assert_eq!(scene.items.len(), 3004);
        assert!(!engine.can_undo(false));
        for _ in 0..80 {
            engine.undo(&mut scene, true);
        }
        timings[1].push(start.elapsed().as_secs_f64() * 1000.);
        assert_eq!(scene.items.len(), 3084);
    }
    for (event, times) in ["stroke", "replay"].into_iter().zip(timings) {
        report(&format!("board_{event} case=engine"), times);
    }
}

fn ink_grid(count: usize) -> echo_board::Scene {
    let mut scene = echo_board::Scene::default();
    for i in 0..count {
        let x = 20. + (i % 50) as f32 * 40.;
        let y = 40. + (i / 50) as f32 * 28.;
        let mut stroke = echo_board::Item::new(echo_board::Kind::Pen, [x, y], [x, y]);
        stroke.points = (0..32)
            .map(|j| [x + j as f32, y + (j as f32 * 0.52).sin() * 8.])
            .collect();
        scene.items.push(stroke);
    }
    scene
}

#[test]
#[ignore = "release whiteboard engine timings for selection and erasure"]
fn profile_board_gestures() {
    use echo_board::{Engine, Tool};
    for count in [32, 3000] {
        let mut scene = ink_grid(count);
        let original = scene.clone();
        let mut engine = Engine::default();
        let mut samples: [Vec<f64>; 6] = Default::default();
        for i in 0..14 {
            let mut measure = |kind: usize, run: &mut dyn FnMut()| {
                let start = Instant::now();
                run();
                if i >= 2 {
                    samples[kind].push(start.elapsed().as_secs_f64() * 1000.);
                }
            };
            for (n, p) in [[2., 12.], [20., 40.]].into_iter().enumerate() {
                engine.set_tool(Tool::Select);
                measure(n, &mut || {
                    engine.begin(&mut scene, p, 1, false);
                    engine.end(&mut scene, false);
                });
                assert_eq!(engine.selected().len(), n);
            }
            engine.set_tool(Tool::Select);
            measure(2, &mut || {
                engine.begin(&mut scene, [0., 0.], 1, false);
                for j in 1..=24 {
                    let p = [j as f32 * 24., j as f32 * 10.];
                    engine.motion(&mut scene, p, p, false);
                }
                engine.end(&mut scene, false);
            });
            assert_eq!(engine.selected().len(), if count == 32 { 14 } else { 98 });
            engine.set_tool(Tool::Lasso);
            measure(3, &mut || {
                engine.begin(&mut scene, [580., 160.], 1, false);
                for j in 1..=64 {
                    let (v, u) = (j as f32 * std::f32::consts::TAU / 64.).sin_cos();
                    let p = [300. + u * 280., 160. + v * 150.];
                    engine.motion(&mut scene, p, echo_board::sub(p, [580., 160.]), false);
                }
                engine.end(&mut scene, false);
            });
            assert!(!engine.selected().is_empty());
            for (n, y) in [8., 40.].into_iter().enumerate() {
                engine.set_tool(Tool::Eraser);
                measure(n + 4, &mut || {
                    engine.begin(&mut scene, [0., y], 1, false);
                    for j in 1..=14 {
                        let x = 120. * j as f32;
                        engine.motion(&mut scene, [x, y], [x, 0.], false);
                    }
                    engine.end(&mut scene, false);
                });
                assert_eq!(scene.items.len(), count - n * count.min(42));
                assert_eq!(engine.can_undo(false), n == 1);
                if n == 1 {
                    engine.undo(&mut scene, false);
                }
                assert_eq!(scene, original);
            }
        }
        for (kind, times) in ["empty", "select", "marquee", "lasso", "miss", "erase"]
            .into_iter()
            .zip(samples)
        {
            report(&format!("gesture_{kind} count={count}"), times);
        }
    }
}

#[test]
#[ignore = "release whiteboard undo memory after 80 separate eraser gestures"]
fn profile_board_eraser_history() {
    use echo_board::{Engine, Tool};
    let mut scene = ink_grid(3000);
    let mut engine = Engine::default();
    engine.set_tool(Tool::Eraser);
    let mut times = Vec::new();
    for i in 0..80 {
        let p = scene.items[0].points[0];
        let start = Instant::now();
        engine.begin(&mut scene, p, 1, false);
        engine.end(&mut scene, false);
        times.push(start.elapsed().as_secs_f64() * 1000.);
        assert_eq!(scene.items.len(), 2999 - i);
    }
    for _ in 0..80 {
        engine.undo(&mut scene, false);
    }
    assert_eq!(scene, ink_grid(3000));
    for _ in 0..80 {
        engine.undo(&mut scene, true);
    }
    assert_eq!(scene.items.len(), 2920);
    report("gesture_tap_erase count=3000", times);
}

#[test]
#[ignore = "release whiteboard pointer events and a Rune frame during selection and erasure"]
fn profile_board_pointer() {
    use echo_board::Tool;
    for count in [180, 3000] {
        let f = Fixture::new();
        let mut s = State::from_root(f.0.clone());
        let scene = s.note_mut().unwrap().board.as_mut().unwrap();
        scene.items = (0..count)
            .map(|i| pen_sample(i, 32, count == 3000))
            .collect();
        scene.items.push(echo_board::Item::new(
            echo_board::Kind::Pen,
            [520., 500.],
            [520., 550.],
        ));
        let mut rt = runtime(s, (1280., 943.));
        rt.poll = None;
        rt.frame(1.);
        let [x, y, w, h] = rect(&rt, "board-surface");
        assert!(w > 625. && h > 565.);
        let mut samples: [Vec<f64>; 6] = Default::default();
        for i in 0..12 {
            for (n, tool) in [Tool::Select, Tool::Eraser].into_iter().enumerate() {
                rt.update(|s, tx| {
                    s.board.set_tool(tool);
                    tx.instant();
                });
                rt.frame(0.01);
                let mut measure =
                    |index: usize, rt: &mut Runtime<State>, run: &dyn Fn(&mut Runtime<State>)| {
                        let start = Instant::now();
                        run(rt);
                        rt.frame(1. / 120.);
                        if i >= 2 {
                            samples[n * 3 + index].push(start.elapsed().as_secs_f64() * 1000.);
                        }
                    };
                let top = if n == 0 { 490. } else { 525. };
                measure(0, &mut rt, &|rt| rt.pointer_down(x + 300., y + top));
                assert!(rt.state.board.dragging());
                for j in 1..=8 {
                    let py = if n == 0 { top + 9. * j as f32 } else { top };
                    measure(1, &mut rt, &|rt| {
                        rt.pointer_move(x + 300. + 40. * j as f32, y + py);
                    });
                }
                let bottom = if n == 0 { 562. } else { top };
                measure(2, &mut rt, &|rt| rt.pointer_up(x + 620., y + bottom));
                assert!(!rt.state.board.dragging());
                if n == 0 {
                    assert_eq!(rt.state.board.selected(), &[count]);
                } else {
                    assert_eq!(
                        rt.state.note().unwrap().board.as_ref().unwrap().items.len(),
                        count
                    );
                    command(&mut rt, 'z', false);
                    assert_eq!(
                        rt.state.note().unwrap().board.as_ref().unwrap().items.len(),
                        count + 1
                    );
                }
            }
        }
        let events = [
            "box_down",
            "box_move",
            "box_up",
            "erase_down",
            "erase_move",
            "erase_up",
        ];
        for (kind, times) in events.into_iter().zip(samples) {
            report(&format!("gesture_{kind} count={count}"), times);
        }
    }
}

#[test]
#[ignore = "release whiteboard motion while snapping to other objects"]
fn profile_board_drag_selection() {
    use echo_board::{Command, Engine};
    for (size, selected, guides) in [
        (32, 1, true),
        (3000, 1, false),
        (3000, 1, true),
        (3000, 1500, true),
        (3000, 3000, true),
    ] {
        let mut scene = ink_grid(size);
        for item in &mut scene.items[selected..] {
            item.locked = true;
        }
        let original = scene.clone();
        let mut engine = Engine::default();
        engine.guides = guides;
        let mut samples: [Vec<f64>; 3] = Default::default();
        for i in 0..12 {
            engine.apply(&mut scene, Command::SelectAll);
            let p = scene.items[0].points[16];
            assert_eq!(engine.selected().len(), selected);
            let mut measure = |index: usize, run: &mut dyn FnMut()| {
                let start = Instant::now();
                run();
                if i >= 2 {
                    samples[index].push(start.elapsed().as_secs_f64() * 1000.);
                }
            };
            measure(0, &mut || {
                engine.begin(&mut scene, p, 1, false);
                engine.motion(&mut scene, [p[0] + 1., p[1]], [1., 0.], false);
            });
            for j in 1..=20 {
                let d = [j as f32 * 3., j as f32 * 2.];
                measure(1, &mut || {
                    engine.motion(&mut scene, echo_board::add(p, d), d, false)
                });
            }
            measure(2, &mut || engine.end(&mut scene, false));
            assert!(engine.can_undo(false));
            assert_ne!(scene.items[0], original.items[0]);
            assert_eq!(scene.items[selected..], original.items[selected..]);
            engine.undo(&mut scene, false);
            assert_eq!(scene, original);
        }
        for (kind, times) in ["start", "move", "end"].into_iter().zip(samples) {
            report(
                &format!("drag_{kind} count={size} selected={selected} guides={guides}"),
                times,
            );
        }
    }
}

#[test]
#[ignore = "release whiteboard undo memory after eighty single-item moves"]
fn profile_board_move_history() {
    let mut scene = ink_grid(3000);
    let mut engine = echo_board::Engine::default();
    let mut times = Vec::new();
    for i in 0..80 {
        engine.set_tool(echo_board::Tool::Select);
        let p = scene.items[i].points[16];
        let d = [3., 0.];
        let start = Instant::now();
        engine.begin(&mut scene, p, 1, false);
        engine.motion(&mut scene, echo_board::add(p, d), d, false);
        engine.end(&mut scene, false);
        times.push(start.elapsed().as_secs_f64() * 1000.);
        assert_eq!(scene.items[i].points[16], echo_board::add(p, d));
    }
    for _ in 0..80 {
        engine.undo(&mut scene, false);
    }
    assert_eq!(scene, ink_grid(3000));
    report("drag_single count=3000 selected=1 guides=false", times);
}

#[test]
#[ignore = "release measurements of local library startup before the first UI frame"]
fn profile_library_startup() {
    for count in [6, 256] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("新资料库 Echo");
        let state = State::from_root(root.clone());
        let mut names: Vec<_> = crate::welcome::NOTEBOOKS
            .split(',')
            .map(str::to_owned)
            .collect();
        names.extend((names.len()..count).map(|i| format!("space-{i}")));
        let mut settings = vec![("book_order".to_string(), names.join(","))];
        settings.extend(
            names
                .iter()
                .enumerate()
                .map(|(i, key)| (format!("book-name/{key}"), format!("笔记 {i}"))),
        );
        state
            .store
            .set_preferences(
                &settings
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        drop(state);
        let mut times = Vec::new();
        for i in 0..33 {
            let start = Instant::now();
            let state = State::from_root(root.clone());
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            assert_eq!(state.book_order.len(), count);
            assert_eq!(
                state.book_name(names.last().unwrap()),
                format!("笔记 {}", count - 1)
            );
            assert_eq!(state.notes.len(), 2);
            assert!(!state.show_welcome_actions);
            if i >= 3 {
                times.push(elapsed);
            }
        }
        report(&format!("open-{count}-spaces"), times);
    }
}

/// Create a regular file layout with a known order. Setup and fixture destruction
/// are not timed. The first open warms the file cache and installs built-in assets.
fn startup_sample(count: usize, kind: &str) -> tempfile::TempDir {
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for subdir in ["Documents/写作", "Boards/Work", ".echo"] {
        fs::create_dir_all(root.join(subdir)).unwrap();
    }
    let mut settings = serde_json::json!({"book_order":"Work,写作", "automatic_updates":"false"});
    for i in 0..48 {
        settings[format!("book-name/space-{i}")] = format!("阅读记录 {i}").into();
    }
    fs::write(root.join(".echo/settings.json"), settings.to_string()).unwrap();
    let mut entries = vec![];
    let mut board = crate::welcome::notes(crate::i18n::Language::Chinese)
        .unwrap()
        .remove(1);
    board
        .board
        .as_mut()
        .unwrap()
        .items
        .retain(|item| item.picture.is_none());
    board.board.as_ref().unwrap().validate().unwrap();
    for i in 0..count {
        let title = format!("记录 {i:04}");
        let id = format!("sample-{i}");
        let path = format!("Documents/写作/{title}.md");
        let raw = format!(
            "# {title}\n\n## Plans\n\n今天在书店读了 **三本** 书。\n\n- [ ] 再读一遍\n- 第一项\n- 第二项\n\n> 明天见。\n\n{}",
            "Notes with *emphasis* and `code`. 继续写，下一段。\n\n".repeat(5)
        );
        let (note, path) = match (kind, i % 3) {
            ("plain", _) | ("mixed", 0) => {
                fs::write(root.join(path), raw).unwrap();
                continue;
            }
            ("mixed", 1) => {
                let mut note = board.clone();
                note.id = id.clone();
                note.title = title.clone();
                (note, format!("Boards/Work/{title}.md"))
            }
            _ => (
                crate::file_format::import_markdown(&raw, &id, "写作", &title).unwrap(),
                path,
            ),
        };
        let (md, scene) = crate::file_format::encode(&note).unwrap();
        fs::write(root.join(&path), md).unwrap();
        let layout = scene.map(|scene| {
            let name = path.strip_suffix(".md").unwrap().to_owned() + ".board.json";
            fs::write(root.join(&name), scene).unwrap();
            name
        });
        entries.push(serde_json::json!({"id":id,"path":path,"layout":layout}));
    }
    entries.reverse();
    fs::write(
        root.join(".echo/index.json"),
        serde_json::json!({"version":1,"entries":entries}).to_string(),
    )
    .unwrap();
    dir
}

fn measure_startup(kind: &str, count: usize) {
    let dir = startup_sample(count, kind);
    let mut times = Vec::new();
    for iteration in 0..11 {
        let start = Instant::now();
        let state = State::from_root(dir.path().to_owned());
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        assert_eq!(state.notes.len(), count);
        assert_eq!(
            state.notes.iter().filter(|n| n.board.is_some()).count(),
            if kind == "mixed" { count / 3 } else { 0 }
        );
        assert_eq!(
            state.notes[0].title,
            format!("记录 {:04}", if kind == "plain" { 0 } else { count - 1 })
        );
        assert!(!state.show_welcome_actions);
        if iteration > 0 {
            times.push(elapsed);
        }
    }
    report(&format!("startup-{kind}-{count}"), times);
}

#[test]
#[ignore = "release startup for files without Echo metadata"]
fn profile_open_many_plain() {
    measure_startup("plain", 1000);
}

#[test]
#[ignore = "release startup for files with Echo metadata"]
fn profile_open_many_documents() {
    measure_startup("native", 500);
}

#[test]
#[ignore = "release startup for a mix of documents, Markdown and boards"]
fn profile_open_many_mixed() {
    measure_startup("mixed", 300);
}

#[test]
#[ignore = "release cost of checking a previously loaded Markdown file on selection"]
fn profile_refresh_library_page() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Documents/工作");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Entry.md");
    let body = "A paragraph with **bold text** and `inline code`. 快速检查切换。\n\n".repeat(128);
    let versions = ["A", "B"].map(|name| format!("# {name}\n\n{body}"));
    std::fs::write(&path, &versions[0]).unwrap();
    let mut state = State::from_root(dir.path().to_owned());
    let mut checks = vec![];
    let mut changes = vec![];
    for i in 0..84 {
        let start = Instant::now();
        assert!(!state.store.refresh_note(&mut state.notes[0]).unwrap());
        let check = start.elapsed().as_secs_f64() * 1000.;
        let next = 1 - i % 2;
        std::fs::write(&path, &versions[next]).unwrap();
        let start = Instant::now();
        assert!(state.store.refresh_note(&mut state.notes[0]).unwrap());
        let changed = start.elapsed().as_secs_f64() * 1000.;
        assert_eq!(state.notes[0].title, ["A", "B"][next]);
        if i >= 4 {
            checks.push(check);
            changes.push(changed);
        }
    }
    report("refresh-unmodified", checks);
    report("refresh-changed", changes);
}

/// Include each glyph's first layout. A warm typing loop alone misses work
/// performed once per character by the platform text system.
#[test]
#[ignore = "release timing for a first keystroke and its next frame with Echo's fonts"]
fn profile_first_symbol_input() {
    let (_fixture, mut state) = isolated_library(2);
    let mut doc = DocDocument::empty();
    doc.blocks[0].text = crate::doc_core::RichText::plain("笔记 Notes ");
    let block = doc.blocks[0].id;
    let mut expected = doc.blocks[0].text.text.clone();
    state.note_mut().unwrap().doc = Some(doc.clone());
    let note = state.current.clone();
    state.editor.active.load(&note, doc, true);
    state
        .editor
        .active
        .core
        .set_head(DocPos::new(block, expected.len()), false);
    let mut text =
        rune::text::TextSystem::new(&[], (crate::platform::UI_FONT, crate::platform::CODE_FONT));
    text.set_font_smoothing(crate::platform::FONT_SMOOTHING);
    let mut rt = Runtime::with_text(
        state,
        crate::ui::view,
        (1000., 736.),
        Env::new(false, 1.),
        text,
    );
    rt.on_key = Some(crate::key);
    for _ in 0..4 {
        rt.frame(1. / 60.);
    }
    assert!(rt.find(&format!("doc-blk-{block}")).is_some());
    for pass in ["first", "repeat"] {
        for ch in "a’→…—•é你，文“”あ한💡".chars() {
            let event = KeyEvent {
                key: Key::Text(ch.to_string()),
                mods: Mods::default(),
            };
            let start = Instant::now();
            // The frame consumes the queued event and lays out the new text.
            rt.key(event);
            let queued_ms = start.elapsed().as_secs_f64() * 1000.;
            rt.frame(1. / 60.);
            let total_ms = start.elapsed().as_secs_f64() * 1000.;
            expected.push(ch);
            let core = &rt.state.editor.active.core;
            assert_eq!(core.text_of(block).unwrap().text, expected);
            assert_eq!(core.sel, DocSel::caret(DocPos::new(block, expected.len())));
            println!(
                "SYMBOL {pass} U+{:04X} queued_ms={queued_ms:.4} total_ms={total_ms:.4}",
                ch as u32
            );
        }
    }
}
