//! Display mode preview cards and window texture workshop controls.
use crate::{
    icons::{AUTO, CHECK, MOON, PALETTE, ROTATE_CCW, SUN, ico},
    material::{LookMode, SidebarPalette},
    model::State,
    tokens::{control, radius, text, weight},
    ui::{c, editor_colors, label, theme_ink, theme_muted, theme_subtle},
};
use rune::{Cursor, El, Key, Phase, Shadow, col, el, row};

// Mini Echo window skeleton rendered with pure Rune primitives for theme cards.
fn mini_window(dark: bool, palette: SidebarPalette) -> El {
    let backdrop_top = if dark { 0x1a1c20 } else { 0xeef3fb };
    let backdrop_bottom = if dark { 0x25272d } else { 0xf9f1ea };
    let frame_bg = if dark { 0x222326 } else { 0xf7f5f0 };
    let frame_border = if dark {
        c(0xffffff).alpha(0.11)
    } else {
        c(0x161922).alpha(0.09)
    };
    let page_bg = if dark { 0x2b2c2e } else { 0xffffff };
    let page_border = if dark {
        c(0xffffff).alpha(0.07)
    } else {
        c(0x000000).alpha(0.05)
    };
    let nav_sel = if dark {
        c(0xffffff).alpha(0.13)
    } else {
        c(0x000000).alpha(0.08)
    };
    let nav_line = if dark {
        c(0xffffff).alpha(0.24)
    } else {
        c(0x1f2225).alpha(0.20)
    };
    let title_bar = if dark {
        c(0xe6e6e4).alpha(0.82)
    } else {
        c(0x202124).alpha(0.75)
    };
    let body_bar = if dark {
        c(0xe6e6e4).alpha(0.26)
    } else {
        c(0x202124).alpha(0.18)
    };
    let callout_bg = if dark {
        c(0xffffff).alpha(0.06)
    } else {
        c(0xf3f5f8)
    };
    let dot_r = if dark { 0xbf5b55 } else { 0xf46c64 };
    let dot_y = if dark { 0xbe9546 } else { 0xf5bf4f };
    let dot_g = if dark { 0x4b9959 } else { 0x62c554 };

    let dots = row()
        .gap(3.)
        .center_y()
        .child(el().size(4.5, 4.5).radius(2.25).fill(c(dot_r)))
        .child(el().size(4.5, 4.5).radius(2.25).fill(c(dot_y)))
        .child(el().size(4.5, 4.5).radius(2.25).fill(c(dot_g)));

    let sidebar = col()
        .w(42.)
        .h_full()
        .linear_gradient(158_f32.to_radians(), palette.stops(dark))
        .pt(7.)
        .px(6.)
        .gap(5.)
        .child(dots)
        .child(
            el().w_full()
                .h(9.)
                .radius(3.)
                .px(3.)
                .center_y()
                .fill(nav_sel)
                .child(el().w(20.).h(2.5).radius(1.25).fill(title_bar)),
        )
        .child(el().ml(3.).w(24.).h(2.5).radius(1.25).fill(nav_line))
        .child(el().ml(3.).w(18.).h(2.5).radius(1.25).fill(nav_line));

    let editor = col()
        .grow(1.)
        .min_w(0.)
        .h_full()
        .mt(4.)
        .mr(4.)
        .mb(4.)
        .radius(6.)
        .px(10.)
        .py(9.)
        .gap(5.)
        .fill(c(page_bg))
        .border(0.75, page_border)
        .child(el().w(44.).h(4.5).radius(2.25).fill(title_bar))
        .child(el().w_full().h(2.5).radius(1.25).fill(body_bar))
        .child(el().w(68.).h(2.5).radius(1.25).fill(body_bar))
        .child(
            el().w_full()
                .h(14.)
                .mt(2.)
                .radius(4.)
                .px(5.)
                .center_y()
                .fill(callout_bg)
                .child(el().w(40.).h(2.5).radius(1.25).fill(body_bar)),
        );

    let window_frame = row()
        .w_full()
        .h_full()
        .radius(8.)
        .clip_rounded(8.)
        .fill(c(frame_bg))
        .border(0.75, frame_border)
        .shadow(
            2.,
            8.,
            c(0x000000).alpha(if dark { 0.36 } else { 0.08 }),
        )
        .child(sidebar)
        .child(editor);

    el().w_full()
        .h(92.)
        .pt(10.)
        .px(10.)
        .pb(0.)
        .linear_gradient(
            std::f32::consts::FRAC_PI_4,
            vec![(0., c(backdrop_top)), (1., c(backdrop_bottom))],
        )
        .child(window_frame)
        .inert()
}

fn auto_mini_window(palette: SidebarPalette) -> El {
    // One unified window split down the middle: Light sidebar on the left, Dark editor on the right.
    let dots = row()
        .gap(3.)
        .center_y()
        .child(el().size(4.5, 4.5).radius(2.25).fill(c(0xf46c64)))
        .child(el().size(4.5, 4.5).radius(2.25).fill(c(0xf5bf4f)))
        .child(el().size(4.5, 4.5).radius(2.25).fill(c(0x62c554)));

    let left_half = el()
        .grow(1.)
        .min_w(0.)
        .h(92.)
        .pt(10.)
        .pl(10.)
        .linear_gradient(
            std::f32::consts::FRAC_PI_4,
            vec![(0., c(0xeef3fb)), (1., c(0xf9f1ea))],
        )
        .child(
            row()
                .w_full()
                .h_full()
                .radius(8.)
                .clip_rounded(0.)
                .fill(c(0xf7f5f0))
                .border_sides([0.75, 0., 0., 0.75], c(0x161922).alpha(0.09))
                .child(
                    col()
                        .w(42.)
                        .h_full()
                        .linear_gradient(158_f32.to_radians(), palette.stops(false))
                        .pt(7.)
                        .px(6.)
                        .gap(5.)
                        .child(dots)
                        .child(
                            el().w_full()
                                .h(9.)
                                .radius(3.)
                                .px(3.)
                                .center_y()
                                .fill(c(0x000000).alpha(0.08))
                                .child(el().w(20.).h(2.5).radius(1.25).fill(c(0x202124).alpha(0.75))),
                        )
                        .child(el().ml(3.).w(24.).h(2.5).radius(1.25).fill(c(0x1f2225).alpha(0.20)))
                        .child(el().ml(3.).w(18.).h(2.5).radius(1.25).fill(c(0x1f2225).alpha(0.20))),
                )
                .child(
                    col()
                        .grow(1.)
                        .min_w(0.)
                        .h_full()
                        .mt(4.)
                        .mb(4.)
                        .radius(5.)
                        .px(8.)
                        .py(9.)
                        .gap(5.)
                        .fill(c(0xffffff))
                        .border_sides([0.75, 0., 0.75, 0.75], c(0x000000).alpha(0.05))
                        .child(el().w(24.).h(4.5).radius(2.25).fill(c(0x202124).alpha(0.75)))
                        .child(el().w_full().h(2.5).radius(1.25).fill(c(0x202124).alpha(0.18)))
                        .child(el().w_full().h(2.5).radius(1.25).fill(c(0x202124).alpha(0.18))),
                ),
        );

    let right_half = el()
        .grow(1.)
        .min_w(0.)
        .h(92.)
        .pt(10.)
        .pr(10.)
        .linear_gradient(
            std::f32::consts::FRAC_PI_4,
            vec![(0., c(0x1a1c20)), (1., c(0x25272d))],
        )
        .child(
            el().w_full()
                .h_full()
                .fill(c(0x222326))
                .border_sides([0.75, 0.75, 0., 0.], c(0xffffff).alpha(0.11))
                .pt(4.)
                .pr(4.)
                .pb(4.)
                .child(
                    col()
                        .w_full()
                        .h_full()
                        .radius(5.)
                        .px(9.)
                        .py(9.)
                        .gap(5.)
                        .fill(c(0x2b2c2e))
                        .border_sides([0.75, 0.75, 0.75, 0.], c(0xffffff).alpha(0.07))
                        .child(el().w(36.).h(4.5).radius(2.25).fill(c(0xe6e6e4).alpha(0.82)))
                        .child(el().w_full().h(2.5).radius(1.25).fill(c(0xe6e6e4).alpha(0.26)))
                        .child(el().w(44.).h(2.5).radius(1.25).fill(c(0xe6e6e4).alpha(0.26)))
                        .child(
                            el().w_full()
                                .h(14.)
                                .mt(2.)
                                .radius(4.)
                                .px(5.)
                                .center_y()
                                .fill(c(0xffffff).alpha(0.06))
                                .child(el().w(30.).h(2.5).radius(1.25).fill(c(0xe6e6e4).alpha(0.26))),
                        ),
                ),
        );

    row()
        .w_full()
        .h(92.)
        .child(left_half)
        .child(el().w(1.).h(92.).fill(c(0xffffff).alpha(0.24)))
        .child(right_half)
        .inert()
}

pub fn mode_cards(s: &State, width: f32) -> El {
    let dark = s.theme().is_dark();
    let ink = theme_ink(s.theme());
    let muted = theme_muted(s.theme());
    let acc = c(crate::ui::accent(s));
    let stack = width < 380.;

    let mut group = if stack {
        col().w_full().gap(10.)
    } else {
        row().w_full().gap(12.)
    };

    for (mode, title, key, glyph) in [
        (LookMode::Light, "明亮", "look-mode-light", &SUN),
        (LookMode::Dark, "暗色", "look-mode-dark", &MOON),
        (LookMode::Auto, "跟随系统", "look-mode-auto", &AUTO),
    ] {
        let selected = s.sidebar_material.mode == mode;
        let palette = s.sidebar_material.palette;
        let preview_content = match mode {
            LookMode::Light => mini_window(false, palette),
            LookMode::Dark => mini_window(true, palette),
            LookMode::Auto => auto_mini_window(palette),
        };
        let mut preview = el()
            .w_full()
            .h(92.)
            .radius(radius::LG)
            .clip_rounded(radius::LG)
            .border(
                if selected { 1.75 } else { 0.75 },
                if selected {
                    acc
                } else if dark {
                    c(0xffffff).alpha(0.10)
                } else {
                    c(0x000000).alpha(0.08)
                },
            )
            .child(preview_content);

        if selected {
            preview = preview.child(
                el().absolute(0., 0.)
                    .w_full()
                    .h_full()
                    .inert()
                    .child(
                        el().pin(None, Some(7.), Some(7.), None)
                            .size(18., 18.)
                            .radius(9.)
                            .center()
                            .fill(acc)
                            .shadow(0., 2., c(0x000000).alpha(0.20))
                            .child(
                                ico(&CHECK, 11.)
                                    .color(c(editor_colors(s.theme()).page)),
                            ),
                    ),
            );
        }

        let card_bg = if selected {
            if dark {
                c(0xffffff).alpha(0.07)
            } else {
                c(0xffffff).alpha(0.95)
            }
        } else if dark {
            c(0xffffff).alpha(0.025)
        } else {
            c(0xffffff).alpha(0.55)
        };
        let card_border = if selected {
            acc.alpha(if dark { 0.55 } else { 0.35 })
        } else if dark {
            c(0xffffff).alpha(0.08)
        } else {
            c(0x000000).alpha(0.06)
        };

        let mut card = col()
            .key(key)
            .padding(6.)
            .gap(8.)
            .radius(radius::XL)
            .continuous_corners()
            .fill(card_bg)
            .border(if selected { 1. } else { 0.75 }, card_border)
            .hover(if selected {
                card_bg
            } else if dark {
                c(0xffffff).alpha(0.06)
            } else {
                c(0xffffff).alpha(0.88)
            })
            .press_scale(0.985)
            .cursor(Cursor::Pointer)
            .role("radio")
            .checked(selected)
            .label(s.tr(title))
            .focusable(true)
            .focus_ring(2., 2., acc)
            .child(preview)
            .child(
                row()
                    .w_full()
                    .pb(2.)
                    .gap(5.)
                    .center()
                    .child(
                        ico(glyph, control::ICON_SM)
                            .color(c(if selected { ink } else { muted })),
                    )
                    .child(label(
                        s.tr(title),
                        text::BASE,
                        if selected {
                            weight::MEDIUM
                        } else {
                            weight::REGULAR
                        },
                        if selected { ink } else { muted },
                    )),
            )
            .on_press_tx(move |s: &mut State, tx| {
                s.set_look_mode(mode);
                tx.instant();
            });

        if selected {
            card = card.box_shadow(Shadow {
                x: 0.,
                y: 4.,
                blur: 14.,
                spread: -2.,
                color: c(0x000000).alpha(if dark { 0.32 } else { 0.08 }),
                inset: false,
            });
        }

        if stack {
            card = card.w_full();
        } else {
            card = card.w(0.).grow(1.).min_w(0.);
        }

        group = group.child(card);
    }

    group.role("radiogroup").label(s.tr("外观"))
}

// The material preview is drawn with Rune primitives, not a texture asset.
fn slider_ribbon(s: &State, width: f32, active_w: f32) -> El {
    let dark = s.theme().is_dark();
    let ribbon_h = 28.;
    let mut ribbon = el()
        .key("material-ribbon")
        .absolute(0., 8.)
        .size(width, ribbon_h)
        .radius(radius::LG)
        .clip_rounded(radius::LG)
        .linear_gradient(
            std::f32::consts::FRAC_PI_2,
            vec![
                (0., c(editor_colors(s.theme()).inset)),
                (1., c(crate::ui::accent_soft(s))),
            ],
        )
        .border(
            0.75,
            if dark {
                c(0xffffff).alpha(0.09)
            } else {
                c(0x000000).alpha(0.07)
            },
        )
        .box_shadow(Shadow {
            x: 0.,
            y: 1.,
            blur: 3.,
            spread: 0.,
            color: c(0x000000).alpha(if dark { 0.30 } else { 0.05 }),
            inset: true,
        })
        .inert();

    if active_w > 1. {
        ribbon = ribbon.child(
            el().absolute(0., 0.)
                .size(active_w.min(width), ribbon_h)
                .linear_gradient(
                    std::f32::consts::FRAC_PI_2,
                    vec![
                        (0., c(crate::ui::accent(s)).alpha(if dark { 0.14 } else { 0.08 })),
                        (1., c(crate::ui::accent(s)).alpha(if dark { 0.28 } else { 0.18 })),
                    ],
                )
                .inert(),
        );
    }

    let mut dots = rune::Shape::new();
    let mut seed = 0x4543484fu32;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for _ in 0..(width * 4.0) as usize {
        let x = random() * width;
        let y = random() * ribbon_h;
        let density = (x / width).powf(1.15);
        let radius = 0.38 + random() * 0.38;
        if random() < density {
            dots = dots.line(
                [x, y],
                [x + 0.02, y],
                radius,
                rune::LineCap::Round,
                c(crate::ui::accent(s)).alpha(0.10 + density * 0.34),
            );
        }
    }
    ribbon.child(rune::canvas(dots).size(width, ribbon_h).inert())
}

fn slider(s: &State, width: f32) -> El {
    let value = s.sidebar_material.grain;
    let key = "sidebar-grain";
    let travel = (width - 18.).max(1.);
    let cut = value as f32 / 100. * travel;
    el().key(key)
        .size(width, 44.)
        .radius(radius::LG)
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
                let original_center = 9. + d.data / 100. * travel;
                let offset = if (d.start_x - original_center).abs() <= 10. {
                    d.start_x - original_center
                } else {
                    0.
                };
                s.sidebar_material.grain =
                    (((d.x - offset - 9.) / travel).clamp(0., 1.) * 100.).round() as u8;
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
        .child(slider_ribbon(s, width, cut + 9.))
        .child(
            el().key("material-thumb")
                .absolute(cut, 5.)
                .size(18., 34.)
                .radius(9.)
                .fill(c(s.theme().choose(0xffffff, 0xe8e8e6)))
                .border(0.75, c(s.theme().choose(0xd4d6dc, 0xf5f5f3)))
                .shadow(
                    2.,
                    6.,
                    c(0x000000).alpha(if s.theme().is_dark() { 0.36 } else { 0.16 }),
                )
                .child(
                    el().absolute(8.25, 11.)
                        .size(1.5, 12.)
                        .radius(0.75)
                        .fill(c(crate::ui::accent(s)))
                        .inert(),
                )
                .inert(),
        )
}

pub fn sidebar_palettes(s: &State, width: f32) -> El {
    let dark = s.theme().is_dark();
    let accent = c(crate::ui::accent(s));
    let ink = theme_ink(s.theme());
    let columns = if width >= 480. { 6 } else if width >= 224. { 3 } else { 2 };
    let mut group = col().w_full().gap(10.)
        .child(label(s.tr("侧边栏配色"), text::MD, weight::SEMIBOLD, ink));
    for entries in SidebarPalette::ALL.chunks(columns) {
        let mut line = row().w_full().gap(10.);
        for &(palette, name, key) in entries {
            let selected = s.sidebar_material.palette == palette;
            let mut swatch = el().w_full().h(40.).radius(radius::MD).clip_rounded(radius::MD)
                .linear_gradient(158_f32.to_radians(), palette.stops(dark))
                .border(if selected { 1.5 } else { 0.75 },
                    accent.alpha(if selected { 0.9 } else { 0.15 }))
                .center().inert();
            if selected {
                swatch = swatch.child(el().size(18., 18.).radius(9.).center().fill(accent)
                    .child(ico(&CHECK, 12.).color(c(editor_colors(s.theme()).page))));
            }
            let title = s.tr(name);
            line = line.child(
                col().key(key).w(0.).grow(1.).min_w(0.).center().gap(6.)
                    .role("radio").label(title).checked(selected)
                    .focusable(true).focus_ring(2., 2., accent).cursor(Cursor::Pointer)
                    .radius(radius::MD).hover(accent.alpha(0.05)).press_scale(0.97)
                    .child(swatch)
                    .child(label(title, text::SM, if selected { weight::SEMIBOLD } else { weight::REGULAR },
                        if selected { ink } else { theme_muted(s.theme()) }))
                    .on_press_tx(move |s: &mut State, tx| {
                        if s.sidebar_material.palette != palette {
                            s.sidebar_material.palette = palette;
                            s.save_sidebar_material();
                            tx.instant();
                        }
                    }),
            );
        }
        group = group.child(line);
    }
    group
}

pub fn controls(s: &State, width: f32) -> El {
    let dark = s.theme().is_dark();
    let ink = theme_ink(s.theme());
    let muted = theme_muted(s.theme());
    let grain = s.sidebar_material.grain;
    let badge_fill = if dark {
        c(0xffffff).alpha(0.06)
    } else {
        c(0xffffff).alpha(0.86)
    };
    let badge_border = if dark {
        c(0xffffff).alpha(0.10)
    } else {
        c(0x000000).alpha(0.065)
    };

    let icon_badge = el()
        .size(38., 38.)
        .min_w(38.)
        .min_h(38.)
        .radius(radius::LG)
        .center()
        .fill(badge_fill)
        .border(0.75, badge_border)
        .shadow(0., 1., c(0x000000).alpha(if dark { 0.16 } else { 0.03 }))
        .child(ico(&PALETTE, control::ICON_LG).color(c(crate::ui::accent(s)).alpha(0.82)));

    let value_pill = el()
        .h(control::BTN_SM_H)
        .min_w(44.)
        .px(10.)
        .radius(12.)
        .center()
        .fill(if grain > 0 {
            c(crate::ui::accent_soft(s))
        } else {
            badge_fill
        })
        .border(
            0.75,
            if grain > 0 {
                c(crate::ui::accent(s)).alpha(0.22)
            } else {
                badge_border
            },
        )
        .child(label(
            format!("{grain}%"),
            text::SM,
            weight::SEMIBOLD,
            if grain > 0 {
                crate::ui::accent(s)
            } else {
                muted
            },
        ));

    let mut trailing = row().gap(6.).center_y();
    if grain > 0 {
        trailing = trailing.child(
            row()
                .key("grain-reset")
                .h(control::BTN_SM_H)
                .px(control::BTN_SM_PX)
                .gap(control::BTN_SM_GAP)
                .radius(radius::SM)
                .center_y()
                .cursor(Cursor::Pointer)
                .role("button")
                .label(s.tr("重置"))
                .focusable(true)
                .hover(if dark {
                    c(0xffffff).alpha(0.08)
                } else {
                    c(0x000000).alpha(0.05)
                })
                .focus_ring(2., 2., c(crate::ui::accent(s)))
                .child(ico(&ROTATE_CCW, control::ICON_XS).color(c(muted)))
                .child(label(s.tr("重置"), text::SM, weight::MEDIUM, muted))
                .on_press_tx(|s: &mut State, tx| {
                    s.sidebar_material.grain = 0;
                    s.save_sidebar_material();
                    tx.instant();
                }),
        );
    }
    trailing = trailing.child(value_pill);

    let header = row()
        .w_full()
        .gap(14.)
        .center_y()
        .child(icon_badge)
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(3.)
                .child(label(s.tr("窗口质感"), text::MD, weight::SEMIBOLD, ink))
                .child(
                    label(
                        s.tr("为侧边栏与背景增添细腻纸张颗粒，正文始终保持清晰。"),
                        text::SM,
                        weight::REGULAR,
                        muted,
                    )
                    .w_full()
                    .wrap(),
                ),
        )
        .child(trailing);

    let mut presets = row().w_full().gap(6.);
    for (label_key, preset_value) in [("无", 0u8), ("细腻", 20), ("柔和", 45), ("浓郁", 75)] {
        let active = grain == preset_value;
        presets = presets.child(
            row()
                .key(format!("grain-preset-{preset_value}"))
                .grow(1.)
                .min_w(0.)
                .h(26.)
                .px(8.)
                .gap(4.)
                .radius(radius::SM)
                .center()
                .cursor(Cursor::Pointer)
                .role("button")
                .checked(active)
                .label(format!("{} {}%", s.tr(label_key), preset_value))
                .focusable(true)
                .focus_ring(2., 2., c(crate::ui::accent(s)))
                .fill(if active {
                    c(crate::ui::accent_soft(s))
                } else if dark {
                    c(0xffffff).alpha(0.035)
                } else {
                    c(0x000000).alpha(0.025)
                })
                .border(
                    0.75,
                    if active {
                        c(crate::ui::accent(s)).alpha(0.30)
                    } else if dark {
                        c(0xffffff).alpha(0.06)
                    } else {
                        c(0x000000).alpha(0.045)
                    },
                )
                .hover(if active {
                    c(crate::ui::accent_soft(s))
                } else if dark {
                    c(0xffffff).alpha(0.08)
                } else {
                    c(0x000000).alpha(0.05)
                })
                .child(label(
                    s.tr(label_key),
                    text::SM,
                    if active {
                        weight::MEDIUM
                    } else {
                        weight::REGULAR
                    },
                    if active { ink } else { muted },
                ))
                .child(label(
                    format!("{preset_value}%"),
                    text::XS,
                    weight::REGULAR,
                    if active {
                        crate::ui::accent(s)
                    } else {
                        theme_subtle(s.theme())
                    },
                ))
                .on_press_tx(move |s: &mut State, tx| {
                    s.sidebar_material.grain = preset_value;
                    s.save_sidebar_material();
                    tx.instant();
                }),
        );
    }

    let divider = el()
        .w_full()
        .h(1.)
        .fill(if dark {
            c(0xffffff).alpha(0.07)
        } else {
            c(0x000000).alpha(0.045)
        });

    col()
        .w(width)
        .gap(14.)
        .child(header)
        .child(divider)
        .child(col().w_full().gap(8.).child(slider(s, width)).child(presets))
}
