use super::*;

impl WindowState {
    pub(super) fn prepare_recent_menu(&self, wparam: WPARAM, lparam: LPARAM) -> bool {
        let Some(menu) = self.recent_menu.get().filter(|menu| menu.0 as usize == wparam.0 && lparam.0 >> 16 == 0) else {
            return false;
        };
        let profile = self.recent_profile.borrow();
        let paths = profile.as_ref().and_then(|profile| profile.existing().ok().flatten())
            .and_then(|directory| RecentDocuments::open(&directory).ok())
            .and_then(|store| store.paths().ok()).unwrap_or_default();
        // 최근 문서 목록에 임시 폴더 문서 표시: without it, documents in the temporary folder stay off the list.
        let paths: Vec<_> = paths.into_iter().filter(|path| crate::phrases::recent_path_shown(path)).collect();
        let mut displayed = self.recent_paths.borrow_mut();
        displayed.clear();
        if populate_recent_menu(menu, &paths).is_ok() {
            *displayed = paths;
        }
        true
    }

    pub(super) fn open_recent_document(&self, hwnd: HWND, index: usize) {
        let path = self.recent_paths.borrow().get(index).cloned();
        let Some(path) = path else { return };
        let path = match parse_launch_arguments([path.into_os_string()]) {
            Ok(LaunchArguments::Open(path)) => path,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
            _ => return,
        };
        let target = crate::phrases::open_target(crate::phrases::RECENT_TARGET);
        if target != 0 {
            self.open_document_elsewhere(hwnd, path, target);
        } else if self.confirm_document_change(hwnd) {
            self.open_document_path(hwnd, path);
        }
    }

    pub(super) fn record_recent_document(&self, hwnd: HWND) {
        let path = self.preview.borrow().file_path().map(Path::to_path_buf);
        let Some(path) = path else { return };
        let profile = self.recent_profile.borrow();
        let Some(profile) = profile.as_ref() else { return };
        let recorded = profile.ensure().ok().and_then(|directory| RecentDocuments::open(&directory).ok())
            .is_some_and(|store| store.record(&path).is_ok());
        if !recorded {
            self.set_notice(hwnd, "최근 문서 목록을 갱신할 수 없습니다.");
        }
    }
}
