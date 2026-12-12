use super::*;
use crate::{
    icons::*,
    tokens::{control, radius, text, weight},
    ui::{c, font, label, nav_hover, theme_ink, theme_muted},
};
use rune::{Color, Cursor, El, Shape, el, row, text_input};

pub(super) const INKS: [(u32, u32); 6] = [
    (0x262932, 0xf1f2f6),
    (0xde5359, 0xff999c),
    (0x158063, 0x68d9b6),
    (0x3369c9, 0x8bb9ff),
    (0xc57318, 0xffc16b),
    (0x7954cc, 0xb89afa),
];
fn ink(s: &State, n: usize) -> Color {
    let (light, dark) = INKS[n];
    c(s.theme().choose(light, dark))
}
fn accent(s: &State) -> Color {
    c(crate::ui::accent(s))
}
fn tr<'a>(s: &State, zh: &'a str, en: &'a str) -> &'a str {
    if s.language.is_english() { en } else { zh }
}

pub fn options(s: &State) -> El {
    let id = s.current.clone();
    el().key("board-more")
        .size(control::ICON_BTN_MD, control::ICON_BTN_MD)
        .radius(radius::SM)
        .center()
        .role("button")
        .label(tr(s, "白板选项", "Whiteboard options"))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .hover(nav_hover(s))
        .child(ico(&MORE_HORIZONTAL, control::ICON_MD).color(c(theme_muted(s.theme()))))
        .on_layout_tx(|s: &mut State, r, tx| {
            s.doc_options_anchor = r;
            tx.live_only();
        })
        .on_press_tx(move |s: &mut State, tx| {
            let [x, y, w, h] = s.doc_options_anchor;
            crate::navigation::page_menu(
                s,
                &id,
                [x + w, y + h + 6.],
                Some("board-more".into()),
                tx,
            );
        })
}

fn element(s: &State, scene: &Scene, item: &Item, index: usize) -> El {
    let z = scene.zoom;
    let [l, t, r, b] = item.bounds();
    let [x, y] = scene.screen([l, t]);
    let w = ((r - l) * z).max(1.);
    let h = ((b - t) * z).max(1.);
    let tint = ink(s, item.ink);
    let width = (item.width * z).max(0.6);
    let mut shape = Shape::new();
    let mut root = el().absolute(x, y).size(w, h).inert();
    let drawing = item.drawing(z);
    if let Some(fill) = drawing.fill {
        shape = shape.fill(
            fill,
            tint.alpha(if s.theme().is_dark() { 0.21 } else { 0.14 }),
        );
    }
    for path in drawing.paths {
        shape = shape.stroke(path.points, width * path.weight, tint.alpha(path.opacity));
    }
    root = root.shape(shape);
    if !item.text.is_empty() && !s.board.editing.as_ref().is_some_and(|e| e.index == index) {
        let size = (item.font * z).max(1.);
        let text = label(&item.text, size, weight::REGULAR, theme_ink(s.theme())).color(tint);
        if item.kind == Text {
            root = root.center_y().child(text);
        } else {
            root = root
                .center()
                .child(text.max_w((w - 8. * z).max(1.)).truncate());
        }
    }
    root
}

fn panel(s: &State) -> El {
    crate::overlays::popover_surface(
        s,
        row()
            .center_y()
            .padding(control::BAR_PADDING)
            .gap(control::BAR_GAP)
            .on_press(|_: &mut State| {}),
        radius::XL,
    )
}
fn button(s: &State, key: &str, title: &str, active: bool) -> El {
    el().key(key)
        .size(control::ICON_BTN_LG, control::ICON_BTN_LG)
        .center()
        .radius(radius::MD)
        .role("button")
        .label(title)
        .help(title)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .hover(nav_hover(s))
        .fill(if active {
            accent(s).alpha(0.16)
        } else {
            Color::TRANSPARENT
        })
}
fn divider(s: &State) -> El {
    el().w(1.)
        .h(18.)
        .mx(4.)
        .fill(c(theme_ink(s.theme())).alpha(0.12))
        .inert()
}
fn symbol(tool: Tool, color: Color) -> El {
    macro_rules! glyph {
        ($name:literal,$path:literal) => {
            ico(&rune::Icon{name:concat!("board-",$name),view:24.,body:concat!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d=""#,$path,r#""/></svg>"#)},18.)
        }
    }
    let icon = match tool {
        Hand => ico(
            &rune::Icon {
                name: "board-hand",
                view: 24.,
                body: include_str!("../../assets/hand.svg"),
            },
            18.,
        ),
        Select => ico(
            &rune::Icon {
                name: "board-pointer",
                view: 24.,
                body: include_str!("../../assets/mouse-pointer.svg"),
            },
            18.,
        ),
        Draw(Rectangle) => ico(&SQUARE, 18.),
        Draw(Diamond) => glyph!(
            "diamond",
            "M11 3Q12 2 13 3L21 11Q22 12 21 13L13 21Q12 22 11 21L3 13Q2 12 3 11Z"
        ),
        Draw(Ellipse) => glyph!("ellipse", "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12Z"),
        Draw(Arrow) => glyph!("arrow", "M4 20L20 4M8 4H20V16"),
        Draw(Line) => glyph!("line", "M4 20L20 4"),
        Draw(Pen) => glyph!(
            "pen",
            "M4 16L16.5 3.5Q18 2 20 4Q22 6 20.5 7.5L8 20L3 21ZM14 6L18 10M12 21H21"
        ),
        Draw(Text) => ico(&TYPE, 18.),
        Eraser => glyph!(
            "eraser",
            "M10 20H7L2.5 15.5Q1.5 14.5 2.5 13.5L13 3Q14 2 15 3L21 9Q22 10 21 11L12 20ZM7 9L15 17M10 20H22"
        ),
    };
    icon.color(color).inert()
}
fn tools(s: &State, w: f32) -> El {
    let cell = ((w - 42.) / 10.).clamp(25., 36.);
    let size = cell * 10. + 17.;
    let mut bar = panel(s)
        .key("board-tools")
        .absolute((w - size) / 2., 52.)
        .w(size);
    for (i, (tool, zh, en, key)) in TOOLS.into_iter().enumerate() {
        if i == 2 {
            bar = bar.child(divider(s));
        }
        let active = s.board.tool == tool;
        let color = if active {
            accent(s)
        } else {
            c(theme_ink(s.theme()))
        };
        let title = format!("{}  ·  {}", tr(s, zh, en), key.to_uppercase());
        let mut b = button(s, &format!("tool-{key}"), &title, active)
            .size(cell - 2., 36.)
            .checked(active)
            .child(symbol(tool, color));
        if cell >= 34. {
            b = b.child(
                label(key.to_uppercase(), 8., 500., theme_muted(s.theme()))
                    .absolute(cell - 10., 23.)
                    .inert(),
            );
        }
        bar = bar.child(b.on_press_tx(move |s: &mut State, tx| {
            finish(s);
            s.board.set_tool(tool);
            tx.blur();
            tx.instant();
        }));
    }
    bar
}
fn styles(s: &State, scene: &Scene, w: f32) -> El {
    let c0 = &s.board;
    let closed = matches!(c0.tool,Draw(k) if k.closed())
        || c0.selected.iter().any(|&i| scene.items[i].kind.closed());
    let size = if closed { 263. } else { 229. };
    let mut bar = panel(s)
        .key("board-style")
        .absolute((w - size) / 2., 104.)
        .w(size);
    for i in 0..INKS.len() {
        let color = ink(s, i);
        let name = if s.language.is_english() {
            ["Graphite", "Red", "Green", "Blue", "Orange", "Violet"][i]
        } else {
            ["墨色", "红色", "绿色", "蓝色", "橙色", "紫色"][i]
        };
        bar = bar.child(
            button(s, &format!("ink-{i}"), name, false)
                .size(control::ICON_BTN_MD, control::ICON_BTN_MD)
                .radius(radius::SM)
                .child(
                    el().size(22., 22.)
                        .radius(11.)
                        .center()
                        .border(
                            1.5,
                            if i == c0.ink {
                                color
                            } else {
                                Color::TRANSPARENT
                            },
                        )
                        .child(el().size(16., 16.).radius(8.).fill(color)),
                )
                .on_press_tx(move |s: &mut State, tx| {
                    finish(s);
                    update(s, |c, scene| {
                        c.change(scene, |c, items| {
                            c.ink = i;
                            for &id in &c.selected {
                                items[id].ink = i;
                            }
                        })
                    });
                    tx.blur();
                    tx.instant();
                }),
        );
    }
    bar = bar.child(divider(s)).child(
        button(s, "board-thick", tr(s, "粗线条", "Thick stroke"), c0.thick)
            .child(
                el().size(17., if c0.thick { 4. } else { 2. })
                    .radius(2.)
                    .fill(ink(s, c0.ink)),
            )
            .on_press_tx(|s: &mut State, tx| {
                finish(s);
                update(s, |c, scene| {
                    c.change(scene, |c, items| {
                        c.thick = !c.thick;
                        for &id in &c.selected {
                            items[id].width = if c.thick { 3.8 } else { 2. };
                        }
                    })
                });
                tx.blur();
                tx.instant();
            }),
    );
    if closed {
        bar = bar.child(
            button(s, "board-fill", tr(s, "填充颜色", "Fill shape"), c0.filled)
                .child(
                    el().size(15., 15.)
                        .radius(4.)
                        .border(1.5, ink(s, c0.ink))
                        .fill(ink(s, c0.ink).alpha(if c0.filled { 0.4 } else { 0. })),
                )
                .on_press_tx(|s: &mut State, tx| {
                    finish(s);
                    update(s, |c, scene| {
                        c.change(scene, |c, items| {
                            c.filled = !c.filled;
                            for &id in &c.selected {
                                items[id].filled = c.filled;
                            }
                        })
                    });
                    tx.blur();
                    tx.instant();
                }),
        );
    }
    bar
}
fn bottom(s: &State, scene: &Scene, w: f32, h: f32) -> El {
    let mut controls = row()
        .key("board-bottom")
        .absolute(14., h - 54.)
        .h(40.)
        .gap(8.);
    let mut zoom = panel(s);
    for (key, zh, en, factor) in [
        ("zoom-out", "缩小", "Zoom out", 0.8),
        ("zoom-reset", "重置视图", "Reset view", 0.),
        ("zoom-in", "放大", "Zoom in", 1.25),
    ] {
        let mut b = button(s, key, tr(s, zh, en), false);
        b = if factor == 0. {
            b.w(52.).child(label(
                format!("{}%", (scene.zoom * 100.).round()),
                text::SM,
                weight::MEDIUM,
                theme_ink(s.theme()),
            ))
        } else {
            b.child(ico(if factor < 1. { &MINUS } else { &PLUS }, control::ICON_MD).color(ink(s, 0)))
        };
        zoom = zoom.child(b.on_press_tx(move |s: &mut State, tx| {
            finish(s);
            update(s, |c, scene| {
                if factor == 0. {
                    scene.pan = [0.; 2];
                    scene.zoom = 1.
                } else {
                    scene.zoom_at(scale(c.viewport, 0.5), factor)
                }
            });
            tx.blur();
            tx.instant();
        }));
    }
    controls = controls.child(zoom);
    let mut history = panel(s);
    for (key, zh, en, redo) in [
        ("board-undo", "撤销", "Undo", false),
        ("board-redo", "重做", "Redo", true),
    ] {
        let enabled = if redo {
            !s.board.redo.is_empty()
        } else {
            !s.board.undo.is_empty()
        };
        let icon = if redo {
            ico(
                &rune::Icon {
                    name: "board-redo",
                    view: 24.,
                    body: r#"<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m15 4 6 6-6 6M20 10H9a6 6 0 0 0-6 6v3"/></svg>"#,
                },
                18.,
            )
        } else {
            ico(
                &rune::Icon {
                    name: "board-undo",
                    view: 24.,
                    body: r#"<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m9 4-6 6 6 6M4 10h11a6 6 0 0 1 6 6v3"/></svg>"#,
                },
                18.,
            )
        };
        let b = button(s, key, tr(s, zh, en), false).child(icon.color(ink(s, 0)));
        history = history.child(if enabled {
            b.on_press_tx(move |s: &mut State, tx| {
                finish(s);
                update(s, |c, scene| c.undo(scene, redo));
                tx.blur();
                tx.instant();
            })
        } else {
            b.opacity(0.3).inert()
        });
    }
    controls = controls.child(history);
    let fit=panel(s).absolute(w-54.,h-54.).child(button(s,"board-fit",tr(s,"适应内容","Fit drawing"),false)
        .child(ico(&rune::Icon{name:"board-fit",view:24.,body:r#"<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 9V4h5M16 4h5v5M3 15v5h5M16 20h5v-5M9 10h6v4H9z"/></svg>"#},18.).color(ink(s,0)))
        .on_press_tx(|s:&mut State,tx|{finish(s);update(s,|c,scene|c.fit(scene));tx.blur();tx.instant();}));
    el().absolute(0., 0.).size(w, h).child(controls).child(fit)
}

fn overlay(s: &State, scene: &Scene, w: f32, h: f32) -> El {
    let board = &s.board;
    let mut out = el().absolute(0., 0.).size(w, h);
    let color = accent(s);
    if let Some(edit) = &board.editing {
        let item = &scene.items[edit.index];
        let [l, t, r, b] = item.bounds();
        let size = (item.font * scene.zoom).clamp(12., 58.);
        let width = (size * 16.).min(w - 16.);
        let (x, y) = if item.kind == Text {
            (l, t)
        } else {
            (
                (l + r) / 2. - width / scene.zoom / 2.,
                (t + b) / 2. - item.font / 2.,
            )
        };
        let [x, y] = scene.screen([x, y]);
        let field = text_input(&board.input, font(size, weight::REGULAR))
            .key("board-text")
            .single_line()
            .label(tr(s, "文字", "Text"))
            .w_full()
            .h(size * 1.6)
            .color(ink(s, item.ink))
            .caret(color, color.alpha(0.2))
            .on_edit(|s: &mut State| &mut s.board.input)
            .on_input_key(|s: &mut State, e, tx| {
                if !matches!(e.key, Key::Escape | Key::Enter) || s.board.input.is_composing() {
                    return false;
                }
                update(s, |c, scene| c.finish_text(scene, e.key == Key::Escape));
                tx.blur();
                tx.instant();
                true
            });
        return out.child(
            row()
                .absolute(
                    (x - 6.).clamp(8., w - width - 8.),
                    (y - 4.).clamp(48., (h - size * 1.6 - 12.).max(48.)),
                )
                .w(width)
                .padding(5.)
                .radius(radius::SM)
                .fill(c(s.theme().choose(0xffffff, 0x25262a)))
                .border(1., color)
                .child(field),
        );
    }
    if let Some(g) = &board.drag
        && matches!(g.action, Action::Marquee)
    {
        let [x, y, r, b] = bounds([scene.screen(g.start), scene.screen(g.last)]);
        out = out.child(
            el().absolute(x, y)
                .size(r - x, b - y)
                .border(1., color)
                .fill(color.alpha(0.08))
                .inert(),
        );
    }
    if let Some(rect) = board.selection(scene)
        && board.tool == Select
    {
        let [l, t, r, b] = rect;
        let [x, y] = scene.screen([l, t]);
        out = out.child(
            el().absolute(x - 3., y - 3.)
                .size((r - l) * scene.zoom + 6., (b - t) * scene.zoom + 6.)
                .border(1., color)
                .inert(),
        );
        for p in corners(rect) {
            let [x, y] = scene.screen(p);
            out = out.child(
                el().absolute(x - 4., y - 4.)
                    .size(8., 8.)
                    .radius(2.)
                    .border(1.2, color)
                    .fill(Color::WHITE)
                    .inert(),
            );
        }
    }
    out
}

pub fn view(s: &State, w: f32, h: f32) -> El {
    let scene = s
        .note()
        .and_then(|n| n.board.as_ref())
        .expect("whiteboard note owns a scene");
    let controller = &s.board;
    let cursor = match controller.tool {
        Select => Cursor::Default,
        Hand if controller.drag.is_some() => Cursor::Grabbing,
        Hand => Cursor::Grab,
        Draw(Text) => Cursor::Text,
        _ => Cursor::Crosshair,
    };
    let mut surface = el()
        .key("board-surface")
        .absolute(0., 0.)
        .size(w, h)
        .cursor(cursor)
        .on_layout_tx(|s: &mut State, r, tx| {
            s.board.viewport = [r[2], r[3]];
            tx.live_only();
        })
        .on_drag(drag)
        .on_wheel(|s: &mut State, e, tx| {
            if s.board.drag.is_some() {
                return true;
            }
            update(s, |_, scene| {
                if e.mods.cmd || e.mods.ctrl {
                    scene.zoom_at([e.x, e.y], (e.dy * 0.002).exp());
                } else {
                    scene.pan = add(scene.pan, [e.dx, e.dy]);
                }
            });
            tx.instant();
            true
        })
        .on_magnify(|s: &mut State, e, tx| {
            if s.board.drag.is_none() {
                update(s, |_, scene| {
                    scene.zoom_at([e.x, e.y], (1. + e.delta).max(0.1))
                });
                tx.instant();
            }
            true
        });
    let mut grid = Shape::new();
    let mut step = 24. * scene.zoom;
    while step < 17. {
        step *= 2.;
    }
    while step > 36. {
        step /= 2.;
    }
    let dot = ink(s, 0).alpha(if s.theme().is_dark() { 0.15 } else { 0.115 });
    let mut y = scene.pan[1].rem_euclid(step);
    while y < h {
        let mut x = scene.pan[0].rem_euclid(step);
        while x < w {
            grid = grid.stroke(vec![[x, y], [x + 0.25, y]], 1.4, dot);
            x += step;
        }
        y += step;
    }
    surface = surface.shape(grid);
    for (i, item) in scene.items.iter().enumerate() {
        let [l, t, r, b] = item.bounds();
        let [x, y] = scene.screen([l, t]);
        let [x2, y2] = scene.screen([r, b]);
        if x < w + 24. && y < h + 24. && x2 >= -24. && y2 >= -24. {
            surface = surface.child(element(s, scene, item, i));
        }
    }
    let mut root = el()
        .key("whiteboard")
        .size(w, h)
        .clip_rounded(0.)
        .child(surface)
        .child(bottom(s, scene, w, h));
    if controller.editing.is_none() {
        root = root.child(tools(s, w));
        if matches!(controller.tool, Draw(_)) || !controller.selected.is_empty() {
            root = root.child(styles(s, scene, w));
        } else if scene.items.is_empty() {
            root = root.child(
                el().absolute(0., h * 0.48)
                    .size(w, 36.)
                    .center()
                    .inert()
                    .child(label(
                        tr(
                            s,
                            "选择工具开始绘制，或双击添加文字",
                            "Choose a tool to draw, or double-click to add text",
                        ),
                        text::MD,
                        weight::REGULAR,
                        theme_muted(s.theme()),
                    )),
            );
        }
    }
    root.child(overlay(s, scene, w, h))
}
