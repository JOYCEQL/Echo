use echo_board::{BoardChange, Engine, Item, Kind, Scene};

fn drawing() -> Scene {
    Scene {
        items: vec![
            Item::new(Kind::Rectangle, [1000., 1000.], [1500., 1400.]),
            Item::new(Kind::Line, [2150., 1000.], [2250., 1000.]),
        ],
        ..Scene::default()
    }
}

#[test]
fn a_window_projection_matches_standalone_layout_without_changing_the_scene() {
    let mut engine = Engine::default();
    let mut direct = Engine::default();
    let scene = drawing();
    let original = serde_json::to_vec(&scene).unwrap();
    for size in [[740., 520.], [300., 400.], [1600., 900.]] {
        let mut projected = scene.clone();
        engine.request_fit();
        direct.request_fit();
        assert!(!engine.preview_layout(&scene, [0., 0.]));
        assert!(engine.preview_layout(&scene, size));
        assert!(!engine.preview_layout(&scene, size));
        assert!(direct.layout(&mut projected, size));
        assert_eq!(engine.camera(&scene), projected.camera());
        assert_eq!(serde_json::to_vec(&scene).unwrap(), original);
    }
}

#[test]
fn selection_and_handles_use_the_painted_scale_without_creating_history() {
    let mut scene = drawing();
    let original = scene.clone();
    let mut engine = Engine::default();
    engine.request_fit();
    assert!(engine.preview_layout(&scene, [350., 490.]));
    let view = engine.camera(&scene);
    assert!(view.zoom < 0.4);
    let edge = view.screen([1000., 1050.]);
    assert_eq!(
        engine.input(&mut scene, |e, s| e.select_at(s, edge)),
        BoardChange::None
    );
    assert_eq!(engine.selected(), &[0]);
    let top = view.screen([1250., 1000.]);
    let handle = view.screen(engine.rotation_handle(&scene).unwrap());
    assert!((top[1] - handle[1] - 26.).abs() < 0.001);
    let end = view.screen([2250., 1000.]);
    assert_eq!(
        engine.input(&mut scene, |e, s| e.select_at(s, end)),
        BoardChange::None
    );
    assert_eq!(engine.selected(), &[1]);
    assert_eq!(engine.handles(&scene).len(), 2);
    assert!(engine.preview_layout(&scene, [1200., 850.]));
    assert_eq!(engine.handles(&scene).len(), 3);
    assert_eq!(scene, original);
    assert!(!engine.can_undo(false));
}

#[test]
fn manual_zoom_ends_auto_fit_and_remains_anchored_to_the_pointer() {
    let mut scene = drawing();
    let mut engine = Engine::default();
    engine.request_fit();
    engine.preview_layout(&scene, [740., 520.]);
    let before = engine.camera(&scene);
    let focus = [1400., 1160.];
    let screen = before.screen(focus);
    assert_eq!(
        engine.input(&mut scene, |e, s| e.zoom_at(s, screen, 1.5)),
        BoardChange::Camera
    );
    let after = scene.camera();
    assert!((after.zoom - before.zoom * 1.5).abs() < 0.0001);
    for (a, b) in after.screen(focus).into_iter().zip(screen) {
        assert!((a - b).abs() < 0.001);
    }
    engine.preview_layout(&scene, [420., 400.]);
    assert_eq!(engine.camera(&scene).zoom, after.zoom);
    assert_eq!(scene.camera(), after);
    assert!(!engine.can_undo(false));
}
