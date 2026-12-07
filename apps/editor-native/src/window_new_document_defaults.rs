use super::*;

impl WindowState {
    pub(super) fn new_document_defaults(&self) -> std::result::Result<
        jueony_editor_native::view_preferences::NewDocumentDefaults, Box<dyn std::error::Error>,
    > {
        crate::preference_session::new_document_defaults(self.view_profile.borrow().as_ref())
    }

    pub(super) fn new_document_defaults_setting(&self) -> Option<(
        PathBuf, ViewPreferencesStore, jueony_editor_native::view_preferences::NewDocumentDefaultsSetting,
    )> {
        let profile = self.view_profile.borrow().clone()?;
        crate::preference_session::new_document_defaults_setting(&profile)
    }

    pub(super) fn change_new_document_paper_defaults(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() { return; }
        let opened = || {
            let (directory, store, expected) = self.new_document_defaults_setting()?;
            let paper = match expected.value().paper {
                Some(paper) => paper,
                None => {
                    let mut editor = jueony_editor_native::open();
                    let blank = editor.create_document().ok()?;
                    editor.section_page_setup(blank, 0).ok()?
                }
            };
            Some((directory, store, expected, paper))
        };
        let Some((directory, store, expected, initial)) = opened() else {
            return self.set_notice(hwnd, "새 문서 용지 기본값을 읽을 수 없습니다.");
        };
        self.file_prompt.set(true);
        let selected = crate::page_setup_dialog::edit_page_setup_with_title(hwnd, initial, "새 문서 용지 기본값");
        self.file_prompt.set(false);
        let paper = match selected {
            Ok(Some(paper)) => paper,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let profile = self.view_profile.borrow().as_ref().and_then(|profile| profile.existing().ok().flatten());
        let defaults = jueony_editor_native::view_preferences::NewDocumentDefaults { paper: Some(paper), ..expected.value() };
        if profile.as_ref() != Some(&directory) || store.save_new_document_defaults_if_current(&expected, defaults).is_err() {
            return self.set_notice(hwnd, "용지 기본값을 저장할 수 없습니다. 현재 설정을 다시 확인하세요.");
        }
        self.set_notice(hwnd, "이후 새 문서에 적용할 용지 기본값을 저장했습니다.");
    }

    /// 편집 용지's 현재 설정 값을 새 문서에 적용: keeps this paper for documents made later.
    pub(super) fn save_new_document_paper(&self, hwnd: HWND, paper: jueony_editor_native::SectionPageSetup) {
        let Some((directory, store, expected)) = self.new_document_defaults_setting() else {
            return self.set_notice(hwnd, "새 문서 용지 기본값을 읽을 수 없습니다.");
        };
        let profile = self.view_profile.borrow().as_ref().and_then(|profile| profile.existing().ok().flatten());
        let defaults = jueony_editor_native::view_preferences::NewDocumentDefaults { paper: Some(paper), ..expected.value() };
        if profile.as_ref() != Some(&directory) || store.save_new_document_defaults_if_current(&expected, defaults).is_err() {
            return self.set_notice(hwnd, "용지 기본값을 저장할 수 없습니다. 현재 설정을 다시 확인하세요.");
        }
        self.set_notice(hwnd, "이후 새 문서에 적용할 용지 기본값을 저장했습니다.");
    }

    pub(super) fn change_new_document_font_defaults(&self, hwnd: HWND) {
        use crate::new_document_fonts_dialog::{FontDefaultsChange, edit};

        if self.file_prompt.get() || self.tsf_is_composing() { return; }
        let Some((directory, store, expected)) = self.new_document_defaults_setting() else {
            return self.set_notice(hwnd, "새 문서 글꼴 기본값을 읽을 수 없습니다.");
        };
        self.file_prompt.set(true);
        let selected = edit(hwnd, expected.value().font_ids);
        self.file_prompt.set(false);
        let font_ids = match selected {
            Ok(Some(FontDefaultsChange::Apply(font_ids))) => Some(font_ids),
            Ok(Some(FontDefaultsChange::Reset)) => None,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error),
        };
        let profile = self.view_profile.borrow().as_ref().and_then(|profile| profile.existing().ok().flatten());
        let defaults = jueony_editor_native::view_preferences::NewDocumentDefaults { font_ids, ..expected.value() };
        if profile.as_ref() != Some(&directory) || store.save_new_document_defaults_if_current(&expected, defaults).is_err() {
            return self.set_notice(hwnd, "글꼴 기본값을 저장할 수 없습니다. 현재 설정을 다시 확인하세요.");
        }
        self.set_notice(hwnd, "이후 새 문서에 적용할 글꼴 기본값을 저장했습니다.");
    }

    pub(super) fn transfer_new_document_defaults(&self, hwnd: HWND, export: bool) {
        use jueony_editor_native::view_preferences::ViewPreferencesError;

        if self.file_prompt.get() || self.tsf_is_composing() { return; }
        self.file_prompt.set(true);
        let run = || -> std::result::Result<Option<&'static str>, Box<dyn std::error::Error>> {
            let profile = self.view_profile.borrow().clone().ok_or(ProfileError::InvalidDirectory)?;
            let directory = profile.ensure()?;
            let store = crate::preference_session::at(&directory)?;
            let check_profile = || {
                let active = self.view_profile.borrow().as_ref().and_then(|profile| profile.existing().ok().flatten());
                if active.as_ref() != Some(&directory) { return Err(ViewPreferencesError::Conflict); }
                Ok(())
            };
            if export {
                let bytes = store.export_new_document_defaults()?;
                let Some(path) = file_dialog::new_document_defaults_backup_destination(hwnd)
                    .map_err(|error| error.to_string())? else { return Ok(None) };
                check_profile()?;
                Self::publish_settings_backup(path, &bytes)?;
                Ok(Some("새 문서 기본값을 백업했습니다."))
            } else {
                let expected = store.load_new_document_defaults_setting()?;
                let Some(input) = file_dialog::new_document_defaults_backup_input(hwnd)? else { return Ok(None) };
                check_profile()?;
                store.import_new_document_defaults(&expected, input.bytes())?;
                Ok(Some("이후 새 문서에 적용할 기본값을 가져왔습니다."))
            }
        };
        let result = run();
        self.file_prompt.set(false);
        match result {
            Ok(Some(message)) => self.set_notice(hwnd, message),
            Ok(None) => {}
            Err(error) => self.set_notice(hwnd, match error.downcast_ref::<ViewPreferencesError>() {
                Some(ViewPreferencesError::UnsupportedSchema(_)) => "이 버전의 새 문서 기본값 백업을 열 수 없습니다.".into(),
                Some(ViewPreferencesError::Conflict | ViewPreferencesError::Busy) => "새 문서 기본값을 다시 확인하세요. 설정이 변경되었거나 사용 중입니다.".into(),
                Some(ViewPreferencesError::InvalidEntry) => "빈 문서 템플릿에서 용지나 글꼴 기본값을 확인할 수 없습니다.".into(),
                Some(ViewPreferencesError::CorruptSnapshot | ViewPreferencesError::TooLarge) => "새 문서 기본값 백업을 읽을 수 없습니다.".into(),
                _ => error.to_string(),
            }),
        }
    }
}
