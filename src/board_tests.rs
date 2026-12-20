use super::*;
use echo_board::{Item, Kind, PictureData, Scene};
use std::sync::Arc;

fn scene(rt: &Runtime<State>) -> &Scene {
    rt.state.note().unwrap().board.as_ref().unwrap()
}

#[test]
fn board_pen_captures_a_quick_release_and_survives_navigation_and_reopen() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1280., 943.));
    let id = rt.state.current.clone();
    let [x, y, w, h] = rect(&rt, "board-surface");
    let (x, y) = (x + w * 0.65, y + h * 0.6);
    tap(&mut rt, "tool-p");
    rt.pointer_down(x, y);
    rt.pointer_up(x + 33., y + 5.);
    rt.frame(0.016);
    assert_eq!(scene(&rt).items.len(), 1);
    let points = &scene(&rt).items[0].points;
    assert_eq!(points.len(), 2);
    assert_eq!(points[1], [points[0][0] + 33., points[0][1] + 5.]);
    let saved = scene(&rt).clone();
    rt.pointer_down(x, y + 20.);
    rt.frame(0.01);
    rt.pointer_move(x + 20., y + 30.);
    rt.frame(0.01);
    assert!(rt.state.board.busy());
    press(&mut rt, Key::Escape);
    rt.pointer_up(x + 21., y + 28.);
    rt.frame(0.01);
    assert_eq!(scene(&rt), &saved);
    command(&mut rt, 'z', false);
    assert!(scene(&rt).items.is_empty());
    command(&mut rt, 'z', true);
    assert_eq!(scene(&rt), &saved);
    rt.update(|s, _| {
        s.create_doc_note("工作", None);
    });
    rt.frame(0.1);
    assert_eq!(rt.state.mode, WorkspaceMode::Document);
    rt.update(|s, _| assert!(s.select_note(&id)));
    rt.frame(0.1);
    assert_eq!(scene(&rt), &saved);
    rt.update(|s, _| {
        s.finish_edit();
        s.save();
        assert!(!s.document_save_failed);
    });
    drop(rt);
    let s = State::from_root(f.0.clone());
    assert_eq!(s.current, id);
    assert_eq!(s.note().unwrap().board.as_ref(), Some(&saved));
}

#[test]
fn board_removes_decoded_images_on_delete_and_reloads_them_on_undo() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.cache = Some(rune::ImageCache::new(Arc::new(|| {})));
    let pic = Arc::new(PictureData::new(
        "image/png",
        include_bytes!("../assets/architecture.png"),
    ));
    let mut image = Item::new(Kind::Picture, [340., 230.], [640., 400.]);
    image.picture = Some(pic);
    s.note_mut()
        .unwrap()
        .board
        .as_mut()
        .unwrap()
        .items
        .push(image);
    let mut rt = runtime(s, (1280., 943.));
    for _ in 0..2 {
        let start = std::time::Instant::now();
        while rt.state.board_images.borrow().values().any(|e| e.loading) {
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            std::thread::sleep(std::time::Duration::from_millis(10));
            rt.frame(0.02);
        }
        assert_eq!(rt.state.board_images.borrow().len(), 1);
        assert!(
            rt.instances
                .iter()
                .any(|i| i.params[1] == rune::render::KIND_IMAGE && i.rect[2] >= 299.)
        );
        command(&mut rt, 'a', false);
        press(&mut rt, Key::Backspace);
        assert!(scene(&rt).items.is_empty());
        assert!(rt.state.board_images.borrow().is_empty());
        command(&mut rt, 'z', false);
        assert_eq!(scene(&rt).items.len(), 1);
    }
    rt.update(|s, _| {
        s.create_doc_note("工作", None);
    });
    rt.frame(0.1);
    assert!(rt.state.board_images.borrow().is_empty());
}

#[test]
fn board_painted_segments_track_pan_zoom_style_and_theme() {
    use crate::{i18n::Language, material::LookMode};
    for language in [Language::Chinese, Language::English] {
        let f = Fixture::new();
        let mut s = State::from_root(f.0.clone());
        s.language = language;
        let mut pen = Item::new(Kind::Pen, [301., 202.], [335., 240.]);
        pen.points.insert(1, [314., 228.]);
        s.note_mut()
            .unwrap()
            .board
            .as_mut()
            .unwrap()
            .items
            .push(pen);
        let mut rt = runtime(s, (1000., 736.));
        for (viewport, screen_scale) in [((1000., 736.), 1.), ((920., 680.), 2.)] {
            rt.set_viewport(viewport, screen_scale);
            rt.frame(1.);
            for look in [LookMode::Light, LookMode::Dark] {
                rt.update(|s, tx| {
                    s.sidebar_material.mode = look;
                    tx.instant();
                });
                rt.frame(0.1);
                let [left, top, _, _] = rect(&rt, "board-surface");
                assert!(
                    rt.elements()
                        .iter()
                        .any(|e| e.key.as_deref() == Some("board-grid") && e.inert)
                );
                for (z, dx, width) in [
                    (1., 0., 2.),
                    (1., 8., 2.),
                    (1.25, 5., 2.),
                    (0.15, 3., 2.),
                    (1.04, 0., 2.),
                    (2., -4., 2.),
                    (2., -4., 0.5),
                    (2., -4., 8.),
                    (5., -4., 8.),
                ] {
                    rt.update(|s, tx| {
                        let b = s.note_mut().unwrap().board.as_mut().unwrap();
                        b.zoom = z;
                        b.items[0].width = width;
                        b.pan = [308. + dx - 301. * z, 220. - 202. * z];
                        tx.instant();
                    });
                    rt.frame(0.016);
                    let item = &scene(&rt).items[0];
                    let expected = item.drawing(z);
                    let [x, y] = [
                        (left + 308. + dx) * screen_scale,
                        (top + 220.) * screen_scale,
                    ];
                    let strokes: Vec<_> = rt
                        .instances
                        .iter()
                        .filter(|i| {
                            i.params[1] == rune::render::KIND_SEGMENT
                                && i.fill[3] > 0.9
                                && i.radii[0] >= x - 0.1
                                && i.radii[0] < x + 34. * z * screen_scale
                                && i.radii[1] >= y - 0.1
                                && i.radii[1] < y + 38. * z * screen_scale
                        })
                        .collect();
                    assert_eq!(
                        strokes.len(),
                        expected.paths.len(),
                        "zoom={z}, x={x}, y={y}"
                    );
                    for (segment, path) in strokes.iter().zip(expected.paths) {
                        let [a, b, c, d] = segment.radii;
                        for (actual, expect) in [
                            [(a - x) / screen_scale, (b - y) / screen_scale],
                            [(c - x) / screen_scale, (d - y) / screen_scale],
                        ]
                        .into_iter()
                        .zip(path.points)
                        {
                            assert!(
                                (actual[0] - expect[0]).abs() < 0.01
                                    && (actual[1] - expect[1]).abs() < 0.01,
                                "{actual:?} != {expect:?}"
                            );
                        }
                        assert!(
                            (segment.params[0] * 2. / screen_scale
                                - (item.width * z).max(0.6) * path.weight)
                                .abs()
                                < 0.001
                        );
                        assert_eq!(segment.fill[0] > 0.5, rt.state.theme().is_dark());
                    }
                }
            }
        }
    }
}

#[test]
fn board_ink_arrives_on_down_and_keeps_turns_between_frames() {
    let f = Fixture::new();
    let mut rt = runtime(State::from_root(f.0.clone()), (1280., 943.));
    tap(&mut rt, "tool-p");
    let [l, t, w, h] = rect(&rt, "board-surface");
    let (x, y) = ((l + w * 0.65).round(), (t + h * 0.6).round());
    rt.pointer_down(x, y);
    rt.frame(1. / 120.);
    assert!(
        rt.instances
            .iter()
            .any(|i| i.params[1] == rune::render::KIND_TRIANGLE
                && (i.radii[0] - x).abs() <= 1.1
                && (i.radii[1] - y).abs() <= 1.1)
    );
    rt.pointer_move(x + 8., y - 5.);
    rt.pointer_move(x + 16., y + 12.);
    rt.pointer_move(x + 24., y - 8.);
    rt.pointer_up(x + 32., y);
    rt.frame(1. / 120.);
    let actual: Vec<_> = scene(&rt).items[0]
        .points
        .iter()
        .map(|&p| scene(&rt).screen(p))
        .collect();
    assert_eq!(
        actual,
        [
            [x - l, y - t],
            [x - l + 8., y - t - 5.],
            [x - l + 16., y - t + 12.],
            [x - l + 24., y - t - 8.],
            [x - l + 32., y - t]
        ]
    );
}

#[test]
fn board_image_cache_tracks_replacement_duplicate_and_culling() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.cache = Some(rune::ImageCache::new(Arc::new(|| {})));
    let first = Arc::new(PictureData::new(
        "image/png",
        include_bytes!("../assets/architecture.png"),
    ));
    let second = Arc::new(PictureData::new(
        "image/png",
        include_bytes!("../assets/handwritten.png"),
    ));
    let mut item = Item::new(Kind::Picture, [280., 160.], [430., 310.]);
    item.picture = Some(first.clone());
    s.note_mut().unwrap().board.as_mut().unwrap().items = vec![item.clone(), item];
    let mut rt = runtime(s, (1000., 736.));
    let cached = |rt: &Runtime<State>, pic: &Arc<PictureData>| {
        rt.state
            .board_images
            .borrow()
            .contains_key(&(Arc::as_ptr(pic) as usize))
    };
    assert!(cached(&rt, &first));
    assert_eq!(rt.state.board_images.borrow().len(), 1);
    rt.update(|s, tx| {
        let b = s.note_mut().unwrap().board.as_mut().unwrap();
        b.items[0].picture = Some(second.clone());
        for p in &mut b.items[1].points {
            p[0] += 2000.;
        }
        tx.instant();
    });
    rt.frame(0.016);
    assert!(!cached(&rt, &first));
    assert!(cached(&rt, &second));
    rt.update(|s, tx| {
        s.note_mut().unwrap().board.as_mut().unwrap().pan = [-2000., 0.];
        tx.instant();
    });
    rt.frame(0.016);
    assert!(cached(&rt, &first));
    assert!(!cached(&rt, &second));
    assert!(rt.state.pending_images.borrow().is_empty());
}

#[test]
fn board_shift_box_cancel_and_eraser_undo_go_through_pointer_events() {
    use crate::{i18n::Language, material::LookMode};
    for language in [Language::Chinese, Language::English] {
        for look in [LookMode::Light, LookMode::Dark] {
            let f = Fixture::new();
            let mut s = State::from_root(f.0.clone());
            s.language = language;
            s.sidebar_material.mode = look;
            let mut rt = runtime(s, (920., 680.));
            rt.frame(0.5);
            let [l, t, w, h] = rect(&rt, "board-surface");
            let x = w - 210.;
            let y = h * 0.54;
            rt.update(|s, tx| {
                let b = s.note_mut().unwrap().board.as_mut().unwrap();
                for i in 0..3 {
                    let x = x + i as f32 * 65.;
                    let mut item = Item::new(Kind::Rectangle, [x, y], [x + 32., y + 44.]);
                    item.locked = i == 2;
                    b.items.push(item);
                }
                tx.instant();
            });
            rt.frame(0.02);
            let original = scene(&rt).clone();
            let (x, y) = (l + x, t + y);
            rt.pointer_down(x + 16., y + 22.);
            rt.pointer_up(x + 16., y + 22.);
            rt.frame(0.02);
            assert_eq!(rt.state.board.selected(), &[0]);
            rt.physical_input(rune::PhysicalInput::Modifiers(Mods {
                shift: true,
                ..Mods::default()
            }));
            rt.pointer_down(x + 51., y - 20.);
            rt.frame(0.02);
            rt.pointer_move(x + 176., y + 58.);
            rt.frame(0.02);
            assert_eq!(rt.state.board.selected(), &[0, 1]);
            rt.pointer_up(x + 176., y + 58.);
            rt.frame(0.02);
            rt.physical_input(rune::PhysicalInput::Modifiers(Mods::default()));
            rt.pointer_down(x - 20., y - 20.);
            rt.frame(0.02);
            rt.pointer_move(x + 46., y + 58.);
            rt.frame(0.02);
            assert_eq!(rt.state.board.selected(), &[0]);
            press(&mut rt, Key::Escape);
            rt.pointer_up(x + 46., y + 58.);
            rt.frame(0.02);
            assert_eq!(rt.state.board.selected(), &[0, 1]);
            assert!(!rt.state.board.can_undo(false));
            assert!(rt.state.pending_document_save.is_none());
            tap(&mut rt, "tool-e");
            for cancel in [true, false] {
                rt.frame(0.6);
                rt.pointer_down(x - 20., y + 22.);
                rt.frame(0.02);
                rt.pointer_move(x + 176., y + 22.);
                rt.frame(0.02);
                assert_eq!(scene(&rt).items, original.items[2..]);
                if cancel {
                    press(&mut rt, Key::Escape);
                }
                rt.pointer_up(x + 176., y + 22.);
                rt.frame(0.02);
                if cancel {
                    assert_eq!(scene(&rt), &original);
                    assert!(!rt.state.board.can_undo(false));
                    assert!(rt.state.pending_document_save.is_none());
                }
            }
            assert_eq!(scene(&rt).items, original.items[2..]);
            command(&mut rt, 'z', false);
            assert_eq!(scene(&rt), &original);
            command(&mut rt, 'z', true);
            assert_eq!(scene(&rt).items, original.items[2..]);
            rt.update(|s, _| {
                s.finish_edit();
                s.save();
                assert!(!s.document_save_failed);
            });
            drop(rt);
            let s = State::from_root(f.0.clone());
            assert_eq!(
                s.note().unwrap().board.as_ref().unwrap().items,
                original.items[2..]
            );
        }
    }
}

fn board_bytes(root: &std::path::Path, id: &str) -> (Vec<u8>, Vec<u8>) {
    use std::fs::read;
    let index: serde_json::Value =
        serde_json::from_slice(&read(root.join(".echo/index.json")).unwrap()).unwrap();
    let entry = index["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap();
    (
        read(root.join(entry["path"].as_str().unwrap())).unwrap(),
        read(root.join(entry["layout"].as_str().unwrap())).unwrap(),
    )
}

fn welcome_board_runtime() -> (tempfile::TempDir, Runtime<State>) {
    let f = tempfile::tempdir().unwrap();
    let mut rt = runtime(State::from_root(f.path().to_owned()), (1000., 736.));
    tap(&mut rt, "welcome-board-link");
    rt.frame(0.1);
    assert_eq!(rt.state.current, crate::welcome::BOARD_ID);
    (f, rt)
}

#[test]
fn welcome_board_layout_keeps_original_files_through_save_switch_and_reopen() {
    let (dir, mut rt) = welcome_board_runtime();
    let id = rt.state.current.clone();
    let original = board_bytes(dir.path(), &id);
    let stored = rt.state.store.load_note(&id).unwrap();
    assert!(rt.state.pending_document_save.is_none());
    assert_eq!(rt.state.note().unwrap(), &stored);
    rt.update(|s, _| {
        s.finish_edit();
        s.save();
        assert!(s.select_note(crate::welcome::DOCUMENT_ID));
        s.save();
        assert!(!s.document_save_failed);
    });
    drop(rt);
    assert_eq!(board_bytes(dir.path(), &id), original);
    let mut reopened = State::from_root(dir.path().to_owned());
    assert!(reopened.select_note(&id));
    assert_eq!(reopened.note().unwrap(), &stored);
}

#[test]
fn board_narrow_window_does_not_overwrite_a_saved_wide_view() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    let id = s.current.clone();
    let b = s.note_mut().unwrap().board.as_mut().unwrap();
    b.items
        .push(Item::new(Kind::Rectangle, [0., 0.], [300., 100.]));
    b.zoom = 0.5;
    b.pan = [425., 185.];
    s.save();
    let original = board_bytes(&f.0, &id);
    let mut rt = runtime(s, (1440., 900.));
    rt.set_viewport((760., 680.), 2.);
    rt.frame(0.1);
    rt.frame(0.1);
    assert_eq!(scene(&rt).pan, [425., 185.]);
    assert!(rt.state.board.camera(scene(&rt)).pan[0] < 425.);
    rt.set_viewport((1440., 900.), 1.);
    rt.frame(0.1);
    rt.frame(0.1);
    assert_eq!(rt.state.board.camera(scene(&rt)), scene(&rt).camera());
    assert!(rt.state.pending_document_save.is_none());
    rt.update(|s, _| {
        s.create_doc_note("工作", None);
        s.save();
        assert!(!s.document_save_failed);
    });
    drop(rt);
    assert_eq!(board_bytes(&f.0, &id), original);
}

#[test]
fn board_explicit_zoom_persists_without_rewriting_the_markdown_or_edit_time() {
    let (dir, mut rt) = welcome_board_runtime();
    let id = rt.state.current.clone();
    let original = board_bytes(dir.path(), &id);
    let stored = rt.state.store.load_note(&id).unwrap();
    let visible = rt.state.board.camera(scene(&rt));
    tap(&mut rt, "zoom-in");
    let saved = scene(&rt).clone();
    assert!(rt.state.pending_document_save.is_some());
    assert!((saved.zoom - visible.zoom * 1.25).abs() < 0.0001);
    assert_eq!(rt.state.note().unwrap().updated, stored.updated);
    assert_eq!(rt.state.note().unwrap().preview, stored.preview);
    rt.update(|s, _| {
        s.finish_edit();
        s.save();
        assert!(!s.document_save_failed);
    });
    drop(rt);
    let after = board_bytes(dir.path(), &id);
    assert_eq!(after.0, original.0);
    assert_ne!(after.1, original.1);
    let reopened = runtime(State::from_root(dir.path().to_owned()), (1000., 736.));
    assert_eq!(scene(&reopened), &saved);
}

#[test]
fn board_cancelled_hand_drag_keeps_the_original_files() {
    let (dir, mut rt) = welcome_board_runtime();
    let id = rt.state.current.clone();
    let original = board_bytes(dir.path(), &id);
    let [x, y, w, h] = rect(&rt, "board-surface");
    let (x, y) = (x + w * 0.52, y + h * 0.55);
    tap(&mut rt, "tool-h");
    rt.pointer_down(x, y);
    rt.pointer_move(x + 10., y + 30.);
    rt.frame(0.01);
    assert!(rt.state.board.dragging());
    press(&mut rt, Key::Escape);
    rt.pointer_up(x + 10., y + 30.);
    rt.frame(0.01);
    assert!(!rt.state.board.dragging());
    assert!(rt.state.pending_document_save.is_none());
    rt.update(|s, _| s.save());
    assert_eq!(board_bytes(dir.path(), &id), original);
}

#[test]
fn board_first_pen_stroke_uses_the_visible_camera_and_survives_undo_redo() {
    let (dir, mut rt) = welcome_board_runtime();
    let n = scene(&rt).items.len();
    let initial = rt.state.board.camera(scene(&rt));
    assert!(initial.zoom < 1.);
    rt.set_viewport((1280., 900.), 2.);
    rt.frame(0.1);
    rt.frame(0.1);
    let camera = rt.state.board.camera(scene(&rt));
    assert!(camera.zoom > initial.zoom);
    let [x, y, w, h] = rect(&rt, "board-surface");
    let (u, v) = (w * 0.65, h * 0.57);
    tap(&mut rt, "tool-p");
    rt.pointer_down(x + u, y + v);
    rt.frame(0.01);
    assert!(rt.state.board.dragging());
    assert_eq!(rt.state.board.camera(scene(&rt)), camera);
    assert_eq!(scene(&rt).items.len(), n + 1);
    let start = camera.screen(scene(&rt).items[n].points[0]);
    assert!((start[0] - u).abs() < 0.01 && (start[1] - v).abs() < 0.01);
    rt.pointer_up(x + u + 24., y + v + 5.);
    rt.frame(0.01);
    assert_eq!(scene(&rt).camera(), camera);
    assert!(rt.state.pending_document_save.is_some());
    let drawn = scene(&rt).clone();
    command(&mut rt, 'z', false);
    assert_eq!(scene(&rt).items.len(), n);
    command(&mut rt, 'z', true);
    assert_eq!(scene(&rt), &drawn);
    rt.update(|s, _| {
        s.finish_edit();
        s.save();
        assert!(!s.document_save_failed);
    });
    drop(rt);
    let reopened = runtime(State::from_root(dir.path().to_owned()), (1280., 900.));
    assert_eq!(scene(&reopened), &drawn);
}

#[test]
fn board_deliberate_pan_commits_on_release_only_and_checks_external_changes() {
    let (dir, mut rt) = welcome_board_runtime();
    let id = rt.state.current.clone();
    let initial = rt.state.board.camera(scene(&rt));
    let saved = scene(&rt).camera();
    let original = board_bytes(dir.path(), &id);
    tap(&mut rt, "tool-h");
    let [x, y, w, h] = rect(&rt, "board-surface");
    let (x, y) = (x + w * 0.53, y + h * 0.55);
    rt.pointer_down(x, y);
    rt.pointer_move(x + 8., y + 18.);
    rt.frame(0.01);
    let moved = rt.state.board.camera(scene(&rt));
    assert_ne!(moved, initial);
    assert_eq!(scene(&rt).camera(), saved);
    assert!(rt.state.pending_document_save.is_none());
    rt.pointer_up(x + 8., y + 18.);
    rt.frame(0.01);
    assert_eq!(scene(&rt).camera(), moved);
    assert!(rt.state.pending_document_save.is_some());

    let index: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.path().join(".echo/index.json")).unwrap())
            .unwrap();
    let entry = index["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap();
    let path = dir.path().join(entry["layout"].as_str().unwrap());
    let mut changed = original.1.clone();
    changed.push(b'\n');
    std::fs::write(&path, &changed).unwrap();
    rt.update(|s, _| {
        assert!(!s.select_note(crate::welcome::DOCUMENT_ID));
        assert!(s.document_save_failed);
    });
    assert_eq!(rt.state.current, id);
    assert_eq!(scene(&rt).camera(), moved);
    assert_eq!(std::fs::read(&path).unwrap(), changed);
    std::fs::write(&path, &original.1).unwrap();
    rt.update(|s, _| {
        assert!(s.select_note(crate::welcome::DOCUMENT_ID));
        assert!(!s.document_save_failed);
    });
    drop(rt);
    assert_eq!(board_bytes(dir.path(), &id).0, original.0);
    let mut reopened = State::from_root(dir.path().to_owned());
    assert!(reopened.select_note(&id));
    assert_eq!(
        reopened.note().unwrap().board.as_ref().unwrap().camera(),
        moved
    );
}

#[test]
fn board_text_hit_testing_and_caret_reveal_share_the_fitted_view() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    let mut item = Item::new(Kind::Text, [1600., 780.], [2300., 820.]);
    item.text = "微风吹过，晚安。".into();
    item.font = 24.;
    let id = s.current.clone();
    s.note_mut()
        .unwrap()
        .board
        .as_mut()
        .unwrap()
        .items
        .push(item);
    s.save();
    let original = board_bytes(&f.0, &id);
    s.board.compact = true;
    s.board.request_fit();
    let mut rt = runtime(s, (1000., 736.));
    rt.frame(0.1);
    let visible = rt.state.board.camera(scene(&rt));
    let [x, y, _, _] = rect(&rt, "board-surface");
    let [u, v] = visible.screen([1600., 780.]);
    assert!(u < 210.);
    tap(&mut rt, "tool-t");
    rt.pointer_down(x + u + 1., y + v + 6.);
    rt.pointer_up(x + u + 1., y + v + 6.);
    rt.frame(0.02);
    assert_eq!(rt.state.board.editing(), Some(0));
    assert_eq!(rt.state.board_text.text, "微风吹过，晚安。");
    assert_eq!(rt.state.board_text.focus, 0);
    assert!((rect(&rt, "board-text")[0] - x - u).abs() < 1.);
    rt.update(|s, tx| {
        s.board.compact = false;
        tx.instant();
    });
    rt.frame(0.02);
    rt.frame(0.02);
    assert!(rt.state.board.camera(scene(&rt)).pan[0] > visible.pan[0]);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.board.editing(), None);
    assert!(!rt.state.board.can_undo(false));
    assert!(rt.state.pending_document_save.is_none());
    rt.update(|s, _| s.save());
    assert_eq!(board_bytes(&f.0, &id), original);
}
