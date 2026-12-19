//! Hangul 2024's 파일 commands that open a window of their own: 새 문서 (Alt+N) in a new window,
//! 문서 정보 (Ctrl+Q,I · Ctrl+Q,D) and 문서마당 (Ctrl+Alt+N).

use super::*;

use crate::document_info_dialog::{DocumentInfo, author_text};
use crate::madang_dialog::{MadangChoice, MadangSource, madang_rows};

impl WindowState {
    /// 새 문서 (Alt+N): Hangul keeps the current window and opens a blank document in a new one.
    pub(super) fn open_new_window(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        if launch_new_window().is_err() {
            self.set_notice(hwnd, "새 창을 열 수 없습니다.");
        }
    }

    /// 문서 정보: 일반, 문서 요약 and 문서 통계. 확인 writes a changed 문서 요약 as one undo step.
    pub(super) fn open_document_info(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let Ok(preview) = self.preview.try_borrow() else { return };
        let (mut summary, editable) = preview.document_summary().unwrap_or_default();
        // Hangul 2024 shows an empty 제목 as the first body text when 문서 정보 opens (12-17).
        if editable && summary[0].trim().is_empty() {
            summary[0] = preview.summary_title_from_body();
        }
        let user = |id: u16| crate::phrases::preference_text(id);
        // 회사 이름, 부서 이름, 직책 이름, 사용자 이름, as Hangul's 지은이 button joins them.
        let author = author_text(&[&user(3204), &user(3208), &user(3206), &user(crate::phrases::USER_NAME)]);
        let info = DocumentInfo {
            general: crate::document_info::general_rows(preview.file_path(), preview.has_unsaved_changes())
                .into_iter().map(|(_, value)| value).collect(),
            summary,
            editable: editable && !preview.content_read_only(),
            statistics: preview.document_statistics(),
            fonts: preview.font_rows(),
            pictures: preview.picture_rows(),
            custom: preview.custom_properties(),
            author,
            today: crate::document_info_dialog::now_summary_date(),
        };
        let version = preview.document_version();
        drop(preview);
        self.file_prompt.set(true);
        let chosen = crate::document_info_dialog::show(hwnd, info);
        self.file_prompt.set(false);
        let Some(choice) = chosen else { return };
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        if preview.document_version() != version {
            drop(preview);
            return self.set_notice(hwnd, "문서 정보를 보는 동안 문서가 바뀌어 문서 요약을 저장하지 않았습니다.");
        }
        let custom = preview.set_custom_properties(&choice.custom);
        let summary = preview.set_document_summary(&choice.summary);
        drop(preview);
        if custom.is_err() {
            self.set_notice(hwnd, "사용자 지정 속성을 저장할 수 없습니다. 이름은 128자, 값은 2048자까지 쓸 수 있습니다.");
            return invalidate(hwnd);
        }
        let result = summary.map(|changed| changed || matches!(custom, Ok(true)));
        match result {
            Ok(true) => {
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, "문서 정보를 고쳤습니다. 저장하면 파일에도 남습니다.");
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "문서 요약을 고칠 수 없습니다. 제어 문자나 너무 긴 내용이 있는지 확인하세요."),
        }
        invalidate(hwnd);
    }

    /// 문서마당: Jueony's own templates and the active 업무's 기관 양식, opened as new untitled documents.
    pub(super) fn open_document_madang(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let business = self.active_business_templates();
        let (workspace, templates) = match &business {
            Some((name, templates)) => (Some(name.as_str()), templates.as_slice()),
            None => (None, &[][..]),
        };
        let listed: Vec<(String, String)> = templates.iter().map(madang_template_row).collect();
        let note = business.is_none().then(|| "업무를 고르면 그 업무의 기관 양식도 여기에 보입니다.".to_owned());
        let recent = self.recent_documents_shown();
        let (own, mine) = crate::madang_dialog::folder_templates();
        let mut rows = madang_rows(workspace, &listed);
        rows.extend(crate::madang_dialog::more_rows(&recent, &own, &mine));
        self.file_prompt.set(true);
        let chosen = crate::madang_dialog::show(hwnd, rows, note);
        self.file_prompt.set(false);
        match chosen {
            None => {}
            Some(MadangChoice::Manage) => self.run_file_command(hwnd, FileCommand::BusinessTemplates),
            Some(MadangChoice::Folder) => {
                self.file_prompt.set(true);
                let picked = crate::folder_picker::pick_folder(hwnd);
                self.file_prompt.set(false);
                if let Ok(Some(folder)) = picked {
                    crate::own_settings::save(&[(crate::madang_dialog::FOLDER_KEY, folder.to_string_lossy().into_owned())]);
                }
                self.open_document_madang(hwnd);
            }
            Some(MadangChoice::Open(MadangSource::Own(index))) => self.open_own_template(hwnd, index),
            Some(MadangChoice::Open(MadangSource::Recent(index))) => self.open_template_file(hwnd, recent.get(index).cloned()),
            Some(MadangChoice::Open(MadangSource::Folder(index))) => self.open_template_file(hwnd, mine.get(index).cloned()),
            Some(MadangChoice::Open(MadangSource::Blank)) => self.run_file_command(hwnd, FileCommand::NewTab),
            Some(MadangChoice::Open(MadangSource::PracticeLetter)) => {
                let format = jueony_editor_native::DocumentFormat::Hwpx;
                match jueony_editor_native::business_template::synthetic_official_letter(format) {
                    Ok(bytes) => self.open_template_copy(hwnd, &bytes, format, "공문 연습 양식"),
                    Err(_) => self.set_notice(hwnd, "공문 연습 양식을 만들 수 없습니다."),
                }
            }
            Some(MadangChoice::Open(MadangSource::Business(index))) => {
                let Some(template) = templates.get(index) else { return };
                let format = crate::file_dialog::document_format(template.form_path());
                let bytes = template.open_original().ok()
                    .and_then(|original| original.registered_view_bytes(template.form()).ok().map(<[u8]>::to_vec));
                match (bytes, format) {
                    (Some(bytes), Some(format)) => self.open_template_copy(hwnd, &bytes, format, template.name()),
                    _ => self.set_notice(hwnd, "등록한 뒤 바뀐 양식은 열 수 없습니다. 업무 양식 관리에서 양식을 다시 연결하세요."),
                }
            }
            Some(MadangChoice::OpenFile) => {
                let path = match file_dialog::open_document(hwnd) {
                    Ok(Some(path)) => path,
                    Ok(None) => return,
                    Err(error) => return show_file_error(hwnd, &error.to_string()),
                };
                self.open_template_file(hwnd, Some(path));
            }
        }
    }

    /// A document file used as a template.
    fn open_template_file(&self, hwnd: HWND, path: Option<PathBuf>) {
        let Some(path) = path else { return };
        match (std::fs::read(&path), crate::file_dialog::document_format(&path)) {
            (Ok(bytes), Some(format)) => {
                let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                self.open_template_copy(hwnd, &bytes, format, &name);
            }
            _ => show_file_error(hwnd, "서식 파일을 읽을 수 없습니다. HWP나 HWPX 파일을 고르세요."),
        }
    }

    /// A template's content as a new untitled document in a tab of its own; the file is never written.
    pub(super) fn open_template_copy(&self, hwnd: HWND, bytes: &[u8], format: jueony_editor_native::DocumentFormat, name: &str) {
        if self.tab_change_blocked(hwnd) {
            return;
        }
        let Ok(preview) = Preview::new_reviewed_document_copy(bytes, format) else {
            return self.set_notice(hwnd, format!("{name} 서식 파일을 열 수 없습니다."));
        };
        if !self.drain_tsf(hwnd, true) {
            return;
        }
        self.persist_document_view_before_transition(hwnd);
        if self.publish_document_tab(hwnd, preview) {
            self.set_notice(hwnd, format!("{name}(으)로 제목 없는 새 문서를 열었습니다."));
        }
    }
}

/// A 업무 template as 문서마당 lists it: its name and what 미리 보기 shows.
fn madang_template_row(template: &jueony_editor_native::business_template::BusinessTemplate) -> (String, String) {
    let name = crate::model_dialog::display_single_line(template.name());
    let mut detail = format!("문서 종류: {}", template.kind().label());
    if !template.agency().is_empty() {
        detail.push_str(&format!("\r\n기관: {}", crate::model_dialog::display_single_line(template.agency())));
    }
    detail.push_str(&format!("\r\n양식 파일: {}", template.form_path().display()));
    let fields: Vec<&str> = template.fields().iter().map(|field| field.name()).collect();
    if !fields.is_empty() {
        detail.push_str(&format!("\r\n입력 항목: {}", fields.join(", ")));
    }
    (name, detail)
}

#[cfg(not(test))]
fn launch_new_window() -> std::io::Result<()> {
    // The new window starts with a blank document and skips the startup recovery check, as
    // Hangul's does: the first window already offered the drafts.
    std::process::Command::new(std::env::current_exe()?).arg(crate::launch_arguments::NEW_WINDOW_OPTION).spawn().map(drop)
}

#[cfg(test)]
thread_local! {
    /// Windows the tests asked for; a test run never starts another process.
    pub(super) static NEW_WINDOWS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn launch_new_window() -> std::io::Result<()> {
    NEW_WINDOWS.set(NEW_WINDOWS.get() + 1);
    Ok(())
}
