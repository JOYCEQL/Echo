//! Rune adapters for the standalone whiteboard engine.
mod transfer;
mod view;
use crate::model::{State, WorkspaceMode};
use echo_board::{Kind::*, Tool::*, *};
use rune::{Key, KeyEvent, Phase, TextEdit, Tx};
pub use transfer::export;
pub use view::{options, view};
const TOOLS: [(Tool, &str, &str, &str); 16] = [
    (Hand, "平移", "Hand", "h"),
    (Select, "选择", "Select", "v"),
    (Draw(Rectangle), "矩形", "Rectangle", "r"),
    (Draw(Diamond), "菱形", "Diamond", "d"),
    (Draw(Ellipse), "椭圆", "Ellipse", "o"),
    (Draw(Arrow), "箭头", "Arrow", "a"),
    (Draw(Line), "线段", "Line", "l"),
    (Draw(Pen), "画笔", "Draw", "p"),
    (Draw(Text), "文字", "Text", "t"),
    (Draw(Sticky), "便签", "Sticky note", "s"),
    (Draw(Frame), "画框", "Frame", "f"),
    (Draw(Picture), "插入图片", "Insert image", "i"),
    (Lasso, "套索", "Lasso", "q"),
    (Bucket, "填色", "Paint bucket", "b"),
    (Laser, "激光笔", "Laser pointer", "k"),
    (Eraser, "橡皮擦", "Eraser", "e"),
];
fn update(s: &mut State, edit: impl FnOnce(&mut Engine, &mut Scene)) {
    let Some(note) = s.notes.iter_mut().find(|n| n.id == s.current) else {
        return;
    };
    let Some(scene) = note.board.as_mut() else {
        return;
    };
    let view = (scene.pan, scene.zoom);
    edit(&mut s.board, scene);
    if s.board.take_change(view != (scene.pan, scene.zoom)) {
        note.updated = crate::model::now();
        note.stamp = "刚刚".into();
        note.preview = scene.preview();
        s.queue_document_save();
    }
}
fn finish_text(s: &mut State) {
    if s.board.editing().is_some() {
        let value = std::mem::take(&mut s.board_text.text);
        update(s, |engine, scene| {
            engine.finish_text(scene, &value, view::text_size)
        });
    }
}
fn focus_text(s: &mut State, pointer: Option<Point>, tx: &mut Tx) {
    if let Some(id) = s.board.editing() {
        let scene = s.note().unwrap().board.as_ref().unwrap();
        let item = &scene.items[id];
        let mut edit = TextEdit::new(&item.text);
        if let Some(p) = pointer {
            edit.set_caret(view::caret_at(scene, item, p));
        }
        s.board_text = edit;
        tx.focus("board-text", false);
    }
}
pub fn finish(s: &mut State) {
    if s.board.dragging() {
        update(s, |c, scene| c.end(scene, false));
    }
    finish_text(s);
}

fn read_picture(path: &std::path::Path) -> Result<(PictureData, Point), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mime = match reader.format() {
        Some(image::ImageFormat::Png) => "image/png",
        Some(image::ImageFormat::Jpeg) => "image/jpeg",
        Some(image::ImageFormat::WebP) => "image/webp",
        Some(image::ImageFormat::Gif) => "image/gif",
        _ => return Err("PNG / JPEG / WebP / GIF".into()),
    };
    let (w, h) = reader.into_dimensions().map_err(|e| e.to_string())?;
    let data = PictureData::new(mime, &bytes);
    data.validate()?;
    Ok((data, [w as f32, h as f32]))
}
fn choose_tool(s: &mut State, tool: Tool, tx: &mut Tx) {
    finish(s);
    tx.blur();
    if s.board.view_only && !matches!(tool, Hand | Laser) {
        return;
    }
    if tool == Draw(Picture) {
        let page = s.current.clone();
        let options = rune::FileDialogOptions {
            title: s.tr("插入图片").into(),
            ..Default::default()
        }
        .filter("Images", &["png", "jpg", "jpeg", "webp", "gif"]);
        tx.open_file(options, move |s: &mut State, result, tx| {
            if page != s.current {
                return;
            }
            let result = result
                .map_err(|e| e.to_string())
                .and_then(|path| path.as_deref().map(read_picture).transpose());
            match result {
                Ok(Some((data, size))) => update(s, |c, scene| c.insert_picture(scene, data, size)),
                Ok(None) => return,
                Err(err) => s.message = Some(format!("{}: {err}", s.tr("图片无法读取"))),
            }
            tx.instant();
        });
    } else {
        s.board.set_tool(tool);
    }
    tx.instant();
}
pub fn poll(s: &mut State) -> bool {
    if s.board
        .laser_end
        .is_some_and(|t| t.elapsed().as_millis() >= 550)
    {
        s.board.trace.clear();
        s.board.laser_end = None;
        return true;
    }
    if s.mode == WorkspaceMode::Whiteboard && s.board.editing().is_some() && !s.board_text.focused {
        finish(s);
        true
    } else {
        false
    }
}
fn drag(s: &mut State, d: &mut rune::Drag, tx: &mut Tx) {
    let p = [d.x, d.y];
    if d.phase == Phase::Down {
        tx.blur();
        if s.board.editing().is_some() {
            finish_text(s);
            s.board.set_tool(s.board.tool());
            tx.instant();
            return;
        }
    }
    update(s, |c, scene| match d.phase {
        Phase::Down => {
            let mods = tx.mods();
            if c.tool() == Draw(Text)
                && let Some(index) = view::text_target(scene, p, !mods.cmd && !mods.ctrl)
            {
                c.edit_text(scene, index);
            } else {
                c.begin(scene, p, d.clicks, mods.shift);
                // A free-text click anchors the middle of the first line. Grid
                // snapping already supplies the origin, as do existing labels.
                if !c.snap
                    && let Some(id) = c.editing()
                {
                    let item = &mut scene.items[id];
                    if item.kind == Text && item.text.is_empty() {
                        let offset = view::text_size(item)[1] / 2.;
                        for point in &mut item.points {
                            point[1] -= offset;
                        }
                    }
                }
            }
        }
        Phase::Move => c.motion(scene, p, [d.dx, d.dy], tx.mods().shift),
        Phase::Up => {
            if !d.cancelled() && (d.dx != 0. || d.dy != 0.) {
                c.motion(scene, p, [d.dx, d.dy], tx.mods().shift);
            }
            c.end(scene, d.cancelled());
        }
    });
    if d.phase == Phase::Down {
        focus_text(s, Some(p), tx);
    }
    if s.board.laser_end.is_some() {
        tx.wake_after(std::time::Duration::from_millis(570));
    }
    tx.instant();
}
pub fn key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.board.editing().is_some() || s.board.searching && s.board_query.focused {
        return false;
    }
    if e.key == Key::Escape {
        s.board.zen = false;
        s.board.searching = false;
        s.board.view_only = false;
        update(s, |c, scene| {
            c.end(scene, true);
            c.set_tool(Select)
        });
    } else if s.board.dragging() {
        return false;
    } else if e.is_command('f') {
        view::search(s, tx);
    } else if !e.mods.shift && (e.is_command('c') || e.is_command('x') || e.is_command('v')) {
        if e.is_command('v') {
            transfer::paste(s, tx);
        } else {
            transfer::copy(s, e.is_command('x'), tx);
        }
    } else if e.is_command('z') || e.is_command('y') {
        update(s, |c, scene| {
            c.undo(scene, e.mods.shift || e.is_command('y'))
        });
    } else if let Some(cmd) = [
        ('a', Command::SelectAll),
        ('d', Command::Duplicate),
        ('c', Command::CopyStyle),
        ('v', Command::PasteStyle),
        (
            'g',
            if e.mods.shift {
                Command::Ungroup
            } else {
                Command::Group
            },
        ),
        (
            ']',
            if e.mods.shift {
                Command::Front
            } else {
                Command::Step(true)
            },
        ),
        (
            '[',
            if e.mods.shift {
                Command::Back
            } else {
                Command::Step(false)
            },
        ),
    ]
    .into_iter()
    .find_map(|(ch, cmd)| e.is_command(ch).then_some(cmd))
    {
        update(s, |c, scene| c.apply(scene, cmd));
    } else if e.is_command('2') {
        update(s, |c, scene| c.zoom_selection(scene));
    } else if e.is_command('0') {
        update(s, |_, scene| {
            scene.zoom = 1.;
            scene.pan = [0.; 2]
        });
    } else if e.is_command('1') {
        update(s, |c, scene| c.fit(scene));
    } else if e.is_command('=') || e.is_command('+') || e.is_command('-') {
        update(s, |c, scene| {
            c.zoom(scene, if e.is_command('-') { 0.8 } else { 1.25 })
        });
    } else if e.mods.cmd || e.mods.alt {
        return false;
    } else if let Key::Text(key) = &e.key {
        if key == " " {
            choose_tool(s, Hand, tx);
            return true;
        }
        if let Some(n) = key.parse::<usize>().ok().filter(|n| *n < 10) {
            choose_tool(s, TOOLS[if n == 0 { TOOLS.len() - 1 } else { n }].0, tx);
            return true;
        }
        let Some((tool, ..)) = TOOLS
            .iter()
            .find(|(_, _, _, k)| key.eq_ignore_ascii_case(k))
        else {
            return false;
        };
        choose_tool(s, *tool, tx);
    } else if matches!(e.key, Key::Delete | Key::Backspace) {
        update(s, |c, scene| c.delete(scene));
    } else if e.key == Key::Enter && s.board.selected().len() == 1 {
        update(s, |c, scene| c.edit_selected(scene));
        focus_text(s, None, tx);
    } else if !s.board.selected().is_empty()
        && matches!(e.key, Key::Left | Key::Right | Key::Up | Key::Down)
    {
        let step = if e.mods.shift { 10. } else { 1. };
        let d = match e.key {
            Key::Left => [-step, 0.],
            Key::Right => [step, 0.],
            Key::Up => [0., -step],
            _ => [0., step],
        };
        update(s, |c, scene| c.apply(scene, Command::Nudge(d)));
    } else {
        return false;
    }
    tx.instant();
    true
}
pub fn example() -> Scene {
    let mut scene = Scene::default();
    let mut push = |kind, a, b, ink, text: &str| {
        scene.items.push(Item {
            ink,
            filled: true,
            width: 2.,
            font: 18.,
            text: text.into(),
            ..Item::new(kind, a, b)
        });
    };
    push(
        Text,
        [88., 138.],
        [340., 172.],
        0,
        "A Saturday by the river",
    );
    push(Rectangle, [82., 252.], [244., 332.], 3, "Bookshop");
    push(Arrow, [260., 290.], [340., 290.], 0, "");
    push(Ellipse, [356., 239.], [524., 342.], 2, "Riverside");
    push(Arrow, [540., 290.], [620., 290.], 0, "");
    push(Rectangle, [636., 252.], [792., 332.], 4, "Bakery");
    push(Arrow, [440., 364.], [440., 441.], 0, "");
    push(Diamond, [329., 460.], [550., 584.], 5, "Picnic?");
    for (id, from, to) in [(2, 1, 3), (4, 3, 5), (6, 3, 7)] {
        for (k, target) in [from, to].into_iter().enumerate() {
            scene.bind(id, k, center(scene.items[target].bounds()));
        }
    }
    scene.resolve();
    scene
}
