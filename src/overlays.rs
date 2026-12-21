//! Shared surfaces and lifecycle motion for Echo-owned overlays.
use crate::{
    icons::ico,
    model::State,
    tokens::{control, radius, text, weight},
    ui::{accent, accent_soft, c, editor_colors, font, label, theme_ink, theme_muted, theme_subtle},
};
use rune::{Cursor, El, Icon, Shadow, Spring, SpringPair, Transition, Tx, col, el, row};

pub fn fade_transition() -> Transition {
    Transition::opacity()
        .springs(SpringPair::new(Spring::new(0.20, 0.), Spring::new(0.13, 0.)))
}

pub fn transition(distance: f32) -> Transition {
    fade_transition().combined(Transition::offset(0., distance))
}

/// A single moving surface for command palettes and top banners.
/// Clean solid raised fill, hairline border, and a single restrained shadow—no heavy multi-layer haze.
pub fn surface(s: &State, content: El, radius: f32) -> El {
    let dark = s.theme().is_dark();
    let border = if dark {
        c(0xffffff).alpha(0.10)
    } else {
        c(0x1f2329).alpha(0.09)
    };
    content
        .radius(radius)
        .continuous_corners()
        .fill(c(editor_colors(s.theme()).raised))
        .border(1., border)
        .box_shadow(Shadow {
            x: 0.,
            y: 4.,
            blur: 14.,
            spread: -2.,
            color: c(0x000000).alpha(if dark { 0.28 } else { 0.07 }),
            inset: false,
        })
        .motion(Spring::NONE)
        .instant_changes()
        .transition(transition(6.))
}

/// Unified surface for all lightweight popovers, dropdown menus, inspectors, and floating toolbars.
/// Uses a crisp hairline border and minimal grounded elevation instead of heavy floating shadows.
pub fn popover_surface(s: &State, content: El, radius: f32) -> El {
    let dark = s.theme().is_dark();
    let border = if dark {
        c(0xffffff).alpha(0.10)
    } else {
        c(0x1f2329).alpha(0.09)
    };
    content
        .radius(radius)
        .continuous_corners()
        .fill(c(editor_colors(s.theme()).raised))
        .border(1., border)
        .box_shadow(Shadow {
            x: 0.,
            y: 2.,
            blur: 8.,
            spread: -1.,
            color: c(0x000000).alpha(if dark { 0.22 } else { 0.05 }),
            inset: false,
        })
        .motion(Spring::NONE)
        .instant_changes()
        .transition(transition(4.))
}

pub fn menu_divider(s: &State) -> El {
    let dark = s.theme().is_dark();
    let ink = theme_ink(s.theme());
    el().w_full()
        .px(6.)
        .py(2.)
        .inert()
        .child(
            el().w_full()
                .h(1.)
                .fill(c(ink).alpha(if dark { 0.085 } else { 0.068 })),
        )
}

pub fn menu_section_label(s: &State, text_content: &str) -> El {
    label(text_content, text::XS, weight::MEDIUM, theme_subtle(s.theme())).px(control::MENU_ITEM_PX)
}

fn style_menu_row(s: &State, item: El, enabled: bool, danger: bool) -> El {
    let dark = s.theme().is_dark();
    if enabled {
        let hover_fill = if danger {
            if dark {
                c(0xf27a74).alpha(0.14)
            } else {
                c(0xd9433d).alpha(0.085)
            }
        } else if dark {
            c(0xffffff).alpha(0.08)
        } else {
            c(0x161922).alpha(0.05)
        };
        let press_fill = if danger {
            if dark {
                c(0xf27a74).alpha(0.22)
            } else {
                c(0xd9433d).alpha(0.14)
            }
        } else {
            c(accent_soft(s))
        };
        item.hover(hover_fill)
            .press(press_fill)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .focus_ring(2., 0., c(accent(s)))
    } else {
        item.opacity(0.36).disabled(true).cursor(Cursor::Default)
    }
}

pub fn menu_item(
    s: &State,
    key: impl Into<String>,
    title: impl Into<String>,
    icon_ref: &'static Icon,
    enabled: bool,
    danger: bool,
) -> El {
    let ink = theme_ink(s.theme());
    let muted = theme_muted(s.theme());
    let title = title.into();
    let text_color = if danger {
        s.theme().choose(0xc23b36, 0xf27a74)
    } else {
        ink
    };
    let icon_color = if danger {
        c(text_color).alpha(0.92)
    } else {
        c(muted)
    };
    let item = row()
        .key(key.into())
        .w_full()
        .h(control::MENU_ITEM_H)
        .px(control::MENU_ITEM_PX)
        .gap(control::MENU_ITEM_GAP)
        .radius(radius::SM)
        .continuous_corners()
        .center_y()
        .role("menuitem")
        .label(title.clone())
        .child(ico(icon_ref, control::MENU_ITEM_ICON).color(icon_color))
        .child(label(title, text::BASE, weight::REGULAR, text_color).min_w(0.).grow(1.).truncate());
    style_menu_row(s, item, enabled, danger)
}

pub fn menu_text_item(s: &State, key: impl Into<String>, title: impl Into<String>) -> El {
    let title = title.into();
    let item = row()
        .key(key.into())
        .w_full()
        .h(control::MENU_ITEM_H)
        .px(control::MENU_ITEM_PX)
        .radius(radius::SM)
        .continuous_corners()
        .center_y()
        .role("menuitem")
        .label(title.clone())
        .child(label(title, text::BASE, weight::REGULAR, theme_ink(s.theme())).min_w(0.).grow(1.).truncate());
    style_menu_row(s, item, true, false)
}

pub const DIALOG_PADDING: f32 = 24.;
pub const DIALOG_WIDTH: f32 = 460.;

pub fn dialog_surface(s: &State, content: El) -> El {
    let dark = s.theme().is_dark();
    content
        .radius(radius::DIALOG)
        .continuous_corners()
        .fill(c(editor_colors(s.theme()).raised))
        .border(1., c(theme_ink(s.theme())).alpha(if dark { 0.12 } else { 0.085 }))
        .box_shadow(Shadow {
            x: 0.,
            y: 6.,
            blur: 20.,
            spread: -2.,
            color: c(0x000000).alpha(if dark { 0.32 } else { 0.09 }),
            inset: false,
        })
        .motion(Spring::NONE)
        .instant_changes()
        .transition(transition(6.))
}

pub fn close_button(s: &State, key: &str, close: fn(&mut State, &mut Tx)) -> El {
    let ink = c(theme_muted(s.theme()));
    el().key(key).size(control::ICON_BTN_MD, control::ICON_BTN_MD).radius(control::ICON_BTN_MD / 2.).center().focusable(true)
        .role("button").label(s.tr("关闭")).help(s.tr("关闭")).cursor(rune::Cursor::Pointer)
        .hover(ink.alpha(0.10)).press(ink.alpha(0.16))
        .focus_ring(2., 2., c(crate::ui::accent(s)))
        .child(ico(crate::ui::kit(s).glyph.close, control::ICON_MD).color(ink)).on_press_tx(close)
}

pub fn button(s: &State, key: &str, title: &str, primary: bool, danger: bool) -> El {
    let theme = s.theme();
    let fill = if danger { theme.choose(0xb03935, 0x762e2d) }
        else if primary { theme_ink(theme) } else { editor_colors(theme).inset };
    let ink = if danger { 0xffffff } else if primary { editor_colors(theme).page } else { theme_ink(theme) };
    el().key(key).h(control::BTN_LG_H).min_w(control::BTN_LG_MIN_W).px(control::BTN_LG_PX).radius(radius::LG).center()
        .focusable(true).role("button").label(title).cursor(rune::Cursor::Pointer)
        .fill(c(fill)).hover(c(fill).mix(c(ink), 0.07)).press(c(fill).mix(c(ink), 0.12))
        .press_scale(0.98).focus_ring(2., 2., c(crate::ui::accent(s)))
        .child(label(title, text::BASE, weight::MEDIUM, ink))
}

pub fn dialog(s: &State, window: [f32; 2], key: &str, title: &str,
    body: El, close: fn(&mut State, &mut Tx)) -> Vec<El> {
    let [w, h] = window;
    let panel = dialog_surface(s, col().key(format!("{key}-dialog"))
        .role("dialog").label(title).w_full().max_w(DIALOG_WIDTH)
        .padding(DIALOG_PADDING).gap(20.)
        .child(row().w_full().gap(16.).center_y()
            .child(rune::text(title).font(font(text::XL, weight::SEMIBOLD).lh(28.)).color(c(theme_ink(s.theme()))).grow(1.).min_w(0.).wrap())
            .child(close_button(s, &format!("{key}-close"), close)))
        .child(body)).modal_tx(true, close);
    vec![
        el().key(format!("{key}-scrim")).absolute(0., 0.).size(w, h)
            .fill(c(0x15151a).alpha(if s.theme().is_dark() { 0.44 } else { 0.22 }))
            .transition(Transition::opacity().springs(SpringPair::new(Spring::new(0.20, 0.), Spring::new(0.13, 0.))))
            .inert().a11y_hidden(),
        el().key(format!("{key}-layer")).absolute(0., 0.).size(w, h).padding(16.).center()
            .transition(Transition::identity()).child(panel),
    ]
}
