use super::*;
use std::{fs, path::PathBuf};

fn stage(dir: &std::path::Path, name: &str, source: &str) -> PathBuf {
    let folder = dir.join(name);
    fs::create_dir(&folder).unwrap();
    let file = folder.join("说明.md");
    fs::write(&file, source).unwrap();
    file
}

fn offset(rt: &Runtime<State>) -> f32 {
    rect(rt, "reader-scroll")[1] - rect(rt, "reader-page")[1]
}

fn go_to(rt: &mut Runtime<State>, y: f32) {
    rt.update(|_, tx| tx.scroll_to_instant("reader-scroll", 0., y));
    rt.frame(0.016);
    assert_eq!(offset(rt), y);
}

#[test]
fn reader_restores_positions_per_file_only_within_one_drop() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let doc = "第一行，用于定位阅读位置。\n\n".repeat(160);
    let a = stage(files.path(), "一", &doc);
    let b = stage(files.path(), "二", &doc);
    let c = stage(files.path(), "三", "# 短文");
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    let at = Some((610., 350.));
    rt.drop_files(vec![a.clone(), b.clone(), c], at);
    rt.frame(0.1);
    go_to(&mut rt, 980.);
    tap(&mut rt, "reader-next");
    assert_eq!(offset(&rt), 0.);
    go_to(&mut rt, 1520.);
    tap(&mut rt, "reader-next");
    assert_eq!(offset(&rt), 0.);
    tap(&mut rt, "reader-next");
    assert_eq!(offset(&rt), 980.);
    tap(&mut rt, "reader-next");
    assert_eq!(offset(&rt), 1520.);
    rt.wheel(610., 350., -230.);
    rt.frame(0.5);
    let scrolled = offset(&rt);
    assert!(scrolled > 1520.);
    tap(&mut rt, "reader-previous");
    assert_eq!(offset(&rt), 980.);
    rt.drop_files(vec![files.path().join("不存在.md")], at);
    rt.frame(0.1);
    assert_eq!(offset(&rt), 980.);
    tap(&mut rt, "reader-next");
    assert_eq!(offset(&rt), scrolled);
    rt.drop_files(vec![b, a], at);
    rt.frame(0.1);
    assert_eq!(offset(&rt), 0.);
    tap(&mut rt, "reader-next");
    assert_eq!(offset(&rt), 0.);
}

#[test]
fn reader_keeps_text_selection_in_the_current_file() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let paths = ["A", "B"].map(|name| {
        let source: String = (0..280).map(|i| format!("段落 {name}{i}\n\n")).collect();
        stage(files.path(), name, &source)
    });
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    rt.drop_files(paths.into(), Some((600., 320.)));
    rt.frame(0.1);
    for name in ["A", "B", "A"] {
        assert!(rt.selected_text().is_none());
        command(&mut rt, 'a', false);
        let selected = rt.selected_text().unwrap();
        assert!(selected.starts_with(&format!("段落 {name}0")));
        assert!(selected.ends_with(&format!("段落 {name}279")));
        assert_eq!(selected.matches("段落").count(), 280);
        tap(&mut rt, "reader-next");
    }
}

fn wait_images(rt: &mut Runtime<State>) {
    let start = std::time::Instant::now();
    while rt.state.images_loading() {
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(0.02);
    }
    rt.frame(1.);
}

#[test]
fn reader_preserves_position_while_pictures_decode_again() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let a = stage(files.path(), "A", &"![示例](pic.png)\n\n".repeat(8));
    fs::write(
        a.with_file_name("pic.png"),
        include_bytes!("../assets/architecture.png"),
    )
    .unwrap();
    let b = stage(files.path(), "B", "# 短文");
    let mut s = State::from_root(f.0.clone());
    s.cache = Some(rune::ImageCache::new(std::sync::Arc::new(|| {})));
    let mut rt = runtime(s, (1000., 736.));
    rt.drop_files(vec![a, b], Some((600., 320.)));
    rt.frame(0.1);
    wait_images(&mut rt);
    go_to(&mut rt, 915.);
    tap(&mut rt, "reader-next");
    rt.frame(1.);
    tap(&mut rt, "reader-previous");
    wait_images(&mut rt);
    assert_eq!(offset(&rt), 915.);
}

#[test]
fn reader_scopes_identical_image_links_to_their_own_document() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let paths = [("A", 90), ("B", 180)].map(|(name, height)| {
        let path = stage(
            files.path(),
            name,
            "> ![示例](a%20b.png)\n\n- ![副本](a%20b.png)",
        );
        image::RgbaImage::new(200, height)
            .save(path.with_file_name("a b.png"))
            .unwrap();
        path
    });
    let mut s = State::from_root(f.0.clone());
    s.cache = Some(rune::ImageCache::new(std::sync::Arc::new(|| {})));
    let mut rt = runtime(s, (1000., 736.));
    rt.drop_files(paths.into(), Some((600., 320.)));
    rt.frame(0.1);
    for height in [90., 180., 90.] {
        wait_images(&mut rt);
        let elements = rt.elements();
        for name in ["示例", "副本"] {
            let image = elements
                .iter()
                .find(|e| e.label.as_deref() == Some(name))
                .unwrap();
            assert_eq!(image.rect[3], height);
        }
        tap(&mut rt, "reader-next");
    }
}

#[test]
fn reader_returns_to_the_same_lines_after_paging_through_variable_height_blocks() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let source: String = (0..260)
        .map(|i| {
            format!(
                "第 {i} 条 {}\n\n",
                "一二三四五六七八九十".repeat(i % 21 + 1)
            )
        })
        .collect();
    let a = stage(files.path(), "一", &source);
    let b = stage(files.path(), "二", "# 短文");
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    rt.drop_files(vec![a, b], Some((600., 320.)));
    rt.frame(0.1);
    let lines = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .filter(|e| e.visible[3] > 0. && e.text.as_ref().is_some_and(|t| t.starts_with("第 ")))
            .map(|e| (e.text.unwrap(), e.rect[1]))
            .collect::<Vec<_>>()
    };
    for _ in 0..18 {
        rt.wheel(600., 320., -364.);
        rt.frame(0.12);
        assert!(!lines(&rt).is_empty());
    }
    rt.frame(1.);
    let seen = lines(&rt);
    assert!(seen.len() >= 3);
    tap(&mut rt, "reader-next");
    assert_eq!(offset(&rt), 0.);
    tap(&mut rt, "reader-previous");
    for _ in 0..6 {
        assert_eq!(lines(&rt), seen);
        rt.frame(0.08);
    }
}

#[test]
fn reader_wide_blocks_links_and_toolbar_survive_paging_and_resize() {
    use crate::{i18n::Language, material::LookMode};
    let files = tempfile::tempdir().unwrap();
    let code = "abcdefghij".repeat(20);
    let cells = " 一列很长的文本 |".repeat(42);
    let rules = " --- |".repeat(42);
    let paths = ["a", "b"].map(|name|{
        let body = format!("[打开链接](https://example.org/{name})\n\n```text\n{code}\n```\n\n|{cells}\n|{rules}\n|{cells}\n\n后续段落\n\n下一段");
        let path = stage(files.path(), name, &body);
        let long = path.with_file_name(format!("{}.md", "很长的临时文档标题".repeat(8)));
        fs::rename(path, &long).unwrap();
        long
    });
    for (language, mode) in [
        (Language::Chinese, "临时阅读"),
        (Language::English, "Read only"),
    ] {
        let f = Fixture::new();
        let mut s = State::from_root(f.0.clone());
        s.language = language;
        let mut rt = runtime(s, (1000., 736.));
        rt.drop_files(paths.to_vec(), Some((600., 320.)));
        rt.frame(0.1);
        for look in [LookMode::Light, LookMode::Dark] {
            rt.update(|s, tx| {
                s.sidebar_material.mode = look;
                tx.instant();
            });
            rt.frame(0.1);
            for w in [1000., 640.] {
                rt.set_viewport((w, 736.), 1.);
                rt.frame(1.);
                assert_eq!(rect(&rt, "reader-page")[2], (w - 96.).min(820.));
                assert!(
                    rt.elements()
                        .iter()
                        .any(|e| e.text.as_deref() == Some(mode) && e.visible[2] > 0.)
                );
                let mut right = 0.;
                for key in [
                    "reader-back",
                    "reader-filename",
                    "reader-mode",
                    "reader-previous",
                    "reader-next",
                ] {
                    let [x, _, width, _] = rect(&rt, key);
                    assert!(
                        x >= right && width > 0. && x + width <= w,
                        "{key} x={x} width={width} after={right} w={w}"
                    );
                    right = x + width;
                }
                for name in ["a", "b"] {
                    let line = |rt: &Runtime<State>, prefix: &str| {
                        rt.elements()
                            .into_iter()
                            .find(|e| {
                                e.text.as_deref().is_some_and(|t| t.starts_with(prefix))
                                    && e.visible[3] > 0.
                            })
                            .unwrap_or_else(|| panic!("missing line {prefix}"))
                            .rect
                    };
                    let [x, y, _, height] = line(&rt, "打开链接");
                    rt.pointer_down(x + 8., y + height / 2.);
                    rt.pointer_up(x + 8., y + height / 2.);
                    rt.frame(0.1);
                    assert_eq!(
                        rt.take_url_requests(),
                        [format!("https://example.org/{name}")]
                    );
                    let paragraph = line(&rt, "后续段落");
                    let next = line(&rt, "下一段");
                    assert_eq!(next[1] - paragraph[1], 38.);
                    for prefix in ["abcdef", "一列很长"] {
                        let [x, y, _, height] = line(&rt, prefix);
                        rt.wheel_began();
                        rt.wheel_xy(w / 2., y + height / 2., -9., 0.);
                        rt.wheel_ended();
                        rt.frame(0.2);
                        assert!(
                            line(&rt, prefix)[0] < x,
                            "{prefix} w={w} from {x},{y},{height} to {:?}",
                            line(&rt, prefix)
                        );
                        assert_eq!(line(&rt, "后续段落"), paragraph);
                    }
                    tap(&mut rt, "reader-next");
                }
            }
        }
    }
}

#[test]
fn reader_reaches_the_end_and_keeps_the_last_lines_when_reopened_in_batch() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let md = format!("{}\n\n文末的唯一一句", "第一个段落\n\n".repeat(800));
    let a = stage(files.path(), "A", &md);
    let b = stage(files.path(), "B", "# 短文");
    let mut rt = runtime(State::from_root(f.0.clone()), (1000., 736.));
    rt.drop_files(vec![a, b], Some((600., 320.)));
    rt.frame(0.1);
    rt.update(|_, tx| tx.scroll_to_bottom_instant("reader-scroll"));
    rt.frame(0.1);
    let last = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .find(|e| e.text.as_deref() == Some("文末的唯一一句") && e.visible[3] > 0.)
            .unwrap()
            .rect
    };
    let end = last(&rt);
    assert!(end[1] + end[3] <= 736.);
    assert!(rt.elements().len() < 400);
    tap(&mut rt, "reader-next");
    tap(&mut rt, "reader-previous");
    assert_eq!(last(&rt), end);
}
