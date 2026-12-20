//! Navigation glyphs for spaces, drag previews and page lists.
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

// Bake the two appearances into static SVGs so Rune can cache each colour at each scale.
macro_rules! folder {
    ($name:expr, $tab:literal, $front:literal, $ink:literal) => {
        Icon {
            name: concat!("echo-nav-folder-", $name),
            view: 18.,
            body: concat!(
                r#"<g fill="none" stroke-linecap="round" stroke-linejoin="round" stroke=""#, $ink, r#"">"#,
                r#"<path fill=""#, $tab, r#"" stroke-width="1.2" d="M1.55 13.42V4.2c0-1.03.66-1.7 1.72-1.7h3.5c.55 0 .9.16 1.23.57l1.28 1.57h5.57c.84 0 1.53.65 1.53 1.53v7.21c0 1.06-.77 1.87-1.85 1.87H3.4c-1 0-1.85-.81-1.85-1.83Z"/>"#,
                r##"<rect x="3.05" y="5.85" width="11.9" height="5.95" rx="1.05" fill="#fefdf6" stroke="none"/>"##,
                r#"<path fill=""#, $front, r#"" stroke-width="1.22" d="M1.4 8.8c0-.83.56-1.35 1.35-1.35h12.5c.79 0 1.35.52 1.35 1.35l-.45 4.66a2.1 2.1 0 0 1-2.09 1.91H3.94c-1.08 0-2-.85-2.09-1.91Z"/>"#,
                r#"<path d="M10.9 10.35h2.63" stroke-width="1.32"/></g>"#,
            ),
        }
    };
}

macro_rules! folder_pair {
    ($name:literal, $tab:literal, $pale:literal, $deep:literal, $bright:literal) => {
        [
            folder!($name, $tab, $pale, $deep),
            folder!(concat!($name, "-dark"), $tab, $deep, $bright),
        ]
    };
}

static FOLDERS: [[Icon; 2]; 6] = [
    folder_pair!("blue",   "#5b81be", "#ddeafc", "#385a89", "#97bcf7"),
    folder_pair!("orange", "#c97857", "#fbe1cc", "#9a543a", "#f5b082"),
    folder_pair!("violet", "#966fb9", "#efe1fd", "#704f8d", "#cea8f5"),
    folder_pair!("teal",   "#499284", "#d1f1e4", "#27635a", "#82d0ba"),
    folder_pair!("rose",   "#c67082", "#fde2e7", "#994f5f", "#f8acbd"),
    folder_pair!("amber",  "#b88730", "#faebc6", "#875c20", "#f4cd7d"),
];

fn folder_icon(book: &str, theme: Theme) -> &'static Icon {
    // Use the persistent key, independent of display names, language and rail order.
    let slot = match crate::library_data::english_space_name(book) {
        "Work" => 0,
        "Product" => 1,
        "Design" => 2,
        "Study" => 3,
        "Life" => 4,
        "Ideas" => 5,
        custom => {
            let hash = custom.bytes().fold(0x811c9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x01000193));
            hash as usize % FOLDERS.len()
        }
    };
    &FOLDERS[slot][theme.is_dark() as usize]
}

pub fn sidebar_space(book: &str, theme: Theme) -> El {
    rune::icon(folder_icon(book, theme), crate::navigation::RAIL_GLYPH_SIZE).inert()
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
