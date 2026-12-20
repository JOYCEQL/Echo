//! First-session controls live outside the editable sample and its Markdown.
use crate::{
    doc_style,
    i18n::Language,
    icons::{COMPOSE, IMAGE, ico},
    model::State,
    tokens::{control, radius, text, weight},
    ui::{c, label},
};
use rune::{Cursor, El, col, el, row};

pub fn quick_start(s: &State, width: f32) -> El {
    let accent = doc_style::accent(s);
    let muted = doc_style::muted(s.theme());
    let button = |key: &'static str, name: &'static str| {
        row()
            .key(key)
            .h(control::BTN_MD_H)
            .px(control::BTN_SM_PX)
            .gap(control::BTN_MD_GAP)
            .center()
            .radius(radius::SM)
            .role("button")
            .label(name)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .focus_ring(2., 2., c(accent))
            .hover(c(doc_style::soft(s)))
            .press(doc_style::selection(s))
    };
    let start = s.tr("开始写作");
    let write = button("welcome-write", start)
        .help(s.tr("新建空白文档，自动保存在本机"))
        .fill(c(doc_style::soft(s)))
        .hover(doc_style::selection(s))
        .child(ico(&COMPOSE, control::ICON_MD).color(c(accent)))
        .child(label(start, text::BASE, weight::MEDIUM, accent))
        .on_press_tx(|s: &mut State, tx| {
            let book = s.book.clone();
            let id = s.create_doc_note(&book, None);
            if !id.is_empty() && !s.document_save_failed {
                s.dismiss_welcome();
                s.editor.active.first_page_hint = true;
                tx.blur();
                tx.instant();
            }
        });
    let mut actions = row().center_y().gap(6.).child(write);
    if s.notes
        .iter()
        .any(|n| n.id == super::BOARD_ID && n.notebook != "回收站")
    {
        let board = s.tr("试试白板");
        actions = actions.child(
            button("welcome-board-link", board)
                .child(ico(&IMAGE, control::ICON_MD).color(c(muted)))
                .child(label(
                    board,
                    text::BASE,
                    weight::MEDIUM,
                    doc_style::ink(s.theme()),
                ))
                .on_press_tx(|s: &mut State, tx| {
                    s.select_note(super::BOARD_ID);
                    tx.blur();
                    tx.instant();
                }),
        );
    }
    let (language, name) = match s.language {
        Language::English => (Language::Chinese, "简体中文"),
        Language::Chinese => (Language::English, "English"),
    };
    let options = row()
        .center_y()
        .gap(2.)
        .child(
            button("welcome-language", name)
                .child(label(name, text::BASE, weight::MEDIUM, muted))
                .on_press_tx(move |s: &mut State, tx| {
                    s.set_language(language);
                    tx.instant();
                }),
        )
        .child(
            button("welcome-dismiss", s.tr("关闭新手引导"))
                .help(s.tr("关闭新手引导"))
                .child(label("×", 18., weight::REGULAR, muted))
                .on_press_tx(|s: &mut State, tx| {
                    s.dismiss_welcome();
                    tx.blur();
                    tx.instant();
                }),
        );
    let bar = if width < 400. {
        col().gap(4.).child(actions).child(options)
    } else {
        row()
            .center_y()
            .child(actions)
            .child(el().grow(1.))
            .child(options)
    };
    bar.key("welcome-actions").w_full().pt(6.).pb(12.)
}
