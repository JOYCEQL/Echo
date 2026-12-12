//! Embedded page and navigation artwork. Decode once using the app's image cache.
use rune::{El, ImageCache, Pixels, el};

#[derive(Default)]
pub struct PageIcons {
    document: Pixels,
    whiteboard: Pixels,
    pub sidebar_paper: Pixels,
    app: std::cell::OnceCell<Pixels>,
}

impl PageIcons {
    pub fn load(&mut self, cache: &ImageCache) {
        self.sidebar_paper = cache
            .load(include_bytes!("../assets/navigation/paper.png").as_slice())
            .pixels().clone();
        self.document = cache
            .load(include_bytes!("../assets/pages/document.png").as_slice())
            .pixels().clone();
        self.whiteboard = cache
            .load(include_bytes!("../assets/pages/whiteboard.png").as_slice())
            .pixels().clone();
    }

    pub fn render(&self, format: crate::doc_core::NoteFormat, size: f32) -> El {
        let pixels = match format {
            crate::doc_core::NoteFormat::Document => &self.document,
            crate::doc_core::NoteFormat::Whiteboard => &self.whiteboard,
        };
        el().size(size, size).min_w(size).min_h(size).pixels(pixels).inert()
    }

    pub fn app_icon(&self, cache: Option<&ImageCache>, size: f32) -> El {
        let icon = el().size(size, size).min_w(size).min_h(size).inert();
        let Some(cache) = cache else { return icon };
        icon.pixels(self.app.get_or_init(|| {
            cache.load(include_bytes!("../packaging/Echo-settings.png").as_slice()).pixels().clone()
        }))
    }
}
