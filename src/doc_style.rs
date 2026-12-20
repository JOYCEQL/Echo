//! Presentation shared by editable documents and temporary Markdown reading.
//! Keep this independent of the library, whiteboard and stored rich-text colours.
use crate::{
    doc_core::DocBlockKind,
    icons::{CHECK, FILE_TEXT, ico},
    model::{State, Theme},
    tokens::{control, radius},
    ui::{self, c},
};
use rune::{Color, El, Spring, el};
use rune_kit::syntax::{Syntax, SyntaxTheme};

pub const PAGE_TOP_INSET: f32 = 28.;

// A slightly deeper blue keeps small text legible on pale blue selections.
fn link_blue(theme: Theme) -> u32 {
    theme.choose(0x245bdb, 0x91b6ff)
}

pub fn accent(s: &State) -> u32 {
    link_blue(s.theme())
}

pub fn primary(s: &State) -> u32 {
    s.theme().choose(0x3370ff, 0x5283ff)
}

// Keep white labels legible on blue in both appearances.
pub fn primary_button(s: &State) -> El {
    rune::row()
        .fill(c(s.theme().choose(0x2964e8, 0x3066e3)))
        .hover(c(0x245bdb))
        .press(c(0x194bc2))
        .focus_ring(2., 2., c(accent(s)))
}

pub fn soft(s: &State) -> u32 {
    s.theme().choose(0xeaf1ff, 0x273b5c)
}

pub fn selection(s: &State) -> Color {
    c(s.theme().choose(0x3370ff, 0x6699ff)).alpha(if s.theme().is_dark() { 0.34 } else { 0.22 })
}

pub fn ink(theme: Theme) -> u32 {
    theme.choose(0x1f2329, 0xe5e6eb)
}

pub fn muted(theme: Theme) -> u32 {
    theme.choose(0x646a73, 0xb3b8c1)
}

pub fn subtle(theme: Theme) -> u32 {
    theme.choose(0x8f959e, 0x979eaa)
}

pub fn colors(theme: Theme) -> ui::EditorColors {
    ui::EditorColors {
        inset: theme.choose(0xf5f6f7, 0x303238),
        border: theme.choose(0xdee0e3, 0x474b52),
        ..ui::editor_colors(theme)
    }
}

pub fn quote_rule(theme: Theme) -> Color {
    c(theme.choose(0xbbbfc4, 0x696f78))
}

pub fn checkbox_border(theme: Theme) -> Color {
    c(theme.choose(0x8f959e, 0x949baa))
}

pub fn file_icon(s: &State) -> El {
    ico(&FILE_TEXT, 16.).color(c(primary(s))).inert()
}

pub fn toolbar_rule(s: &State, width: f32) -> El {
    el().key("doc-toolbar-rule")
        .w(width)
        .h(1.)
        .fill(c(colors(s.theme()).border).alpha(0.65))
        .inert()
}

pub fn kit(s: &State) -> rune_kit::Kit {
    rune_kit::Kit::from_palette_focus(
        rune_kit::PaletteSeed {
            bg: c(colors(s.theme()).raised),
            fg: c(ink(s.theme())),
            accent: c(primary(s)),
        },
        rune_kit::PaletteFocus::Accent,
    )
}

pub fn table_font(header: bool) -> rune::TextStyle {
    ui::font(14., if header { 500. } else { 400. }).lh(22.)
}

pub fn code_font() -> rune::TextStyle {
    rune::TextStyle::new(14., 400.)
        .family(rune::Family::Named(crate::platform::CODE_FONT))
        .lh(22.)
}

pub fn syntax(theme: Theme) -> SyntaxTheme {
    SyntaxTheme::neutral(theme.is_dark())
        .with(Syntax::Function, c(link_blue(theme)))
        .with(Syntax::Link, c(link_blue(theme)))
        .with(Syntax::Keyword, c(theme.choose(0x7c3aed, 0xc5a3ff)))
        .with(Syntax::String, c(theme.choose(0x13755b, 0x7cd6b6)))
        .with(Syntax::Variable, c(ink(theme)))
        .with(Syntax::Comment, c(muted(theme)))
}

pub fn popover(s: &State, content: El) -> El {
    let palette = colors(s.theme());
    let shadow = c(0x1f2329);
    content
        .radius(radius::MD)
        .fill(c(palette.raised))
        .border(1., c(palette.border).alpha(0.85))
        .shadow(2., 5., shadow.alpha(0.06))
        .shadow(
            6.,
            18.,
            Color::BLACK.alpha(if s.theme().is_dark() { 0.30 } else { 0.09 }),
        )
        .motion(Spring::NONE)
        .instant_changes()
        .transition(crate::overlays::transition(4.))
}

pub fn menu_row(s: &State, item: El, selected: bool) -> El {
    let item = item
        .hover(c(soft(s)))
        .press(selection(s))
        .focus_ring(2., 0., c(accent(s)));
    if selected {
        item.fill(c(soft(s)))
            .child(ico(&CHECK, control::ICON_SM).color(c(accent(s))).inert())
    } else {
        item
    }
}

// A checked task and an unchecked task use the same toolbar choice.
pub fn same_block_type(current: &DocBlockKind, option: &DocBlockKind) -> bool {
    match (current, option) {
        (DocBlockKind::Heading { level: a }, DocBlockKind::Heading { level: b }) => a == b,
        _ => std::mem::discriminant(current) == std::mem::discriminant(option),
    }
}
