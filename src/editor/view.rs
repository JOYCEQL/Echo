use crate::doc_style;
use rune::text::doc_text::HitTarget;
use crate::editor_palette::callout_palette_colors;
use crate::{
    doc_core::{
        DocAlign, DocBlock, DocBlockKind, DocCore, DocDocument, DocMark, DocPos, DocPreedit,
        DocSel, EditScope, RichText, TITLE_ID, clamp_utf8, word_at,
    },
    icons::*,
    model::{Note, State},
    ui::{c, font, label},
};
use rune::{
    Align, ClipboardContent, Cursor, El, FileDialogOptions, GrowthSpec, Icon, Ime, Key,
    KeyEvent, MotionIntent, Phase, ScrollSpec, Span, Spring, TextEdit, TextHighlight, TextStyle,
    Tx, col, el, rich, row, text,
};

#[path = "image_block.rs"]
mod image_block;

pub struct RenderState<'a> {
    pub state: &'a State,
    pub editor: SessionView<'a>,
    selection: &'a Selection,
}
pub struct SessionView<'a> {
    pub active: &'a DocSession,
}
impl std::ops::Deref for RenderState<'_> {
    type Target = State;
    fn deref(&self) -> &State {
        self.state
    }
}
fn render_state<'a>(s: &'a State, selection: &'a Selection) -> RenderState<'a> {
    RenderState {
        selection,
        state: s,
        editor: SessionView {
            active: &s.editor.active,
        },
    }
}

impl State {
    pub(crate) fn body_style(&self) -> TextStyle {
        font(BODY_SIZE, 400.).lh(BODY_LINE)
    }
    pub(crate) fn heading_style(&self, level: u8) -> (f32, f32, f32) {
        match level {
            1 => (26., 36.4, 500.),
            2 => (22., 30.8, 500.),
            3 => (20., 28., 500.),
            _ => (18., 25.2, 500.),
        }
    }
}

fn style_lh(style: &TextStyle) -> f32 {
    if style.line_height > 0. {
        style.line_height
    } else {
        style.size * 1.25
    }
}

fn track_rect(el: El, f: impl Fn(&mut State, [f32; 4]) + Clone + 'static) -> El {
    let f2 = f.clone();
    el.on_layout_tx(move |s: &mut State, r, tx| {
        f(s, r);
        tx.live_only();
    })
    .on_drawn_layout_tx(move |s: &mut State, r, tx| {
        f2(s, r);
        tx.live_only();
    })
}
use rune_kit::ScrollBar;
use std::{cell::RefCell, collections::HashMap, time::Instant};

#[derive(Clone)]
pub struct TextBoxMeta {
    drawn_rect: rune::Live<[f32; 4]>,
    pub scale: f32,
    pub align: Align,
    pub rect: [f32; 4],
    pub display_text: String,
    pub spans: Vec<Span>,
    pub style: TextStyle,
    pub max_width: Option<f32>,
    pub raw_len: usize,
    pub preedit_start: usize,
    pub preedit_len: usize,
    preedit_removed: usize,
    pub is_placeholder: bool,
    pub inline_preview: Option<crate::rich_render::InlinePreview>,
}

impl TextBoxMeta {
    fn hit_test(&self, x: f32, y: f32, target: HitTarget) -> usize {
        let images = self.inline_preview.as_ref().map_or(&[][..], |p| p.images.as_slice());
        rune::text::doc_text::hit_test_at(
            &self.display_text, &self.spans, images, self.style, self.max_width, self.align, [x, y], target,
        )
    }
    pub fn raw_to_display(&self, raw_off: usize) -> usize {
        let off = raw_off.min(self.raw_len);
        if let Some(preview) = &self.inline_preview { return preview.raw_to_display(off); }
        if off <= self.preedit_start {
            off
        } else {
            off.max(self.preedit_start + self.preedit_removed) - self.preedit_removed + self.preedit_len
        }
    }

    pub fn display_to_raw(&self, disp_off: usize) -> usize {
        if let Some(preview) = &self.inline_preview { return preview.display_to_raw(disp_off).min(self.raw_len); }
        if disp_off <= self.preedit_start {
            disp_off.min(self.raw_len)
        } else if disp_off < self.preedit_start + self.preedit_len {
            self.preedit_start.min(self.raw_len)
        } else {
            (disp_off - self.preedit_len + self.preedit_removed).min(self.raw_len)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReorderRow {
    before: bool,
    // Sibling insertion anchor and last visible row for the indicator.
    below: Option<(u64, u64)>,
}

#[derive(Clone, Debug)]
pub enum DocDrag {
    Selecting {
        moved: bool,
    },
    ReorderBlock {
        block_id: u64,
        target_block: Option<u64>,
        after: bool,
        moved: bool,
        targets: std::rc::Rc<HashMap<u64, ReorderRow>>,
        pointer: [f32; 2],
    },
}

#[derive(Clone, Debug)]
pub struct DocSlash {
    pub block: u64,
    pub trigger_offset: usize,
    pub trigger: char,
    pub query: String,
    pub selected: usize,
}

#[derive(Clone, Debug)]
pub enum DocPopover {
    BlockMenu { block_id: u64 },
    CalloutStyle { block_id: u64 },
    CodeLang { block_id: u64 },
    HeadingMenu,
    ColorMenu,
    AlignMenu,
    MoreMenu,
    LinkMenu,
}

use crate::insert_menu::{SLASH_CMDS, SlashCmd};

const CODE_LANGS: &[&str] = &[
    "Plain Text",
    "Rust",
    "TypeScript",
    "JavaScript",
    "Python",
    "SQL",
    "JSON",
    "Bash",
    "Markdown",
    "Mermaid",
    "LaTeX",
];

const CALLOUT_EMOJIS: &[&str] = &["💡", "✨", "📌", "⚠️", "🚀", "📘", "❓", "🎯"];
const CALLOUT_PALETTES: &[(&str, &str)] = &[
    ("orange", "暖橙"),
    ("blue", "海蓝"),
    ("green", "翠绿"),
    ("purple", "星紫"),
    ("red", "警示红"),
    ("gray", "静谧灰"),
];

pub struct DocSession {
    pub note_id: String,
    pub core: DocCore,
    pub focused: bool,
    pub(crate) first_page_hint: bool,
    pub typing: bool,
    pub hover_block: Option<u64>,
    pub goal_x: Option<f32>,
    pub(crate) row_index: RefCell<DocumentRowIndex>,
    session_id: u64,
    pub block_rects: HashMap<u64, [f32; 4]>,
    pub text_layouts: RefCell<HashMap<u64, std::rc::Rc<RefCell<TextBoxMeta>>>>,
    pub caret_opacity: rune::Live<f32>,
    caret_drawn_rect: rune::Live<[f32; 4]>,
    pub window_focused: bool,
    caret_epoch: f64,
    caret_selection: Option<DocSel>,
    pub page_rect: Option<[f32; 4]>,
    pub viewport_rect: Option<[f32; 4]>,
    pub drag: Option<DocDrag>,
    pub slash: Option<DocSlash>,
    pub popover: Option<DocPopover>,
    pub copied_block: Option<(u64, Instant)>,
    pub outline_flash: Option<(u64, f64)>,
    pub outline_hover: bool,
    pub editing_cell: Option<(u64, usize, usize, String)>,
    // Native blur callbacks finish after the active cell changes. Keep their editors alive.
    pub cell_inputs: HashMap<String, TextEdit>,
    pub cell_undo_started: bool,
    pub table_selection: Option<crate::doc_tables::CellSelection>,
    image_resize: Option<image_block::Resize>,
    pub table_resize: Option<(u64, usize, Vec<f32>)>,
    pub link_input: TextEdit,
    pub find: Option<crate::doc_find::DocFind>,
}

impl Default for DocSession {
    fn default() -> Self {
        Self {
            note_id: String::new(),
            core: DocCore::new(DocDocument::empty()),
            focused: true,
            first_page_hint: false,
            typing: false,
            hover_block: None,
            goal_x: None,
            row_index: RefCell::default(),
            session_id: 0,
            block_rects: HashMap::new(),
            text_layouts: RefCell::new(HashMap::new()),
            caret_opacity: rune::Live::new(1.),
            caret_drawn_rect: rune::Live::new([0.; 4]),
            window_focused: true,
            caret_epoch: 0.,
            caret_selection: None,
            page_rect: None,
            viewport_rect: None,
            drag: None,
            slash: None,
            popover: None,
            copied_block: None,
            outline_flash: None,
            outline_hover: false,
            editing_cell: None,
            cell_inputs: HashMap::new(),
            cell_undo_started: false,
            table_selection: None,
            image_resize: None,
            table_resize: None,
            link_input: TextEdit::new(""),
            find: None,
        }
    }
}

impl DocSession {
    pub fn text_layout(&self, id: u64) -> Option<TextBoxMeta> {
        let layouts = self.text_layouts.borrow();
        let entry = layouts.get(&id)?;
        if std::rc::Rc::strong_count(entry) == 1 {
            return None;
        }
        let mut meta = entry.borrow().clone();
        meta.rect = meta.drawn_rect.get();
        if meta.max_width.is_some() {
            meta.max_width = Some((meta.rect[2] / meta.scale).max(1.));
        }
        Some(meta)
    }

    pub fn reset_caret_blink(&mut self, now: f64) {
        self.caret_epoch = now;
        self.caret_selection = Some(self.core.sel);
        self.caret_opacity.snap(1.);
    }

    pub fn poll_caret(&mut self, now: f64, enabled: bool, tx: &mut Tx) {
        let r = self.caret_drawn_rect.get();
        let in_view = self
            .viewport_rect
            .is_some_and(|v| r[3] > 0. && r[1] < v[1] + v[3] && r[1] + r[3] > v[1]);
        let active = enabled
            && self.window_focused
            && self.focused
            && self.editing_cell.is_none()
            && self.core.sel.is_collapsed()
            && self.core.block_sel.is_none()
            && in_view
            && self
                .text_layouts
                .borrow()
                .get(&self.core.sel.head.block)
                .is_some_and(|entry| std::rc::Rc::strong_count(entry) > 1);
        if !active {
            self.caret_selection = None;
            self.caret_opacity.snap(0.);
            return;
        }
        if self.caret_selection != Some(self.core.sel) {
            self.reset_caret_blink(now);
        }
        if self.core.preedit.is_some() || self.drag.is_some() {
            self.reset_caret_blink(now);
            return;
        }
        // A discrete timer updates only the caret's Live opacity, never the document view.
        const HALF_PERIOD: f64 = 0.53;
        let elapsed = (now - self.caret_epoch).max(0.);
        let phase = (elapsed / HALF_PERIOD).floor() as u64;
        self.caret_opacity
            .snap(if phase % 2 == 0 { 1. } else { 0. });
        let wait = HALF_PERIOD - elapsed % HALF_PERIOD;
        tx.wake_after(std::time::Duration::from_secs_f64(wait.max(0.001)));
    }

    pub fn load(&mut self, note_id: &str, doc: DocDocument, focus: bool) {
        self.load_core(note_id, DocCore::new(doc), focus);
    }

    pub(crate) fn load_core(&mut self, note_id: &str, core: DocCore, focus: bool) {
        // Memoized rows own live geometry handles. Never share those across sessions.
        static SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        self.session_id = SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.note_id = note_id.to_owned();
        self.core = core;
        self.focused = focus;
        self.first_page_hint = false;
        self.typing = false;
        self.hover_block = None;
        self.goal_x = None;
        self.block_rects.clear();
        self.text_layouts.get_mut().clear();
        self.caret_selection = None;
        self.drag = None;
        self.slash = None;
        self.popover = None;
        self.outline_flash = None;
        self.outline_hover = false;
        self.editing_cell = None;
        self.cell_undo_started = false;
        self.table_selection = None;
        self.table_resize = None;
        self.image_resize = None;
        self.find = None;
    }

    pub fn focus_title_end(&mut self) {
        let len = self.core.doc.title.len();
        self.core.sel = DocSel::caret(DocPos::new(TITLE_ID, len));
        self.core.clear_block_sel();
        self.focused = true;
        self.goal_x = None;
    }

    pub fn commit_cell_edit(&mut self) {
        self.flush_cell_edit();
        self.editing_cell = None;
        self.cell_undo_started = false;
    }

    pub fn flush_cell_edit(&mut self) {
        if let Some((bid, r, c_idx, key)) = &self.editing_cell {
            let ed = &self.cell_inputs[key];
            let (bid, r, c_idx) = (*bid, *r, *c_idx);
            let new_val = crate::doc_tables::cell_markdown(ed);
            let changed = self
                .core
                .block(bid)
                .and_then(|b| match &b.kind {
                    DocBlockKind::Table(t) => t.rows.get(r).and_then(|row| row.get(c_idx)),
                    _ => None,
                })
                .is_some_and(|old| {
                    if old == &new_val { return false; }
                    // Focusing a formatted cell must preserve its original Markdown spelling.
                    if old.contains('`') {
                        let previous = crate::doc_tables::cell_input(old);
                        return previous.text != ed.text || previous.marks() != ed.marks();
                    }
                    true
                });
            if changed {
                if !self.cell_undo_started {
                    self.core.with_undo(|_| {});
                    self.cell_undo_started = true;
                }
                if let Some(b) = self.core.block_mut(bid)
                    && let DocBlockKind::Table(t) = &mut b.kind
                    && let Some(row) = t.rows.get_mut(r)
                    && let Some(cell) = row.get_mut(c_idx)
                {
                    *cell = new_val;
                }
                self.core.dirty = true;
            }
        }
    }

    pub fn filtered_slash_cmds(&self) -> Vec<SlashCmd> {
        let Some(slash) = &self.slash else {
            return Vec::new();
        };
        crate::insert_menu::filtered(&slash.query)
    }

    pub fn caret_window_rect(&self) -> Option<[f32; 4]> {
        let (block, raw_off) = if let Some(pre) = &self.core.preedit {
            (pre.block, pre.offset)
        } else {
            (self.core.sel.head.block, self.core.sel.head.offset)
        };
        let meta = self.text_layout(block)?;
        let disp_off = if let Some(pre) = &self.core.preedit {
            if pre.block == block {
                let pe = pre
                    .cursor
                    .map(|(_, e)| e.min(pre.text.len()))
                    .unwrap_or(pre.text.len());
                meta.preedit_start + pe
            } else {
                meta.raw_to_display(raw_off)
            }
        } else if meta.is_placeholder {
            0
        } else {
            meta.raw_to_display(raw_off)
        };
        let local = rune::text::doc_text::caret_rect(
            &meta.display_text,
            &meta.spans,
            meta.style.clone(),
            meta.max_width,
            meta.align,
            disp_off,
        );
        Some([
            meta.rect[0] + local[0] * meta.scale,
            meta.rect[1] + local[1] * meta.scale,
            local[2].max(1.5) * meta.scale,
            local[3].max(style_lh(&meta.style)) * meta.scale,
        ])
    }

    pub fn selection_anchor_window_rect(&self) -> Option<[f32; 4]> {
        if self.core.sel.is_collapsed() {
            return None;
        }
        let (s, _) = self.core.ordered();
        let meta = self.text_layout(s.block)?;
        let local = rune::text::doc_text::caret_rect(
            &meta.display_text,
            &meta.spans,
            meta.style.clone(),
            meta.max_width,
            meta.align,
            meta.raw_to_display(s.offset),
        );
        Some([
            meta.rect[0] + local[0] * meta.scale,
            meta.rect[1] + local[1] * meta.scale,
            local[2].max(1.5) * meta.scale,
            local[3].max(style_lh(&meta.style)) * meta.scale,
        ])
    }

    /// Only the actual document tail can create a new paragraph; the last mounted
    /// virtual row may be thousands of blocks before it.
    pub fn is_below_last_block(&self, wy: f32) -> bool {
        let Some(last) = self.row_index.borrow().last else { return false; };
        self.unit_rect(last)
            .is_some_and(|r| wy > r[1] + r[3] + 6.)
    }

    fn unit_rect(&self, id: u64) -> Option<[f32; 4]> {
        if let Some(meta) = self.text_layouts.borrow().get(&id)
            && std::rc::Rc::strong_count(meta) > 1
        {
            return Some(meta.borrow().drawn_rect.get());
        }
        self.block_rects.get(&id).copied()
    }

    pub fn hit_test_window(&self, wx: f32, wy: f32) -> DocPos {
        self.hit_test_at(wx, wy, HitTarget::Caret)
    }

    fn hit_test_at(&self, wx: f32, wy: f32, target: HitTarget) -> DocPos {
        if let Some(meta) = self.text_layout(TITLE_ID) {
            let title_bottom = meta.rect[1] + meta.rect[3];
            if wy <= title_bottom + 4. {
                if meta.is_placeholder {
                    return DocPos::new(TITLE_ID, 0);
                }
                let off = meta.hit_test(
                    ((wx - meta.rect[0]) / meta.scale).max(0.),
                    ((wy - meta.rect[1]) / meta.scale)
                        .clamp(0., (meta.rect[3] / meta.scale).max(1.)),
                    target,
                );
                return DocPos::new(TITLE_ID, meta.display_to_raw(off));
            }
        }

        // Only mounted rows can be hit. Preserve document order at shared edges
        // and in gaps even though the geometry maps are not ordered.
        let index = self.row_index.borrow();
        let layouts = self.text_layouts.borrow();
        let hit = self.block_rects.keys().chain(layouts.keys())
            .filter_map(|&id| {
                let order = *index.positions.get(&id)?;
                let [_, y, _, h] = self.unit_rect(id)?;
                let distance = (y - wy).max(wy - y - h).max(0.);
                Some((id, distance, order))
            })
            .min_by(|a,b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
        let Some((id, _, _)) = hit else {
            return DocPos::new(index.first.unwrap_or(TITLE_ID), 0);
        };

        if let Some(meta) = self.text_layout(id) {
            if meta.is_placeholder {
                return DocPos::new(id, 0);
            }
            let lx = ((wx - meta.rect[0]) / meta.scale).max(0.);
            let ly =
                ((wy - meta.rect[1]) / meta.scale).clamp(0., (meta.rect[3] / meta.scale).max(1.));
            let off = meta.hit_test(lx, ly, target);
            return DocPos::new(id, meta.display_to_raw(off));
        }

        DocPos::new(id, 0)
    }

    fn move_vertical_2d(&mut self, down: bool, extend: bool) -> bool {
        let h = self.core.sel.head;
        let gx_win = self
            .goal_x
            .or_else(|| self.caret_window_rect().map(|r| r[0]));

        if let Some(meta) = self.text_layout(h.block) {
            let disp = meta.raw_to_display(h.offset);
            let local_gx = gx_win.map(|x| ((x - meta.rect[0]) / meta.scale).max(0.));
            if !meta.is_placeholder
                && let Some((next_disp, next_local_gx)) = rune::text::doc_text::move_vertical(
                    &meta.display_text,
                    &meta.spans,
                    meta.style.clone(),
                    meta.max_width,
                    meta.align,
                    disp,
                    local_gx,
                    down,
                )
            {
                let next_raw = meta.display_to_raw(next_disp);
                self.goal_x = Some(gx_win.unwrap_or(meta.rect[0] + next_local_gx * meta.scale));
                self.core.set_head(DocPos::new(h.block, next_raw), extend);
                return true;
            }
        }

        let us = self.core.units();
        let Some(idx) = us.iter().position(|u| u.id == h.block) else {
            return false;
        };
        let target = if down {
            us.get(idx + 1)
        } else {
            idx.checked_sub(1).and_then(|k| us.get(k))
        };
        let Some(target) = target else {
            return false;
        };

        let next_pos = if let Some(meta) = self.text_layout(target.id) {
            if meta.is_placeholder {
                DocPos::new(target.id, 0)
            } else {
                let target_x = gx_win
                    .map(|x| ((x - meta.rect[0]) / meta.scale).max(0.))
                    .unwrap_or(0.);
                let target_y = if down {
                    2.0
                } else {
                    (meta.rect[3] / meta.scale - 2.0).max(0.0)
                };
                let off = meta.hit_test(target_x, target_y, HitTarget::Caret);
                DocPos::new(target.id, meta.display_to_raw(off))
            }
        } else {
            let off = if down { 0 } else { self.core.len_of(target.id) };
            DocPos::new(target.id, off)
        };
        self.goal_x = gx_win;
        self.core.set_head(next_pos, extend);
        true
    }

    fn line_edge(&self, end: bool) -> Option<usize> {
        let h = self.core.sel.head;
        let meta = self.text_layout(h.block)?;
        // A virtualized row can be absent or still describe the previous edit.
        // Only a current layout can tell us which part of the paragraph is on this line.
        if self.core.len_of(h.block) != meta.raw_len {
            return None;
        }
        if meta.is_placeholder {
            return Some(0);
        }
        let edge = rune::text::doc_text::line_edge(
            &meta.display_text,
            &meta.spans,
            meta.style,
            meta.max_width,
            meta.align,
            meta.raw_to_display(h.offset),
            end,
        );
        Some(meta.display_to_raw(edge))
    }

    fn move_line_edge(&mut self, end: bool, extend: bool) {
        self.goal_x = None;
        if let Some(edge) = self.line_edge(end) {
            self.core.set_head(DocPos::new(self.core.sel.head.block, edge), extend);
        }
    }

    fn refresh_slash_query(&mut self) {
        let Some(mut slash) = self.slash.take() else {
            return;
        };
        let p = self.core.sel.head;
        if !self.core.sel.is_collapsed()
            || p.block != slash.block
            || p.offset <= slash.trigger_offset
        {
            return;
        }
        let Some(txt) = self.core.text_of(p.block).map(|t| t.text.as_str()) else {
            return;
        };
        let Some(ch) = txt
            .get(slash.trigger_offset..)
            .and_then(|s| s.chars().next())
        else {
            return;
        };
        if ch != slash.trigger {
            return;
        }
        let query_start = slash.trigger_offset + ch.len_utf8();
        if p.offset < query_start || p.offset > txt.len() {
            return;
        }
        let q = &txt[query_start..p.offset];
        if q.contains('\n') || q.contains(' ') || q.chars().count() > 24 {
            return;
        }
        if slash.query != q {
            slash.selected = 0;
        }
        slash.query = q.to_owned();
        let lq = slash.query.trim().to_ascii_lowercase();
        let len = SLASH_CMDS.iter().filter(|cmd| cmd.matches(&lq)).count();
        slash.selected = if len == 0 {
            0
        } else {
            slash.selected.min(len - 1)
        };
        self.slash = Some(slash);
    }

    fn maybe_open_slash(&mut self, typed: &str) {
        if typed != "/" && typed != "、" {
            return;
        }
        if !self.core.sel.is_collapsed() {
            return;
        }
        let p = self.core.sel.head;
        if p.block == TITLE_ID || self.core.is_code(p.block) {
            return;
        }
        let trigger = typed.chars().next().unwrap();
        let trigger_offset = p.offset.saturating_sub(typed.len());
        let ok_prefix = self
            .core
            .text_of(p.block)
            .map(|t| {
                trigger_offset == 0
                    || t.text[..trigger_offset]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_whitespace() || matches!(c, '，' | '。' | ',' | '.'))
            })
            .unwrap_or(false);
        if ok_prefix {
            self.slash = Some(DocSlash {
                block: p.block,
                trigger_offset,
                trigger,
                query: String::new(),
                selected: 0,
            });
        }
    }
}

pub fn sync_to_state(s: &mut State) {
    sync_edit(s, EditScope::Document);
}

fn input_text(s: &mut State, text: &str) {
    let editor = &mut s.editor.active;
    let change = editor.core.insert_for_sync(text);
    editor.typing = true;
    editor.goal_x = None;
    editor.maybe_open_slash(text);
    editor.refresh_slash_query();
    sync_edit(s, change);
}

fn sync_edit(s: &mut State, change: EditScope) {
    if s.mode != crate::model::WorkspaceMode::Document { return; }
    if s.editor.active.first_page_hint && s.editor.active.core.sel.head.block != TITLE_ID {
        s.editor.active.first_page_hint = false;
    }
    if !s.editor.active.note_id.is_empty() && s.editor.active.core.dirty {
        let nid = &s.editor.active.note_id;
        let raw_title = s.editor.active.core.doc.title.text.trim().to_owned();
        let display_title = if raw_title.is_empty() {
            s.tr("无标题文档").to_owned()
        } else {
            raw_title
        };
        let preview = s.editor.active.core.doc.preview_text();
        let preview = if preview.is_empty() {
            s.tr("开始输入正文…").to_owned()
        } else {
            preview
        };
        if let Some(n) = s.notes.iter_mut().find(|n| n.id == *nid) {
            n.title = display_title;
            n.preview = preview;
            s.editor.active.core.sync_document(&mut n.doc, change);
            n.updated = crate::model::now();
            n.stamp = "刚刚".into();
            s.queue_document_save();
            s.editor.active.core.dirty = false;
        }
        if s.editor.active.find.is_some() {
            crate::doc_find::refresh_matches(s, None);
        }
    }
}

pub fn execute_slash_cmd(s: &mut State, cmd_id: &str, tx: &mut Tx) {
    let slash = s.editor.active.slash.take();
    let (target_block, remove_range) = if let Some(sl) = slash {
        let end = s.editor.active.core.sel.head.offset.max(sl.trigger_offset);
        (sl.block, Some(sl.trigger_offset..end))
    } else {
        (s.editor.active.core.sel.head.block, None)
    };

    if cmd_id == "image" {
        if let Some(range) = remove_range {
            s.editor.active.core.with_undo(|core| {
                if let Some(t) = core.text_mut(target_block) {
                    let b = clamp_utf8(&t.text, range.start);
                    let e = clamp_utf8(&t.text, range.end);
                    t.replace(b..e, &RichText::default());
                    core.sel = DocSel::caret(DocPos::new(target_block, b));
                }
            });
        }
        sync_to_state(s);
        let options = FileDialogOptions {
            title: s.tr("选择图片").into(),
            ..Default::default()
        }
        .filter(s.tr("图片"), &["png", "jpg", "jpeg", "webp"]);
        let note_id = s.current.clone();
        tx.open_file(options, move |s: &mut State, result, _| {
            if s.current != note_id {
                return;
            }
            match result {
                Ok(Some(path)) => match std::fs::read(&path) {
                    Ok(bytes) => {
                        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("png");
                        insert_image(s, target_block, &bytes, ext, "无法导入图片");
                    }
                    Err(e) => s.message = Some(format!("{}: {e}", s.tr("无法读取图片"))),
                },
                Err(e) => s.message = Some(format!("{}: {e}", s.tr("无法打开文件选择"))),
                _ => {}
            }
        });
        return;
    }

    s.editor.active.core.with_undo(|core| {
        if let Some(range) = remove_range
            && let Some(t) = core.text_mut(target_block)
        {
            let b = clamp_utf8(&t.text, range.start);
            let e = clamp_utf8(&t.text, range.end);
            t.replace(b..e, &RichText::default());
            core.sel = DocSel::caret(DocPos::new(target_block, b));
        }

        let is_empty_text = target_block != TITLE_ID
            && core.block(target_block).is_some_and(|b| {
                matches!(b.kind, DocBlockKind::Text) && b.text.is_empty() && b.children.is_empty()
            });

        let replace_or_after = |core: &mut DocCore, kind: DocBlockKind| {
            if is_empty_text {
                if matches!(kind, DocBlockKind::Divider | DocBlockKind::Table(_)) {
                    core.turn_into(&[target_block], DocBlockKind::Text);
                    if let Some(b) = core.block_mut(target_block) {
                        b.kind = kind;
                        b.text = RichText::default();
                    }
                    let next = core.doc.new_block(DocBlockKind::Text, "");
                    let nid = core.insert_block_after(target_block, next);
                    core.sel = DocSel::caret(DocPos::new(nid, 0));
                } else {
                    core.turn_into(&[target_block], kind);
                    core.sel = DocSel::caret(DocPos::new(target_block, 0));
                }
            } else if kind.is_container() {
                let child = core.doc.new_block(DocBlockKind::Text, "");
                let cid = child.id;
                let container = core.doc.new_container(kind, child);
                core.insert_block_after(target_block, container);
                core.sel = DocSel::caret(DocPos::new(cid, 0));
            } else if matches!(kind, DocBlockKind::Divider | DocBlockKind::Table(_)) {
                let nb = core.doc.new_block(kind, "");
                let after = core.insert_block_after(target_block, nb);
                let next = core.doc.new_block(DocBlockKind::Text, "");
                let nid = core.insert_block_after(after, next);
                core.sel = DocSel::caret(DocPos::new(nid, 0));
            } else {
                let nb = core.doc.new_block(kind, "");
                let nid = core.insert_block_after(target_block, nb);
                core.sel = DocSel::caret(DocPos::new(nid, 0));
            }
        };

        match cmd_id {
            "text" => {
                core.turn_into(&[target_block], DocBlockKind::Text);
            }
            "h1" => replace_or_after(core, DocBlockKind::Heading { level: 1 }),
            "h2" => replace_or_after(core, DocBlockKind::Heading { level: 2 }),
            "h3" => replace_or_after(core, DocBlockKind::Heading { level: 3 }),
            "bullet" => replace_or_after(core, DocBlockKind::Bullet),
            "ordered" => replace_or_after(core, DocBlockKind::Ordered { start: None }),
            "todo" => replace_or_after(core, DocBlockKind::Todo { done: false }),
            "quote" => {
                if is_empty_text {
                    core.turn_into(&[target_block], DocBlockKind::Quote);
                } else {
                    replace_or_after(core, DocBlockKind::Quote);
                }
            }
            "callout" => {
                let kind = DocBlockKind::Callout {
                    emoji: "💡".into(),
                    palette: "orange".into(),
                };
                if is_empty_text {
                    core.turn_into(&[target_block], kind);
                } else {
                    replace_or_after(core, kind);
                }
            }
            "mermaid" | "math" => replace_or_after(core, DocBlockKind::Code {
                lang: cmd_id.into(), wrap: true,
            }),
            "code" => replace_or_after(
                core,
                DocBlockKind::Code {
                    lang: "Plain Text".into(),
                    wrap: true,
                },
            ),
            "divider" => replace_or_after(core, DocBlockKind::Divider),
            "table" => replace_or_after(core, DocBlockKind::Table(Default::default())),
            "bold" => core.toggle_mark(DocMark::Bold),
            "italic" => core.toggle_mark(DocMark::Italic),
            "underline" => core.toggle_mark(DocMark::Underline),
            "strike" => core.toggle_mark(DocMark::Strike),
            "inline_code" => core.toggle_mark(DocMark::Code),
            _ => {}
        }
    });
    s.editor.active.focused = true;
    s.editor.active.goal_x = None;
    sync_to_state(s);
    tx.animated();
}

pub fn reveal_block_in_view(core: &DocCore, block: u64, tx: &mut Tx) {
    reveal_document_row(core, block, tx);
}

fn reveal_document_row(core: &DocCore, block: u64, tx: &mut Tx) {
    // Container descendants are mounted with their outer virtual row.
    let mut row = block;
    let mut ancestor = block;
    while let Some(parent) = core.parent_of(ancestor) {
        ancestor = parent.id;
        if parent.kind.is_container() {
            row = ancestor;
        }
    }
    tx.scroll_into_view(if row == TITLE_ID {
        "doc-header".to_owned()
    } else {
        format!("doc-blk-{row}")
    });
}

pub fn follow_outline(s: &mut State, heading: u64, tx: &mut Tx) {
    tx.blur();
    let session = &mut s.editor.active;
    session.commit_cell_edit();
    session.table_selection = None;
    session.popover = None;
    session.slash = None;
    session.goal_x = None;
    session.focused = true;
    session.typing = false;
    session.core.go_to_heading(heading);
    session.outline_flash = Some((heading, s.clock + 2.0));
    session.reset_caret_blink(s.clock);
    tx.wake_after(std::time::Duration::from_secs(2));
    reveal_document_row(&session.core, heading, tx);
    reveal_text_caret(s, tx);
    sync_to_state(s);
}

fn reveal_text_caret(s: &State, tx: &mut Tx) {
    let session = &s.editor.active;
    if session.focused
        && session.editing_cell.is_none()
        && (session.core.preedit.is_some() || session.core.sel.is_collapsed())
        && session.core.text_of(session.core.sel.head.block).is_some()
    {
        tx.scroll_into_view_in(s.scroll_key(), "doc-caret");
    }
}

pub fn on_ime(s: &mut State, ev: &Ime, tx: &mut Tx) -> bool {
    if s.mode != crate::model::WorkspaceMode::Document || !s.editor.active.focused {
        return false;
    }
    if s.editor.active.editing_cell.is_some() {
        return false;
    }
    s.editor.active.reset_caret_blink(s.clock);
    let overlays_before = (
        s.editor.active.slash.is_some(),
        !s.editor.active.core.sel.is_collapsed(),
    );
    match ev {
        Ime::Preedit(text, cursor, _) => {
            if text.is_empty() {
                if s.editor.active.core.preedit.take().is_none() {
                    tx.live_only();
                    return true;
                }
            } else {
                let core = &s.editor.active.core;
                let p = core.ordered().0;
                if s.editor.active.typing && core.preedit.as_ref().is_some_and(|previous| {
                    previous.block == p.block && previous.offset == p.offset
                        && previous.text == *text && previous.cursor == *cursor
                }) {
                    tx.live_only();
                    return true;
                }
                s.editor.active.core.preedit = Some(DocPreedit {
                    block: p.block,
                    offset: p.offset,
                    text: text.clone(),
                    cursor: *cursor,
                });
                s.editor.active.typing = true;
            }
            reveal_text_caret(s, tx);
            if overlays_before
                != (
                    s.editor.active.slash.is_some(),
                    !s.editor.active.core.sel.is_collapsed(),
                )
            {
                tx.animated();
            } else {
                tx.instant();
            }
            true
        }
        Ime::Commit(text) => {
            s.editor.active.core.preedit = None;
            if !text.is_empty() {
                if !s.editor.active.core.sel.is_collapsed() || s.editor.active.core.in_block_mode() {
                    s.editor.active.core.break_coalescing();
                }
                input_text(s, text);
            }
            reveal_text_caret(s, tx);
            if overlays_before
                != (
                    s.editor.active.slash.is_some(),
                    !s.editor.active.core.sel.is_collapsed(),
                )
            {
                tx.animated();
            } else {
                tx.instant();
            }
            true
        }
        // This block surface exposes a caret rectangle only. Reconversion ranges
        // belong to native fields which supplied surrounding text to the IME.
        Ime::Select(_) => false,
        Ime::Disabled => {
            if s.editor.active.core.preedit.take().is_some() {
                tx.instant();
            } else {
                tx.live_only();
            }
            true
        }
        Ime::Enabled => {
            tx.live_only();
            true
        }
    }
}

fn insert_image(s: &mut State, target: u64, bytes: &[u8], ext: &str, error_label: &'static str) {
    let src = match s.save_doc_image_bytes(bytes, ext) {
        Ok(src) => src,
        Err(error) => {
            s.message = Some(format!("{}: {error}", s.tr(error_label)));
            return;
        }
    };
    s.editor.active.core.with_undo(|core| {
        let image = core.doc.new_block(DocBlockKind::Image { src, width: None, caption: String::new() }, "");
        let image_id = core.insert_block_after(target, image);
        let next = core.doc.new_block(DocBlockKind::Text, "");
        let next_id = core.insert_block_after(image_id, next);
        core.sel = DocSel::caret(DocPos::new(next_id, 0));
    });
    sync_to_state(s);
}

pub fn on_paste(s: &mut State, content: &ClipboardContent, tx: &mut Tx) {
    if s.mode != crate::model::WorkspaceMode::Document || !s.editor.active.focused {
        return;
    }
    if s.editor.active.editing_cell.is_some() {
        return;
    }
    if let Some(sel) = s.editor.active.table_selection {
        crate::doc_tables::paste(
            s,
            sel.block,
            sel.anchor.0.min(sel.head.0),
            sel.anchor.1.min(sel.head.1),
            content.text(),
        );
        return;
    }
    if let Some(img) = content.image() {
        insert_image(s, s.editor.active.core.sel.head.block, img.png(), "png", "无法粘贴图片");
        return;
    }
    let txt = content.text();
    if !txt.is_empty() {
        if s.editor
            .active
            .core
            .is_code(s.editor.active.core.sel.head.block)
            || s.editor.active.core.sel.head.block == TITLE_ID
        {
            if let Err(error) = s.editor.active.core.paste_markdown_or_text(txt) {
                s.message = Some(format!("无法粘贴：{error}"));
                return;
            }
        } else if let Some(html) = content.html() {
            s.editor
                .active
                .core
                .paste_native(&TextEdit::from_html(html));
        } else {
            if let Err(error) = s.editor.active.core.paste_markdown_or_text(txt) {
                s.message = Some(format!("无法粘贴：{error}"));
                return;
            }
        }
        s.editor.active.typing = true;
        s.editor.active.goal_x = None;
        s.editor.active.slash = None;
        sync_to_state(s);
        reveal_text_caret(s, tx);
    }
}

pub fn key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    let before_pos = s.editor.active.core.sel.head;
    let overlays_before = (
        s.editor.active.slash.is_some(),
        s.editor.active.popover.is_some(),
        !s.editor.active.core.sel.is_collapsed(),
    );
    let handled = key_inner(s, e, tx);
    let overlays_after = (
        s.editor.active.slash.is_some(),
        s.editor.active.popover.is_some(),
        !s.editor.active.core.sel.is_collapsed(),
    );
    if handled && overlays_before != overlays_after {
        tx.animated();
    }
    if handled {
        s.editor.active.reset_caret_blink(s.clock);
    }
    let head = s.editor.active.core.sel.head.block;
    if handled && head != before_pos.block && s.mode == crate::model::WorkspaceMode::Document {
        reveal_document_row(&s.editor.active.core, head, tx);
    }
    if handled && (e.key == Key::Enter || s.editor.active.core.sel.head != before_pos) {
        reveal_text_caret(s, tx);
    }
    handled
}

fn key_inner(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.mode != crate::model::WorkspaceMode::Document {
        return false;
    }
    if crate::doc_tables::key(s, e, tx) {
        return true;
    }
    if s.editor.active.editing_cell.is_some() {
        return false;
    }
    if matches!(s.editor.active.popover, Some(DocPopover::LinkMenu)) {
        if e.key == Key::Escape {
            s.editor.active.popover = None;
            tx.blur();
            return true;
        }
        if e.key == Key::Enter {
            apply_link(s, tx);
            return true;
        }
    }
    if tx.focused().is_some() || !s.editor.active.focused {
        return false;
    }

    if s.editor.active.core.preedit.is_some() {
        if e.key == Key::Escape {
            s.editor.active.core.preedit = None;
            return true;
        }
        // Unhandled command-delete and undo reach the library once the editor declines them.
        if (e.mods.cmd && matches!(e.key, Key::Backspace | Key::Delete)) || e.is_command('z') {
            tx.live_only();
            return true;
        }
        return false;
    }

    if s.editor.active.popover.is_some() && e.key == Key::Escape {
        s.editor.active.popover = None;
        return true;
    }

    if s.editor.active.slash.is_some() {
        let cmds = s.editor.active.filtered_slash_cmds();
        let len = cmds.len().max(1);
        match e.key {
            Key::Up => {
                if !cmds.is_empty() {
                    let next = s
                        .editor
                        .active
                        .slash
                        .as_ref()
                        .map_or(0, |sl| sl.selected.checked_sub(1).unwrap_or(len - 1));
                    if let Some(slash) = s.editor.active.slash.as_mut() {
                        slash.selected = next;
                    }
                    if let Some(cmd) = cmds.get(next) {
                        tx.scroll_into_view(format!("slash-item-{}", cmd.id));
                    }
                }
                tx.instant();
                return true;
            }
            Key::Down => {
                if !cmds.is_empty() {
                    let next = s
                        .editor
                        .active
                        .slash
                        .as_ref()
                        .map_or(0, |sl| (sl.selected + 1) % len);
                    if let Some(slash) = s.editor.active.slash.as_mut() {
                        slash.selected = next;
                    }
                    if let Some(cmd) = cmds.get(next) {
                        tx.scroll_into_view(format!("slash-item-{}", cmd.id));
                    }
                }
                tx.instant();
                return true;
            }
            Key::Enter | Key::Tab if !e.mods.shift => {
                let idx = s.editor.active.slash.as_ref().map_or(0, |sl| sl.selected);
                let picked = cmds.get(idx).map(|c| c.id);
                if let Some(id) = picked {
                    execute_slash_cmd(s, id, tx);
                    return true;
                }
                s.editor.active.slash = None;
                tx.instant();
                if matches!(e.key, Key::Tab) {
                    return true;
                }
            }
            Key::Escape => {
                s.editor.active.slash = None;
                tx.instant();
                return true;
            }
            _ => {}
        }
    }

    // Match Rune's native fields. Windows reports Ctrl as both ctrl and cmd.
    let word = e.mods.alt || (!cfg!(target_os = "macos") && e.mods.ctrl);
    let line = e.mods.cmd && (cfg!(target_os = "macos") || !e.mods.ctrl);
    if e.is_command('z') {
        if !e.mods.shift && !s.editor.active.core.can_undo() {
            return false;
        }
        let changed = if e.mods.shift {
            s.editor.active.core.redo()
        } else {
            s.editor.active.core.undo()
        };
        if changed {
            s.editor.active.goal_x = None;
            s.editor.active.slash = None;
            sync_to_state(s);
            tx.instant();
        }
        return true;
    }
    if e.is_command('y') {
        if s.editor.active.core.redo() {
            s.editor.active.goal_x = None;
            sync_to_state(s);
            tx.instant();
        }
        return true;
    }
    if e.is_command('a') {
        s.editor.active.core.select_all();
        s.editor.active.goal_x = None;
        s.editor.active.slash = None;
        tx.instant();
        return true;
    }
    if e.is_command('b') {
        s.editor.active.core.toggle_mark(DocMark::Bold);
        sync_to_state(s);
        tx.instant();
        return true;
    }
    if e.is_command('i') {
        s.editor.active.core.toggle_mark(DocMark::Italic);
        sync_to_state(s);
        tx.instant();
        return true;
    }
    if e.is_command('u') {
        s.editor.active.core.toggle_mark(DocMark::Underline);
        sync_to_state(s);
        tx.instant();
        return true;
    }
    if e.is_command('x') && e.mods.shift {
        s.editor.active.core.toggle_mark(DocMark::Strike);
        sync_to_state(s);
        tx.instant();
        return true;
    }
    if e.is_command('e') {
        s.editor.active.core.toggle_mark(DocMark::Code);
        sync_to_state(s);
        tx.instant();
        return true;
    }
    if e.is_command('c') {
        let txt = s.editor.active.core.selected_text();
        if !txt.is_empty() {
            tx.copy_rich(s.editor.active.core.clipboard_content());
        }
        return true;
    }
    if e.is_command('x') {
        let txt = s.editor.active.core.selected_text();
        if !txt.is_empty() {
            tx.copy_rich(s.editor.active.core.clipboard_content());
            let change = s.editor.active.core.delete_selection();
            sync_edit(s, change);
            tx.instant();
        }
        return true;
    }
    if e.is_command('v') {
        tx.request_paste();
        return true;
    }
    if e.is_command('d') {
        let bid = s.editor.active.core.sel.head.block;
        if let Some(nid) = s.editor.active.core.duplicate_block(bid) {
            s.editor.active.core.sel = DocSel::caret(DocPos::new(nid, 0));
            sync_to_state(s);
            tx.instant();
        }
        return true;
    }

    match &e.key {
        Key::Escape => {
            if s.editor.active.find.is_some() {
                crate::doc_find::close(s, tx);
                return true;
            }
            if !s.editor.active.core.sel.is_collapsed() || s.editor.active.core.in_block_mode() {
                let p = s.editor.active.core.sel.head;
                s.editor.active.core.sel = DocSel::caret(p);
                s.editor.active.core.clear_block_sel();
            } else {
                s.editor.active.focused = false;
            }
            s.editor.active.popover = None;
            s.editor.active.slash = None;
            tx.instant();
            true
        }
        Key::Enter => {
            s.editor.active.typing = true;
            s.editor.active.goal_x = None;
            s.editor.active.slash = None;
            if e.mods.cmd {
                s.editor.active.core.exit_block_below();
            } else if e.mods.shift {
                s.editor.active.core.soft_break();
            } else {
                s.editor.active.core.enter();
            }
            sync_to_state(s);
            tx.instant();
            true
        }
        Key::Backspace | Key::Delete => {
            let editor = &mut s.editor.active;
            editor.typing = true;
            editor.goal_x = None;
            let forward = e.key == Key::Delete;
            let change = if line && !forward {
                editor.core.delete_to(editor.line_edge(false))
            } else if word {
                editor.core.delete_word(forward)
            } else if forward {
                editor.core.delete_forward()
            } else {
                editor.core.backspace()
            };
            editor.refresh_slash_query();
            sync_edit(s, change);
            tx.instant();
            true
        }
        Key::Tab => {
            let p = s.editor.active.core.sel.head;
            if s.editor.active.core.is_code(p.block) {
                s.editor.active.core.insert_text("    ");
            } else if e.mods.shift {
                s.editor.active.core.outdent_one(p.block);
            } else {
                s.editor.active.core.indent_block(p.block);
            }
            s.editor.active.goal_x = None;
            sync_to_state(s);
            tx.instant();
            true
        }
        Key::Left => {
            s.editor.active.slash = None;
            if line {
                s.editor.active.move_line_edge(false, e.mods.shift);
            } else {
                s.editor.active.goal_x = None;
                s.editor.active.core.move_h(false, word, e.mods.shift);
            }
            tx.instant();
            true
        }
        Key::Right => {
            s.editor.active.slash = None;
            if line {
                s.editor.active.move_line_edge(true, e.mods.shift);
            } else {
                s.editor.active.goal_x = None;
                s.editor.active.core.move_h(true, word, e.mods.shift);
            }
            tx.instant();
            true
        }
        Key::Up => {
            s.editor.active.slash = None;
            if e.mods.cmd {
                s.editor.active.core.set_head(
                    DocPos::new(
                        if s.editor.active.core.include_title {
                            TITLE_ID
                        } else {
                            s.editor.active.core.units()[0].id
                        },
                        0,
                    ),
                    e.mods.shift,
                );
                s.editor.active.goal_x = None;
            } else {
                s.editor.active.move_vertical_2d(false, e.mods.shift);
            }
            tx.instant();
            true
        }
        Key::Down => {
            s.editor.active.slash = None;
            if e.mods.cmd {
                let us = s.editor.active.core.units();
                if let Some(last) = us.last() {
                    let end = s.editor.active.core.len_of(last.id);
                    s.editor
                        .active
                        .core
                        .set_head(DocPos::new(last.id, end), e.mods.shift);
                }
                s.editor.active.goal_x = None;
            } else {
                s.editor.active.move_vertical_2d(true, e.mods.shift);
            }
            tx.instant();
            true
        }
        Key::Home => {
            s.editor.active.move_line_edge(false, e.mods.shift);
            tx.instant();
            true
        }
        Key::End => {
            s.editor.active.move_line_edge(true, e.mods.shift);
            tx.instant();
            true
        }
        Key::Text(txt) if !e.mods.cmd && !e.mods.ctrl => {
            let clean: String = txt
                .chars()
                .filter(|&c| !c.is_control() && c != '\n' && c != '\r' && c != '\t')
                .collect();
            if clean.is_empty() {
                return false;
            }
            input_text(s, &clean);
            tx.instant();
            true
        }
        _ => false,
    }
}

fn extend_drag_selection(session: &mut DocSession, point: [f32; 2]) {
    let Some([_, top, _, height]) = session.viewport_rect else {
        return;
    };
    if height <= 2. {
        return;
    }
    let head = session.hit_test_window(point[0], point[1].clamp(top + 1., top + height - 1.));
    session.core.set_head(head, true);
}

fn scroll_drag_selection(s: &State, d: &mut rune::Drag, tx: &mut Tx) {
    let Some([_, top, _, height]) = s.editor.active.viewport_rect else {
        return;
    };
    if height <= 2. || !s.editor.active.window_focused {
        return;
    }
    let dt = (s.clock as f32 - d.data).clamp(0., 0.05);
    d.data = s.clock as f32;
    let edge = 36_f32.min(height * 0.25);
    let y = (d.window_point()[1] - top).clamp(0., height);
    let speed = 840. * ((y - (height - edge)).max(0.) - (edge - y).max(0.)) / edge;
    let scroll = s.scroll_pos.get();
    let [x, current] = scroll.offset;
    if (speed < 0. && current > 0.) || (speed > 0. && current < scroll.max[1]) {
        tx.scroll_to_instant(
            s.scroll_key(),
            x,
            (current + speed * dt).clamp(0., scroll.max[1]),
        );
        tx.drag_repeat_after(std::time::Duration::from_millis(16));
    }
}

fn handle_doc_stage_drag(s: &mut State, d: &mut rune::Drag, tx: &mut Tx) {
    let before = (
        s.editor.active.popover.is_some(),
        s.editor.active.slash.is_some(),
        !s.editor.active.core.sel.is_collapsed() && s.editor.active.drag.is_none(),
    );
    handle_doc_stage_drag_inner(s, d, tx);
    let after = (
        s.editor.active.popover.is_some(),
        s.editor.active.slash.is_some(),
        !s.editor.active.core.sel.is_collapsed() && s.editor.active.drag.is_none(),
    );
    if before != after {
        tx.animated();
    }
}
fn handle_doc_stage_drag_inner(s: &mut State, d: &mut rune::Drag, tx: &mut Tx) {
    s.editor.active.reset_caret_blink(s.clock);
    match d.phase {
        Phase::Down => {
            d.data = s.clock as f32;
            tx.blur();
            s.editor.active.commit_cell_edit();
            s.editor.active.table_selection = None;
            s.editor.active.focused = true;
            s.editor.active.typing = false;
            s.editor.active.popover = None;
            s.editor.active.slash = None;
            let pt = d.window_point();
            if d.clicks == 1 && s.editor.active.is_below_last_block(pt[1]) {
                let pos = s.editor.active.core.ensure_trailing_empty_paragraph();
                sync_to_state(s);
                s.editor.active.core.clear_block_sel();
                s.editor.active.core.sel = DocSel::caret(pos);
                s.editor.active.core.pending_marks = None;
                s.editor.active.core.preedit = None;
                s.editor.active.goal_x = None;
                s.editor.active.drag = Some(DocDrag::Selecting { moved: false });
                tx.instant();
                return;
            }
            let target = if d.clicks == 2 { HitTarget::Character } else { HitTarget::Caret };
            let pos = s.editor.active.hit_test_at(pt[0], pt[1], target);
            if d.clicks == 2 {
                let rng = s
                    .editor
                    .active
                    .core
                    .text_of(pos.block)
                    .map(|t| word_at(&t.text, pos.offset))
                    .unwrap_or(0..0);
                s.editor.active.core.clear_block_sel();
                s.editor.active.core.sel = DocSel {
                    anchor: DocPos::new(pos.block, rng.start),
                    head: DocPos::new(pos.block, rng.end),
                };
                s.editor.active.drag = Some(DocDrag::Selecting { moved: false });
            } else if d.clicks >= 3 {
                let len = s.editor.active.core.len_of(pos.block);
                if s.editor.active.core.text_of(pos.block).is_some() {
                    s.editor.active.core.clear_block_sel();
                    s.editor.active.core.sel = DocSel {
                        anchor: DocPos::new(pos.block, 0),
                        head: DocPos::new(pos.block, len),
                    };
                } else {
                    s.editor.active.core.block_sel = Some((pos.block, pos.block));
                }
                s.editor.active.drag = Some(DocDrag::Selecting { moved: false });
            } else {
                s.editor.active.core.clear_block_sel();
                s.editor.active.core.sel = DocSel::caret(pos);
                s.editor.active.core.pending_marks = None;
                s.editor.active.core.preedit = None;
                s.editor.active.goal_x = None;
                s.editor.active.drag = Some(DocDrag::Selecting { moved: false });
            }
            tx.instant();
        }
        Phase::Move => {
            if let Some(DocDrag::Selecting { moved }) = &mut s.editor.active.drag
                && (*moved || d.dx.abs() > 2. || d.dy.abs() > 2.)
            {
                *moved = true;
                extend_drag_selection(&mut s.editor.active, d.window_point());
                scroll_drag_selection(s, d, tx);
                tx.instant();
            }
        }
        Phase::Up => {
            if let Some(DocDrag::Selecting { moved }) = s.editor.active.drag {
                if moved && !d.cancelled() {
                    extend_drag_selection(&mut s.editor.active, d.window_point());
                }
                s.editor.active.drag = None;
                s.editor.active.goal_x = None;
                tx.instant();
            }
        }
    }
}

pub fn render_editor(
    s: &State,
    note: &Note,
    width: f32,
    viewport_width: f32,
    leading_inset: f32,
    min_left_gutter: f32,
    height: f32,
) -> El {
    let (doc_col_w, left_pad, right_pad) = doc_column_layout(
        width,
        s.editor.active.core.doc.page_width,
        min_left_gutter,
        s.split.is_some(),
        leading_inset > 0.,
    );

    let selection = Selection::for_view(&s.editor.active.core);
    let mut header = col()
        .w(doc_col_w)
        // Expanded sidebars let the document viewport extend under the title bar.
        .pt(doc_style::PAGE_TOP_INSET + (crate::ui::EDITOR_TOOLBAR_HEIGHT - crate::ui::editor_content_top(s)).max(0.))
        .child(render_title(&render_state(s, &selection), doc_col_w));

    if s.show_welcome_actions && s.onboarding.is_none() && note.id == crate::welcome::DOCUMENT_ID {
        header = header.child(crate::welcome::quick_start(s, doc_col_w));
    }

    let subdocs: Vec<&Note> = crate::page_tree::children_of(s, &note.notebook, Some(&note.id));
    if !subdocs.is_empty() {
        let mut chips = row().w_full().gap(6.).pt(6.).pb(8.).center_y();
        for child in subdocs.into_iter().take(6) {
            let cid = child.id.clone();
            chips = chips.child(
                row()
                    .key(format!("subdoc-chip-{cid}"))
                    .h(crate::tokens::control::BTN_SM_H)
                    .px(crate::tokens::control::BTN_SM_PX)
                    .gap(crate::tokens::control::BTN_SM_GAP)
                    .radius(crate::tokens::radius::SM)
                    .center_y()
                    .fill(c(doc_style::soft(s)))
                    .hover(doc_style::selection(s))
                    .cursor(Cursor::Pointer)
                    .on_press_tx(move |s: &mut State, tx| {
                        tx.blur();
                        s.select_note(&cid);
                        tx.animated();
                    })
                    .child(
                        crate::notebook_icons::page_icon(
                            child.format, crate::tokens::control::BTN_SM_ICON, doc_style::accent(s),
                        ),
                    )
                    .child(
                        label(
                            &child.title,
                            crate::tokens::text::SM,
                            crate::tokens::weight::MEDIUM,
                            doc_style::accent(s),
                        )
                        .truncate(),
                    ),
            );
        }
        header = header.child(chips);
    }

    // Rune's index-built rows create layout/text nodes only around the viewport.
    // Paths identify the source sibling list without searching all preceding blocks.
    let (rows, version) = s.editor.active.row_index.borrow_mut().rows(&s.editor.active.core);
    let count = rows.len();
    let keys = rows.clone();
    let builders = rows.clone();
    let visible = rows.clone();
    let flash_block = s.editor.active.outline_flash.map(|(id, _)| id);
    let find_rev = s.editor.active.find.as_ref().map(|f| f.revision);
    let page_col = track_rect(
        col()
            .key("doc-page-column")
            .w(width)
            .ml(leading_inset)
            .pl(left_pad)
            .pr(right_pad)
            .cursor(Cursor::Text)
            .on_drag(handle_doc_stage_drag)
            .growth(GrowthSpec {
                spring: Spring::NONE,
                ..Default::default()
            })
            .virtual_rows(
                count + 2,
                96.,
                move |_: &State, i| {
                    if i == 0 {
                        "doc-header".into()
                    } else if i == count + 1 {
                        "doc-end".into()
                    } else {
                        keys[i - 1].key.clone().into()
                    }
                },
                move |s: &State, i| {
                    if i == 0 {
                        return header.clone();
                    }
                    if i == count + 1 {
                        return el().h(220.);
                    }
                    let row = &builders[i - 1];
                    let (siblings, idx) = row.resolve(&s.editor.active.core.doc.blocks);
                    render_document_row(&render_state(s, &selection), &siblings[idx], row, doc_col_w)
                },
            )
            .virtual_rows_version((&note.id, version, flash_block, find_rev))
            .on_visible_rows(move |s: &mut State, range| {
                let mut ids = std::collections::HashSet::new();
                if range.contains(&0) {
                    ids.insert(TITLE_ID);
                }
                for i in range {
                    if i == 0 || i > count {
                        continue;
                    }
                    let (list, idx) = visible[i - 1].resolve(&s.editor.active.core.doc.blocks);
                    collect_block_ids(&list[idx], &mut ids);
                }
                s.editor.active.block_rects.retain(|id, _| ids.contains(id));
                // Visible range excludes mounted overscan. Keep geometry for every live row;
                // the row layout handler owns the second reference until it is unmounted.
                s.editor
                    .active
                    .text_layouts
                    .get_mut()
                    .retain(|_, meta| std::rc::Rc::strong_count(meta) > 1);
                false
            }),
        |s, r| {
            s.editor.active.page_rect = Some(r);
        },
    );

    let scroll_pos = s.scroll_pos.clone();
    let doc_scroll = col()
        .key(s.scroll_key())
        .size(viewport_width, height)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_layout_tx(|s: &mut State, r, tx| {
            s.editor.active.viewport_rect = Some(r);
            tx.live_only();
        })
        .on_scroll_offset(move |pos| scroll_pos.set(pos))
        .on_pointer_move_local(move |s: &mut State, p, tx| {
            let was_typing = s.editor.active.typing;
            let prev_hover = s.editor.active.hover_block;
            let locked = s.editor.active.drag.is_some()
                || matches!(s.editor.active.popover, Some(DocPopover::BlockMenu { .. }));
            if locked {
                s.editor.active.typing = false;
                if !was_typing {
                    tx.live_only();
                }
                return;
            }
            let page_r = s.editor.active.page_rect.or(s.editor.active.viewport_rect);
            let next_hover = if let Some([px, _, pw, _]) = page_r {
                if p.window_x >= px + left_pad - 76. && p.window_x <= px + pw + 24. {
                    s.editor
                        .active
                        .block_rects
                        .iter()
                        .filter(|&(&bid, r)| {
                            bid != TITLE_ID
                                && r[3] > 0.
                                && p.window_y >= r[1]
                                && p.window_y <= r[1] + r[3]
                        })
                        .min_by(|(_, a), (_, b)| a[3].total_cmp(&b[3]))
                        .map(|(&bid, _)| bid)
                } else {
                    None
                }
            } else {
                None
            };
            s.editor.active.typing = false;
            s.editor.active.hover_block = next_hover;
            if was_typing || prev_hover != next_hover {
                tx.instant();
            } else {
                tx.live_only();
            }
        })
        .on_hover_change(|s: &mut State, on, tx| {
            if !on
                && s.editor.active.drag.is_none()
                && !matches!(s.editor.active.popover, Some(DocPopover::BlockMenu { .. }))
            {
                if s.editor.active.hover_block.take().is_some() {
                    tx.instant();
                } else {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        })
        .child(page_col);

    let mut root = el()
        .key("doc-editor-stage")
        .size(viewport_width, height)
        .child(doc_scroll.scroll_bar_styled(crate::ui::editor_scrollbar(s.theme())));

    if let Some(overlay) = render_overlays(s, width, height) {
        for item in overlay {
            root = root.child(item);
        }
    }

    root
}

// Compute membership once per view, including folded sections and nested containers.
// Each mounted row uses this same snapshot for its handle, text and background.
enum Selection {
    None,
    Block(u64),
    Text(DocPos, DocPos),
    Range { first: DocPos, last: DocPos, ids: std::collections::HashSet<u64>, blocks: bool },
}

impl Selection {
    fn for_view(core: &DocCore) -> Self {
        let (mut first, mut last, blocks) = match core.block_sel {
            Some((a,b)) if a == b => return Self::Block(a),
            Some((a,b)) => (DocPos::new(a,0), DocPos::new(b,0), true),
            None if core.sel.is_collapsed() => return Self::None,
            None if core.sel.head.block == core.sel.anchor.block => {
                let (a,b) = core.ordered();
                return Self::Text(a,b);
            }
            None => (core.sel.anchor, core.sel.head, false),
        };
        let units = core.units_between(first.block, last.block);
        let Some(start) = units.first() else { return Self::None; };
        if start.id != first.block { std::mem::swap(&mut first, &mut last); }
        let ids = units.iter().map(|unit| unit.id).collect();
        Self::Range { first, last, ids, blocks }
    }
}

fn block_selection_state(s: &RenderState<'_>, id: u64) -> Option<(bool, usize, usize)> {
    let core = &s.editor.active.core;
    match s.selection {
        Selection::Block(block) if *block == id && id != TITLE_ID => Some((true,0,core.len_of(id))),
        Selection::Text(a,b) if id == a.block => {
            let len = core.len_of(id);
            Some((false,a.offset.min(len),b.offset.min(len)))
        }
        Selection::Range { first, last, ids, blocks } if ids.contains(&id) && !(*blocks && id == TITLE_ID) => {
            let len = core.len_of(id);
            let start = if id == first.block { first.offset.min(len) } else { 0 };
            let end = if !blocks && id == last.block { last.offset.min(len) } else { len };
            Some((true,start,end))
        }
        _ => None,
    }
}

// Composition replaces the selection only in the rendered text until the IME commits.
fn composition_text<'a>(
    s: &RenderState<'_>, id: u64, text: &'a RichText,
) -> (std::borrow::Cow<'a, RichText>, std::ops::Range<usize>) {
    if s.editor.active.core.preedit.is_some()
        && let Some((_, start, end)) = block_selection_state(s, id)
        && start < end
    {
        let mut visible = text.clone();
        visible.replace(start..end, &RichText::default());
        return (std::borrow::Cow::Owned(visible), start..end);
    }
    (std::borrow::Cow::Borrowed(text), 0..0)
}

fn build_display_and_spans(
    s: &RenderState<'_>,
    id: u64,
    rich_text: &RichText,
    placeholder: &str,
    placeholder_color: u32,
    base_size: f32,
    code_lang: Option<&str>,
) -> (String, Vec<Span>, bool, usize, usize) {
    let code_spans = |lang: &str, source: &str| {
        doc_style::syntax(s.theme()).spans(&rune_kit::syntax::highlight(Some(lang), source), 0)
    };
    let pre = s
        .editor
        .active
        .core
        .preedit
        .as_ref()
        .filter(|p| p.block == id && !p.text.is_empty());

    if rich_text.is_empty() && pre.is_none() {
        let ph_sp = Span::new(0, placeholder.len()).color(c(placeholder_color));
        return (
            placeholder.to_owned(),
            if placeholder.is_empty() {
                Vec::new()
            } else {
                vec![ph_sp]
            },
            true,
            0,
            0,
        );
    }

    let (out, mut spans, placeholder, pre_start, pre_len) = if let Some(p) = pre {
        let off = p.offset.min(rich_text.text.len());
        let mut out = String::with_capacity(rich_text.text.len() + p.text.len());
        out.push_str(&rich_text.text[..off]);
        out.push_str(&p.text);
        out.push_str(&rich_text.text[off..]);
        let plen = p.text.len();

        let plen_u = plen as u32;
        let off_u = off as u32;
        let mut spans = if let Some(lang) = code_lang {
            code_spans(lang, &out)
        } else {
            rich_text
                .to_rune_spans(base_size, s.theme(), doc_style::accent(s))
                .into_iter()
                .map(|mut sp| {
                    if sp.start >= off_u {
                        sp.start += plen_u;
                        sp.end += plen_u;
                    } else if sp.end > off_u {
                        sp.end += plen_u;
                    }
                    sp
                })
                .collect::<Vec<_>>()
        };
        spans.push(Span::new(off, off + plen).underline(c(doc_style::accent(s))));
        (out, spans, false, off, plen)
    } else {
        let spans = if let Some(lang) = code_lang {
            code_spans(lang, &rich_text.text)
        } else {
            rich_text.to_rune_spans(base_size, s.theme(), doc_style::accent(s))
        };
        (rich_text.text.clone(), spans, false, 0, 0)
    };
    if let Some(sl) = &s.editor.active.slash
        && sl.block == id
    {
        let end = s.editor.active.core.sel.head.offset;
        spans.push(
            Span::new(sl.trigger_offset, end)
                .color(c(doc_style::accent(s)))
                .bg(c(doc_style::soft(s)), 3.),
        );
    }
    (out, spans, placeholder, pre_start, pre_len)
}

fn render_text_with_caret(
    s: &RenderState<'_>,
    block: Option<&DocBlock>,
    style: TextStyle,
    max_w: f32,
    text_color: u32,
    placeholder: &str,
    placeholder_color: u32,
    caret_color: u32,
) -> El {
    // The row already resolved its block. The title lives directly on the document.
    let (id, rich_text, alignment) = match block {
        Some(b) => (b.id, &b.text, b.align),
        None => (TITLE_ID, &s.editor.active.core.doc.title, DocAlign::Left),
    };
    let align = match alignment {
        DocAlign::Center => Align::Center,
        DocAlign::Right => Align::End,
        DocAlign::Left => Align::Start,
    };
    let (code_lang, wraps) = match block.map(|b| &b.kind) {
        Some(DocBlockKind::Code { lang, wrap }) => (Some(lang.as_str()), *wrap),
        _ => (None, true),
    };
    let layout_width = wraps.then_some(max_w);
    let base_size = style.size;
    let raw_len = rich_text.len();
    let (visible_text, removed) = composition_text(s, id, rich_text);
    let rich_text = visible_text.as_ref();
    let placeholder = if removed.is_empty() { placeholder } else { "" };
    let (display_text, spans, is_placeholder, pre_start, pre_len) = build_display_and_spans(
        s,
        id,
        rich_text,
        placeholder,
        placeholder_color,
        base_size,
        code_lang,
    );

    let editing = s.editor.active.focused &&
        (s.editor.active.core.sel.head.block == id || block_selection_state(s, id).is_some());
    let mut inline_error = None;
    let inline_preview = if code_lang.is_none() && !is_placeholder && pre_len == 0 && !editing {
        match crate::rich_render::inline_preview(s, rich_text, style.size, text_color, max_w) {
            Ok(preview) => preview,
            Err(e) => { inline_error = Some(e); None }
        }
    } else { None };
    let (display_text, spans) = if let Some(preview) = &inline_preview {
        let spans = spans.into_iter().filter_map(|mut span| {
            span.start = preview.raw_to_display(span.start as usize) as u32;
            span.end = preview.raw_to_display(span.end as usize) as u32;
            (span.start < span.end).then_some(span)
        }).collect::<Vec<_>>();
        (preview.text.clone(), spans)
    } else { (display_text, spans) };

    let existing = s.editor.active.text_layouts.borrow().get(&id).cloned();
    let drawn_rect = existing
        .as_ref()
        .map(|m| m.borrow().drawn_rect.clone())
        .unwrap_or_else(|| rune::Live::new([0.; 4]));
    let next_meta = TextBoxMeta {
        drawn_rect: drawn_rect.clone(),
        scale: 1.,
        align,
        rect: [0.; 4],
        display_text: display_text.clone(),
        spans: spans.clone(),
        style: style.clone(),
        max_width: layout_width,
        inline_preview: inline_preview.clone(),
        raw_len,
        preedit_start: if removed.is_empty() { pre_start } else { removed.start },
        preedit_len: pre_len,
        preedit_removed: removed.len(),
        is_placeholder,
    };
    let meta = match existing {
        Some(entry) => {
            *entry.borrow_mut() = next_meta;
            entry
        }
        None => std::rc::Rc::new(RefCell::new(next_meta)),
    };

    // Text changes independently of its box size. Refresh content on every build,
    // while Rune publishes the actual drawn position on every scroll/animation frame.
    s.editor
        .active
        .text_layouts
        .borrow_mut()
        .insert(id, meta.clone());
    let mut tel = rich(display_text.clone(), spans.clone())
        .key(format!("doc-text-{id}"))
        .font(style.clone())
        .align(align)
        .w(max_w)
        .color(c(text_color))
        .drawn_rect_into(&drawn_rect);
    tel = tel.on_layout_tx(move |s: &mut State, _, tx| {
        if s.editor.active.core.block(id).is_some() || id == crate::doc_core::TITLE_ID {
            let session = &mut s.editor.active;
            session.text_layouts.borrow_mut().insert(id, meta.clone());
        }
        tx.live_only();
    });

    if wraps {
        tel = tel.wrap();
    }
    if let Some(preview) = &inline_preview {
        tel = tel.inline_images(&preview.images);
    }

    if !is_placeholder {
        for (r, m) in rich_text.iter_spans() {
            if m.strike {
                let rs = if pre_len > 0 && r.start >= pre_start {
                    r.start + pre_len
                } else {
                    r.start
                };
                let re = if pre_len > 0 && r.end >= pre_start {
                    r.end + pre_len
                } else {
                    r.end
                };
                let (rs, re) = if let Some(p) = &inline_preview { (p.raw_to_display(rs), p.raw_to_display(re)) } else { (rs, re) };
                tel = tel.strike(rs, re, None);
            }
        }
    }

    if let Some(find) = &s.editor.active.find
        && !is_placeholder
    {
        let dark = s.theme().is_dark();
        let other_fill = if dark {
            c(0xf5c451).alpha(0.24)
        } else {
            c(0xf7c948).alpha(0.32)
        };
        let active_fill = if dark {
            c(0xffa73b).alpha(0.55)
        } else {
            c(0xff9f1a).alpha(0.50)
        };
        for (idx, m) in find.matches_in_block(id) {
            let map = |raw: usize| {
                let with_pre = if pre_len > 0 && raw > pre_start {
                    raw + pre_len
                } else {
                    raw
                };
                if let Some(p) = &inline_preview {
                    p.raw_to_display(with_pre)
                } else {
                    with_pre
                }
            };
            let da = map(m.start);
            let db = map(m.end);
            if da < db {
                tel = tel.text_highlight(TextHighlight::new(
                    da..db,
                    if idx == find.active { active_fill } else { other_fill },
                ));
            }
        }
    }

    if s.editor.active.focused && !is_placeholder && s.editor.active.core.preedit.is_none() {
        if let Some((_, raw_a, raw_b)) = block_selection_state(s, id) {
            let da = if raw_a <= pre_start {
                raw_a
            } else {
                raw_a + pre_len
            };
            let db = if raw_b <= pre_start {
                raw_b
            } else {
                raw_b + pre_len
            };
            if da < db {
                tel = tel.text_highlight(TextHighlight::new(
                    da..db,
                    doc_style::selection(s),
                ));
            }
        }
    }

    let mut container = el().key(format!("tb-{id}")).w(max_w).child(tel);
    if let Some(error) = inline_error {
        container = col().w(max_w).child(container).child(
            label(error, crate::tokens::text::XS, crate::tokens::weight::REGULAR, s.theme().choose(0xb84034, 0xff9385)).wrap());
    }

    if let Some(slash) = &s.editor.active.slash
        && slash.block == id
    {
        // Anchor to the trigger, not the advancing query caret. This node is measured
        // with the freshly rendered text, including wrapping and alignment.
        let anchor = rune::text::doc_text::caret_rect(
            &display_text, &spans, style.clone(), layout_width, align, slash.trigger_offset,
        );
        container = container.child(el().key("doc-slash-anchor")
            .absolute(anchor[0], anchor[1])
            .size(1.8, anchor[3].max(style_lh(&style)))
            .motion(Spring::NONE).inert().a11y_hidden());
    }

    let core = &s.editor.active.core;
    let input_block = core.preedit.as_ref().map_or(core.sel.head.block, |pre| pre.block);
    // macOS enables composition only while the focused editor exposes an IME area.
    // A text selection still needs that area before the first phonetic keystroke.
    if s.editor.active.focused && !s.query.focused && s.editor.active.editing_cell.is_none()
        && input_block == id
    {
        let disp_caret = if let Some(p) = s
            .editor
            .active
            .core
            .preedit
            .as_ref()
            .filter(|p| p.block == id)
        {
            p.offset.min(rich_text.len())
                + p.cursor
                    .map(|(_, e)| e.min(p.text.len()))
                    .unwrap_or(p.text.len())
        } else if is_placeholder {
            0
        } else {
            let raw = s.editor.active.core.sel.head.offset.min(rich_text.len());
            if pre_len > 0 && raw > pre_start {
                raw + pre_len
            } else {
                raw
            }
        };
        let cr = rune::text::doc_text::caret_rect(
            &display_text,
            &spans,
            style.clone(),
            layout_width,
            align,
            disp_caret,
        );
        let lh = cr[3].max(style_lh(&style));
        let mut caret = el()
            .key("doc-caret")
            .drawn_rect_into(&s.editor.active.caret_drawn_rect)
            .absolute(cr[0].max(0.), cr[1].max(0.))
            .size(1.8, lh)
            .radius(0.9)
            .motion(Spring::NONE)
            .motion_intent(MotionIntent::TYPING)
            .ime_cursor();
        if core.preedit.is_some() {
            caret = caret.fill(c(caret_color));
        } else if core.sel.is_collapsed() && !core.in_block_mode() {
            caret = caret.fill(c(caret_color)).live_opacity(&s.editor.active.caret_opacity);
        }
        container = container.child(caret);
    }

    container
}

fn render_title(s: &RenderState<'_>, doc_col_w: f32) -> El {
    let style = font(30., 600.).lh(46.);
    let title_box = render_text_with_caret(
        s,
        None,
        style,
        doc_col_w,
        doc_style::ink(s.theme()),
        s.tr("请输入标题"),
        if s.editor.active.first_page_hint { doc_style::muted(s.theme()) } else { s.theme().choose(0xbbbfc4, 0x9297a3) },
        doc_style::accent(s),
    );

    track_rect(el().key("doc-title").w(doc_col_w).pb(8.), |s, r| {
        s.editor.active.block_rects.insert(TITLE_ID, r);
    })
    .child(title_box)
}

// Structured document metrics, in logical points. Marker shapes have
// their own optical anchors; a wide ordered number only widens its own item.
const BODY_SIZE: f32 = 16.;
const BODY_LINE: f32 = 26.;
const LIST_MARKER: f32 = 24.;
const BLOCK_INDENT: f32 = 25.;

#[derive(Clone, Copy)]
struct ListMetrics {
    number: u32,
    gap: f32,
}

fn ordered_label(number: u32, depth: usize) -> String {
    match depth % 3 {
        0 => format!("{number}."),
        1 => format!(
            "{}.",
            (b'a' + ((number.saturating_sub(1)) % 26) as u8) as char
        ),
        _ => format!("{number})"),
    }
}

fn list_metrics(list: &[DocBlock]) -> Vec<ListMetrics> {
    let mut number = 0u32;
    list.iter().map(|block| {
        number = match block.kind {
            DocBlockKind::Ordered { start } => start.unwrap_or(number.saturating_add(1)),
            _ => 0,
        };
        ListMetrics { number, gap: 0. }
    }).collect()
}

#[derive(Default)]
pub(crate) struct DocumentRowIndex {
    shape: Vec<RowShape>,
    version: u64,
    rows: std::rc::Rc<Vec<DocumentRow>>,
    positions: HashMap<u64, usize>,
    first: Option<u64>,
    last: Option<u64>,
}

// Only these properties affect visibility, paths, numbering and spacing. The
// position map includes nested text units even when their parent is one row.
#[derive(PartialEq, Hash)]
struct RowShape {
    id: u64,
    kind: std::mem::Discriminant<DocBlockKind>,
    children: usize,
    heading: Option<(u8, bool)>,
    start: Option<u32>,
}

impl RowShape {
    fn of(block: &DocBlock) -> Self {
        Self {
            id: block.id,
            kind: std::mem::discriminant(&block.kind),
            children: block.children.len(),
            heading: match block.kind {
                DocBlockKind::Heading { level } => Some((level, block.folded)),
                _ => None,
            },
            start: match block.kind {
                DocBlockKind::Ordered { start } => start,
                _ => None,
            },
        }
    }
}

impl DocumentRowIndex {
    pub(crate) fn cacheable(&self) -> bool {
        (128..=16_384).contains(&self.shape.len())
    }

    fn rows(&mut self, core: &DocCore) -> (std::rc::Rc<Vec<DocumentRow>>, u64) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        fn update(list: &[DocBlock], shape: &mut Vec<RowShape>, cursor: &mut usize) -> bool {
            let mut changed = false;
            for block in list {
                let row = RowShape::of(block);
                match shape.get_mut(*cursor) {
                    Some(saved) if *saved == row => {}
                    Some(saved) => { *saved = row; changed = true; }
                    None => { shape.push(row); changed = true; }
                }
                *cursor += 1;
                if !block.children.is_empty() {
                    changed |= update(&block.children, shape, cursor);
                }
            }
            changed
        }
        let blocks = &core.doc.blocks;
        let mut cursor = 0;
        if update(blocks, &mut self.shape, &mut cursor) || cursor != self.shape.len() {
            self.shape.truncate(cursor);
            let mut hash = DefaultHasher::new();
            self.shape.hash(&mut hash);
            self.version = hash.finish();
            self.rows = std::rc::Rc::new(document_rows(blocks));
            self.positions.clear();
            self.first = None;
            self.last = None;
            for unit in core.units().into_iter().filter(|u| u.id != TITLE_ID) {
                self.first.get_or_insert(unit.id);
                self.last = Some(unit.id);
                self.positions.insert(unit.id, self.positions.len());
            }
        }
        (self.rows.clone(), self.version)
    }
}

struct DocumentRow {
    key: String,
    list: ListMetrics,
    path: Vec<usize>,
}

impl DocumentRow {
    fn resolve<'a>(&self, blocks: &'a [DocBlock]) -> (&'a [DocBlock], usize) {
        let mut list = blocks;
        for &index in &self.path[..self.path.len() - 1] {
            list = &list[index].children;
        }
        (
            list,
            *self.path.last().expect("document row has a block path"),
        )
    }
}

fn document_rows(blocks: &[DocBlock]) -> Vec<DocumentRow> {
    fn walk(list: &[DocBlock], path: &mut Vec<usize>, out: &mut Vec<DocumentRow>) {
        let metrics = list_metrics(list);
        let mut hidden: Option<u8> = None;
        for (i, block) in list.iter().enumerate() {
            if let Some(level) = hidden {
                match block.kind {
                    DocBlockKind::Heading { level: next } if next <= level => hidden = None,
                    _ => continue,
                }
            }
            path.push(i);
            out.push(DocumentRow {
                key: format!("doc-blk-{}", block.id),
                path: path.clone(),
                list: metrics[i],
            });
            if let DocBlockKind::Heading { level } = block.kind
                && block.folded
            {
                hidden = Some(level);
            } else if !block.kind.is_container() && !block.children.is_empty() {
                walk(&block.children, path, out);
            }
            path.pop();
        }
    }
    let mut rows = Vec::new();
    walk(blocks, &mut Vec::new(), &mut rows);
    let mut previous_bottom: Option<f32> = None;
    for row in &mut rows {
        let (siblings, i) = row.resolve(blocks);
        let (top, bottom) = margins_for(&siblings[i].kind);
        row.list.gap = previous_bottom.map_or(0., |previous| previous.max(top));
        previous_bottom = Some(bottom);
    }
    rows
}

fn collect_block_ids(block: &DocBlock, ids: &mut std::collections::HashSet<u64>) {
    ids.insert(block.id);
    for child in &block.children {
        collect_block_ids(child, ids);
    }
}

fn render_block_list(
    s: &RenderState<'_>,
    list: &[DocBlock],
    depth: usize,
    doc_col_w: f32,
    in_container: bool,
) -> Vec<(u64, El)> {
    let mut out = Vec::new();
    let mut hide_below: Option<u8> = None;
    let mut metrics = list_metrics(list);
    let mut previous_bottom: Option<f32> = None;

    for (idx, b) in list.iter().enumerate() {
        if let Some(lvl) = hide_below {
            match b.kind {
                DocBlockKind::Heading { level } if level <= lvl => hide_below = None,
                _ => continue,
            }
        }
        let (top, bottom) = margins_for(&b.kind);
        metrics[idx].gap = previous_bottom.map_or(if depth > 0 { 8. } else { 0. }, |previous| previous.max(top));
        previous_bottom = Some(bottom);
        let row = render_block_node(s, b, metrics[idx], depth, doc_col_w, in_container);
        out.push((b.id, row));
        if let DocBlockKind::Heading { level } = b.kind
            && b.folded
        {
            hide_below = Some(level);
        } else if !b.kind.is_container() && !b.children.is_empty() {
            out.extend(render_block_list(
                s,
                &b.children,
                depth + 1,
                doc_col_w,
                in_container,
            ));
        }
    }
    out
}

fn margins_for(kind: &DocBlockKind) -> (f32, f32) {
    match kind {
        DocBlockKind::Heading { level: 1 } => (26., 10.),
        DocBlockKind::Heading { level: 2 } => (22., 8.),
        DocBlockKind::Heading { level: 3 } => (20., 8.),
        DocBlockKind::Heading { .. } => (18., 8.),
        DocBlockKind::Callout { .. } | DocBlockKind::Code { .. } => (16., 16.),
        DocBlockKind::Table(_) => (14., 0.),
        _ => (8., 8.),
    }
}

fn align_wrap(inner: El, avail_w: f32, align: DocAlign) -> El {
    match align {
        DocAlign::Left => inner.w(avail_w),
        DocAlign::Center => row().w(avail_w).justify_center().child(inner),
        DocAlign::Right => row().w(avail_w).justify_end().child(inner),
    }
}

// Static paragraphs and list items share their Rune subtree across keystrokes.
// Keep the live input row and controls out of this cache. In particular, IME
// composition and inline formula readiness can change without changing the text.
fn render_document_row(s: &RenderState<'_>, b: &DocBlock, row: &DocumentRow, width: f32) -> El {
    let editor = s.editor.active;
    let depth = row.path.len() - 1;
    let build = || render_block_node(s, b, row.list, depth, width, false);
    if !matches!(b.kind, DocBlockKind::Text | DocBlockKind::Bullet | DocBlockKind::Ordered { .. })
        || b.text.text.contains('$')
        || editor.first_page_hint
        || editor.core.sel.head.block == b.id
        || editor.core.preedit.as_ref().is_some_and(|pre| pre.block == b.id)
        || editor.hover_block == Some(b.id)
        || editor.slash.as_ref().is_some_and(|sl| sl.block == b.id)
        || matches!(editor.popover, Some(DocPopover::BlockMenu { block_id }) if block_id == b.id)
        || matches!(editor.drag, Some(DocDrag::ReorderBlock { .. }))
        || block_selection_state(s, b.id).is_some()
        || editor.outline_flash.is_some_and(|(id, _)| id == b.id)
        || editor.find.as_ref().is_some_and(|f| f.has_matches_in(b.id))
    {
        return build();
    }
    let version = (
        editor.session_id, width.to_bits(), depth, row.list.gap.to_bits(), row.list.number,
        std::mem::discriminant(&b.kind), b.align, &b.text, &b.bg,
        s.theme().is_dark(), s.language.is_english(), doc_style::accent(s),
    );
    rune::memo(&row.key, version, build)
}

fn render_block_node(
    s: &RenderState<'_>,
    b: &DocBlock,
    list: ListMetrics,
    depth: usize,
    doc_col_w: f32,
    in_container: bool,
) -> El {
    let bid = b.id;
    let indent = ((depth.min(6) as f32) * BLOCK_INDENT).min((doc_col_w - 96.).max(0.));
    let mt = list.gap;
    let avail_w = (doc_col_w - indent).max(1.);

    let mut wrapper = col()
        .key(format!("doc-blk-{bid}"))
        .w(doc_col_w)
        .pl(indent)
        .pt(mt);
    if !in_container {
        wrapper = track_rect(wrapper, move |s, r| {
            s.editor.active.block_rects.insert(bid, r);
        });
    }

    if let Some((multi_block, _, _)) = block_selection_state(s, bid)
        && (multi_block || !b.kind.has_text())
        && !(matches!(b.kind, DocBlockKind::Image { .. })
            && s.editor.active.core.block_sel == Some((bid, bid)))
        && s.editor.active.focused
    {
        wrapper = wrapper.fill(c(doc_style::accent(s)).alpha(0.08)).radius(6.);
    }

    let outline_flashed = s
        .editor
        .active
        .outline_flash
        .is_some_and(|(id, until)| id == bid && s.clock < until);
    let body = render_block_body(s, b, list, depth, avail_w);
    let body = if matches!(b.kind, DocBlockKind::Heading { .. }) || outline_flashed {
        let flash_fill = if outline_flashed {
            c(doc_style::soft(s))
        } else {
            rune::Color::TRANSPARENT
        };
        el().key(format!("doc-heading-flash-{bid}"))
            .w_full()
            .radius(6.)
            .fill(flash_fill)
            .motion(Spring::new(0.28, 0.))
            .child(body)
    } else {
        body
    };
    wrapper = wrapper.child(body);
    if let Some(DocDrag::ReorderBlock {
        target_block: Some(tb),
        after,
        ..
    }) = &s.editor.active.drag
        && *tb == bid
    {
        let line = el()
            .key("doc-drop-indicator")
            .w(avail_w)
            .h(2.)
            .radius(1.)
            .fill(c(doc_style::accent(s)))
            .inert();
        wrapper = wrapper.child(if *after {
            line.pin(Some(indent), None, None, Some(0.))
        } else {
            line.absolute(indent, 0.)
        });
    }
    if in_container {
        wrapper
    } else {
        attach_left_handle(s, b, wrapper, mt)
    }
}

fn render_block_body(
    s: &RenderState<'_>,
    b: &DocBlock,
    list: ListMetrics,
    depth: usize,
    avail_w: f32,
) -> El {
    let bid = b.id;
    let body_font = s.body_style();
    let body_line = style_lh(&body_font);
    let show_hint = b.text.is_empty()
        && s.editor.active.focused
        && s.editor.active.editing_cell.is_none()
        && !s.editor.active.core.in_block_mode()
        && s.editor.active.core.sel.is_collapsed()
        && s.editor.active.core.sel.head.block == bid;
    match &b.kind {
        DocBlockKind::Text => {
            let editor = s.editor.active;
            let first_page = editor.first_page_hint
                && !s.document_save_failed
                && editor.core.sel.head.block == TITLE_ID
                && editor.core.doc.blocks.len() == 1
                && editor.core.doc.blocks[0].id == bid
                && b.text.is_empty()
                && b.children.is_empty();
            let el_box = render_text_with_caret(
                s,
                Some(b),
                if first_page { font(14., 400.).lh(body_line) } else { body_font },
                avail_w,
                doc_style::ink(s.theme()),
                if first_page {
                    s.tr("按 Enter 写正文，笔记自动保存到本机。")
                } else if show_hint {
                    s.tr("输入 / 或 、 插入模块")
                } else {
                    ""
                },
                if first_page { doc_style::muted(s.theme()) } else { s.theme().choose(0xc5c9d0, 0x9297a3) },
                doc_style::accent(s),
            );
            align_wrap(el_box, avail_w, b.align)
        }
        DocBlockKind::Heading { level } => {
            let (sz, lh, wt) = s.heading_style(*level);
            let ph = s.tr(match level { 1 => "一级标题", 2 => "二级标题", 3 => "三级标题", _ => "四级标题" });
            let tel = render_text_with_caret(
                s,
                Some(b),
                font(sz, wt).lh(lh).tracking(-0.02 * sz),
                avail_w,
                doc_style::ink(s.theme()),
                ph,
                s.theme().choose(0xc5c9d0, 0x9297a3),
                doc_style::accent(s),
            );
            let fold_width = 18.;
            let gutter = 24.;
            let caret_btn = el()
                .key(format!("fold-{bid}"))
                .role("button")
                .focusable(true)
                .group_opacity(0., 1.)
                .expanded(!b.folded)
                .label(if b.folded {
                    s.tr("展开标题")
                } else {
                    s.tr("折叠标题")
                })
                .size(fold_width, 22.)
                .absolute(0., (lh - 22.) * 0.5)
                .on_press_tx(move |s: &mut State, tx| {
                    s.editor.active.core.toggle_fold(bid);
                    sync_to_state(s);
                    tx.instant();
                })
                .child(
                    el().size(fold_width, 22.)
                        .center()
                        .radius(4.)
                        .hover(c(doc_style::ink(s.theme())).alpha(0.06))
                        .cursor(Cursor::Pointer)
                        .on_drag(move |s: &mut State, d, tx| {
                            block_control_drag(s, bid, true, d, tx)
                        })
                        .child(
                            ico(
                                if b.folded {
                                    &CHEVRON_RIGHT
                                } else {
                                    &CHEVRON_DOWN
                                },
                                12.,
                            )
                            .color(c(s.theme().choose(0x8f959e, 0x9297a3))),
                        ),
                );
            // Keep the gap between the text and its disclosure in the same hover target.
            el().w(avail_w + gutter)
                .ml(-gutter)
                .hover_group_focus()
                .child(tel.ml(gutter))
                .child(caret_btn)
        }
        DocBlockKind::Bullet => {
            let dot = el().key(format!("doc-marker-{bid}"));
            let (dot, size) = match depth % 3 {
                0 => (
                    dot.size(5.5, 5.5)
                        .radius(2.75)
                        .fill(c(doc_style::accent(s))),
                    5.5,
                ),
                1 => (
                    dot.size(5.5, 5.5)
                        .radius(2.75)
                        .border(1., c(doc_style::accent(s))),
                    5.5,
                ),
                _ => (dot.size(5., 5.).fill(c(doc_style::accent(s))), 5.),
            };
            let marker = el()
                .size(LIST_MARKER, body_line)
                .child(dot.absolute(4., (body_line - size) * 0.5));
            let txt_w = (avail_w - LIST_MARKER).max(1.);
            let tel = render_text_with_caret(
                s,
                Some(b),
                body_font,
                txt_w,
                doc_style::ink(s.theme()),
                if show_hint { s.tr("列表项") } else { "" },
                s.theme().choose(0xc5c9d0, 0x9297a3),
                doc_style::accent(s),
            );
            row().w(avail_w).min_h(body_line).child(marker).child(tel)
        }
        DocBlockKind::Ordered { .. } => {
            let number = ordered_label(list.number, depth);
            let width = (rune::text::measure(&number, &[], body_font, None).0 + 4.).max(18.) + 6.;
            let marker = el().size(width, body_line).child(
                text(number)
                    .key(format!("doc-marker-{bid}"))
                    .font(body_font)
                    .color(c(doc_style::accent(s)))
                    .w(width - 6.)
                    .h(body_line)
                    .px(2.),
            );
            let txt_w = (avail_w - width).max(1.);
            let tel = render_text_with_caret(
                s,
                Some(b),
                body_font,
                txt_w,
                doc_style::ink(s.theme()),
                if show_hint {
                    s.tr("编号列表项")
                } else {
                    ""
                },
                s.theme().choose(0xc5c9d0, 0x9297a3),
                doc_style::accent(s),
            );
            row().w(avail_w).min_h(body_line).child(marker).child(tel)
        }
        DocBlockKind::Todo { done } => {
            let done = *done;
            let mut kit = doc_style::kit(s);
            kit.radius.sm = 3.;
            kit.c.border_weak = doc_style::checkbox_border(s.theme());
            kit.c.std_border = c(doc_style::primary(s));
            kit.c.surface_weak = c(doc_style::primary(s));
            kit.c.surface_hover = c(doc_style::soft(s));
            kit.c.std_icon = rune::Color::WHITE;
            kit.motion.control = rune::Spring::NONE;
            let box_el = el()
                .key(format!("todo-chk-{bid}"))
                .focus_ring(2., 1., c(doc_style::accent(s)))
                .role("checkbox")
                .checked(done)
                .focusable(true)
                .label(if done {
                    s.tr("标记为未完成")
                } else {
                    s.tr("标记为完成")
                })
                .size(LIST_MARKER, body_line)
                .instant_changes()
                .cursor(Cursor::Pointer)
                .on_press_tx(move |s: &mut State, tx| {
                    s.editor.active.core.toggle_todo(bid);
                    sync_to_state(s);
                    tx.instant();
                })
                .child(
                    rune_kit::Checkbox::new(done)
                        .build(&kit)
                        .key(format!("doc-marker-{bid}"))
                        .absolute(0., (body_line - 16.) * 0.5)
                        .size(16., 16.)
                        .instant_changes()
                        .inert()
                        .a11y_hidden(),
                );
            let txt_w = (avail_w - LIST_MARKER).max(1.);
            let tel = render_text_with_caret(
                s,
                Some(b),
                body_font,
                txt_w,
                doc_style::ink(s.theme()),
                if show_hint { s.tr("待办事项") } else { "" },
                s.theme().choose(0xc5c9d0, 0x9297a3),
                doc_style::accent(s),
            );
            row().w(avail_w).min_h(body_line).child(box_el).child(tel)
        }
        DocBlockKind::Quote => {
            let inset = 14.;
            let inner_w = (avail_w - inset).max(1.);
            let children = render_block_list(s, &b.children, 0, inner_w, true);
            let mut inner_col = col().w(inner_w);
            for (_, c_el) in children {
                inner_col = inner_col.child(c_el);
            }
            let bar = doc_style::quote_rule(s.theme());
            row()
                .w(avail_w)
                .py(2.)
                .gap(11.)
                .child(el().w(3.).radius(1.5).fill(bar).h_full())
                .child(inner_col)
        }
        DocBlockKind::Callout { emoji, palette } => {
            let (bg_hex, border_hex) = callout_palette_colors(palette, s.theme());
            let (pad_x, pad_y, gap) = (17., 17., 12.);
            let inner_w = (avail_w - 2. * pad_x - 24. - gap).max(1.);
            let children = render_block_list(s, &b.children, 0, inner_w, true);
            let mut inner_col = col().w(inner_w);
            for (_, c_el) in children {
                inner_col = inner_col.child(c_el);
            }
            let emoji_btn = el()
                .key(format!("callout-icon-{bid}"))
                .role("button")
                .label(s.tr("高亮块样式"))
                .size(24., 26.)
                .radius(4.)
                .center()
                .hover(c(doc_style::ink(s.theme())).alpha(0.06))
                .cursor(Cursor::Pointer)
                .on_press_tx(move |s: &mut State, _| {
                    s.editor.active.popover = Some(DocPopover::CalloutStyle { block_id: bid });
                })
                .child(
                    text(emoji.clone())
                        .font(font(18., 400.).lh(22.))
                        .color(c(doc_style::ink(s.theme()))),
                );

            let strip = row()
                .w(avail_w)
                .px(pad_x).py(pad_y)
                .gap(gap)
                .radius(6.)
                .fill(c(bg_hex))
                .child(emoji_btn)
                .child(inner_col);
            strip.border(1., c(border_hex))
        }
        DocBlockKind::Code { lang, wrap } => {
            let rich_kind = crate::rich_render::language(lang);
            let editing = s.editor.active.focused
                && !matches!(
                    s.editor.active.popover,
                    Some(DocPopover::BlockMenu { .. } | DocPopover::AlignMenu)
                )
                && (s.editor.active.core.sel.head.block == bid
                    || block_selection_state(s, bid).is_some());
            if rich_kind.is_some() && !editing {
                return crate::rich_render::block_preview(s, b, avail_w);
            }
            let is_math = rich_kind == Some(true);
            let wrap_on = if is_math { true } else { *wrap };
            let copied = s
                .editor
                .active
                .copied_block
                .is_some_and(|(id, at)| id == bid && at.elapsed().as_secs_f32() < 1.6);
            let code_txt = b.text.text.clone();
            let colors = doc_style::colors(s.theme());
            let code_paper = colors.inset;
            let code_header = colors.inset;
            let code_style = doc_style::code_font();
            let code_line = code_style.line_height;
            let placeholder = if is_math {
                s.tr("请输入 LaTeX 公式")
            } else {
                s.tr("输入代码…")
            };
            let (visible_code, _) = composition_text(s, bid, &b.text);
            let (display, spans, _, _, _) = build_display_and_spans(
                s,
                bid,
                &visible_code,
                placeholder,
                s.theme().choose(0x7b8393, 0x9297a3),
                code_style.size,
                Some(lang),
            );
            let lang_label = match rich_kind {
                Some(true) => s.tr("数学公式").to_owned(),
                Some(false) => "Mermaid".to_owned(),
                None => lang.clone(),
            };
            let copy_ok_hex = s.theme().choose(0x2ea121, 0x72c79b);
            let muted_btn = s.theme().choose(0x646a73, 0xb3b6bf);
            let mut header = row()
                .w_full()
                .h(32.)
                .px(10.)
                .gap(4.)
                .center_y()
                .fill(c(code_header))
                .border_sides([0., 0., 1., 0.], c(colors.border).alpha(0.72))
                .child(
                    row()
                        .key(format!("code-lang-{bid}"))
                        .px(crate::tokens::control::BTN_SM_PX)
                        .h(crate::tokens::control::BTN_SM_H)
                        .radius(crate::tokens::radius::SM)
                        .center_y()
                        .gap(crate::tokens::control::BTN_SM_GAP)
                        .hover(c(doc_style::ink(s.theme())).alpha(0.06))
                        .cursor(Cursor::Pointer)
                        .on_press_tx(move |s: &mut State, _| {
                            s.editor.active.popover = Some(DocPopover::CodeLang { block_id: bid });
                        })
                        .child(label(
                            lang_label,
                            crate::tokens::text::SM,
                            crate::tokens::weight::MEDIUM,
                            s.theme().choose(0x525864, 0xb3b6bf),
                        ))
                        .child(
                            ico(&CHEVRON_DOWN, crate::tokens::control::ICON_XS).color(c(s.theme().choose(0x7b8393, 0x9297a3))),
                        ),
                )
                .child(el().grow(1.));

            if !is_math {
                header = header.child(
                    el().key(format!("code-wrap-{bid}"))
                        .px(crate::tokens::control::BTN_SM_PX)
                        .h(crate::tokens::control::BTN_SM_H)
                        .radius(crate::tokens::radius::SM)
                        .center()
                        .fill(if wrap_on {
                            c(doc_style::accent(s)).alpha(0.10)
                        } else {
                            rune::Color::TRANSPARENT
                        })
                        .hover(c(doc_style::ink(s.theme())).alpha(0.06))
                        .cursor(Cursor::Pointer)
                        .on_press_tx(move |s: &mut State, _| {
                            s.editor.active.core.with_undo(|core| {
                                if let Some(bl) = core.block_mut(bid)
                                    && let DocBlockKind::Code { wrap, .. } = &mut bl.kind
                                {
                                    *wrap = !*wrap;
                                }
                            });
                            sync_to_state(s);
                        })
                        .child(label(
                            if wrap_on {
                                s.tr("自动换行")
                            } else {
                                s.tr("横向滚动")
                            },
                            crate::tokens::text::SM,
                            crate::tokens::weight::MEDIUM,
                            if wrap_on {
                                doc_style::accent(s)
                            } else {
                                muted_btn
                            },
                        )),
                );
            }

            header = header.child(
                row()
                    .key(format!("code-copy-{bid}"))
                    .px(crate::tokens::control::BTN_SM_PX)
                    .h(crate::tokens::control::BTN_SM_H)
                    .gap(crate::tokens::control::BTN_SM_GAP)
                    .radius(crate::tokens::radius::SM)
                    .center_y()
                    .hover(c(doc_style::ink(s.theme())).alpha(0.06))
                    .cursor(Cursor::Pointer)
                    .on_press_tx(move |s: &mut State, tx| {
                        tx.copy(code_txt.clone());
                        s.editor.active.copied_block = Some((bid, Instant::now()));
                    })
                    .child(ico(if copied { &CHECK } else { &COPY }, crate::tokens::control::ICON_XS).color(c(if copied {
                        copy_ok_hex
                    } else {
                        muted_btn
                    })))
                    .child(label(
                        if copied {
                            s.tr("已复制")
                        } else {
                            s.tr("复制")
                        },
                        crate::tokens::text::SM,
                        crate::tokens::weight::MEDIUM,
                        if copied { copy_ok_hex } else { muted_btn },
                    )),
            );

            if rich_kind.is_some() {
                header = header.child(
                    row()
                        .key(format!("code-preview-{bid}"))
                        .h(crate::tokens::control::BTN_SM_H)
                        .px(crate::tokens::control::BTN_SM_PX)
                        .gap(crate::tokens::control::BTN_SM_GAP)
                        .radius(crate::tokens::radius::SM)
                        .center_y()
                        .fill(c(doc_style::soft(s)))
                        .hover(c(doc_style::accent(s)).alpha(0.18))
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(s.tr("预览"))
                        .on_press_tx(move |s: &mut State, tx| {
                            s.editor.active.focused = false;
                            tx.blur();
                            tx.instant();
                        })
                        .child(ico(&CHECK, crate::tokens::control::ICON_XS).color(c(doc_style::accent(s))))
                        .child(label(s.tr("预览"), crate::tokens::text::SM, crate::tokens::weight::MEDIUM, doc_style::accent(s))),
                );
            }

            let body = if is_math {
                let viewport_w = (avail_w - 2. - 32.).max(1.);
                let layout = rune::text::doc_text::measure_lines(
                    &display,
                    &spans,
                    code_style,
                    Some(viewport_w),
                    Align::Start,
                );
                let code_h = layout.height.max(code_line);
                let code_editor = render_text_with_caret(
                    s,
                    Some(b),
                    code_style,
                    viewport_w,
                    doc_style::ink(s.theme()),
                    placeholder,
                    s.theme().choose(0x7b8393, 0x9297a3),
                    doc_style::accent(s),
                );
                el().w_full()
                    .px(16.)
                    .pt(10.)
                    .pb(14.)
                    .child(
                        el().key(format!("code-viewport-{bid}"))
                            .size(viewport_w, code_h)
                            .child(code_editor),
                    )
            } else {
                let line_count = display.split('\n').count();
                let gutter_w = rune::text::measure(&line_count.to_string(), &[], code_style, None)
                    .0
                    .max(31.);
                let viewport_w = (avail_w - 2. - 8. - gutter_w - 20. - 16.).max(1.);
                let layout = rune::text::doc_text::measure_lines(
                    &display,
                    &spans,
                    code_style,
                    wrap_on.then_some(viewport_w),
                    Align::Start,
                );
                let code_w = if wrap_on {
                    viewport_w
                } else {
                    viewport_w.max(layout.width + 2.)
                };
                let code_h = layout.height.max(code_line);
                let mut gutter = el()
                    .key(format!("code-gutter-{bid}"))
                    .size(gutter_w, code_h);
                let mut number = 1;
                for line in &layout.lines {
                    if line.start == 0 || display.as_bytes().get(line.start - 1) == Some(&b'\n') {
                        gutter = gutter.child(
                            text(number.to_string())
                                .key(format!("code-line-{bid}-{number}"))
                                .font(code_style)
                                .color(c(s.theme().choose(0x8e95a3, 0x767a84)))
                                .align(Align::End)
                                .size(gutter_w, code_line)
                                .absolute(0., line.top),
                        );
                        number += 1;
                    }
                }
                let code_editor = render_text_with_caret(
                    s,
                    Some(b),
                    code_style,
                    code_w,
                    doc_style::ink(s.theme()),
                    placeholder,
                    s.theme().choose(0x7b8393, 0x9297a3),
                    doc_style::accent(s),
                );
                row()
                    .w_full()
                    .pt(8.)
                    .pb(18.)
                    .pl(8.)
                    .pr(16.)
                    .gap(20.)
                    .child(gutter)
                    .child(
                        el().key(format!("code-viewport-{bid}"))
                            .size(viewport_w, code_h)
                            .scroll_x()
                            .child(code_editor),
                    )
            };

            col()
                .w(avail_w)
                .padding(1.)
                .radius(6.)
                .border(1., c(colors.border))
                .fill(c(code_paper))
                .clip_rounded(6.)
                .child(header)
                .child(body)
        }
        DocBlockKind::Divider => row().w(avail_w).h(22.).center_y().child(
            el().w_full()
                .h(1.)
                .fill(c(doc_style::colors(s.theme()).border)),
        ),
        DocBlockKind::Image { src, width, caption } => {
            image_block::render(s, bid, src, *width, caption, avail_w, b.align)
        }
        DocBlockKind::Table(table) => crate::doc_tables::render(
            s,
            bid,
            table,
            avail_w,
            s.editor.active.focused && block_selection_state(s, bid).is_some(),
        ),
    }
}

fn kind_handle_spec(s: &RenderState<'_>, b: &DocBlock) -> (bool, &'static rune::Icon, u32) {
    match &b.kind {
        DocBlockKind::Text => {
            if b.text.is_empty() {
                (true, &PLUS, s.theme().choose(0x8f959e, 0x9297a3))
            } else {
                (false, &TYPE, s.theme().choose(0x5f6876, 0xb3b6bf))
            }
        }
        DocBlockKind::Heading { level: 1 } => (false, &HEADING_1, doc_style::accent(s)),
        DocBlockKind::Heading { level: 2 } => (false, &HEADING_2, doc_style::accent(s)),
        DocBlockKind::Heading { .. } => (false, &HEADING_3, doc_style::accent(s)),
        DocBlockKind::Bullet => (false, &LIST, doc_style::accent(s)),
        DocBlockKind::Ordered { .. } => (false, &LIST_ORDERED, doc_style::accent(s)),
        DocBlockKind::Todo { .. } => (false, &CHECK_SQUARE, doc_style::accent(s)),
        DocBlockKind::Quote => (false, &QUOTE, s.theme().choose(0x8f959e, 0x9297a3)),
        DocBlockKind::Callout { .. } => (false, &BULB, 0xff811a),
        DocBlockKind::Code { .. } => (false, &CODE, doc_style::accent(s)),
        DocBlockKind::Divider => (false, &MINUS, s.theme().choose(0x8f959e, 0x9297a3)),
        DocBlockKind::Image { .. } => (false, &IMAGE, doc_style::accent(s)),
        DocBlockKind::Table(_) => (false, &TABLE, doc_style::accent(s)),
    }
}

/// Keep sibling indices absolute so a heading at the end of a subsection
/// also checks the next sibling outside that subsection.
fn reorder_targets(
    list: &[DocBlock],
    range: std::ops::Range<usize>,
    source: u64,
    source_level: Option<u8>,
    targets: &mut HashMap<u64, ReorderRow>,
) -> Option<u64> {
    let mut last = None;
    let mut i = range.start;
    while i < range.end {
        let b = &list[i];
        let end = crate::doc_core::section_end(list, i);
        if b.id != source {
            let mut bottom = b.id;
            if !b.folded
                && !b.kind.is_container()
                && let Some(child) = reorder_targets(
                    &b.children,
                    0..b.children.len(),
                    source,
                    source_level,
                    targets,
                )
            {
                bottom = child;
            }
            let mut anchor_index = i;
            let mut marker = bottom;
            if matches!(b.kind, DocBlockKind::Heading { .. }) {
                if !b.folded
                    && let Some(body) =
                        reorder_targets(list, i + 1..end, source, source_level, targets)
                {
                    bottom = body;
                }
                if source_level.is_some() {
                    anchor_index = end - 1;
                    marker = bottom;
                }
            }
            let fits = |index| {
                source_level.is_none_or(|level| {
                    crate::doc_core::section_fits_before(level, list.get(index))
                })
            };
            targets.insert(
                b.id,
                ReorderRow {
                    before: fits(i),
                    below: fits(anchor_index + 1).then_some((list[anchor_index].id, marker)),
                },
            );
            last = Some(bottom);
        }
        i = end;
    }
    last
}

fn block_control_drag(s: &mut State, bid: u64, fold: bool, d: &mut rune::Drag, tx: &mut Tx) {
    let pt = d.window_point();
    if d.phase == Phase::Down {
        let session = &mut s.editor.active;

        session.focused = true;
        session.typing = false;
        session.popover = None;
        session.slash = None;
        session.drag = Some(DocDrag::ReorderBlock {
            block_id: bid,
            target_block: None,
            after: false,
            moved: false,
            pointer: pt,
            targets: Default::default(),
        });
        tx.instant();
        return;
    }
    let session = &mut s.editor.active;
    let Some(DocDrag::ReorderBlock {
        block_id,
        targets,
        moved,
        pointer,
        target_block,
        after,
    }) = &mut session.drag
    else {
        return;
    };
    if *block_id != bid {
        return;
    }
    if !*moved && d.dx.abs().max(d.dy.abs()) > 4. && !d.cancelled() {
        let Some(block) = session.core.block(bid) else {
            session.drag = None;
            return;
        };
        let level = match block.kind {
            DocBlockKind::Heading { level } => Some(level),
            _ => None,
        };
        reorder_targets(
            &session.core.doc.blocks,
            0..session.core.doc.blocks.len(),
            bid,
            level,
            std::rc::Rc::make_mut(targets),
        );
        *moved = true;
    }
    *pointer = pt;
    let inside =
        |r: [f32; 4]| pt[0] >= r[0] && pt[0] < r[0] + r[2] && pt[1] >= r[1] && pt[1] < r[1] + r[3];
    let mut drop = None;
    if *moved && session.viewport_rect.is_some_and(inside) && session.page_rect.is_some_and(inside)
    {
        for (&id, r) in &session.block_rects {
            if pt[1] < r[1] || pt[1] >= r[1] + r[3] {
                continue;
            }
            let Some(row) = targets.get(&id) else {
                continue;
            };
            drop = if pt[1] >= r[1] + r[3] * 0.5 {
                row.below.map(|(anchor, marker)| (anchor, marker, true))
            } else {
                row.before.then_some((id, id, false))
            };
            break;
        }
    }
    *target_block = drop.map(|(_, marker, _)| marker);
    *after = drop.is_some_and(|(_, _, below)| below);
    if d.phase == Phase::Up {
        let was_drag = *moved;
        session.drag = None;
        if !d.cancelled() {
            if was_drag {
                if let Some((anchor, _, after)) = drop
                    && session.core.move_block(bid, anchor, after)
                {
                    session.commit_cell_edit();
                    session.table_selection = None;
                    session.goal_x = None;
                    session.hover_block = None;
                    tx.blur();
                    sync_to_state(s);
                }
            } else if fold {
                session.core.toggle_fold(bid);
                sync_to_state(s);
            } else {
                session.popover = Some(DocPopover::BlockMenu { block_id: bid });
            }
        }
    }
    tx.instant();
}

fn attach_left_handle(s: &RenderState<'_>, b: &DocBlock, wrapper: El, mt: f32) -> El {
    let bid = b.id;
    let is_hovered = s.editor.active.hover_block == Some(bid);
    let is_menu = matches!(
        s.editor.active.popover,
        Some(DocPopover::BlockMenu { block_id }) if block_id == bid
    );
    let is_dragging_this = matches!(
        s.editor.active.drag,
        Some(DocDrag::ReorderBlock { block_id, .. }) if block_id == bid
    );
    if !is_hovered && !is_menu && !is_dragging_this {
        return wrapper;
    }
    if s.editor.active.typing || matches!(s.editor.active.drag, Some(DocDrag::Selecting { .. })) {
        return wrapper;
    }

    let (is_empty_add, icon, icon_color) = kind_handle_spec(s, b);
    let handle_top = match &b.kind {
        DocBlockKind::Divider => mt + -2.,
        DocBlockKind::Callout { .. } => mt + 17.,
        DocBlockKind::Code { lang, .. } => {
            let rich = crate::rich_render::language(lang).is_some();
            let editing = s.editor.active.focused
                && (s.editor.active.core.sel.head.block == bid
                    || block_selection_state(s, bid).is_some());
            if rich && !editing {
                mt + 12.
            } else {
                mt + 4.
            }
        }
        _ => {
            let line = match b.kind {
                DocBlockKind::Heading { level } => s.heading_style(level).1,
                _ => style_lh(&s.body_style()),
            };
            mt + (line - 26.) * 0.5
        }
    };
    let heading = matches!(b.kind, DocBlockKind::Heading { .. });
    let handle_width = 42.;
    let handle_gap = if heading { 30. } else { 6. };
    let handle_left = -(handle_width + handle_gap);
    let handle = if is_empty_add {
        el().key(format!("doc-handle-{bid}"))
            .absolute(-34., handle_top)
            .size(crate::tokens::control::ICON_BTN_MD, 26.)
            .radius(crate::tokens::radius::SM)
            .center()
            .fill(c(doc_style::colors(s.theme()).raised))
            .border(1., c(doc_style::colors(s.theme()).border))
            .shadow(1., 3., c(0x1f2329).alpha(0.06))
            .hover(c(doc_style::soft(s)))
            .cursor(Cursor::Pointer)
            .on_press_tx(move |s: &mut State, _| {
                s.editor.active.focused = true;
                s.editor.active.typing = false;
                s.editor.active.core.sel = DocSel::caret(DocPos::new(bid, 0));
                s.editor.active.core.insert_text("/");
                s.editor.active.maybe_open_slash("/");
                sync_to_state(s);
            })
            .child(ico(&PLUS, crate::tokens::control::ICON_SM).color(c(doc_style::primary(s))))
    } else {
        row()
            .key(format!("doc-handle-{bid}"))
            .absolute(handle_left, handle_top)
            .size(handle_width, 26.)
            .px(4.)
            .gap(2.)
            .radius(crate::tokens::radius::SM)
            .center_y()
            .fill(c(doc_style::colors(s.theme()).raised))
            .border(1., c(doc_style::colors(s.theme()).border))
            .shadow(1., 3., c(0x1f2329).alpha(0.06))
            .hover(c(doc_style::soft(s)))
            .cursor(Cursor::Grab)
            .on_drag(move |s: &mut State, d, tx| block_control_drag(s, bid, false, d, tx))
            .child({
                el().size(18., 18.)
                    .radius(crate::tokens::radius::XS)
                    .center()
                    .fill(c(icon_color).alpha(0.10))
                    .child(ico(icon, crate::tokens::control::ICON_XS).color(c(icon_color)))
            })
            .child(ico(&GRIP_VERTICAL, crate::tokens::control::BTN_SM_ICON).color(c(s.theme().choose(0x8f959e, 0x9297a3))))
    };

    wrapper.child(handle)
}

fn render_overlays(s: &State, pane_w: f32, pane_h: f32) -> Option<Vec<El>> {
    let vp = s.editor.active.viewport_rect?;
    let mut overlays = Vec::new();

    if let Some(sl) = &s.editor.active.slash {
        overlays.push(crate::insert_menu::render(
            s,
            "doc-slash-menu",
            &sl.query,
            sl.selected,
            pane_h,
            execute_slash_cmd,
        ));
    }

    if let Some(pop) = &s.editor.active.popover {
        if let Some(pop_el) = render_popover(s, pop, vp, pane_w, pane_h) {
            overlays.push(pop_el);
        }
    }

    if s.editor.active.focused
        && !s.editor.active.core.sel.is_collapsed()
        && s.editor.active.core.preedit.is_none()
        && s.editor.active.drag.is_none()
        && s.editor.active.slash.is_none()
        && !matches!(
            s.editor.active.popover,
            Some(
                DocPopover::BlockMenu { .. }
                    | DocPopover::CalloutStyle { .. }
                    | DocPopover::CodeLang { .. }
            )
        )
        && let Some(ar) = s.editor.active.selection_anchor_window_rect()
    {
        if let Some(tb) = render_selection_toolbar(s, ar, vp, pane_w, pane_h) {
            overlays.push(tb);
        }
    }

    if let Some(DocDrag::ReorderBlock {
        block_id,
        moved: true,
        pointer,
        ..
    }) = &s.editor.active.drag
        && let Some(b) = s.editor.active.core.block(*block_id)
    {
        let (_, icon, icon_color) = kind_handle_spec(&render_state(s, &Selection::None), b);
        let snippet = {
            let txt = match &b.kind {
                DocBlockKind::Divider => s.tr("分割线").to_owned(),
                DocBlockKind::Image { caption, .. } => {
                    if caption.is_empty() {
                        s.tr("图片").to_owned()
                    } else {
                        caption.clone()
                    }
                }
                DocBlockKind::Table(_) => s.tr("表格").to_owned(),
                _ => {
                    let t = b.text.text.trim();
                    if t.is_empty() {
                        s.tr("空块").to_owned()
                    } else {
                        t.chars().take(28).collect()
                    }
                }
            };
            txt
        };
        let gx = (pointer[0] - vp[0] + 14.).clamp(8., (pane_w - 230.).max(8.));
        let gy = (pointer[1] - vp[1] - 16.).clamp(8., (pane_h - 40.).max(8.));
        overlays.push(
            row()
                .key("doc-drag-ghost")
                .absolute(gx, gy)
                .max_w(220.)
                .h(32.)
                .px(10.)
                .gap(7.)
                .radius(8.)
                .center_y()
                .fill(c(doc_style::colors(s.theme()).raised).alpha(0.96))
                .border(
                    1.,
                    c(s.theme()
                        .choose(0xd0d7e2, doc_style::colors(s.theme()).border)),
                )
                .shadow(4., 16., c(0x1f2329).alpha(0.14))
                .inert()
                .child(ico(icon, crate::tokens::control::BTN_SM_ICON).color(c(icon_color)))
                .child(label(snippet, crate::tokens::text::SM, crate::tokens::weight::MEDIUM, s.theme().choose(0x1f2329, 0xe6e7eb)).truncate()),
        );
    }

    Some(overlays)
}

const TOOLBAR_WIDTH: f32 = crate::inline_format::WIDTH;
fn toolbar_position(s: &State, ar: [f32; 4], vp: [f32; 4], w: f32, h: f32) -> [f32; 2] {
    let focus = s.editor.active.caret_window_rect().unwrap_or(ar);
    let x = (focus[0] - vp[0] - TOOLBAR_WIDTH / 2.).clamp(8., (w - TOOLBAR_WIDTH - 8.).max(8.));
    let top = ar[1].min(focus[1]) - vp[1] - 48.;
    let y = if top >= 8. {
        top
    } else {
        ar[1].max(focus[1]) + focus[3] - vp[1] + 8.
    };
    [x, y.clamp(8., (h - 48.).max(8.))]
}
fn dropdown_position(
    s: &State,
    vp: [f32; 4],
    w: f32,
    h: f32,
    mw: f32,
    mh: f32,
) -> Option<[f32; 2]> {
    if let Some(ar) = s.editor.active.selection_anchor_window_rect() {
        let [x, y] = toolbar_position(s, ar, vp, w, h);
        return Some([
            x.clamp(8., (w - mw - 8.).max(8.)),
            if y + 48. + mh < h - 8. {
                y + 48.
            } else {
                (y - mh - 8.).max(8.)
            },
        ]);
    }
    let br = *s
        .editor
        .active
        .block_rects
        .get(&s.editor.active.core.sel.head.block)?;
    let x = (br[0] - vp[0]).clamp(8., (w - mw - 8.).max(8.));
    let y = (br[1] - vp[1] + 28.).clamp(8., (h - mh - 8.).max(8.));
    Some([x, y])
}
fn dismiss_popover(s: &mut State, tx: &mut Tx) {
    s.editor.active.popover = None;
    s.editor.active.link_input.focused = false;
    tx.blur();
    tx.animated();
}
fn menu_surface(s: &State, key: &str, x: f32, y: f32, w: f32) -> El {
    doc_style::popover(
        s,
        col()
            .key(key)
            .absolute(x, y)
            .w(w)
            .padding(crate::tokens::control::MENU_PADDING)
            .gap(crate::tokens::control::MENU_GAP)
            .role("menu")
            .focus_group(),
    )
    .on_key(|s: &mut State, e, tx| {
        if e.key == Key::Escape {
            dismiss_popover(s, tx);
            true
        } else {
            false
        }
    })
}
fn menu_action(s: &State, key: &str, title: &str, icon: &'static Icon, danger: bool) -> El {
    crate::overlays::menu_item(s, key, title, icon, true, danger)
}
pub fn open_link(s: &mut State, tx: &mut Tx) {
    crate::inline_format::open(s, crate::inline_format::Menu::Link, tx);
}
fn apply_link(s: &mut State, tx: &mut Tx) {
    crate::inline_format::apply_link(s, tx);
}
fn render_selection_toolbar(
    s: &State,
    ar: [f32; 4],
    vp: [f32; 4],
    pane_w: f32,
    pane_h: f32,
) -> Option<El> {
    let core = &s.editor.active.core;
    if core.sel.head.block == TITLE_ID && core.sel.anchor.block == TITLE_ID {
        return None;
    }
    if core.is_code(core.sel.head.block) {
        return None;
    }
    Some(crate::inline_format::toolbar(
        s,
        toolbar_position(s, ar, vp, pane_w, pane_h),
    ))
}

fn render_popover(
    s: &State,
    pop: &DocPopover,
    vp: [f32; 4],
    pane_w: f32,
    pane_h: f32,
) -> Option<El> {
    match pop {
        DocPopover::BlockMenu { block_id } => {
            let bid = *block_id;
            let br = *s.editor.active.block_rects.get(&bid)?;
            let x = (br[0] - vp[0] - 28.).clamp(8., (pane_w - 247. - 8.).max(8.));
            let y = (br[1] - vp[1] + 28.).clamp(8., (pane_h - 410.).max(8.));
            let mut menu = menu_surface(s, "doc-block-menu", x, y, 247.).child(
                label(
                    s.tr("转换为"),
                    crate::tokens::text::XS,
                    crate::tokens::weight::MEDIUM,
                    s.theme().choose(0x8f959e, 0x9297a3),
                )
                .px(crate::tokens::control::MENU_ITEM_PX)
                .py(4.),
            );
            let choices = [
                (s.tr("正文"), &TYPE, DocBlockKind::Text),
                (
                    s.tr("一级标题"),
                    &HEADING_1,
                    DocBlockKind::Heading { level: 1 },
                ),
                (
                    s.tr("二级标题"),
                    &HEADING_2,
                    DocBlockKind::Heading { level: 2 },
                ),
                (
                    s.tr("三级标题"),
                    &HEADING_3,
                    DocBlockKind::Heading { level: 3 },
                ),
                (s.tr("无序列表"), &LIST, DocBlockKind::Bullet),
                (
                    s.tr("有序列表"),
                    &LIST_ORDERED,
                    DocBlockKind::Ordered { start: None },
                ),
                (
                    s.tr("待办"),
                    &CHECK_SQUARE,
                    DocBlockKind::Todo { done: false },
                ),
                (s.tr("引用"), &QUOTE, DocBlockKind::Quote),
                (
                    s.tr("高亮块"),
                    &BULB,
                    DocBlockKind::Callout {
                        emoji: "💡".into(),
                        palette: "orange".into(),
                    },
                ),
                (
                    s.tr("代码块"),
                    &CODE,
                    DocBlockKind::Code {
                        lang: "Plain Text".into(),
                        wrap: true,
                    },
                ),
            ];
            let source = &s.editor.active.core.block(bid)?.kind;
            let choices: Vec<_> = choices
                .into_iter()
                .filter(|(_, _, kind)| {
                    source.has_text() || source.is_container() || kind.is_container()
                })
                .collect();
            for chunk in choices.chunks(4) {
                let mut grid = row().gap(4.).px(4.).mb(4.);
                for (title, icon, kind) in chunk {
                    let selected = doc_style::same_block_type(source, kind);
                    let kind = kind.clone();
                    grid = grid.child(
                        el().key(format!("block-type-{title}"))
                            .size(55., 34.)
                            .center()
                            .radius(crate::tokens::radius::SM)
                            .fill(c(if selected { doc_style::soft(s) } else { doc_style::colors(s.theme()).inset }))
                            .hover(c(doc_style::soft(s)))
                            .cursor(Cursor::Pointer)
                            .role("button")
                            .label(*title)
                            .help(*title)
                            .on_press(move |s: &mut State| {
                                s.editor.active.core.turn_into(&[bid], kind.clone());
                                s.editor.active.popover = None;
                                sync_to_state(s);
                            })
                            .child(ico(icon, crate::tokens::control::ICON_MD).color(c(if selected { doc_style::accent(s) } else { doc_style::muted(s.theme()) }))),
                    );
                }
                menu = menu.child(grid);
            }
            menu = menu.child(crate::overlays::menu_divider(s));
            for (key, title, icon, danger) in [
                ("color", s.tr("颜色与高亮"), &TYPE, false),
                ("align", s.tr("段落对齐"), &ALIGN_LEFT, false),
                ("copy", s.tr("复制"), &COPY, false),
                ("cut", s.tr("剪切"), &SCISSORS, false),
                ("duplicate", s.tr("创建副本"), &COPY, false),
                ("add", s.tr("在下方添加"), &PLUS, false),
                ("delete", s.tr("删除块"), &TRASH_2, true),
            ] {
                menu = menu.child(
                    menu_action(s, &format!("block-{key}"), title, icon, danger).on_press_tx(
                        move |s: &mut State, tx| {
                            if matches!(key, "color" | "align") {
                                let len = s
                                    .editor
                                    .active
                                    .core
                                    .block(bid)
                                    .map_or(0, |b| b.text.text.len());
                                s.editor.active.core.sel = DocSel {
                                    anchor: DocPos::new(bid, 0),
                                    head: DocPos::new(bid, len),
                                };
                                s.editor.active.popover = Some(if key == "color" {
                                    DocPopover::ColorMenu
                                } else {
                                    DocPopover::AlignMenu
                                });
                                return;
                            }
                            if matches!(key, "copy" | "cut") {
                                if let Some(b) = s.editor.active.core.block(bid) {
                                    tx.copy(crate::doc_core::block_plain_text(b));
                                }
                            }
                            match key {
                                "cut" | "delete" => s.editor.active.core.delete_block(bid),
                                "duplicate" => {
                                    s.editor.active.core.duplicate_block(bid);
                                }
                                "add" => s.editor.active.core.with_undo(|core| {
                                    let b = core.doc.new_block(DocBlockKind::Text, "");
                                    let id = core.insert_block_after(bid, b);
                                    core.set_head(DocPos::new(id, 0), false);
                                }),
                                _ => {}
                            }
                            s.editor.active.popover = None;
                            sync_to_state(s);
                        },
                    ),
                );
            }
            Some(menu)
        }
        DocPopover::AlignMenu
        | DocPopover::MoreMenu
        | DocPopover::LinkMenu
        | DocPopover::HeadingMenu
        | DocPopover::ColorMenu => {
            let menu =
                crate::inline_format::Menu::from_document(pop).expect("selection format menu");
            let [mw, mh] = menu.size();
            let position = dropdown_position(s, vp, pane_w, pane_h, mw, mh)?;
            Some(crate::inline_format::popover(s, menu, position))
        }
        DocPopover::CalloutStyle { block_id } => {
            let bid = *block_id;
            let br = s.editor.active.block_rects.get(&bid).copied().unwrap_or([
                vp[0] + 80.,
                vp[1] + 120.,
                300.,
                48.,
            ]);
            let lx = (br[0] - vp[0] + 12.).clamp(12., (pane_w - 272.).max(12.));
            let ly = (br[1] - vp[1] + 48.).clamp(12., (pane_h - 156.).max(12.));
            let DocBlockKind::Callout { emoji, palette } = &s.editor.active.core.block(bid)?.kind else { return None };
            let mut emojis = row().w_full().gap(4.);
            for &em in CALLOUT_EMOJIS {
                emojis = emojis.child(
                    el().key(format!("callout-emoji-{em}"))
                        .size(crate::tokens::control::ICON_BTN_MD, crate::tokens::control::ICON_BTN_MD)
                        .role("button")
                        .label(em)
                        .focusable(true)
                        .radius(crate::tokens::radius::SM)
                        .center()
                        .fill(if emoji == em { c(doc_style::soft(s)) } else { rune::Color::TRANSPARENT })
                        .hover(c(doc_style::soft(s)))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut State| {
                            s.editor.active.core.with_undo(|core| {
                                if let Some(b) = core.block_mut(bid)
                                    && let DocBlockKind::Callout { emoji, .. } = &mut b.kind
                                {
                                    *emoji = em.to_owned();
                                }
                            });
                            sync_to_state(s);
                        })
                        .child(
                            text(em)
                                .font(font(crate::tokens::text::LG, crate::tokens::weight::REGULAR).lh(18.))
                                .color(c(s.theme().choose(0x1f2329, 0xe6e7eb))),
                        ),
                );
            }
            let mut swatches = row().w_full().gap(6.);
            for &(pal_key, tip) in CALLOUT_PALETTES {
                let (fill_h, border_h) = callout_palette_colors(pal_key, s.theme());
                swatches = swatches.child(
                    el().key(format!("callout-palette-{pal_key}"))
                        .size(24., 24.)
                        .role("button")
                        .label(s.tr(tip))
                        .focusable(true)
                        .radius(12.)
                        .fill(c(fill_h))
                        .border(1.5, c(if palette == pal_key { doc_style::accent(s) } else { border_h }))
                        .center()
                        .children((palette == pal_key).then(|| ico(&CHECK, 14.).color(c(doc_style::accent(s)))))
                        .cursor(Cursor::Pointer)
                        .help(s.tr(tip))
                        .on_press(move |s: &mut State| {
                            s.editor.active.core.with_undo(|core| {
                                if let Some(b) = core.block_mut(bid)
                                    && let DocBlockKind::Callout { palette, .. } = &mut b.kind
                                {
                                    *palette = pal_key.to_owned();
                                }
                            });
                            s.editor.active.popover = None;
                            sync_to_state(s);
                        }),
                );
            }
            Some(
                menu_surface(s, "doc-callout-popover", lx, ly, 260.)
                    .padding(12.)
                    .gap(10.)
                    .child(label(
                        s.tr("图标"),
                        crate::tokens::text::XS,
                        crate::tokens::weight::MEDIUM,
                        s.theme().choose(0x8f959e, 0x9297a3),
                    ))
                    .child(emojis)
                    .child(label(
                        s.tr("背景配色"),
                        crate::tokens::text::XS,
                        crate::tokens::weight::MEDIUM,
                        s.theme().choose(0x8f959e, 0x9297a3),
                    ))
                    .child(swatches),
            )
        }
        DocPopover::CodeLang { block_id } => {
            let bid = *block_id;
            let br = s.editor.active.block_rects.get(&bid).copied().unwrap_or([
                vp[0] + 80.,
                vp[1] + 120.,
                300.,
                60.,
            ]);
            let lx = (br[0] - vp[0] + 12.).clamp(12., (pane_w - 192.).max(12.));
            let ly = (br[1] - vp[1] + 40.).clamp(12., (pane_h - 312.).max(12.));
            let mut menu = menu_surface(s, "doc-codelang-popover", lx, ly, 180.);
            let DocBlockKind::Code { lang, .. } = &s.editor.active.core.block(bid)?.kind else { return None };
            for &lang_name in CODE_LANGS {
                let item = crate::overlays::menu_text_item(s, format!("code-language-{lang_name}"), lang_name);
                menu = menu.child(
                    doc_style::menu_row(s, item, lang.eq_ignore_ascii_case(lang_name))
                    .on_press(move |s: &mut State| {
                        s.editor.active.core.with_undo(|core| {
                            if let Some(b) = core.block_mut(bid)
                                && let DocBlockKind::Code { lang, .. } = &mut b.kind
                            {
                                *lang = lang_name.to_owned();
                            }
                        });
                        s.editor.active.popover = None;
                        sync_to_state(s);
                    }),
                );
            }
            Some(menu)
        }
    }
}

/// Shared column geometry for both the active document editor and the inactive
/// split-view document pane so switching focus never shifts margins or rewraps lines.
pub(crate) fn doc_column_layout(
    width: f32,
    page_width: crate::doc_core::PageWidth,
    min_left_gutter: f32,
    split_active: bool,
    has_pinned_outline: bool,
) -> (f32, f32, f32) {
    if !split_active {
        let base = if has_pinned_outline && width < 680. {
            (36. + (width - 400.).max(0.) * (36. / 280.)).clamp(36., 72.)
        } else {
            72.
        };
        let left_min = base + min_left_gutter;
        let available = (width - left_min - base).max(96.);
        let doc_col_w = page_width
            .max_px()
            .map_or(available, |max| available.min(max));
        let left_pad = ((width - doc_col_w) * 0.5).round().max(left_min);
        let right_pad = (width - doc_col_w - left_pad).max(base);
        return (doc_col_w, left_pad, right_pad);
    }
    // In split view, keep comfortable symmetric margins across both panes:
    // - without a pinned outline: 48–72 pt (clears the 14..42 pt outline tick toggle)
    // - with a pinned outline beside the editor: 24–56 pt so the writing column stays roomy.
    let base = if has_pinned_outline {
        (24. + (width - 260.).max(0.) * (32. / 320.)).clamp(24., 56.)
    } else {
        (48. + (width - 360.).max(0.) * (24. / 320.)).clamp(48., 72.)
    };
    let left_min = base;
    let available = (width - left_min - base).max(96.);
    let doc_col_w = page_width
        .max_px()
        .map_or(available, |max| available.min(max));
    let left_pad = ((width - doc_col_w) * 0.5).round().max(left_min);
    let right_pad = (width - doc_col_w - left_pad).max(base);
    (doc_col_w, left_pad, right_pad)
}

fn readonly_rich_el(
    s: &State,
    rich_text: &RichText,
    style: TextStyle,
    max_w: f32,
    text_color: u32,
    align: DocAlign,
    placeholder: &str,
    placeholder_color: u32,
) -> El {
    let rune_align = match align {
        DocAlign::Center => Align::Center,
        DocAlign::Right => Align::End,
        DocAlign::Left => Align::Start,
    };
    if rich_text.is_empty() {
        let content = if placeholder.is_empty() { " " } else { placeholder };
        let color = if placeholder.is_empty() { text_color } else { placeholder_color };
        return text(content)
            .font(style)
            .align(rune_align)
            .w(max_w)
            .wrap()
            .color(c(color));
    }

    let base_size = style.size;
    let spans = rich_text.to_rune_spans(base_size, s.theme(), doc_style::accent(s));
    let inline_preview = crate::rich_render::inline_preview(s, rich_text, base_size, text_color, max_w)
        .ok()
        .flatten();
    let (display_text, spans) = if let Some(preview) = &inline_preview {
        let mapped = spans
            .into_iter()
            .filter_map(|mut sp| {
                sp.start = preview.raw_to_display(sp.start as usize) as u32;
                sp.end = preview.raw_to_display(sp.end as usize) as u32;
                (sp.start < sp.end).then_some(sp)
            })
            .collect();
        (preview.text.clone(), mapped)
    } else {
        (rich_text.text.clone(), spans)
    };

    let mut tel = rich(display_text, spans)
        .font(style)
        .align(rune_align)
        .w(max_w)
        .wrap()
        .color(c(text_color));
    if let Some(preview) = &inline_preview {
        tel = tel.inline_images(&preview.images);
    }
    for (r, m) in rich_text.iter_spans() {
        if m.strike {
            let (rs, re) = if let Some(preview) = &inline_preview {
                (preview.raw_to_display(r.start), preview.raw_to_display(r.end))
            } else {
                (r.start, r.end)
            };
            if rs < re {
                tel = tel.strike(rs, re, None);
            }
        }
    }
    tel
}

fn render_readonly_code(s: &State, b: &DocBlock, lang: &str, wrap: bool, avail_w: f32) -> El {
    let theme = s.theme();
    let dark = theme.is_dark();
    let ink_hex = doc_style::ink(theme);
    let muted_hex = doc_style::muted(theme);
    let accent_hex = doc_style::accent(s);
    let colors = doc_style::colors(theme);
    let rich_kind = crate::rich_render::language(lang);
    let align_row = |child: El| match b.align {
        DocAlign::Left => row().w(avail_w).child(child),
        DocAlign::Center => row().w(avail_w).justify_center().child(child),
        DocAlign::Right => row().w(avail_w).justify_end().child(child),
    };

    if rich_kind == Some(true) {
        let inner_w = (avail_w - 24.).max(1.);
        return match s.formulas.get(&b.text.text, ink_hex, 21., false) {
            crate::rich_render::Preview::Ready(f) if f.image.error().is_none() => {
                let formula_el = el().size(f.width, f.height).pixels(f.image.pixels());
                if f.width <= inner_w {
                    align_row(formula_el).min_h(54.).px(12.).py(14.).center_y()
                } else {
                    el().w(avail_w)
                        .min_h(54.)
                        .px(12.)
                        .py(14.)
                        .child(el().w(inner_w).scroll_x().child(formula_el))
                }
            }
            crate::rich_render::Preview::Pending => align_row(label(
                s.tr("正在排版…"),
                crate::tokens::text::BASE,
                crate::tokens::weight::REGULAR,
                muted_hex,
            ))
            .min_h(54.)
            .px(12.)
            .py(14.)
            .center_y(),
            _ => el().w(avail_w).px(12.).py(10.).radius(6.).fill(c(colors.inset)).child(
                text(&b.text.text)
                    .font(doc_style::code_font())
                    .color(c(muted_hex))
                    .w((avail_w - 24.).max(1.))
                    .wrap(),
            ),
        };
    }

    if rich_kind == Some(false) && b.text.text.len() <= crate::rich_render::MAX_SOURCE {
        let mut style = rune_mermaid::DiagramStyle::neutral(dark).min_scale(0.);
        style.max_width = (avail_w - 16.).max(1.);
        style.text = c(ink_hex);
        style.muted = c(muted_hex);
        style.surface = c(crate::ui::page_surface(s));
        style.surface_border = rune::Color::TRANSPARENT;
        style.font = font(crate::tokens::text::BASE, crate::tokens::weight::REGULAR).lh(19.);
        if let Some(diagram) = rune_mermaid::render(&b.text.text, &style) {
            return align_row(diagram).px(8.).py(10.);
        }
    }

    let code_style = doc_style::code_font();
    let code_line = code_style.line_height;
    let source = &b.text.text;
    let spans = doc_style::syntax(theme).spans(&rune_kit::syntax::highlight(Some(lang), source), 0);
    let line_count = source.bytes().filter(|&ch| ch == b'\n').count() + 1;
    let gutter_w = rune::text::measure(&line_count.to_string(), &[], code_style, None)
        .0
        .max(31.);
    let viewport_w = (avail_w - 2. - 8. - gutter_w - 20. - 16.).max(1.);
    let layout = rune::text::doc_text::measure_lines(
        source,
        &spans,
        code_style,
        wrap.then_some(viewport_w),
        Align::Start,
    );
    let code_w = if wrap {
        viewport_w
    } else {
        viewport_w.max(layout.width + 2.)
    };
    let code_h = layout.height.max(code_line);
    let mut gutter = el().size(gutter_w, code_h);
    let mut number = 1;
    for line in &layout.lines {
        if line.start == 0 || source.as_bytes().get(line.start - 1) == Some(&b'\n') {
            gutter = gutter.child(
                text(number.to_string())
                    .font(code_style)
                    .color(c(theme.choose(0x8e95a3, 0x767a84)))
                    .align(Align::End)
                    .size(gutter_w, code_line)
                    .absolute(0., line.top),
            );
            number += 1;
        }
    }
    let mut code_el = rich(source.clone(), spans)
        .font(code_style)
        .color(c(ink_hex))
        .w(code_w);
    if wrap {
        code_el = code_el.wrap();
    }
    let header = row()
        .w_full()
        .h(32.)
        .px(12.)
        .center_y()
        .fill(c(colors.inset))
        .border_sides([0., 0., 1., 0.], c(colors.border).alpha(0.72))
        .child(label(
            if lang.is_empty() { "Plain Text" } else { lang },
            crate::tokens::text::SM,
            crate::tokens::weight::MEDIUM,
            theme.choose(0x525864, 0xb3b6bf),
        ));
    let _ = accent_hex;
    col()
        .w(avail_w)
        .padding(1.)
        .radius(6.)
        .border(1., c(colors.border))
        .fill(c(colors.inset))
        .clip_rounded(6.)
        .child(header)
        .child(
            row()
                .w_full()
                .pt(8.)
                .pb(18.)
                .pl(8.)
                .pr(16.)
                .gap(20.)
                .child(gutter)
                .child(el().size(viewport_w, code_h).scroll_x().child(code_el)),
        )
}

fn render_readonly_image(
    s: &State,
    src: &str,
    width: Option<f32>,
    caption: &str,
    avail_w: f32,
    align: DocAlign,
) -> El {
    let handle = s.note_image(src, avail_w);
    let image = handle.as_ref().and_then(|img| Some((img, img.source_size()?)));
    let w = width
        .or_else(|| image.map(|(_, [iw, _])| iw as f32))
        .unwrap_or(avail_w)
        .clamp(1., avail_w);
    let radius = 5.;
    let mut figure = col().w(w).gap(4.);
    let card = if let Some((img, [iw, ih])) = image {
        let h = w * (ih as f32 / iw as f32);
        el().size(w, h)
            .radius(radius)
            .clip_rounded(radius)
            .pixels(img.pixels())
    } else {
        let mut ph = row();
        if let Some(img) = &handle {
            ph = ph.pixels(img.pixels());
        }
        ph.w(w)
            .h(110.)
            .center()
            .gap(8.)
            .radius(8.)
            .fill(c(doc_style::colors(s.theme()).inset))
            .child(ico(&IMAGE, crate::tokens::control::ICON_LG).color(c(doc_style::ink(s.theme()))))
            .child(label(
                if src.is_empty() { s.tr("图片缺失") } else { src },
                crate::tokens::text::BASE,
                crate::tokens::weight::REGULAR,
                doc_style::ink(s.theme()),
            ))
    };
    figure = figure.child(card);
    if !caption.is_empty() {
        let ink = s.theme().choose(0x8f959e, 0x9297a3);
        figure = figure.child(
            label(caption, crate::tokens::text::SM, crate::tokens::weight::REGULAR, ink)
                .w(w)
                .wrap(),
        );
    }
    match align {
        DocAlign::Left => row().w(avail_w).child(figure),
        DocAlign::Center => row().w(avail_w).justify_center().child(figure),
        DocAlign::Right => row().w(avail_w).justify_end().child(figure),
    }
}

fn render_readonly_table(s: &State, t: &crate::table_data::TableData, width: f32) -> El {
    let palette = doc_style::colors(s.theme());
    let ink = doc_style::ink(s.theme());
    let cols = t.cols().max(1);
    let weights: Vec<f32> = (0..cols)
        .map(|i| t.widths.get(i).copied().unwrap_or(1.).max(0.01))
        .collect();
    let total_w: f32 = weights.iter().sum();
    let min_col = 72_f32.min((width - 2.) / cols as f32).max(40.);
    let widths: Vec<f32> = weights
        .iter()
        .map(|v| ((width - 2.) * v / total_w).max(min_col))
        .collect();
    let total: f32 = widths.iter().sum();
    let mut grid = col().w(total).border(1., c(palette.border));
    for (r, values) in t.rows.iter().enumerate() {
        let style = doc_style::table_font(r == 0);
        let mut line = row().w(total);
        for (ci, value) in values.iter().enumerate() {
            let align = match t.align.get(ci) {
                Some(1) => Align::Center,
                Some(2) => Align::End,
                _ => Align::Start,
            };
            let cell_w = widths.get(ci).copied().unwrap_or(min_col);
            let cell = col()
                .w(cell_w)
                .min_h(42.)
                .px(12.)
                .py(9.)
                .fill(c(if r == 0 { palette.inset } else { palette.page }))
                .border_sides(
                    [if r == 0 { 1. } else { 0. }, 1., 1., if ci == 0 { 1. } else { 0. }],
                    c(palette.border),
                )
                .child(
                    text(if value.is_empty() { " " } else { value.as_str() })
                        .font(style)
                        .align(align)
                        .color(c(ink))
                        .w((cell_w - 24.).max(1.))
                        .wrap(),
                );
            line = line.child(cell);
        }
        grid = grid.child(line);
    }
    el().w(width).scroll_x().child(grid)
}

fn render_readonly_block_body(
    s: &State,
    b: &DocBlock,
    list: ListMetrics,
    depth: usize,
    avail_w: f32,
) -> El {
    let body_font = s.body_style();
    let body_line = style_lh(&body_font);
    let ink = doc_style::ink(s.theme());
    let muted = s.theme().choose(0xc5c9d0, 0x9297a3);
    match &b.kind {
        DocBlockKind::Text => {
            let el_box = readonly_rich_el(s, &b.text, body_font, avail_w, ink, b.align, "", muted);
            align_wrap(el_box, avail_w, b.align)
        }
        DocBlockKind::Heading { level } => {
            let (sz, lh, wt) = s.heading_style(*level);
            readonly_rich_el(
                s,
                &b.text,
                font(sz, wt).lh(lh).tracking(-0.02 * sz),
                avail_w,
                ink,
                b.align,
                "",
                muted,
            )
        }
        DocBlockKind::Bullet => {
            let dot = el();
            let (dot, size) = match depth % 3 {
                0 => (dot.size(5.5, 5.5).radius(2.75).fill(c(doc_style::accent(s))), 5.5),
                1 => (dot.size(5.5, 5.5).radius(2.75).border(1., c(doc_style::accent(s))), 5.5),
                _ => (dot.size(5., 5.).fill(c(doc_style::accent(s))), 5.),
            };
            let marker = el()
                .size(LIST_MARKER, body_line)
                .child(dot.absolute(4., (body_line - size) * 0.5));
            let txt_w = (avail_w - LIST_MARKER).max(1.);
            let tel = readonly_rich_el(s, &b.text, body_font, txt_w, ink, b.align, "", muted);
            row().w(avail_w).min_h(body_line).child(marker).child(tel)
        }
        DocBlockKind::Ordered { .. } => {
            let number = ordered_label(list.number, depth);
            let width = (rune::text::measure(&number, &[], body_font, None).0 + 4.).max(18.) + 6.;
            let marker = el().size(width, body_line).child(
                text(number)
                    .font(body_font)
                    .color(c(doc_style::accent(s)))
                    .w(width - 6.)
                    .h(body_line)
                    .px(2.),
            );
            let txt_w = (avail_w - width).max(1.);
            let tel = readonly_rich_el(s, &b.text, body_font, txt_w, ink, b.align, "", muted);
            row().w(avail_w).min_h(body_line).child(marker).child(tel)
        }
        DocBlockKind::Todo { done } => {
            let done = *done;
            let mut kit = doc_style::kit(s);
            kit.radius.sm = 3.;
            kit.c.border_weak = doc_style::checkbox_border(s.theme());
            kit.c.std_border = c(doc_style::primary(s));
            kit.c.surface_weak = c(doc_style::primary(s));
            kit.c.surface_hover = c(doc_style::soft(s));
            kit.c.std_icon = rune::Color::WHITE;
            kit.motion.control = rune::Spring::NONE;
            let box_el = el().size(LIST_MARKER, body_line).child(
                rune_kit::Checkbox::new(done)
                    .build(&kit)
                    .absolute(0., (body_line - 16.) * 0.5)
                    .size(16., 16.)
                    .inert()
                    .a11y_hidden(),
            );
            let txt_w = (avail_w - LIST_MARKER).max(1.);
            let tel = readonly_rich_el(s, &b.text, body_font, txt_w, ink, b.align, "", muted);
            row().w(avail_w).min_h(body_line).child(box_el).child(tel)
        }
        DocBlockKind::Quote => {
            let inset = 14.;
            let inner_w = (avail_w - inset).max(1.);
            let mut inner_col = col().w(inner_w);
            for c_el in render_readonly_block_list(s, &b.children, 0, inner_w) {
                inner_col = inner_col.child(c_el);
            }
            let bar = doc_style::quote_rule(s.theme());
            row()
                .w(avail_w)
                .py(2.)
                .gap(11.)
                .child(el().w(3.).radius(1.5).fill(bar).h_full())
                .child(inner_col)
        }
        DocBlockKind::Callout { emoji, palette } => {
            let (bg_hex, border_hex) = callout_palette_colors(palette, s.theme());
            let (pad_x, pad_y, gap) = (17., 17., 12.);
            let inner_w = (avail_w - 2. * pad_x - 24. - gap).max(1.);
            let mut inner_col = col().w(inner_w);
            for c_el in render_readonly_block_list(s, &b.children, 0, inner_w) {
                inner_col = inner_col.child(c_el);
            }
            let emoji_el = el().size(24., 26.).center().child(
                text(emoji.clone())
                    .font(font(18., 400.).lh(22.))
                    .color(c(ink)),
            );
            row()
                .w(avail_w)
                .px(pad_x)
                .py(pad_y)
                .gap(gap)
                .radius(6.)
                .fill(c(bg_hex))
                .border(1., c(border_hex))
                .child(emoji_el)
                .child(inner_col)
        }
        DocBlockKind::Code { lang, wrap } => render_readonly_code(s, b, lang, *wrap, avail_w),
        DocBlockKind::Divider => row().w(avail_w).h(22.).center_y().child(
            el().w_full()
                .h(1.)
                .fill(c(doc_style::colors(s.theme()).border)),
        ),
        DocBlockKind::Image { src, width, caption } => {
            render_readonly_image(s, src, *width, caption, avail_w, b.align)
        }
        DocBlockKind::Table(table) => render_readonly_table(s, table, avail_w),
    }
}

fn render_readonly_block_list(s: &State, list: &[DocBlock], depth: usize, doc_col_w: f32) -> Vec<El> {
    let mut out = Vec::new();
    let mut hide_below: Option<u8> = None;
    let mut metrics = list_metrics(list);
    let mut previous_bottom: Option<f32> = None;

    for (idx, b) in list.iter().enumerate() {
        if let Some(lvl) = hide_below {
            match b.kind {
                DocBlockKind::Heading { level } if level <= lvl => hide_below = None,
                _ => continue,
            }
        }
        let (top, bottom) = margins_for(&b.kind);
        metrics[idx].gap = previous_bottom.map_or(if depth > 0 { 8. } else { 0. }, |prev| prev.max(top));
        previous_bottom = Some(bottom);

        let indent = ((depth.min(6) as f32) * BLOCK_INDENT).min((doc_col_w - 96.).max(0.));
        let avail_w = (doc_col_w - indent).max(1.);
        let body = render_readonly_block_body(s, b, metrics[idx], depth, avail_w);
        out.push(col().w(doc_col_w).pl(indent).pt(metrics[idx].gap).child(body));

        if let DocBlockKind::Heading { level } = b.kind
            && b.folded
        {
            hide_below = Some(level);
        } else if !b.kind.is_container() && !b.children.is_empty() {
            out.extend(render_readonly_block_list(s, &b.children, depth + 1, doc_col_w));
        }
    }
    out
}

/// Native read-only document renderer for the inactive split pane.
/// Uses the exact same typography, line heights, block margins, rich-text spans,
/// formulas, tables, callouts, and column metrics as `render_editor`, so both sides
/// look identical and clicking to focus never shifts layout or font sizes.
pub fn render_readonly_document(
    s: &State,
    note: &Note,
    doc: &DocDocument,
    width: f32,
    height: f32,
    scroll_y: std::rc::Rc<std::cell::Cell<f32>>,
) -> El {
    let theme = s.theme();
    let (doc_col_w, left_pad, right_pad) = doc_column_layout(width, doc.page_width, 0., true, false);
    let headings = doc.headings();

    let title_style = font(30., 600.).lh(46.);
    let title_placeholder_color = theme.choose(0xbbbfc4, 0x9297a3);
    let title_el = el()
        .key("split-doc-title")
        .w(doc_col_w)
        .pb(8.)
        .child(readonly_rich_el(
            s,
            &doc.title,
            title_style,
            doc_col_w,
            doc_style::ink(theme),
            DocAlign::Left,
            s.tr("请输入标题"),
            title_placeholder_color,
        ));

    let mut header = col()
        .w(doc_col_w)
        .pt(doc_style::PAGE_TOP_INSET)
        .child(title_el);

    let subdocs: Vec<&Note> = crate::page_tree::children_of(s, &note.notebook, Some(&note.id));
    if !subdocs.is_empty() {
        let mut chips = row().w_full().gap(6.).pt(6.).pb(8.).center_y();
        for child in subdocs.into_iter().take(6) {
            chips = chips.child(
                row()
                    .h(crate::tokens::control::BTN_SM_H)
                    .px(crate::tokens::control::BTN_SM_PX)
                    .gap(crate::tokens::control::BTN_SM_GAP)
                    .radius(crate::tokens::radius::SM)
                    .center_y()
                    .fill(c(doc_style::soft(s)))
                    .child(crate::notebook_icons::page_icon(
                        child.format,
                        crate::tokens::control::BTN_SM_ICON,
                        doc_style::accent(s),
                    ))
                    .child(
                        label(
                            &child.title,
                            crate::tokens::text::SM,
                            crate::tokens::weight::MEDIUM,
                            doc_style::accent(s),
                        )
                        .truncate(),
                    ),
            );
        }
        header = header.child(chips);
    }

    let mut page_col = col()
        .key("split-doc-column")
        .w(width)
        .pl(left_pad)
        .pr(right_pad)
        .child(header);
    for row_el in render_readonly_block_list(s, &doc.blocks, 0, doc_col_w) {
        page_col = page_col.child(row_el);
    }
    page_col = page_col.child(el().h(220.));

    let scroller = el()
        .key("split-doc-scroll")
        .size(width, height)
        .cursor(Cursor::Text)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_scroll_offset(move |pos| scroll_y.set(pos.offset[1]))
        .on_press_tx(|s: &mut State, tx| {
            // Clicking anywhere in the inactive document immediately activates full native editing in place!
            s.focus_inactive_split_pane(tx);
        })
        .child(page_col)
        .scroll_bar_styled(crate::ui::editor_scrollbar(theme));

    let mut body = el()
        .key("split-doc-body")
        .size(width, height)
        .clip_rounded(0.)
        .child(scroller);
    if !headings.is_empty() {
        // Mirror the exact same subtle Notion/Feishu right-edge outline ticks on the inactive pane,
        // aligned with the document title baseline just like the active pane.
        let max_h = (height - doc_style::PAGE_TOP_INSET - 28.).max(120.);
        let ticks_count = headings.len().min(14);
        let ticks_h = ((ticks_count as f32 * 10. - 8.).max(16.) + 20.).min(max_h);
        let dock_top = doc_style::PAGE_TOP_INSET + 6.;
        let toggle = crate::doc_mode::outline_ticks_toggle(
            s,
            "split-outline-toggle",
            &headings,
            None,
            false,
            ticks_h,
        )
        .absolute((width - 16. - 32.).max(8.), dock_top)
        .on_press_tx(|s: &mut State, tx| {
            s.focus_inactive_split_pane(tx);
            s.editor.active.outline_hover = true;
            tx.animated();
        });
        body = body.child(toggle);
    }
    body
}
