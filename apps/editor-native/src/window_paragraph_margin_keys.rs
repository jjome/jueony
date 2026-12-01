//! N022: the profile setting that picks the direction of Ctrl+F7 and Ctrl+F8.
//!
//! Hancom's published shortcut table lists Ctrl+F7 as narrowing both paragraph margins,
//! while documents saved by an installed Hancom 2024 recorded it as widening them. Until
//! a Hancom installation settles which one a given build does, the user chooses, the
//! choice is stored with the profile, and no document is touched by changing it.

use std::{cell::RefCell, path::{Path, PathBuf}};

use super::{BothMarginKeys, HWND, WindowState};
use crate::profile_directory::ProfileArea;

const FILE: &str = "paragraph-margin-keys.json";
pub(super) const KEYS_TITLE: &str = "문단 양쪽 여백 키 방향";

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stored {
    version: u32,
    both_margins: String,
}

impl BothMarginKeys {
    fn stored_name(self) -> &'static str {
        match self {
            Self::InstalledHancom => "installed-hancom",
            Self::PublishedTable => "published-table",
        }
    }

    pub(super) fn description(self) -> &'static str {
        match self {
            Self::InstalledHancom => "Ctrl+F7 양쪽 여백 늘림 · Ctrl+F8 줄임 (한글 2024 설치본이 저장한 결과)",
            Self::PublishedTable => "Ctrl+F7 양쪽 여백 줄임 · Ctrl+F8 늘림 (한글 공개 단축키 표)",
        }
    }

    fn other(self) -> Self {
        match self {
            Self::InstalledHancom => Self::PublishedTable,
            Self::PublishedTable => Self::InstalledHancom,
        }
    }
}

/// A profile without the file uses the default direction. A file that cannot be
/// understood is an error, so a damaged setting is never read as a choice.
pub(super) fn load(directory: &Path) -> std::io::Result<BothMarginKeys> {
    let invalid = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let bytes = match std::fs::read(directory.join(FILE)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BothMarginKeys::default()),
        Err(error) => return Err(error),
    };
    let stored: Stored = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if stored.version != 1 {
        return Err(invalid());
    }
    [BothMarginKeys::InstalledHancom, BothMarginKeys::PublishedTable].into_iter()
        .find(|keys| keys.stored_name() == stored.both_margins).ok_or_else(invalid)
}

pub(super) fn save(directory: &Path, keys: BothMarginKeys) -> std::io::Result<()> {
    let stored = Stored { version: 1, both_margins: keys.stored_name().to_owned() };
    let bytes = serde_json::to_vec_pretty(&stored).map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidData))?;
    // The setting is published by one rename, so a reader sees the old or the new choice.
    let temporary = directory.join(format!("{FILE}.{}.tmp", std::process::id()));
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, directory.join(FILE)).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

thread_local! {
    // The choice last read for a profile directory, so a held key does not reread the file.
    static CACHED: RefCell<Option<(PathBuf, BothMarginKeys)>> = const { RefCell::new(None) };
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(super) fn forget_cached() {
    CACHED.take();
}

impl WindowState {
    fn margin_key_directory(&self, create: bool) -> Option<PathBuf> {
        let profile = self.view_profile.try_borrow().ok()?;
        let profile = profile.as_ref()?.with_area(ProfileArea::ViewPreferences);
        if create { profile.ensure().ok() } else { profile.existing().ok().flatten() }
    }

    /// The direction for this window's profile. Without a readable setting the default applies.
    pub(super) fn both_margin_keys(&self) -> BothMarginKeys {
        let Some(directory) = self.margin_key_directory(false) else { return BothMarginKeys::default() };
        if let Some(keys) = CACHED.with_borrow(|cached| {
            cached.as_ref().filter(|(path, _)| *path == directory).map(|(_, keys)| *keys)
        }) {
            return keys;
        }
        let keys = load(&directory).unwrap_or_default();
        CACHED.set(Some((directory, keys)));
        keys
    }

    pub(in crate::window) fn configure_both_margin_keys(&self, hwnd: HWND) {
        use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_YESNO, MessageBoxW};
        use windows::core::PCWSTR;

        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let Some(directory) = self.margin_key_directory(true) else {
            return self.set_notice(hwnd, "프로필을 확인할 수 없어 문단 여백 키 방향을 저장할 수 없습니다.");
        };
        let current = match load(&directory) {
            Ok(keys) => keys,
            Err(_) => return self.set_notice(hwnd, "저장된 문단 여백 키 방향을 읽을 수 없습니다. 프로필의 설정 파일을 확인하세요."),
        };
        let next = current.other();
        let question = format!(
            "현재: {}\n변경: {}\n\n한글의 공개 단축키 표와 한글 2024 설치본이 저장한 결과가 이 두 키에서 서로 반대입니다.\n사용하는 한글과 같은 방향을 고르세요. 다른 문단 여백 키와 열린 문서는 바뀌지 않습니다.\n이 프로필에 저장할까요?",
            current.description(), next.description(),
        );
        let question: Vec<_> = question.encode_utf16().chain([0]).collect();
        let title: Vec<_> = KEYS_TITLE.encode_utf16().chain([0]).collect();
        self.file_prompt.set(true);
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), PCWSTR(title.as_ptr()), MB_YESNO | MB_DEFBUTTON2)
        };
        self.file_prompt.set(false);
        if answer != IDYES {
            return;
        }
        // Another window may have changed the setting while the question was open.
        if load(&directory).ok() != Some(current) {
            CACHED.take();
            return self.set_notice(hwnd, "문단 여백 키 방향이 다른 창에서 바뀌었습니다. 다시 확인하세요.");
        }
        match save(&directory, next) {
            Ok(()) => {
                CACHED.set(Some((directory, next)));
                self.set_notice(hwnd, format!("문단 양쪽 여백 키: {}", next.description()));
            }
            Err(_) => self.set_notice(hwnd, "문단 여백 키 방향을 프로필에 저장할 수 없습니다."),
        }
    }
}

#[cfg(test)]
#[path = "window_paragraph_margin_hancom_test.rs"]
mod hancom;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n022_both_margin_key_setting_roundtrips_and_rejects_damaged_files() {
        let profile = tempfile::tempdir().unwrap();
        assert_eq!(load(profile.path()).unwrap(), BothMarginKeys::InstalledHancom);
        assert!(!profile.path().join(FILE).exists(), "reading the default must not create the setting");
        for keys in [BothMarginKeys::PublishedTable, BothMarginKeys::InstalledHancom, BothMarginKeys::PublishedTable] {
            save(profile.path(), keys).unwrap();
            assert_eq!(load(profile.path()).unwrap(), keys);
            assert_eq!(keys.other().other(), keys);
        }
        let leftovers: Vec<_> = std::fs::read_dir(profile.path()).unwrap()
            .map(|entry| entry.unwrap().file_name()).filter(|name| name != FILE).collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        for damaged in [
            &b"{"[..],
            br#"{"version":2,"bothMargins":"published-table"}"#,
            br#"{"version":1,"bothMargins":"unknown"}"#,
            br#"{"version":1,"bothMargins":"published-table","extra":true}"#,
        ] {
            std::fs::write(profile.path().join(FILE), damaged).unwrap();
            assert_eq!(load(profile.path()).unwrap_err().kind(), std::io::ErrorKind::InvalidData);
        }
    }
}
