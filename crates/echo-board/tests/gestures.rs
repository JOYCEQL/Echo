use echo_board::{Command, Engine, Item, Kind::*, PictureData, Scene, Tool, center, inside, sub};
use std::sync::Arc;

fn row() -> Scene {
    Scene {
        items: (0..6)
            .map(|n| {
                let x = 40. * n as f32;
                Item::new(Rectangle, [x, 20.], [x + 20., 40.])
            })
            .collect(),
        ..Scene::default()
    }
}

#[test]
fn shift_marquee_adds_groups_without_accumulating_or_losing_the_previous_selection() {
    let mut scene = row();
    scene.items[1].groups = vec![12, 15];
    scene.items[4].groups = vec![15];
    scene.items[2].locked = true;
    let original = scene.clone();
    let mut engine = Engine::default();
    engine.select_at(&scene, [10., 30.]);
    let start = [30., 5.];
    engine.begin(&mut scene, start, 1, true);
    for (p, expected) in [
        ([150., 50.], &[0, 1, 3, 4][..]),
        ([110., 50.], &[0, 1, 4][..]),
        (start, &[0][..]),
        ([70., 50.], &[0, 1, 4][..]),
    ] {
        engine.motion(&mut scene, p, sub(p, start), true);
        assert_eq!(engine.selected(), expected);
    }
    engine.end(&mut scene, false);
    engine.begin(&mut scene, [210., 75.], 1, false);
    engine.motion(&mut scene, [90., 5.], [-120., -70.], false);
    assert_eq!(engine.selected(), &[1, 3, 4]);
    engine.end(&mut scene, true);
    assert_eq!(engine.selected(), &[0, 1, 4]);
    assert_eq!(scene, original);
    assert!(!engine.take_change(false));
    assert!(!engine.can_undo(false));
}

#[test]
fn freehand_select_matches_polygon_even_at_crossings_and_includes_frame_members() {
    let mut scene = row();
    scene.items[1].kind = Frame;
    scene.items[1].anchor = Some(3);
    scene.items[5].frame = Some(3);
    scene.items[2].locked = true;
    scene.items[3].angle = 1.3;
    scene.validate().unwrap();
    let mut engine = Engine::default();
    engine.set_tool(Tool::Lasso);
    let start = [-8., 5.];
    engine.begin(&mut scene, start, 1, false);
    for p in [
        [82., 5.],
        [82., 60.],
        [-8., 60.],
        [110., 1.],
        [190., 49.],
        [130., 30.],
        [12., 60.],
        start,
    ] {
        engine.motion(&mut scene, p, sub(p, start), false);
        let mut expected: Vec<_> = scene
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| !item.locked && inside(&engine.trace, center(item.extent())))
            .map(|(i, _)| i)
            .collect();
        if expected.contains(&1) && !expected.contains(&5) {
            expected.push(5);
        }
        assert_eq!(engine.selected(), expected);
    }
    engine.end(&mut scene, false);
    assert!(!engine.can_undo(false));
}

#[test]
fn selection_and_erase_misses_do_not_retain_scene_or_snap_on_contact() {
    let mut scene = row();
    let picture = Arc::new(PictureData::new(
        "image/png",
        include_bytes!("../../../assets/architecture.png"),
    ));
    scene.items[1].kind = Picture;
    scene.items[1].picture = Some(picture.clone());
    let mut engine = Engine::default();
    engine.snap = true;
    for (tool, p) in [
        (Tool::Select, [10., 30.]),
        (Tool::Select, [0., 0.]),
        (Tool::Eraser, [-10., 75.]),
    ] {
        engine.set_tool(tool);
        engine.begin(&mut scene, p, 1, false);
        assert_eq!(Arc::strong_count(&picture), 2);
        engine.motion(&mut scene, p, [0., 0.], false);
        engine.end(&mut scene, false);
        assert_eq!(scene.items[0].points[0], [0., 20.]);
        assert!(!engine.can_undo(false));
    }
    engine.set_tool(Tool::Select);
    engine.begin(&mut scene, [10., 30.], 1, false);
    engine.motion(&mut scene, [35., 30.], [25., 0.], false);
    engine.end(&mut scene, false);
    assert_eq!(scene.items[0].points[0], [24., 24.]);
    engine.undo(&mut scene, false);
    assert_eq!(scene.items[0].points[0], [0., 20.]);
}

#[test]
fn zoomed_thick_ink_is_selectable_and_erasable_to_the_visible_edge() {
    let mut scene = Scene {
        zoom: 5.,
        ..Scene::default()
    };
    for kind in [Line, Pen, Arrow] {
        let mut item = Item::new(kind, [20., 10.], [60., 10.]);
        item.width = 12.;
        item.style.pressure = false;
        scene.items = vec![item];
        assert_eq!(scene.hit([30., 15.8]), Some(0));
        assert_eq!(scene.hit([30., 17.1]), None);
        let mut engine = Engine::default();
        engine.set_tool(Tool::Eraser);
        engine.begin(&mut scene, [0., 79.], 1, false);
        engine.motion(&mut scene, [360., 79.], [360., 0.], false);
        engine.end(&mut scene, false);
        assert!(scene.items.is_empty());
    }
}

#[test]
fn fast_eraser_crosses_even_a_single_dot_and_leaves_locked_and_distant_ink() {
    for z in [0.25, 1., 5.] {
        let mut scene = Scene {
            zoom: z,
            ..Scene::default()
        };
        for (x, y, locked) in [(88., 50., false), (200., 50., true), (232., 80., false)] {
            let p = [x / z, y / z];
            let mut dot = Item::new(Pen, p, p);
            dot.width = 0.5;
            dot.locked = locked;
            scene.items.push(dot);
        }
        let old = scene.clone();
        let mut engine = Engine::default();
        engine.set_tool(Tool::Eraser);
        engine.begin(&mut scene, [0., 50.], 1, false);
        engine.motion(&mut scene, [4096., 50.], [4096., 0.], false);
        engine.end(&mut scene, false);
        assert_eq!(scene.items, old.items[1..]);
        engine.undo(&mut scene, false);
        assert_eq!(scene, old);
    }
}

#[test]
fn erase_groups_and_arrows_in_multiple_passes_is_one_reversible_edit() {
    let mut scene = row();
    scene.items[0].anchor = Some(77);
    scene.items[1].locked = true;
    scene.items[2].anchor = Some(78);
    scene.items[2].kind = Frame;
    scene.items[3].frame = Some(78);
    scene.items[3].groups = vec![9];
    scene.items[4].groups = vec![9];
    let mut arrow = Item::new(Arrow, [10., 30.], [10., 130.]);
    arrow.links[0] = Some(77);
    scene.items.push(arrow);
    scene.resolve();
    scene.validate().unwrap();
    let old = scene.clone();
    let mut engine = Engine::default();
    engine.set_tool(Tool::Eraser);
    for cancel in [true, false] {
        engine.begin(&mut scene, [10., 30.], 1, false);
        engine.motion(&mut scene, [62., 30.], [52., 0.], false);
        engine.motion(&mut scene, [131., 30.], [121., 0.], false);
        engine.end(&mut scene, cancel);
        scene.validate().unwrap();
        if cancel {
            assert_eq!(scene, old);
            assert!(!engine.can_undo(false));
        }
    }
    assert_eq!(scene.items.len(), 4);
    assert!(scene.items[0].locked);
    assert_eq!(scene.items[1].groups, [9]);
    assert_eq!(scene.items[3].links, [None; 2]);
    let after = scene.clone();
    engine.undo(&mut scene, false);
    assert_eq!(scene, old);
    assert!(!engine.can_undo(false));
    engine.undo(&mut scene, true);
    assert_eq!(scene, after);
    engine.apply(&mut scene, Command::SelectAll);
    engine.apply(&mut scene, Command::Nudge([1., 0.]));
    engine.undo(&mut scene, false);
    assert_eq!(scene, after);
    engine.undo(&mut scene, false);
    assert_eq!(scene, old);
}

#[test]
fn reverse_sweeps_merge_by_original_order_and_do_not_keep_untouched_images() {
    let mut scene = row();
    let pic = Arc::new(PictureData::new(
        "image/png",
        include_bytes!("../../../assets/architecture.png"),
    ));
    scene.items[1].kind = Picture;
    scene.items[1].picture = Some(pic.clone());
    scene.items[1].locked = true;
    scene.items[3].locked = true;
    let original = scene.clone();
    let mut engine = Engine::default();
    engine.set_tool(Tool::Eraser);
    let start = [210., 30.];
    for cancel in [true, false] {
        engine.begin(&mut scene, start, 1, false);
        for p in [[158., 30.], [77., 30.], [-5., 30.]] {
            engine.motion(&mut scene, p, sub(p, start), false);
        }
        assert_eq!(Arc::strong_count(&pic), 3);
        engine.end(&mut scene, cancel);
        if cancel {
            assert_eq!(scene, original);
            assert!(!engine.can_undo(false));
        }
    }
    let survivors = [original.items[1].clone(), original.items[3].clone()];
    for _ in 0..4 {
        assert_eq!(scene.items, survivors);
        engine.undo(&mut scene, false);
        assert_eq!(scene, original);
        engine.undo(&mut scene, true);
    }
    engine.undo(&mut scene, false);
    engine.begin(&mut scene, [-3., 90.], 1, false);
    engine.end(&mut scene, false);
    assert!(engine.can_undo(true));
    engine.set_tool(Tool::Draw(Pen));
    engine.begin(&mut scene, [10., 90.], 1, false);
    engine.end(&mut scene, false);
    assert!(!engine.can_undo(true));
    engine.set_tool(Tool::Eraser);
    engine.begin(&mut scene, [10., 90.], 1, false);
    engine.end(&mut scene, false);
    assert_eq!(scene, original);
    engine.undo(&mut scene, false);
    assert_eq!(scene.items.last().unwrap().kind, Pen);
    engine.undo(&mut scene, false);
    assert_eq!(scene, original);
}

#[test]
fn crossing_an_anchor_after_erasing_other_items_restores_frame_and_arrow() {
    let mut scene = row();
    scene.items[1].kind = Frame;
    scene.items[1].anchor = Some(2);
    scene.items[5].frame = Some(2);
    scene.items[3].anchor = Some(3);
    let mut arrow = Item::new(Arrow, [130., 30.], [130., 180.]);
    arrow.links[0] = Some(3);
    scene.items.push(arrow);
    scene.resolve();
    scene.validate().unwrap();
    let old = scene.clone();
    let mut engine = Engine::default();
    engine.set_tool(Tool::Eraser);
    let start = [10., 30.];
    for cancel in [true, false] {
        engine.begin(&mut scene, start, 1, false);
        for p in [[19., 30.], [55., 30.], [99., 30.], [136., 30.]] {
            engine.motion(&mut scene, p, sub(p, start), false);
            scene.validate().unwrap();
        }
        engine.end(&mut scene, cancel);
        if cancel {
            assert_eq!(scene, old);
        }
    }
    assert_eq!(scene.items.len(), 3);
    assert_eq!(scene.items[1].frame, None);
    assert_eq!(scene.items[2].links, [None; 2]);
    let new = scene.clone();
    engine.undo(&mut scene, false);
    assert_eq!(scene, old);
    engine.undo(&mut scene, true);
    assert_eq!(scene, new);
}

fn swept(item: Item, a: [f32; 2], b: [f32; 2]) -> bool {
    let mut scene = Scene {
        items: vec![item],
        ..Scene::default()
    };
    let mut engine = Engine::default();
    engine.set_tool(Tool::Eraser);
    engine.begin(&mut scene, a, 1, false);
    engine.motion(&mut scene, b, sub(b, a), false);
    engine.end(&mut scene, false);
    scene.items.is_empty()
}

#[test]
fn erase_follows_diagonals_and_contours_instead_of_their_bounding_boxes() {
    use echo_board::{Route, rotate};
    let a = [-40., 50.];
    let b = [140., 50.];
    for kind in [Ellipse, Diamond, Rectangle, Sticky, Frame, Text] {
        let mut item = Item::new(kind, [0., 0.], [100., 100.]);
        for angle in [0., 0.73, -1.57] {
            item.angle = angle;
            let local = |p| rotate(p, [50., 50.], angle);
            assert!(swept(item.clone(), local(a), local(b)));
            assert!(!swept(item.clone(), local([-20., 10.]), local([10., -25.])));
            assert_eq!(
                swept(item.clone(), local([-20., 3.]), local([4., 3.])),
                !matches!(kind, Diamond | Ellipse)
            );
            assert_eq!(
                swept(item.clone(), local([35., 35.]), local([60., 60.])),
                kind != Frame
            );
        }
    }
    let line = Item::new(Line, [0., 0.], [100., 100.]);
    assert!(swept(line.clone(), [80., -50.], [-30., 60.]));
    assert!(!swept(line.clone(), [-10., 40.], [40., 90.]));
    for route in [Route::Curve, Route::Straight, Route::Elbow] {
        let mut arrow = Item::new(Arrow, [10., 10.], [90., 90.]);
        arrow.style.route = route;
        assert!(swept(arrow.clone(), a, b));
        assert!(!swept(arrow, [-50., -5.], [150., -5.]));
    }
}

#[test]
fn motion_tracks_only_moved_geometry_and_connected_endpoints() {
    let mut scene = row();
    let pic = Arc::new(PictureData::new(
        "image/png",
        include_bytes!("../../../assets/architecture.png"),
    ));
    scene.items[5].kind = Picture;
    scene.items[5].picture = Some(pic.clone());
    scene.items[0].groups = vec![7];
    scene.items[2].groups = vec![7];
    let i = scene.items.len();
    scene.items.push(Item::new(Arrow, [0.; 2], [1.; 2]));
    scene.bind(i, 0, [10., 30.]);
    scene.bind(i, 1, [170., 30.]);
    scene.resolve();
    let old = scene.clone();
    let mut engine = Engine::default();
    for cancel in [true, false] {
        engine.set_tool(Tool::Select);
        engine.begin(&mut scene, [10., 30.], 1, false);
        assert_eq!(engine.selected(), &[0, 2]);
        engine.motion(&mut scene, [21., 89.], [11., 59.], true);
        assert_eq!(scene.items[0].points[0], [0., 79.]);
        assert_eq!(scene.items[2].points[0], [80., 79.]);
        assert_eq!(scene.items[4], old.items[4]);
        assert_eq!(scene.items[i].links, old.items[i].links);
        assert_ne!(scene.items[i].points, old.items[i].points);
        assert_eq!(Arc::strong_count(&pic), 3);
        engine.end(&mut scene, cancel);
        if cancel {
            assert_eq!(scene, old);
            assert!(!engine.can_undo(false));
        }
    }
    let shifted = scene.clone();
    engine.undo(&mut scene, false);
    assert_eq!(scene, old);
    engine.undo(&mut scene, true);
    assert_eq!(scene, shifted);
    let mid = center(scene.items[i].bounds());
    engine.begin(&mut scene, mid, 1, false);
    assert_eq!(engine.selected(), &[i]);
    engine.motion(&mut scene, [mid[0], mid[1] + 30.], [0., 30.], false);
    engine.end(&mut scene, false);
    assert_eq!(scene.items[i].links, [None; 2]);
    engine.undo(&mut scene, false);
    assert_eq!(scene, shifted);
    engine.undo(&mut scene, false);
    assert_eq!(scene, old);
}

#[test]
fn guides_snap_only_to_unselected_geometry_and_do_not_drift() {
    let mut scene = row();
    scene.items.truncate(3);
    scene.items[1].locked = true;
    scene.items[0].groups = vec![42];
    scene.items[2].groups = vec![42];
    let old = scene.clone();
    let mut engine = Engine::default();
    engine.guides = true;
    engine.begin(&mut scene, [10., 30.], 1, false);
    for p in [[12., 27.], [48., 31.], [12., 27.], [48., 31.]] {
        engine.motion(&mut scene, p, sub(p, [10., 30.]), false);
        let snapped = p[0] == 48.;
        assert_eq!(
            scene.items[0].points[0],
            [if snapped { 40. } else { 0. }, 20.]
        );
        assert_eq!(
            scene.items[2].points[0],
            [if snapped { 120. } else { 80. }, 20.]
        );
        assert_eq!(engine.guide[0], Some(if snapped { 40. } else { 50. }));
        assert_eq!(scene.items[1], old.items[1]);
    }
    engine.end(&mut scene, false);
    assert_eq!(engine.guide, [None; 2]);
    engine.undo(&mut scene, false);
    assert_eq!(scene, old);
}
