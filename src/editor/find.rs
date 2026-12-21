//! In-document find & replace bar, plus jump-to-match from global search.
use crate::{
    doc_core::{DocBlock, DocCore, DocPos, DocSel, RichText, TITLE_ID},
    icons::{CHEVRON_DOWN, CHEVRON_RIGHT, CHEVRON_UP, SEARCH, ico},
    model::State,
    tokens::{radius, text, weight},
    ui::{c, font, label, theme_ink, theme_muted},
};
use rune::{Cursor, El, Key, TextEdit, Tx, col, el, row, text_input};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindMatch {
    pub block: u64,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug)]
pub struct DocFind {
    pub query: TextEdit,
    pub replace: TextEdit,
    pub replace_open: bool,
    pub case_sensitive: bool,
    pub matches: Vec<FindMatch>,
    pub active: usize,
    pub revision: u64,
}

impl Default for DocFind {
    fn default() -> Self {
        Self {
            query: TextEdit::new(""),
            replace: TextEdit::new(""),
            replace_open: false,
            case_sensitive: false,
            matches: Vec::new(),
            active: 0,
            revision: 1,
        }
    }
}

impl DocFind {
    pub fn matches_in_block(&self, block_id: u64) -> impl Iterator<Item = (usize, &FindMatch)> {
        self.matches
            .iter()
            .enumerate()
            .filter(move |(_, m)| m.block == block_id)
    }

    pub fn has_matches_in(&self, block_id: u64) -> bool {
        self.matches.iter().any(|m| m.block == block_id)
    }
}

/// Find every non-overlapping occurrence of `needle` in `haystack`, returning exact
/// UTF-8 byte ranges in `haystack`. Handles Unicode case folding safely without
/// byte-length mismatch panics.
pub fn find_ranges(haystack: &str, needle: &str, case_sensitive: bool) -> Vec<(usize, usize)> {
    if needle.is_empty() || haystack.is_empty() {
        return Vec::new();
    }
    if case_sensitive {
        let mut out = Vec::new();
        let mut pos = 0;
        while let Some(found) = haystack[pos..].find(needle) {
            let start = pos + found;
            let end = start + needle.len();
            out.push((start, end));
            pos = end;
        }
        return out;
    }

    // Build folded haystack with per-byte mapping back to original UTF-8 spans.
    let needle_lower: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    if needle_lower.is_empty() {
        return Vec::new();
    }
    let mut folded: Vec<(char, usize, usize)> = Vec::with_capacity(haystack.len());
    for (byte_idx, ch) in haystack.char_indices() {
        let byte_end = byte_idx + ch.len_utf8();
        for lc in ch.to_lowercase() {
            folded.push((lc, byte_idx, byte_end));
        }
    }
    let nlen = needle_lower.len();
    if folded.len() < nlen {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i + nlen <= folded.len() {
        let mut matched = true;
        for j in 0..nlen {
            if folded[i + j].0 != needle_lower[j] {
                matched = false;
                break;
            }
        }
        if matched {
            let start = folded[i].1;
            let end = folded[i + nlen - 1].2;
            // Ensure clean character boundaries even if a multi-char lowercase expansion matched mid-char.
            let boundary_ok = (i == 0 || folded[i - 1].2 <= start)
                && (i + nlen == folded.len() || folded[i + nlen].1 >= end);
            if boundary_ok && start < end {
                out.push((start, end));
                i += nlen;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn collect_block_matches(
    blocks: &[DocBlock],
    needle: &str,
    case_sensitive: bool,
    out: &mut Vec<FindMatch>,
) {
    for block in blocks {
        if block.kind.has_text() {
            for (start, end) in find_ranges(&block.text.text, needle, case_sensitive) {
                out.push(FindMatch {
                    block: block.id,
                    start,
                    end,
                });
            }
        }
        if !block.children.is_empty() {
            collect_block_matches(&block.children, needle, case_sensitive, out);
        }
    }
}

pub fn collect_matches(core: &DocCore, query: &str, case_sensitive: bool) -> Vec<FindMatch> {
    if query.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (start, end) in find_ranges(&core.doc.title.text, query, case_sensitive) {
        out.push(FindMatch {
            block: TITLE_ID,
            start,
            end,
        });
    }
    collect_block_matches(&core.doc.blocks, query, case_sensitive, &mut out);
    out
}

fn pick_nearest_match(core: &DocCore, matches: &[FindMatch]) -> usize {
    if matches.is_empty() {
        return 0;
    }
    let head = core.sel.head;
    // Order of blocks in matches already follows document order.
    let mut order: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    order.insert(TITLE_ID, 0);
    fn index_blocks(blocks: &[DocBlock], map: &mut std::collections::HashMap<u64, usize>) {
        for b in blocks {
            let next = map.len();
            map.insert(b.id, next);
            if !b.children.is_empty() {
                index_blocks(&b.children, map);
            }
        }
    }
    index_blocks(&core.doc.blocks, &mut order);
    let head_rank = order.get(&head.block).copied().unwrap_or(0);
    matches
        .iter()
        .position(|m| {
            let r = order.get(&m.block).copied().unwrap_or(usize::MAX);
            r > head_rank || (r == head_rank && m.start >= head.offset)
        })
        .unwrap_or(0)
}

pub fn refresh_matches(s: &mut State, prefer_block_pos: Option<(u64, usize)>) {
    let Some(find) = &mut s.editor.active.find else {
        return;
    };
    let query = find.query.text.clone();
    let case_sensitive = find.case_sensitive;
    let matches = collect_matches(&s.editor.active.core, &query, case_sensitive);
    let next_active = if matches.is_empty() {
        0
    } else if let Some((bid, off)) = prefer_block_pos {
        matches
            .iter()
            .position(|m| m.block == bid && m.start >= off)
            .or_else(|| matches.iter().position(|m| m.block == bid))
            .unwrap_or(0)
    } else {
        pick_nearest_match(&s.editor.active.core, &matches)
    };
    find.matches = matches;
    find.active = next_active;
    find.revision = find.revision.wrapping_add(1).max(1);
}

fn reveal_active_match(s: &mut State, tx: &mut Tx) {
    let Some(active_match) = s
        .editor
        .active
        .find
        .as_ref()
        .and_then(|f| f.matches.get(f.active))
        .cloned()
    else {
        return;
    };
    s.editor.active.core.reveal_block_for_search(active_match.block);
    s.editor.active.core.clear_block_sel();
    s.editor.active.core.sel = DocSel {
        anchor: DocPos::new(active_match.block, active_match.start),
        head: DocPos::new(active_match.block, active_match.end),
    };
    s.editor.active.goal_x = None;
    crate::doc_editor::reveal_block_in_view(&s.editor.active.core, active_match.block, tx);
}

pub fn open(s: &mut State, with_replace: bool, tx: &mut Tx) {
    if s.mode != crate::model::WorkspaceMode::Document || s.note().is_none() {
        return;
    }
    s.editor.active.commit_cell_edit();
    s.editor.active.popover = None;
    s.editor.active.slash = None;
    s.doc_options_open = false;

    // Pre-fill from current single-line selection if available.
    let seed = if !s.editor.active.core.sel.is_collapsed()
        && s.editor.active.core.sel.anchor.block == s.editor.active.core.sel.head.block
    {
        let selected = s.editor.active.core.selected_text();
        if !selected.is_empty() && !selected.contains('\n') && selected.len() <= 160 {
            Some(selected)
        } else {
            None
        }
    } else {
        None
    };

    let prev = s.editor.active.find.take();
    let mut find = prev.unwrap_or_default();
    if let Some(seed) = seed {
        find.query = TextEdit::new(&seed);
    } else if find.query.text.is_empty() && !s.last_search_query.is_empty() {
        find.query = TextEdit::new(&s.last_search_query);
    }
    find.query.anchor = 0;
    find.query.focus = find.query.text.len();
    if with_replace {
        find.replace_open = true;
    }
    s.editor.active.find = Some(find);
    refresh_matches(s, None);
    reveal_active_match(s, tx);
    tx.focus("doc-find-query", false);
    tx.instant();
}

pub fn close(s: &mut State, tx: &mut Tx) {
    if let Some(find) = s.editor.active.find.take() {
        if !find.query.text.is_empty() {
            s.last_search_query = find.query.text.clone();
        }
    }
    s.editor.active.focused = true;
    s.editor.active.reset_caret_blink(s.clock);
    tx.blur();
    tx.instant();
}

pub fn step(s: &mut State, forward: bool, tx: &mut Tx) {
    let Some(find) = &mut s.editor.active.find else {
        return;
    };
    if find.matches.is_empty() {
        return;
    }
    let len = find.matches.len();
    find.active = if forward {
        (find.active + 1) % len
    } else {
        (find.active + len - 1) % len
    };
    find.revision = find.revision.wrapping_add(1).max(1);
    reveal_active_match(s, tx);
    tx.instant();
}

fn replace_in_rich_text(rt: &mut RichText, start: usize, end: usize, replacement: &str) {
    let marks = if start < rt.text.len() {
        rt.marks_at(start)
    } else {
        Default::default()
    };
    let mut with = RichText::plain(replacement);
    if !with.is_empty() {
        for run in &mut with.runs {
            run.marks = marks.clone();
        }
    }
    rt.replace(start..end, &with);
}

pub fn replace_current(s: &mut State, tx: &mut Tx) {
    let (target, replacement) = {
        let Some(find) = &s.editor.active.find else {
            return;
        };
        let Some(m) = find.matches.get(find.active).cloned() else {
            return;
        };
        (m, find.replace.text.clone())
    };
    let new_end = target.start + replacement.len();
    s.editor.active.core.with_undo(|core| {
        core.reveal_block_for_search(target.block);
        if let Some(rt) = core.text_mut(target.block) {
            if target.end <= rt.text.len()
                && rt.text.is_char_boundary(target.start)
                && rt.text.is_char_boundary(target.end)
            {
                replace_in_rich_text(rt, target.start, target.end, &replacement);
                core.sel = DocSel::caret(DocPos::new(target.block, new_end));
            }
        }
    });
    crate::doc_editor::sync_to_state(s);
    refresh_matches(s, Some((target.block, new_end)));
    reveal_active_match(s, tx);
    tx.instant();
}

pub fn replace_all(s: &mut State, tx: &mut Tx) {
    let (matches, replacement) = {
        let Some(find) = &s.editor.active.find else {
            return;
        };
        if find.matches.is_empty() {
            return;
        }
        (find.matches.clone(), find.replace.text.clone())
    };
    let count = matches.len();
    s.editor.active.core.with_undo(|core| {
        // Apply from last to first so byte offsets stay valid within each block.
        for m in matches.iter().rev() {
            if let Some(rt) = core.text_mut(m.block) {
                if m.end <= rt.text.len()
                    && rt.text.is_char_boundary(m.start)
                    && rt.text.is_char_boundary(m.end)
                {
                    replace_in_rich_text(rt, m.start, m.end, &replacement);
                }
            }
        }
        if let Some(first) = matches.first() {
            core.reveal_block_for_search(first.block);
            let off = (first.start + replacement.len()).min(core.len_of(first.block));
            core.sel = DocSel::caret(DocPos::new(first.block, off));
        }
    });
    crate::doc_editor::sync_to_state(s);
    refresh_matches(s, None);
    s.message = Some(if s.language.is_english() {
        format!("Replaced {count} match{}", if count == 1 { "" } else { "es" })
    } else {
        format!("已替换 {count} 处")
    });
    tx.instant();
}

/// Jump to the first matching block after opening a document from global `⌘K` search.
pub fn jump_from_global_search(s: &mut State, query: &str, tx: &mut Tx) {
    let q = query.trim();
    if q.is_empty() {
        return;
    }
    s.last_search_query = q.to_owned();
    if s.mode != crate::model::WorkspaceMode::Document {
        return;
    }
    let matches = collect_matches(&s.editor.active.core, q, false);
    // Prefer first body match; fall back to title if only title matched.
    let target = matches
        .iter()
        .find(|m| m.block != TITLE_ID)
        .or_else(|| matches.first())
        .cloned();
    if let Some(m) = target {
        s.editor.active.core.reveal_block_for_search(m.block);
        s.editor.active.core.clear_block_sel();
        s.editor.active.core.sel = DocSel::caret(DocPos::new(m.block, m.start));
        s.editor.active.focused = true;
        s.editor.active.outline_flash = Some((m.block, s.clock + 2.2));
        tx.wake_after(std::time::Duration::from_millis(2200));
        crate::doc_editor::reveal_block_in_view(&s.editor.active.core, m.block, tx);
    }
}

fn small_btn(s: &State, key: &str, title: &str, active: bool, child: El) -> El {
    let dark = s.theme().is_dark();
    let ui_accent = crate::ui::accent(s);
    el().key(key)
        .size(26., 26.)
        .radius(radius::SM)
        .center()
        .fill(if active {
            c(crate::ui::accent_soft(s))
        } else {
            rune::Color::TRANSPARENT
        })
        .border(
            if active { 1. } else { 0. },
            if active {
                c(ui_accent).alpha(if dark { 0.55 } else { 0.45 })
            } else {
                rune::Color::TRANSPARENT
            },
        )
        .hover(crate::ui::nav_hover(s))
        .cursor(Cursor::Pointer)
        .role("button")
        .focusable(true)
        .label(title)
        .help(title)
        .focus_ring(2., 1., c(ui_accent))
        .child(child)
}

fn text_action_btn(s: &State, key: &str, title: &str, enabled: bool) -> El {
    let dark = s.theme().is_dark();
    let ink = if enabled {
        theme_ink(s.theme())
    } else {
        theme_muted(s.theme())
    };
    let mut btn = el()
        .key(key)
        .h(26.)
        .px(8.)
        .radius(radius::SM)
        .center()
        .fill(if dark {
            c(0xffffff).alpha(0.06)
        } else {
            c(0x000000).alpha(0.04)
        })
        .border(
            0.75,
            if dark {
                c(0xffffff).alpha(0.10)
            } else {
                c(0x000000).alpha(0.06)
            },
        )
        .role("button")
        .label(title)
        .opacity(if enabled { 1. } else { 0.45 })
        .child(label(title, text::XS, weight::MEDIUM, ink));
    if enabled {
        btn = btn
            .cursor(Cursor::Pointer)
            .focusable(true)
            .hover(crate::ui::nav_hover(s))
            .focus_ring(2., 1., c(crate::ui::accent(s)));
    }
    btn
}

pub fn render_bar(s: &State, pane_w: f32) -> Option<El> {
    let find = s.editor.active.find.as_ref()?;
    let dark = s.theme().is_dark();
    let ink = theme_ink(s.theme());
    let muted = theme_muted(s.theme());
    let accent = crate::ui::accent(s);

    let bar_w = (pane_w - 32.).clamp(300., 388.);
    let input_bg = if dark {
        c(0xffffff).alpha(0.06)
    } else {
        c(0x000000).alpha(0.038)
    };
    let input_border = if dark {
        c(0xffffff).alpha(0.10)
    } else {
        c(0x000000).alpha(0.07)
    };

    let count_text = if find.query.text.is_empty() {
        String::new()
    } else if find.matches.is_empty() {
        s.tr("0 项").to_owned()
    } else {
        format!("{}/{}", find.active + 1, find.matches.len())
    };

    let chevron = ico(&CHEVRON_RIGHT, 13.)
        .color(c(muted))
        .rotate(if find.replace_open {
            std::f32::consts::FRAC_PI_2
        } else {
            0.
        });
    let toggle_replace = small_btn(
        s,
        "doc-find-toggle-replace",
        s.tr("切换替换"),
        find.replace_open,
        chevron,
    )
    .on_press_tx(|s: &mut State, tx| {
        if let Some(f) = &mut s.editor.active.find {
            f.replace_open = !f.replace_open;
            if f.replace_open {
                tx.focus("doc-find-replace", false);
            } else {
                tx.focus("doc-find-query", false);
            }
        }
        tx.instant();
    });

    let query_box = row()
        .key("doc-find-query-wrap")
        .grow(1.)
        .min_w(0.)
        .h(28.)
        .px(8.)
        .gap(6.)
        .center_y()
        .radius(radius::SM)
        .fill(input_bg)
        .border(0.75, input_border)
        .child(ico(&SEARCH, 13.).color(c(muted)))
        .child(
            text_input(&find.query, font(text::SM, weight::REGULAR))
                .key("doc-find-query")
                .grow(1.)
                .min_w(0.)
                .h(24.)
                .placeholder(s.tr("在文档中查找…"), c(muted).alpha(0.75))
                .label(s.tr("在文档中查找"))
                .color(c(ink))
                .caret(c(accent), c(accent).alpha(0.22))
                .on_edit(|s: &mut State| {
                    &mut s
                        .editor
                        .active
                        .find
                        .as_mut()
                        .expect("find bar open")
                        .query
                })
                .on_input_change(|s: &mut State, tx| {
                    refresh_matches(s, None);
                    reveal_active_match(s, tx);
                    tx.instant();
                })
                .on_input_key(|s: &mut State, e, tx| {
                    if s.editor.active.find.as_ref().is_some_and(|f| f.query.is_composing()) {
                        return false;
                    }
                    if e.key == Key::Escape {
                        close(s, tx);
                        return true;
                    }
                    if e.key == Key::Enter {
                        refresh_matches(s, None);
                        step(s, !e.mods.shift, tx);
                        return true;
                    }
                    if e.is_command('g') {
                        step(s, !e.mods.shift, tx);
                        return true;
                    }
                    if e.is_command('f') {
                        if let Some(f) = &mut s.editor.active.find {
                            if e.mods.alt {
                                f.replace_open = !f.replace_open;
                            }
                            f.query.anchor = 0;
                            f.query.focus = f.query.text.len();
                        }
                        tx.instant();
                        return true;
                    }
                    false
                }),
        );

    let mut top_row = row()
        .w_full()
        .gap(4.)
        .center_y()
        .child(toggle_replace)
        .child(query_box);

    if !count_text.is_empty() {
        let count_color = if find.matches.is_empty() {
            s.theme().choose(0xb5534c, 0xffa49b)
        } else {
            muted
        };
        top_row = top_row.child(
            label(count_text, text::XS, weight::MEDIUM, count_color)
                .px(4.),
        );
    }

    let case_btn = small_btn(
        s,
        "doc-find-case",
        s.tr("区分大小写"),
        find.case_sensitive,
        label(
            "Aa",
            text::XS,
            weight::SEMIBOLD,
            if find.case_sensitive { accent } else { muted },
        ),
    )
    .on_press_tx(|s: &mut State, tx| {
        if let Some(f) = &mut s.editor.active.find {
            f.case_sensitive = !f.case_sensitive;
        }
        refresh_matches(s, None);
        reveal_active_match(s, tx);
        tx.instant();
    });

    let prev_btn = small_btn(
        s,
        "doc-find-prev",
        s.tr("上一个匹配"),
        false,
        ico(&CHEVRON_UP, 14.).color(c(muted)),
    )
    .on_press_tx(|s: &mut State, tx| step(s, false, tx));

    let next_btn = small_btn(
        s,
        "doc-find-next",
        s.tr("下一个匹配"),
        false,
        ico(&CHEVRON_DOWN, 14.).color(c(muted)),
    )
    .on_press_tx(|s: &mut State, tx| step(s, true, tx));

    let close_btn = small_btn(
        s,
        "doc-find-close",
        s.tr("关闭查找"),
        false,
        label("×", 16., weight::REGULAR, muted),
    )
    .on_press_tx(close);

    top_row = top_row
        .child(case_btn)
        .child(prev_btn)
        .child(next_btn)
        .child(close_btn);

    let mut body = col()
        .key("doc-find-bar")
        .w(bar_w)
        .padding(8.)
        .gap(6.)
        .child(top_row);

    if find.replace_open {
        let has_match = !find.matches.is_empty();
        let replace_box = row()
            .key("doc-find-replace-wrap")
            .grow(1.)
            .min_w(0.)
            .h(28.)
            .px(8.)
            .center_y()
            .radius(radius::SM)
            .fill(input_bg)
            .border(0.75, input_border)
            .child(
                text_input(&find.replace, font(text::SM, weight::REGULAR))
                    .key("doc-find-replace")
                    .grow(1.)
                    .min_w(0.)
                    .h(24.)
                    .placeholder(s.tr("替换为…"), c(muted).alpha(0.75))
                    .label(s.tr("替换为"))
                    .color(c(ink))
                    .caret(c(accent), c(accent).alpha(0.22))
                    .on_edit(|s: &mut State| {
                        &mut s
                            .editor
                            .active
                            .find
                            .as_mut()
                            .expect("find bar open")
                            .replace
                    })
                    .on_input_key(|s: &mut State, e, tx| {
                        if s.editor
                            .active
                            .find
                            .as_ref()
                            .is_some_and(|f| f.replace.is_composing())
                        {
                            return false;
                        }
                        if e.key == Key::Escape {
                            close(s, tx);
                            return true;
                        }
                        if e.key == Key::Enter {
                            if e.mods.cmd {
                                replace_all(s, tx);
                            } else {
                                replace_current(s, tx);
                            }
                            return true;
                        }
                        false
                    }),
            );

        let mut replace_one = text_action_btn(s, "doc-find-replace-one", s.tr("替换"), has_match);
        if has_match {
            replace_one = replace_one.on_press_tx(replace_current);
        }
        let mut replace_all_btn =
            text_action_btn(s, "doc-find-replace-all", s.tr("全部替换"), has_match);
        if has_match {
            replace_all_btn = replace_all_btn.on_press_tx(replace_all);
        }

        let replace_row = row()
            .w_full()
            .pl(30.)
            .gap(4.)
            .center_y()
            .child(replace_box)
            .child(replace_one)
            .child(replace_all_btn);
        body = body.child(replace_row);
    }

    let x = (pane_w - bar_w - 18.).max(12.);
    Some(
        crate::overlays::popover_surface(s, body, radius::LG)
            .absolute(x, 46.),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc_core::DocDocument;

    #[test]
    fn find_ranges_handles_ascii_chinese_and_unicode_case_folding() {
        assert_eq!(find_ranges("Hello hello HELLO", "hello", false), vec![(0, 5), (6, 11), (12, 17)]);
        assert_eq!(find_ranges("Hello hello HELLO", "hello", true), vec![(6, 11)]);
        assert_eq!(find_ranges("海边半日手记与海边漫步", "海边", false), vec![(0, 6), (21, 27)]);
        // Turkish dotted capital I lowercases to two chars ("i\u{307}"); ensure valid byte slice.
        let s = "İstanbul echo";
        let ranges = find_ranges(s, "echo", false);
        assert_eq!(ranges.len(), 1);
        assert_eq!(&s[ranges[0].0..ranges[0].1], "echo");
    }

    #[test]
    fn collect_and_replace_all_supports_single_undo() {
        let mut doc = DocDocument::empty();
        doc.title = RichText::plain("Echo Note");
        doc.blocks[0].text = RichText::plain("Echo makes echo easy");
        let mut core = DocCore::new(doc);
        let matches = collect_matches(&core, "echo", false);
        assert_eq!(matches.len(), 3);
        assert_eq!(matches[0].block, TITLE_ID);

        core.with_undo(|c| {
            for m in matches.iter().rev() {
                if let Some(rt) = c.text_mut(m.block) {
                    replace_in_rich_text(rt, m.start, m.end, "Wave");
                }
            }
        });
        assert_eq!(core.doc.title.text, "Wave Note");
        assert_eq!(core.doc.blocks[0].text.text, "Wave makes Wave easy");

        core.undo();
        assert_eq!(core.doc.title.text, "Echo Note");
        assert_eq!(core.doc.blocks[0].text.text, "Echo makes echo easy");
    }
}
