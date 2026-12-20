use crate::{
    doc_core::{DocBlock, DocBlockKind, DocDocument, PageWidth},
    icons::*,
    model::{Note, State},
    tokens::{control, radius, text, weight},
    ui::{c, label},
    doc_style::{self, accent, ink as theme_ink, muted as theme_muted},
};
use rune::{Cursor, Cx, El, FileDialogOptions, Key, ScrollSpec, Spring, SpringPair, Transition, col, el, row};

pub const HEADER: f32 = 0.;
pub const OUTLINE_WIDTH: f32 = 200.;

pub fn view(s: &State, _cx: &mut Cx<State>, w: f32, h: f32) -> El {
    let nav_width = crate::panes::visible_navigation_width(s, w);
    crate::panes::workspace_shell(
        s,
        editor_pane(s, w - nav_width, h - crate::ui::editor_content_top(s)),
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
    let headings = open.then(|| doc.headings());
    let has_headings = match &headings {
        Some(rows) => !rows.is_empty(),
        None => doc.has_headings(),
    };
    const TOP: f32 = 47.;
    const LEFT: f32 = 14.;
    const OUTLINE_GAP: f32 = 8.;
    const TOGGLE_GUTTER: f32 = 46.;
    // Leave 520 pt for writing and the editor's two 72 pt margins when pinning.
    let pinned_width = if open && has_headings && width >= 520. + 144. + 144. {
        (width - 520. - 144.).min(OUTLINE_WIDTH + LEFT + OUTLINE_GAP)
    } else {
        0.
    };
    let editor_width = width - pinned_width;
    // Reserve space on the left of the writing column's 72 pt handle gutter whenever
    // the collapsed outline toggle sits there, so H1–H3 drag handles never overlap it.
    let min_left_gutter = if has_headings && pinned_width == 0. { TOGGLE_GUTTER } else { 0. };
    let spring = Spring::new(0.26, 0.);
    let editor = crate::doc_editor::render_editor(
        s,
        note,
        editor_width,
        width,
        pinned_width,
        min_left_gutter,
        height - HEADER,
    );
    let mut pane = col()
        .key("document-pane")
        .size(width, height)
        .clip_rounded(0.)
        .motion(spring)
        .child(editor);
    if has_headings {
        let floating = pinned_width == 0.;
        let rail_width = if floating {
            OUTLINE_WIDTH
        } else {
            (pinned_width - LEFT - OUTLINE_GAP).max(120.)
        };
        if let Some(headings) = &headings {
            // Slide from and back to the left edge on the exact same spring as the sidebar.
            let slide = Transition::offset(-(rail_width * 0.48).min(96.), 0.)
                .combined(Transition::opacity())
                .springs(SpringPair::new(spring, spring));
            pane = pane.child(
                outline_rail(s, headings, rail_width, height - TOP - 16., floating)
                    .absolute(LEFT, TOP)
                    .transition(slide),
            );
        }
        pane = pane.child(
            outline_toggle_btn(s, open, spring)
                .absolute(LEFT, TOP)
                .on_press_tx(|s: &mut State, tx| {
                    s.toggle_document_outline();
                    tx.animated();
                }),
        );
    }
    pane
}

fn outline_toggle_btn(s: &State, open: bool, spring: Spring) -> El {
    let help = s.tr(if open { "隐藏目录大纲" } else { "显示目录大纲" });
    let icon_ref = if open { &CHEVRONS_LEFT } else { &ALIGN_LEFT };
    el().key("doc-outline-toggle")
        .size(control::ICON_BTN_SM, control::ICON_BTN_SM)
        .radius(radius::SM)
        .center()
        .fill(if open { c(doc_style::soft(s)) } else { rune::Color::TRANSPARENT })
        .hover(c(doc_style::soft(s)))
        .cursor(Cursor::Pointer)
        .role("button")
        .focusable(true)
        .label(help)
        .help(help)
        .expanded(open)
        .keeps_text_selection()
        .press_scale(0.95)
        .motion(spring)
        .focus_ring(2., 2., c(accent(s)))
        .child(ico(icon_ref, control::ICON_SM).color(c(if open { accent(s) } else { theme_muted(s.theme()) })))
}

pub(crate) fn header_icon_btn(
    s: &State,
    key: &'static str,
    icon_ref: &'static rune::Icon,
    help: &'static str,
    active: bool,
) -> El {
    let icon_color = if active {
        accent(s)
    } else {
        theme_muted(s.theme())
    };
    el().key(key)
        .size(control::ICON_BTN_MD, control::ICON_BTN_MD)
        .radius(radius::SM)
        .center()
        .fill(if active {
            c(doc_style::soft(s))
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_group()
        .hover(c(doc_style::soft(s)))
        .cursor(Cursor::Pointer)
        .role("button")
        .focusable(true)
        .label(help)
        .help(help)
        .focus_ring(2., 2., c(accent(s)))
        .child(ico(icon_ref, control::ICON_MD).color(c(icon_color)).group_color(c(accent(s))))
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
    let (frame_color, line_color) = if active {
        (
            c(accent(s)).alpha(if dark { 0.50 } else { 0.36 }),
            c(accent(s)),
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
    for (idx, (pw, short_title, full_title)) in widths.into_iter().enumerate() {
        let selected = cur_width == pw;
        let seg = col()
            .key(width_key(pw))
            .radius(radius::SM)
            .fill(if selected { c(doc_style::soft(s)) } else { rune::Color::TRANSPARENT })
            .border(1., c(if selected { doc_style::primary(s) } else { doc_style::colors(s.theme()).border }))
            .hover(c(doc_style::soft(s)))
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
            .focus_ring(2., 0., c(accent(s)))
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
                if selected { accent(s) } else { muted },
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
        .child(col().w_full().gap(control::MENU_GAP).child(new_item).child(export_item));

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

fn outline_rail(s: &State, headings: &[(u64, u8, String)], width: f32, max_height: f32, floating: bool) -> El {
    let dark = s.theme().is_dark();
    let min_level = headings.iter().map(|(_, lvl, _)| *lvl).min().unwrap_or(1);
    let active_id = active_heading_id(
        &s.editor.active.core.doc,
        s.editor.active.core.sel.head.block,
    );

    let mut items = col().w_full().gap(1.);
    for (idx, (block_id, level, text)) in headings.iter().enumerate() {
        let depth = level.saturating_sub(min_level).min(2);
        let indent = match depth {
            0 => 0.,
            1 => 12.,
            _ => 22.,
        };
        let is_active = active_id == Some(*block_id);
        let bid = *block_id;
        let text_size = match depth {
            0 => text::BASE,
            1 => text::SM,
            _ => text::XS,
        };
        let text_weight = if is_active {
            weight::SEMIBOLD
        } else if depth == 0 {
            weight::MEDIUM
        } else {
            weight::REGULAR
        };
        let text_color = if is_active {
            accent(s)
        } else if depth == 0 {
            theme_ink(s.theme())
        } else {
            theme_muted(s.theme())
        };
        let item = row()
            .key(format!("outline-item-{idx}"))
            .w_full()
            .min_h(28.)
            .pl(10. + indent)
            .pr(8.)
            .py(4.)
            .radius(radius::SM)
            .center_y()
            .fill(if is_active { c(doc_style::soft(s)) } else { rune::Color::TRANSPARENT })
            .hover(c(doc_style::soft(s)))
            .children(is_active.then(|| el().absolute(0., 5.).size(3., 18.).radius(1.5)
                .fill(c(doc_style::primary(s))).inert()))
            .cursor(Cursor::Pointer)
            .role("button")
            .label(text)
            .focusable(true)
            .focus_ring(2., 2., c(accent(s)))
            .on_press_tx(move |s: &mut State, tx| crate::doc_editor::follow_outline(s, bid, tx))
            .child(
                label(text.clone(), text_size, text_weight, text_color)
                    .truncate()
                    .min_w(0.)
                    .grow(1.),
            );
        items = items.child(item);
    }

    let height = (40. + headings.len() as f32 * 29.).min(max_height);
    let mut rail = col()
        .key("doc-outline-pane")
        .size(width, height)
        .child(row().h(32.).pl(32.).pt(3.)
            .child(label(s.tr("大纲"), text::SM, weight::MEDIUM, theme_muted(s.theme()))))
        .child(
            el().w_full()
                .grow(1.)
                .min_h(0.)
                .pr(6.)
                .pb(8.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(items),
        );

    // Floating outlines need an opaque backing over the article.
    if floating {
        rail = rail
            .radius(radius::MD)
            .clip_rounded(radius::MD)
            .border(1., c(doc_style::colors(s.theme()).border))
            .fill(c(doc_style::colors(s.theme()).raised))
            .shadow(2., 14., rune::Color::BLACK.alpha(if dark { 0.28 } else { 0.08 }));
    }
    rail
}
