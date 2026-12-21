//! File and system clipboard operations stay outside the drawing model.
use super::*;
use resvg::{tiny_skia, usvg};

fn png(scene: &Scene) -> Result<Vec<u8>, String> {
    let mut opts = usvg::Options::default();
    opts.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(&scene.svg(), &opts).map_err(|e| e.to_string())?;
    let size = tree.size();
    let (w, h) = (
        (size.width() * 2.).ceil() as u32,
        (size.height() * 2.).ceil() as u32,
    );
    if w as u64 * h as u64 > 48_000_000 {
        return Err("PNG exceeds 48 megapixels".into());
    }
    let mut pixels = tiny_skia::Pixmap::new(w, h).ok_or("Invalid PNG size")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(2., 2.),
        &mut pixels.as_mut(),
    );
    pixels.encode_png().map_err(|e| e.to_string())
}
pub fn export(scene: &Scene, extension: &str) -> Result<Vec<u8>, String> {
    match extension {
        "svg" => Ok(scene.svg().into_bytes()),
        "excalidraw" => scene.to_excalidraw().map(String::into_bytes),
        "png" => png(scene),
        _ => Err("Unsupported whiteboard format".into()),
    }
}
pub fn copy_png(s: &mut State, selection_only: bool, tx: &mut Tx) {
    let Some(scene) = s.note().and_then(|n| n.board.as_ref()) else {
        return;
    };
    let subset;
    let target = if selection_only && !s.board.selected().is_empty() {
        subset = s.board.subset(scene);
        &subset
    } else {
        scene
    };
    if target.items.is_empty() {
        s.message = Some(s.tr("白板为空，没有可复制的内容").into());
        return;
    }
    match png(target).and_then(|bytes| {
        rune::ClipboardImage::from_png(bytes)
            .ok_or_else(|| s.tr("无法生成剪贴板图片").to_owned())
    }) {
        Ok(image) => {
            tx.copy_rich(rune::ClipboardContent::default().with_image(image));
            s.message = Some(s.tr("已复制图片到剪贴板").into());
        }
        Err(msg) => s.message = Some(msg),
    }
}
pub(super) fn save_selection(s: &State, extension: &'static str, tx: &mut Tx) {
    let Some(note) = s.note() else {
        return;
    };
    let Some(scene) = &note.board else {
        return;
    };
    let subset = s.board.subset(scene);
    let dialog = rune::FileDialogOptions {
        file_name: Some(format!("{}-selection.{extension}", note.title)),
        ..Default::default()
    }
    .filter(extension, &[extension]);
    tx.save_file(dialog, move |s: &mut State, result, tx| {
        let saved = match result {
            Ok(Some(path)) => export(&subset, extension)
                .and_then(|bytes| std::fs::write(path, bytes).map_err(|e| e.to_string())),
            Ok(None) => return,
            Err(err) => Err(err.to_string()),
        };
        s.message = Some(match saved {
            Ok(()) => s.tr("已导出").into(),
            Err(msg) => msg,
        });
        tx.instant();
    });
}
const PREFIX: &str = "echo-board:";
pub(super) fn copy(s: &mut State, cut: bool, tx: &mut Tx) {
    if s.board.selected().is_empty() {
        return;
    }
    let Some(scene) = s.note().and_then(|n| n.board.as_ref()) else {
        return;
    };
    match serde_json::to_string(&s.board.subset(scene)) {
        Ok(data) => {
            tx.copy(format!("{PREFIX}{data}"));
            if cut {
                update(s, |c, sc| c.delete(sc));
            }
        }
        Err(e) => s.message = Some(e.to_string()),
    }
}
pub(super) fn paste(s: &State, tx: &mut Tx) {
    let note = s.current.clone();
    tx.read_clipboard(move |s: &mut State, data, tx| {
        if s.current != note || s.board.view_only || s.board.busy() {
            return;
        }
        if let Some(json) = data.text().strip_prefix(PREFIX) {
            match serde_json::from_str::<Scene>(json)
                .map_err(|e| e.to_string())
                .and_then(|sc| {
                    sc.validate()?;
                    Ok(sc)
                }) {
                Ok(sc) => update(s, |c, scene| c.paste(scene, sc)),
                Err(e) => s.message = Some(e),
            }
        } else if let Some(img) = data.image() {
            let (w, h) = img.size();
            let pic = PictureData::new("image/png", img.png());
            match pic.validate() {
                Ok(()) => update(s, |c, sc| c.insert_picture(sc, pic, [w as f32, h as f32])),
                Err(e) => s.message = Some(e),
            }
        } else if !data.text().trim().is_empty() {
            update(s, |c, sc| c.insert_text(sc, data.text(), view::text_size));
        }
        tx.instant();
    });
}
