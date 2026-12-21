//! Shared notebook rail and page navigation for both editing modes.
use crate::{
    icons::*,
    model::{NavDrag, PageMenu, RenameTarget, State},
    tokens::{control, radius, text, weight},
    ui::{c, label},
};
use rune::{Cursor, El, Phase, PopupItem, PopupMenu, ScrollSpec, Transition, Tx, col, el, row};

pub const RAIL_WIDTH: f32 = 168.;
pub(crate) const RAIL_INSET: f32 = 14.;
pub(crate) const ROW_GAP: f32 = 1.;
pub(crate) const ROW_RADIUS: f32 = radius::MD;
const LIST_TOP: f32 = 6.;
// Shared page-navigation grid: disclosure gutter, marker and title stay aligned.
pub const PAGE_GUTTER: f32 = 10.;
pub const PAGE_ROW_PADDING: f32 = 16.;
pub const PAGE_DISCLOSURE: f32 = 12.;
pub const PAGE_GAP: f32 = 2.;
pub const PAGE_MARKER: f32 = control::ICON_LG;
pub const PAGE_TITLE_GAP: f32 = 10.;
pub const PAGE_ROW_HEIGHT: f32 = 30.;
pub const PAGE_ROW_PITCH: f32 = PAGE_ROW_HEIGHT + ROW_GAP;
pub fn page_marker(s: &State, note: &crate::model::Note, has_children: bool) -> El {
    let format = note.format;
    let document = format == crate::doc_core::NoteFormat::Document;
    let ink = crate::ui::nav_icon(s.theme());
    let marker = if has_children {
        let folder = if s.tree_expanded.contains(&note.id) { &FOLDER_OPEN } else { &FOLDER };
        ico(folder, PAGE_MARKER).color(c(ink))
    } else {
        crate::notebook_icons::page_icon(format, PAGE_MARKER, ink)
    };
    el().size(PAGE_MARKER, PAGE_MARKER).center().inert().child(marker)
        .help(s.tr(if document { "结构化文档" } else { "白板" }))
}

pub(crate) const RAIL_GLYPH_SIZE: f32 = control::ICON_LG;

pub(crate) fn rail_row(key: &str) -> El {
    row().key(key).w_full().h(PAGE_ROW_HEIGHT)
        .px(8.).gap(PAGE_TITLE_GAP).radius(ROW_RADIUS).center_y()
}

pub(crate) fn rail_action(key: &str, title: &str) -> El {
    rail_row(key).label(title).help(title)
}
fn rail_button(s: &State, key: &str, title: &str, glyph: &'static rune::Icon) -> El {
    rail_action(key, title).cursor(Cursor::Pointer).focusable(true).role("button")
        .hover(crate::ui::nav_hover(s))
        .child(ico(glyph, RAIL_GLYPH_SIZE).key(format!("{key}-glyph")).color(c(crate::ui::nav_icon(s.theme()))))
        .child(label(title, text::BASE, weight::REGULAR, crate::ui::nav_label(s, false)).key(format!("{key}-label")).truncate())
}
pub fn search_button(s: &State) -> El {
    el().key("open-search").size(control::ICON_BTN_MD, control::ICON_BTN_MD).radius(radius::SM).center()
        .cursor(Cursor::Pointer).focusable(true).role("button")
        .label(s.tr("搜索笔记 · ⌘K")).hover(crate::ui::nav_hover(s))
        .child(ico(&SEARCH, control::ICON_MD).color(c(crate::ui::nav_icon(s.theme()))))
        .help(s.tr("搜索标题或正文…"))
        .on_press_tx(crate::library_ui::open_search)
}
fn pages_header(s: &State) -> El {
    let mut header = row().key("pages-header").w_full().h(crate::ui::CHROME_HEIGHT)
        .pl(PAGE_GUTTER + PAGE_ROW_PADDING).pr(PAGE_GUTTER).gap(4.).center_y().window_drag();
    if !s.sidebar_collapsed {
        let stacked = s.pane_widths.stacked;
        let tip = s.tr(if stacked { "切换到三栏布局" } else { "切换到两栏布局" });
        header = header
            .child(if stacked { el().grow(1.) } else {
                label(s.tr("笔记"), text::BASE, weight::SEMIBOLD, crate::ui::nav_ink(s))
                    .key("notes-heading").grow(1.).min_w(0.).truncate()
            })
            .child(search_button(s))
            .child(el().key("toggle-layout").size(control::ICON_BTN_MD, control::ICON_BTN_MD).radius(radius::SM).center()
                .cursor(Cursor::Pointer).focusable(true).role("button")
                .label(tip).help(tip).hover(crate::ui::nav_hover(s))
                .child(crate::notebook_icons::layout_switch(s.theme(), stacked))
                .keeps_text_selection().on_press_tx(crate::panes::toggle_layout))
            .child(sidebar_toggle(s));
    }
    header
}
pub fn sidebar_toggle(s: &State) -> El {
    el().key("toggle-sidebar").size(control::ICON_BTN_MD, control::ICON_BTN_MD).radius(radius::SM).center()
        .cursor(Cursor::Pointer).focusable(true).role("button")
        .label(if s.sidebar_collapsed { s.tr("展开侧边栏 · ⌘\\") } else { s.tr("收起侧边栏 · ⌘\\") })
        .hover(crate::ui::nav_hover(s))
        .child(ico(&SIDEBAR_LEFT, control::ICON_MD).color(c(crate::ui::nav_icon(s.theme()))))
        .keeps_text_selection()
        .on_press_tx(|s: &mut State, tx| { s.toggle_sidebar(); tx.animated(); })
}
pub fn new_page(s: &mut State, book: &str, parent: Option<String>, tx: &mut Tx) {
    crate::library_ui::open_new_page(s, book, parent, tx);
}
/// Native presence motion for a destination, without suppressing its own popovers.
pub(crate) fn switch_surface(key: String, content: El) -> El {
    el().key(key).w_full()
        .transition(rune::Transition::opacity().springs(rune::SpringPair::new(
            rune::Spring::new(0.18, 0.), rune::Spring::new(0.10, 0.))))
        .child(content)
}
fn space_item(s: &State, i: usize, item_width: f32) -> El {
    let book = s.book_at(i).to_owned();
    let active = s.book == book;
    let select = book.clone();
    let menu_book = book.clone();
    let layout_book = book.clone();
    let drop_target = matches!(&s.nav_drag, Some(NavDrag::Note { drop_into_book: Some(b), .. }) if b == &book);
    let dragging =
        matches!(&s.nav_drag, Some(NavDrag::Book { source_idx, .. }) if *source_idx == i);
    if s.renaming == Some(RenameTarget::Book(i)) {
        return row().key(format!("book-{i}")).w(item_width).h(PAGE_ROW_HEIGHT)
            .center_y().child(crate::ui::rename_input(s));
    }
    let ink = crate::ui::nav_label(s, active);
    let mut item = rail_row(&format!("book-{i}")).w(item_width)
        .pl(if s.pane_widths.stacked { PAGE_ROW_PADDING } else { 8. })
        .instant_changes()
        .motion(rune::Spring::NONE)
        .cursor(Cursor::Pointer)
        .role("button")
        .focusable(true)
        .label(s.book_name(&book))
        .help(if s.language.is_english() { format!("{} · Right-click to manage", s.book_name(&book)) } else { format!("{} · 右键管理空间", s.book_name(&book)) })
        .border(if drop_target { 1.5 } else { 0. }, c(crate::ui::accent(s)).alpha(0.65))
        .fill(if drop_target { c(crate::ui::accent(s)).alpha(0.13) } else { rune::Color::TRANSPARENT })
        .hover(if active { rune::Color::TRANSPARENT } else { crate::ui::nav_hover(s) })
        .opacity(if dragging { 0.4 } else { 1. })
        .child(crate::notebook_icons::sidebar_space(&book, s.theme()).key(format!("book-icon-{i}")))
        .child(label(s.book_name(&book), text::BASE, if active { weight::MEDIUM } else { weight::REGULAR }, ink)
            .key(format!("book-label-{i}")).grow(1.).min_w(0.).truncate())
        .on_drawn_layout_tx(move |s: &mut State, r, tx| {
            s.nav_row_rects.insert(format!("book:{layout_book}"), r);
            s.nav_row_rects.insert(format!("book-{i}"), r);
            tx.live_only();
        })
        .on_press_tx(move |s: &mut State, tx| {
            if std::mem::take(&mut s.just_dragged_nav) {
                return;
            }
            s.select_book(&select);
            s.search_open = false;
            tx.focus(format!("book-{i}"), false);
            tx.animated();
        })
        .on_key(move |s: &mut State, e, tx| {
            if e.key == rune::Key::Enter {
                s.begin_rename(RenameTarget::Book(i));
                tx.focus("rename-field", false);
                true
            } else {
                false
            }
        })
        .on_secondary_press(move |s: &mut State, press, tx| {
            let b = menu_book.clone();
            let menu = PopupMenu::new()
                .item(PopupItem::new("new", s.tr("新建页面")))
                .item(PopupItem::new("rename", s.tr("重命名空间")))
                .separator()
                .item(PopupItem::new("up", s.tr("上移空间")).enabled(i > 0))
                .item(PopupItem::new("down", s.tr("下移空间")).enabled(i + 1 < s.book_order.len()))
                .separator().item(PopupItem::new("delete", s.tr("删除空间")));
            tx.popup_menu(menu, press, move |s: &mut State, picked, tx| match picked {
                Some("new") => new_page(s, &b, None, tx),
                Some("rename") => {
                    s.select_book(&b);
                    s.begin_rename(RenameTarget::Book(i));
                    tx.focus("rename-field", false);
                }
                Some("delete") => crate::library_ui::open_delete_notebook(s, &b, tx),
                Some("up") => {
                    s.move_book(i, i - 1);
                }
                Some("down") => {
                    s.move_book(i, i + 2);
                }
                _ => {}
            });
        })
        .on_drag(move |s: &mut State, d, tx| {
            match d.phase {
                Phase::Down => {
                    s.nav_drag = None;
                    s.just_dragged_nav = false;
                }
                Phase::Move if d.dy.abs() > 5. => {
                    let pt = d.window_point();
                    let target_idx = (0..s.book_order.len())
                        .filter(|j| {
                            s.nav_row_rects
                                .get(&format!("book-{j}"))
                                .is_some_and(|r| pt[1] > r[1] + r[3] / 2.)
                        })
                        .count();
                    s.nav_drag = Some(NavDrag::Book {
                        source_idx: i,
                        target_idx,
                        pointer: pt,
                    });
                }
                Phase::Up => {
                    if let Some(NavDrag::Book {
                        source_idx,
                        target_idx,
                        ..
                    }) = s.nav_drag.take()
                    {
                        s.just_dragged_nav = true;
                        if !d.cancelled() {
                            s.move_book(source_idx, target_idx);
                        }
                    }
                }
                _ => {}
            }
            if s.nav_drag.is_some() || s.just_dragged_nav { tx.instant(); }
            else { tx.animated(); }
        });
    if let Some(NavDrag::Book {
        target_idx,
        source_idx,
        ..
    }) = &s.nav_drag
    {
        if *target_idx == i && *target_idx != *source_idx && *target_idx != source_idx + 1 {
            item = item.child(
                el().key("nav-drop-indicator").absolute(0., 0.).size(item_width, 2.)
                    .fill(c(crate::ui::accent(s)))
                    .inert(),
            );
        }
    }
    item
}

fn spaces(s: &State, width: f32) -> El {
    let mut books = col().key("notebook-items").w_full().gap(ROW_GAP);
    if let Some(i) = s.book_order.iter().position(|book| book == &s.book) {
        books = books.child(crate::ui::selection_plate(s, "space-selection",
            [0., i as f32 * PAGE_ROW_PITCH, width, PAGE_ROW_HEIGHT]));
    }
    books = books.children((0..s.book_order.len()).map(|i| space_item(s, i, width)));
    if !s.pane_widths.stacked {
        books = books.child(rail_button(s, "new-notebook", s.tr("新建空间"), &PLUS).mt(6. - ROW_GAP)
            .on_press_tx(crate::library_ui::open_new_notebook));
    }
    col().key("notebook-scroll").w_full().min_h(0.)
        .scroll(ScrollSpec { stick_bottom: false })
        .on_layout_tx(|s: &mut State, rect, tx| {
            s.nav_row_rects.insert("notebooks-viewport".into(), rect);
            tx.live_only();
        })
        .child(books)
}

fn footer(s: &State) -> El {
    col().w_full().mt(8.).gap(2.)
        .children(s.updater.status.visible_in_sidebar().then(|| crate::update::update_button(s)))
        .child(rail_button(s, "settings", s.tr("设置"), &SETTINGS).help(s.tr("设置 · ⌘,"))
            .keeps_text_selection()
            .on_press_tx(State::open_settings))
}

fn section_header(s: &State, key: &str, title: &str, action: El) -> El {
    row().w_full().h(28.).pl(PAGE_GUTTER + PAGE_ROW_PADDING).pr(12.).center_y()
        .child(label(title, text::SM, weight::SEMIBOLD, crate::ui::nav_muted(s)).key(key).grow(1.))
        .child(action)
}

/// Reserve whole rows for spaces. Long lists scroll above the divider.
pub fn stacked(s: &State, width: f32, height: f32) -> El {
    let add = |key: &str, tip: &str| el().key(key).size(control::ICON_BTN_SM, control::ICON_BTN_SM).center().radius(radius::SM)
        .cursor(Cursor::Pointer).role("button").focusable(true).label(tip).help(tip)
        .hover(crate::ui::nav_hover(s))
        .child(ico(&PLUS, control::ICON_SM).color(c(crate::ui::nav_muted(s))));
    let mut sidebar = col().key("sidebar").size(width, height)
        .child(pages_header(s))
        .child(section_header(s, "spaces-heading", s.tr("空间"),
            add("new-notebook", s.tr("新建空间")).on_press_tx(crate::library_ui::open_new_notebook)).mt(8.));
    if s.book_order.is_empty() {
        sidebar = sidebar.child(label(s.tr("创建空间，开始记录"), text::BASE, weight::REGULAR, crate::ui::nav_muted(s))
            .ml(PAGE_GUTTER + PAGE_ROW_PADDING).mt(8.).grow(1.));
    } else {
        let max_rows = ((height * 0.36 + ROW_GAP) / PAGE_ROW_PITCH).floor().max(1.);
        let spaces_height = (s.book_order.len() as f32).min(max_rows) * PAGE_ROW_PITCH - ROW_GAP;
        sidebar = sidebar
            .child(col().w_full().px(PAGE_GUTTER).mt(3.)
                .child(spaces(s, width - 2. * PAGE_GUTTER).h(spaces_height)))
            .child(el().key("spaces-divider").w(width - 36.).ml(18.).h(1.).mt(14.).mb(8.)
                .fill(c(crate::ui::nav_ink(s)).alpha(0.08)).inert())
            .child(col().key("note-list").w_full().grow(1.).min_h(0.)
                .child(section_header(s, "notes-heading", s.tr("笔记"),
                    add("sidebar-new-note", s.tr("新建笔记")).on_press_tx(|s: &mut State, tx| {
                        let book = s.book.clone();
                        new_page(s, &book, None, tx);
                    })))
                .child(notes(s, width, height)));
    }
    col().child(sidebar.child(col().w_full().px(PAGE_GUTTER + PAGE_ROW_PADDING - 8.).child(footer(s))))
}
pub fn rail(s: &State, width: f32, height: f32) -> El {
    col()
        .key("sidebar")
        .size(width, height)
        .px(RAIL_INSET)
        .child(el().key("spaces-divider").absolute(width - 1., crate::ui::WINDOW_INSET)
            .size(1., height - crate::ui::WINDOW_INSET)
            .fill(c(crate::ui::nav_ink(s)).alpha(0.06)).inert())
        .child(el().w_full().h(crate::ui::CHROME_HEIGHT).window_drag())
        .child(spaces(s, width - 2. * RAIL_INSET).grow(1.).mt(LIST_TOP))
        .child(footer(s))
}

pub fn pages(s: &State, width: f32, height: f32) -> El {
    if s.book_order.is_empty() {
        return col().key("note-list").size(width,height).gap(12.)
            .child(pages_header(s))
            .child(col().w_full().px(PAGE_GUTTER + PAGE_ROW_PADDING).gap(12.)
                .child(label(s.tr("创建空间，开始记录"), text::BASE, weight::REGULAR, crate::ui::nav_muted(s)).wrap())
                .child(row().key("empty-new-notebook").h(control::BTN_MD_H).px(control::BTN_MD_PX).gap(control::BTN_MD_GAP)
                    .radius(radius::MD).center_y().role("button").focusable(true)
                    .hover(crate::ui::nav_hover(s))
                    .cursor(Cursor::Pointer).label(s.tr("新建空间"))
                    .child(ico(&PLUS, control::ICON_MD).color(c(crate::ui::nav_muted(s))))
                    .child(label(s.tr("新建空间"), text::BASE, weight::MEDIUM, crate::ui::nav_ink(s)))
                    .on_press_tx(crate::library_ui::open_new_notebook)));
    }
    col().key("note-list").size(width, height)
        .child(pages_header(s))
        .child(notes(s, width, height))
}

fn notes(s: &State, width: f32, height: f32) -> El {
    use std::hash::{Hash, Hasher};
    // Only navigation metadata contributes; typing in a page's body must not rebuild
    // the page tree. A compact key also catches external file renames/reordering.
    let mut version = std::collections::hash_map::DefaultHasher::new();
    (width.to_bits(), height.to_bits(), &s.book, &s.book_order,
        s.language.is_english(), s.theme().is_dark()).hash(&mut version);
    s.sidebar_collapsed.hash(&mut version);
    for note in &s.notes {
        (&note.id, &note.title, &note.notebook, &note.parent_id, std::mem::discriminant(&note.format)).hash(&mut version);
    }
    let mut expanded: Vec<_> = s.tree_expanded.iter().collect();
    expanded.sort(); expanded.hash(&mut version);
    let structure = version.finish();
    (&s.current, s.page_menu.as_ref().map(|menu| &menu.note_id)).hash(&mut version);
    if s.nav_drag.is_some() || s.renaming.is_some() {
        format!("{:?}{:?}", s.nav_drag, s.renaming).hash(&mut version);
    }
    (&s.name_input.text, s.name_input.focused).hash(&mut version);
    let tree_key = format!("notebook-content-{}", s.book);
    let content = rune::memo(&tree_key, version.finish(), || {
        crate::page_tree::page_tree(s, width - PAGE_GUTTER * 2., structure).key(&tree_key).instant_changes()
            .transition(rune::Transition::opacity().springs(rune::SpringPair::new(
                rune::Spring::new(0.18, 0.), rune::Spring::new(0.10, 0.))))
    });
    let offset = s.list_offset.clone();
    col().key("notes-scroll")
        .w_full().grow(1.).min_h(0.).px(PAGE_GUTTER).pt(LIST_TOP).pb(12.)
        .scroll(ScrollSpec { stick_bottom: false })
        .on_layout_tx(|s: &mut State, rect, tx| {
            s.nav_row_rects.insert("notes-viewport".into(), rect); tx.live_only();
        })
        .on_scroll_offset(move |p| offset.set(p.offset))
        .child(content)
}

pub fn close_page_menu(s: &mut State, tx: &mut Tx) {
    let return_focus = s.page_menu.take().and_then(|m| m.return_focus);
    if let Some(key) = return_focus {
        tx.focus(key, false);
    }
    tx.animated();
}

pub fn page_menu(
    s: &mut State,
    note_id: &str,
    point: [f32; 2],
    return_focus: Option<String>,
    tx: &mut Tx,
) {
    s.finish_edit();
    if !s.notes.iter().any(|n| n.id == note_id) {
        return;
    }
    if s.page_menu.as_ref().is_some_and(|m| m.note_id == note_id && return_focus.is_some()) {
        close_page_menu(s, tx);
        return;
    }
    s.doc_options_open = false;
    s.editor.active.popover = None;
    s.editor.active.slash = None;
    s.page_menu = Some(PageMenu {
        note_id: note_id.to_owned(),
        point,
        return_focus,
    });
    tx.focus("page-opt-new-child", false);
    tx.animated();
}

pub(crate) fn page_menu_popover(s: &State, w: f32, h: f32) -> Option<El> {
    let menu = s.page_menu.as_ref()?;
    let note = s.notes.iter().find(|n| n.id == menu.note_id)?;
    let id = note.id.clone();
    let book = note.notebook.clone();
    let parent = note.parent_id.clone();
    let siblings = crate::page_tree::children_of(s, &book, parent.as_deref());
    let idx = siblings.iter().position(|n| n.id == id)?;
    let count = siblings.len();

    const PANEL_W: f32 = 212.;
    let row_count = 6 + usize::from(parent.is_some()) + 2 * usize::from(note.board.is_some());
    let est_h = row_count as f32 * 33. + 34.;
    let [px, py] = menu.point;
    let x = if px + PANEL_W + 8. <= w {
        px.max(8.)
    } else {
        (px - PANEL_W).clamp(8., (w - PANEL_W - 8.).max(8.))
    };
    let y = if py + est_h + 8. <= h {
        py.max(8.)
    } else {
        (py - est_h).clamp(8., (h - est_h - 8.).max(8.))
    };

    let new_child = {
        let id = id.clone();
        let book = book.clone();
        crate::overlays::menu_item(s, "page-opt-new-child", s.tr("新建子页面"), &PLUS, true, false)
            .on_press_tx(move |s: &mut State, tx| {
                s.page_menu = None;
                new_page(s, &book, Some(id.clone()), tx);
                tx.instant();
            })
    };

    let rename = {
        let id = id.clone();
        crate::overlays::menu_item(s, "page-opt-rename", s.tr("重命名"), &COMPOSE, true, false)
            .on_press_tx(move |s: &mut State, tx| {
                s.page_menu = None;
                s.begin_rename(RenameTarget::Note(id.clone()));
                tx.focus("rename-field", false);
                tx.instant();
            })
    };

    let mut file_group = col().w_full().gap(control::MENU_GAP).child(new_child).child(rename);
    {
        let id = id.clone();
        file_group = file_group.child(
            crate::overlays::menu_item(s, "page-opt-split", s.tr("在右侧分屏打开"), &COLUMNS_2, true, false)
                .on_press_tx(move |s: &mut State, tx| {
                    s.page_menu = None;
                    s.open_in_split(&id);
                    tx.animated();
                }),
        );
    }
    if note.board.is_some() {
        let id = id.clone();
        file_group = file_group.child(
            crate::overlays::menu_item(s, "page-opt-copy-png", s.tr("复制为图片"), &IMAGE, true, false)
                .on_press_tx(move |s: &mut State, tx| {
                    s.page_menu = None;
                    if !s.select_note(&id) { return; }
                    crate::board::copy_png(s, false, tx);
                    tx.instant();
                }),
        );
    }
    let formats = if note.board.is_some() {
        &[("page-opt-excalidraw","导出 Excalidraw","无法导出 Excalidraw","Excalidraw","excalidraw"),
          ("page-opt-png","导出 PNG","无法导出 PNG","PNG","png"),
          ("page-opt-export","导出 SVG","无法导出 SVG","SVG","svg")][..]
    } else {
        &[("page-opt-export","导出 Markdown","无法导出 Markdown","Markdown","md"),
          ("page-opt-pdf","导出 PDF","无法导出 PDF","PDF","pdf")][..]
    };
    for &(key, title, error, kind, extension) in formats {
        let id = id.clone();
        file_group=file_group.child(crate::overlays::menu_item(s,key,s.tr(title),&DOWNLOAD,true,false)
            .on_press_tx(move |s:&mut State,tx| {
                s.page_menu=None;
                if !s.select_note(&id) { return; }
                let Some(note)=s.note() else {return};
                let options=rune::FileDialogOptions{
                    title:s.tr(title).into(),
                    file_name:Some(format!("{}.{extension}",note.title)),
                    ..Default::default()
                }.filter(kind,&[extension]);
                let page=id.clone();
                tx.save_file(options,move|s:&mut State,result,_| {
                    let result=match result {
                        Ok(Some(path)) if page==s.current => {
                            if let Some(board)=s.note().and_then(|n|n.board.as_ref()){
                                let data=crate::board::export(board,extension);
                                data.and_then(|data| std::fs::write(&path,data).map_err(|e|e.to_string()))
                                    .map(|_|format!("{} {}",s.tr("已导出"),path.display()))
                            } else if extension == "pdf" {
                                s.export_pdf(&path);
                                return;
                            } else {
                                s.export_markdown(&path);
                                return;
                            }
                        }
                        Err(err)=>Err(err.to_string()),
                        _=>return,
                    };
                    s.message=Some(match result{Ok(msg)=>msg,Err(reason)=>format!("{}: {reason}",s.tr(error))});
                });
                tx.instant();
            }));
    }

    let can_up = idx > 0;
    let mut move_up =
        crate::overlays::menu_item(s, "page-opt-up", s.tr("上移页面"), &CHEVRON_UP, can_up, false);
    if can_up {
        let id = id.clone();
        let book = book.clone();
        let parent = parent.clone();
        move_up = move_up.on_press_tx(move |s: &mut State, tx| {
            s.page_menu = None;
            s.reorder_note(&id, &book, parent.clone(), idx - 1);
            tx.instant();
        });
    }

    let can_down = idx + 1 < count;
    let mut move_down = crate::overlays::menu_item(
        s,
        "page-opt-down",
        s.tr("下移页面"),
        &CHEVRON_DOWN,
        can_down,
        false,
    );
    if can_down {
        let id = id.clone();
        let book = book.clone();
        let parent = parent.clone();
        move_down = move_down.on_press_tx(move |s: &mut State, tx| {
            s.page_menu = None;
            s.reorder_note(&id, &book, parent.clone(), idx + 2);
            tx.instant();
        });
    }

    let mut order_group = col().w_full().gap(2.).child(move_up).child(move_down);
    if parent.is_some() {
        let id = id.clone();
        order_group = order_group.child(
            crate::overlays::menu_item(
                s,
                "page-opt-promote",
                s.tr("移至上一级"),
                &CORNER_UP_LEFT,
                true,
                false,
            )
            .on_press_tx(move |s: &mut State, tx| {
                s.page_menu = None;
                s.promote_note(&id);
                tx.instant();
            }),
        );
    }

    let trash = {
        let id = id.clone();
        crate::overlays::menu_item(s, "page-opt-trash", s.tr("移至回收站"), &TRASH_2, true, true)
            .on_press_tx(move |s: &mut State, tx| {
                s.page_menu = None;
                if s.select_note(&id) {
                    s.trash_note();
                }
                tx.instant();
            })
    };

    let body = col()
        .key("page-menu-popover")
        .absolute(x, y)
        .w(PANEL_W)
        .padding(control::MENU_PADDING)
        .gap(control::MENU_GAP)
        .role("menu")
        .label(s.tr("页面选项"))
        .focus_group()
        .child(file_group)
        .child(crate::overlays::menu_divider(s))
        .child(order_group)
        .child(crate::overlays::menu_divider(s))
        .child(trash);

    let panel = crate::overlays::popover_surface(s, body, radius::XL).modal_tx(true, close_page_menu);
    Some(
        el().key("page-menu-layer")
            .transition(Transition::identity())
            .absolute(0., 0.)
            .size(w, h)
            .child(
                el().key("page-menu-dismiss")
                    .absolute(0., 0.)
                    .size(w, h)
                    .on_press_tx(close_page_menu),
            )
            .child(panel),
    )
}

/// A drop is actionable only within a visible notebook tile or the page viewport.
pub fn note_drop_target(s: &State, book: &str, parent: Option<&str>, siblings: &[String], pt: [f32; 2]) -> (Option<String>, usize, bool) {
    let contains = |r: &[f32; 4]| pt[0] >= r[0] && pt[0] <= r[0]+r[2] && pt[1] >= r[1] && pt[1] <= r[1]+r[3];
    for i in 0..s.book_order.len() {
        let target = s.book_at(i);
        if target == book && parent.is_none() { continue; }
        if s.nav_row_rects.get("notebooks-viewport").is_some_and(contains)
            && s.nav_row_rects.get(&format!("book:{target}")).is_some_and(contains) {
            return (Some(target.to_owned()), 0, true);
        }
    }
    let valid = s.nav_row_rects.get("notes-viewport").is_some_and(contains);
    let mut slot = 0;
    if valid {
        for (index, id) in siblings.iter().enumerate() {
            if let Some(r) = s.nav_row_rects.get(&format!("note:{id}")) {
                slot = index;
                if pt[1] <= r[1] + r[3]/2. { break; }
                slot = index + 1;
            }
        }
    }
    (None, slot, valid)
}
