//! Navigation back/forward history and true dual-editable split view.
//! Both left and right panes stay fixed in place; clicking either side immediately
//! transfers full native document/whiteboard editing focus to that pane while
//! preserving scroll and camera positions on both sides.
use crate::{
    doc_core::NoteFormat,
    doc_style,
    icons::{CHEVRON_DOWN, CHEVRON_LEFT, CHEVRON_RIGHT, COLUMNS_2, ico},
    model::{Note, State},
    tokens::{control, radius, text, weight},
    ui::{self, c, label},
};
use echo_board::{Camera, Scene};
use rune::{Color, Cursor, El, Key, Phase, PopupItem, PopupMenu, Tx, col, el, row};
use std::{cell::Cell, rc::Rc};

const MAX_HISTORY: usize = 64;
pub const DEFAULT_SPLIT_RATIO: f32 = 0.50;
const MIN_SPLIT_RATIO: f32 = 0.28;
const MAX_SPLIT_RATIO: f32 = 0.72;
pub const MIN_SPLIT_WINDOW_WIDTH: f32 = 640.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitSide {
    Left,
    Right,
}

impl SplitSide {
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

#[derive(Default, Clone, Debug)]
pub struct NavHistory {
    back: Vec<String>,
    forward: Vec<String>,
    navigating: bool,
}

impl NavHistory {
    pub fn record(&mut self, from: &str, to: &str) {
        if self.navigating || from.is_empty() || from == to {
            return;
        }
        if self.back.last().map(String::as_str) != Some(from) {
            self.back.push(from.to_owned());
            if self.back.len() > MAX_HISTORY {
                self.back.remove(0);
            }
        }
        self.forward.clear();
    }

    fn is_live(notes: &[Note], id: &str, current: &str) -> bool {
        id != current && notes.iter().any(|n| n.id == id && n.notebook != "回收站")
    }

    pub fn can_go_back(&self, notes: &[Note], current: &str) -> bool {
        self.back.iter().rev().any(|id| Self::is_live(notes, id, current))
    }

    pub fn can_go_forward(&self, notes: &[Note], current: &str) -> bool {
        self.forward.iter().rev().any(|id| Self::is_live(notes, id, current))
    }

    pub fn pop_back(&mut self, notes: &[Note], current: &str) -> Option<String> {
        while let Some(id) = self.back.pop() {
            if Self::is_live(notes, &id, current) {
                if !current.is_empty() && self.forward.last().map(String::as_str) != Some(current) {
                    self.forward.push(current.to_owned());
                }
                return Some(id);
            }
        }
        None
    }

    pub fn pop_forward(&mut self, notes: &[Note], current: &str) -> Option<String> {
        while let Some(id) = self.forward.pop() {
            if Self::is_live(notes, &id, current) {
                if !current.is_empty() && self.back.last().map(String::as_str) != Some(current) {
                    self.back.push(current.to_owned());
                }
                return Some(id);
            }
        }
        None
    }

    pub fn set_navigating(&mut self, on: bool) {
        self.navigating = on;
    }

    /// Most recently visited live page other than `current`, ideal default for opening split view.
    pub fn last_visited(&self, notes: &[Note], current: &str) -> Option<String> {
        self.back
            .iter()
            .rev()
            .find(|id| Self::is_live(notes, id, current))
            .cloned()
    }
}

#[derive(Clone, Debug)]
pub struct SplitPane {
    /// Which side currently owns the active full editor (`s.current`, `s.editor`, `s.board`).
    pub active: SplitSide,
    /// The note currently displayed on the opposite (inactive) side.
    pub other_note_id: String,
    /// Right pane width fraction of the editor area.
    pub ratio: f32,
    pub resizing: Option<(f32, f32)>,
    pub divider_hover: bool,
    pub board_pan: [f32; 2],
    pub board_zoom: f32,
    pub board_fitted: bool,
    pub board_drag: Option<[f32; 2]>,
    pub scroll_y: Rc<Cell<f32>>,
}

impl SplitPane {
    pub fn new(other_note_id: String) -> Self {
        Self {
            active: SplitSide::Left,
            other_note_id,
            ratio: DEFAULT_SPLIT_RATIO,
            resizing: None,
            divider_hover: false,
            board_pan: [0., 0.],
            board_zoom: 1.,
            board_fitted: false,
            board_drag: None,
            scroll_y: Rc::new(Cell::new(0.)),
        }
    }

    pub fn set_other_note(&mut self, note_id: String) {
        if self.other_note_id != note_id {
            self.other_note_id = note_id;
            self.board_pan = [0., 0.];
            self.board_zoom = 1.;
            self.board_fitted = false;
            self.board_drag = None;
            self.scroll_y.set(0.);
        }
    }

    pub fn fit_board(&mut self, scene: &Scene, w: f32, h: f32) {
        if scene.items.is_empty() || w <= 24. || h <= 24. {
            self.board_pan = [w * 0.5, h * 0.5];
            self.board_zoom = 1.;
            self.board_fitted = true;
            return;
        }
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for item in &scene.items {
            let [l, t, r, b] = item.extent();
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
        let bw = (max_x - min_x).max(1.);
        let bh = (max_y - min_y).max(1.);
        let pad = 40.;
        let zx = ((w - pad * 2.).max(60.) / bw).min(1.5);
        let zy = ((h - pad * 2.).max(60.) / bh).min(1.5);
        let zoom = zx.min(zy).clamp(0.15, 2.0);
        let cx = (min_x + max_x) * 0.5;
        let cy = (min_y + max_y) * 0.5;
        self.board_zoom = zoom;
        self.board_pan = [w * 0.5 - cx * zoom, h * 0.5 - cy * zoom];
        self.board_fitted = true;
    }

    pub fn camera(&self) -> Camera {
        Camera {
            pan: self.board_pan,
            zoom: self.board_zoom,
        }
    }

    pub fn zoom_at(&mut self, point: [f32; 2], factor: f32) {
        let next = (self.board_zoom * factor).clamp(0.12, 4.0);
        let scale = next / self.board_zoom;
        self.board_pan[0] = point[0] - (point[0] - self.board_pan[0]) * scale;
        self.board_pan[1] = point[1] - (point[1] - self.board_pan[1]) * scale;
        self.board_zoom = next;
    }
}

/// Compute `(left_width, right_width)` of the editor area.
pub fn split_widths(s: &State, total_w: f32) -> (f32, f32) {
    let Some(split) = &s.split else {
        return (total_w, 0.);
    };
    if total_w < MIN_SPLIT_WINDOW_WIDTH {
        return (total_w, 0.);
    }
    let right_raw = (total_w * split.ratio.clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO)).round();
    let min_pane = 280_f32.min(total_w * 0.42);
    let right = right_raw.clamp(min_pane, (total_w - min_pane).max(min_pane));
    (total_w - right, right)
}

/// Width of whichever side currently hosts the active live editor.
pub fn active_pane_width(s: &State, total_w: f32) -> f32 {
    let (left, right) = split_widths(s, total_w);
    if right <= 0. {
        return left;
    }
    match s.split.as_ref().map(|sp| sp.active) {
        Some(SplitSide::Right) => right,
        _ => left,
    }
}

/// Choose a sensible default note to open in the companion pane.
pub fn default_split_target(s: &State) -> Option<String> {
    if let Some(prev) = s.nav_history.last_visited(&s.notes, &s.current) {
        return Some(prev);
    }
    s.notes
        .iter()
        .find(|n| n.notebook == s.book && n.id != s.current)
        .or_else(|| s.notes.iter().find(|n| n.notebook != "回收站" && n.id != s.current))
        .or_else(|| s.note())
        .map(|n| n.id.clone())
}

pub fn toggle_split(s: &mut State, tx: &mut Tx) {
    if s.split.is_some() {
        s.split = None;
        tx.animated();
        return;
    }
    if let Some(target) = default_split_target(s) {
        s.open_in_split(&target);
        tx.animated();
    }
}

pub fn nav_buttons(s: &State) -> El {
    let can_back = s.nav_history.can_go_back(&s.notes, &s.current);
    let can_fwd = s.nav_history.can_go_forward(&s.notes, &s.current);
    let dark = s.theme().is_dark();
    let active_ink = if s.mode == crate::model::WorkspaceMode::Document {
        doc_style::muted(s.theme())
    } else {
        ui::nav_muted(s)
    };
    let hover = if dark {
        c(0xffffff).alpha(0.08)
    } else {
        c(0x000000).alpha(0.05)
    };

    let make = |key: &'static str, title: &'static str, enabled: bool, back: bool| {
        // Rotating an icon creates a GPU-only layer on the Windows startup frame.
        let arrow = if back { &CHEVRON_LEFT } else { &CHEVRON_RIGHT };
        let mut btn = el()
            .key(key)
            .size(control::ICON_BTN_SM, control::ICON_BTN_SM)
            .radius(radius::SM)
            .center()
            .role("button")
            .label(s.tr(title))
            .help(s.tr(title))
            .opacity(if enabled { 1. } else { 0.34 })
            .keeps_text_selection()
            .child(ico(arrow, 14.).color(c(active_ink)));
        if enabled {
            btn = btn
                .cursor(Cursor::Pointer)
                .focusable(true)
                .hover(hover)
                .on_press_tx(move |s: &mut State, tx| {
                    if back {
                        s.go_back(tx);
                    } else {
                        s.go_forward(tx);
                    }
                });
        }
        btn
    };

    row()
        .key("nav-history-controls")
        .h(ui::CHROME_HEIGHT)
        .gap(2.)
        .center_y()
        .child(make("nav-back", "后退 · ⌘[", can_back, true))
        .child(make("nav-forward", "前进 · ⌘]", can_fwd, false))
}

pub fn split_toggle_button(s: &State) -> El {
    let active = s.split.is_some();
    let title = if active {
        s.tr("关闭分屏 · ⌥⌘\\")
    } else {
        s.tr("左右分屏 · ⌥⌘\\")
    };
    let document = s.mode == crate::model::WorkspaceMode::Document;
    if document {
        crate::doc_mode::header_icon_btn(s, "editor-split-toggle", &COLUMNS_2, title, active)
            .on_press_tx(toggle_split)
    } else {
        let icon_color = if active {
            ui::accent(s)
        } else {
            ui::nav_muted(s)
        };
        el().key("editor-split-toggle")
            .size(control::ICON_BTN_MD, control::ICON_BTN_MD)
            .radius(radius::SM)
            .center()
            .fill(if active {
                c(ui::accent_soft(s))
            } else {
                Color::TRANSPARENT
            })
            .hover(ui::nav_hover(s))
            .cursor(Cursor::Pointer)
            .role("button")
            .focusable(true)
            .label(title)
            .help(title)
            .child(ico(&COLUMNS_2, control::ICON_MD).color(c(icon_color)))
            .on_press_tx(toggle_split)
    }
}

pub fn split_divider(s: &State, x: f32, h: f32, total_w: f32) -> El {
    let dark = s.theme().is_dark();
    let active = s.split.as_ref().is_some_and(|sp| sp.resizing.is_some());
    let hovered = s.split.as_ref().is_some_and(|sp| sp.divider_hover);
    let base_rule = if dark {
        c(0xffffff).alpha(0.08)
    } else {
        c(0x000000).alpha(0.075)
    };
    el().key("split-view-divider")
        .absolute(x - 4., 0.)
        .size(8., h)
        .cursor(Cursor::ResizeColumn)
        .role("separator")
        .label(s.tr("调整分屏宽度"))
        .help(s.tr("拖动调整分屏比例 · 双击重置"))
        .focusable(true)
        .on_hover_change(|s: &mut State, on, _| {
            if let Some(sp) = &mut s.split {
                sp.divider_hover = on;
            }
        })
        .on_double_press_tx(|s: &mut State, tx| {
            if let Some(sp) = &mut s.split {
                sp.ratio = DEFAULT_SPLIT_RATIO;
                sp.board_fitted = false;
            }
            tx.instant();
        })
        .on_drag(move |s: &mut State, d, tx| {
            let Some(sp) = &mut s.split else { return };
            match d.phase {
                Phase::Down => {
                    sp.resizing = Some((sp.ratio, total_w.max(1.)));
                }
                Phase::Move => {
                    if let Some((start_ratio, tw)) = sp.resizing {
                        let next = (start_ratio - d.dx / tw).clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO);
                        sp.ratio = next;
                    }
                }
                Phase::Up => {
                    if let Some((start_ratio, _)) = sp.resizing.take()
                        && d.cancelled()
                    {
                        sp.ratio = start_ratio;
                    }
                }
            }
            tx.instant();
        })
        .on_key(|s: &mut State, e, tx| {
            let Some(sp) = &mut s.split else { return false };
            match e.key {
                Key::Left => sp.ratio = (sp.ratio + 0.04).clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO),
                Key::Right => sp.ratio = (sp.ratio - 0.04).clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO),
                _ => return false,
            }
            tx.instant();
            true
        })
        .child(
            el().absolute(if active || hovered { 2.5 } else { 3.5 }, 0.)
                .size(if active || hovered { 3. } else { 1. }, h)
                .fill(if active {
                    c(ui::accent(s)).alpha(0.75)
                } else if hovered {
                    c(ui::accent(s)).alpha(0.45)
                } else {
                    base_rule
                })
                .inert(),
        )
}

fn render_inactive_document(s: &State, note: &Note, w: f32, h: f32) -> El {
    // If both sides show the same document, read the live editing AST so edits mirror immediately.
    let live_doc = (note.id == s.current && s.mode == crate::model::WorkspaceMode::Document)
        .then_some(&s.editor.active.core.doc);
    let fallback;
    let doc_ref = match live_doc.or(note.doc.as_ref()) {
        Some(doc) => doc,
        None => {
            fallback = crate::doc_core::DocDocument::empty();
            &fallback
        }
    };
    let scroll_y = s
        .split
        .as_ref()
        .map(|sp| sp.scroll_y.clone())
        .unwrap_or_else(|| Rc::new(Cell::new(0.)));

    crate::doc_editor::render_readonly_document(s, note, doc_ref, w, h, scroll_y)
}

fn render_inactive_board(s: &State, note: &Note, w: f32, h: f32) -> El {
    let Some(scene) = note.board.as_ref() else {
        return el().size(w, h);
    };
    let split = s.split.as_ref().expect("split pane active");
    let camera = if split.board_fitted {
        split.camera()
    } else {
        let mut temp = split.clone();
        temp.fit_board(scene, w, h);
        temp.camera()
    };
    let note_id = note.id.clone();

    el().key("split-board-viewport")
        .size(w, h)
        .clip_rounded(0.)
        .cursor(Cursor::Default)
        .on_layout_tx(move |s: &mut State, r, tx| {
            let needs_fit = s.split.as_ref().is_some_and(|sp| !sp.board_fitted);
            if needs_fit {
                if let Some(scene) = s
                    .notes
                    .iter()
                    .find(|n| n.id == note_id)
                    .and_then(|n| n.board.as_ref())
                    .cloned()
                {
                    if let Some(sp) = &mut s.split {
                        sp.fit_board(&scene, r[2], r[3]);
                    }
                    tx.instant();
                    return;
                }
            }
            tx.live_only();
        })
        .on_press_tx(|s: &mut State, tx| {
            // Clicking anywhere on the inactive whiteboard immediately activates full whiteboard editing in place!
            s.focus_inactive_split_pane(tx);
        })
        .on_wheel(|s: &mut State, e, tx| {
            let Some(sp) = &mut s.split else { return false };
            sp.board_fitted = true;
            if e.mods.cmd || e.mods.ctrl {
                sp.zoom_at([e.x, e.y], (e.dy * 0.002).exp());
            } else {
                sp.board_pan[0] += e.dx;
                sp.board_pan[1] += e.dy;
            }
            tx.instant();
            true
        })
        .on_magnify(|s: &mut State, e, tx| {
            let Some(sp) = &mut s.split else { return false };
            sp.board_fitted = true;
            sp.zoom_at([e.x, e.y], (1. + e.delta).max(0.1));
            tx.instant();
            true
        })
        .child(crate::board::render_readonly_canvas(s, scene, camera, w, h))
}

/// Render the non-active pane body in place (left or right).
/// Its top area leaves clean room for the unified, never-jumping top toolbar.
pub fn render_inactive_pane(s: &State, w: f32, h: f32) -> El {
    let Some(split) = &s.split else {
        return el().size(0., h);
    };
    let note = s
        .notes
        .iter()
        .find(|n| n.id == split.other_note_id && n.notebook != "回收站");
    let Some(note) = note else {
        return col()
            .key("split-pane")
            .size(w, h)
            .fill(c(ui::page_surface(s)))
            .center()
            .child(label(
                s.tr("分屏页面不可用"),
                text::SM,
                weight::REGULAR,
                ui::theme_muted(s.theme()),
            ));
    };

    let toolbar_h = ui::EDITOR_TOOLBAR_HEIGHT;
    let body_h = (h - toolbar_h).max(1.);
    let body = if note.format == NoteFormat::Document {
        render_inactive_document(s, note, w, body_h)
    } else {
        render_inactive_board(s, note, w, body_h)
    };

    col()
        .key("split-pane")
        .size(w, h)
        .fill(c(ui::page_surface(s)))
        .clip_rounded(0.)
        .child(el().w(w).h(toolbar_h).window_drag())
        .child(body)
}

fn side_note<'a>(s: &'a State, side: SplitSide) -> Option<&'a Note> {
    let sp = s.split.as_ref()?;
    let id = if sp.active == side {
        s.current.as_str()
    } else {
        sp.other_note_id.as_str()
    };
    s.notes.iter().find(|n| n.id == id && n.notebook != "回收站")
}

fn pane_title_picker(s: &State, side: SplitSide, max_w: f32) -> El {
    let is_active = s.split.as_ref().is_some_and(|sp| sp.active == side);
    let Some(note) = side_note(s, side) else {
        return el().w(0.);
    };
    let dark = s.theme().is_dark();
    let ink = doc_style::ink(s.theme());
    let muted = doc_style::muted(s.theme());
    let subtle = doc_style::subtle(s.theme());
    let title = if note.title.trim().is_empty() {
        s.tr("未命名页面")
    } else {
        note.title.trim()
    };
    let book_name = s.book_name(&note.notebook);
    let key = match side {
        SplitSide::Left => "split-picker-left",
        SplitSide::Right => "split-picker-right",
    };
    let icon_color = if is_active { ink } else { subtle };

    row()
        .key(key)
        .h(control::BTN_SM_H)
        .max_w(max_w.max(60.))
        .px(7.)
        .gap(6.)
        .center_y()
        .radius(radius::SM)
        .hover(if dark {
            c(0xffffff).alpha(0.07)
        } else {
            c(0x000000).alpha(0.045)
        })
        .cursor(Cursor::Pointer)
        .role("button")
        .focusable(true)
        .keeps_text_selection()
        .label(format!("{book_name} / {title}"))
        .help(format!("{book_name} · {title}"))
        .child(crate::notebook_icons::page_icon(note.format, 14., icon_color))
        .child(
            label(
                title,
                text::BASE,
                if is_active { weight::MEDIUM } else { weight::REGULAR },
                if is_active { ink } else { muted },
            )
            .shrink()
            .min_w(0.)
            .truncate(),
        )
        .child(ico(&CHEVRON_DOWN, 11.).color(c(subtle)).opacity(if is_active { 0.85 } else { 0.55 }))
        .on_press_tx(move |s: &mut State, tx| {
            let current_id = side_note(s, side).map(|n| n.id.clone());
            let mut menu = PopupMenu::new();
            let mut count = 0usize;
            for n in &s.notes {
                if n.notebook == "回收站" {
                    continue;
                }
                let t = if n.title.trim().is_empty() {
                    s.tr("未命名页面")
                } else {
                    n.title.trim()
                };
                let label_text = format!("{} · {}", s.book_name(&n.notebook), t);
                menu = menu.item(
                    PopupItem::new(n.id.clone(), label_text)
                        .checked(current_id.as_deref() == Some(n.id.as_str())),
                );
                count += 1;
                if count >= 24 {
                    break;
                }
            }
            if count == 0 {
                return;
            }
            tx.popup_menu(menu, key, move |s: &mut State, picked, tx| {
                let Some(id) = picked else { return };
                let active_side = s.split.as_ref().map(|sp| sp.active);
                if active_side == Some(side) {
                    if s.select_note(id) {
                        s.reveal_page_in_tree(id, tx);
                    }
                } else if let Some(sp) = &mut s.split {
                    sp.set_other_note(id.to_owned());
                }
                tx.instant();
            });
        })
}

/// One calm, stationary toolbar spanning both split panes.
/// Global controls (sidebar/search/back/forward on the far left; split/import/new/more
/// on the far right) NEVER jump or swap when focus moves between the left and right panes.
pub fn render_unified_toolbar(s: &State, left_w: f32, right_w: f32) -> El {
    let total_w = left_w + right_w;
    let toolbar_h = ui::EDITOR_TOOLBAR_HEIGHT;
    let control_y = ui::CHROME_CENTER_Y - control::ICON_BTN_MD / 2.;
    let caption = s.window_chrome.get();
    let controls_width = total_w - caption.trailing;
    let muted = ui::nav_muted(s);

    let mut bar = el()
        .key("editor-toolbar")
        .absolute(0., 0.)
        .size(total_w, toolbar_h)
        .window_drag()
        .child(doc_style::toolbar_rule(s, total_w).absolute(0., toolbar_h - 1.));

    // Far-left stationary controls (sidebar toggle + search when collapsed, then back/forward).
    let mut left_cursor = if s.sidebar_collapsed {
        bar = bar
            .child(
                crate::navigation::sidebar_toggle(s)
                    .absolute(crate::platform::CHROME_LEADING, control_y),
            )
            .child(
                crate::navigation::search_button(s)
                    .absolute(crate::platform::CHROME_LEADING + 36., control_y),
            );
        crate::platform::CHROME_LEADING + 72.
    } else {
        10.
    };

    if left_w - left_cursor >= 150. {
        bar = bar.child(nav_buttons(s).absolute(left_cursor, 0.));
        left_cursor += 54.;
    }

    // Left pane title picker (stationary on the left).
    let left_title_max = (left_w - left_cursor - 12.).max(60.);
    bar = bar.child(
        row()
            .absolute(left_cursor, 0.)
            .h(ui::CHROME_HEIGHT)
            .center_y()
            .child(pane_title_picker(s, SplitSide::Left, left_title_max)),
    );

    // Right pane title picker glides smoothly in lockstep with the center divider.
    let right_reserved = 166. + caption.trailing;
    let right_title_max = (right_w - right_reserved - 16.).max(60.);
    bar = bar.child(
        row()
            .key("split-right-header-slot")
            .absolute(left_w + 12., 0.)
            .h(ui::CHROME_HEIGHT)
            .center_y()
            .motion(rune::Spring::new(0.26, 0.))
            .transition(rune::Transition::opacity().springs(rune::SpringPair::new(
                rune::Spring::new(0.22, 0.),
                rune::Spring::new(0.14, 0.),
            )))
            .child(pane_title_picker(s, SplitSide::Right, right_title_max)),
    );

    // Far-right stationary global controls (fixed position & consistent neutral tone regardless
    // of whether the active pane is a document or a whiteboard).
    if s.book_order.contains(&s.book) {
        let action = |key, icon: &'static rune::Icon, title| {
            el().key(key)
                .size(control::ICON_BTN_MD, control::ICON_BTN_MD)
                .radius(radius::SM)
                .center()
                .role("button")
                .label(title)
                .help(title)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .hover(ui::nav_hover(s))
                .child(ico(icon, control::ICON_MD).color(c(muted)))
        };
        let create = action("editor-new-page", &crate::icons::PLUS, s.tr("新建页面"))
            .help(s.tr("新建页面 · ⌘N"))
            .on_press_tx(|s: &mut State, tx| {
                let book = s.book.clone();
                crate::library_ui::open_new_page(s, &book, None, tx);
            });
        let import = action(
            "editor-import-markdown",
            &crate::icons::FOLDER_OPEN,
            s.tr("导入文件"),
        )
        .on_press_tx(crate::import::choose_file);
        bar = bar.child(import.absolute(controls_width - 104., control_y));
        bar = bar.child(create.absolute(controls_width - 72., control_y));
    }

    if let Some(note) = s.note() {
        let split_btn = el()
            .key("editor-split-toggle")
            .size(control::ICON_BTN_MD, control::ICON_BTN_MD)
            .radius(radius::SM)
            .center()
            .fill(c(ui::accent_soft(s)))
            .hover(ui::nav_hover(s))
            .cursor(Cursor::Pointer)
            .role("button")
            .focusable(true)
            .label(s.tr("关闭分屏 · ⌥⌘\\"))
            .help(s.tr("关闭分屏 · ⌥⌘\\"))
            .child(ico(&COLUMNS_2, control::ICON_MD).color(c(ui::accent(s))))
            .on_press_tx(toggle_split);
        bar = bar.child(split_btn.absolute(controls_width - 148., control_y));
        let options = match s.mode {
            crate::model::WorkspaceMode::Document => crate::doc_mode::document_options(s, note),
            crate::model::WorkspaceMode::Whiteboard => crate::board::options(s),
        };
        bar = bar.child(
            el().absolute(controls_width - 40., control_y)
                .size(control::ICON_BTN_MD, control::ICON_BTN_MD)
                .center()
                .child(options),
        );
    }

    if s.document_save_failed || s.pending_document_save.is_some() || s.store.saving_document() {
        let status = s.tr(if s.document_save_failed { "保存失败" } else { "正在保存…" });
        bar = bar.child(
            el().key("save-status")
                .absolute(controls_width - 166., control_y)
                .size(12., control::ICON_BTN_MD)
                .center()
                .label(status)
                .help(status)
                .child(el().size(5., 5.).radius(2.5).fill(c(if s.document_save_failed {
                    if ui::nav_dark(s) { 0xffbdb8 } else { 0xa94740 }
                } else {
                    muted
                }))),
        );
    }

    bar
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_history_tracks_back_forward_and_skips_deleted_pages() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = State::from_root(tmp.path().to_path_buf());
        let a = s.create_doc_note(&s.book.clone(), None);
        let b = s.create_doc_note(&s.book.clone(), None);
        let c = s.create_doc_note(&s.book.clone(), None);
        assert_eq!(s.current, c);
        assert!(s.nav_history.can_go_back(&s.notes, &s.current));
        assert!(!s.nav_history.can_go_forward(&s.notes, &s.current));

        assert_eq!(s.nav_history.pop_back(&s.notes, &c), Some(b.clone()));
        assert_eq!(s.nav_history.pop_back(&s.notes, &b), Some(a.clone()));
        assert_eq!(s.nav_history.pop_forward(&s.notes, &a), Some(b.clone()));

        if let Some(n) = s.notes.iter_mut().find(|n| n.id == c) {
            n.notebook = "回收站".into();
        }
        assert!(!s.nav_history.can_go_forward(&s.notes, &b));
    }

    #[test]
    fn split_pane_transfers_editing_focus_in_place_without_swapping_sides() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = State::from_root(tmp.path().to_path_buf());
        let doc_a = s.create_doc_note(&s.book.clone(), None);
        let board_b = s.create_board(&s.book.clone(), None);
        assert_eq!(s.current, board_b);

        // Open doc_a on the right while editing board_b on the left.
        s.open_in_split(&doc_a);
        assert_eq!(s.split.as_ref().unwrap().active, SplitSide::Left);
        assert_eq!(s.split.as_ref().unwrap().other_note_id, doc_a);

        // Clicking the right pane transfers editing focus to the right pane IN PLACE:
        // left stays board_b, right stays doc_a and is now the active editable document!
        let mut tx = rune::Tx::default();
        s.focus_inactive_split_pane(&mut tx);
        assert_eq!(s.split.as_ref().unwrap().active, SplitSide::Right);
        assert_eq!(s.current, doc_a);
        assert_eq!(s.split.as_ref().unwrap().other_note_id, board_b);
        assert_eq!(s.mode, crate::model::WorkspaceMode::Document);

        // Clicking back to the left pane restores editing on board_b IN PLACE!
        s.focus_inactive_split_pane(&mut tx);
        assert_eq!(s.split.as_ref().unwrap().active, SplitSide::Left);
        assert_eq!(s.current, board_b);
        assert_eq!(s.split.as_ref().unwrap().other_note_id, doc_a);
        assert_eq!(s.mode, crate::model::WorkspaceMode::Whiteboard);
    }

    #[test]
    fn split_document_column_layout_matches_between_active_and_inactive_panes() {
        for pane_w in [360., 460., 580., 660., 740., 900.] {
            let active = crate::doc_editor::doc_column_layout(
                pane_w,
                crate::doc_core::PageWidth::Standard,
                42.,
                true,
                false,
            );
            let inactive = crate::doc_editor::doc_column_layout(
                pane_w,
                crate::doc_core::PageWidth::Standard,
                0.,
                true,
                false,
            );
            assert_eq!(
                active, inactive,
                "active and inactive split panes should share identical column metrics at width {pane_w}"
            );
        }
    }
}
