//! Temporary Markdown reading. The original workspace remains the only save target.
use crate::{
    icons::{ARROW_LEFT, CHEVRON_RIGHT, ico},
    import::{local_image, read_source},
    model::State,
    tokens::{control, radius, text, weight},
    ui::{self, c, label, theme_ink, theme_muted},
};
use pulldown_cmark::{Event, Parser, Tag};
use rune::{Cursor, El, Image, ScrollSpec, Tx, col, el, row};
use rune_kit::{Markdown, MarkdownStyle, ScrollBar};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
};

const COLUMN_WIDTH: f32 = 760.;

struct File {
    name: String,
    source: String,
    directory: PathBuf,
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
            name,
            source,
            directory: directory.to_owned(),
        })
    }

    fn load_images(&self, s: &State) -> Rc<HashMap<String, Image>> {
        let mut images = HashMap::new();
        for event in Parser::new(&self.source) {
            if let Event::Start(Tag::Image { dest_url, .. }) = event
                && let Ok(Some((file, _))) = local_image(&dest_url, &self.directory)
                && let Some(image) = s.image_preview(&file, COLUMN_WIDTH)
            {
                images.insert(dest_url.into_string(), image);
            }
        }
        Rc::new(images)
    }
}

pub struct Reader {
    files: Vec<File>,
    index: usize,
    // Rune keeps weak references. Hold the active page's images across asynchronous decode and redraw.
    images: Rc<HashMap<String, Image>>,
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
        let images = files[0].load_images(s);
        Ok(Some(Self {
            files,
            index: 0,
            images,
        }))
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
            .child(
                ico(&CHEVRON_RIGHT, control::ICON_MD)
                    .rotate(angle)
                    .color(c(theme_ink(s.theme()))),
            )
            .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                if let Some(mut reader) = s.reader.take() {
                    reader.index = target;
                    reader.images = reader.files[target].load_images(s);
                    s.reader = Some(reader);
                    tx.scroll_to_instant("reader-scroll", 0., 0.);
                    tx.instant();
                }
            })
    }

    pub fn view(&self, s: &State, w: f32, h: f32) -> El {
        let file = &self.files[self.index];
        let ink = theme_ink(s.theme());
        let muted = theme_muted(s.theme());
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
                    .role("button")
                    .label(s.tr("返回笔记"))
                    .help(s.tr("返回笔记 · Esc"))
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .child(ico(&ARROW_LEFT, control::ICON_MD).color(c(ink)))
                    .child(label(s.tr("返回笔记"), text::BASE, weight::MEDIUM, ink))
                    .on_press_tx(State::close_reader),
            )
            .child(
                label(&file.name, text::BASE, weight::MEDIUM, ink)
                    .key("reader-filename")
                    .shrink()
                    .truncate(),
            )
            .child(label(s.tr("临时阅读"), text::SM, weight::REGULAR, muted))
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
        let mut style = MarkdownStyle::from_kit(&ui::kit(s))
            .text_width(width)
            .table_full_width(true)
            .body_font(s.body_style());
        for level in 1..=4 {
            let (size, line, weight) = s.heading_style(level);
            style = style.heading_font(level, ui::font(size, weight).lh(line).tracking(-0.02 * size));
        }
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
        if !self.images.is_empty() {
            let images = Rc::clone(&self.images);
            content = content.images(move |src| images.get(src).cloned());
        }
        let scroll = col()
            .key("reader-scroll")
            .w_full()
            .grow(1.)
            .min_h(0.)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(
                col()
                    .key("reader-page")
                    .w(width)
                    .ml((w - width) / 2.)
                    .pt(28.)
                    .pb(64.)
                    .child(content.render(&style)),
            );
        col()
            .key("markdown-reader")
            .size(w, h)
            .fill(ui::content_sheet(s))
            .child(bar)
            .child(scroll.scroll_bar_styled(ui::editor_scrollbar(s.theme())))
    }
}
