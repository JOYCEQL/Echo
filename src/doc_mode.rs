use crate::{
    doc_core::{DocBlock, DocBlockKind, DocDocument, PageWidth},
    icons::*,
    model::{Note, State},
    ui::{accent, c, editor_colors, label, theme_ink, theme_muted, theme_subtle},
};
use rune::{Cursor, Cx, El, FileDialogOptions, Key, ScrollSpec, Shadow, Spring, SpringPair, Transition, col, el, row};

pub const HEADER: f32 = 0.;
pub const OUTLINE_WIDTH: f32 = 200.;

pub fn view(s: &State, _cx: &mut Cx<State>, w: f32, h: f32) -> El {
    let nav_width = crate::panes::visible_navigation_width(s, w);
    crate::panes::workspace_shell(
        s,
        editor_pane(s, w - nav_width, h - crate::ui::editor_top(s)),
        w,
        h,
        crate::panes::Boundary::Documents,
    )
}

fn editor_pane(s: &State, width: f32, height: f32) -> El {
    let page_bg = crate::ui::page_surface(s);
    let Some(note) = s.note() else {
        return col()
            .key("canvas-pane")
            .size(width, height)
            .fill(c(page_bg))
            .clip_rounded(10.)
            .child(
                col()
                    .w_full()
                    .grow(1.)
                    .center()
                    .gap(8.)
                    .child(ico(&FILE_TEXT, 28.).color(c(s.theme().choose(0xc5ccd8, 0x9297a3))))
                    .child(label(
                        s.tr("暂无打开的文档"),
                        15.5,
                        520.,
                        s.theme().choose(0x646a73, 0xb3b6bf),
                    ))
                    .child(label(
                        s.tr("在左侧选择一篇文档，或按 ⌘N 新建文档"),
                        13.,
                        400.,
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
        .key("canvas-pane")
        .size(width, height)
        .fill(c(page_bg))
        .clip_rounded(10.)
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
    let dark = s.theme().is_dark();
    let help = s.tr(if open { "隐藏目录大纲" } else { "显示目录大纲" });
    let icon_ref = if open { &CHEVRONS_LEFT } else { &ALIGN_LEFT };
    el().key("doc-outline-toggle")
        .size(24., 24.)
        .radius(6.)
        .center()
        .fill(rune::Color::TRANSPARENT)
        .hover(if dark { c(0xffffff).alpha(0.06) } else { c(0x000000).alpha(0.045) })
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
        .child(ico(icon_ref, if open { 16. } else { 15. }).color(c(if open { theme_muted(s.theme()) } else { theme_subtle(s.theme()) })))
}

fn header_icon_btn(
    s: &State,
    key: &'static str,
    icon_ref: &'static rune::Icon,
    help: &'static str,
    active: bool,
) -> El {
    let icon_color = if active {
        crate::ui::nav_ink(s)
    } else {
        crate::ui::chrome_muted(s)
    };
    el().key(key)
        .size(24., 24.)
        .radius(7.)
        .center()
        .fill(if active {
            crate::ui::nav_hover(s)
        } else {
            rune::Color::TRANSPARENT
        })
        .hover(crate::ui::nav_hover(s))
        .cursor(Cursor::Pointer)
        .role("button")
        .focusable(true)
        .label(help)
        .help(help)
        .expanded(active)
        .child(ico(icon_ref, 16.).color(c(icon_color)))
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
    let dark = s.theme().is_dark();
    let colors = editor_colors(s.theme());
    let ink = theme_ink(s.theme());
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
    let mut width_picker = row()
        .key("doc-width-picker")
        .w_full()
        .padding(3.)
        .radius(9.5)
        .continuous_corners()
        .gap(2.)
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
        .box_shadow(Shadow {
            x: 0.,
            y: 1.,
            blur: 2.5,
            spread: 0.,
            color: c(0x000000).alpha(if dark { 0.28 } else { 0.045 }),
            inset: true,
        })
        .role("radiogroup")
        .label(s.tr("页面宽度"));
    for (idx, (pw, short_title, full_title)) in widths.into_iter().enumerate() {
        let selected = cur_width == pw;
        let mut seg = col()
            .key(width_key(pw))
            .grow(1.)
            .min_w(0.)
            .py(6.5)
            .px(4.)
            .gap(4.5)
            .items_center()
            .radius(7.)
            .continuous_corners()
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
                11.5,
                if selected { 560. } else { 450. },
                if selected { ink } else { muted },
            ));
        if selected {
            seg = seg
                .fill(if dark {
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
                .box_shadow(Shadow {
                    x: 0.,
                    y: 1.,
                    blur: 0.5,
                    spread: 0.,
                    color: c(0xffffff).alpha(if dark { 0.12 } else { 0.90 }),
                    inset: true,
                })
                .box_shadow(Shadow {
                    x: 0.,
                    y: 1.,
                    blur: 2.,
                    spread: 0.,
                    color: c(0x000000).alpha(if dark { 0.34 } else { 0.065 }),
                    inset: false,
                })
                .box_shadow(Shadow {
                    x: 0.,
                    y: 3.,
                    blur: 8.,
                    spread: -1.,
                    color: c(0x000000).alpha(if dark { 0.28 } else { 0.085 }),
                    inset: false,
                });
        } else {
            seg = seg
                .fill(rune::Color::TRANSPARENT)
                .hover(c(ink).alpha(if dark { 0.065 } else { 0.045 }));
        }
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
        .padding(7.)
        .gap(4.)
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
        .child(col().w_full().gap(2.).child(new_item).child(export_item));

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

    let panel = crate::overlays::popover_surface(s, body, 13.).modal_tx(true, close_document_options);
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
    let ink = theme_ink(s.theme());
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
            0 => 12.5,
            1 => 12.,
            _ => 11.5,
        };
        let text_weight = if is_active {
            560.
        } else if depth == 0 {
            480.
        } else {
            420.
        };
        let text_color = if is_active {
            ink
        } else if depth == 0 {
            s.theme().choose(0x525760, 0xb8bac0)
        } else if depth == 1 {
            s.theme().choose(0x7c828d, 0x90939b)
        } else {
            s.theme().choose(0x989ea8, 0x7b7e86)
        };
        let row_hover = if dark {
            c(0xffffff).alpha(0.04)
        } else {
            c(0x000000).alpha(0.028)
        };
        let item = row()
            .key(format!("outline-item-{idx}"))
            .w_full()
            .min_h(27.)
            .pl(5. + indent)
            .pr(8.)
            .py(3.5)
            .radius(6.)
            .center_y()
            .fill(rune::Color::TRANSPARENT)
            .hover(row_hover)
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

    let height = (40. + headings.len() as f32 * 28.).min(max_height);
    let mut rail = col()
        .key("doc-outline-pane")
        .size(width, height)
        .pt(32.)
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

    // Pinned outline stays completely borderless, lineless, and transparent to merge with the document page;
    // floating outline only adds a clean paper backing so it stays legible over body text.
    if floating {
        rail = rail
            .radius(10.)
            .clip_rounded(10.)
            .fill(c(crate::ui::page_surface(s)).alpha(0.96))
            .shadow(2., 14., rune::Color::BLACK.alpha(if dark { 0.28 } else { 0.08 }));
    }
    rail
}
