use std::{
    ffi::OsStr,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
};
use windows_sys::Win32::{
    Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW},
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

pub const UI_FONT: &str = "Segoe UI, Microsoft YaHei UI";
pub const CODE_FONT: &str = "Consolas";
pub const CHROME_LEADING: f32 = 16.;
pub fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(Some(0)).collect()
}
pub fn startup_alert(title: &str, message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let title = wide(OsStr::new(title));
    let message = wide(OsStr::new(message));
    // Both UTF-16 strings stay alive throughout the modal call.
    unsafe { MessageBoxW(std::ptr::null_mut(), message.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR); }
}

pub fn data_root() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA must be set")).join("Echo")
}
/// All launches for the same library share a window, including launches through shortcuts.
pub fn claim_library_window() -> std::io::Result<bool> {
    use sha2::{Digest, Sha256};

    let root = crate::storage::data_root();
    std::fs::create_dir_all(&root)?;
    let path = std::fs::canonicalize(root)?;
    let mut hash = Sha256::new();
    for unit in path.as_os_str().encode_wide() {
        hash.update(unit.to_le_bytes());
    }
    Ok(rune::single_instance(&format!("art.magicv.echo.{:x}", hash.finalize())))
}

pub fn open_folder(path: &Path) -> Result<(), String> {
    let path = wide(path.as_os_str());
    let verb = wide(OsStr::new("open"));
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            path.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result > 32 {
        Ok(())
    } else {
        Err(format!(
            "Explorer could not open the folder (ShellExecute {result})"
        ))
    }
}
pub fn curl() -> Result<Command, String> {
    let root = std::env::var_os("SystemRoot").ok_or("SystemRoot must be set")?;
    let mut command = Command::new(PathBuf::from(root).join("System32/curl.exe"));
    command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    Ok(command)
}
pub fn chrome() -> rune::Chrome {
    rune::Chrome { drag_regions: true, ..rune::Chrome::DEFAULT }
}
pub fn window_options() -> rune::WindowOptions {
    rune::WindowOptions { transparent: false, ..Default::default() }
}
pub fn backdrop(s: &crate::model::State, element: rune::El) -> rune::El {
    let base = crate::ui::c(s.theme().choose(0xf4f4f6, 0x24262b));
    let tint = s.sidebar_material.tint(s.system_dark.get());
    element.fill(base.mix(tint, s.sidebar_material.coating_opacity(s.system_dark.get())))
}
pub fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    let from = wide(from.as_os_str());
    let to = wide(to.as_os_str());
    let result = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub const FONT_SMOOTHING: rune::FontSmoothing = rune::FontSmoothing::DirectWrite;
