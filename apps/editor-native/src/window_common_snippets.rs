use super::{HWND, Path, PathBuf, ProfileDirectory, ViewPreferencesStore, WindowState};
use jueony_editor_native::view_preferences::{CommonSnippet, CommonSnippetSetting};

impl WindowState {
    fn open_common_snippets(&self) -> Option<(PathBuf, ViewPreferencesStore, CommonSnippetSetting)> {
        let profile = self.view_profile.borrow().clone()?;
        let directory = profile.ensure().ok()?;
        let store = ViewPreferencesStore::open(&directory).ok()?;
        let expected = store.load_common_snippets().ok()?;
        Some((directory, store, expected))
    }

    fn snippet_profile_matches(&self, expected: &Path) -> bool {
        self.view_profile.borrow().as_ref().and_then(|profile: &ProfileDirectory| profile.existing().ok().flatten())
            .as_deref() == Some(expected)
    }

    pub(super) fn register_common_snippet(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) { return; }
        let selected = self.preview.borrow().common_snippet_selection().map(str::to_owned);
        let Some(text) = selected else {
            return self.set_notice(hwnd, "상용구로 등록할 일반 본문 한 문단의 텍스트를 선택하세요.");
        };
        let Some(target) = self.capture_formatting_target(hwnd) else { return };
        let Some((directory, store, expected)) = self.open_common_snippets() else {
            return self.set_notice(hwnd, "상용구 목록을 읽을 수 없습니다. 기존 파일을 확인하세요.");
        };
        self.file_prompt.set(true);
        let answer = crate::story_dialog::edit_single_line(hwnd, "상용구 등록", "선택한 본문을 저장할 이름", "");
        self.file_prompt.set(false);
        let name = match answer {
            Ok(Some(name)) => name,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let Ok(snippet) = CommonSnippet::new(&name, &text) else {
            return self.set_notice(hwnd, "상용구 이름이나 본문 길이를 확인하세요.");
        };
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, false) || !self.snippet_profile_matches(&directory)
            || !self.preview.try_borrow().is_ok_and(|preview| self.formatting_target_matches(&preview, &target)
                && preview.common_snippet_selection() == Some(text.as_str()))
        {
            return self.set_notice(hwnd, "등록 창을 연 뒤 문서나 선택이 바뀌었습니다.");
        }
        if expected.snippets().iter().any(|item| item.name() == snippet.name()) {
            return self.set_notice(hwnd, "같은 이름의 상용구가 있습니다.");
        }
        if store.register_common_snippet(&expected, snippet).is_err() {
            return self.set_notice(hwnd, "상용구를 저장할 수 없습니다. 목록을 다시 확인하세요.");
        }
        self.set_notice(hwnd, "선택한 본문을 상용구로 등록했습니다.");
    }

    pub(super) fn insert_common_snippet(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) { return; }
        if !self.preview.borrow().can_paste_choice() {
            return self.set_notice(hwnd, "상용구를 넣을 일반 본문 위치를 선택하세요.");
        }
        let Some(target) = self.capture_formatting_target(hwnd) else { return };
        let Some((directory, store, expected)) = self.open_common_snippets() else {
            return self.set_notice(hwnd, "상용구 목록을 읽을 수 없습니다. 기존 파일을 확인하세요.");
        };
        if expected.snippets().is_empty() {
            return self.set_notice(hwnd, "등록된 상용구가 없습니다.");
        }
        let Some(point) = self.body_font_popup_anchor(hwnd) else { return };
        let labels: Vec<_> = expected.snippets().iter().map(CommonSnippet::name).collect();
        self.file_prompt.set(true);
        let picked = crate::preview::body_font_menu::choose_named_item(hwnd, point.x, point.y, &labels);
        self.file_prompt.set(false);
        let index = match picked {
            Ok(Some(index)) => index,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "상용구 목록을 열 수 없습니다."),
        };
        let Some(snippet) = expected.snippets().get(index) else { return };
        self.run_body_format_shortcut(hwnd, |preview| {
            if self.formatting_target_matches(preview, &target) && preview.can_paste_choice()
                && self.snippet_profile_matches(&directory) && store.common_snippets_are_current(&expected).ok() == Some(true)
            {
                preview.apply_paste_choice(snippet.text());
            } else {
                preview.show_notice("목록을 연 뒤 상용구나 삽입 위치가 바뀌었습니다.");
            }
        });
    }
}
