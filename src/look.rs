//! Display mode and window texture controls.
use crate::{
    material::LookMode,
    model::State,
    ui::{c, editor_colors, label, theme_ink},
};
use rune::{Cursor, El, Key, Phase, col, el, row};

// The material preview is drawn with Rune primitives, not a texture asset.
fn slider_ribbon(s: &State, width: f32) -> El {
    let ribbon = el()
        .key("material-ribbon")
        .absolute(0., 9.)
        .size(width, 26.)
        .radius(10.)
        .clip_rounded(10.)
        .linear_gradient(
            std::f32::consts::FRAC_PI_2,
            vec![
                (0., c(crate::ui::accent_soft(s))),
                (1., c(editor_colors(s.theme()).inset)),
            ],
        )
        .inert();
    let mut dots = rune::Shape::new();
    let mut seed = 0x4543484fu32;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for _ in 0..(width * 3.5) as usize {
        let x = random() * width;
        let y = random() * 26.;
        let density = x / width;
        let radius = 0.35 + random() * 0.35;
        if random() < density {
            dots = dots.line(
                [x, y],
                [x + 0.02, y],
                radius,
                rune::LineCap::Round,
                c(crate::ui::accent(s)).alpha(0.12 + density * 0.30),
            );
        }
    }
    ribbon.child(rune::canvas(dots).size(width, 26.).inert())
}

fn slider(s: &State, width: f32) -> El {
    let value = s.sidebar_material.grain;
    let key = "sidebar-grain";
    let travel = (width - 16.).max(1.);
    let cut = value as f32 / 100. * travel;
    el().key(key)
        .size(width, 44.)
        .radius(10.)
        .role("slider")
        .label(format!("{} {}%", s.tr("颗粒强度"), value))
        .range_value(value as f64, 0., 100.)
        .range_step(1.)
        .focusable(true)
        .focus_ring(2., 2., c(crate::ui::accent(s)))
        .help(s.tr("拖动或点击调节，方向键微调"))
        .cursor(Cursor::Pointer)
        .on_drag(move |s: &mut State, d, tx| {
            if d.phase == Phase::Down {
                d.data = s.sidebar_material.grain as f32;
                tx.focus(key, false);
            }
            if d.phase == Phase::Up && d.cancelled() {
                s.sidebar_material.grain = d.data as u8;
            } else {
                let original_center = 8. + d.data / 100. * travel;
                let offset = if (d.start_x - original_center).abs() <= 10. {
                    d.start_x - original_center
                } else {
                    0.
                };
                s.sidebar_material.grain =
                    (((d.x - offset - 8.) / travel).clamp(0., 1.) * 100.).round() as u8;
            }
            if d.phase == Phase::Up && !d.cancelled() {
                s.save_sidebar_material();
            }
            tx.instant();
        })
        .on_step(move |s: &mut State, delta, tx| {
            s.sidebar_material.grain = (s.sidebar_material.grain as i32 + delta).clamp(0, 100) as u8;
            s.save_sidebar_material();
            tx.instant();
        })
        .on_step_limit(move |s: &mut State, max, tx| {
            s.sidebar_material.grain = if max { 100 } else { 0 };
            s.save_sidebar_material();
            tx.instant();
        })
        .on_key(move |s: &mut State, e, tx| {
            // Keep Echo's Shift shortcut; ordinary arrows/Page keys are Rune's on_step.
            if !e.mods.shift {
                return false;
            }
            let v = match e.key {
                Key::Left | Key::Down => s.sidebar_material.grain.saturating_sub(10),
                Key::Right | Key::Up => (s.sidebar_material.grain + 10).min(100),
                _ => return false,
            };
            s.sidebar_material.grain = v;
            s.save_sidebar_material();
            tx.instant();
            true
        })
        .on_double_press_tx(move |s: &mut State, tx| {
            s.sidebar_material.grain = 0;
            s.save_sidebar_material();
            tx.instant();
        })
        .child(slider_ribbon(s, width))
        .child(
            el().key("material-thumb")
                .absolute(cut, 6.)
                .size(16., 32.)
                .radius(8.)
                .fill(c(s.theme().choose(0xffffff, 0xe6e6e4)))
                .border(0.6, c(s.theme().choose(0xdcdcdc, 0xf5f5f3)))
                .shadow(
                    2.,
                    4.,
                    c(0x000000).alpha(if s.theme().is_dark() { 0.30 } else { 0.15 }),
                )
                .child(
                    el().absolute(7.25, 10.)
                        .size(1.5, 12.)
                        .radius(0.75)
                        .fill(c(crate::ui::accent(s)))
                        .inert(),
                )
                .inert(),
        )
}
pub fn mode_picker(s: &State) -> El {
    let mut modes = row()
        .h(30.)
        .padding(2.)
        .radius(8.)
        .gap(1.)
        .fill(c(editor_colors(s.theme()).inset))
        .border(0.75, c(editor_colors(s.theme()).border));
    for (mode, title, key) in [
        (LookMode::Light, "明亮", "look-mode-light"),
        (LookMode::Dark, "暗色", "look-mode-dark"),
        (LookMode::Auto, "跟随系统", "look-mode-auto"),
    ] {
        let selected = s.sidebar_material.mode == mode;
        modes = modes.child(
            el().key(key)
                .h(26.)
                .px(if s.language.is_english() { 8. } else { 12. })
                .radius(6.)
                .center()
                .role("radio")
                .checked(selected)
                .label(s.tr(title))
                .focusable(true)
                .cursor(Cursor::Pointer)
                .focus_ring(2., 2., c(crate::ui::accent(s)))
                .fill(if selected {
                    c(crate::ui::accent_soft(s))
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover(c(theme_ink(s.theme())).alpha(0.06))
                .child(label(
                    s.tr(title),
                    12.,
                    if selected { 550. } else { 450. },
                    theme_ink(s.theme()),
                ))
                .on_press_tx(move |s: &mut State, tx| {
                    s.set_look_mode(mode);
                    tx.instant();
                }),
        );
    }
    modes.role("radiogroup").label(s.tr("外观"))
}
pub fn controls(s: &State, width: f32) -> El {
    col().w(width).gap(4.)
        .child(row().w_full().center_y()
            .child(label(s.tr("颗粒"), 13., 450., theme_ink(s.theme())).grow(1.))
            .child(label(format!("{}%", s.sidebar_material.grain), 12.5, 450., theme_ink(s.theme()))
                .w(36.).align(rune::Align::End)))
        .child(slider(s, width))
}
