//! Compact, single-ink glyphs shared by the rail, drag previews and page lists.
use crate::{doc_core::NoteFormat, icons::ico, model::Theme, ui::c};
use rune::{El, Icon};

macro_rules! glyph {
    ($name:literal, $view:literal) => {
        &Icon {
            name: concat!("echo-nav-", $name),
            view: $view,
            body: include_str!(concat!("../assets/navigation/", $name, ".svg")),
        }
    };
}

pub fn space(theme: Theme) -> El {
    ico(glyph!("space", 18.), crate::navigation::RAIL_GLYPH_SIZE)
        .color(c(crate::ui::nav_icon(theme)))
        .inert()
}

pub fn layout_switch(theme: Theme, stacked: bool) -> El {
    let glyph = if stacked { glyph!("three-columns", 18.) } else { glyph!("two-columns", 18.) };
    ico(glyph, crate::tokens::control::ICON_MD).color(c(crate::ui::nav_icon(theme))).inert()
}

pub fn page_icon(format: NoteFormat, size: f32, color: u32) -> El {
    let glyph = match format {
        NoteFormat::Document => glyph!("document", 24.),
        NoteFormat::Whiteboard => glyph!("whiteboard", 24.),
    };
    ico(glyph, size).color(c(color)).inert()
}
