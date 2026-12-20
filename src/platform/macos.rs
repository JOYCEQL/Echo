use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub const UI_FONT: &str = "System Font, PingFang SC";
pub const CODE_FONT: &str = "Menlo";
pub const CHROME_LEADING: f32 = 92.;

pub fn app_bundle(executable: &Path) -> Option<&Path> {
    let app = executable.parent()?.parent()?.parent()?;
    (app.extension()? == "app" && executable.parent()? == app.join("Contents/MacOS"))
        .then_some(app)
}

/// A translocated app and the copy on our installer cannot be updated in place.
pub fn needs_installation(app: &Path) -> bool {
    if app.components().any(|part| part.as_os_str() == "AppTranslocation") {
        return true;
    }
    // The installer places Echo.app beside a link to /Applications at the volume root.
    app.parent().is_some_and(|root| {
        root.parent() == Some(Path::new("/Volumes"))
            && root.join("Applications").read_link().is_ok_and(|p| p == Path::new("/Applications"))
    })
}

#[test]
fn only_temporary_app_bundles_need_installation() {
    assert!(needs_installation(Path::new("/private/tmp/AppTranslocation/id/d/Echo.app")));
    assert!(!needs_installation(Path::new("/Applications/Echo.app")));
    assert!(!needs_installation(Path::new("/Users/example/Applications/Echo.app")));
    assert!(!needs_installation(Path::new("/Volumes/External/Apps/Echo.app")));
}

pub fn configure_dock_icon() {
    let executable = std::env::current_exe().expect("running executable path");
    if app_bundle(&executable).is_some_and(|app| app.join("Contents/Resources/Echo.icns").is_file()) {
        return;
    }
    rune::set_app_icon(&include_bytes!("../../packaging/Echo-runtime.png")[..])
        .expect("embedded development Dock icon");
}

pub fn startup_alert(title: &str, message: &str) {
    use objc2_app_kit::{NSAlert, NSApplication};
    use objc2_foundation::NSString;
    let main = objc2::MainThreadMarker::new().expect("Echo starts on the AppKit thread");
    let _app = NSApplication::sharedApplication(main);
    let alert = NSAlert::new(main);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(message));
    alert.runModal();
}

pub fn data_root() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("HOME must be set"))
        .join("Library/Application Support/Echo")
}
pub fn open_folder(path: &Path) -> Result<(), String> {
    Command::new("/usr/bin/open")
        .arg(path)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}
pub fn curl() -> Result<Command, String> {
    Ok(Command::new("/usr/bin/curl"))
}
pub fn chrome() -> rune::Chrome {
    rune::Chrome {
        full_size_content: true,
        traffic_lights: Some((14., crate::ui::TRAFFIC_LIGHT_Y)),
        drag_regions: true,
    }
}
pub fn window_options() -> rune::WindowOptions {
    rune::WindowOptions {
        transparent: true,
        ..Default::default()
    }
}
pub fn backdrop(s: &crate::model::State, element: rune::El) -> rune::El {
    element
        .fill(rune::Color::TRANSPARENT)
        .system_material(s.sidebar_material.native_backdrop(s.system_dark.get()))
        .clip_rounded(18.)
}
pub fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to)?;
    std::fs::File::open(to.parent().expect("file has a parent"))?.sync_all()
}

pub const FONT_SMOOTHING: rune::FontSmoothing = rune::FontSmoothing::Off;
