//! Export the entire page independent of the viewport (Markdown & PDF).
use crate::{
    doc_core::{DocAlign, DocBlock, DocBlockKind, DocDocument, RichText},
    model::State,
};
use std::path::{Path, PathBuf};

fn copy_images(
    blocks: &mut [DocBlock],
    root: &Path,
    assets: &Path,
    asset_name: &str,
) -> Result<(), String> {
    for block in blocks {
        if let DocBlockKind::Image { src, .. } = &mut block.kind {
            let builtin = match src.as_str() {
                "builtin:architecture" => Some((
                    "architecture.png",
                    include_bytes!("../assets/architecture.png").as_slice(),
                )),
                "builtin:handwritten" => Some((
                    "handwritten.png",
                    include_bytes!("../assets/handwritten.png").as_slice(),
                )),
                _ => None,
            };
            if let Some((name, bytes)) = builtin {
                std::fs::create_dir_all(assets).map_err(|e| e.to_string())?;
                std::fs::write(assets.join(name), bytes).map_err(|e| e.to_string())?;
                *src = format!("{asset_name}/{name}");
            } else if src.starts_with("images/") {
                let file = Path::new(src)
                    .file_name()
                    .ok_or("Invalid image path")?
                    .to_string_lossy()
                    .into_owned();
                std::fs::create_dir_all(assets).map_err(|e| e.to_string())?;
                std::fs::copy(root.join(&*src), assets.join(&file)).map_err(|e| e.to_string())?;
                *src = format!("{asset_name}/{file}");
            }
        }
        copy_images(&mut block.children, root, assets, asset_name)?;
    }
    Ok(())
}

impl State {
    pub fn export_markdown(&mut self, path: &Path) {
        self.finish_edit();
        if self.document_save_failed {
            return;
        }
        let result = self.write_markdown_export(path);
        self.message = Some(match result {
            Ok(()) => format!("{} {}", self.tr("已导出"), path.display()),
            Err(error) => format!("{}: {error}", self.tr("无法导出 Markdown")),
        });
    }

    pub fn export_pdf(&mut self, path: &Path) {
        self.finish_edit();
        if self.document_save_failed {
            return;
        }
        let result = self.write_pdf_export(path);
        self.message = Some(match result {
            Ok(()) => format!("{} {}", self.tr("已导出"), path.display()),
            Err(error) => format!("{}: {error}", self.tr("无法导出 PDF")),
        });
    }

    fn write_markdown_export(&self, path: &Path) -> Result<(), String> {
        let note = self.note().ok_or("No active note")?;
        let mut doc = note.doc.clone().ok_or("Document payload is missing")?;
        let stem = path
            .file_stem()
            .ok_or("Export file name is missing")?
            .to_string_lossy();
        let asset_name = format!("{stem}.assets");
        let assets = path
            .parent()
            .ok_or("Export parent is missing")?
            .join(&asset_name);
        copy_images(&mut doc.blocks, &self.store.root, &assets, &asset_name)?;
        let content = crate::file_format::document_markdown(&doc)?;
        std::fs::write(path, content).map_err(|error| error.to_string())
    }

    fn write_pdf_export(&self, path: &Path) -> Result<(), String> {
        let note = self.note().ok_or("No active note")?;
        let doc = note.doc.as_ref().ok_or("Document payload is missing")?;
        let html = document_html(doc, &self.store.root);
        html_to_pdf(&html, path)
    }
}

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn image_data_uri(src: &str, root: &Path) -> Option<String> {
    let (mime, bytes): (&str, Vec<u8>) = match src {
        "builtin:architecture" => ("image/png", include_bytes!("../assets/architecture.png").to_vec()),
        "builtin:handwritten" => ("image/png", include_bytes!("../assets/handwritten.png").to_vec()),
        _ if src.starts_with("images/") => {
            let full = crate::storage::safe_path(root, src).ok()?;
            let data = std::fs::read(&full).ok()?;
            let ext = full
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let mime = match ext.as_str() {
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                "gif" => "image/gif",
                "svg" => "image/svg+xml",
                _ => "image/png",
            };
            (mime, data)
        }
        _ => return None,
    };
    Some(format!("data:{mime};base64,{}", base64_encode(&bytes)))
}

fn text_color_css(name: &str) -> &'static str {
    match name {
        "red" => "#c93b3b",
        "orange" => "#c8651b",
        "yellow" => "#9f7a10",
        "green" => "#1f7a54",
        "blue" => "#2762b5",
        "purple" => "#6d48b8",
        "gray" => "#6b7280",
        _ => "inherit",
    }
}

fn text_bg_css(name: &str) -> &'static str {
    match name {
        "red" => "#fdecec",
        "orange" => "#fff1e2",
        "yellow" => "#fef7d6",
        "green" => "#e8f7ef",
        "blue" => "#e9f2fe",
        "purple" => "#f2ecfe",
        "gray" => "#eff1f5",
        _ => "transparent",
    }
}

fn callout_colors(palette: &str) -> (&'static str, &'static str) {
    match palette {
        "blue" => ("#eef5ff", "#c7ddfc"),
        "green" => ("#ecf8f1", "#bfe8d0"),
        "purple" => ("#f4effe", "#d8c7fb"),
        "red" => ("#fdf0ef", "#f4c8c4"),
        "gray" => ("#f3f4f6", "#dde1e8"),
        _ => ("#fff5eb", "#f7d7b8"),
    }
}

/// Render plain text fragment with inline `$formula$` math converted to embedded SVG when valid.
fn render_inline_text_with_math(s: &str) -> String {
    if !s.contains('$') {
        return escape_html(s).replace('\n', "<br>");
    }
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let mut plain_start = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && (i == 0 || bytes[i - 1] != b'\\') {
            if let Some(rel_end) = s[i + 1..].find('$') {
                let end = i + 1 + rel_end;
                let expr = &s[i + 1..end];
                if !expr.is_empty()
                    && !expr.starts_with(' ')
                    && !expr.ends_with(' ')
                    && !expr.contains('\n')
                    && let Ok(svg) = crate::rich_render::render_formula_svg(expr, 0x1d2129, 15.5, true)
                {
                    out.push_str(&escape_html(&s[plain_start..i]).replace('\n', "<br>"));
                    out.push_str("<span class=\"inline-math\">");
                    out.push_str(&svg);
                    out.push_str("</span>");
                    i = end + 1;
                    plain_start = i;
                    continue;
                }
            }
        }
        i += 1;
    }
    out.push_str(&escape_html(&s[plain_start..]).replace('\n', "<br>"));
    out
}

fn render_rich_text(rt: &RichText) -> String {
    if rt.text.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for (range, m) in rt.iter_spans() {
        let slice = &rt.text[range];
        let mut inner = if m.code {
            format!("<code>{}</code>", escape_html(slice))
        } else {
            render_inline_text_with_math(slice)
        };
        if m.bold {
            inner = format!("<strong>{inner}</strong>");
        }
        if m.italic {
            inner = format!("<em>{inner}</em>");
        }
        if m.underline {
            inner = format!("<u>{inner}</u>");
        }
        if m.strike {
            inner = format!("<s>{inner}</s>");
        }
        let mut styles = Vec::new();
        if let Some(col) = &m.color {
            styles.push(format!("color:{}", text_color_css(col)));
        }
        if let Some(bg) = &m.bg {
            styles.push(format!(
                "background:{};padding:0 3px;border-radius:3px",
                text_bg_css(bg)
            ));
        }
        if !styles.is_empty() {
            inner = format!("<span style=\"{}\">{inner}</span>", styles.join(";"));
        }
        if let Some(link) = &m.link {
            let safe = if link.starts_with("http://")
                || link.starts_with("https://")
                || link.starts_with("mailto:")
            {
                link.as_str()
            } else {
                "#"
            };
            inner = format!("<a href=\"{}\">{inner}</a>", escape_html(safe));
        }
        out.push_str(&inner);
    }
    out
}

fn align_style(align: DocAlign) -> &'static str {
    match align {
        DocAlign::Left => "",
        DocAlign::Center => "text-align:center;",
        DocAlign::Right => "text-align:right;",
    }
}

fn render_table_cell(raw: &str) -> String {
    let mut opts = pulldown_cmark::Options::empty();
    opts.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    let parser = pulldown_cmark::Parser::new_ext(raw, opts);
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);
    let trimmed = html.trim();
    trimmed
        .strip_prefix("<p>")
        .and_then(|s| s.strip_suffix("</p>"))
        .unwrap_or(trimmed)
        .to_owned()
}

fn render_blocks_html(blocks: &[DocBlock], root: &Path, out: &mut String) {
    let mut i = 0;
    while i < blocks.len() {
        match &blocks[i].kind {
            DocBlockKind::Bullet => {
                out.push_str("<ul>");
                while i < blocks.len() && matches!(blocks[i].kind, DocBlockKind::Bullet) {
                    out.push_str("<li>");
                    out.push_str(&render_rich_text(&blocks[i].text));
                    if !blocks[i].children.is_empty() {
                        render_blocks_html(&blocks[i].children, root, out);
                    }
                    out.push_str("</li>");
                    i += 1;
                }
                out.push_str("</ul>");
            }
            DocBlockKind::Ordered { start } => {
                let first = start.unwrap_or(1);
                if first != 1 {
                    out.push_str(&format!("<ol start=\"{first}\">"));
                } else {
                    out.push_str("<ol>");
                }
                while i < blocks.len() && matches!(blocks[i].kind, DocBlockKind::Ordered { .. }) {
                    out.push_str("<li>");
                    out.push_str(&render_rich_text(&blocks[i].text));
                    if !blocks[i].children.is_empty() {
                        render_blocks_html(&blocks[i].children, root, out);
                    }
                    out.push_str("</li>");
                    i += 1;
                }
                out.push_str("</ol>");
            }
            DocBlockKind::Todo { .. } => {
                out.push_str("<ul class=\"todo-list\">");
                while i < blocks.len()
                    && let DocBlockKind::Todo { done } = blocks[i].kind
                {
                    let cls = if done { "todo-item done" } else { "todo-item" };
                    let box_svg = if done {
                        "<span class=\"todo-box checked\">✓</span>"
                    } else {
                        "<span class=\"todo-box\"></span>"
                    };
                    out.push_str(&format!(
                        "<li class=\"{cls}\">{box_svg}<span class=\"todo-text\">{}</span>",
                        render_rich_text(&blocks[i].text)
                    ));
                    if !blocks[i].children.is_empty() {
                        render_blocks_html(&blocks[i].children, root, out);
                    }
                    out.push_str("</li>");
                    i += 1;
                }
                out.push_str("</ul>");
            }
            _ => {
                render_single_block(&blocks[i], root, out);
                i += 1;
            }
        }
    }
}

fn render_single_block(b: &DocBlock, root: &Path, out: &mut String) {
    let align = align_style(b.align);
    match &b.kind {
        DocBlockKind::Text => {
            if b.text.is_empty() && b.children.is_empty() {
                out.push_str("<p class=\"empty\">&nbsp;</p>");
            } else {
                out.push_str(&format!(
                    "<p style=\"{align}\">{}</p>",
                    render_rich_text(&b.text)
                ));
            }
            if !b.children.is_empty() {
                render_blocks_html(&b.children, root, out);
            }
        }
        DocBlockKind::Heading { level } => {
            let tag = match level {
                1 => "h2",
                2 => "h3",
                _ => "h4",
            };
            out.push_str(&format!(
                "<{tag} style=\"{align}\">{}</{tag}>",
                render_rich_text(&b.text)
            ));
            if !b.children.is_empty() {
                render_blocks_html(&b.children, root, out);
            }
        }
        DocBlockKind::Quote => {
            out.push_str("<blockquote>");
            if !b.text.is_empty() {
                out.push_str(&format!("<p>{}</p>", render_rich_text(&b.text)));
            }
            if !b.children.is_empty() {
                render_blocks_html(&b.children, root, out);
            }
            out.push_str("</blockquote>");
        }
        DocBlockKind::Callout { emoji, palette } => {
            let (bg, border) = callout_colors(palette);
            out.push_str(&format!(
                "<div class=\"callout\" style=\"background:{bg};border-color:{border}\"><div class=\"callout-icon\">{}</div><div class=\"callout-body\">",
                escape_html(emoji)
            ));
            if !b.text.is_empty() {
                out.push_str(&format!("<p>{}</p>", render_rich_text(&b.text)));
            }
            if !b.children.is_empty() {
                render_blocks_html(&b.children, root, out);
            }
            out.push_str("</div></div>");
        }
        DocBlockKind::Code { lang, .. } => {
            let source = &b.text.text;
            match crate::rich_render::language(lang) {
                Some(true) => {
                    if let Ok(svg) =
                        crate::rich_render::render_formula_svg(source, 0x1d2129, 18.0, false)
                    {
                        out.push_str("<div class=\"math-block\">");
                        out.push_str(&svg);
                        out.push_str("</div>");
                        return;
                    }
                }
                _ => {}
            }
            let badge = if lang.is_empty() || lang.eq_ignore_ascii_case("Plain Text") {
                String::new()
            } else {
                format!("<div class=\"code-lang\">{}</div>", escape_html(lang))
            };
            out.push_str(&format!(
                "<div class=\"code-block\">{badge}<pre><code>{}</code></pre></div>",
                escape_html(source)
            ));
        }
        DocBlockKind::Divider => {
            out.push_str("<hr>");
        }
        DocBlockKind::Image {
            src,
            width,
            caption,
        } => {
            let align_cls = match b.align {
                DocAlign::Left => "align-left",
                DocAlign::Center => "align-center",
                DocAlign::Right => "align-right",
            };
            if let Some(uri) = image_data_uri(src, root) {
                let w_style = width
                    .map(|w| format!("width:{:.0}px;max-width:100%;", w.clamp(60., 760.)))
                    .unwrap_or_else(|| "max-width:100%;".into());
                out.push_str(&format!(
                    "<figure class=\"image-block {align_cls}\"><img src=\"{uri}\" style=\"{w_style}\">",
                ));
                if !caption.trim().is_empty() {
                    out.push_str(&format!("<figcaption>{}</figcaption>", escape_html(caption)));
                }
                out.push_str("</figure>");
            }
        }
        DocBlockKind::Table(t) => {
            out.push_str("<div class=\"table-wrap\"><table>");
            for (r_idx, row) in t.rows.iter().enumerate() {
                if r_idx == 0 {
                    out.push_str("<thead><tr>");
                    for cell in row {
                        out.push_str(&format!("<th>{}</th>", render_table_cell(cell)));
                    }
                    out.push_str("</tr></thead><tbody>");
                } else {
                    out.push_str("<tr>");
                    for cell in row {
                        out.push_str(&format!("<td>{}</td>", render_table_cell(cell)));
                    }
                    out.push_str("</tr>");
                }
            }
            if !t.rows.is_empty() {
                out.push_str("</tbody>");
            }
            out.push_str("</table></div>");
        }
        DocBlockKind::Bullet | DocBlockKind::Ordered { .. } | DocBlockKind::Todo { .. } => {}
    }
}

pub fn document_html(doc: &DocDocument, root: &Path) -> String {
    let title = if doc.title.text.trim().is_empty() {
        "Untitled".to_owned()
    } else {
        doc.title.text.trim().to_owned()
    };
    let mut body = String::new();
    body.push_str(&format!("<h1 class=\"doc-title\">{}</h1>", escape_html(&title)));
    render_blocks_html(&doc.blocks, root, &mut body);

    format!(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<title>{}</title>
<style>
@page {{
  size: A4;
  margin: 18mm 16mm;
}}
* {{ box-sizing: border-box; }}
html, body {{
  margin: 0;
  padding: 0;
  color: #1d2129;
  background: #ffffff;
  font-family: "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  font-size: 14.5px;
  line-height: 1.72;
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}}
article {{
  max-width: 720px;
  margin: 0 auto;
}}
.doc-title {{
  font-size: 28px;
  font-weight: 600;
  line-height: 1.32;
  margin: 0 0 20px 0;
  color: #14171f;
  letter-spacing: -0.01em;
}}
h2 {{ font-size: 21px; font-weight: 600; line-height: 1.38; margin: 24px 0 10px; break-after: avoid; }}
h3 {{ font-size: 17.5px; font-weight: 600; line-height: 1.42; margin: 20px 0 8px; break-after: avoid; }}
h4 {{ font-size: 15.5px; font-weight: 600; line-height: 1.45; margin: 16px 0 6px; break-after: avoid; }}
p {{ margin: 0 0 10px 0; }}
p.empty {{ margin: 0 0 4px 0; }}
a {{ color: #2762b5; text-decoration: underline; text-underline-offset: 2px; }}
code {{
  font-family: "Menlo", "SF Mono", "Consolas", monospace;
  font-size: 0.88em;
  background: #f2f4f7;
  color: #24292f;
  padding: 1px 5px;
  border-radius: 4px;
}}
ul, ol {{ margin: 6px 0 12px 0; padding-left: 24px; }}
li {{ margin: 3px 0; }}
.todo-list {{ list-style: none; padding-left: 2px; }}
.todo-item {{ display: flex; align-items: flex-start; gap: 8px; margin: 4px 0; }}
.todo-box {{
  flex: 0 0 15px;
  width: 15px;
  height: 15px;
  margin-top: 5px;
  border: 1.4px solid #b4bac4;
  border-radius: 4px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  line-height: 1;
}}
.todo-box.checked {{
  background: #4e6ef2;
  border-color: #4e6ef2;
  color: #ffffff;
}}
.todo-item.done > .todo-text {{ color: #86909c; text-decoration: line-through; }}
blockquote {{
  margin: 12px 0;
  padding: 4px 14px;
  border-left: 3px solid #cfd5df;
  color: #4e5969;
}}
.callout {{
  display: flex;
  gap: 10px;
  padding: 12px 14px;
  margin: 14px 0;
  border: 1px solid;
  border-radius: 8px;
  break-inside: avoid;
}}
.callout-icon {{ font-size: 17px; line-height: 1.5; flex-shrink: 0; }}
.callout-body {{ flex: 1; min-width: 0; }}
.callout-body p:last-child {{ margin-bottom: 0; }}
.code-block {{
  margin: 14px 0;
  background: #f7f8fa;
  border: 1px solid #e5e8ef;
  border-radius: 8px;
  overflow: hidden;
  break-inside: avoid;
}}
.code-lang {{
  font-size: 11px;
  color: #6b7280;
  padding: 6px 12px 0;
  font-family: "Menlo", "Consolas", monospace;
}}
.code-block pre {{
  margin: 0;
  padding: 10px 14px 12px;
  white-space: pre-wrap;
  word-break: break-word;
  font-family: "Menlo", "SF Mono", "Consolas", monospace;
  font-size: 12.5px;
  line-height: 1.58;
}}
.code-block pre code {{ background: none; padding: 0; font-size: inherit; }}
.diagram-block, .math-block {{
  margin: 16px 0;
  text-align: center;
  break-inside: avoid;
}}
.diagram-block svg, .math-block svg {{ max-width: 100%; height: auto; }}
.inline-math {{ display: inline-flex; vertical-align: middle; margin: 0 2px; }}
hr {{ border: none; border-top: 1px solid #e5e8ef; margin: 20px 0; }}
.image-block {{ margin: 14px 0; break-inside: avoid; }}
.image-block.align-left {{ text-align: left; }}
.image-block.align-center {{ text-align: center; }}
.image-block.align-right {{ text-align: right; }}
.image-block img {{ border-radius: 6px; height: auto; }}
.image-block figcaption {{ font-size: 12px; color: #6b7280; margin-top: 6px; }}
.table-wrap {{ margin: 14px 0; break-inside: avoid; }}
table {{ width: 100%; border-collapse: collapse; font-size: 13.5px; }}
th, td {{ border: 1px solid #dfe3ea; padding: 7px 10px; text-align: left; vertical-align: top; }}
th {{ background: #f6f7f9; font-weight: 600; }}
</style>
</head>
<body>
<article>{body}</article>
</body>
</html>"#,
        escape_html(&title)
    )
}

fn find_headless_browser() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let candidates: &[&str] = &[
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
    ];
    #[cfg(target_os = "windows")]
    let candidates: &[&str] = &[
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe",
    ];
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let candidates: &[&str] = &[
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
    ];
    candidates.iter().map(PathBuf::from).find(|p| p.is_file())
}

fn file_url(path: &Path) -> String {
    const PATH_ENCODE: &percent_encoding::AsciiSet = &percent_encoding::CONTROLS
        .add(b' ')
        .add(b'#')
        .add(b'%')
        .add(b'?');
    let raw = path.to_string_lossy().replace('\\', "/");
    // Windows `canonicalize` / `tempfile` may emit verbatim `\\?\C:\...` paths.
    let raw = raw.strip_prefix("//?/").unwrap_or(&raw);
    let encoded = percent_encoding::utf8_percent_encode(raw, PATH_ENCODE);
    if raw.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

fn render_pdf_with_browser(browser: &Path, html_path: &Path, out_pdf: &Path) -> Result<(), String> {
    let profile = tempfile::tempdir().map_err(|e| e.to_string())?;
    let url = file_url(html_path);
    for headless_flag in ["--headless=new", "--headless"] {
        let mut cmd = std::process::Command::new(browser);
        cmd.arg(headless_flag)
            .arg("--no-sandbox")
            .arg("--disable-gpu")
            .arg("--disable-extensions")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--no-pdf-header-footer")
            .arg(format!("--user-data-dir={}", profile.path().display()))
            .arg(format!("--print-to-pdf={}", out_pdf.display()))
            .arg(&url);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
        }
        let status = cmd.output().map_err(|e| e.to_string())?;
        if status.status.success() && is_valid_pdf(out_pdf) {
            return Ok(());
        }
    }
    Err("Browser PDF rendering failed".into())
}

#[cfg(target_os = "macos")]
fn render_pdf_with_macos_webkit(html_path: &Path, out_pdf: &Path) -> Result<(), String> {
    // Fallback using macOS built-in WebKit via swift (no external browser needed).
    let script = r#"
import Foundation
import AppKit
import WebKit

let args = CommandLine.arguments
let htmlURL = URL(fileURLWithPath: args[1])
let pdfURL = URL(fileURLWithPath: args[2])

final class Exporter: NSObject, WKNavigationDelegate {
    let webView: WKWebView
    let pdfURL: URL
    init(pdfURL: URL) {
        self.pdfURL = pdfURL
        let cfg = WKWebViewConfiguration()
        self.webView = WKWebView(frame: NSRect(x: 0, y: 0, width: 794, height: 1123), configuration: cfg)
        super.init()
        self.webView.navigationDelegate = self
    }
    func start(_ url: URL) {
        self.webView.loadFileURL(url, allowingReadAccessTo: url.deletingLastPathComponent())
    }
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        let info = NSPrintInfo.shared.copy() as! NSPrintInfo
        info.paperSize = NSSize(width: 595.28, height: 841.89)
        info.topMargin = 48
        info.bottomMargin = 48
        info.leftMargin = 44
        info.rightMargin = 44
        info.jobDisposition = .save
        info.dictionary()[NSPrintInfo.AttributeKey.jobSavingURL] = self.pdfURL
        let op = webView.printOperation(with: info)
        op.showsPrintPanel = false
        op.showsProgressPanel = false
        op.run()
        exit(0)
    }
    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        fputs(error.localizedDescription, stderr)
        exit(1)
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let exporter = Exporter(pdfURL: pdfURL)
exporter.start(htmlURL)
RunLoop.main.run(until: Date(timeIntervalSinceNow: 15))
exit(2)
"#;
    let swift_file = tempfile::Builder::new()
        .suffix(".swift")
        .tempfile()
        .map_err(|e| e.to_string())?;
    std::fs::write(swift_file.path(), script).map_err(|e| e.to_string())?;
    let output = std::process::Command::new("/usr/bin/swift")
        .arg(swift_file.path())
        .arg(html_path)
        .arg(out_pdf)
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() && is_valid_pdf(out_pdf) {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

fn is_valid_pdf(path: &Path) -> bool {
    std::fs::read(path)
        .map(|bytes| bytes.starts_with(b"%PDF-"))
        .unwrap_or(false)
}

pub fn html_to_pdf(html: &str, out_pdf: &Path) -> Result<(), String> {
    let temp = tempfile::Builder::new()
        .suffix(".html")
        .tempfile()
        .map_err(|e| e.to_string())?;
    std::fs::write(temp.path(), html).map_err(|e| e.to_string())?;

    if let Some(browser) = find_headless_browser() {
        if render_pdf_with_browser(&browser, temp.path(), out_pdf).is_ok() {
            return Ok(());
        }
    }
    #[cfg(target_os = "macos")]
    {
        if render_pdf_with_macos_webkit(temp.path(), out_pdf).is_ok() {
            return Ok(());
        }
    }
    Err("No PDF renderer available (install Chrome/Edge or use macOS WebKit)".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc_core::{DocBlock, DocBlockKind, DocDocument, RichText};

    fn block(id: u64, kind: DocBlockKind, text: RichText) -> DocBlock {
        DocBlock {
            id,
            kind,
            align: DocAlign::Left,
            bg: None,
            folded: false,
            text,
            children: vec![],
        }
    }

    #[test]
    fn document_html_renders_rich_blocks_tables_and_math() {
        let mut doc = DocDocument::empty();
        doc.title = RichText::plain("测试导出 PDF");
        doc.blocks = vec![
            block(1, DocBlockKind::Heading { level: 1 }, RichText::plain("章节一")),
            block(2, DocBlockKind::Text, RichText::plain("行内公式 $E=mc^2$ 与中文")),
            block(
                4,
                DocBlockKind::Code { lang: "math".into(), wrap: true },
                RichText::plain("a^2 + b^2 = c^2"),
            ),
            block(
                5,
                DocBlockKind::Table(crate::table_data::TableData {
                    rows: vec![
                        vec!["项目".into(), "状态".into()],
                        vec!["PDF 导出".into(), "**已完成**".into()],
                    ],
                    widths: vec![],
                    align: vec![],
                }),
                RichText::default(),
            ),
        ];
        let tmp = tempfile::tempdir().unwrap();
        let html = document_html(&doc, tmp.path());
        assert!(html.contains("测试导出 PDF"));
        assert!(html.contains("<svg"));
        assert!(html.contains("<strong>已完成</strong>"));
        assert!(html.contains("class=\"inline-math\""));
        assert!(html.contains("class=\"math-block\""));
    }

    #[test]
    fn file_url_handles_unix_and_windows_verbatim_paths() {
        assert_eq!(file_url(Path::new("/tmp/a b.html")), "file:///tmp/a%20b.html");
        assert_eq!(
            file_url(Path::new(r"\\?\C:\Users\runner\a b.html")),
            "file:///C:/Users/runner/a%20b.html"
        );
    }

    #[test]
    fn html_to_pdf_produces_valid_pdf_file() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("sample.pdf");
        let mut doc = DocDocument::empty();
        doc.title = RichText::plain("Echo PDF Export");
        doc.blocks[0].text = RichText::plain("你好世界 — Hello PDF!");
        let html = document_html(&doc, tmp.path());
        match html_to_pdf(&html, &out) {
            Ok(()) => {
                let bytes = std::fs::read(&out).unwrap();
                assert!(bytes.starts_with(b"%PDF-"));
                assert!(bytes.len() > 1000);
            }
            Err(err) => {
                // macOS always has built-in WebKit fallback; on non-macOS CI runners
                // headless Edge/Chrome may be unavailable or restricted in Session 0.
                if cfg!(target_os = "macos") || std::env::var_os("CI").is_none() {
                    panic!("PDF export should succeed on this machine: {err}");
                }
            }
        }
    }
}
