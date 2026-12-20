use super::{FLOW, Intro, REVEAL, Stage, ease, enter, replay, select_language, select_look, skip};
use crate::{
    i18n::Language,
    icons::{ARROW_LEFT, AUTO, CHECK, MOON, ROTATE_CCW, SUN, ico},
    material::{LookMode, SidebarPalette},
    model::State,
    ui::{self, c, font, label},
};
use rune::{Cursor, Cx, El, Path, Shape, canvas, col, el, row, text};

const WHITE: u32 = 0xffffff;
const INK: u32 = 0x101522;

fn heading(title: &str, size: f32) -> El {
    let style = font(size, 600.).lh(size * 1.24).tracking(-size * 0.035);
    let face = match (cfg!(target_os = "macos"), title.is_ascii()) {
        (true, true) => "Baskerville",
        (true, false) => "Songti SC",
        (false, true) => "Georgia",
        (false, false) => "SimSun",
    };
    text(title)
        .font(style.family(rune::Family::Named(face)))
        .color(c(WHITE))
}

// Interpolate matching cubic segments between a circle and the two ink drops.
fn drop_path<const N: usize>(points: [[f32; 2]; N], radius: f32, amount: f32) -> Path {
    let angle = std::f32::consts::TAU / ((N - 1) / 3) as f32;
    let tangent = (angle / 4.).tan() * 4. / 3.;
    let point = |i: usize| {
        let step = (i + 1) / 3;
        let (sin, cos) = (std::f32::consts::PI * 0.75 + step as f32 * angle).sin_cos();
        let k = [0., tangent, -tangent][i % 3];
        let circle = [
            50. + radius * (cos - k * sin),
            50. + radius * (sin + k * cos),
        ];
        std::array::from_fn(|n| circle[n] + (points[i][n] - circle[n]) * amount)
    };
    let mut path = Path::new().move_to(point(0));
    for i in (1..N).step_by(3) {
        path = path.cubic_to(point(i), point(i + 1), point(i + 2));
    }
    path.close()
}

fn opening(w: f32, h: f32, t: f32, unit: f32) -> El {
    let lift = ease((t - 0.42) / 2.15);
    let shrink = ease((t - 1.06) / 1.43);
    let collapse = ease((t - 3.68) / 0.7);
    let size = (h * 1.08).min(w * 0.86);
    let size = size + (192. * unit - size) * shrink;
    let from = h + size * 0.5 + 20.;
    let rest = h * 0.5 + unit * (-26. + 2.2 * ((t - 2.57) * 3.2).sin());
    let cy = (from + (rest - from) * lift) * (1. - collapse) + (h * 0.5 + 33. * unit) * collapse;
    let size = size + (76. * unit - size) * collapse;
    let body = drop_path(
        [
            [5., 93.],
            [37., 69.],
            [52., 58.],
            [38., 27.],
            [34., 16.],
            [49., 2.],
            [66., 2.],
            [99., 2.],
            [109., 45.],
            [83., 64.],
            [63., 79.],
            [30., 75.],
            [5., 93.],
        ],
        50.,
        ease((t - 1.56) / 1.08) * (1. - collapse),
    );
    let mut shape = Shape::new().fill_path(&body, c(WHITE));
    let split = ease((t - 1.68) / 0.92) * (1. - ease((t - 3.55) / 0.74));
    if split > 0. {
        let dot = drop_path(
            [
                [4., 90.],
                [14., 59.],
                [-1., 57.],
                [4., 41.],
                [9., 24.],
                [34., 22.],
                [36., 44.],
                [38., 58.],
                [22., 74.],
                [4., 90.],
            ],
            13.,
            split,
        );
        shape = shape.fill_path(&dot, c(WHITE));
    }
    let a = ease((t - 2.02) / 0.7) * (1. - ease((t - 3.56) / 0.46));
    el().key("intro-mark")
        .size(w, h)
        .inert()
        .child(
            canvas(shape.view_box(100., 100.))
                .absolute((w - size) * 0.5, cy - size * 0.5)
                .size(size, size),
        )
        .child(
            row()
                .absolute(0., h * 0.5 + (60. + 19. * (1. - a)) * unit)
                .size(w, 96. * unit)
                .center()
                .child(heading("Echo", 65. * unit))
                .opacity(a),
        )
}
fn button(key: &str, name: &str) -> El {
    row()
        .key(key)
        .role("button")
        .label(name)
        .focusable(true)
        .focus_ring(2., 4., c(WHITE))
        .cursor(Cursor::Pointer)
        .center()
        .gap(10.)
        .h(40.)
        .radius(20.)
        .hover(c(WHITE).alpha(0.12))
        .press(c(WHITE).alpha(0.18))
        .press_scale(0.965)
}

fn pick(s: &State, stage: Stage, w: f32, h: f32, unit: f32, t: f32, unfold: bool) -> El {
    let lang = stage == Stage::Language;
    let size = if lang { 396. } else { 542. };
    let k = if unfold { ease(t / 0.77) } else { 1. };
    let opacity = if unfold { ease((t - 0.24) / 0.55) } else { 1. };
    let width = (76. + (size - 76.) * k) * unit;
    let height = (76. - 6. * k) * unit;
    let y = h * 0.5 + 33. * unit;
    let name = if lang {
        "Welcome to Echo"
    } else {
        s.tr("选择外观")
    };
    let option = |key: &str, name: &str, default: bool| {
        let b = button(key, name)
            .size((if lang { 190. } else { 174. }) * unit, 56. * unit)
            .radius(28. * unit)
            .hover(c(WHITE).alpha(0.72))
            .press(c(WHITE).alpha(0.9));
        if default { b.default_button() } else { b }
    };
    let mut body = row().center().gap(4. * unit);
    if lang {
        for (key, language, name) in [
            ("intro-zh", Language::Chinese, "简体中文"),
            ("intro-en", Language::English, "English"),
        ] {
            body = body.child(
                option(key, name, s.language == language)
                    .child(label(name, 19. * unit, 500., INK))
                    .on_press_tx(move |s: &mut State, tx| select_language(s, language, tx)),
            );
        }
    } else {
        for (key, mode, name, icon) in [
            ("intro-light", LookMode::Light, "明亮", &SUN),
            ("intro-dark", LookMode::Dark, "暗色", &MOON),
            ("intro-auto", LookMode::Auto, "跟随系统", &AUTO),
        ] {
            body = body.child(
                option(key, s.tr(name), s.sidebar_material.mode == mode)
                    .child(ico(icon, 20. * unit).color(c(INK)))
                    .child(label(s.tr(name), 17. * unit, 500., INK))
                    .on_press_tx(move |s: &mut State, tx| select_look(s, mode, tx)),
            );
        }
    }
    let glass = 1. - 0.25 * k;
    let mut bar = el()
        .absolute((w - width) * 0.5, y - height * 0.5)
        .size(width, height)
        .radius(height * 0.5)
        .clip_rounded(height * 0.5)
        .center()
        .linear_gradient(
            151_f32.to_radians(),
            [
                (0., c(0xfffaf6).alpha(glass)),
                (0.46, c(0xf6f6ff).alpha(glass)),
                (1., c(0xddeaff).alpha(glass)),
            ],
        )
        .border(1., c(WHITE).alpha(0.5))
        .shadow(9., 28., c(INK).alpha(0.25));
    if opacity > 0. {
        bar = bar.child(body.opacity(opacity));
    }
    el().size(w, h)
        .child(
            row()
                .absolute(0., y - (131. + 14. * opacity) * unit)
                .size(w, 100. * unit)
                .center()
                .child(heading(name, if lang { 51. * unit } else { 44. * unit }))
                .opacity(opacity),
        )
        .child(bar)
}

fn palette_controls(s: &State, w: f32, h: f32, unit: f32) -> El {
    let dark = s.theme().is_dark();
    let mut colors = row()
        .absolute(0., h - 168. * unit)
        .size(w, 74. * unit)
        .center()
        .gap(6. * unit);
    for (palette, name, key) in SidebarPalette::ALL {
        let selected = palette == s.sidebar_material.palette;
        let mut swatch = el()
            .size(38. * unit, 38. * unit)
            .radius(19. * unit)
            .clip_rounded(19. * unit)
            .fill(c(if dark { 0x26252c } else { WHITE }))
            .center()
            .child(
                el().size(38. * unit, 38. * unit)
                    .radius(19. * unit)
                    .linear_gradient(158_f32.to_radians(), palette.stops(dark)),
            );
        if selected {
            swatch = swatch.child(
                ico(&CHECK, 18. * unit)
                    .color(c(if dark { WHITE } else { INK }))
                    .absolute(10. * unit, 10. * unit),
            );
        }
        colors = colors.child(
            col()
                .key(key)
                .role("radio")
                .checked(selected)
                .label(s.tr(name))
                .focusable(true)
                .focus_ring(2., 2., c(WHITE))
                .cursor(Cursor::Pointer)
                .size(78. * unit, 74. * unit)
                .radius(14. * unit)
                .center()
                .gap(6. * unit)
                .press_scale(0.96)
                .hover(c(WHITE).alpha(0.10))
                .child(
                    el().size(46. * unit, 46. * unit)
                        .radius(23. * unit)
                        .center()
                        .border(1.75, c(WHITE).alpha(if selected { 1. } else { 0. }))
                        .child(swatch)
                        .inert(),
                )
                .child(label(
                    s.tr(name),
                    14. * unit,
                    if selected { 600. } else { 400. },
                    WHITE,
                ))
                .on_press_tx(move |s: &mut State, tx| {
                    if s.sidebar_material.palette != palette {
                        s.sidebar_material.palette = palette;
                        s.save_sidebar_material();
                        tx.instant();
                    }
                }),
        );
    }
    let name = s.tr("进入 Echo");
    el().size(w, h)
        .child(
            row()
                .absolute(0., 42. * unit)
                .size(w, 72. * unit)
                .center()
                .child(heading(s.tr("选择侧边栏配色"), 38. * unit)),
        )
        .child(colors)
        .child(
            button("intro-enter", name)
                .absolute(w * 0.5 - 93. * unit, h - 72. * unit)
                .size(186. * unit, 48. * unit)
                .radius(24. * unit)
                .fill(c(WHITE))
                .hover(c(0xeef1ff))
                .press(c(0xe3e7f4))
                .default_button()
                .child(label(name, 16. * unit, 550., INK))
                .child(
                    ico(&ARROW_LEFT, 18. * unit)
                        .rotate(std::f32::consts::PI)
                        .color(c(INK)),
                )
                .on_press_tx(enter),
        )
}

fn sound(s: &State, intro: &Intro, t: f32) -> El {
    let playing = intro.music.is_some();
    let title = s.tr(if playing {
        "关闭音乐"
    } else {
        "播放音乐"
    });
    let mut wave = Shape::new();
    for i in 0..5 {
        let x = 2. + 4. * i as f32;
        let a = if playing {
            [3., 6., 8., 5., 2.][i] + (t * 6. + x).sin() * 1.6
        } else {
            [2., 4., 5., 3., 2.][i]
        };
        wave = wave.stroke(vec![[x, 10. - a], [x, 10. + a]], 1.8, c(WHITE));
    }
    if !playing {
        wave = wave.stroke(vec![[2., 2.], [18., 18.]], 2., c(WHITE));
    }
    button("intro-music", title)
        .w(40.)
        .help(title)
        .child(canvas(wave).size(20., 20.).inert())
        .on_press_tx(|s: &mut State, tx| {
            let intro = s.onboarding.as_mut().unwrap();
            intro.muted = intro.music.is_some();
            intro.play(tx);
            tx.instant();
        })
}

fn controls(s: &State, intro: &Intro, w: f32, h: f32, t: f32) -> El {
    let mut bar = el()
        .key("intro-controls")
        .absolute(0., 0.)
        .size(w, h)
        .child(el().absolute(0., 0.).size(w, 70.).window_drag())
        .child(
            button("intro-skip", s.tr("跳过"))
                .w(76.)
                .absolute(w - 98. - s.window_chrome.get().trailing, 19.)
                .child(label(s.tr("跳过"), 15., 500., WHITE))
                .on_press_tx(skip),
        )
        .child(sound(s, intro, t).absolute(w - 68., h - 66.));
    if matches!(intro.stage, Stage::Welcome | Stage::Language) {
        bar = bar.child(
            button("intro-replay", s.tr("重播开场"))
                .w(40.)
                .help(s.tr("重播开场"))
                .absolute(28., h - 66.)
                .child(ico(&ROTATE_CCW, 19.).color(c(WHITE)))
                .on_press_tx(replay),
        );
    } else {
        bar = bar.child(
            button("intro-back", s.tr("返回"))
                .w(40.)
                .help(s.tr("返回"))
                .absolute(28., h - 66.)
                .child(ico(&ARROW_LEFT, 20.).color(c(WHITE)))
                .on_press_tx(|s: &mut State, tx| {
                    let intro = s.onboarding.as_mut().unwrap();
                    let back = if intro.stage == Stage::Palette {
                        Stage::Appearance
                    } else {
                        Stage::Language
                    };
                    intro.change(back, tx);
                }),
        );
    }
    bar
}

pub fn view(s: &State, cx: &mut Cx<State>, w: f32, h: f32) -> El {
    let intro = s.onboarding.as_ref().unwrap();
    intro.reduced.set(cx.is_reduced_motion());
    cx.caption_color(c(WHITE));
    let stage = intro.stage;
    let t = intro.elapsed(s.clock);
    let unit = (h / 840.).min(w / 1160.).clamp(0.8, 1.35);
    let reveal = if stage == Stage::Reveal {
        ease(t / REVEAL)
    } else {
        0.
    };
    let opening_time = match (stage, intro.previous) {
        (Stage::Welcome, _) => t,
        (Stage::Language, Stage::Welcome) => 4.38 + t,
        _ => FLOW,
    };
    let mut page = el()
        .key("onboarding")
        .size(w, h)
        .clip_rounded(0.)
        .fill(c(INK).alpha(1. - reveal))
        .child(
            el().absolute(0., 0.)
                .size(w, h)
                .effect(super::lights::LIGHT)
                .effect_data([intro.flow(s.clock), opening_time, reveal, 1. - reveal])
                .inert(),
        );
    let appear = ease((t - 0.14) / 0.46);
    let out = ease(t / 0.31);
    let returning = intro.previous == Stage::Palette && stage == Stage::Appearance && out < 1.;
    if matches!(stage, Stage::Palette | Stage::Reveal) || returning {
        // Scale the actual workspace as a single inert layer, then expand it in place.
        let visible = if returning {
            1. - out
        } else if stage == Stage::Reveal {
            1.
        } else {
            appear
        };
        page = page.child(
            el().absolute(0., 0.)
                .size(w, h)
                .inert()
                .linear_gradient(
                    std::f32::consts::PI,
                    [
                        (0., c(INK).alpha(0.55)),
                        (0.38, c(INK).alpha(0.18)),
                        (1., c(INK).alpha(0.34)),
                    ],
                )
                .opacity(visible * (1. - reveal)),
        );
        let fit = ((h - 314. * unit) / h).min(0.8);
        let scale = fit * (0.94 + visible * 0.06) * (1. - reveal) + reveal;
        page = page.child(
            el().key("intro-preview")
                .size(w, h)
                .absolute(0., -30. * unit * (1. - reveal))
                .scale(scale)
                .opacity(visible)
                .clip_rounded(26. * unit * (1. - reveal))
                .fill(
                    s.sidebar_material
                        .tint(s.system_dark.get())
                        .alpha(1. - reveal),
                )
                .child(ui::workspace(s, cx, w, h))
                .inert()
                .a11y_hidden(),
        );
    }
    let screen = |step: Stage, unfold: bool| match step {
        Stage::Language | Stage::Appearance => pick(s, step, w, h, unit, t, unfold),
        Stage::Palette => palette_controls(s, w, h, unit),
        _ => unreachable!(),
    };
    if stage == Stage::Welcome {
        page = page.child(opening(w, h, t, unit));
    } else {
        let unfold = intro.previous == Stage::Welcome;
        if !unfold && out < 1. {
            page = page.child(
                screen(intro.previous, false)
                    .absolute(0., -18. * out)
                    .opacity(1. - out)
                    .inert()
                    .a11y_hidden(),
            );
        }
        if stage != Stage::Reveal {
            let opacity = if unfold { 1. } else { appear };
            page = page.child(
                screen(stage, unfold)
                    .absolute(0., 18. * (1. - opacity))
                    .opacity(opacity),
            );
        }
    }
    if stage != Stage::Reveal {
        page = page.child(controls(s, intro, w, h, t));
    }
    page
}
