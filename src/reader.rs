//! Temporary Markdown reading. The original workspace remains the only save target.
use crate::{
    doc_style,
    icons::{ARROW_LEFT, CHEVRON_RIGHT, IMAGE, ico},
    import::{local_image, read_source},
    model::State,
    tokens::{control, radius, text, weight},
    ui::{self, c, label},
};
use rune::{Color, Cursor, El, Image, ScrollSpec, Tx, col, el, row};
use rune_kit::{
    Markdown, MarkdownStyle, ScrollBar,
    markdown::{Block, BlockImage, parse_cached},
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
};

const COLUMN_WIDTH: f32 = 820.;

struct File {
    key: String,
    name: String,
    source: String,
    directory: PathBuf,
    scroll_y: Rc<Cell<f32>>,
    heights: Rc<rune::el::BlockHeights>,
    visible: Range<usize>,
}

impl File {
    fn read(path: &Path) -> Result<Self, String> {
        let name = path
            .file_name()
            .ok_or("Missing file name")?
            .to_string_lossy()
            .into_owned();
        let source = read_source(path)?;
        let canonical = path.canonicalize().map_err(|e| e.to_string())?;
        let directory = canonical.parent().ok_or("Missing file directory")?;
        Ok(Self {
            key: format!("reader-{}", crate::identity::uid()),
            name,
            source,
            directory: directory.to_owned(),
            scroll_y: Rc::default(),
            heights: Rc::default(),
            // Before layout the first blocks are speculative too. A quote
            // or list in the opening rows may contain many pictures.
            visible: 0..0,
        })
    }
}

// The non-streaming renderer produces one row per top-level block.
// Images nested in lists and quotes belong to their containing row.
fn image_sources(blocks: &[Block], row: usize, sources: &mut Vec<(usize, String)>) {
    for block in blocks {
        match block {
            Block::Image { src, .. } => {
                sources.push((row, src.clone()));
            }
            Block::Quote(children) => image_sources(children, row, sources),
            Block::List { items, .. } => {
                for item in items {
                    image_sources(item, row, sources);
                }
            }
            _ => {}
        }
    }
}

struct Picture {
    image: Image,
    loading: bool,
}

#[derive(Default)]
struct Pictures {
    sources: Vec<(usize, String)>,
    active: HashMap<String, Option<Picture>>,
    requested: Range<usize>,
    scrolled: bool,
}

impl Pictures {
    fn open(s: &State, file: &File) -> Self {
        let mut pictures = Self::default();
        if file.source.contains("![") {
            for (row, block) in parse_cached(&file.source).iter().enumerate() {
                image_sources(std::slice::from_ref(block), row, &mut pictures.sources);
            }
            pictures.refresh(s, file);
        }
        pictures
    }

    fn window(&mut self, rows: &Range<usize>) -> (Range<usize>, Range<usize>) {
        // Two short paragraphs can pass in one wheel event, but one quote
        // can hold an entire gallery. Limit both distance and image count.
        const NEIGHBOURS: usize = 2;
        self.scrolled |= rows.start > 0;
        // Start close to the top. Once the page moves, allow roughly a
        // screen of short paragraphs without opening a distant chapter.
        let margin = if self.scrolled {
            18
        } else if rows.is_empty() {
            // Queue the first illustration after a title and introduction
            // immediately, before the first layout reports its actual rows.
            4
        } else {
            2
        };
        let index = |row| self.sources.partition_point(|(at, _)| *at < row);
        let visible = index(rows.start)..index(rows.end);
        let first = visible
            .start
            .saturating_sub(NEIGHBOURS)
            .max(index(rows.start.saturating_sub(margin)));
        let last = (visible.end + NEIGHBOURS).min(index(rows.end.saturating_add(margin)));
        // Keep an already requested neighbour across a short reversal.
        // A jump to a different window must never fetch the intervening gap.
        let wanted = if first < last && first < self.requested.end && self.requested.start < last {
            self.requested.start.clamp(first.saturating_sub(1), first)
                ..self.requested.end.clamp(last, last + 1)
        } else {
            first..last
        };
        (visible, wanted)
    }

    fn refresh(&mut self, s: &State, file: &File) -> bool {
        let (visible, requested) = self.window(&file.visible);
        let (first, last) = (requested.start, requested.end);
        if self.requested == requested {
            return false;
        }
        self.requested = requested;
        let wanted = self.sources[first..last]
            .iter()
            .map(|(_, src)| src.as_str())
            .collect::<HashSet<_>>();
        let old_len = self.active.len();
        self.active.retain(|src, _| wanted.contains(src.as_str()));
        if old_len == self.active.len() && old_len == wanted.len() {
            return false;
        }
        // Queue visible work before the pictures on either side.
        let mut redraw = false;
        for (_, src) in self.sources[visible.clone()]
            .iter()
            .chain(&self.sources[visible.end..last])
            .chain(self.sources[first..visible.start].iter().rev())
        {
            if self.active.contains_key(src) {
                continue;
            }
            let picture = local_image(src, &file.directory)
                .ok()
                .flatten()
                .and_then(|(path, _)| s.image_preview(&path, COLUMN_WIDTH))
                .map(|image| Picture {
                    loading: !image.is_ready(),
                    image,
                });
            // Unrequested and decoding rows reserve the same space. The
            // decoder wakes the window when pixels are ready. Evicting an
            // offscreen handle alone doesn't change anything on screen.
            redraw |= picture.as_ref().is_none_or(|p| !p.loading);
            self.active.insert(src.to_owned(), picture);
        }
        redraw
    }
}

pub struct Reader {
    files: Vec<File>,
    index: usize,
    pictures: Pictures,
}

impl Reader {
    pub fn read(s: &State, paths: &[&Path]) -> Result<Option<Self>, String> {
        if paths.is_empty() {
            return Ok(None);
        }
        let mut files = Vec::with_capacity(paths.len());
        for path in paths {
            files.push(File::read(path).map_err(|e| format!("{}：{e}", path.display()))?);
        }
        let pictures = Pictures::open(s, &files[0]);
        Ok(Some(Self {
            files,
            index: 0,
            pictures,
        }))
    }

    #[cfg(test)]
    pub(crate) fn images_loading(&self) -> bool {
        self.pictures
            .active
            .values()
            .flatten()
            .any(|entry| entry.loading)
    }

    pub(crate) fn poll_images(&mut self) -> bool {
        let mut changed = false;
        for picture in self.pictures.active.values_mut().flatten() {
            if picture.loading && picture.image.is_ready() {
                picture.loading = false;
                changed = true;
            }
        }
        changed
    }

    fn block_image(s: &State, src: &str, alt: &str) -> BlockImage {
        let Some(reader) = s.reader.as_ref() else {
            return BlockImage::Missing;
        };
        let muted = doc_style::muted(s.theme());
        let detail = match reader.pictures.active.get(src) {
            Some(None) => None,
            Some(Some(picture)) if !picture.loading => match picture.image.error() {
                None => return BlockImage::Picture(picture.image.clone()),
                Some(error) => Some(error.to_string()),
            },
            _ => {
                // The virtual row already holds the picture's space. Do not
                // shape labels or show an error while the decoder is working.
                let loading = s.tr("正在加载图片");
                let line = el()
                    .w_full()
                    .h(24.)
                    .radius(4.)
                    .fill(c(muted).alpha(0.08))
                    .role("image")
                    .label(if alt.is_empty() { loading } else { alt })
                    .help(loading);
                return BlockImage::Status(Box::new(line));
            }
        };
        let status = s.tr("图片无法读取");
        let caption = if alt.is_empty() {
            status.to_owned()
        } else {
            format!("{status} · {alt}")
        };
        let mut line = row()
            .w_full()
            .h(24.)
            .center_y()
            .gap(6.)
            .role("image")
            .label(if alt.is_empty() { status } else { alt })
            .child(ico(&IMAGE, 15.).color(c(muted)).inert())
            .child(
                label(caption, text::SM, weight::REGULAR, muted)
                    .shrink()
                    .truncate(),
            );
        if let Some(detail) = detail {
            line = line.help(detail);
        }
        BlockImage::Status(Box::new(line))
    }

    fn step_button(&self, s: &State, next: bool) -> El {
        let (key, title, angle, target) = if next {
            (
                "reader-next",
                "下一个文件",
                0.,
                (self.index + 1) % self.files.len(),
            )
        } else {
            (
                "reader-previous",
                "上一个文件",
                std::f32::consts::PI,
                (self.index + self.files.len() - 1) % self.files.len(),
            )
        };
        el().key(key)
            .size(control::ICON_BTN_MD, control::ICON_BTN_MD)
            .center()
            .role("button")
            .label(s.tr(title))
            .help(s.tr(title))
            .focusable(true)
            .cursor(Cursor::Pointer)
            .radius(radius::SM)
            .hover(ui::nav_hover(s))
            .focus_ring(2., 2., c(ui::accent(s)))
            .child(
                ico(&CHEVRON_RIGHT, control::ICON_MD)
                    .rotate(angle)
                    .color(c(doc_style::ink(s.theme()))),
            )
            .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                if let Some(mut reader) = s.reader.take() {
                    reader.index = target;
                    reader.pictures = Pictures::open(s, &reader.files[target]);
                    tx.scroll_to_instant("reader-scroll", 0., reader.files[target].scroll_y.get());
                    s.reader = Some(reader);
                    tx.instant();
                }
            })
    }

    pub fn view(&self, s: &State, w: f32, h: f32) -> El {
        let file = &self.files[self.index];
        let theme = s.theme();
        let ink = doc_style::ink(theme);
        let chrome_accent = ui::accent(s);
        let accent = doc_style::accent(s);
        let colors = doc_style::colors(theme);
        let muted = doc_style::muted(theme);
        let mut bar = row()
            .key("reader-toolbar")
            .w_full()
            .h(ui::EDITOR_TOOLBAR_HEIGHT.max(ui::window_content_top(s)))
            .pl(crate::platform::CHROME_LEADING)
            .pr(s.window_chrome.get().trailing + 14.)
            .center_y()
            .gap(10.)
            .window_drag()
            .child(
                row()
                    .key("reader-back")
                    .h(control::BTN_SM_H)
                    .px(control::BTN_SM_PX)
                    .center_y()
                    .gap(6.)
                    .radius(radius::SM)
                    .hover(ui::nav_hover(s))
                    .focus_ring(2., 2., c(chrome_accent))
                    .role("button")
                    .label(s.tr("返回笔记"))
                    .help(s.tr("返回笔记 · Esc"))
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .child(ico(&ARROW_LEFT, control::ICON_MD).color(c(ink)))
                    .child(label(s.tr("返回笔记"), text::BASE, weight::MEDIUM, ink))
                    .on_press_tx(State::close_reader),
            )
            .child(el().size(1., 16.).fill(c(colors.border)).inert())
            .child(ico(&crate::icons::FILE_TEXT, 15.).color(c(muted)).inert())
            .child(
                label(&file.name, text::BASE, weight::MEDIUM, ink)
                    .key("reader-filename")
                    .shrink()
                    .truncate(),
            )
            .child(
                el().key("reader-mode")
                    .h(21.)
                    .px(7.)
                    .radius(radius::XS)
                    .center()
                    .fill(c(ui::accent_soft(s)))
                    .child(label(s.tr("临时阅读"), text::SM, weight::MEDIUM, chrome_accent)),
            )
            .child(el().grow(1.));
        if self.files.len() > 1 {
            bar = bar
                .child(self.step_button(s, false))
                .child(label(
                    format!("{} / {}", self.index + 1, self.files.len()),
                    text::SM,
                    weight::MEDIUM,
                    muted,
                ))
                .child(self.step_button(s, true));
        }

        let width = (w - 96.).min(COLUMN_WIDTH);
        let mut style = MarkdownStyle::from_kit(&doc_style::kit(s))
            .text_width(width)
            .text(c(ink))
            .muted(c(accent))
            .link(c(accent))
            .link_hover(c(doc_style::primary(s)))
            .selection(doc_style::selection(s))
            .list(24., 8.)
            .task_checkbox(
                16.,
                3.,
                0.,
                None,
                c(doc_style::primary(s)),
                Color::WHITE,
                Color::TRANSPARENT,
                doc_style::checkbox_border(theme),
            )
            .rule(c(colors.border))
            .quote(doc_style::quote_rule(theme), 3., 11., c(muted))
            .inline_code_bg(c(colors.inset))
            .code_block(c(colors.inset), c(colors.border))
            .code_block_font(doc_style::code_font())
            .code_block_padding(16., 14.)
            .syntax_theme(doc_style::syntax(theme))
            .table_full_width(true)
            .table_font(doc_style::table_font(false))
            .table_cell_padding(12., 9.)
            .table_header_fill(c(colors.inset))
            .table_header_text(c(ink))
            .table_header_weight(weight::MEDIUM)
            .table_outline(Some(c(colors.border)))
            .table_rules(c(colors.border))
            .body_font(s.body_style());
        for level in 1..=4 {
            let (size, line, weight) = s.heading_style(level);
            style = style.heading_font(
                level,
                ui::font(size, weight).lh(line).tracking(-0.02 * size),
            );
        }
        let body = rune::memo(&file.key, &style, || {
            let mut content = Markdown::new(&file.source)
                .tasks_read_only()
                .selectable(true)
                .scroll_wide(true)
                .link_help(|url| Some(url.to_owned()))
                .on_link_tx(|s: &mut State, url, tx| {
                    if let Err(error) = tx.open_url(url) {
                        s.message = Some(format!("{}：{error}", s.tr("无法打开链接")));
                    }
                });
            if !self.pictures.sources.is_empty() {
                content = content.block_images(Self::block_image);
            }
            let body = content
                .render(&style)
                .growth(rune::GrowthSpec {
                    spring: rune::Spring::NONE,
                    ..Default::default()
                })
                // Estimate one line of body text plus the paragraph gap.
                .virtual_blocks(
                    s.body_style().line_height + 12.,
                    &file.heights,
                    |s: &State, row| {
                        let pictures = &s.reader.as_ref()?.pictures;
                        let start = pictures.sources.partition_point(|(index, _)| *index < row);
                        let loading = pictures.sources[start..]
                            .iter()
                            .take_while(|(index, _)| *index == row)
                            .any(|(_, src)| match pictures.active.get(src) {
                                None => true,
                                Some(Some(picture)) => picture.loading,
                                Some(None) => false,
                            });
                        loading.then_some(220.)
                    },
                )
                .virtual_rows_version(&file.key);
            if self.pictures.sources.is_empty() {
                return body;
            }
            let key = file.key.clone();
            body.on_visible_rows(move |s: &mut State, visible| {
                let Some(mut reader) = s.reader.take() else {
                    return false;
                };
                let file = &mut reader.files[reader.index];
                let changed = if file.key == key {
                    file.visible = visible;
                    reader.pictures.refresh(s, file)
                } else {
                    false
                };
                s.reader = Some(reader);
                changed
            })
        });
        let scroll_y = Rc::clone(&file.scroll_y);
        let scroll = col()
            .key("reader-scroll")
            .w_full()
            .grow(1.)
            .min_h(0.)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .scroll_anchor()
            .on_scroll_offset(move |pos| scroll_y.set(pos.offset[1]))
            .child(
                col()
                    .key("reader-page")
                    .w(width)
                    .ml((w - width) / 2.)
                    .pt(doc_style::PAGE_TOP_INSET)
                    .pb(64.)
                    .child(body),
            );
        col()
            .key("markdown-reader")
            .size(w, h)
            .fill(c(colors.page))
            .child(bar)
            .child(doc_style::toolbar_rule(s, w))
            .child(scroll.scroll_bar_styled(ui::editor_scrollbar(theme)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_window_bounds_nested_prefetch_and_releases_distant_ranges() {
        let mut pictures = Pictures::default();
        pictures.sources.push((0, "cover".into()));
        pictures
            .sources
            .extend((1..=50).map(|i| (1, format!("nested{i}"))));
        pictures
            .sources
            .extend((100..180).map(|i| (i, format!("end{i}"))));

        // Before scrolling, a big offscreen block must not queue an album.
        let (shown, initial) = pictures.window(&(0..0));
        assert!(shown.is_empty());
        assert_eq!(initial, 0..2);
        pictures.requested = initial;
        let (shown, first) = pictures.window(&(0..1));
        assert_eq!(shown, 0..1);
        assert_eq!(first, 0..3);
        pictures.requested = first;
        let (shown, distant) = pictures.window(&(140..142));
        assert_eq!(shown, 91..93);
        assert_eq!(distant, 89..95);
        pictures.requested = distant;
        let (_, empty) = pictures.window(&(42..53));
        assert!(empty.is_empty());

        let (visible, nested) = pictures.window(&(1..2));
        assert_eq!(visible, 1..51);
        assert_eq!(nested, 0..51);
    }
}
