use crate::{
    doc_core::{DocBlock, DocBlockKind, DocDocument, PageWidth},
    icons::*,
    model::{Note, State},
    ui::{accent, c, label, theme_ink, theme_muted, theme_subtle},
};
use rune::{Cursor, Cx, El, FileDialogOptions, PopupItem, PopupMenu, ScrollSpec, Spring, SpringPair, Transition, col, el, row};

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
) -> El {
    el().key(key)
        .size(24., 24.)
        .radius(7.)
        .center()
        .hover(crate::ui::nav_hover(s))
        .cursor(Cursor::Pointer)
        .role("button")
        .focusable(true)
        .label(help)
        .help(help)
        .child(ico(icon_ref, 16.).color(c(crate::ui::chrome_muted(s))))
}

pub(crate) fn document_options(s: &State, note: &Note) -> El {
    let cur_book = note.notebook.clone();
    let cur_id = note.id.clone();
    let actions = row().gap(4.).center_y().child(
        header_icon_btn(s, "doc-more", &MORE_HORIZONTAL, s.tr("文档选项")).on_press_tx(
            move |s: &mut State, tx| {
                let id = cur_id.clone();
                let book = cur_book.clone();
                let width = s.editor.active.core.doc.page_width;
                let mut menu = PopupMenu::new()
                    .item(PopupItem::new(
                        "standard",
                        if width == PageWidth::Standard {
                            s.tr("✓ 标准宽度")
                        } else {
                            s.tr("标准宽度")
                        },
                    ))
                    .item(PopupItem::new(
                        "wide",
                        if width == PageWidth::Wide {
                            s.tr("✓ 宽屏")
                        } else {
                            s.tr("宽屏")
                        },
                    ))
                    .item(PopupItem::new(
                        "full",
                        if width == PageWidth::Full {
                            s.tr("✓ 全宽")
                        } else {
                            s.tr("全宽")
                        },
                    ))
                    .separator()
                    .item(PopupItem::new("new", s.tr("新建子页面")))
                    .item(PopupItem::new("export", s.tr("导出 Markdown")));
                let ancestors = s.note_breadcrumbs(&id);
                if ancestors.len() > 1 {
                    menu = menu.separator();
                    for (ancestor_id, title) in ancestors.iter().take(ancestors.len() - 1) {
                        let title = if s.language.is_english() {
                            format!("Go to {title}")
                        } else {
                            format!("返回 {title}")
                        };
                        menu = menu.item(PopupItem::new(format!("ancestor:{ancestor_id}"), title));
                    }
                }
                tx.popup_menu(
                    menu,
                    "doc-more",
                    move |s: &mut State, picked, tx| match picked.as_deref() {
                        Some("standard" | "wide" | "full") => {
                            s.editor.active.core.doc.page_width = match picked.as_deref() {
                                Some("wide") => PageWidth::Wide,
                                Some("full") => PageWidth::Full,
                                _ => PageWidth::Standard,
                            };
                            s.editor.active.core.dirty = true;
                            crate::doc_editor::sync_to_state(s);
                        }
                        Some(target) if target.starts_with("ancestor:") => {
                            s.select_note(&target[9..]);
                            tx.instant();
                        }
                        Some("new") => {
                            crate::navigation::new_page(s, &book, Some(id.clone()), tx);
                            tx.blur();
                        }
                        Some("export") => {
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
                                    s.message =
                                        Some(format!("{}: {err}", s.tr("无法导出 Markdown")))
                                }
                                _ => {}
                            });
                        }
                        _ => {}
                    },
                );
            },
        ),
    );

    actions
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
