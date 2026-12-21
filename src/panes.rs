//! Resizable native workspace panes, with one sizing model for layout and overlays.
use crate::{model::State, ui::c};
use rune::{Cursor, El, Key, Phase, el};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Widths {
    pub folders: Option<f32>,
    pub notes: Option<f32>,
    pub documents: Option<f32>,
    pub stacked: bool,
    pub stacked_width: Option<f32>,
}
impl Default for Widths {
    fn default() -> Self {
        Self { folders: None, notes: None, documents: None, stacked: true, stacked_width: None }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Boundary {
    Notes,
    Documents,
}
#[derive(Clone, Copy, Debug)]
pub struct Resize {
    pub boundary: Boundary,
    pub before: Widths,
    pub width: f32,
}
pub fn pane_widths(s: &State, w: f32) -> [f32; 2] {
    let folders = if s.pane_widths.stacked { 0. } else { crate::navigation::RAIL_WIDTH };
    let notes = document_width(s, w) - folders;
    [folders, notes]
}
fn navigation_bounds(stacked: bool, value: f32, w: f32) -> f32 {
    let (min, max) = if stacked { (232., 400_f32) } else { (crate::navigation::RAIL_WIDTH + 192., 540.) };
    value.clamp(min, max.min((w - 380.).max(min)))
}
pub fn document_width(s: &State, w: f32) -> f32 {
    let panes = s.pane_widths;
    let width = if panes.stacked { panes.stacked_width.unwrap_or(268.) }
        else { panes.documents.unwrap_or(crate::navigation::RAIL_WIDTH + 240.) };
    navigation_bounds(panes.stacked, width, w)
}
/// Keep the workspace and settings attached to the same content edge.
pub fn navigation_width(s: &State, w: f32) -> f32 {
    document_width(s, w)
}
pub fn visible_navigation_width(s: &State, w: f32) -> f32 {
    if s.sidebar_collapsed { 0. } else { navigation_width(s, w) }
}
pub fn primary_editor_width(s: &State, w: f32) -> f32 {
    crate::split::active_pane_width(s, w - visible_navigation_width(s, w))
}
fn save(s: &mut State) {
    let json = serde_json::to_string(&s.pane_widths).expect("finite pane widths");
    if let Err(err) = s.store.set_preference("pane_widths_light", &json) {
        s.message = Some(format!("{}: {err}", s.tr("无法保存分栏宽度")));
    }
}
pub fn toggle_layout(s: &mut State, tx: &mut rune::Tx) {
    s.pane_widths.stacked = !s.pane_widths.stacked;
    save(s);
    if let Some(i) = s.book_order.iter().position(|book| book == &s.book) {
        tx.scroll_into_view(format!("book-{i}"));
    }
    tx.instant();
}
fn set_width(s: &mut State, value: Option<f32>, w: f32) {
    let panes = &mut s.pane_widths;
    let width = value.map(|v| navigation_bounds(panes.stacked, v, w));
    if panes.stacked { panes.stacked_width = width; } else { panes.documents = width; }
}
pub fn divider(s: &State, b: Boundary, x: f32, h: f32, w: f32) -> El {
    let (key, name) = match b {
        Boundary::Notes => ("split-notes", "调整笔记列表宽度"),
        Boundary::Documents => ("split-documents", "调整文档侧栏宽度"),
    };
    let active = s.pane_resize.is_some_and(|d| d.boundary == b);
    let hovered = s.pane_hover == Some(b);
    el().key(key)
        .absolute(x - 4., 0.)
        .size(8., h)
        .cursor(Cursor::ResizeColumn)
        .role("separator")
        .label(s.tr(name))
        .help(s.tr("拖动调整宽度 · 双击恢复默认 · 方向键微调"))
        .focusable(true)
        .on_hover_change(move |s: &mut State, on, _| {
            if on {
                s.pane_hover = Some(b)
            } else if s.pane_hover == Some(b) {
                s.pane_hover = None
            }
        })
        .on_double_press_tx(move |s: &mut State, tx| {
            set_width(s, None, w);
            save(s);
            tx.instant();
        })
        .on_drag(move |s: &mut State, d, tx| {
            match d.phase {
                Phase::Down => {
                    s.pane_resize = Some(Resize {
                        boundary: b,
                        before: s.pane_widths,
                        width: navigation_width(s, w),
                    });
                }
                Phase::Move => {
                    if let Some(start) = s.pane_resize {
                        set_width(s, Some(start.width + d.dx), w);
                    }
                }
                Phase::Up => {
                    if let Some(start) = s.pane_resize.take() {
                        if d.cancelled() {
                            s.pane_widths = start.before
                        } else {
                            save(s);
                        }
                    }
                }
            }
            tx.instant();
        })
        .on_key(move |s: &mut State, e, tx| {
            let delta = match e.key {
                Key::Left => -16.,
                Key::Right => 16.,
                _ => return false,
            };
            let initial = navigation_width(s, w);
            set_width(s, Some(initial + delta), w);
            save(s);
            tx.instant();
            true
        })
        .child(
            el().absolute(if active || hovered { 2.5 } else { 3.5 }, 0.)
                .size(if active || hovered { 3. } else { 1. }, h)
                .fill(if active {
                    c(crate::ui::accent(s)).alpha(0.75)
                } else if hovered {
                    c(crate::ui::accent(s)).alpha(0.45)
                } else {
                    rune::Color::TRANSPARENT
                })
                .inert(),
        )
}

/// Keep navigation mounted so reversing a toggle continues from its drawn position.
/// One clipped, fixed-width strip prevents notebook labels from reflowing during travel.
pub fn workspace_shell(s: &State, editor: El, w: f32, h: f32, boundary: Boundary) -> El {
    let [rail_width, list_width] = pane_widths(s, w);
    let full = rail_width + list_width;
    let visible = if s.sidebar_collapsed { 0. } else { full };
    let spring = rune::Spring::new(0.26, 0.);
    let nav_height = h - crate::ui::WINDOW_INSET;
    let strip = if s.pane_widths.stacked {
        crate::navigation::stacked(s, full, nav_height)
    } else {
        rune::row()
            .child(crate::navigation::rail(s, rail_width, nav_height))
            .child(crate::navigation::pages(s, list_width, nav_height))
    }.key("navigation-strip").size(full, nav_height)
        .offset(if s.sidebar_collapsed { -full } else { 0. }, 0.)
        .offset_motion(spring);
    let mut navigation = el().key("navigation-viewport").size(visible, h)
        .clip_rounded(0.)
        .child(crate::ui::sidebar_paper(s, full, h))
        .child(strip);
    if s.sidebar_collapsed { navigation = navigation.inert().a11y_hidden(); }
    let area_w = w - visible;
    let (left_w, right_w) = crate::split::split_widths(s, area_w);
    let split_active = right_w > 0.;
    let active_on_right = split_active
        && s.split.as_ref().is_some_and(|sp| sp.active == crate::split::SplitSide::Right);
    let active_w = if active_on_right { right_w } else { left_w };
    let inactive_w = if active_on_right { left_w } else { right_w };
    let nominal_split_w = (area_w * s.split.as_ref().map_or(crate::split::DEFAULT_SPLIT_RATIO, |sp| sp.ratio))
        .round()
        .max(280.);

    // Keep both panes inside one continuous `row()` sharing the exact same `spring`,
    // just like Echo's sidebar: as one pane shrinks, the companion viewport expands
    // pixel-for-pixel beside it with zero gap at every frame.
    let active_col = rune::col()
        .key("editor-column")
        .size(active_w, h)
        .motion(spring)
        .child({
            // Only content is inset. The window clips the outer corners of the sheet.
            let top = crate::ui::editor_content_top(s);
            let mut surface = el().key("editor-surface").size(active_w, h)
                .fill(c(crate::ui::page_surface(s))).clip_rounded(0.)
                .motion(spring);
            let overlay = !s.sidebar_collapsed && s.window_chrome.get().trailing == 0.;
            let header = if overlay { 36. } else { 0. };
            let viewport_top = top + header;
            let content = crate::navigation::switch_surface(
                format!("page-content-{}", s.current), editor.hold_landing_width(),
            ).absolute(0., -header).h(h - top);
            surface = surface.child(el().key("editor-viewport")
                .absolute(0., viewport_top).size(active_w, h - viewport_top)
                .clip_fade(0., if overlay { 10. } else { 0. }, 0., 0.)
                .motion(spring)
                .child(content));
            if overlay {
                surface = surface.child(el().key("editor-top-bar")
                    .absolute(0., 0.).size(active_w, viewport_top).window_drag());
            }
            surface
        })
        .hold_landing_width();

    let mut split_viewport = el()
        .key("split-viewport")
        .size(inactive_w, h)
        .fill(c(crate::ui::page_surface(s)))
        .clip_rounded(0.)
        .motion(spring);
    if split_active {
        let pane_w = inactive_w.max(1.);
        split_viewport = split_viewport.child(
            crate::split::render_inactive_pane(s, pane_w, h)
                .size(pane_w, h)
                .hold_landing_width(),
        );
    } else {
        // Keep an inert zero-width slot mounted so opening/closing glides smoothly from 0 <-> width.
        let _ = nominal_split_w;
        split_viewport = split_viewport.inert().a11y_hidden();
    }

    let mut panes_row = rune::row()
        .key("workspace-panes")
        .size(area_w, h)
        .motion(spring);
    if active_on_right {
        panes_row = panes_row.child(split_viewport).child(active_col);
    } else {
        panes_row = panes_row.child(active_col).child(split_viewport);
    }

    // Keep the split divider mounted at `x = left_w` (which equals `area_w` when closed)
    // on the exact same spring, so the 1px seam rides locked between both panes at every frame.
    let divider_el = if split_active {
        crate::split::split_divider(s, left_w, h, area_w).motion(spring)
    } else {
        el().key("split-view-divider")
            .absolute(area_w - 4., 0.)
            .size(8., h)
            .opacity(0.)
            .motion(spring)
            .inert()
            .a11y_hidden()
    };
    let mut workspace_area = el()
        .key("workspace-area")
        .size(area_w, h)
        .fill(c(crate::ui::page_surface(s)))
        .clip_rounded(0.)
        .motion(spring)
        .child(panes_row)
        .child(divider_el);

    let toolbar = if split_active {
        crate::split::render_unified_toolbar(s, left_w, right_w)
    } else {
        crate::ui::editor_toolbar(s, area_w)
    };
    workspace_area = workspace_area.child(toolbar);

    let mut shell = rune::row().key("app").size(w, h).absolute(0., 0.)
        .motion(spring)
        .child(navigation)
        .child(workspace_area);
    if !s.sidebar_collapsed {
        shell = shell.child(divider(s, boundary, full, h, w).transition(rune::Transition::none()));
    }
    shell
}
