use super::*;
use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

fn idle(rt: &mut Runtime<State>, name: &str) -> usize {
    for _ in 0..60 {
        rt.frame(1. / 30.);
    }
    let commits = rt.stats.commits;
    let start = rt.state.clock;
    let mut wakes = 0;
    let mut transitions = 0;
    for _ in 0..200 {
        wakes += usize::from(
            rt.wake_deadline()
                .is_some_and(|time| time <= rt.state.clock + 0.05),
        );
        let alpha = rt.state.editor.active.caret_opacity.get();
        rt.frame(0.05);
        transitions += usize::from(rt.state.editor.active.caret_opacity.get() != alpha);
    }
    println!(
        "IDLE case={name} seconds={:.2} wakes={wakes} transitions={transitions} commits={} animating={} live={}",
        rt.state.clock - start,
        rt.stats.commits - commits,
        rt.animating,
        rt.live_pending()
    );
    assert_eq!(rt.stats.commits, commits, "{name}");
    assert!(!rt.animating && !rt.live_pending(), "{name}");
    wakes
}

#[test]
fn covered_document_and_inactive_window_do_not_ask_for_idle_frames() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.updater.automatic = false;
    let board = s.current.clone();
    s.create_doc_note("工作", None);
    let mut rt = runtime(s, (1000., 736.));
    assert!(idle(&mut rt, "foreground") > 0);
    tap(&mut rt, "settings");
    assert!(rt.state.settings.is_some());
    assert_eq!(idle(&mut rt, "settings"), 0);
    press(&mut rt, Key::Escape);
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("临时.md");
    fs::write(&file, "# 阅读\n\n正文").unwrap();
    rt.drop_files(vec![file], Some((610., 320.)));
    rt.frame(0.02);
    assert!(rt.state.reader.is_some());
    assert_eq!(idle(&mut rt, "reader"), 0);
    press(&mut rt, Key::Escape);
    assert!(idle(&mut rt, "resume") > 0);
    rt.update(|s, tx| {
        s.editor.active.window_focused = false;
        s.editor.active.caret_opacity.snap(0.);
        tx.live_only();
    });
    assert_eq!(idle(&mut rt, "inactive"), 0);
    rt.update(|s, tx| {
        assert!(s.select_note(&board));
        s.save();
        tx.instant();
    });
    assert_eq!(idle(&mut rt, "board"), 0);
    assert!(!rt.state.editor.active.window_focused);
}

#[test]
fn inactive_window_stays_inactive_when_its_editor_is_replaced() {
    let f = Fixture::new();
    let mut s = State::from_root(f.0.clone());
    s.updater.automatic = false;
    let first = s.create_doc_note("工作", None);
    let second = s.create_doc_note("工作", None);
    let mut rt = runtime(s, (1000., 736.));
    rt.update(|s, tx| {
        s.editor.active.window_focused = false;
        s.editor.active.caret_opacity.snap(0.);
        tx.live_only();
    });
    for id in [first, second] {
        rt.update(|s, tx| {
            assert!(s.select_note(&id));
            s.save();
            tx.instant();
        });
        let wakes = idle(&mut rt, "inactive-switch");
        assert_eq!(wakes, 0);
        assert!(!rt.state.editor.active.window_focused);
        assert_eq!(rt.state.editor.active.caret_opacity.get(), 0.);
    }
    rt.update(|s, tx| {
        s.editor.active.window_focused = true;
        s.editor.active.reset_caret_blink(s.clock);
        tx.live_only();
    });
    assert!(idle(&mut rt, "refocused") > 0);
}

fn picture_set(dir: &std::path::Path, count: usize, width: u32) -> PathBuf {
    let file = dir.join("图册.md");
    let mut src = String::new();
    let png = dir.join("0.png");
    image::RgbaImage::from_pixel(width, width * 2 / 3, image::Rgba([17, 79, 255, 255]))
        .save(&png)
        .unwrap();
    for i in 0..count {
        if i > 0 {
            fs::copy(&png, dir.join(format!("{i}.png"))).unwrap();
        }
        src.push_str(&format!("![照片{i}]({i}.png)\n\n"));
        for j in 0..8 {
            src.push_str(&format!("第{i}节 第{j}行 读到这里。\n\n"));
        }
    }
    fs::write(&file, src).unwrap();
    file
}

fn image_runtime(f: &Fixture) -> (Runtime<State>, Arc<AtomicUsize>) {
    let mut s = State::from_root(f.0.clone());
    s.updater.automatic = false;
    let wakes = Arc::new(AtomicUsize::new(0));
    let count = wakes.clone();
    s.cache = Some(rune::ImageCache::new(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    })));
    (runtime(s, (1000., 736.)), wakes)
}

fn settle(rt: &mut Runtime<State>) {
    let start = Instant::now();
    let mut stable = 0;
    while stable < 4 {
        assert!(start.elapsed() < Duration::from_secs(12));
        let commits = rt.stats.commits;
        rt.frame(0.016);
        if !rt.state.images_loading() && !rt.animating && rt.stats.commits == commits {
            stable += 1;
        } else {
            stable = 0;
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

#[test]
fn reader_loads_nearby_pictures_and_releases_leftover_requests() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let src = picture_set(files.path(), 42, 330);
    let (mut rt, wakes) = image_runtime(&f);
    rt.drop_files(vec![src], Some((620., 420.)));
    rt.frame(0.02);
    settle(&mut rt);
    let loaded = wakes.load(Ordering::SeqCst);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.label.as_deref() == Some("照片0") && e.rect[3] > 200.)
    );
    assert!(
        loaded > 0 && loaded < 10,
        "decoded {loaded}/42 pictures without scrolling"
    );
    assert_eq!(idle(&mut rt, "pictures"), 0);
    assert_eq!(loaded, wakes.load(Ordering::SeqCst));
    rt.update(|_, tx| tx.scroll_to_instant("reader-scroll", 0., 1_000_000.));
    settle(&mut rt);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.label.as_deref() == Some("照片41") && e.rect[3] > 200.),
        "last picture decoded"
    );
    assert!(wakes.load(Ordering::SeqCst) < 20);
    press(&mut rt, Key::Escape);
    assert!(!rt.state.images_loading());
}

#[test]
#[ignore = "release resource use from opening a long illustrated Markdown file"]
fn profile_reader_pictures() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let path = picture_set(files.path(), 80, 768);
    let (mut rt, wakes) = image_runtime(&f);
    let commits = rt.stats.commits;
    let start = Instant::now();
    rt.drop_files(vec![path], Some((600., 320.)));
    rt.frame(0.016);
    let opened = start.elapsed().as_secs_f64() * 1000.;
    settle(&mut rt);
    let settled = start.elapsed().as_secs_f64() * 1000.;
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.label.as_deref() == Some("照片0") && e.rect[3] > 500.)
    );
    println!(
        "PICTURES open_ms={opened:.3} settled_ms={settled:.3} completions={} commits={}",
        wakes.load(Ordering::SeqCst),
        rt.stats.commits - commits
    );
    assert_eq!(idle(&mut rt, "pictures"), 0);
    press(&mut rt, Key::Escape);
    assert!(rt.state.reader.is_none());
}

#[test]
#[ignore = "release per-frame scrolling of illustrated Markdown"]
fn profile_reader_picture_scroll() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let path = picture_set(files.path(), 80, 480);
    let (mut rt, wakes) = image_runtime(&f);
    rt.drop_files(vec![path], Some((610., 350.)));
    settle(&mut rt);
    let mut samples = Vec::new();
    let mut visible = 0;
    let mut missing = 0;
    let mut furthest = 0;
    let commits = rt.stats.commits;
    for i in 0..220 {
        let start = Instant::now();
        rt.wheel(610., 350., -80.);
        rt.frame(1. / 120.);
        if i >= 10 {
            samples.push(start.elapsed().as_secs_f64() * 1000.);
        }
        for el in rt.elements() {
            if let Some(index) = el
                .label
                .as_deref()
                .and_then(|s| s.strip_prefix("照片"))
                .and_then(|n| n.parse::<usize>().ok())
                && el.visible[3] > 0.
            {
                furthest = furthest.max(index);
                visible += 1;
                missing += usize::from(el.rect[3] < 300.);
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    settle(&mut rt);
    assert!(furthest >= 20);
    samples.sort_by(f64::total_cmp);
    println!(
        "SCROLL frames={} p50_ms={:.3} p95_ms={:.3} max_ms={:.3} completions={} commits={} furthest={furthest} visible={visible} missing={missing}",
        samples.len(),
        samples[samples.len() / 2],
        samples[(samples.len() - 1) * 95 / 100],
        samples.last().unwrap(),
        wakes.load(Ordering::SeqCst),
        rt.stats.commits - commits
    );
}

#[test]
#[ignore = "release open and close a continuous gallery, measure late requests and retained memory"]
fn profile_reader_gallery() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let file = picture_set(files.path(), 60, 640);
    let dense: String = (0..60)
        .map(|i| format!("![照片{i}]({i}.png)\n\n"))
        .collect();
    fs::write(&file, dense).unwrap();
    let (mut rt, wakes) = image_runtime(&f);
    let mut last = 0;
    for i in 0..4 {
        rt.drop_files(vec![file.clone()], Some((610., 350.)));
        rt.frame(0.016);
        settle(&mut rt);
        let total = wakes.load(Ordering::SeqCst);
        let loaded = total - last;
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.label.as_deref() == Some("照片0") && e.rect[3] > 400.)
        );
        press(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.reader.is_none());
        #[cfg(target_os = "macos")]
        {
            let output = std::process::Command::new("/bin/ps")
                .args(["-o", "rss=", "-p", &std::process::id().to_string()])
                .output()
                .unwrap();
            assert!(output.status.success());
            println!(
                "GALLERY round={i} loaded={loaded} rss_kib={}",
                String::from_utf8(output.stdout).unwrap().trim()
            );
        }
        last = total;
    }
}

#[test]
fn reader_gallery_releases_the_old_window_and_keeps_its_scroll_on_return() {
    use crate::{i18n::Language, material::LookMode};
    let files = tempfile::tempdir().unwrap();
    let a = picture_set(files.path(), 40, 480);
    let dense: String = (0..40)
        .map(|i| format!("![照片{i}]({i}.png)\n\n"))
        .collect();
    fs::write(&a, &dense).unwrap();
    let b = files.path().join("下一页.md");
    fs::write(&b, "# 跳转").unwrap();
    for (language, mode, size) in [
        (Language::English, LookMode::Light, (1000., 736.)),
        (Language::Chinese, LookMode::Dark, (640., 680.)),
    ] {
        let f = Fixture::new();
        let (mut rt, wakes) = image_runtime(&f);
        rt.update(|s, tx| {
            s.language = language;
            s.sidebar_material.mode = mode;
            tx.instant();
        });
        rt.set_viewport(size, 1.);
        rt.frame(0.1);
        rt.drop_files(vec![a.clone(), b.clone()], Some((530., 350.)));
        settle(&mut rt);
        let loaded = wakes.load(Ordering::SeqCst);
        assert!(
            loaded > 0 && loaded < 10,
            "requested {loaded} from a dense gallery"
        );
        let snapshot = |rt: &Runtime<State>| {
            let images: Vec<_> = rt
                .elements()
                .into_iter()
                .filter_map(|e| {
                    let label = e.label?;
                    (e.visible[3] > 1. && label.starts_with("照片"))
                        .then_some((label, e.rect[1], e.rect[3]))
                })
                .collect();
            assert!(!images.is_empty());
            for (name, _, height) in &images {
                assert!((*height - 320.).abs() < 1., "{name} {height}");
            }
            images
        };
        let initial = snapshot(&rt);
        assert_eq!(initial[0].0, "照片0");
        for _ in 0..9 {
            rt.wheel(512., 340., -220.);
            settle(&mut rt);
            snapshot(&rt);
        }
        let middle = snapshot(&rt);
        assert_ne!(middle[0].0, "照片0");
        let before = rect(&rt, "reader-page")[1];
        tap(&mut rt, "reader-next");
        settle(&mut rt);
        tap(&mut rt, "reader-previous");
        settle(&mut rt);
        assert_eq!(rect(&rt, "reader-page")[1], before);
        assert_eq!(snapshot(&rt), middle);
        rt.update(|_, tx| tx.scroll_to_instant("reader-scroll", 0., 0.));
        settle(&mut rt);
        assert_eq!(snapshot(&rt), initial);
        assert_eq!(fs::read_to_string(&a).unwrap(), dense);
    }
}

#[test]
fn closing_a_reader_with_a_decoding_picture_does_not_report_an_error_in_notes() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("坏图.md");
    fs::write(&file, "![无法解析](broken.png)").unwrap();
    fs::write(files.path().join("broken.png"), b"invalid image").unwrap();
    let (mut rt, wakes) = image_runtime(&f);
    rt.update(|s, tx| {
        let reader = crate::reader::Reader::read(s, &[file.as_path()])
            .unwrap()
            .unwrap();
        s.open_reader(reader, tx);
        s.close_reader(tx);
    });
    let start = Instant::now();
    while wakes.load(Ordering::SeqCst) == 0 {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(1));
    }
    settle(&mut rt);
    assert!(rt.state.message.is_none(), "{:?}", rt.state.message);
    assert!(rt.state.reader.is_none());
    assert!(!rt.state.images_loading());
}

fn visible_picture_draws(rt: &Runtime<State>) -> (usize, usize) {
    let mut visible = 0;
    let mut missing = 0;
    for el in rt.elements() {
        if el.visible[3] < 1. || !el.label.as_deref().is_some_and(|s| s.starts_with("照片")) {
            continue;
        }
        visible += 1;
        // Verify the full picture's draw command rather than the 16pt broken
        // image symbol or the height reserved by an unmeasured virtual row.
        let drawn = rt.instances.iter().any(|i| {
            i.params[1] == rune::render::KIND_IMAGE
                && (i.rect[1] - el.rect[1]).abs() < 1.
                && (i.rect[2] - 480.).abs() < 1.
                && (i.rect[3] - 320.).abs() < 1.
        });
        missing += usize::from(!drawn);
    }
    (visible, missing)
}

#[test]
#[ignore = "release rapid scrolling and reversal while local images decode"]
fn profile_reader_picture_bursts() {
    for mode in ["mixed", "gallery", "reverse"] {
        let f = Fixture::new();
        let files = tempfile::tempdir().unwrap();
        let path = picture_set(files.path(), 80, 480);
        if mode == "gallery" {
            let body: String = (0..80)
                .map(|i| format!("![照片{i}]({i}.png)\n\n"))
                .collect();
            fs::write(&path, body).unwrap();
        }
        let (mut rt, wakes) = image_runtime(&f);
        rt.drop_files(vec![path], Some((610., 350.)));
        settle(&mut rt);
        let (initial, missing) = visible_picture_draws(&rt);
        assert!(initial > 0 && missing == 0, "{mode} {initial} {missing}");
        let commits = rt.stats.commits;
        let mut samples = Vec::new();
        let (mut total, mut missed, mut missed_frames) = (0, 0, 0);
        for i in 0..160 {
            let direction = if mode == "reverse" {
                (i / 4) % 2
            } else {
                i / 80
            };
            let delta = if direction == 0 { -200. } else { 200. };
            let start = Instant::now();
            rt.wheel(610., 350., delta);
            rt.frame(1. / 120.);
            samples.push(start.elapsed().as_secs_f64() * 1000.);
            let (visible, missing) = visible_picture_draws(&rt);
            total += visible;
            missed += missing;
            missed_frames += usize::from(missing != 0);
            std::thread::sleep(Duration::from_millis(2));
        }
        settle(&mut rt);
        let (visible, missing) = visible_picture_draws(&rt);
        assert!(visible > 0 && missing == 0, "{mode} {visible} {missing}");
        samples.sort_by(f64::total_cmp);
        println!(
            "BURST mode={mode} frames={} p50_ms={:.3} p95_ms={:.3} max_ms={:.3} completions={} commits={} visible={total} missing={missed} missing_frames={missed_frames}",
            samples.len(),
            samples[samples.len() / 2],
            samples[(samples.len() - 1) * 95 / 100],
            samples.last().unwrap(),
            wakes.load(Ordering::SeqCst),
            rt.stats.commits - commits
        );
    }
}

#[test]
fn reader_keeps_nearby_pictures_when_scrolling_back_and_forth() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let path = picture_set(files.path(), 20, 480);
    let (mut rt, wakes) = image_runtime(&f);
    rt.drop_files(vec![path], Some((610., 350.)));
    settle(&mut rt);
    let at_top = rect(&rt, "reader-page")[1];
    let mut warmed = 0;
    for cycle in 0..4 {
        for position in [800., 0.] {
            rt.update(|_, tx| tx.scroll_to_instant("reader-scroll", 0., position));
            settle(&mut rt);
            assert!((rect(&rt, "reader-page")[1] - at_top + position).abs() < 1.);
            let (visible, missing) = visible_picture_draws(&rt);
            assert!(visible > 0);
            assert_eq!(missing, 0);
        }
        let loaded = wakes.load(Ordering::SeqCst);
        if cycle == 0 {
            warmed = loaded;
            assert!(warmed < 8, "{warmed}/20");
        } else {
            assert_eq!(loaded, warmed, "nearby pictures were decoded again");
        }
    }
    assert_eq!(idle(&mut rt, "reversed gallery"), 0);
}

#[test]
fn reader_preloaded_bad_picture_stays_in_its_own_row_and_never_interrupts_notes() {
    use crate::{i18n::Language, material::LookMode};
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("日记.md");
    let src = "![封面](cover.png)\n\n![船票](bad.png)\n\n到站了。\n";
    fs::write(&file, src).unwrap();
    image::RgbaImage::new(400, 1120)
        .save(files.path().join("cover.png"))
        .unwrap();
    fs::write(files.path().join("bad.png"), b"not png").unwrap();
    for (language, mode, width, error) in [
        (Language::Chinese, LookMode::Dark, 660., "图片无法读取"),
        (
            Language::English,
            LookMode::Light,
            1000.,
            "Could not read image",
        ),
    ] {
        let f = Fixture::new();
        let (mut rt, _) = image_runtime(&f);
        rt.update(|s, tx| {
            s.language = language;
            s.sidebar_material.mode = mode;
            tx.instant();
        });
        rt.set_viewport((width, 680.), 1.);
        rt.frame(0.016);
        rt.drop_files(vec![file.clone()], Some((515., 320.)));
        settle(&mut rt);
        assert!(
            rt.state.message.is_none(),
            "offscreen decode showed an error"
        );
        assert!(rt.find("message-close").is_none());
        rt.update(|_, tx| tx.scroll_to_instant("reader-scroll", 0., 800.));
        settle(&mut rt);
        assert!(
            rt.elements()
                .iter()
                .any(|el| el.visible[3] > 0.
                    && el.text.as_deref().is_some_and(|t| t.contains(error)))
        );
        assert!(
            rt.elements()
                .iter()
                .any(|el| el.visible[3] > 0. && el.label.as_deref() == Some("船票"))
        );
        assert!(rt.find("message-close").is_none());
        press(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.state.reader.is_none() && rt.state.message.is_none());
    }
    assert_eq!(fs::read_to_string(file).unwrap(), src);
}

#[test]
fn reader_distinguishes_missing_files_from_pending_decodes_and_never_loads_outside() {
    let f = Fixture::new();
    let files = tempfile::tempdir().unwrap();
    let dir = files.path().join("doc");
    fs::create_dir(&dir).unwrap();
    image::RgbaImage::new(320, 200)
        .save(files.path().join("outside.png"))
        .unwrap();
    let path = dir.join("测试.md");
    let body = "![示例](not-here.png)\n\n![越界](%2e%2e/outside.png)\n\n![](bad.png)\n\n结束";
    fs::write(&path, body).unwrap();
    let (mut rt, wakes) = image_runtime(&f);
    rt.drop_files(vec![path.clone()], Some((610., 350.)));
    settle(&mut rt);
    assert_eq!(wakes.load(Ordering::SeqCst), 0);
    let errors: Vec<_> = rt
        .elements()
        .into_iter()
        .filter_map(|el| el.text)
        .filter(|text| text.contains("图片无法读取"))
        .collect();
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(errors.iter().any(|e| e.contains("越界")));
    assert!(errors.iter().any(|e| e.contains("示例")));
    assert!(rt.state.message.is_none());
    assert_eq!(fs::read_to_string(&path).unwrap(), body);
}
