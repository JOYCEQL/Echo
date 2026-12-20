use echo_board::{Command, Engine, Item, Kind, PictureData, Scene, Tool};
use std::sync::Arc;

fn pen() -> Engine {
    let mut engine = Engine::default();
    engine.set_tool(Tool::Draw(Kind::Pen));
    engine
}

fn line(engine: &mut Engine, scene: &mut Scene, x: f32) {
    engine.begin(scene, [x, 10.], 1, false);
    engine.motion(scene, [x + 20., 10.], [20., 0.], false);
    engine.end(scene, false);
}

#[test]
fn ink_is_visible_on_contact_and_a_tap_stays_centered_through_export() {
    let mut scene = Scene::default();
    let mut engine = pen();
    let p = [72., 91.];
    engine.begin(&mut scene, p, 1, false);
    let dot = scene.items[0].drawing(1.);
    assert_eq!(dot.solids.len(), 1);
    assert_eq!(
        echo_board::bounds(dot.solids[0].iter().copied()),
        [-1., -1., 1., 1.]
    );
    engine.end(&mut scene, false);
    assert_eq!(scene.items[0].points, [p, p]);
    assert_eq!(scene.hit(p), Some(0));
    assert!(scene.svg().contains("<polygon"));
    let restored = Scene::from_excalidraw(&scene.to_excalidraw().unwrap()).unwrap();
    assert_eq!(restored.items[0].points, [p, p]);
    assert_eq!(restored.items[0].drawing(1.).solids, dot.solids);
}

#[test]
fn slow_ink_tracks_subpoint_movements_without_duplicate_samples() {
    for zoom in [0.25, 1., 4.] {
        let mut engine = pen();
        engine.snap = true;
        let mut scene = Scene {
            zoom,
            pan: [7., -3.],
            ..Scene::default()
        };
        let start = [45., 55.];
        engine.begin(&mut scene, start, 1, false);
        for i in 1..=17 {
            let tip = [45. + i as f32 * 0.25, 55.];
            engine.motion(&mut scene, tip, [0.25, 0.], false);
            assert_eq!(scene.items[0].points.last(), Some(&scene.world(tip)));
        }
        engine.end(&mut scene, false);
        let path = &scene.items[0].points;
        assert_eq!(path.first(), Some(&scene.world(start)));
        assert!(path.len() <= 6);
        assert!(path.windows(2).all(|w| w[0] != w[1]));
        scene.validate().unwrap();
    }
}

#[test]
fn ink_history_keeps_only_the_added_stroke_and_respects_the_limit() {
    let mut engine = pen();
    let mut scene = Scene::default();
    let picture = Arc::new(PictureData::new(
        "image/png",
        include_bytes!("../../../assets/architecture.png"),
    ));
    let mut item = Item::new(Kind::Picture, [0., 0.], [50., 50.]);
    item.picture = Some(picture.clone());
    scene.items.push(item);
    for i in 0..90 {
        line(&mut engine, &mut scene, i as f32);
    }
    assert_eq!(Arc::strong_count(&picture), 2);
    for _ in 0..80 {
        engine.undo(&mut scene, false);
    }
    assert_eq!(scene.items.len(), 11);
    assert!(!engine.can_undo(false));
    for _ in 0..80 {
        engine.undo(&mut scene, true);
    }
    assert_eq!(scene.items.len(), 91);
    assert_eq!(Arc::strong_count(&picture), 2);
}

#[test]
fn strokes_interleave_with_snapshots_cancel_and_redo() {
    let mut engine = pen();
    let mut scene = Scene::default();
    let mut snapshots = vec![scene.clone()];
    line(&mut engine, &mut scene, 11.);
    snapshots.push(scene.clone());
    engine.apply(&mut scene, Command::SelectAll);
    engine.apply(&mut scene, Command::Nudge([2., 3.]));
    snapshots.push(scene.clone());
    engine.set_tool(Tool::Draw(Kind::Pen));
    line(&mut engine, &mut scene, 54.);
    snapshots.push(scene.clone());
    engine.apply(&mut scene, Command::Clear);
    snapshots.push(scene.clone());
    for old in snapshots[..4].iter().rev() {
        engine.undo(&mut scene, false);
        assert_eq!(&scene, old);
        assert!(engine.take_change(false));
    }
    for new in &snapshots[1..] {
        engine.undo(&mut scene, true);
        assert_eq!(&scene, new);
        assert!(engine.take_change(false));
    }
    engine.undo(&mut scene, false);
    assert!(engine.take_change(false));
    engine.set_tool(Tool::Draw(Kind::Pen));
    engine.begin(&mut scene, [1., 2.], 1, false);
    engine.motion(&mut scene, [3., 4.], [2., 2.], false);
    engine.end(&mut scene, true);
    assert_eq!(scene, snapshots[3]);
    assert!(!engine.take_change(false));
    assert!(engine.can_undo(true));
    line(&mut engine, &mut scene, 80.);
    assert!(!engine.can_undo(true));
    engine.undo(&mut scene, false);
    assert_eq!(scene, snapshots[3]);
}
