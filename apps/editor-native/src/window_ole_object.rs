//! OLE objects in the window: 두 번 누르기 or 개체 > 편집 opens the chosen object in its program,
//! or, for a linked object, its file; 개체 속성 (P, 서식 > 개체 속성) sizes it, as in Hangul.
use super::*;

impl WindowState {
    /// OLE 개체 편집 on the object chosen with the pointer.
    pub(super) fn edit_selected_ole_object(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let object = self.preview.borrow().selected_ole_storage();
        let Some(object) = object else {
            return self.set_notice(hwnd, "편집할 OLE 개체를 마우스로 눌러 선택하세요.");
        };
        self.edit_ole_object(hwnd, object, false);
    }

    /// 두 번 누르기 on a chosen OLE object opens it; false when no OLE object is chosen.
    pub(super) fn double_click_ole_object(&self, hwnd: HWND) -> bool {
        if !self.preview.try_borrow().is_ok_and(|preview| preview.selected_ole_object().is_some()) {
            return false;
        }
        self.cancel_text_drag(hwnd);
        // After the click's own message, so the pointer is released before the program opens.
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(hwnd), windows::Win32::UI::WindowsAndMessaging::WM_COMMAND, WPARAM(MenuCommand::EditOleObject as usize), LPARAM(0),
            )
        };
        true
    }

    /// The program that made `object` opens it; what it saves goes back into the document as one
    /// edit. `new` is a just-inserted object getting its first content.
    pub(super) fn edit_ole_object(&self, hwnd: HWND, object: jueony_editor_native::BodyOleObject, new: bool) {
        // 연결: Hangul opens the linked file itself; the document keeps only the link.
        if object.link {
            let source = crate::ole_insert::link_source(&object.storage).unwrap_or_default();
            if crate::security_level::runs_when_opened(&source) {
                return self.set_notice(hwnd, "보안을 위해 실행 파일로 연결된 개체는 열지 않습니다.");
            }
            if !self.security_allows(hwnd, crate::security_level::Act::OutsideObject, &source) {
                return;
            }
            if let Err(message) = crate::ole_insert::open_link(hwnd, &object.storage) {
                self.set_notice(hwnd, message);
            }
            return;
        }
        self.file_prompt.set(true);
        let edited = crate::ole_insert::edit(hwnd, &object.storage, new);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let edited = match edited {
            Ok(Some(edited)) => edited,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "개체를 편집하지 못했습니다. 그 개체를 만든 프로그램이 설치되어 있는지 확인하세요."),
        };
        // A changed object keeps its place's size unless its own size changed; an icon stays an icon.
        let (width, height) = edited.size.filter(|_| !object.icon).unwrap_or((object.width, object.height));
        let result = self.preview.borrow_mut().replace_ole_object(object.owner, &edited.storage, width, height);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "문서가 바뀌어 편집한 개체를 넣지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "편집한 개체를 문서에 넣지 못했습니다."),
        }
    }

    /// 편집 › OLE 연결: the linked objects with 지금 업데이트, 원본 열기, 원본 변경 and 연결 끊기. The
    /// window comes back after each change until it is closed.
    pub(super) fn show_ole_links(&self, hwnd: HWND) {
        use crate::ole_link_dialog::OleLinkAction;
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let selected = self.preview.borrow().selected_ole_object().map(|object| object.owner);
        let mut row = None;
        loop {
            let linked: Vec<_> = self.preview.borrow().body_ole_objects().into_iter().filter(|object| object.link).collect();
            if linked.is_empty() {
                if row.is_none() {
                    self.set_notice(hwnd, "이 문서에는 연결된 OLE 개체가 없습니다.");
                }
                return;
            }
            let sources: Vec<String> = linked.iter()
                .map(|object| crate::ole_insert::link_source(&object.storage).unwrap_or_else(|| "원본을 알 수 없음".to_owned())).collect();
            let start = row.or_else(|| linked.iter().position(|object| Some(object.owner) == selected)).unwrap_or(0);
            self.file_prompt.set(true);
            let rows: Vec<(String, bool)> = linked.iter().zip(&sources)
                .map(|(object, source)| (source.clone(), crate::ole_insert::link_is_automatic(&object.storage))).collect();
            let action = crate::ole_link_dialog::show(hwnd, &rows, start);
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            let Some(action) = action else { return };
            let (chosen, changes) = match action {
                OleLinkAction::Update(index) | OleLinkAction::Change(index) | OleLinkAction::Break(index)
                | OleLinkAction::Mode(index, _) => (index, true),
                OleLinkAction::Open(index) => (index, false),
                OleLinkAction::UpdateAll => (start, true),
            };
            row = Some(chosen);
            if changes && !self.active_document_allows_cell_edit() {
                return self.set_notice(hwnd, "보호된 문서의 연결은 고칠 수 없습니다.");
            }
            let Some(object) = linked.get(chosen) else { return };
            // Reading or opening a source follows the document's security level.
            let outside = match action {
                OleLinkAction::UpdateAll => Some(sources.join("\n")),
                OleLinkAction::Update(_) | OleLinkAction::Open(_) | OleLinkAction::Break(_) => Some(sources[chosen].clone()),
                OleLinkAction::Change(_) | OleLinkAction::Mode(..) => None,
            };
            if outside.as_ref().is_some_and(|source| !self.security_allows(hwnd, crate::security_level::Act::OutsideObject, source)) {
                return;
            }
            if matches!(action, OleLinkAction::Open(_)) && crate::security_level::runs_when_opened(&sources[chosen]) {
                return self.set_notice(hwnd, "보안을 위해 실행 파일로 연결된 개체는 열지 않습니다.");
            }
            match action {
                OleLinkAction::UpdateAll => self.update_ole_links(hwnd, linked.clone()),
                OleLinkAction::Update(_) => self.update_ole_links(hwnd, vec![object.clone()]),
                OleLinkAction::Open(_) => {
                    if let Err(message) = crate::ole_insert::open_link(hwnd, &object.storage) {
                        self.set_notice(hwnd, message);
                    }
                    return;
                }
                OleLinkAction::Change(_) => self.change_ole_source(hwnd, object),
                OleLinkAction::Break(_) => self.break_ole_link(hwnd, object, &sources[chosen]),
                OleLinkAction::Mode(_, automatic) => {
                    let Some(storage) = crate::ole_insert::set_link_automatic(&object.storage, automatic) else {
                        return self.set_notice(hwnd, "이 연결의 업데이트 방법은 바꿀 수 없습니다.");
                    };
                    let result = self.preview.borrow_mut().relink_ole_object(object, &storage, object.icon, true);
                    self.ole_link_changed(hwnd, result, if automatic {
                        "문서를 열 때 이 연결을 자동으로 업데이트합니다."
                    } else {
                        "이 연결은 업데이트를 명령할 때만 바뀝니다."
                    }.to_owned());
                }
            }
        }
    }

    /// After a document opened: its links set to 자동 take their sources' current pictures, as
    /// 문서 보안 수준 allows.
    pub(super) fn update_automatic_ole_links(&self, hwnd: HWND) {
        use crate::security_level::{Act, Decision, levels};
        if cfg!(test) || !self.active_document_allows_cell_edit() {
            return;
        }
        let linked: Vec<_> = self.preview.borrow().body_ole_objects().into_iter()
            .filter(|object| object.link && crate::ole_insert::link_is_automatic(&object.storage)).collect();
        if linked.is_empty() {
            return;
        }
        let sources: Vec<String> = linked.iter().filter_map(|object| crate::ole_insert::link_source(&object.storage)).collect();
        let allowed = match levels().decide(Act::OutsideObject) {
            Decision::Block => {
                return self.set_notice(hwnd, "문서 보안 수준이 높아 연결된 OLE 개체를 자동으로 업데이트하지 않았습니다.");
            }
            Decision::Allow => true,
            Decision::Ask => self.security_allows(hwnd, Act::OutsideObject, &sources.join("\n")),
        };
        // A source whose picture is the same leaves the document as it was saved.
        let changed: Vec<_> = if allowed {
            linked.into_iter().filter(|object| {
                let fresh = crate::ole_insert::update_link(&object.storage).ok().flatten();
                fresh.is_some_and(|fresh| crate::ole_insert::shown_picture(&fresh.storage) != crate::ole_insert::shown_picture(&object.storage))
            }).collect()
        } else {
            Vec::new()
        };
        if !changed.is_empty() {
            self.update_ole_links(hwnd, changed);
        }
    }

    /// 원본 변경: the object links to another file.
    fn change_ole_source(&self, hwnd: HWND, object: &jueony_editor_native::BodyOleObject) {
        self.file_prompt.set(true);
        let path = crate::picture_files::choose_file(hwnd, "원본 바꾸기", &[("모든 파일 (*.*)", "*.*")]);
        self.file_prompt.set(false);
        let path = match path {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let Ok(linked) = crate::ole_insert::link_file(&path) else {
            return self.set_notice(hwnd, "이 파일에는 연결할 수 없습니다.");
        };
        // The file's own picture where its program gives one; its icon otherwise.
        let fresh = if object.icon { None } else { crate::ole_insert::update_link(&linked.storage).ok().flatten() };
        let (storage, icon) = fresh.map_or((linked.storage, true), |fresh| (fresh.storage, false));
        let result = self.preview.borrow_mut().relink_ole_object(object, &storage, icon, true);
        self.ole_link_changed(hwnd, result, format!("원본을 바꿨습니다: {}", path.display()));
    }

    /// 연결 끊기: the object keeps what its file holds now, or when the file is gone the picture it
    /// shows, and follows the file no more.
    fn break_ole_link(&self, hwnd: HWND, object: &jueony_editor_native::BodyOleObject, source: &str) {
        self.file_prompt.set(true);
        let agreed = crate::picture_form::confirm(hwnd, "연결 끊기", "연결을 끊으면 원본의 바뀐 내용이 이 문서에 더는 반영되지 않습니다. 끊을까요?");
        self.file_prompt.set(false);
        if !agreed {
            return;
        }
        let path = std::path::Path::new(source);
        let kept = path.is_file().then(|| crate::ole_insert::embed_file(path, object.icon).ok()).flatten().map(|embedded| embedded.storage)
            .or_else(|| crate::ole_insert::static_copy(&object.storage));
        let Some(storage) = kept else {
            return self.set_notice(hwnd, "원본도 개체의 그림도 읽을 수 없어 연결을 끊지 않았습니다.");
        };
        let result = self.preview.borrow_mut().relink_ole_object(object, &storage, object.icon, false);
        self.ole_link_changed(hwnd, result, "연결을 끊었습니다.".to_owned());
    }

    fn ole_link_changed(&self, hwnd: HWND, result: std::result::Result<(), DocumentError>, done: String) {
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, done);
            }
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "문서가 바뀌어 연결을 고치지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "이 개체의 연결은 고칠 수 없습니다."),
        }
    }

    /// 지금 업데이트: each linked object takes the current picture of its source file, as one edit.
    fn update_ole_links(&self, hwnd: HWND, linked: Vec<jueony_editor_native::BodyOleObject>) {
        let (mut updated, mut failed) = (0, 0);
        for object in linked {
            match crate::ole_insert::update_link(&object.storage) {
                Ok(Some(fresh)) if fresh.storage != object.storage => {
                    let result = self.preview.borrow_mut().replace_ole_object(object.owner, &fresh.storage, object.width, object.height);
                    if result.is_ok() { updated += 1 } else { failed += 1 }
                }
                Ok(_) => {}
                Err(_) => failed += 1,
            }
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        let notice = match (updated, failed) {
            (0, 0) => "연결된 OLE 개체가 이미 최신입니다.".to_owned(),
            (_, 0) => format!("연결된 OLE 개체 {updated}개를 갱신했습니다."),
            _ => format!("연결된 OLE 개체 {updated}개를 갱신했고 {failed}개는 원본을 열지 못했습니다."),
        };
        self.set_notice(hwnd, notice);
    }

    /// 개체 속성 for the chosen OLE object: its width and height in millimetres.
    pub(super) fn edit_selected_ole_size(&self, hwnd: HWND) {
        // Hangul's three-tab 개체 속성 where the engine can read the object's frame.
        let framed = self.preview.borrow().selected_ole_frame();
        if let Some((owner, frame)) = framed {
            let tab = self.active_document_tab();
            self.file_prompt.set(true);
            let edited = crate::ole_property_dialog::edit(hwnd, frame);
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            let Some(edited) = edited else { return };
            if tab != self.active_document_tab() {
                return self.set_notice(hwnd, "선택한 문서 탭이 바뀌어 개체 속성을 적용하지 않았습니다.");
            }
            let result = self.preview.borrow_mut().set_ole_object_frame(owner, &edited);
            match result {
                Ok(true) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                }
                Ok(false) => {}
                Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "선택한 개체가 바뀌어 개체 속성을 적용하지 않았습니다."),
                Err(_) => self.set_notice(hwnd, "선택한 개체에 그 속성을 적용할 수 없습니다."),
            }
            return;
        }
        let object = self.preview.borrow().selected_ole_storage();
        let Some(object) = object else {
            return self.set_notice(hwnd, "속성을 바꿀 OLE 개체를 선택하세요.");
        };
        let tab = self.active_document_tab();
        let original = format!("{}, {}", hwp_to_mm(object.width), hwp_to_mm(object.height));
        let edited = match crate::story_dialog::edit_single_line(hwnd, "개체 속성", "너비, 높이 (mm)", &original) {
            Ok(Some(edited)) => edited,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let Some((width, height)) = parse_ole_size(&edited) else {
            return self.set_notice(hwnd, "너비와 높이를 쉼표로 구분해 0.1mm에서 1000mm 사이로 입력하세요.");
        };
        if tab != self.active_document_tab() {
            return self.set_notice(hwnd, "선택한 문서 탭이 바뀌어 개체 크기를 적용하지 않았습니다.");
        }
        if (width, height) == (object.width, object.height) {
            return;
        }
        let result = self.preview.borrow_mut().resize_ole_object(object.owner, width, height);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "선택한 개체가 바뀌어 크기를 적용하지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "선택한 개체에 그 크기를 적용할 수 없습니다."),
        }
    }
}

/// HWP units (1/7200 inch) as millimetres with one decimal, as the dialog shows them.
fn hwp_to_mm(length: u32) -> String {
    let tenths = (f64::from(length) * 254.0 / 7200.0).round() as u64;
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// "너비, 높이" in millimetres as HWP units; each from 0.1 mm to 1000 mm.
fn parse_ole_size(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once(',')?;
    let length = |value: &str| -> Option<u32> {
        let mm = value.trim().trim_end_matches("mm").trim().parse::<f64>().ok().filter(|mm| mm.is_finite() && (0.1..=1000.0).contains(mm))?;
        Some((mm * 7200.0 / 25.4).round() as u32)
    };
    Some((length(width)?, length(height)?))
}

#[cfg(test)]
mod tests {
    #[test]
    fn sizes_read_and_show_in_millimetres() {
        assert_eq!(super::hwp_to_mm(14173), "50.0");
        assert_eq!(super::hwp_to_mm(8504), "30.0");
        assert_eq!(super::parse_ole_size("50, 30"), Some((14173, 8504)));
        assert_eq!(super::parse_ole_size(" 12.5mm , 7 mm "), Some((3543, 1984)));
        for wrong in ["50", "0, 30", "50, 1001", "가, 30", "50, NaN"] {
            assert_eq!(super::parse_ole_size(wrong), None, "{wrong}");
        }
    }
}
