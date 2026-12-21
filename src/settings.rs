use crate::{
    doc_core::NoteFormat,
    icons::{ARROW_LEFT, BOOK, COMMAND, COMPOSE, DOWNLOAD, FILE_TEXT, FOLDER, FOLDER_OPEN, LAYERS, MOVE, PALETTE, ROTATE_CCW, TRASH_2, TYPE, ico},
    model::{SettingsPage, State},
    tokens::{control, radius, text, weight},
    ui::{accent, accent_soft, c, editor_colors, label, theme_ink, theme_muted, theme_subtle},
};
use rune::{Cursor, El, ScrollSpec, Spring, col, el, row};

impl SettingsPage {
    fn title(self) -> &'static str {
        match self { Self::Appearance => "外观", Self::Shortcuts => "快捷键", Self::Data => "本地数据", Self::Trash => "回收站", Self::Updates => "软件更新" }
    }
    fn key(self) -> &'static str {
        match self { Self::Appearance => "appearance", Self::Shortcuts => "shortcuts", Self::Data => "data", Self::Trash => "trash", Self::Updates => "updates" }
    }

}

fn rule(s: &State) -> El {
    let dark = s.theme().is_dark();
    el().w_full().h(1.).fill(if dark { c(0xffffff).alpha(0.07) } else { c(0x000000).alpha(0.045) })
}
fn rail(s: &State, page: SettingsPage, width: f32, height: f32) -> El {
    let ink = crate::ui::nav_ink(s);
    let muted = crate::ui::nav_muted(s);
    let rail_inset = if s.pane_widths.stacked {
        crate::navigation::PAGE_GUTTER + crate::navigation::PAGE_ROW_PADDING - 8.
    } else {
        crate::navigation::RAIL_INSET
    };
    let mut nav = col().w_full().px(rail_inset).gap(crate::navigation::ROW_GAP);
    for section in [SettingsPage::Appearance, SettingsPage::Shortcuts, SettingsPage::Data, SettingsPage::Trash, SettingsPage::Updates] {
        let active = section == page;
        let glyph = match section { SettingsPage::Appearance => &PALETTE, SettingsPage::Shortcuts => &COMMAND, SettingsPage::Data => &FOLDER, SettingsPage::Trash => &TRASH_2, SettingsPage::Updates => &ROTATE_CCW };
        let mut item = crate::navigation::rail_row(&format!("settings-tab-{}", section.key()))
            .instant_changes()
            .fill(if active { crate::ui::nav_selection(s) } else { rune::Color::TRANSPARENT })
            .hover(if active { rune::Color::TRANSPARENT } else { crate::ui::nav_hover(s) })
            .cursor(Cursor::Pointer).focusable(true).role("button")
            .label(s.tr(section.title()))
            .child(ico(glyph, crate::navigation::RAIL_GLYPH_SIZE).color(c(crate::ui::nav_icon(s.theme()))))
            .child(label(s.tr(section.title()), text::BASE, if active { weight::MEDIUM } else { weight::REGULAR }, crate::ui::nav_label(s, active)))
            .on_press_tx(move |s: &mut State, tx| { s.settings = Some(section); tx.instant(); });
        if section == SettingsPage::Trash {
            let count = s.notes.iter().filter(|n| n.notebook == "回收站").count();
            if count > 0 { item = item.child(el().grow(1.)).child(label(count.to_string(), text::SM, weight::MEDIUM, muted)); }
        }
        nav = nav.child(item);
    }
    col().key("settings-rail").size(width, height).pb(crate::ui::WINDOW_INSET)
        .child(row().key("settings-drag").w_full().h(crate::ui::CHROME_HEIGHT).pl(crate::platform::CHROME_LEADING).pr(14.).gap(10.).center_y().window_drag()
            .child(label(s.tr("设置"), text::BASE, weight::SEMIBOLD, ink)))
        .child(nav.mt(6.)).child(el().grow(1.))
        .child(el().w_full().px(rail_inset)
            .child(crate::navigation::rail_row("settings-back")
                .hover(crate::ui::nav_hover(s)).instant_changes()
                .cursor(Cursor::Pointer).role("button").label(s.tr("返回笔记")).help(s.tr("返回笔记 · Esc")).focusable(true)
                .focus_ring(2., 2., c(muted))
                .child(ico(&ARROW_LEFT, crate::navigation::RAIL_GLYPH_SIZE).color(c(crate::ui::nav_icon(s.theme()))))
                .child(label(s.tr("返回笔记"), text::BASE, weight::REGULAR, crate::ui::nav_label(s, false)).truncate())
                .child(el().grow(1.))
                .child(label("Esc", text::XS, weight::REGULAR, muted))
                .on_press_tx(State::close_settings)))
}
fn preference_menu(s: &State, key: &str, title: &str, value: &str) -> El {
    let dark = s.theme().is_dark();
    let (fill, border) = translucent_surface(s);
    row().key(key).h(control::BTN_MD_H).min_w(154.).px(control::BTN_MD_PX).gap(8.).center_y().radius(radius::MD)
        .fill(fill).border(0.75, border)
        .shadow(0., 1., c(0x000000).alpha(if dark { 0.14 } else { 0.03 }))
        .hover(if dark { c(0xffffff).alpha(0.10) } else { c(0x000000).alpha(0.03) })
        .focusable(true).role("button").label(title)
        .cursor(Cursor::Pointer).focus_ring(2., 2., c(accent(s)))
        .child(label(value, text::BASE, weight::REGULAR, theme_ink(s.theme())).grow(1.))
        .child(ico(&crate::icons::CHEVRON_RIGHT, control::ICON_XS).rotate(std::f32::consts::FRAC_PI_2).color(c(theme_muted(s.theme()))))
}
fn appearance(s: &State, width: f32) -> El {
    let dark = s.theme().is_dark();
    let ink = theme_ink(s.theme());
    let muted = theme_muted(s.theme());
    let (pill_fill, pill_border) = translucent_surface(s);
    let inner_w = (width - 40.).max(80.);

    let mode_card = settings_card(s)
        .px(20.)
        .py(18.)
        .gap(14.)
        .child(
            col()
                .w_full()
                .gap(3.)
                .child(label(s.tr("显示模式"), text::MD, weight::SEMIBOLD, ink))
                .child(
                    label(
                        s.tr("选择界面的明暗风格，或随系统自动切换。"),
                        text::SM,
                        weight::REGULAR,
                        muted,
                    )
                    .w_full()
                    .wrap(),
                ),
        )
        .child(crate::look::mode_cards(s, inner_w))
        .child(rule(s))
        .child(crate::look::sidebar_palettes(s, inner_w));

    let texture_card = settings_card(s)
        .px(20.)
        .py(18.)
        .child(crate::look::controls(s, inner_w));

    let language = preference_menu(
        s,
        "language-select",
        s.tr("语言"),
        if s.language.is_english() { "English" } else { "简体中文" },
    )
    .on_press_tx(|s: &mut State, tx| {
        let menu = rune::PopupMenu::new()
            .item(rune::PopupItem::new("zh-CN", "简体中文").checked(!s.language.is_english()))
            .item(rune::PopupItem::new("en", "English").checked(s.language.is_english()));
        tx.popup_menu(menu, "language-select", |s: &mut State, id, tx| {
            match id {
                Some("zh-CN") => s.set_language(crate::i18n::Language::Chinese),
                Some("en") => s.set_language(crate::i18n::Language::English),
                _ => return,
            }
            tx.instant();
        });
    });

    let lang_badge = el()
        .size(38., 38.)
        .min_w(38.)
        .min_h(38.)
        .radius(radius::LG)
        .center()
        .fill(pill_fill)
        .border(0.75, pill_border)
        .shadow(0., 1., c(0x000000).alpha(if dark { 0.16 } else { 0.03 }))
        .child(ico(&TYPE, control::ICON_LG).color(c(accent(s)).alpha(0.82)));

    let lang_intro = row()
        .grow(1.)
        .min_w(0.)
        .gap(14.)
        .center_y()
        .child(lang_badge)
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(3.)
                .child(label(s.tr("语言"), text::MD, weight::SEMIBOLD, ink))
                .child(
                    label(
                        s.tr("控制界面菜单、按钮与提示文字的显示语言。"),
                        text::SM,
                        weight::REGULAR,
                        muted,
                    )
                    .w_full()
                    .wrap(),
                ),
        );

    let lang_layout = if inner_w < 420. {
        col().w_full().gap(14.).child(lang_intro).child(row().child(language))
    } else {
        row().w_full().gap(16.).center_y().child(lang_intro).child(language)
    };

    let language_card = settings_card(s).px(20.).py(16.).child(lang_layout);

    col()
        .w_full()
        .gap(16.)
        .child(mode_card)
        .child(texture_card)
        .child(language_card)
}
fn translucent_surface(s: &State) -> (rune::Color, rune::Color) {
    if s.theme().is_dark() {
        (c(0xffffff).alpha(0.06), c(0xffffff).alpha(0.10))
    } else {
        (c(0xffffff).alpha(0.86), c(0x000000).alpha(0.065))
    }
}
fn keycap(s: &State, text_val: &str) -> El {
    crate::ui::keycap(s, text_val, false)
}
fn shortcut_badge(s: &State, keys: &str, is_keycap: bool) -> El {
    if !is_keycap {
        let dark = s.theme().is_dark();
        let fill = if dark { c(0xffffff).alpha(0.04) } else { c(0xffffff).alpha(0.72) };
        let border = if dark { c(0xffffff).alpha(0.08) } else { c(0x000000).alpha(0.05) };
        return el().px(8.).h(control::BTN_SM_H).radius(radius::SM).center()
            .fill(fill)
            .border(0.75, border)
            .child(label(keys, text::SM, weight::REGULAR, theme_muted(s.theme())));
    }
    if let Some((left, right)) = keys.split_once(" / ") {
        row().gap(6.).center_y()
            .child(keycap(s, left))
            .child(label("/", text::XS, weight::REGULAR, theme_subtle(s.theme())))
            .child(keycap(s, right))
    } else {
        keycap(s, keys)
    }
}
fn shortcuts(s: &State) -> El {
    use crate::i18n::platform_text;

    let groups: &[(&str, &'static rune::Icon, &[(&str, &str, bool)])] = &[
        (
            s.tr("笔记与导航"),
            &COMMAND,
            &[
                (s.tr("新建笔记"), platform_text!("⌘ N", "Ctrl+N"), true),
                (s.tr("搜索笔记"), platform_text!("⌘ K", "Ctrl+K"), true),
                (s.tr("收起 / 展开侧边栏"), platform_text!("⌘ \\", "Ctrl+\\"), true),
                (s.tr("左右分屏对照"), platform_text!("⌥ ⌘ \\", "Ctrl+Alt+\\"), true),
                (s.tr("切换左右分屏编辑焦点"), platform_text!("⌥ ⌘ O", "Ctrl+Alt+O"), true),
                (s.tr("后退 / 前进"), platform_text!("⌘ [ / ⌘ ]", "Ctrl+[ / Ctrl+]"), true),
                (s.tr("打开设置"), platform_text!("⌘ ,", "Ctrl+,"), true),
                (s.tr("返回笔记"), "Esc", true),
            ],
        ),
        (
            s.tr("文字编辑"),
            &COMPOSE,
            &[
                (s.tr("选择文字"), s.tr("在正文中拖动"), false),
                (s.tr("二级标题"), s.tr("## 再按空格"), false),
                (s.tr("插入块或格式"), "/", true),
                (s.tr("粗体 / 斜体"), platform_text!("⌘ B / ⌘ I", "Ctrl+B / Ctrl+I"), true),
                (s.tr("页内查找 / 替换"), platform_text!("⌘ F / ⌥ ⌘ F", "Ctrl+F / Ctrl+H"), true),
                (s.tr("勾选当前待办"), platform_text!("⌘ Return", "Ctrl+Enter"), true),
                (s.tr("撤销 / 重做"), platform_text!("⌘ Z / ⇧ ⌘ Z", "Ctrl+Z / Ctrl+Shift+Z"), true),
                (s.tr("结束编辑"), "Esc", true),
            ],
        ),
        (
            s.tr("白板"),
            &LAYERS,
            &[
                (s.tr("选择 / 平移"), "V / H", true),
                (s.tr("矩形 / 菱形 / 椭圆"), "R / D / O", true),
                (s.tr("箭头 / 线段 / 画笔"), "A / L / P", true),
                (s.tr("文字 / 橡皮擦"), "T / E", true),
                (s.tr("便签 / 画框 / 图片"), "S / F / I", true),
                (s.tr("编组 / 取消编组"), platform_text!("⌘ G / ⇧ ⌘ G", "Ctrl+G / Ctrl+Shift+G"), true),
                (s.tr("置底 / 置顶"), platform_text!("⇧ ⌘ [ / ⇧ ⌘ ]", "Ctrl+Shift+[ / Ctrl+Shift+]"), true),
                (s.tr("复制选区 / 白板为图片"), platform_text!("⇧ ⌘ E", "Ctrl+Shift+E"), true),
                (s.tr("重置视图"), platform_text!("⌘ 0", "Ctrl+0"), true),
            ],
        ),
    ];

    let dark = s.theme().is_dark();
    let ink = theme_ink(s.theme());
    let muted = theme_muted(s.theme());
    let divider = if dark { c(0xffffff).alpha(0.07) } else { c(0x000000).alpha(0.045) };
    let mut content = col().key("shortcut-groups").w_full().gap(22.);
    for (title, glyph, entries) in groups {
        let mut card = settings_card(s).clip_rounded(14.);
        for (idx, (action_name, keys, is_keycap)) in entries.iter().enumerate() {
            if idx > 0 {
                card = card.child(el().w_full().px(18.).child(el().w_full().h(1.).fill(divider)));
            }
            card = card.child(row().w_full().min_h(46.).px(18.).py(10.).gap(16.).center_y()
                .hover(if dark { c(0xffffff).alpha(0.03) } else { c(0x000000).alpha(0.018) })
                .child(label(*action_name, text::MD, weight::REGULAR, ink).grow(1.).min_w(0.).wrap())
                .child(shortcut_badge(s, keys, *is_keycap)));
        }
        let header = row().w_full().px(4.).gap(6.).center_y()
            .child(ico(glyph, control::ICON_SM).color(c(theme_subtle(s.theme()))))
            .child(label(*title, text::SM, weight::SEMIBOLD, muted));
        content = content.child(col().w_full().gap(8.).child(header).child(card));
    }
    content
}
fn data_stat_tile(s: &State, glyph: &'static rune::Icon, title: &str, count: usize) -> El {
    let ink = theme_ink(s.theme());
    let muted = theme_muted(s.theme());
    col().grow(1.).min_w(0.).px(18.).py(15.).gap(5.)
        .child(row().gap(6.).center_y()
            .child(ico(glyph, control::ICON_SM).color(c(theme_subtle(s.theme()))))
            .child(label(title, text::SM, weight::REGULAR, muted).truncate()))
        .child(label(count.to_string(), text::XL, weight::SEMIBOLD, ink))
}
fn data(s: &State, width: f32) -> El {
    let dark = s.theme().is_dark();
    let ink = theme_ink(s.theme());
    let muted = theme_muted(s.theme());
    let (pill_fill, pill_border) = translucent_surface(s);

    let folder_badge = el().size(42., 42.).min_w(42.).min_h(42.).radius(radius::LG).center()
        .fill(pill_fill)
        .border(0.75, pill_border)
        .shadow(0., 1., c(0x000000).alpha(if dark { 0.16 } else { 0.03 }))
        .child(ico(&FOLDER_OPEN, control::ICON_LG).color(c(accent(s)).alpha(0.82)));
    let intro = row().grow(1.).min_w(0.).gap(14.).center_y()
        .child(folder_badge)
        .child(col().grow(1.).min_w(0.).gap(4.)
            .child(label(s.tr("笔记存储位置"), text::MD, weight::SEMIBOLD, ink))
            .child(label(s.tr("文档保存为 Markdown，白板与设置单独保存为 JSON。可将资料库放到 iCloud、Dropbox 或 Git 目录实现同步。"), text::SM, weight::REGULAR, muted).w_full().wrap()));
    let open_btn = action_button(s, "open-data-folder", s.tr("在 Finder 中打开"), &FOLDER_OPEN, ActionTone::Secondary)
        .on_press(|s: &mut State| {
            if let Err(e) = crate::platform::open_folder(&s.store.root) {
                s.message = Some(format!("{}: {e}", s.tr("无法打开文件夹")));
            }
        });
    let sync_btn = action_button(s, "sync-library-now", s.tr("检查同步"), &ROTATE_CCW, ActionTone::Secondary)
        .on_press_tx(|s: &mut State, tx| {
            if !s.check_external_changes() {
                s.message = Some(s.tr("资料库已是最新状态").into());
            }
            tx.instant();
        });
    let switch_btn = action_button(s, "open-other-library", s.tr("打开其他资料库…"), &FOLDER, ActionTone::Secondary)
        .on_press_tx(|s: &mut State, tx| {
            let options = rune::FileDialogOptions {
                title: s.tr("选择要打开的资料库文件夹").into(),
                directory: s.store.root.parent().map(std::path::Path::to_path_buf),
                ..Default::default()
            };
            tx.open_folder(options, |s: &mut State, result, tx| {
                match result {
                    Ok(Some(path)) => {
                        if let Err(err) = s.switch_library(path, false) {
                            s.message = Some(err);
                        }
                    }
                    Err(err) => {
                        s.message = Some(format!("{}: {err}", s.tr("无法切换资料库")));
                    }
                    Ok(None) => return,
                }
                tx.instant();
            });
        });
    let migrate_btn = action_button(s, "migrate-library", s.tr("迁移到新位置…"), &MOVE, ActionTone::Secondary)
        .on_press_tx(|s: &mut State, tx| {
            let options = rune::FileDialogOptions {
                title: s.tr("选择新的空白资料库文件夹").into(),
                directory: s.store.root.parent().map(std::path::Path::to_path_buf),
                ..Default::default()
            };
            tx.open_folder(options, |s: &mut State, result, tx| {
                match result {
                    Ok(Some(path)) => {
                        if let Err(err) = s.switch_library(path, true) {
                            s.message = Some(err);
                        }
                    }
                    Err(err) => {
                        s.message = Some(format!("{}: {err}", s.tr("无法迁移资料库")));
                    }
                    Ok(None) => return,
                }
                tx.instant();
            });
        });
    let location_header = if width < 480. {
        col().w_full().gap(14.).child(intro).child(row().gap(8.).child(open_btn).child(sync_btn))
    } else {
        row().w_full().gap(10.).center_y().child(intro).child(sync_btn).child(open_btn)
    };
    let path_box = row().w_full().px(12.).py(9.).gap(8.).center_y().radius(radius::MD)
        .fill(if dark { c(0xffffff).alpha(0.04) } else { c(0xffffff).alpha(0.74) })
        .border(0.75, if dark { c(0xffffff).alpha(0.08) } else { c(0x000000).alpha(0.05) })
        .child(ico(&FOLDER, control::ICON_SM).color(c(theme_subtle(s.theme()))))
        .child(label(s.store.root.display().to_string(), text::SM, weight::REGULAR, muted).grow(1.).min_w(0.).wrap());
    let mut actions_row = row().w_full().gap(8.).center_y().child(switch_btn).child(migrate_btn);
    let default_root = crate::storage::default_data_root();
    if s.store.root != default_root {
        let reset_btn = action_button(s, "reset-default-library", s.tr("切回默认位置"), &ROTATE_CCW, ActionTone::Secondary)
            .on_press_tx(move |s: &mut State, tx| {
                if let Err(err) = s.switch_library(default_root.clone(), false) {
                    s.message = Some(err);
                }
                tx.instant();
            });
        actions_row = actions_row.child(reset_btn);
    }
    let mut location_card = settings_card(s).px(20.).py(18.).gap(14.)
        .child(location_header)
        .child(rule(s))
        .child(path_box)
        .child(actions_row);
    if !s.recent_libraries.is_empty() {
        let mut recent_col = col().w_full().gap(6.)
            .child(label(s.tr("最近使用的资料库"), text::XS, weight::MEDIUM, muted));
        for (idx, path) in s.recent_libraries.iter().enumerate() {
            let target = path.clone();
            recent_col = recent_col.child(
                row().key(format!("recent-library-{idx}")).w_full().px(10.).py(7.).gap(8.).center_y().radius(radius::SM)
                    .fill(if dark { c(0xffffff).alpha(0.03) } else { c(0x000000).alpha(0.025) })
                    .hover(if dark { c(0xffffff).alpha(0.07) } else { c(0x000000).alpha(0.05) })
                    .cursor(Cursor::Pointer).focusable(true).role("button")
                    .label(path.display().to_string())
                    .child(ico(&FOLDER, control::ICON_SM).color(c(theme_subtle(s.theme()))))
                    .child(label(path.display().to_string(), text::SM, weight::REGULAR, ink).grow(1.).min_w(0.).truncate())
                    .child(label(s.tr("切换"), text::XS, weight::MEDIUM, accent(s)))
                    .on_press_tx(move |s: &mut State, tx| {
                        if let Err(err) = s.switch_library(target.clone(), false) {
                            s.message = Some(err);
                        }
                        tx.instant();
                    }),
            );
        }
        location_card = location_card.child(rule(s)).child(recent_col);
    }

    let spaces = s.book_order.len();
    let active_docs = s.notes.iter().filter(|n| n.notebook != "回收站" && n.format == NoteFormat::Document).count();
    let active_boards = s.notes.iter().filter(|n| n.notebook != "回收站" && n.format == NoteFormat::Whiteboard).count();
    let divider = if dark { c(0xffffff).alpha(0.07) } else { c(0x000000).alpha(0.045) };
    let stats_card = if width < 420. {
        settings_card(s).clip_rounded(14.)
            .child(data_stat_tile(s, &BOOK, s.tr("空间"), spaces))
            .child(el().w_full().h(1.).fill(divider))
            .child(data_stat_tile(s, &FILE_TEXT, s.tr("结构化文档"), active_docs))
            .child(el().w_full().h(1.).fill(divider))
            .child(data_stat_tile(s, &LAYERS, s.tr("白板"), active_boards))
    } else {
        settings_card(s).clip_rounded(14.)
            .child(row().w_full()
                .child(data_stat_tile(s, &BOOK, s.tr("空间"), spaces))
                .child(el().w(1.).h_full().fill(divider))
                .child(data_stat_tile(s, &FILE_TEXT, s.tr("结构化文档"), active_docs))
                .child(el().w(1.).h_full().fill(divider))
                .child(data_stat_tile(s, &LAYERS, s.tr("白板"), active_boards)))
    };

    col().w_full().gap(16.).child(location_card).child(stats_card)
}
#[derive(Clone, Copy)]
enum ActionTone {
    Secondary,
    Primary,
    Danger,
}

fn action_button(s: &State, key: &str, title: &str, glyph: &'static rune::Icon, tone: ActionTone) -> El {
    let dark = s.theme().is_dark();
    let colors = editor_colors(s.theme());
    match tone {
        ActionTone::Primary => {
            let base = if dark {
                c(accent(s)).mix(c(colors.page), 0.10)
            } else {
                c(accent(s)).alpha(0.82)
            };
            let ink = colors.page;
            row().key(key).h(control::BTN_MD_H).px(control::BTN_MD_PX).gap(control::BTN_MD_GAP).center().radius(radius::MD)
                .fill(base)
                .hover(base.mix(c(ink), 0.10))
                .press(base.mix(c(ink), 0.18))
                .press_scale(0.98)
                .instant_changes().focusable(true).cursor(Cursor::Pointer).role("button").label(title)
                .focus_ring(2., 2., c(accent(s)))
                .child(ico(glyph, control::BTN_MD_ICON).color(c(ink)))
                .child(label(title, text::BASE, weight::MEDIUM, ink))
        }
        ActionTone::Secondary | ActionTone::Danger => {
            let danger = matches!(tone, ActionTone::Danger);
            let (base_fill, base_border) = translucent_surface(s);
            let ink = if danger { s.theme().choose(0xb5534c, 0xffa49b) } else { s.theme().choose(0x454952, 0xdcdcd8) };
            let border = if danger { c(s.theme().choose(0xefd5d2, 0x563938)).alpha(0.8) } else { base_border };
            row().key(key).h(control::BTN_MD_H).px(control::BTN_MD_PX).gap(control::BTN_MD_GAP).center().radius(radius::MD)
                .border(0.75, border)
                .fill(base_fill)
                .shadow(0., 1., c(0x000000).alpha(if dark { 0.14 } else { 0.03 }))
                .hover(if danger { c(s.theme().choose(0xfbf0ee, 0x3e2a2a)) } else if dark { c(0xffffff).alpha(0.10) } else { c(0x000000).alpha(0.03) })
                .press_scale(0.98)
                .instant_changes().focusable(true).cursor(Cursor::Pointer).role("button").label(title)
                .focus_ring(2., 2., c(accent(s)))
                .child(ico(glyph, control::BTN_MD_ICON).color(c(ink)))
                .child(label(title, text::BASE, weight::REGULAR, ink))
        }
    }
}
fn trash(s: &State, width: f32) -> El {
    let dark = s.theme().is_dark();
    let ink = theme_ink(s.theme());
    let muted = theme_muted(s.theme());
    let (pill_fill, pill_border) = translucent_surface(s);
    let notes: Vec<_> = s.notes.iter().filter(|n| n.notebook == "回收站").collect();
    if notes.is_empty() {
        return settings_card(s).key("trash-empty").py(56.).px(24.).gap(12.).items_center()
            .child(el().size(52., 52.).radius(radius::CARD).center()
                .fill(pill_fill)
                .border(0.75, pill_border)
                .shadow(0., 1., c(0x000000).alpha(if dark { 0.16 } else { 0.03 }))
                .child(ico(&TRASH_2, 22.).color(c(theme_subtle(s.theme())))))
            .child(label(s.tr("回收站是空的"), text::LG, weight::MEDIUM, ink))
            .child(label(s.tr("删除的笔记会出现在这里。"), text::BASE, weight::REGULAR, muted));
    }
    let count_text = if s.language.is_english() {
        if notes.len() == 1 { "1 note".to_owned() } else { format!("{} notes", notes.len()) }
    } else {
        format!("{} 篇笔记", notes.len())
    };
    let summary_text = col().grow(1.).min_w(0.).gap(4.)
        .child(label(count_text, text::MD, weight::SEMIBOLD, ink))
        .child(label(s.tr("还原到原空间，可按 ⌘Z 撤销。"), text::SM, weight::REGULAR, muted).w_full().wrap());
    let empty_btn = action_button(s, "empty-trash", s.tr("清空回收站"), &TRASH_2, ActionTone::Danger)
        .on_press_tx(|s: &mut State, tx| { s.empty_all_trash(); tx.instant(); });
    let header = if width < 440. {
        col().w_full().px(4.).gap(12.).child(summary_text).child(row().child(empty_btn))
    } else {
        row().w_full().px(4.).gap(16.).center_y().child(summary_text).child(empty_btn)
    };

    let divider = if dark { c(0xffffff).alpha(0.07) } else { c(0x000000).alpha(0.045) };
    let mut list_card = settings_card(s).clip_rounded(radius::CARD);
    for (idx, note) in notes.iter().enumerate() {
        if idx > 0 {
            list_card = list_card.child(el().w_full().px(18.).child(el().w_full().h(1.).fill(divider)));
        }
        let restore_id = note.id.clone();
        let delete_id = note.id.clone();
        let format_name = if note.format == NoteFormat::Document { s.tr("结构化文档") } else { s.tr("白板") };
        let icon_badge = el().size(36., 36.).min_w(36.).min_h(36.).radius(radius::MD).center()
            .fill(pill_fill)
            .border(0.75, pill_border)
            .child(crate::notebook_icons::page_icon(note.format, control::ICON_LG, theme_muted(s.theme())));
        let details = row().grow(1.).min_w(0.).gap(12.).center_y()
            .child(icon_badge)
            .child(col().grow(1.).min_w(0.).gap(3.)
                .child(label(&note.title, text::MD, weight::MEDIUM, ink).w_full().truncate())
                .child(label(format!("{} · {}", format_name, s.book_name(&note.original_book)), text::SM, weight::REGULAR, muted).w_full().truncate()));
        let actions = row().gap(8.)
            .child(action_button(s, &format!("restore-note-{}", note.id), s.tr("还原"), &ROTATE_CCW, ActionTone::Secondary)
                .on_press_tx(move |s: &mut State, tx| {
                    s.restore_note_by_id(&restore_id); tx.instant();
                }))
            .child(action_button(s, &format!("delete-forever-{}", note.id), s.tr("删除"), &TRASH_2, ActionTone::Danger)
                .help(s.tr("从回收站删除这篇笔记"))
                .on_press_tx(move |s: &mut State, tx| { s.delete_note_permanently(&delete_id); tx.instant(); }));
        let mut entry = if width < 520. {
            col().w_full().px(18.).py(14.).gap(12.)
        } else {
            row().w_full().px(18.).py(14.).gap(16.).center_y()
        };
        entry = entry.key(format!("trash-note-{}", note.id))
            .hover(if dark { c(0xffffff).alpha(0.03) } else { c(0x000000).alpha(0.018) })
            .child(details)
            .child(actions);
        list_card = list_card.child(entry);
    }
    col().w_full().gap(14.).child(header).child(list_card)
}
fn settings_card(s: &State) -> El {
    if s.theme().is_dark() {
        col().w_full().radius(radius::CARD)
            .fill(c(0xffffff).alpha(0.035))
            .linear_gradient(0., vec![
                (0., c(0xffffff).alpha(0.05)),
                (1., c(0xffffff).alpha(0.025)),
            ])
            .border(0.75, c(0xffffff).alpha(0.08))
    } else {
        // Translucent white glass-like card floating cleanly on the light page.
        col().w_full().radius(radius::CARD)
            .fill(c(0xffffff).alpha(0.74))
            .linear_gradient(0., vec![
                (0., c(0xffffff).alpha(0.94)),
                (1., c(0xf7f8fa).alpha(0.42)),
            ])
            .border(0.75, c(0x000000).alpha(0.055))
            .shadow(1., 3., c(0x000000).alpha(0.032))
    }
}
fn toggle_switch(s: &State, key: &str, name: &str, checked: bool) -> El {
    let dark = s.theme().is_dark();
    let kit = crate::ui::kit(s);
    let track_off = if dark { c(0xffffff).alpha(0.14) } else { c(0x000000).alpha(0.09) };
    let track_on = if dark {
        c(accent(s)).alpha(0.82)
    } else {
        c(accent(s)).alpha(0.58)
    };
    let track_fill = if checked { track_on } else { track_off };
    let track_hover = if checked {
        track_on.mix(c(if dark { 0x000000 } else { 0xffffff }), 0.10)
    } else if dark {
        c(0xffffff).alpha(0.20)
    } else {
        c(0x000000).alpha(0.13)
    };
    let thumb_fill = if checked && dark {
        c(editor_colors(s.theme()).page)
    } else {
        c(0xffffff)
    };
    // Keep layout fixed at x=2 and drive horizontal travel with Rune's spring offset,
    // matching web / rune-kit smooth sliding transitions without re-layout jitter.
    let thumb_shift = if checked { 20. } else { 0. };
    let thumb = el().key(format!("{key}-thumb"))
        .size(20., 20.).absolute(2., 2.).radius(10.)
        .offset(thumb_shift, 0.)
        .offset_motion(Spring::new(0.24, 0.08))
        .fill(thumb_fill)
        .border(0.5, c(0x000000).alpha(if dark { 0.18 } else { 0.05 }))
        .shadow(0.5, 2.0, c(0x000000).alpha(if dark { 0.24 } else { 0.10 }))
        .motion(kit.motion.control)
        .inert();
    el().key(key).size(44., 24.).min_w(44.).min_h(24.).radius(12.)
        .fill(track_fill)
        .border(0.5, if dark { c(0xffffff).alpha(0.08) } else { c(0x000000).alpha(0.05) })
        .hover(track_hover)
        .press_scale(0.97)
        .motion(kit.motion.control)
        .role("switch").checked(checked).label(name).focusable(true)
        .cursor(Cursor::Pointer)
        .focus_ring(2., 2., c(accent(s)))
        .child(thumb)
}
fn updates(s: &State, width: f32) -> El {
    use crate::update::Status;
    let theme = s.theme();
    let colors = editor_colors(theme);
    let ink = theme_ink(theme);
    let muted = theme_muted(theme);
    let (status_text, status_dot, button, emphasize_status) = match &s.updater.status {
        Status::Unavailable => (s.tr("此版本暂不支持应用内更新").to_owned(), theme_subtle(theme), None, false),
        Status::Idle => (s.tr("检查是否有新版本可用").to_owned(), theme_subtle(theme), Some(("检查更新", &ROTATE_CCW, false)), false),
        Status::Checking => (s.tr("正在检查更新…").to_owned(), accent(s), None, false),
        Status::Current => (s.tr("已是最新版本").to_owned(), theme.choose(0x2f9e62, 0x52c784), Some(("检查更新", &ROTATE_CCW, false)), false),
        Status::Available(m) => (format!("{} {}", s.tr("发现新版本"), m.version), accent(s), Some(("下载更新", &DOWNLOAD, true)), true),
        Status::Downloading(percent) => (format!("{} · {percent}%", s.tr("正在下载更新")), accent(s), None, false),
        Status::Verifying => (format!("100% · {}", s.tr("正在校验更新…")), accent(s), None, false),
        Status::Ready(p) => (format!("{} {}", p.manifest.version, s.tr("已准备就绪")), theme.choose(0x2f9e62, 0x52c784), Some(("重启以更新", &ROTATE_CCW, true)), true),
        Status::Preparing | Status::Installing => (s.tr("正在准备重启…").to_owned(), accent(s), None, false),
        Status::CheckFailed(_) | Status::Failed(_) => (s.tr("更新未完成").to_owned(), theme.choose(0xc44b43, 0xf27d75), Some(("重新检查", &ROTATE_CCW, false)), false),
    };

    let (pill_fill, pill_border) = translucent_surface(s);
    let version_badge = el().h(22.).px(8.).radius(radius::SM).center()
        .fill(pill_fill)
        .border(0.75, pill_border)
        .child(label(format!("v{}", env!("CARGO_PKG_VERSION")), text::XS, weight::MEDIUM, muted));
    let title_row = row().gap(8.).center_y()
        .child(label("Echo", text::LG, weight::SEMIBOLD, ink))
        .child(version_badge);
    let status_row = row().w_full().gap(7.).center_y()
        .child(el().size(7., 7.).min_w(7.).min_h(7.).radius(3.5).fill(c(status_dot)).inert())
        .child(label(status_text, text::BASE, if emphasize_status { weight::MEDIUM } else { weight::REGULAR }, if emphasize_status { ink } else { muted }).grow(1.).min_w(0.).wrap());

    let identity = row().grow(1.).min_w(0.).gap(14.).center_y()
        .child(s.page_icons.app_icon(s.cache.as_ref(), 48.))
        .child(col().grow(1.).min_w(0.).gap(5.).child(title_row).child(status_row));

    let trailing = if let Some((title, glyph, primary)) = button {
        let tone = if primary { ActionTone::Primary } else { ActionTone::Secondary };
        Some(action_button(s, "update-action", s.tr(title), glyph, tone).on_press_tx(crate::update::act))
    } else if let Status::Downloading(percent) = s.updater.status {
        Some(el().h(control::BTN_SM_H).px(10.).radius(12.).center()
            .fill(c(accent_soft(s)))
            .child(label(format!("{percent}%"), text::SM, weight::SEMIBOLD, accent(s))))
    } else if matches!(s.updater.status, Status::Verifying) {
        Some(el().h(control::BTN_SM_H).px(10.).radius(12.).center()
            .fill(c(accent_soft(s)))
            .child(label("100%", text::SM, weight::SEMIBOLD, accent(s))))
    } else {
        None
    };

    let header = if width < 480. {
        let mut stacked = col().w_full().gap(14.).child(identity);
        if let Some(ctrl) = trailing { stacked = stacked.child(row().child(ctrl)); }
        stacked
    } else {
        let mut horizontal = row().w_full().gap(16.).center_y().child(identity);
        if let Some(ctrl) = trailing { horizontal = horizontal.child(ctrl); }
        horizontal
    };

    let mut summary_card = settings_card(s).px(20.).py(18.).gap(14.).child(header);

    if let Status::Downloading(percent) = s.updater.status {
        let track_w = (width - 42.).max(80.);
        let fill_w = (track_w * f32::from(percent) / 100.).clamp(if percent > 0 { 6. } else { 0. }, track_w);
        summary_card = summary_card
            .child(rule(s))
            .child(col().w_full().gap(8.)
                .child(el().w_full().h(6.).radius(3.)
                    .fill(c(ink).alpha(if theme.is_dark() { 0.14 } else { 0.08 }))
                    .clip_rounded(3.)
                    .child(el().key("update-progress-fill").h(6.).w(fill_w).radius(3.)
                        .fill(c(accent(s))).motion(Spring::new(0.22, 0.)))));
    } else if matches!(s.updater.status, Status::Verifying) {
        summary_card = summary_card
            .child(rule(s))
            .child(el().w_full().h(6.).radius(3.)
                .fill(c(accent(s)).alpha(0.85)));
    }

    if let Some(note) = crate::update::release_note(s) {
        summary_card = summary_card
            .child(el().w_full().px(12.).py(10.).radius(radius::MD)
                .fill(c(colors.raised))
                .border(0.75, c(colors.border).alpha(0.75))
                .child(label(note, text::SM, weight::REGULAR, muted).w_full().wrap()));
    }

    if let Status::CheckFailed(error) | Status::Failed(error) = &s.updater.status {
        let err_bg = theme.choose(0xfdf2f1, 0x3a2626);
        let err_border = theme.choose(0xf1cfcb, 0x623a39);
        let err_ink = theme.choose(0x9e3b34, 0xffaea7);
        summary_card = summary_card
            .child(el().w_full().px(12.).py(10.).radius(radius::MD)
                .fill(c(err_bg))
                .border(0.75, c(err_border))
                .child(label(error, text::SM, weight::REGULAR, err_ink).w_full().wrap()));
    }

    let mut content = col().w_full().gap(16.).child(summary_card);

    if !matches!(s.updater.status, Status::Unavailable) {
        let auto_card = settings_card(s).px(20.).py(16.)
            .child(row().w_full().gap(20.).center_y()
                .child(col().grow(1.).min_w(0.).gap(4.)
                    .child(label(s.tr("自动检查更新"), text::MD, weight::SEMIBOLD, ink))
                    .child(label(s.tr("控制常规更新检查。紧急修复会自动下载，重启时会先保存笔记。"), text::SM, weight::REGULAR, muted).w_full().wrap()))
                .child(toggle_switch(s, "update-automatic", s.tr("自动检查更新"), s.updater.automatic)
                    .on_press_tx(crate::update::toggle)));
        content = content.child(auto_card);
    }

    content
}
pub fn view(s: &State, page: SettingsPage, w: f32, h: f32) -> El {
    let rail_w = crate::panes::navigation_width(s, w);
    let paper = crate::ui::sidebar_paper(s, rail_w, h);
    let gutter = if w < 900. { 28. } else { 48. };
    let width = (w - rail_w - gutter * 2.).min(760.).max(120.);
    let margin = (w - rail_w - width) / 2.;
    let body = match page {
        SettingsPage::Appearance => appearance(s, width),
        SettingsPage::Shortcuts => shortcuts(s),
        SettingsPage::Data => data(s, width),
        SettingsPage::Trash => trash(s, width),
        SettingsPage::Updates => updates(s, width),
    };
    let top = crate::ui::window_content_top(s);
    row().key("settings-page").size(w, h).absolute(0., 0.)
        .child(paper)
        .child(rail(s, page, rail_w, h))
        .child(col().key("settings-body").size(w - rail_w, h)
            .fill(crate::ui::content_sheet(s))
            .child(el().key("settings-toolbar").w_full().h(top + 26.).window_drag())
            .child(col().key(format!("settings-{}-scroll", page.key())).w_full().grow(1.).min_h(0.)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(col().key("settings-content").w(width).ml(margin).pt(8.).pb(48.).gap(30.)
                    .child(label(s.tr(page.title()), text::PAGE, weight::SEMIBOLD, theme_ink(s.theme())))
                    .child(body))))
}
