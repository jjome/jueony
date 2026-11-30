use super::*;

impl WindowState {
    pub(super) fn load_view_profile(&self, profile: ProfileDirectory) {
        let preference = profile.existing().ok().flatten()
            .and_then(|directory| ViewPreferencesStore::open(&directory).ok())
            .and_then(|store| store.load().ok())
            .and_then(|snapshot| snapshot.value())
            .unwrap_or(ViewPreferences::FitPage);
        let view = View::from_preference(preference);
        self.observe_chat_pane_view(&profile);
        self.view_profile.replace(Some(profile));
        self.startup_view.set(view);
        self.view.set(view);
    }

    pub(super) fn save_startup_view(&self, hwnd: HWND, preference: ViewPreferences, notice: &str) {
        let save = || -> std::result::Result<(), Box<dyn std::error::Error>> {
            let profile = self.view_profile.borrow();
            let profile = profile.as_ref().ok_or(crate::profile_directory::ProfileError::InvalidDirectory)?;
            let store = ViewPreferencesStore::open(&profile.ensure()?)?;
            store.save(&store.load()?, preference)?;
            Ok(())
        };
        match save() {
            Ok(()) => {
                self.startup_view.set(View::from_preference(preference));
                self.set_notice(hwnd, notice);
            }
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    pub(super) fn transfer_startup_view(&self, hwnd: HWND, export: bool) {
        let run = || -> std::result::Result<Option<&'static str>, Box<dyn std::error::Error>> {
            let profile = self.view_profile.borrow().clone().ok_or(ProfileError::InvalidDirectory)?;
            let observed = profile.existing()?.map(|dir| {
                let store = ViewPreferencesStore::open(&dir)?;
                if export {
                    Ok::<_, jueony_editor_native::view_preferences::ViewPreferencesError>((store.export_startup_view()?, None))
                } else {
                    let expected = store.load()?;
                    Ok((Vec::new(), Some((store, expected))))
                }
            }).transpose()?;
            if export {
                let Some(path) = file_dialog::startup_view_backup_destination(hwnd)
                    .map_err(|error| error.to_string())? else { return Ok(None) };
                let bytes = observed.map(|(bytes, _)| bytes).unwrap_or_else(||
                    br#"{"format":"jueony-startup-view","version":1,"view":{"mode":"fit_page"}}"#.to_vec());
                Self::publish_settings_backup(path, &bytes)?;
                Ok(Some("시작 보기를 백업했습니다."))
            } else {
                let Some(input) = file_dialog::startup_view_backup_input(hwnd)? else { return Ok(None) };
                let (store, expected) = match observed.and_then(|(_, revision)| revision) {
                    Some(observed) => observed,
                    None => {
                        let store = ViewPreferencesStore::open(&profile.ensure()?)?;
                        let expected = store.load()?;
                        if expected.value().is_some() {
                            return Err(jueony_editor_native::view_preferences::ViewPreferencesError::Conflict.into());
                        }
                        (store, expected)
                    }
                };
                let saved = store.import_startup_view(&expected, input.bytes())?;
                self.startup_view.set(View::from_preference(saved.value().unwrap_or(ViewPreferences::FitPage)));
                Ok(Some("시작 보기를 가져왔습니다."))
            }
        };
        match run() {
            Ok(Some(message)) => self.set_notice(hwnd, message),
            Ok(None) => {}
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    pub(super) fn publish_settings_backup(path: PathBuf, bytes: &[u8]) -> std::result::Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;

        if !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("json")) {
            return Err("확장자가 .json인 파일을 선택하세요.".into());
        }
        let parent = path.parent().ok_or(ProfileError::InvalidDirectory)?;
        let mut staged = tempfile::NamedTempFile::new_in(parent)?;
        staged.write_all(bytes)?;
        staged.as_file().sync_all()?;
        staged.persist_noclobber(path).map_err(|error| error.error)?;
        Ok(())
    }
}
