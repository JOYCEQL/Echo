use crate::{
    doc_core::{DocBlock, DocBlockKind, DocDocument, PageWidth},
    icons::*,
    model::{Note, State},
    tokens::{control, radius, text, weight},
    ui::{c, label},
    doc_style::{self, ink as theme_ink, muted as theme_muted},
};
use rune::{Cursor, Cx, El, FileDialogOptions, Key, ScrollSpec, Spring, SpringPair, Transition, col, el, row};

pub const HEADER: f32 = 0.;
pub const OUTLINE_WIDTH: f32 = 228.;

pub fn view(s: &State, _cx: &mut Cx<State>, w: f32, h: f32) -> El {
    let primary_w = crate::panes::primary_editor_width(s, w);
    crate::panes::workspace_shell(
        s,
        editor_pane(s, primary_w, h - crate::ui::editor_content_top(s)),
        w,
        h,
        crate::panes::Boundary::Documents,
    )
}

fn editor_pane(s: &State, width: f32, height: f32) -> El {
    let Some(note) = s.note() else {
        return col()
            .key("document-pane")
            .size(width, height)
            .clip_rounded(0.)
            .child(
                col()
                    .w_full()
                    .grow(1.)
                    .center()
                    .gap(8.)
                    .child(ico(&FILE_TEXT, 28.).color(c(s.theme().choose(0xc5ccd8, 0x9297a3))))
                    .child(label(
                        s.tr("暂无打开的文档"),
                        text::LG,
                        weight::MEDIUM,
                        s.theme().choose(0x646a73, 0xb3b6bf),
                    ))
                    .child(label(
                        s.tr("在左侧选择一篇文档，或按 ⌘N 新建文档"),
                        text::BASE,
                        weight::REGULAR,
                        s.theme().choose(0x8f959e, 0x9297a3),
                    )),
            );
    };

    let doc = &s.editor.active.core.doc;
    let open = s.document_outline_visible();
    let hovered = s.editor.active.outline_hover;
    let headings = doc.headings();
    let has_headings = !headings.is_empty();
    let header_top = doc_style::PAGE_TOP_INSET
        + (crate::ui::EDITOR_TOOLBAR_HEIGHT - crate::ui::editor_content_top(s)).max(0.);
    let spring = Spring::new(0.26, 0.);
    // Keep the writing column 100% centered and unobstructed: the Notion/Feishu-style
    // right-edge outline stays whisper-quiet on the far right and expands on hover.
    let editor = crate::doc_editor::render_editor(
        s,
        note,
        width,
        width,
        0.,
        0.,
        height - HEADER,
    );
    let mut pane = col()
        .key("document-pane")
        .size(width, height)
        .clip_rounded(0.)
        .motion(spring)
        .child(editor);
    if has_headings {
        let active_id = active_heading_id(doc, s.editor.active.core.sel.head.block);
        let expanded = open || hovered;
        let toolbar_y = (crate::ui::EDITOR_TOOLBAR_HEIGHT - crate::ui::editor_content_top(s)).max(0.);
        // Leave 6 pt on the far right so the 3 pt scrollbar track remains unobstructed while
        // the paper-toned panel blends flush to the window edge with zero visible gap.
        const SCROLL_GUTTER: f32 = 6.;
        const TICKS_RIGHT_MARGIN: f32 = 16.;
        let panel_w = if s.split.is_some() {
            (width * 0.44).clamp(176., 212.).min((width - 24.).max(148.))
        } else {
            (width - 24.).min(OUTLINE_WIDTH).max(176.)
        };
        let panel_h = (height - toolbar_y).max(120.);
        let ticks_count = headings.len().min(14);
        let ticks_h = ((ticks_count as f32 * 10. - 8.).max(16.) + 24.).min(panel_h);
        let ticks_top = header_top + 10.;

        let (dock_x, dock_y, dock_w, dock_h) = if expanded {
            ((width - SCROLL_GUTTER - panel_w).max(0.), toolbar_y, panel_w, panel_h)
        } else {
            ((width - TICKS_RIGHT_MARGIN - 32.).max(8.), ticks_top, 32., ticks_h)
        };

        let hover_spring = Spring::new(0.22, 0.);
        let mut dock = el()
            .key("doc-outline-dock")
            .absolute(dock_x, dock_y)
            .size(dock_w, dock_h)
            .on_hover_change(|s: &mut State, on, tx| {
                if s.editor.active.outline_hover != on {
                    s.editor.active.outline_hover = on;
                    tx.animated();
                }
            });

        if expanded {
            let fade = Transition::opacity()
                .springs(SpringPair::new(hover_spring, hover_spring));
            dock = dock.child(
                outline_rail(
                    s,
                    &headings,
                    active_id,
                    panel_w,
                    panel_h,
                )
                .transition(fade),
            );
            let toggle_help = s.tr(if open { "隐藏目录大纲" } else { "显示目录大纲" });
            let hover_fill = if s.theme().is_dark() {
                c(0xffffff).alpha(0.06)
            } else {
                c(0x000000).alpha(0.045)
            };
            dock = dock.child(
                el().key("doc-outline-toggle")
                    .absolute(panel_w - 36., 18.)
                    .size(24., 24.)
                    .radius(radius::SM)
                    .center()
                    .hover(hover_fill)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .focusable(true)
                    .label(toggle_help)
                    .help(toggle_help)
                    .expanded(open)
                    .keeps_text_selection()
                    .press_scale(0.94)
                    .motion(hover_spring)
                    .focus_ring(2., 2., c(crate::ui::accent(s)))
                    .child(
                        ico(&CHEVRONS_LEFT, 14.)
                            .rotate(std::f32::consts::PI)
                            .color(c(if open { theme_ink(s.theme()) } else { doc_style::subtle(s.theme()) }))
                            .opacity(if open { 0.70 } else { 0.50 }),
                    )
                    .on_press_tx(move |s: &mut State, tx| {
                        if open {
                            s.editor.active.outline_hover = false;
                        }
                        s.toggle_document_outline();
                        tx.animated();
                    }),
            );
        } else {
            dock = dock.child(
                outline_ticks_toggle(
                    s,
                    "doc-outline-toggle",
                    &headings,
                    active_id,
                    true,
                    ticks_h,
                )
                .on_press_tx(|s: &mut State, tx| {
                    s.toggle_document_outline();
                    tx.animated();
                }),
            );
        }
        pane = pane.child(dock);
    }
    if let Some(bar) = crate::doc_find::render_bar(s, width) {
        pane = pane.child(bar);
    }
    pane
}

/// Notion / Feishu style right-edge outline ticks: completely borderless and whisper-quiet
/// at rest, right-aligned by heading depth.
pub(crate) fn outline_ticks_toggle(
    s: &State,
    key: &'static str,
    headings: &[(u64, u8, String)],
    active_id: Option<u64>,
    is_active_pane: bool,
    height: f32,
) -> El {
    let dark = s.theme().is_dark();
    let ink = theme_ink(s.theme());
    let help = s.tr("显示目录大纲");
    let min_level = headings.iter().map(|(_, lvl, _)| *lvl).min().unwrap_or(1);
    let mut ticks = col().w_full().gap(8.).items_end().justify_center();
    for (bid, lvl, _) in headings.iter().take(14) {
        let depth = lvl.saturating_sub(min_level).min(2);
        let tick_w = match depth {
            0 => 16.,
            1 => 11.,
            _ => 7.,
        };
        let is_cur = is_active_pane && active_id == Some(*bid);
        let alpha = if is_cur {
            if dark { 0.68 } else { 0.58 }
        } else if is_active_pane {
            if dark { 0.22 } else { 0.16 }
        } else if dark {
            0.16
        } else {
            0.12
        };
        ticks = ticks.child(
            el().size(tick_w, 2.)
                .radius(1.)
                .fill(c(ink).alpha(alpha))
                .inert(),
        );
    }

    el().key(key)
        .size(32., height)
        .pr(2.)
        .py(10.)
        .cursor(Cursor::Pointer)
        .role("button")
        .focusable(true)
        .label(help)
        .help(help)
        .expanded(false)
        .keeps_text_selection()
        .child(ticks)
}

pub(crate) fn header_icon_btn(
    s: &State,
    key: &'static str,
    icon_ref: &'static rune::Icon,
    help: &'static str,
    active: bool,
) -> El {
    let dark = s.theme().is_dark();
    let ink = theme_ink(s.theme());
    let muted = theme_muted(s.theme());
    let active_fill = if dark {
        c(0xffffff).alpha(0.09)
    } else {
        c(0x000000).alpha(0.06)
    };
    let icon_color = if active { ink } else { muted };
    el().key(key)
        .size(control::ICON_BTN_MD, control::ICON_BTN_MD)
        .radius(radius::SM)
        .center()
        .fill(if active {
            active_fill
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_group()
        .hover(crate::ui::nav_hover(s))
        .cursor(Cursor::Pointer)
        .role("button")
        .focusable(true)
        .label(help)
        .help(help)
        .focus_ring(2., 2., c(crate::ui::accent(s)))
        .child(ico(icon_ref, control::ICON_MD).color(c(icon_color)).group_color(c(ink)))
}

pub fn close_document_options(s: &mut State, tx: &mut rune::Tx) {
    s.doc_options_open = false;
    tx.focus("doc-more", false);
    tx.animated();
}

pub(crate) fn document_options(s: &State, _note: &Note) -> El {
    let open = s.doc_options_open;
    row().gap(4.).center_y().child(
        header_icon_btn(s, "doc-more", &MORE_HORIZONTAL, s.tr("文档选项"), open)
            .expanded(open)
            .on_layout_tx(|s: &mut State, r, tx| {
                s.doc_options_anchor = r;
                tx.live_only();
            })
            .on_press_tx(|s: &mut State, tx| {
                s.doc_options_open = !s.doc_options_open;
                if s.doc_options_open {
                    s.page_menu = None;
                    s.editor.active.popover = None;
                    s.editor.active.slash = None;
                    tx.focus(width_key(s.editor.active.core.doc.page_width), false);
                }
                tx.animated();
            }),
    )
}

fn width_key(pw: PageWidth) -> &'static str {
    match pw {
        PageWidth::Standard => "doc-width-standard",
        PageWidth::Wide => "doc-width-wide",
        PageWidth::Full => "doc-width-full",
    }
}

fn set_page_width(s: &mut State, pw: PageWidth, tx: &mut rune::Tx) {
    if s.editor.active.core.doc.page_width != pw {
        s.editor.active.core.doc.page_width = pw;
        s.editor.active.core.dirty = true;
        crate::doc_editor::sync_to_state(s);
    }
    tx.instant();
}

fn width_glyph(s: &State, pw: PageWidth, active: bool) -> El {
    let dark = s.theme().is_dark();
    let muted = theme_muted(s.theme());
    let ui_accent = crate::ui::accent(s);
    let (frame_color, line_color) = if active {
        (
            c(ui_accent).alpha(if dark { 0.55 } else { 0.42 }),
            c(ui_accent),
        )
    } else {
        (
            c(muted).alpha(if dark { 0.34 } else { 0.28 }),
            c(muted).alpha(0.78),
        )
    };
    let content_w: f32 = match pw {
        PageWidth::Standard => 10.,
        PageWidth::Wide => 15.,
        PageWidth::Full => 19.,
    };
    let last_w = (content_w * 0.70).round();
    el().size(24., 15.)
        .radius(3.)
        .border(0.9, frame_color)
        .center()
        .inert()
        .child(
            col()
                .w(content_w)
                .gap(1.8)
                .child(el().w_full().h(1.5).radius(0.75).fill(line_color))
                .child(el().w_full().h(1.5).radius(0.75).fill(line_color))
                .child(el().w(last_w).h(1.5).radius(0.75).fill(line_color)),
        )
}

pub(crate) fn options_popover(s: &State, w: f32, h: f32) -> Option<El> {
    let note = s.note()?;
    const PANEL_W: f32 = 244.;
    let muted = theme_muted(s.theme());
    let cur_width = s.editor.active.core.doc.page_width;
    let cur_id = note.id.clone();
    let cur_book = note.notebook.clone();
    let ancestors = s.note_breadcrumbs(&cur_id);

    let widths = [
        (PageWidth::Standard, "标准", "标准宽度"),
        (PageWidth::Wide, "宽屏", "宽屏"),
        (PageWidth::Full, "全宽", "全宽"),
    ];
    let mut width_picker = row().key("doc-width-picker").w_full().gap(6.)
        .role("radiogroup")
        .label(s.tr("页面宽度"));
    let ui_accent = crate::ui::accent(s);
    let ui_soft = crate::ui::accent_soft(s);
    for (idx, (pw, short_title, full_title)) in widths.into_iter().enumerate() {
        let selected = cur_width == pw;
        let seg = col()
            .key(width_key(pw))
            .radius(radius::SM)
            .fill(if selected { c(ui_soft) } else { rune::Color::TRANSPARENT })
            .border(1., c(if selected { ui_accent } else { doc_style::colors(s.theme()).border }))
            .hover(crate::ui::nav_hover(s))
            .grow(1.)
            .min_w(0.)
            .py(6.)
            .px(4.)
            .gap(4.)
            .items_center()
            .cursor(Cursor::Pointer)
            .role("radio")
            .checked(selected)
            .label(s.tr(full_title))
            .focusable(true)
            .focus_ring(2., 0., c(ui_accent))
            .on_press_tx(move |s: &mut State, tx| set_page_width(s, pw, tx))
            .on_key(move |s: &mut State, e, tx| {
                let next = match e.key {
                    Key::Left => Some((idx + 2) % 3),
                    Key::Right => Some((idx + 1) % 3),
                    _ => None,
                };
                let Some(next) = next else { return false };
                let target = [PageWidth::Standard, PageWidth::Wide, PageWidth::Full][next];
                set_page_width(s, target, tx);
                tx.focus(width_key(target), false);
                true
            })
            .child(width_glyph(s, pw, selected))
            .child(label(
                s.tr(short_title),
                text::SM,
                if selected { weight::MEDIUM } else { weight::REGULAR },
                if selected { ui_accent } else { muted },
            ));
        width_picker = width_picker.child(seg);
    }

    let id_for_new = cur_id.clone();
    let book_for_new = cur_book.clone();
    let new_item = crate::overlays::menu_item(
        s,
        "doc-opt-new",
        s.tr("新建子页面"),
        &PLUS,
        true,
        false,
    )
    .on_press_tx(move |s: &mut State, tx| {
        s.doc_options_open = false;
        crate::navigation::new_page(s, &book_for_new, Some(id_for_new.clone()), tx);
        tx.blur();
    });

    let export_item = crate::overlays::menu_item(
        s,
        "doc-opt-export",
        s.tr("导出 Markdown"),
        &DOWNLOAD,
        true,
        false,
    )
    .on_press_tx(|s: &mut State, tx| {
        s.doc_options_open = false;
        let Some(note) = s.note() else { return };
        let options = FileDialogOptions {
            title: s.tr("导出 Markdown").into(),
            file_name: Some(format!("{}.md", note.title)),
            ..Default::default()
        }
        .filter("Markdown", &["md"]);
        tx.save_file(options, |s: &mut State, result, _| match result {
            Ok(Some(path)) => s.export_markdown(&path),
            Err(err) => {
                s.message = Some(format!("{}: {err}", s.tr("无法导出 Markdown")));
            }
            _ => {}
        });
        tx.animated();
    });

    let export_pdf_item = crate::overlays::menu_item(
        s,
        "doc-opt-export-pdf",
        s.tr("导出 PDF"),
        &DOWNLOAD,
        true,
        false,
    )
    .on_press_tx(|s: &mut State, tx| {
        s.doc_options_open = false;
        let Some(note) = s.note() else { return };
        let options = FileDialogOptions {
            title: s.tr("导出 PDF").into(),
            file_name: Some(format!("{}.pdf", note.title)),
            ..Default::default()
        }
        .filter("PDF", &["pdf"]);
        tx.save_file(options, |s: &mut State, result, _| match result {
            Ok(Some(path)) => s.export_pdf(&path),
            Err(err) => {
                s.message = Some(format!("{}: {err}", s.tr("无法导出 PDF")));
            }
            _ => {}
        });
        tx.animated();
    });

    let anchor = s.doc_options_anchor;
    let x = (anchor[0] + anchor[2] - PANEL_W).clamp(8., (w - PANEL_W - 8.).max(8.));
    let y = (anchor[1] + anchor[3] + 6.).clamp(crate::ui::WINDOW_INSET + 4., (h - 200.).max(8.));

    let mut body = col()
        .key("doc-options-popover")
        .absolute(x, y)
        .w(PANEL_W)
        .padding(control::MENU_PADDING)
        .gap(3.)
        .role("menu")
        .label(s.tr("文档选项"))
        .focus_group()
        .child(
            col()
                .w_full()
                .px(1.)
                .pt(2.)
                .pb(2.)
                .gap(5.)
                .child(crate::overlays::menu_section_label(s, s.tr("页面宽度")))
                .child(width_picker),
        )
        .child(crate::overlays::menu_divider(s))
        .child(col().w_full().gap(control::MENU_GAP).child(new_item).child(export_item).child(export_pdf_item));

    if ancestors.len() > 1 {
        let mut parent_rows = col().w_full().gap(2.);
        for (ancestor_id, title) in ancestors.iter().take(ancestors.len() - 1) {
            let target_id = ancestor_id.clone();
            parent_rows = parent_rows.child(
                crate::overlays::menu_item(
                    s,
                    format!("doc-opt-ancestor-{ancestor_id}"),
                    title.clone(),
                    &CORNER_UP_LEFT,
                    true,
                    false,
                )
                .on_press_tx(move |s: &mut State, tx| {
                    s.doc_options_open = false;
                    s.select_note(&target_id);
                    tx.instant();
                }),
            );
        }
        body = body
            .child(crate::overlays::menu_divider(s))
            .child(
                col()
                    .w_full()
                    .gap(3.)
                    .child(crate::overlays::menu_section_label(s, s.tr("上级页面")))
                    .child(parent_rows),
            );
    }

    let panel = doc_style::popover(s, body).modal_tx(true, close_document_options);
    Some(
        el().key("doc-options-layer")
            .transition(Transition::identity())
            .absolute(0., 0.)
            .size(w, h)
            .child(
                el().key("doc-options-dismiss")
                    .absolute(0., 0.)
                    .size(w, h)
                    .on_press_tx(close_document_options),
            )
            .child(panel),
    )
}

fn active_heading_id(doc: &DocDocument, target_block: u64) -> Option<u64> {
    fn walk(list: &[DocBlock], target: u64, last: &mut Option<u64>) -> bool {
        for b in list {
            if matches!(b.kind, DocBlockKind::Heading { .. }) {
                *last = Some(b.id);
            }
            if b.id == target {
                return true;
            }
            if walk(&b.children, target, last) {
                return true;
            }
        }
        false
    }
    let mut last = None;
    if walk(&doc.blocks, target_block, &mut last) {
        last
    } else {
        None
    }
}

/// Full-height, borderless, shadow-free right-docked outline panel (Feishu Docs style):
/// connects seamlessly into the top toolbar rule with a single 1px left hairline divider.
fn outline_rail(
    s: &State,
    headings: &[(u64, u8, String)],
    active_id: Option<u64>,
    width: f32,
    height: f32,
) -> El {
    let dark = s.theme().is_dark();
    let theme = s.theme();
    let ink = theme_ink(theme);
    let muted = theme_muted(theme);
    let subtle = doc_style::subtle(theme);
    let theme_accent = crate::ui::accent(s);
    let min_level = headings.iter().map(|(_, lvl, _)| *lvl).min().unwrap_or(1);

    let active_fill = if dark {
        c(0xffffff).alpha(0.075)
    } else {
        c(0x000000).alpha(0.048)
    };
    let hover_fill = if dark {
        c(0xffffff).alpha(0.045)
    } else {
        c(0x000000).alpha(0.03)
    };
    let left_rule = c(doc_style::colors(theme).border).alpha(if dark { 0.65 } else { 0.72 });

    let mut items = col().w_full().gap(2.);
    for (idx, (block_id, level, text)) in headings.iter().enumerate() {
        let depth = level.saturating_sub(min_level).min(2);
        let indent = match depth {
            0 => 0.,
            1 => 14.,
            _ => 26.,
        };
        let is_active = active_id == Some(*block_id);
        let bid = *block_id;
        let text_size = match depth {
            0 => 13.5,
            1 => 13.,
            _ => 12.5,
        };
        let text_weight = if is_active {
            weight::MEDIUM
        } else {
            weight::REGULAR
        };
        let text_color = if is_active {
            ink
        } else if depth == 0 {
            theme.choose(0x2c313a, 0xd4d8e0)
        } else if depth == 1 {
            muted
        } else {
            subtle
        };

        let row_el = row()
            .key(format!("outline-item-{idx}"))
            .w_full()
            .min_h(32.)
            .pl(12. + indent)
            .pr(10.)
            .py(5.)
            .radius(6.)
            .center_y()
            .fill(if is_active { active_fill } else { rune::Color::TRANSPARENT })
            .hover(if is_active { active_fill } else { hover_fill })
            .cursor(Cursor::Pointer)
            .role("button")
            .label(text)
            .focusable(true)
            .focus_ring(2., 1., c(theme_accent))
            .on_press_tx(move |s: &mut State, tx| {
                crate::doc_editor::follow_outline(s, bid, tx);
            })
            .children(is_active.then(|| {
                el().absolute(3., 9.)
                    .size(2., 14.)
                    .radius(1.)
                    .fill(c(theme_accent).alpha(if dark { 0.88 } else { 0.82 }))
                    .inert()
            }))
            .child(
                label(text.clone(), text_size, text_weight, text_color)
                    .truncate()
                    .min_w(0.)
                    .grow(1.),
            );
        items = items.child(row_el);
    }

    col()
        .key("doc-outline-pane")
        .size(width, height)
        .fill(c(crate::ui::page_surface(s)))
        .border_sides([0., 0., 0., 1.], left_rule)
        .pt(18.)
        .pb(20.)
        .gap(8.)
        .child(
            row()
                .w_full()
                .h(24.)
                .pl(18.)
                .pr(40.)
                .center_y()
                .child(
                    label(s.tr("大纲"), 13., weight::MEDIUM, ink)
                        .grow(1.)
                        .min_w(0.),
                ),
        )
        .child(
            el().w_full()
                .grow(1.)
                .min_h(0.)
                .px(8.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(items),
        )
}
