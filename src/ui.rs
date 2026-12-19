use crate::{
    icons::*,
    model::{State, Theme, WorkspaceMode},
};
use rune::{Color, Cx, El, Family, TextStyle, el, row, text, text_input};

pub fn c(rgb: u32) -> Color {
    Color {
        r: rune::color::srgb_decode(((rgb >> 16) & 255) as f32 / 255.),
        g: rune::color::srgb_decode(((rgb >> 8) & 255) as f32 / 255.),
        b: rune::color::srgb_decode((rgb & 255) as f32 / 255.),
        a: 1.,
    }
}
pub fn font(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
        .family(Family::Named(crate::platform::UI_FONT))
        .lh(size * 1.5)
}
pub fn label(content: impl Into<String>, size: f32, weight: f32, color: u32) -> El {
    text(content).font(font(size, weight)).color(c(color))
}
pub fn theme_ink(t: Theme) -> u32 {
    t.choose(0x202124, 0xe6e6e4)
}
pub(crate) fn editor_scrollbar(theme: Theme) -> rune_kit::ScrollBarStyle {
    let ink = c(theme_ink(theme));
    rune_kit::ScrollBarStyle::native(ink.alpha(0.32), ink.alpha(0.52))
        .inside().always_visible().width(3.).hover_width(5.)
}
pub fn theme_muted(t: Theme) -> u32 {
    t.choose(0x62666e, 0xb3b3af)
}
pub fn theme_subtle(t: Theme) -> u32 {
    t.choose(0x8b8f97, 0xa3a39f)
}
fn rgb(color: Color) -> u32 {
    let byte = |v: f32| (rune::color::srgb_encode(v.clamp(0., 1.)) * 255.).round() as u32;
    (byte(color.r) << 16) | (byte(color.g) << 8) | byte(color.b)
}
pub fn accent(s: &State) -> u32 {
    s.theme().choose(0x24272d, 0xd1d4da)
}
pub fn accent_soft(s: &State) -> u32 {
    // Mix in OKLab to avoid the milky, overbright selection of linear-light alpha.
    let base = c(editor_colors(s.theme()).raised).to_oklab();
    let tint = c(accent(s)).to_oklab();
    rgb(Color::from_oklab(std::array::from_fn(|i| base[i] + (tint[i] - base[i]) * 0.16)))
}
pub fn kit(s: &State) -> rune_kit::Kit {
    rune_kit::Kit::from_palette_focus(rune_kit::PaletteSeed {
        bg: c(editor_colors(s.theme()).raised),
        fg: c(theme_ink(s.theme())),
        accent: c(accent(s)),
    }, rune_kit::PaletteFocus::Accent)
}
#[derive(Clone, Copy)]
pub struct EditorColors {
    pub page: u32,
    pub raised: u32,
    pub inset: u32,
    pub border: u32,
}
// Soft charcoal reading surface; inset blocks and raised controls share neutral grays.
// Keep the page lighter than the native window backdrop without tinting the content.
pub fn editor_colors(t: Theme) -> EditorColors {
    EditorColors {
        page: t.choose(0xffffff, 0x262625),
        raised: t.choose(0xffffff, 0x30302f),
        inset: t.choose(0xf5f6f8, 0x2d2d2c),
        border: t.choose(0xe8e9ed, 0x41413f),
    }
}
pub fn page_surface(s: &State) -> u32 {
    editor_colors(s.theme()).page
}
/// One translucent sheet behind the content keeps text and controls fully opaque.
pub fn content_sheet(s: &State) -> Color {
    c(page_surface(s)).alpha(s.sidebar_material.sheet_opacity(s.system_dark.get()))
}

/// One continuous paper surface behind both columns. Keep the fibres at a
/// fixed scale while the sidebar resizes and the lists scroll independently.
pub fn sidebar_paper(s: &State, w: f32, h: f32) -> Option<El> {
    if s.theme().is_dark() {
        return None;
    }
    const TILE: f32 = 256.;
    let mut paper = el().key("sidebar-paper").absolute(0., 0.).size(w, h)
        .clip_rounded(0.).inert().fill(c(0xfff9ed).alpha(0.42));
    for y in 0..(h / TILE).ceil() as usize {
        for x in 0..(w / TILE).ceil() as usize {
            paper = paper.child(el().absolute(x as f32 * TILE, y as f32 * TILE)
                .size(TILE, TILE).pixels(&s.page_icons.sidebar_paper).opacity(0.20).inert());
        }
    }
    Some(paper)
}

/// Fixed edge tints stay in place when the navigation slides or resizes.
fn window_glow(w: f32, h: f32) -> El {
    let width = w.min(490.);
    let wash = |y: f32, radius: [f32; 2], rgb, alpha: f32| {
        let tint = c(rgb);
        el().absolute(0., 0.).size(width, h).inert()
            .radial_gradient([0., y], radius, [
                (0., tint.alpha(alpha)),
                (0.35, tint.alpha(alpha * 0.62)),
                (0.70, tint.alpha(alpha * 0.19)),
                (1., tint.alpha(0.)),
            ])
    };
    el().key("window-glow").absolute(0., 0.).size(width, h).inert()
        .child(wash(0., [490., 455.], 0xbacffa, 0.125))
        .child(wash(0.73, [420., 480.], 0xfab6c9, 0.09))
}

pub fn nav_dark(s: &State) -> bool {
    s.theme().is_dark()
}
pub fn nav_ink(s: &State) -> u32 {
    s.theme().choose(0x1f2225, 0xf4f4f5)
}
pub fn nav_muted(s: &State) -> u32 {
    s.theme().choose(0x626873, 0xc4c8cf)
}
pub fn nav_subtle(s: &State) -> u32 {
    s.theme().choose(0x7d8490, 0xaeb4bf)
}
pub fn nav_icon(theme: Theme) -> u32 {
    theme.choose(0x191919, 0xd1d4da)
}
pub fn nav_label(s: &State, active: bool) -> u32 {
    if active { nav_ink(s) } else { s.theme().choose(0x383b3d, 0xd1d4da) }
}
pub fn nav_selection(s: &State) -> Color {
    if nav_dark(s) { c(0xffffff).alpha(0.11) } else { c(0x000000).alpha(0.072) }
}
pub fn nav_hover(s: &State) -> Color {
    if nav_dark(s) { c(0xffffff).alpha(0.06) } else { c(0x000000).alpha(0.045) }
}
// Native macOS buttons are 14 pt tall, placed at y=10: all chrome shares y=17.
pub const TRAFFIC_LIGHT_Y: f32 = 10.;
pub const CHROME_CENTER_Y: f32 = TRAFFIC_LIGHT_Y + rune::Chrome::TRAFFIC_LIGHT / 2.;
pub const CHROME_HEIGHT: f32 = CHROME_CENTER_Y * 2.;
pub const WINDOW_INSET: f32 = 8.;
// Controls keep their own padding inside the window.
pub const EDITOR_TOOLBAR_HEIGHT: f32 = 40.;
pub fn window_content_top(s: &State) -> f32 {
    let chrome = s.window_chrome.get();
    if chrome.trailing > 0. { EDITOR_TOOLBAR_HEIGHT.max(chrome.height) } else { WINDOW_INSET }
}
/// Content origin below the window controls. The editor background starts at y = 0.
pub fn editor_content_top(s: &State) -> f32 {
    if s.sidebar_collapsed { EDITOR_TOOLBAR_HEIGHT.max(window_content_top(s)) } else { window_content_top(s) }
}
pub fn chrome_muted(s: &State) -> u32 { nav_muted(s) }
fn window_chrome(s: &State, _w: f32) -> El {
    let width = if s.reader.is_some() || s.sidebar_collapsed || s.pane_widths.stacked { crate::platform::CHROME_LEADING } else { crate::navigation::RAIL_WIDTH };
    el().key("window-chrome").absolute(0., 0.)
        .size(width, CHROME_HEIGHT).window_drag()
}

fn editor_breadcrumbs(s: &State, note: &crate::model::Note, width: f32) -> El {
    use crate::tokens::{control, radius, text, weight};
    let book = s.book_name(&note.notebook);
    let title = if note.title.trim().is_empty() { s.tr("未命名页面") } else { &note.title };
    let muted = nav_muted(s);
    let crumb = |key: &str, name: &str| row().key(key).h(control::BTN_SM_H).px(control::BTN_SM_PX).gap(control::BTN_SM_GAP).center_y()
        .radius(radius::SM).hover(nav_hover(s)).cursor(rune::Cursor::Pointer)
        .role("button").focusable(true).label(name).help(name).keeps_text_selection();
    let space = crumb("breadcrumb-space", book).max_w(width * 0.40)
        .children((width >= 180.).then(|| crate::notebook_icons::space(s.theme()).color(c(muted))))
        .child(label(book, text::BASE, weight::REGULAR, muted).shrink().truncate())
        .on_press_tx(|s: &mut State, tx| {
            if s.sidebar_collapsed { s.toggle_sidebar(); }
            if let Some(i) = s.book_order.iter().position(|book| book == &s.book) {
                tx.scroll_into_view(format!("book-{i}"));
                tx.focus(format!("book-{i}"), false);
            }
            tx.animated();
        });
    let page = crumb("breadcrumb-page", title).shrink()
        .child(label(title, text::BASE, weight::MEDIUM, nav_label(s, false)).shrink().truncate())
        .on_press_tx(|s: &mut State, tx| {
            let id = s.current.clone();
            s.reveal_page(&id, tx);
        });
    row().key("editor-breadcrumbs").size(width, CHROME_HEIGHT).gap(2.).center_y()
        .window_drag().child(space)
        .child(label("/", text::BASE, weight::REGULAR, nav_subtle(s)).inert())
        .child(page)
}

/// Controls and scrollable content share the same full-height editor surface.
pub fn editor_toolbar(s: &State, width: f32) -> El {
    use crate::tokens::{control, radius};
    let muted = nav_muted(s);
    let caption = s.window_chrome.get();
    let controls_width = width - caption.trailing;
    let control_y = CHROME_CENTER_Y - control::ICON_BTN_MD / 2.;
    let mut bar = el().key("editor-toolbar").absolute(0., 0.).size(width, EDITOR_TOOLBAR_HEIGHT);
    if s.sidebar_collapsed || caption.trailing > 0. { bar = bar.window_drag(); }
    if s.sidebar_collapsed {
        bar = bar
            .child(crate::navigation::sidebar_toggle(s).absolute(crate::platform::CHROME_LEADING, control_y))
            .child(crate::navigation::search_button(s).absolute(crate::platform::CHROME_LEADING + 36., control_y));
    }
    if s.book_order.contains(&s.book) {
        let create = el().key("editor-new-page").size(control::ICON_BTN_MD, control::ICON_BTN_MD).radius(radius::SM).center()
            .role("button").label(s.tr("新建页面")).help(s.tr("新建页面 · ⌘N"))
            .focusable(true).cursor(rune::Cursor::Pointer).hover(nav_hover(s))
            .child(crate::icons::ico(&crate::icons::PLUS, control::ICON_MD).color(c(chrome_muted(s))))
            .on_press_tx(|s: &mut State, tx| {
                let book = s.book.clone();
                crate::library_ui::open_new_page(s, &book, None, tx);
            });
        let import = el().key("editor-import-markdown").size(control::ICON_BTN_MD, control::ICON_BTN_MD).radius(radius::SM).center()
            .role("button").label(s.tr("导入文件")).help(s.tr("导入文件"))
            .focusable(true).cursor(rune::Cursor::Pointer).hover(nav_hover(s))
            .child(crate::icons::ico(&crate::icons::FOLDER_OPEN, control::ICON_MD).color(c(muted)))
            .on_press_tx(crate::import::choose_file);
        bar = bar.child(import.absolute(controls_width - 104., control_y));
        bar = bar.child(create.absolute(controls_width - 72., control_y));
    }
    if let Some(note) = s.note() {
        let start = if s.sidebar_collapsed { crate::platform::CHROME_LEADING + 76. } else { 14. };
        let available = controls_width - start - 128.;
        if available >= 88. {
            bar = bar.child(editor_breadcrumbs(s, note, available).absolute(start, 0.));
        }
        let options = match s.mode {
            WorkspaceMode::Document => crate::doc_mode::document_options(s, note),
            WorkspaceMode::Whiteboard => crate::board::options(s),
        };
        bar = bar.child(el().absolute(controls_width - 40., control_y).size(control::ICON_BTN_MD, control::ICON_BTN_MD).center().child(options));
    }
    if s.document_save_failed || s.pending_document_save.is_some() {
        let status = s.tr(if s.document_save_failed { "保存失败" } else { "正在保存…" });
        bar = bar.child(el().key("save-status").absolute(controls_width - 122., control_y)
            .size(12., control::ICON_BTN_MD).center().label(status).help(status)
            .child(el().size(5., 5.).radius(2.5)
                .fill(c(if s.document_save_failed { if nav_dark(s) { 0xffbdb8 } else { 0xa94740 } } else { muted }))));
    }
    bar
}
/// Rune caches tokens by language and source. Colour-only spans preserve glyph advances.
pub(crate) fn code_spans(language: &str, source: &str, dark: bool) -> Vec<rune::Span> {
    let tokens = rune_kit::syntax::highlight(Some(language), source);
    use rune_kit::syntax::{Syntax, SyntaxTheme};
    let theme = if dark {
        SyntaxTheme::neutral(true)
            .with(Syntax::Function, c(0xb9d0ab))
            .with(Syntax::Link, c(0xb9d0ab))
    } else {
        SyntaxTheme::neutral(false)
            .with(Syntax::Function, c(0x526946))
            .with(Syntax::Link, c(0x526946))
            .with(Syntax::Variable, c(0x3d444d))
            .with(Syntax::Comment, c(0x626b66))
    };
    theme.spans(&tokens, 0)
}
pub(crate) fn navigation_selection(t: Theme) -> Color {
    c(theme_ink(t)).alpha(if t.is_dark() {0.10} else {0.065})
}
pub(crate) fn selection_plate(s: &State, key: &str, rect: [f32; 4]) -> El {
    let [x, y, width, height] = rect;
    el().key(key).absolute(x,y).size(width,height).radius(crate::navigation::ROW_RADIUS)
        .fill(nav_selection(s))
        .animated_changes().token_motion(rune::tok::motion::SNAPPY)
        .transition(rune::Transition::none()).inert().a11y_hidden()
}
pub(crate) fn keycap(s: &State, value: &str, compact: bool) -> El {
    use crate::tokens::{control, radius, text, weight};
    let dark = s.theme().is_dark();
    let (fill, border, shadow_alpha) = if dark {
        (c(0xffffff).alpha(0.06), c(0xffffff).alpha(0.10), 0.18)
    } else {
        (c(0xffffff).alpha(0.86), c(0x000000).alpha(0.065), 0.03)
    };
    let ink = s.theme().choose(0x52565e, 0xd4d4d0);
    if compact {
        el().h(20.)
            .min_w(22.)
            .px(5.)
            .radius(radius::XS)
            .center()
            .fill(fill)
            .border(0.75, border)
            .child(label(value, text::XS, weight::MEDIUM, ink))
    } else {
        el().h(control::BTN_SM_H)
            .min_w(26.)
            .px(control::BTN_SM_PX)
            .radius(radius::SM)
            .center()
            .fill(fill)
            .border(0.75, border)
            .shadow(0., 1., c(0x000000).alpha(shadow_alpha))
            .child(label(value, text::SM, weight::MEDIUM, ink))
    }
}

pub(crate) fn segmented_track(s: &State, track: El) -> El {
    let dark = s.theme().is_dark();
    track
        .padding(3.)
        .gap(2.)
        .radius(crate::tokens::radius::MD)
        .continuous_corners()
        .fill(if dark {
            c(0x000000).alpha(0.24)
        } else {
            c(0x161922).alpha(0.042)
        })
        .border(
            0.75,
            if dark {
                c(0xffffff).alpha(0.07)
            } else {
                c(0x14171f).alpha(0.065)
            },
        )
        .box_shadow(rune::Shadow {
            x: 0.,
            y: 1.,
            blur: 2.5,
            spread: 0.,
            color: c(0x000000).alpha(if dark { 0.28 } else { 0.045 }),
            inset: true,
        })
}

pub(crate) fn segmented_item(s: &State, item: El, selected: bool) -> El {
    let dark = s.theme().is_dark();
    let colors = editor_colors(s.theme());
    let ink = theme_ink(s.theme());
    let base = item.radius(crate::tokens::radius::SM).continuous_corners();
    if selected {
        base.fill(if dark {
            c(0x3a3c42).alpha(0.95)
        } else {
            c(colors.raised)
        })
        .gradient(
            c(0xffffff).alpha(if dark { 0.08 } else { 0.65 }),
            c(0x000000).alpha(if dark { 0.06 } else { 0.015 }),
        )
        .border_gradient(
            0.75,
            if dark {
                c(0xffffff).alpha(0.16)
            } else {
                c(0x14171f).alpha(0.06)
            },
            if dark {
                c(0xffffff).alpha(0.06)
            } else {
                c(0x14171f).alpha(0.12)
            },
        )
        .box_shadow(rune::Shadow {
            x: 0.,
            y: 1.,
            blur: 0.5,
            spread: 0.,
            color: c(0xffffff).alpha(if dark { 0.12 } else { 0.90 }),
            inset: true,
        })
        .box_shadow(rune::Shadow {
            x: 0.,
            y: 1.,
            blur: 2.,
            spread: 0.,
            color: c(0x000000).alpha(if dark { 0.34 } else { 0.065 }),
            inset: false,
        })
        .box_shadow(rune::Shadow {
            x: 0.,
            y: 3.,
            blur: 8.,
            spread: -1.,
            color: c(0x000000).alpha(if dark { 0.28 } else { 0.085 }),
            inset: false,
        })
    } else {
        base.fill(rune::Color::TRANSPARENT)
            .hover(c(ink).alpha(if dark { 0.065 } else { 0.045 }))
    }
}

/// Shader grain sits behind controls and stays fixed in device-pixel space.
pub fn material_grain(_s: &State, key: &str, w: f32, h: f32) -> El {
    // A saved grain effect needs the GPU. Let Windows present the editable CPU frame first.
    #[cfg(target_os = "windows")]
    let grain_ready = _s.gpu_presented;
    #[cfg(not(target_os = "windows"))]
    let grain_ready = true;
    if _s.sidebar_material.grain == 0 || !grain_ready {
        return el().key(key).absolute(0., 0.).size(0., 0.).inert();
    }
    el().key(key)
        .absolute(0., 0.)
        .size(w, h)
        .effect(crate::material::GRAIN)
        .mark(crate::material::GRAIN)
        .inert()
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    s.formulas.begin_frame();
    let [w, h] = cx.layout_size("window").unwrap_or([1420., 1046.]);
    s.display_scale.set(cx.env().scale);
    s.system_dark.set(cx.system_dark());
    s.window_chrome.set(cx.chrome_insets());
    cx.caption_color(c(nav_ink(s)));
    cx.focus_ring(2., 1., c(accent(s)));
    let scale = 1.;
    s.ui_scale.set(scale);
    let content = match (&s.reader, s.settings) {
        (Some(reader), _) => reader.view(s, w, h),
        (_, Some(page)) => crate::settings::view(s, page, w, h),
        _ => workspace(s, cx, w, h),
    };
    let mut app = el().key("window-content").size(w, h);
    if !s.theme().is_dark() {
        app = app.child(window_glow(w, h));
    }
    app = app.child(material_grain(s, "window-material-grain", w, h))
        .child(el().key("workspace-frame").absolute(0., 0.).size(w, h).child(content))
        .child(window_chrome(s, w));
    if let Some(ghost) = crate::page_tree::render_nav_drag_ghost(s, w, h, theme_ink(s.theme()), theme_muted(s.theme())) {
        app = app.child(ghost);
    }
    if let Some(message) = &s.message {
        use crate::tokens::{control, radius, text, weight};
        let width = (w - 40.).min(520.);
        app = app.child(crate::overlays::surface(s,
            row().key("message").role("alert").label(message)
                .pin(Some((w - width) / 2.), None, None, Some(24.))
                .w(width).min_h(48.).padding(12.).gap(10.).center_y()
                .child(label(message, text::BASE, weight::REGULAR, theme_ink(s.theme())).grow(1.).min_w(0.).wrap())
                .child(el().key("message-close").size(control::ICON_BTN_SM, control::ICON_BTN_SM).radius(control::ICON_BTN_SM / 2.).center()
                    .role("button").label(s.tr("关闭")).focusable(true).cursor(rune::Cursor::Pointer)
                    .hover(c(theme_muted(s.theme())).alpha(0.10)).press(c(theme_muted(s.theme())).alpha(0.16))
                    .child(ico(kit(s).glyph.close, control::ICON_SM).color(c(theme_muted(s.theme()))))
                    .on_press_tx(|s: &mut State, tx| { s.message = None; tx.animated(); })), radius::XL));
    }
    if s.doc_options_open && s.settings.is_none() {
        let popover = crate::doc_mode::options_popover(s, w, h);
        if let Some(popover) = popover {
            app = app.child(popover);
        }
    }
    if s.page_menu.is_some() && s.settings.is_none() {
        if let Some(popover) = crate::navigation::page_menu_popover(s, w, h) {
            app = app.child(popover);
        }
    }
    for overlay in crate::library_ui::layers(s, w, h) { app = app.child(overlay); }
    if let Some(notice) = crate::update::policy_notice(s, w, h) { app = app.child(notice); }
    let mut window = el().key("window").w_full().h_full().child(app);
    if s.reader.is_none() {
        window = window.on_paste_content(crate::doc_editor::on_paste);
    }
    if s.settings.is_none() {
        window = window.on_drop_files(crate::import::drop_pages).accepts_files(crate::import::is_page_file);
    }
    crate::platform::backdrop(s, window)
}
fn workspace(s: &State, cx: &mut Cx<State>, w: f32, h: f32) -> El {
    if s.mode == WorkspaceMode::Document {
        return crate::doc_mode::view(s, cx, w, h);
    }
    let nav_width = crate::panes::visible_navigation_width(s, w);
    crate::panes::workspace_shell(s, crate::board::view(s, w - nav_width, h - editor_content_top(s)), w, h, crate::panes::Boundary::Notes)
}

pub(crate) fn rename_input(s: &State) -> El {
    use crate::tokens::{radius, text, weight};
    let field = text_input(&s.name_input, font(text::BASE, weight::MEDIUM).lh(20.))
        .key("rename-field")
        .label(s.tr("名称"))
        .single_line()
        .min_w(0.)
        .grow(1.)
        .h(20.)
        .color(c(theme_ink(s.theme())))
        .caret(
            c(crate::ui::accent(s)),
            c(crate::ui::accent_soft(s)),
        )
        .on_edit(|s: &mut State| &mut s.name_input)
        .on_input_key(|s: &mut State, e, tx| {
            if s.name_input.is_composing() || !matches!(e.key, rune::Key::Escape | rune::Key::Enter)
            {
                return false;
            }
            let target = s.renaming.clone();
            s.end_rename(e.key == rune::Key::Enter);
            if let Some(target) = target {
                tx.focus(target.row_key(), false);
            }
            true
        });
    row()
        .min_w(0.)
        .grow(1.)
        .h(crate::navigation::PAGE_ROW_HEIGHT)
        .px(8.)
        .gap(6.)
        .center_y()
        .radius(radius::SM)
        .fill(c(editor_colors(s.theme()).raised).alpha(0.95))
        .border(1.5, c(crate::ui::accent(s)).alpha(0.72))
        .shadow(1., 6., c(crate::ui::accent(s)).alpha(0.10))
        .child(field)
        .child(keycap(s, "↵", true))
}
