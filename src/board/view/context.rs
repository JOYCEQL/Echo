use super::*;
use rune::{PopupItem, PopupMenu};

pub(in crate::board) fn search(s: &mut State, tx: &mut Tx) {
    finish(s);
    s.board.searching = true;
    s.board.zen = false;
    s.board.view_only = false;
    tx.focus("board-query", false);
    tx.instant();
}
fn find(s: &mut State, reverse: bool, tx: &mut Tx) {
    let query = s.board_query.text.trim().to_owned();
    let mut found = false;
    update(s, |c, scene| found = c.find(scene, &query, reverse));
    if !found {
        s.message = Some(tr(s, "未找到文字", "No matching text").into());
    }
    tx.instant();
}
fn close(s: &mut State, tx: &mut Tx) {
    s.board.searching = false;
    tx.blur();
    tx.instant();
}
pub(super) fn query(s: &State, w: f32) -> El {
    let mut bar = panel(s)
        .absolute((w - 290.).max(12.), 108.)
        .child(ico(&SEARCH, 15.).color(ink(s, 0)))
        .child(
            text_input(&s.board_query, font(13., weight::REGULAR))
                .key("board-query")
                .size(138., 30.)
                .label(tr(s, "查找画布文字", "Find text"))
                .color(ink(s, 0))
                .caret(accent(s), accent(s).alpha(0.2))
                .on_edit(|s: &mut State| &mut s.board_query)
                .on_input_key(|s: &mut State, e, tx| {
                    if s.board_query.is_composing() {
                        return false;
                    }
                    match e.key {
                        Key::Escape => close(s, tx),
                        Key::Enter => find(s, e.mods.shift, tx),
                        _ => return false,
                    }
                    true
                }),
        );
    for (back, zh, en, ic) in [
        (true, "上一个", "Previous", &CHEVRON_UP),
        (false, "下一个", "Next", &CHEVRON_DOWN),
    ] {
        bar = bar.child(
            button(
                s,
                if back { "board-prev" } else { "board-next" },
                tr(s, zh, en),
                false,
            )
            .child(ico(ic, 15.).color(ink(s, 0)))
            .on_press_tx(move |s: &mut State, tx| find(s, back, tx)),
        );
    }
    bar.child(
        button(s, "board-query-close", tr(s, "关闭", "Close"), false)
            .child(label("×", 18., weight::REGULAR, theme_ink(s.theme())))
            .on_press_tx(close),
    )
}
pub(super) fn menu(s: &mut State, press: rune::PointerEvent, tx: &mut Tx) {
    finish(s);
    tx.blur();
    if s.board.view_only || s.board.zen {
        return;
    }
    update(s, |c, scene| c.select_at(scene, [press.x, press.y]));
    let selected = !s.board.selected().is_empty();
    let Some(scene) = s.note().and_then(|n| n.board.as_ref()) else {
        return;
    };
    let locked = s.board.locked(scene);
    let grouped = s.board.grouped(scene);
    let item = |id: &str, zh: &str, en: &str| PopupItem::new(id, tr(s, zh, en));
    let mut menu = PopupMenu::new();
    if selected {
        if !locked {
            menu = menu
                .item(item("cut", "剪切", "Cut"))
                .item(item("dup", "复制一份", "Duplicate"));
        }
        menu = menu.item(item("copy", "复制", "Copy")).item(item(
            "copy-style",
            "复制样式   ⇧⌘C",
            "Copy style   ⇧⌘C",
        ));
        if !locked {
            menu = menu.item(
                item("paste-style", "粘贴样式   ⇧⌘V", "Paste style   ⇧⌘V")
                    .enabled(s.board.has_style()),
            );
            if s.board.selected().len() > 1 {
                menu = menu.item(if grouped {
                    item("ungroup", "取消编组", "Ungroup")
                } else {
                    item("group", "编组", "Group")
                });
            }
            if s.board
                .selected()
                .iter()
                .all(|&i| scene.items[i].kind.closed())
            {
                menu = menu
                    .separator()
                    .item(item("rect", "转换为矩形", "Convert to rectangle"))
                    .item(item("ellipse", "转换为椭圆", "Convert to ellipse"))
                    .item(item("diamond", "转换为菱形", "Convert to diamond"));
            }
            menu = menu
                .separator()
                .item(item("front", "置于顶层", "Bring to front"))
                .item(item("back", "置于底层", "Send to back"))
                .item(item("delete", "删除", "Delete"));
        }
        menu = menu
            .item(if locked {
                item("lock", "解除锁定", "Unlock")
            } else {
                item("lock", "锁定", "Lock")
            })
            .separator()
            .item(item("zoom", "缩放到选区   ⌘2", "Zoom to selection   ⌘2"))
            .item(item("copy-png", "复制为图片 (PNG)   ⇧⌘E", "Copy as image (PNG)   ⇧⌘E"))
            .item(item("svg", "导出选区 SVG", "Export selection as SVG"))
            .item(item("png", "导出选区 PNG", "Export selection as PNG"))
            .item(item(
                "excalidraw",
                "导出选区 Excalidraw",
                "Export selection as Excalidraw",
            ));
    } else {
        menu = menu
            .item(item("paste", "粘贴", "Paste"))
            .item(item("all", "全选", "Select all"))
            .item(item("find", "查找文字   ⌘F", "Find text   ⌘F"))
            .item(item("copy-png-all", "复制白板为图片 (PNG)", "Copy board as image (PNG)"))
            .separator()
            .item(if s.board.grid_hidden {
                item("grid", "显示网格", "Show grid")
            } else {
                item("grid", "隐藏网格", "Hide grid")
            })
            .item(item("zen", "专注模式", "Zen mode"))
            .item(item("read", "只读浏览", "View mode"))
            .separator()
            .item(item("clear", "清空未锁定的对象", "Clear unlocked objects"));
    }
    let page = s.current.clone();
    tx.popup_menu(menu, press.window(), move |s: &mut State, picked, tx| {
        if s.current != page {
            return;
        }
        let Some(picked) = picked else {
            return;
        };
        match picked {
            "copy" | "cut" => transfer::copy(s, picked == "cut", tx),
            "paste" => transfer::paste(s, tx),
            "find" => search(s, tx),
            "grid" => {
                s.board.grid_hidden = !s.board.grid_hidden;
                if s.board.grid_hidden {
                    s.board.snap = false;
                }
            }
            "read" => {
                s.board.set_tool(Hand);
                s.board.view_only = true;
            }
            "zen" => s.board.zen = true,
            "zoom" => update(s, |c, sc| c.zoom_selection(sc)),
            "copy-png" => transfer::copy_png(s, true, tx),
            "copy-png-all" => transfer::copy_png(s, false, tx),
            "png" => transfer::save_selection(s, "png", tx),
            "svg" => transfer::save_selection(s, "svg", tx),
            "excalidraw" => transfer::save_selection(s, "excalidraw", tx),
            action => {
                use Command::*;
                let cmd = match action {
                    "dup" => Duplicate,
                    "all" => SelectAll,
                    "group" => Group,
                    "ungroup" => Ungroup,
                    "rect" => Convert(Rectangle),
                    "ellipse" => Convert(Ellipse),
                    "diamond" => Convert(Diamond),
                    "copy-style" => CopyStyle,
                    "paste-style" => PasteStyle,
                    "lock" => Lock,
                    "front" => Front,
                    "back" => Back,
                    "clear" => Clear,
                    "delete" => Delete,
                    _ => return,
                };
                update(s, |c, sc| c.apply(sc, cmd));
            }
        }
        tx.instant();
    });
}
