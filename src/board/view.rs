use super::*;
use crate::{
    icons::*,
    tokens::{control, radius, text, weight},
    ui::{c, font, label, nav_hover, theme_ink, theme_muted},
};
use rune::{Color, Cursor, El, Shape, el, row, text_input};

static LOCK: rune::Icon = rune::Icon {
    name: "board-lock",
    view: 24.,
    body: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.8"><rect x="4" y="10" width="16" height="11" rx="2"/><path d="M7 10V7a5 5 0 0 1 10 0v3M12 14v3"/></svg>"#,
};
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

fn item_ink(s: &State, item: &Item) -> Color {
    if let Some(rgb) = item.foreground {
        c(rgb)
    } else {
        ink(s, item.ink)
    }
}

fn text_ink(s: &State, item: &Item) -> Color {
    if item.kind == Sticky
        || item.filled && item.background.is_some() && item.style.pattern == Pattern::Solid
    {
        c(item.color())
    } else {
        item_ink(s, item)
    }
}

fn alignment(justify: Justify) -> rune::Align {
    match justify {
        Justify::Left => rune::Align::Start,
        Justify::Center => rune::Align::Center,
        Justify::Right => rune::Align::End,
    }
}

// Pen geometry is local to the item. Pan moves its origin without changing
// any stroke segment. Only visible items have a memo in the current view.
struct Samples<'a>(&'a [Point]);
impl std::hash::Hash for Samples<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_usize(self.0.len());
        for p in self.0 {
            state.write_u32(p[0].to_bits());
            state.write_u32(p[1].to_bits());
        }
    }
}

fn stroke(s: &State, camera: Camera, item: &Item, index: usize, size: Point) -> El {
    // Scale the cached path with the camera. Below the minimum line width
    // the path still shrinks while its stroke stays at 0.6 screen points.
    let min_zoom = Item::MIN_STROKE_WIDTH / item.width;
    let base = if camera.zoom < min_zoom {
        camera.zoom
    } else {
        min_zoom.max(1.)
    };
    let version = (
        s.theme().is_dark(),
        base.to_bits(),
        item.seed,
        item.ink,
        item.foreground,
        item.stroke as u8,
        item.width.to_bits(),
        item.style.opacity,
        item.style.rough,
        item.style.pressure,
        Samples(&item.points),
    );
    // Rune centres scaled shapes in the pixel-snapped box. Keep that box
    // aligned to the device grid so zoom does not shift the ink origin.
    let k = camera.zoom / base;
    let pixels = s.display_scale.get();
    let [w, h] = size.map(|v| (v * pixels).ceil().max(1.) / (pixels * k));
    rune::memo(format!("board-pen-{index}"), version, || {
        element(s, item, index, base)
    })
    .origin(0., 0.)
    .size(w, h)
    .scale(k)
}

fn element(s: &State, item: &Item, index: usize, z: f32) -> El {
    let [l, t, r, b] = item.bounds();
    let w = ((r - l) * z).max(1.);
    let h = ((b - t) * z).max(1.);
    let tint = item_ink(s, item);
    let width = (item.width * z).max(Item::MIN_STROKE_WIDTH);
    let mut shape = Shape::new();
    let mut root = el().size(w, h).inert();
    let drawing = item.drawing(z);
    if let Some(fill) = drawing.fill {
        shape = shape.fill(
            fill,
            if item.kind == Sticky || item.background.is_some() {
                c(item.fill_color())
            } else {
                tint.alpha(if s.theme().is_dark() { 0.21 } else { 0.14 })
            },
        );
    }
    let hatch = if item.background.is_some() || item.kind == Sticky {
        c(item.fill_color())
    } else {
        tint
    };
    for points in drawing.hatches {
        shape = shape.stroke(
            points,
            item.hatch_weight() * z,
            hatch.alpha(item.hatch_opacity(s.theme().is_dark())),
        );
    }
    for points in drawing.solids {
        shape = shape.fill(points, tint);
    }
    for path in drawing.paths {
        shape = shape.stroke(path.points, width * path.weight, tint.alpha(path.opacity));
    }
    root = root.shape(shape);
    if let Some(pic) = &item.picture
        && let Some(img) = s.board_image(pic)
    {
        root = root.pixels(img.pixels());
    }

    if !item.text.is_empty() && s.board.editing() != Some(index) {
        let size = (item.font * z).max(1.);
        let text = label(&item.text, size, weight::REGULAR, theme_ink(s.theme()))
            .color(text_ink(s, item))
            .font(font(size, weight::REGULAR).family(rune::Family::Named(item.style.face.family())))
            .align(alignment(item.style.justify));
        if item.kind == Text {
            root = root.center_y().child(text.w(w).wrap());
        } else if matches!(item.kind, Arrow | Line) {
            root = root.center().child(
                row()
                    .px(5.)
                    .py(2.)
                    .radius(5.)
                    .fill(c(s.theme().choose(0xffffff, 0x25262a)))
                    .child(text),
            );
        } else if item.kind == Frame {
            root = root.child(text.absolute(4., -size * 1.5));
        } else {
            root = root.center().child(text.w((w - 8. * z).max(1.)).wrap());
        }
    }
    root.rotate(item.angle)
        .opacity(item.style.opacity as f32 / 100.)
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
        Draw(Sticky) => glyph!(
            "sticky",
            "M4 4Q4 3 5 3H19Q21 3 21 5V14L14 21H5Q3 21 3 19V5ZM14 21V15Q14 14 15 14H21"
        ),
        Draw(Frame) => glyph!("frame", "M7 3V21M17 3V21M3 7H21M3 17H21"),
        Draw(Picture) => ico(&IMAGE, 18.),
        Lasso => glyph!(
            "lasso",
            "M8 17C-2 13 3 3 12 3C24 3 25 16 12 17M9 18C9 21 14 22 17 20M11 17A2.5 2.5 0 1 1 6 17A2.5 2.5 0 1 1 11 17"
        ),
        Bucket => glyph!(
            "bucket",
            "M4 3L11 10M2 13L12 3L20 11L10 21ZM4 13H17M20 15Q16 21 20 21Q24 21 20 15"
        ),
        Laser => glyph!(
            "laser",
            "M3 18L12 9L15 12L6 21L3 18ZM16 7L20 3M13 5V2M19 10H22"
        ),
        Eraser => glyph!(
            "eraser",
            "M10 20H7L2.5 15.5Q1.5 14.5 2.5 13.5L13 3Q14 2 15 3L21 9Q22 10 21 11L12 20ZM7 9L15 17M10 20H22"
        ),
    };
    icon.color(color).inert()
}
fn tools(s: &State, w: f32) -> El {
    let cell = ((w - 42.) / TOOLS.len() as f32).clamp(20., 36.);
    let size = cell * TOOLS.len() as f32 + 17.;
    let mut bar = panel(s)
        .key("board-tools")
        .absolute((w - size) / 2., 52.)
        .w(size);
    for (i, (tool, zh, en, key)) in TOOLS.into_iter().enumerate() {
        if i == 2 {
            bar = bar.child(divider(s));
        }
        let active = s.board.tool() == tool;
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
            choose_tool(s, tool, tx);
        }));
    }
    bar
}
mod context;
mod inline;
pub(super) use inline::{caret_at, text_size, text_target};
mod inspector;
pub(super) use context::search;
fn bottom(s: &State, camera: Camera, w: f32, h: f32) -> El {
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
                format!("{}%", (camera.zoom * 100.).round()),
                text::SM,
                weight::MEDIUM,
                theme_ink(s.theme()),
            ))
        } else {
            b.child(
                ico(if factor < 1. { &MINUS } else { &PLUS }, control::ICON_MD).color(ink(s, 0)),
            )
        };
        zoom = zoom.child(b.on_press_tx(move |s: &mut State, tx| {
            finish(s);
            update(s, |c, scene| {
                if factor == 0. {
                    c.reset_view(scene)
                } else {
                    c.zoom(scene, factor)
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
        let enabled = s.board.can_undo(redo);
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
    if !s.board.view_only {
        controls = controls.child(history);
    }
    let mut opts = panel(s);
    for (key, zh, en, active, icon) in [
        (
            "pin",
            "连续绘制",
            "Keep tool active",
            s.board.pin_tool,
            &LOCK,
        ),
        (
            "grid",
            "吸附到网格",
            "Snap to grid",
            s.board.snap,
            &LAYOUT_GRID,
        ),
        (
            "guide",
            "对齐辅助线",
            "Snap to objects",
            s.board.guides,
            &MOVE,
        ),
        (
            "find",
            "查找文字  ⌘F",
            "Find text  ⌘F",
            s.board.searching,
            &SEARCH,
        ),
    ] {
        opts = opts.child(
            button(s, &format!("board-{key}"), tr(s, zh, en), active)
                .child(ico(icon, 16.).color(ink(s, 0)))
                .on_press_tx(move |s: &mut State, tx| {
                    match key {
                        "pin" => s.board.pin_tool = !active,
                        "grid" => {
                            s.board.snap = !active;
                            if !active {
                                s.board.grid_hidden = false;
                                s.board.guides = false;
                            }
                        }
                        "guide" => {
                            s.board.guides = !active;
                            if !active {
                                s.board.snap = false;
                            }
                        }
                        "find" => search(s, tx),
                        _ => unreachable!(),
                    }
                    tx.instant();
                }),
        );
    }
    if w > 480. && !s.board.view_only {
        controls = controls.child(opts);
    }
    let fit=panel(s).absolute(w-54.,h-54.).child(button(s,"board-fit",tr(s,"适应内容","Fit drawing"),false)
        .child(ico(&rune::Icon{name:"board-fit",view:24.,body:r#"<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 9V4h5M16 4h5v5M3 15v5h5M16 20h5v-5M9 10h6v4H9z"/></svg>"#},18.).color(ink(s,0)))
        .on_press_tx(|s:&mut State,tx|{finish(s);update(s,|c,scene|c.fit(scene));tx.blur();tx.instant();}));
    el().absolute(0., 0.).size(w, h).child(controls).child(fit)
}

fn overlay(s: &State, scene: &Scene, camera: Camera, w: f32, h: f32) -> El {
    let board = &s.board;
    let mut out = el().absolute(0., 0.).size(w, h);
    let color = accent(s);
    if let Some(id) = board.editing() {
        return out.child(inline::field(s, camera, &scene.items[id], id, w, h));
    }
    if let Some([start, last]) = board.marquee() {
        let [x, y, r, b] = bounds([camera.screen(start), camera.screen(last)]);
        out = out.child(
            el().absolute(x, y)
                .size(r - x, b - y)
                .border(1., color)
                .fill(color.alpha(0.08))
                .inert(),
        );
    }
    if let Some(rect) = board.selection(scene)
        && board.tool() == Select
    {
        if board.locked(scene) {
            return out;
        }
        if board.endpoints(scene).is_some() {
            for (p, _, insert) in board.handles(scene) {
                let [x, y] = camera.screen(p);
                out = out.child(
                    el().opacity(if insert { 0.5 } else { 1. })
                        .absolute(x - 5., y - 5.)
                        .size(10., 10.)
                        .radius(5.)
                        .fill(Color::WHITE)
                        .border(1.5, color)
                        .inert(),
                );
            }
            let id = board.selected()[0];
            for target in scene.items[id].links.iter().flatten() {
                if let Some(i) = scene.items.iter().find(|i| i.anchor == Some(*target)) {
                    let [l, t, r, b] = i.extent();
                    let [x, y] = camera.screen([l, t]);
                    out = out.child(
                        el().absolute(x - 4., y - 4.)
                            .size((r - l) * camera.zoom + 8., (b - t) * camera.zoom + 8.)
                            .radius(8.)
                            .border(1.5, color.alpha(0.55))
                            .inert(),
                    );
                }
            }
            return out;
        }
        if let Some(p) = board.rotation_handle(scene) {
            let [x, y] = camera.screen(p);
            out = out
                .child(
                    el().absolute(x - 0.5, y + 4.)
                        .size(1., 19.)
                        .fill(color)
                        .inert(),
                )
                .child(
                    el().key("board-rotate")
                        .absolute(x - 5., y - 5.)
                        .size(10., 10.)
                        .radius(5.)
                        .fill(Color::WHITE)
                        .border(1.4, color)
                        .inert(),
                );
        }
        let [l, t, r, b] = rect;
        let [x, y] = camera.screen([l, t]);
        out = out.child(
            el().absolute(x - 3., y - 3.)
                .size((r - l) * camera.zoom + 6., (b - t) * camera.zoom + 6.)
                .border(1., color)
                .inert(),
        );
        for p in corners(rect) {
            let [x, y] = camera.screen(p);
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
    let camera = controller.camera(scene);
    let cursor = match controller.tool() {
        Select => Cursor::Default,
        Hand if controller.dragging() => Cursor::Grabbing,
        Hand => Cursor::Grab,
        Draw(Text) => Cursor::Text,
        _ => Cursor::Crosshair,
    };
    let mut surface = el()
        .key("board-surface")
        .no_focus_ring()
        .absolute(0., 0.)
        .size(w, h)
        .cursor(cursor)
        .on_layout_tx(|s: &mut State, r, tx| {
            let scene = s
                .notes
                .iter()
                .find(|n| n.id == s.current)
                .and_then(|n| n.board.as_ref());
            if let Some(scene) = scene
                && s.board.preview_layout(scene, [r[2], r[3]])
            {
                tx.instant();
            } else {
                tx.live_only();
            }
        })
        .on_secondary_press_local(context::menu)
        .on_drag(drag)
        .on_wheel(|s: &mut State, e, tx| {
            if s.board.dragging() {
                return true;
            }
            update(s, |c, scene| {
                if e.mods.cmd || e.mods.ctrl {
                    c.zoom_at(scene, [e.x, e.y], (e.dy * 0.002).exp());
                } else {
                    c.pan_by(scene, [e.dx, e.dy]);
                }
            });
            tx.instant();
            true
        })
        .on_magnify(|s: &mut State, e, tx| {
            if !s.board.dragging() {
                update(s, |c, scene| {
                    c.zoom_at(scene, [e.x, e.y], (1. + e.delta).max(0.1))
                });
                tx.instant();
            }
            true
        });
    if !controller.grid_hidden {
        let mut step = 24. * camera.zoom;
        while step < 17. {
            step *= 2.;
        }
        while step > 36. {
            step /= 2.;
        }
        let [x0, y0] = camera.pan.map(|v| v.rem_euclid(step));
        let grid = rune::memo(
            "board-grid",
            ([w, h, step, x0, y0].map(f32::to_bits), s.theme().is_dark()),
            || {
                let mut grid = Shape::new();
                let dot = ink(s, 0).alpha(if s.theme().is_dark() { 0.15 } else { 0.115 });
                let mut y = y0;
                while y < h {
                    let mut x = x0;
                    while x < w {
                        grid = grid.stroke(vec![[x, y], [x + 0.25, y]], 1.4, dot);
                        x += step;
                    }
                    y += step;
                }
                el().absolute(0., 0.).size(w, h).shape(grid).inert()
            },
        );
        surface = surface.child(grid);
    }
    for (i, item) in scene.items.iter().enumerate() {
        let [l, t, r, b] = item.extent();
        let [x, y] = camera.screen([l, t]);
        let [x2, y2] = camera.screen([r, b]);
        if x < w + 24. && y < h + 24. && x2 >= -24. && y2 >= -24. {
            let layer = if item.kind == Pen && item.text.is_empty() && item.angle == 0. {
                stroke(s, camera, item, i, [x2 - x, y2 - y])
            } else {
                element(s, item, i, camera.zoom)
            };
            let [x, y] = if item.angle == 0. {
                [x, y]
            } else {
                let [l, t, _, _] = item.bounds();
                camera.screen([l, t])
            };
            surface = surface.child(layer.absolute(x, y));
        }
    }
    s.release_hidden_board_images();
    let mut marks = Shape::new();
    for (axis, guide) in controller.guide.iter().enumerate() {
        if let Some(v) = guide {
            let at = v * camera.zoom + camera.pan[axis];
            marks = marks.stroke(
                if axis == 0 {
                    vec![[at, 0.], [at, h]]
                } else {
                    vec![[0., at], [w, at]]
                },
                1.,
                c(0xe65080),
            );
        }
    }
    if controller.trace.len() > 1 {
        let mut path: Vec<_> = controller.trace.iter().map(|&p| camera.screen(p)).collect();
        if controller.tool() == Lasso {
            path.push(path[0]);
            marks = marks.stroke(path, 1.5, accent(s));
        } else {
            marks = marks
                .stroke(path.clone(), 8., c(0xf44242).alpha(0.16))
                .stroke(path, 2.7, c(0xfa4141));
        }
    }
    surface = surface.child(el().absolute(0., 0.).size(w, h).shape(marks).inert());
    let mut root = el()
        .key("whiteboard")
        .size(w, h)
        .clip_rounded(0.)
        .child(surface)
        .child(overlay(s, scene, camera, w, h));
    if controller.zen || controller.view_only {
        return root.child(
            panel(s).absolute(14., h - 54.).child(
                button(s, "board-exit", tr(s, "退出  Esc", "Exit  Esc"), false)
                    .w(82.)
                    .child(label(
                        tr(s, "退出  Esc", "Exit  Esc"),
                        12.,
                        weight::MEDIUM,
                        theme_ink(s.theme()),
                    ))
                    .on_press(|s: &mut State| {
                        s.board.view_only = false;
                        s.board.zen = false;
                        s.board.set_tool(Select);
                    }),
            ),
        );
    }

    let properties = controller.shows_properties();
    if scene.items.is_empty() && controller.tool() == Select && !controller.dragging() {
        root = root.child(
            el().absolute(0., h * 0.48)
                .size(w, 36.)
                .center()
                .inert()
                .child(
                    label(
                        tr(
                            s,
                            "选择工具开始绘制，或双击添加文字",
                            "Choose a tool to draw, or double-click to add text",
                        ),
                        text::MD,
                        weight::REGULAR,
                        theme_muted(s.theme()),
                    )
                    .wrap(),
                ),
        );
    }
    root = root.child(bottom(s, camera, w, h)).child(tools(s, w));
    if properties && controller.compact {
        root = root.child(
            panel(s)
                .key("board-properties-compact")
                .absolute(12., 108.)
                .keeps_text_selection()
                .child(
                    button(s, "board-style", tr(s, "样式", "Style"), false)
                        .child(ico(&PALETTE, 17.).color(ink(s, 0)))
                        .on_press(|s: &mut State| s.board.compact = false),
                ),
        );
    } else if properties {
        root = root.child(inspector::panel(s, scene, h));
    }
    if controller.searching {
        root = root.child(context::query(s, w));
    }
    root
}

/// Render a lightweight read-only vector whiteboard canvas for split-view comparison,
/// reusing the exact same vector drawing primitives and theme inks as the main canvas.
pub fn render_readonly_canvas(s: &State, scene: &Scene, camera: Camera, w: f32, h: f32) -> El {
    let mut surface = el()
        .key("split-board-canvas")
        .absolute(0., 0.)
        .size(w, h)
        .clip_rounded(0.);
    let mut step = 24. * camera.zoom;
    while step < 17. {
        step *= 2.;
    }
    while step > 36. {
        step /= 2.;
    }
    let [x0, y0] = camera.pan.map(|v| v.rem_euclid(step));
    let grid = rune::memo(
        "split-board-grid",
        ([w, h, step, x0, y0].map(f32::to_bits), s.theme().is_dark()),
        || {
            let mut grid = Shape::new();
            let dot = ink(s, 0).alpha(if s.theme().is_dark() { 0.14 } else { 0.105 });
            let mut y = y0;
            while y < h {
                let mut x = x0;
                while x < w {
                    grid = grid.stroke(vec![[x, y], [x + 0.25, y]], 1.4, dot);
                    x += step;
                }
                y += step;
            }
            el().absolute(0., 0.).size(w, h).shape(grid).inert()
        },
    );
    surface = surface.child(grid);
    for (i, item) in scene.items.iter().enumerate() {
        let [l, t, r, b] = item.extent();
        let [x, y] = camera.screen([l, t]);
        let [x2, y2] = camera.screen([r, b]);
        if x < w + 24. && y < h + 24. && x2 >= -24. && y2 >= -24. {
            let layer = element(s, item, i, camera.zoom);
            let [x, y] = if item.angle == 0. {
                [x, y]
            } else {
                let [l, t, _, _] = item.bounds();
                camera.screen([l, t])
            };
            surface = surface.child(layer.absolute(x, y));
        }
    }
    surface
}
