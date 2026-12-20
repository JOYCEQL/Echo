//! A library that cannot be opened must never be replaced with an empty one.
//! The editor does not exist yet, so native launches need a native error dialog.
use crate::i18n::Language;
use std::path::Path;

#[derive(Debug)]
pub(crate) enum StartupError {
    Open(String),
    Settings(Option<Language>, String),
    Read(Language, String),
    Welcome(Language, String),
}

impl StartupError {
    pub fn description(&self, root: &Path) -> (&'static str, String) {
        let (language, error, zh, en) = match self {
            Self::Open(e) => (
                None,
                e,
                "请先备份资料库，再检查文件夹权限和下方的错误信息。",
                "Back up the library before making changes. Check the folder permissions and the error below.",
            ),
            Self::Settings(lang, e) => (
                *lang,
                e,
                "请先备份资料库，再检查 .echo/settings.json。修复设置后重新打开 Echo。",
                "Back up the library, then check .echo/settings.json. Reopen Echo after correcting the settings.",
            ),
            Self::Read(lang, e) => (
                Some(*lang),
                e,
                "请先备份资料库，再检查下方列出的文件。修复后重新打开 Echo。",
                "Back up the library and check the file listed below. Reopen Echo after correcting the problem.",
            ),
            Self::Welcome(lang, e) => (
                Some(*lang),
                e,
                "未能创建示例笔记。请检查同名文件、写入权限和可用磁盘空间，再重新打开 Echo。",
                "Echo couldn’t create the example notes. Check for conflicting files, write access and free disk space, then reopen Echo.",
            ),
        };
        let (title, help) = match language {
            Some(Language::Chinese) => ("Echo 无法打开资料库", zh.to_owned()),
            Some(Language::English) => ("Echo couldn’t open the library", en.to_owned()),
            // The language itself may be unreadable. Show both instructions.
            None => (
                "Echo couldn’t open the library · 无法打开资料库",
                format!("{en}\n{zh}"),
            ),
        };
        (title, format!("{help}\n\n{}\n{error}", root.display()))
    }

    pub fn exit(self, root: &Path) -> ! {
        let (title, message) = self.description(root);
        eprintln!("{title}\n{message}");
        if !rune::is_headless() {
            crate::platform::startup_alert(title, &message);
        }
        std::process::exit(1)
    }
}

pub(crate) const INSTALL_HINT: &str =
    "请退出 Echo，将 Echo.app 拖到「应用程序」，再从那里打开，即可使用应用内更新。";

impl crate::model::State {
    // Opening the copy on a DMG should not consume the first installed session.
    // Never redirect a returning user away from the page they last worked on.
    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn prepare_installation(&mut self, temporary: bool) {
        if temporary {
            if self.message.is_none() {
                self.message = Some(self.tr(INSTALL_HINT).into());
            }
            if self.show_welcome_actions {
                self.set_welcome_after_install(true);
            }
        } else if self.welcome_after_install {
            self.show_welcome_actions = self.current == crate::welcome::DOCUMENT_ID;
            self.set_welcome_after_install(false);
        }
    }

    pub(crate) fn dismiss_welcome(&mut self) {
        if self.welcome_after_install {
            self.set_welcome_after_install(false);
        }
        self.show_welcome_actions = false;
    }

    fn set_welcome_after_install(&mut self, pending: bool) {
        match self
            .store
            .set_preference("welcome_after_install", if pending { "1" } else { "0" })
        {
            Ok(()) => self.welcome_after_install = pending,
            Err(error) => self.message = Some(format!("{}: {error}", self.tr("保存失败"))),
        }
    }
}
