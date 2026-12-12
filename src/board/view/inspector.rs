//! Contextual controls. Samples are drawn through the document renderer.
use super::*;
use rune::col;
const WIDTH: f32 = 172.;
const PAPER: [u32; 5] = [0xffc9c9, 0xb2f2bb, 0xa5d8ff, 0xffec99, 0xd0bfff];

fn chip(s: &State, key: &str, title: &str, active: bool, width: f32) -> El {
    button(s, key, title, active)
        .size(width, 27.)
        .radius(6.)
        .checked(active)
        .fill(if active {
            accent(s).alpha(0.17)
        } else {
            ink(s, 0).alpha(0.055)
        })
}
fn apply_style(el: El, prop: Property) -> El {
    el.on_press_tx(move |s: &mut State, tx| {
        update(s, |c, scene| c.set_style(scene, prop));
        tx.instant();
    })
}
fn sample(s: &State, p: Property, active: bool) -> El {
    use Property as P;
    let color = if active { accent(s) } else { ink(s, 0) };
    let title = |t: &str| label(t, 12., weight::MEDIUM, theme_ink(s.theme())).color(color);
    let mut i = Item::new(Line, [0., 0.], [23., 0.]);
    i.width = 1.6;
    i.style.rough = 0;
    i.seed = 112;
    match p {
        P::Pattern(_) | P::Rounded(_) => {
            i.kind = Rectangle;
            i.points[1] = [18., 15.];
            i.style.rounded = false;
            i.width = 1.3;
            if matches!(p, P::Pattern(_)) {
                i.filled = true;
                i.background = Some(0x555555);
            }
        }
        P::Route(_) => {
            i.points[1] = [21., -12.];
            i.style.rounded = false;
        }
        P::Tip(side, tip) => {
            let shape = Shape::new();
            let shape = match tip {
                None => shape.stroke(vec![[1., 7.], [13., 7.]], 1.45, color),
                Some(Tip::Arrow) => shape.stroke(vec![[1., 7.], [13., 7.]], 1.4, color).stroke(
                    vec![[8., 3.], [13., 7.], [8., 11.]],
                    1.4,
                    color,
                ),
                Some(Tip::Bar) => shape.stroke(vec![[1., 7.], [12., 7.]], 1.4, color).stroke(
                    vec![[12., 2.], [12., 12.]],
                    1.5,
                    color,
                ),
                Some(Tip::Triangle) => shape
                    .stroke(vec![[1., 7.], [6., 7.]], 1.4, color)
                    .fill(vec![[5., 2.5], [13., 7.], [5., 11.5]], color),
                Some(Tip::Diamond) => shape
                    .stroke(vec![[1., 7.], [5., 7.]], 1.4, color)
                    .fill(vec![[4., 7.], [8.5, 2.5], [13., 7.], [8.5, 11.5]], color),
                Some(kind @ (Tip::Dot | Tip::Circle)) => {
                    let points: Vec<Point> = (0..=24)
                        .map(|n| {
                            let (y, x) = (std::f32::consts::TAU * n as f32 / 24.).sin_cos();
                            [9. + 3.6 * x, 7. + 3.6 * y]
                        })
                        .collect();
                    let shape = shape.stroke(vec![[1., 7.], [5., 7.]], 1.4, color);
                    if kind == Tip::Dot {
                        shape.fill(points, color)
                    } else {
                        shape.stroke(points, 1.4, color)
                    }
                }
            };
            return el()
                .size(14., 14.)
                .shape(shape)
                .rotate(if side == 0 { std::f32::consts::PI } else { 0. })
                .inert();
        }
        P::Rough(_) => {
            i.seed = 74;
            i.width = 1.7;
            i.points[1] = [32., -4.];
        }
        P::Face(f) => {
            return title(match f {
                Face::Sans => "Aa",
                Face::Hand => "手",
                Face::Serif => "宋",
                Face::Mono => "<>",
            })
            .font(font(14., weight::MEDIUM).family(rune::Family::Named(f.family())));
        }
        P::Size(size) => return title(&format!("{size}")),
        P::Pressure(on) => {
            return title(if on {
                tr(s, "模拟压感", "Taper")
            } else {
                tr(s, "均匀", "Uniform")
            });
        }
        P::Justify(a) => {
            return ico(
                match a {
                    Justify::Left => &ALIGN_LEFT,
                    Justify::Center => &ALIGN_CENTER,
                    Justify::Right => &ALIGN_RIGHT,
                },
                15.,
            )
            .color(color);
        }
        _ => {}
    }
    i.set(p);
    let [l, t, r, b] = i.bounds();
    let d = i.drawing(1.);
    let mut shape = Shape::new();
    if let Some(poly) = d.fill {
        shape = shape.fill(poly, color.alpha(0.85));
    }
    for h in d.hatches {
        shape = shape.stroke(h, 1.2, color);
    }
    for path in d.paths {
        shape = shape.stroke(
            path.points,
            i.width * path.weight,
            color.alpha(path.opacity),
        );
    }
    for poly in d.solids {
        shape = shape.fill(poly, color);
    }
    el().size(r - l, (b - t).max(1.)).shape(shape).inert()
}
fn choices(s: &State, key: &str, active: Property, list: &[(Property, &str, &str)]) -> El {
    let width = (WIDTH + 5.) / list.len() as f32 - 5.;
    let mut bar = row().gap(5.);
    for (n, &(prop, zh, en)) in list.iter().enumerate() {
        let on = active == prop;
        let el = chip(s, &format!("board-{key}-{n}"), tr(s, zh, en), on, width)
            .child(sample(s, prop, on));
        bar = bar.child(apply_style(el, prop));
    }
    bar
}
fn colors(s: &State, item: &Item, bg: bool) -> El {
    let active = if bg {
        item.filled.then(|| item.fill_color())
    } else {
        Some(item.color())
    };
    let swatch = |key: &str, rgb: Option<u32>, color: Color| {
        let on = active == rgb;
        let mut b = button(
            s,
            key,
            &rgb.map_or_else(
                || tr(s, "无填充", "Transparent").to_string(),
                |v| format!("#{v:06X}"),
            ),
            on,
        )
        .size(25., 25.)
        .radius(7.)
        .checked(on)
        .fill(Color::TRANSPARENT);
        if on {
            b = b.border(1.6, accent(s));
        }
        let mut tile = el()
            .size(19., 19.)
            .radius(5.)
            .fill(color)
            .border(0.7, ink(s, 0).alpha(0.14));
        if rgb.is_none() {
            tile = tile.shape(Shape::new().stroke(vec![[3., 16.], [16., 3.]], 1.5, c(0xf26464)));
        }
        b.child(tile.inert())
    };
    let mut bar = row().gap(4.);
    if bg {
        bar = bar.child(apply_style(
            swatch("board-no-fill", None, Color::TRANSPARENT),
            Property::Background(None),
        ));
        for (n, rgb) in PAPER.into_iter().enumerate() {
            let key = if n == 0 {
                "board-fill".to_string()
            } else {
                format!("paper-{n}")
            };
            bar = bar.child(apply_style(
                swatch(&key, Some(rgb), c(rgb)),
                Property::Background(Some(rgb)),
            ));
        }
    } else {
        for (n, (rgb, _)) in INKS.into_iter().enumerate() {
            bar = bar.child(apply_style(
                swatch(&format!("ink-{n}"), Some(rgb), ink(s, n)),
                Property::Ink(n),
            ));
        }
    }
    let mut body = col().gap(4.).child(bar);
    if s.board.palette == Some(bg) {
        for palette in [
            [0xffffff, 0xf1f3f5, 0xced4da, 0x868e96, 0x495057, 0x141517],
            [0xff8787, 0xffa94d, 0xffd43b, 0x69db7c, 0x4dabf7, 0xb197fc],
            [0xc92a2a, 0xd9480f, 0xe67700, 0x087f5b, 0x1864ab, 0x5f3dc4],
            [0xffdeeb, 0xffe8cc, 0xfff3bf, 0xc3fae8, 0xd0ebff, 0xe5dbff],
        ] {
            let mut bar = row().gap(4.);
            for rgb in palette {
                bar = bar.child(apply_style(
                    swatch(&format!("palette-{rgb}"), Some(rgb), c(rgb)),
                    if bg {
                        Property::Background(Some(rgb))
                    } else {
                        Property::Color(rgb)
                    },
                ));
            }
            body = body.child(bar);
        }
    }
    body
}
fn palette(s: &State, bg: bool) -> El {
    button(
        s,
        if bg { "paper-more" } else { "ink-more" },
        tr(s, "更多颜色", "More colors"),
        s.board.palette == Some(bg),
    )
    .size(24., 16.)
    .child(ico(&MORE_HORIZONTAL, 14.).color(ink(s, 0)))
    .on_press(move |s: &mut State| {
        s.board.palette = if s.board.palette == Some(bg) {
            None
        } else {
            Some(bg)
        };
    })
}
fn section(s: &State, zh: &str, en: &str, extra: Option<El>, contents: El) -> El {
    let mut header = row()
        .w(WIDTH)
        .h(16.)
        .center_y()
        .child(label(tr(s, zh, en), 11.5, weight::MEDIUM, theme_muted(s.theme())).grow(1.));
    if let Some(e) = extra {
        header = header.child(e);
    }
    col().gap(3.).child(header).child(contents)
}
fn opacity(s: &State, value: u8) -> El {
    let x = (WIDTH - 12.) * value as f32 / 100.;
    let track = el()
        .key("board-opacity")
        .size(WIDTH, 18.)
        .cursor(Cursor::Pointer)
        .child(
            el().absolute(6., 7.)
                .size(WIDTH - 12., 4.)
                .radius(2.)
                .fill(ink(s, 0).alpha(0.10))
                .inert(),
        )
        .child(
            el().absolute(6., 7.)
                .size(x, 4.)
                .radius(2.)
                .fill(accent(s))
                .inert(),
        )
        .child(
            el().absolute(x, 3.)
                .size(12., 12.)
                .radius(6.)
                .fill(Color::WHITE)
                .border(2., accent(s))
                .inert(),
        )
        .on_drag(|s: &mut State, d, tx| {
            let v = ((d.x - 6.) / (d.w - 12.) * 100.).round().clamp(0., 100.) as u8;
            update(s, |c, scene| {
                c.opacity_drag(scene, v, d.phase == Phase::Up, d.cancelled())
            });
            tx.instant();
        });
    section(
        s,
        "不透明度",
        "Opacity",
        Some(label(
            format!("{value}%"),
            11.,
            weight::MEDIUM,
            theme_ink(s.theme()),
        )),
        track,
    )
}
fn action(s: &State, key: &str, zh: &str, en: &str, cmd: Command, icon: El, w: f32) -> El {
    chip(s, &format!("board-{key}"), tr(s, zh, en), false, w)
        .child(icon)
        .on_press_tx(move |s: &mut State, tx| {
            update(s, |c, scene| c.apply(scene, cmd));
            tx.blur();
            tx.instant();
        })
}
fn actions(s: &State, scene: &Scene) -> El {
    let mut body = col().key("board-actions").gap(9.);
    let txt = |name: &str| label(name, 14., weight::MEDIUM, theme_ink(s.theme()));
    let icon = |i| ico(i, 15.).color(ink(s, 0));
    let mut layers = row().gap(5.);
    let layer_icon = |up: bool, limit: bool| {
        let color = ink(s, 0);
        let mut shape = Shape::new()
            .stroke(vec![[8., 14.], [8., 4.]], 1.45, color)
            .stroke(vec![[4., 8.], [8., 4.], [12., 8.]], 1.45, color);
        if limit {
            shape = shape.stroke(vec![[2., 1.], [14., 1.]], 1.45, color);
        }
        el().size(16., 16.)
            .shape(shape)
            .rotate(if up { 0. } else { std::f32::consts::PI })
            .inert()
    };
    for (key, zh, en, cmd, mark) in [
        (
            "back",
            "置底",
            "Send to back",
            Command::Back,
            layer_icon(false, true),
        ),
        (
            "lower",
            "下移一层",
            "Send backward",
            Command::Step(false),
            layer_icon(false, false),
        ),
        (
            "raise",
            "上移一层",
            "Bring forward",
            Command::Step(true),
            layer_icon(true, false),
        ),
        (
            "front",
            "置顶",
            "Bring to front",
            Command::Front,
            layer_icon(true, true),
        ),
    ] {
        layers = layers.child(action(s, key, zh, en, cmd, mark, 39.25));
    }
    body = body.child(section(s, "图层", "Layers", None, layers));
    if s.board.selected().len() > 1 {
        let mut lines = col().gap(4.);
        for axis in 0..2 {
            let mut bar = row().gap(5.);
            for (n, (zh, en, ic)) in [
                ("左对齐", "Align left", &ALIGN_LEFT),
                ("水平居中", "Center horizontally", &ALIGN_CENTER),
                ("右对齐", "Align right", &ALIGN_RIGHT),
                ("顶部对齐", "Align top", &ALIGN_LEFT),
                ("垂直居中", "Center vertically", &ALIGN_CENTER),
                ("底部对齐", "Align bottom", &ALIGN_RIGHT),
            ]
            .into_iter()
            .skip(axis * 3)
            .take(3)
            .enumerate()
            {
                bar = bar.child(action(
                    s,
                    &format!("align-{axis}-{n}"),
                    zh,
                    en,
                    Command::Arrange(Layout::Align(axis, n as f32 * 0.5)),
                    icon(ic).rotate(axis as f32 * std::f32::consts::FRAC_PI_2),
                    39.25,
                ));
            }
            let (zh, en) = if axis == 0 {
                ("水平等距", "Distribute horizontally")
            } else {
                ("垂直等距", "Distribute vertically")
            };
            lines = lines.child(bar.child(action(
                s,
                &format!("space-{axis}"),
                zh,
                en,
                Command::Arrange(Layout::Distribute(axis)),
                txt(if axis == 0 { "↔" } else { "↕" }),
                39.25,
            )));
        }
        body = body.child(section(
            s,
            "对齐与分布",
            "Align and distribute",
            None,
            lines,
        ));
    }
    let mut bar = row().gap(5.);
    for (key, zh, en, cmd, ic) in [
        ("copy", "复制一份", "Duplicate", Command::Duplicate, &COPY),
        (
            "turn",
            "向左旋转",
            "Rotate left",
            Command::RotateQuarter,
            &ROTATE_CCW,
        ),
        ("lock", "锁定", "Lock", Command::Lock, &LOCK),
        ("delete", "删除", "Delete", Command::Delete, &TRASH_2),
    ] {
        bar = bar.child(action(s, key, zh, en, cmd, icon(ic), 39.25));
    }
    let mut transforms = row().gap(5.);
    let multi = s.board.selected().len() > 1;
    let w = if multi { 54. } else { 83.5 };
    for (axis, zh, en) in [(0, "水平翻转", "Flip X"), (1, "垂直翻转", "Flip Y")] {
        transforms = transforms.child(action(
            s,
            &format!("mirror-{axis}"),
            zh,
            en,
            Command::Mirror(axis),
            label(tr(s, zh, en), 11., weight::MEDIUM, theme_ink(s.theme())),
            w,
        ));
    }
    if multi {
        let (key, zh, en, cmd) = if s.board.grouped(scene) {
            ("ungroup", "取消编组", "Ungroup", Command::Ungroup)
        } else {
            ("group", "编组", "Group", Command::Group)
        };
        transforms = transforms.child(action(s, key, zh, en, cmd, icon(&LAYERS), w));
    }
    body.child(section(
        s,
        "操作",
        "Actions",
        None,
        col().gap(5.).child(bar).child(transforms),
    ))
}
pub(super) fn panel(s: &State, scene: &Scene, h: f32) -> El {
    use Property as P;
    let mut i = s.board.preset(scene);
    let editing = s.board.editing().is_some();
    if editing {
        i.kind = Text;
    }
    let a = i.style;
    let bucket = s.board.tool() == Bucket;
    let selected = !s.board.selected().is_empty();
    let locked = s.board.locked(scene);
    let multi = s.board.selected().len() > 1;
    let mut body = col().w(WIDTH).gap(7.);
    let close = button(s, "board-collapse", tr(s, "收起", "Collapse"), false)
        .size(22., 18.)
        .child(ico(&CHEVRONS_LEFT, 15.).color(ink(s, 0)))
        .on_press(|s: &mut State| s.board.compact = true);
    let head = row()
        .w(WIDTH)
        .center_y()
        .child(
            label(
                tr(s, "样式", "Style"),
                13.,
                weight::MEDIUM,
                theme_ink(s.theme()),
            )
            .grow(1.),
        )
        .child(close);
    macro_rules! group {
        ($key:literal,$zh:literal,$en:literal,$active:expr,$($value:expr,$cn:literal,$us:literal);+ $(;)?)=>{
            body=body.child(section(s,$zh,$en,None,choices(s,$key,$active,&[$(($value,$cn,$us)),+])));
        };
    }
    if locked {
        body = body.child(action(
            s,
            "unlock",
            "解除锁定",
            "Unlock",
            Command::Lock,
            label(
                tr(s, "解除锁定", "Unlock"),
                12.,
                weight::MEDIUM,
                theme_ink(s.theme()),
            ),
            WIDTH,
        ));
    } else {
        if multi {
            body = body.child(actions(s, scene));
        }
        if i.kind != Picture && !bucket {
            body = body.child(section(
                s,
                if i.kind == Text {
                    "文字颜色"
                } else {
                    "描边"
                },
                if i.kind == Text {
                    "Text color"
                } else {
                    "Stroke"
                },
                Some(palette(s, false)),
                colors(s, &i, false),
            ));
        }
        if i.kind.closed() || bucket {
            body = body.child(section(
                s,
                "背景",
                "Background",
                Some(palette(s, true)),
                colors(s, &i, true),
            ));
            group!("pattern","填充纹理","Fill",P::Pattern(a.pattern),
                P::Pattern(Pattern::Solid),"纯色","Solid";P::Pattern(Pattern::Hachure),"斜线","Hachure";
                P::Pattern(Pattern::CrossHatch),"交叉线","Cross-hatch";P::Pattern(Pattern::Zigzag),"锯齿","Zigzag");
        }
        if !matches!(i.kind, Text | Picture) && !bucket {
            group!("width","线宽","Stroke width",P::Width(i.width),
                P::Width(1.),"细","Thin";P::Width(2.),"中","Medium";P::Width(4.),"粗","Thick");
            group!("stroke","线型","Stroke style",P::Stroke(i.stroke),
                P::Stroke(Stroke::Solid),"实线","Solid";P::Stroke(Stroke::Dashed),"虚线","Dashed";P::Stroke(Stroke::Dotted),"点线","Dotted");
            if i.kind == Pen {
                group!("pressure","笔锋","Pressure",P::Pressure(a.pressure),
                    P::Pressure(false),"均匀","Uniform";P::Pressure(true),"模拟压感","Taper");
            }
            if i.kind != Pen || !a.pressure {
                group!("rough","手绘程度","Sloppiness",P::Rough(a.rough),
                    P::Rough(0),"精准","Architect";P::Rough(1),"自然","Artist";P::Rough(2),"随性","Cartoonist");
            }
            if matches!(i.kind, Rectangle | Diamond | Sticky | Frame)
                || matches!(i.kind, Line | Arrow) && a.route == Route::Elbow
            {
                group!("corner","边角","Edges",P::Rounded(a.rounded),
                    P::Rounded(false),"直角","Sharp";P::Rounded(true),"圆角","Round");
            }
            if matches!(i.kind, Arrow | Line) {
                group!("route","走线","Routing",P::Route(a.route),
                    P::Route(Route::Straight),"直线","Straight";P::Route(Route::Curve),"曲线","Curve";P::Route(Route::Elbow),"折线","Elbow");
            }
            if i.kind == Arrow {
                for side in 0..2 {
                    let (zh, en) = if side == 0 {
                        ("起点", "Start")
                    } else {
                        ("终点", "End")
                    };
                    let opts = [
                        (None, "无", "None"),
                        (Some(Tip::Arrow), "箭头", "Arrow"),
                        (Some(Tip::Triangle), "三角", "Triangle"),
                        (Some(Tip::Bar), "短线", "Bar"),
                        (Some(Tip::Dot), "实心圆", "Dot"),
                        (Some(Tip::Diamond), "菱形", "Diamond"),
                        (Some(Tip::Circle), "空心圆", "Circle"),
                    ]
                    .map(|(tip, cn, us)| (P::Tip(side, tip), cn, us));
                    body = body.child(section(
                        s,
                        zh,
                        en,
                        None,
                        choices(s, &format!("tip-{side}"), P::Tip(side, a.tips[side]), &opts),
                    ));
                }
            }
        }
        if !bucket {
            body = body.child(opacity(s, a.opacity));
            if i.kind == Text
                || s.board
                    .selected()
                    .iter()
                    .any(|&id| !scene.items[id].text.is_empty())
            {
                group!("face","字体","Font",P::Face(a.face),
                    P::Face(Face::Sans),"无衬线","Sans";P::Face(Face::Hand),"手写","Hand";P::Face(Face::Serif),"宋体","Serif";P::Face(Face::Mono),"等宽","Mono");
                group!("size","字号","Font size",P::Size(i.font),
                    P::Size(16.),"小","Small";P::Size(19.),"中","Medium";P::Size(28.),"大","Large";P::Size(36.),"特大","Extra large");
                group!("justify","文字对齐","Text align",P::Justify(a.justify),
                    P::Justify(Justify::Left),"左对齐","Left";P::Justify(Justify::Center),"居中","Center";P::Justify(Justify::Right),"右对齐","Right");
            }
            if selected && !multi && !editing {
                body = body.child(actions(s, scene));
            }
        }
    }
    let scroll = col()
        .key(&format!("board-properties-scroll-{:?}-{multi}", i.kind))
        .w(WIDTH)
        .max_h((h - 226.).max(68.))
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
        .child(body);
    crate::overlays::popover_surface(
        s,
        col()
            .key("board-properties")
            .keeps_text_selection()
            .w(196.)
            .padding(12.)
            .gap(10.)
            .child(head)
            .child(scroll)
            .on_press(|_: &mut State| {}),
        radius::XL,
    )
    .absolute(12., 108.)
}
