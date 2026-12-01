use super::*;

impl WindowState {
    pub(super) fn run_body_macro(&self, hwnd: HWND) {
        let input = match read_macro_recipe(hwnd) {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        self.apply_reviewed_macro(hwnd, input);
    }

    /// The recipe review: preview, the exact text and counts, then one approved apply.
    /// Returns whether the approved edit was applied.
    pub(super) fn apply_reviewed_macro(&self, hwnd: HWND, input: MacroDialogInput) -> bool {
        let proposal = self.preview.borrow().preview_macro(&input.recipe, &input.variables);
        let proposal = match proposal {
            Ok(proposal) => proposal,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return false;
            }
        };
        if proposal.review().replacements == 0 {
            self.set_notice(hwnd, "바꿀 본문 문구가 없습니다.");
            return false;
        }
        match confirm_macro_edit(hwnd, proposal.review()) {
            Ok(true) => {}
            Ok(false) => return false,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return false;
            }
        }
        let applied = self.preview.borrow_mut().apply_macro(proposal.approve());
        match applied {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                true
            }
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                false
            }
        }
    }

    pub(super) fn open_macro_library(&self, hwnd: HWND) {
        self.open_macro_library_in(hwnd, ProfileDirectory::for_current_user(ProfileArea::Workspaces));
    }

    pub(super) fn open_macro_library_in(&self, hwnd: HWND, profile: std::result::Result<ProfileDirectory, ProfileError>) {
        let result = (|| -> std::result::Result<Option<&'static str>, Box<dyn std::error::Error>> {
            let MacroLibraryObservation {
                directory, mut workspaces, workspace, revision, workspace_name,
                location, store, definitions, recordings,
            } = WorkspaceSession::observe_macro_library(&profile?)?;
            let recordings = match recordings {
                Ok(recordings) => recordings,
                Err(error) => {
                    self.set_notice(hwnd, error.to_string());
                    Vec::new()
                }
            };
            let library_document = (self.active_document_tab(), self.preview.borrow().document_version());
            let Some(action) = show_macro_library(hwnd, &workspace_name, &definitions, &recordings)? else { return Ok(None) };
            match action {
                MacroLibraryAction::RequestManualModel(index) | MacroLibraryAction::RequestManualModelSave(index)
                | MacroLibraryAction::RequestManualModelColumnsRemap(index) => {
                    let definition = definitions.get(index).ok_or("정의 목록에서 기록을 다시 선택하세요.")?;
                    let store = store.ok_or("업무 기록 저장소를 찾을 수 없습니다.")?;
                    self.start_manual_macro_model(hwnd, directory, workspace, revision, store, definition,
                        matches!(action, MacroLibraryAction::RequestManualModelSave(_)),
                        matches!(action, MacroLibraryAction::RequestManualModelColumnsRemap(_)));
                    Ok(None)
                }
                MacroLibraryAction::ExportManual(index) => {
                    let definition = definitions.get(index).ok_or("정의 목록에서 기록을 다시 선택하세요.")?;
                    let store = store.as_ref().ok_or("업무 기록 저장소를 찾을 수 없습니다.")?;
                    let recipe = store.load_recording(workspace, definition.name())?.ok_or("선택한 이름에 저장된 기록이 없습니다.")?;
                    let Some(target) = file_dialog::manual_macro_exchange_path(hwnd, true).map_err(|error| error.to_string())? else { return Ok(None) };
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    store.export_manual_recording(workspace, definition.name(), &recipe, &target)?;
                    Ok(Some("반복 작업 기록을 새 JSON 파일에 내보냈습니다."))
                }
                MacroLibraryAction::ImportManual => {
                    use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_OKCANCEL};
                    let Some(source) = file_dialog::manual_macro_exchange_path(hwnd, false).map_err(|error| error.to_string())? else { return Ok(None) };
                    let approved = crate::workspace_session::WorkspaceSession::preview_manual_macro_import(&source, workspace)?;
                    let definition = definitions.iter().find(|definition| definition.name() == approved.name())
                        .ok_or("같은 이름의 업무 정의를 찾을 수 없습니다. 목록을 다시 여세요.")?;
                    let body: Vec<_> = format!("업무: {}\n기록 이름: {}\n명령: {}\n\n같은 이름의 업무 정의에 기록을 추가할까요?",
                        workspace_name, approved.name(), approved.label()).encode_utf16().chain([0]).collect();
                    if unsafe { MessageBoxW(Some(hwnd), PCWSTR(body.as_ptr()), w!("반복 작업 기록 가져오기 확인"),
                        MB_OKCANCEL | MB_DEFBUTTON2) } != IDOK {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let store = store.ok_or("선택한 업무 기록 저장소를 찾을 수 없습니다.")?;
                    let _workspace = workspaces.guard_workspace_activation(workspace.get(), revision)?;
                    store.import_manual_recording_for_reviewed_definition(&source, workspace, &approved, definition)?;
                    Ok(Some("이 업무에 반복 작업 기록을 가져왔습니다."))
                }
                MacroLibraryAction::ReplayLegacyBody => {
                    use jueony_editor_native::macro_store::legacy_body_exchange::LegacyBodyReplay;
                    let Some(source) = file_dialog::legacy_body_exchange_path(hwnd).map_err(|error| error.to_string())?
                        else { return Ok(None) };
                    let same_document = || !self.tsf_is_composing()
                        && library_document == (self.active_document_tab(), self.preview.borrow().document_version());
                    let replay = LegacyBodyReplay::read(&source)?;
                    if let Some(draft) = replay.new_document_draft() {
                        if !same_document() || library_document.0.is_none() {
                            return Err("검토할 현재 문서 탭을 다시 선택하세요.".into());
                        }
                        let paragraphs = if draft.has_variables() {
                            let Some(paragraphs) = crate::macro_dialog::read_legacy_draft_values(hwnd, draft)? else { return Ok(None) };
                            current_macro_workspace(&mut workspaces, workspace, revision)?;
                            if !same_document() {
                                return Err("변수를 입력하는 동안 현재 탭이 변경되었습니다. 다시 실행하세요.".into());
                            }
                            drop(replay.hold_source(&source)?);
                            paragraphs
                        } else {
                            draft.resolve_input("")?
                        };
                        if !crate::model_dialog::confirm_legacy_new_document(hwnd, replay.origin(), &workspace_name, &paragraphs)? {
                            return Ok(None);
                        }
                        current_macro_workspace(&mut workspaces, workspace, revision)?;
                        if !same_document() {
                            return Err("검토하는 동안 현재 탭이 변경되었습니다. 다시 실행하세요.".into());
                        }
                        let _source = replay.hold_source(&source)?;
                        let published = self.publish_legacy_body_draft(hwnd, &paragraphs)?;
                        return Ok(published.then_some("레거시 기록으로 제목 없는 새 문서를 열었습니다."));
                    }
                    let can_replay = || same_document() && self.active_document_allows_cell_edit();
                    if !can_replay() {
                        return Err("편집 가능한 대상 문서를 다시 선택하세요.".into());
                    }
                    let (proposal, paragraph, before, after, document) = {
                        let preview = self.preview.borrow();
                        let (proposal, paragraph, before, after) = preview.review_legacy_body_replay(&replay)?;
                        let document = preview.file_path().map(|path| path.display().to_string())
                            .unwrap_or_else(|| "저장하지 않은 문서".into());
                        (proposal, paragraph, before, after, document)
                    };
                    if !crate::model_dialog::confirm_legacy_body_replay(
                        hwnd, replay.origin(), (&workspace_name, &document), paragraph, &before, &after,
                    )? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if !can_replay() {
                        return Err("검토한 대상 문서가 변경되었습니다. 다시 실행하세요.".into());
                    }
                    let _source = replay.hold_source(&source)?;
                    self.preview.borrow_mut().apply_legacy_body_replay(proposal)
                        .map_err(|_| "검토한 문단이 변경되었거나 편집할 수 없습니다.")?;
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some("현재 문서에서 레거시 본문 기록을 재생했습니다."))
                }
                MacroLibraryAction::ExportFinalTwoLine(index) => {
                    let (name, recipe) = recordings.get(index).ok_or("내보낼 두 줄 기록을 다시 선택하세요.")?;
                    let Some(target) = file_dialog::final_two_line_exchange_path(hwnd, true).map_err(|error| error.to_string())? else { return Ok(None) };
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let store = store.as_ref().ok_or("이 업무의 기록 저장소를 찾을 수 없습니다.")?;
                    store.export_final_two_line_recording(workspace, name, recipe, &target)?;
                    Ok(Some("선택한 두 줄 기록을 새 JSON 파일에 내보냈습니다."))
                }
                MacroLibraryAction::ImportFinalTwoLine => {
                    use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_OKCANCEL};
                    let Some(source) = file_dialog::final_two_line_exchange_path(hwnd, false).map_err(|error| error.to_string())? else { return Ok(None) };
                    let approved = crate::workspace_session::WorkspaceSession::preview_final_two_line_import(&source, workspace)?;
                    let format = match approved.recipe().format {
                        jueony_editor_native::macro_store::final_two_line::FinalTwoLineFormat::Hwp => "HWP",
                        jueony_editor_native::macro_store::final_two_line::FinalTwoLineFormat::Hwpx => "HWPX",
                    };
                    let body: Vec<_> = format!("업무: {}\n기록 이름: {}\n형식: {format}\n\n이 업무에 두 줄 기록을 추가할까요?",
                        workspace_name, approved.name()).encode_utf16().chain([0]).collect();
                    if unsafe { MessageBoxW(Some(hwnd), PCWSTR(body.as_ptr()), w!("두 줄 기록 가져오기 확인"),
                        MB_OKCANCEL | MB_DEFBUTTON2) } != IDOK {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    crate::workspace_session::WorkspaceSession::macro_store(&location)?.import_final_two_line_recording(&source, workspace, &approved)?;
                    Ok(Some("이 업무에 두 줄 기록을 가져왔습니다."))
                }
                MacroLibraryAction::RecordFinalTwoLine | MacroLibraryAction::RunFinalTwoLine(_) => {
                    use jueony_editor_native::final_two_line_approval::FinalTwoLineTarget;
                    let (version, caret) = self.preview.borrow().body_insertion()
                        .map_err(|_| "마지막 일반 본문 문단의 끝에 캐럿을 놓으세요.")?;
                    let target = FinalTwoLineTarget { workspace, version, caret };
                    let recorded = match action {
                        MacroLibraryAction::RunFinalTwoLine(index) =>
                            Some(recordings.get(index).ok_or("실행할 두 줄 기록을 다시 선택하세요.")?),
                        _ => None,
                    };
                    let input = if let Some((name, recipe)) = recorded {
                        crate::macro_dialog::FinalTwoLineInput { name: name.clone(), lines: recipe.lines.clone() }
                    } else {
                        let Some(input) = crate::macro_dialog::read_final_two_line_input(hwnd)? else { return Ok(None) };
                        input
                    };
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let (review, before, path) = {
                        let preview = self.preview.borrow();
                        let path = preview.file_path().ok_or("HWP 또는 HWPX 파일을 먼저 여세요.")?.display().to_string();
                        let (review, before) = preview.preview_final_two_line_macro(
                            target, input.lines.each_ref().map(String::as_str),
                        ).map_err(|_| "같은 형식으로 재열 수 있는 마지막 일반 본문 문단의 끝을 선택하세요.")?;
                        if let Some((_, recipe)) = recorded {
                            review.verify_recording(recipe)
                                .map_err(|_| "기록과 같은 파일 형식·본문·서식을 확인하세요.")?;
                        }
                        (review, before, path)
                    };
                    let context = format!("업무: {workspace_name}\n기록: {}\n파일: {path}\n구역 {} · 문단 {}",
                        input.name, caret.paragraph.section + 1, caret.paragraph.index + 1);
                    let after = format!("{context}\n\n{before}{}\n{}", input.lines[0], input.lines[1]);
                    if !crate::model_dialog::confirm_final_two_line_macro(hwnd, &format!("{context}\n\n{before}"), &after)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let store = crate::workspace_session::WorkspaceSession::macro_store(&location)?;
                    self.preview.borrow_mut().apply_final_two_line_macro(
                        workspace, review.approve(), &store, &input.name, input.lines[1].len(),
                        recorded.map(|(_, recipe)| recipe),
                    ).map_err(|_| "승인한 업무·대상·원본 파일이 바뀌었거나 편집할 수 없습니다.")??;
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if recorded.is_some() { "저장된 두 줄 기록을 실행했습니다." }
                        else { "두 줄을 삽입하고 업무에 기록했습니다." }))
                }
                MacroLibraryAction::ImportDefinition => {
                    use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_OKCANCEL};
                    let Some(source) = file_dialog::open_macro_export(hwnd).map_err(|error| error.to_string())?
                        else { return Ok(None) };
                    let preview = crate::workspace_session::WorkspaceSession::preview_macro_definition_export(&source, workspace)?;
                    let count = preview.names().count();
                    let mut summary = format!("업무: {workspace_name}\n가져올 정의: {count}개");
                    for name in preview.names().take(8) {
                        summary.push_str("\n");
                        summary.extend(name.chars().take(60));
                    }
                    summary.push_str("\n\n기존 정의 파일이 없는 경우에만 가져옵니다.");
                    let summary: Vec<_> = summary.encode_utf16().chain([0]).collect();
                    let choice = unsafe { MessageBoxW(Some(hwnd), PCWSTR(summary.as_ptr()),
                        w!("이전 반복 치환 정의 미리 보기"), MB_OKCANCEL | MB_DEFBUTTON2) };
                    if choice.0 == 0 {
                        return Err(Error::from_thread().into());
                    }
                    if choice != IDOK {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    crate::workspace_session::WorkspaceSession::macro_store(&location)?.import_definition_export(&source, workspace, &preview)?;
                    Ok(Some("이 업무의 이전 반복 치환 정의를 가져왔습니다."))
                }
                MacroLibraryAction::NewDefinition => {
                    let Some(definition) = read_macro_definition(hwnd)? else { return Ok(None) };
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let store = crate::workspace_session::WorkspaceSession::macro_store(&location)?;
                    store.save(workspace, &definition.name, &definition.needle, &definition.replacement)?;
                    Ok(Some("이 업무의 반복 치환 정의를 저장했습니다."))
                }
                MacroLibraryAction::Run(index) => {
                    let definition = definitions.get(index).ok_or("실행할 치환 정의를 다시 선택하세요.")?;
                    let input = read_template_recipe(hwnd, Some((definition.needle_template(), definition.replacement_template())))?;
                    let Some(input) = input else { return Ok(None) };
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    self.apply_reviewed_macro(hwnd, input);
                    Ok(None)
                }
                MacroLibraryAction::RecordBody(index) | MacroLibraryAction::RecordBodyLine(index) | MacroLibraryAction::RunBody(index) => {
                    let definition = definitions.get(index).ok_or("사용할 치환 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = !matches!(action, MacroLibraryAction::RunBody(_));
                    let proposal = if matches!(action, MacroLibraryAction::RecordBodyLine(_)) {
                        let captured = self.preview.borrow().capture_body_line_recording()
                            .map_err(|_| "일반 본문 문단에 선택 없이 캐럿을 놓으세요.")?;
                        let Some(text) = crate::story_dialog::edit_single_line(
                            hwnd, "본문 한 줄 입력 기록", "기록할 글을 입력하거나 붙여넣으세요.", "",
                        )? else { return Ok(None) };
                        self.preview.borrow().preview_body_line_recording(captured, &text)
                    } else if record {
                        let Some(input) = read_template_recipe(hwnd, Some((definition.needle_template(), definition.replacement_template())))?
                            else { return Ok(None) };
                        self.preview.borrow().preview_body_recording(Some((&input.recipe, &input.variables)), None)
                    } else {
                        let recording = store.load_recording(workspace, definition.name())?
                            .ok_or("이 정의에 저장된 본문 선택 기록이 없습니다.")?;
                        self.preview.borrow().preview_body_recording(None, Some(&recording))
                    }.map_err(|_| "기록과 일치하는 일반 본문 캐럿 또는 한 문단의 선택을 확인하세요.")?;
                    let (before, after) = self.preview.borrow().body_recording_review(&proposal)
                        .map_err(|_| "대상 문단을 읽을 수 없습니다.")?;
                    if !crate::model_dialog::confirm_body_selection_macro(hwnd, &before, &after)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let recording = self.preview.borrow_mut().apply_body_recording(proposal.approve())
                        .map_err(|_| "선택 또는 문서가 바뀌었거나 편집할 수 없습니다.")?;
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    if record && store.save_recording_for_reviewed_definition(definition, &recording).is_err() {
                        return Ok(Some("본문을 바꿨지만 업무에 기록을 저장하지 못했습니다."));
                    }
                    Ok(Some(if record { "본문을 바꾸고 업무에 기록했습니다." } else { "본문 선택 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RunCell(index) => {
                    let definition = definitions.get(index).ok_or("실행할 치환 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 치환 정의 저장소를 찾을 수 없습니다.")?;
                    let expected = store.load_recording(workspace, definition.name())?;
                    let tab = self.active_document_tab();
                    let input = read_template_recipe(hwnd, Some((definition.needle_template(), definition.replacement_template())))?;
                    let Some(input) = input else { return Ok(None) };
                    let proposal = self.preview.borrow().preview_cell_macro(&input.recipe, &input.variables)
                        .map_err(|error| match error {
                            jueony_editor_native::macro_replay::ReplayError::MissingMatch =>
                                "찾을 문구가 셀 문단 전체와 일치하고 바꿀 내용이 달라야 합니다.",
                            _ => "선택한 표 셀의 문구와 위치를 확인하세요.",
                        })?;
                    let review = proposal.review();
                    if !confirm_cell_macro_edit(hwnd, &review.before, &review.after)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || !self.tsf.try_borrow().is_ok_and(|slot|
                        slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready()))
                        || window_tabs::document_protection(&self.tab_protection_store(), self.preview.borrow().file_path())
                            != document_tab_session::TabProtection::Unprotected
                    {
                        return Ok(Some("문서 탭, 보호 또는 입력 상태가 바뀌어 적용하지 않았습니다."));
                    }
                    let result = self.preview.borrow_mut().record_cell_macro(proposal.approve(), |recording| {
                        store.save_reviewed_recording(definition, expected.as_ref(), recording)
                    }).map_err(|_| "승인한 셀 변경을 적용하지 못했습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록 저장 실패로 셀 변경을 되돌렸습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some("셀을 변경하고 업무에 기록했습니다."))
                }
                MacroLibraryAction::RunRecordedCell(index) => {
                    let definition = definitions.get(index).ok_or("실행할 치환 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let recording = store.load_recording(workspace, definition.name())?
                        .ok_or("이 정의에 저장된 셀 기록이 없습니다.")?;
                    let proposal = self.preview.borrow().preview_recorded_cell(&recording)
                        .map_err(|_| "기록과 같은 표 셀 문단, 원문 및 표 배치를 확인하세요.")?;
                    let review = proposal.review();
                    if !confirm_cell_macro_edit(hwnd, &review.before, &review.after)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    self.preview.borrow_mut().apply_cell_macro(proposal.approve())
                        .map_err(|_| "승인한 셀 변경을 적용하지 못했습니다.")?;
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some("저장된 셀 기록을 실행했습니다."))
                }
                MacroLibraryAction::RecordCenter(index, _) | MacroLibraryAction::RunCenter(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordCenter(..));
                    let recipe = if let MacroLibraryAction::RecordCenter(_, target) = action {
                        self.preview.borrow().capture_center_paragraph(target)
                            .map_err(|_| "정렬할 일반 본문 문단에 캐럿을 놓고 다른 정렬을 선택하세요.")?
                    } else {
                        store.load_recording(workspace, definition.name())?
                            .ok_or("이 정의에 저장된 문단 정렬 기록이 없습니다.")?
                    };
                    let proposal = self.preview.borrow().preview_center_paragraph(&recipe)
                        .map_err(|_| "기록과 같은 본문 문단·원문·기존 정렬을 확인하세요.")?;
                    let (paragraph, text, old) = proposal.review();
                    let alignment_name = |alignment| match alignment {
                        ParagraphAlignment::Justify => "양쪽",
                        ParagraphAlignment::Left => "왼쪽",
                        ParagraphAlignment::Right => "오른쪽",
                        ParagraphAlignment::Center => "가운데",
                        ParagraphAlignment::Distribute => "배분",
                        ParagraphAlignment::Split => "나눔",
                    };
                    let location = format!("구역 {} · 문단 {}", paragraph.section.saturating_add(1), paragraph.index.saturating_add(1));
                    if !crate::model_dialog::confirm_center_paragraph(hwnd,
                        &format!("{location} · {} 정렬\n{text}", alignment_name(old)), &format!("{location} · {} 정렬\n{text}", alignment_name(proposal.target())))?
                    {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if record {
                        store.save_recording_for_reviewed_definition(definition, &recipe)?;
                        return Ok(Some("문단 정렬 기록을 저장했습니다. 목록에서 실행할 수 있습니다."));
                    }
                    self.preview.borrow_mut().apply_center_paragraph(proposal.approve())
                        .map_err(|_| "문서 또는 문단이 바뀌었거나 정렬을 적용할 수 없습니다.")?;
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some("문단 정렬 기록을 실행했습니다."))
                }
                MacroLibraryAction::SaveBlankTable(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let captured = self.preview.borrow().body_insertion()
                        .map_err(|_| "빈 본문 문단에 캐럿을 놓으세요.")?;
                    let Some(options) = insert_table_options(hwnd)? else { return Ok(None) };
                    let recipe = self.preview.borrow().blank_table_recipe(captured, options.dimensions, options.width)
                        .map_err(|_| "빈 본문 문단과 표 크기를 확인하세요.")?;
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    store.save_recording_for_reviewed_definition(definition, &recipe)?;
                    Ok(Some("빈 표 레시피를 저장했습니다. 목록에서 실행할 수 있습니다."))
                }
                MacroLibraryAction::RunBlankTable(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let recipe = store.load_recording(workspace, definition.name())?
                        .ok_or("이 정의에 저장된 빈 표 레시피가 없습니다.")?;
                    let proposal = self.preview.borrow().preview_blank_table_recipe(&recipe)
                        .map_err(|_| "레시피의 빈 본문 문단과 표 크기를 확인하세요.")?;
                    let (paragraph, rows, columns, width) = proposal.review();
                    let width = width.map_or_else(|| "자동".into(), |width| format!("{} HWPUNIT", width.0));
                    let detail = format!("구역 {} · 문단 {}\n{}행 × {}열 · 너비 {width}",
                        paragraph.section.saturating_add(1), paragraph.index.saturating_add(1), rows, columns);
                    if !crate::model_dialog::confirm_blank_table_recipe(hwnd, &detail)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    self.preview.borrow_mut().apply_blank_table_recipe(proposal.approve())
                        .map_err(|_| "선택 또는 문서가 바뀌었거나 이 위치에는 표를 만들 수 없습니다.")?;
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some("빈 표를 만들었습니다."))
                }
                MacroLibraryAction::RecordParagraphStyle(index) | MacroLibraryAction::RunParagraphStyle(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordParagraphStyle(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    if record && saved.is_some() {
                        return Ok(Some("이 이름에 이미 업무 기록이 있습니다. 다른 정의를 선택하세요."));
                    }
                    if !record && saved.is_none() {
                        return Ok(Some("이 정의에 저장된 문단 스타일 기록이 없습니다."));
                    }
                    let tab = self.active_document_tab();
                    let (target, format, text, proposal) = {
                        let preview = self.preview.borrow();
                        let target = preview.body_insertion().map_err(|_| "본문 문단에 커서를 두세요.")?;
                        let snapshot = preview.text_snapshot().ok()
                            .filter(|snapshot| snapshot.version == target.0
                                && snapshot.paragraph == jueony_editor_native::DocumentSourceLocation::Body(target.1.paragraph))
                            .ok_or("대상 문단을 읽을 수 없습니다.")?;
                        let proposal = preview.preview_paragraph_style_macro(target, saved.as_ref())
                            .map_err(|_| "기록과 일치하는 문단과 현재 스타일을 확인하세요.")?;
                        (target, preview.preferred_format(), snapshot.text.chars().take(240).collect::<String>(), proposal)
                    };
                    let [before, after] = proposal.review();
                    let paragraph = target.1.paragraph;
                    let describe = |(id, name): (u8, &str)| format!(
                        "구역 {} · 문단 {}
스타일 {name} (ID {id})
{text}",
                        paragraph.section + 1, paragraph.index + 1,
                    );
                    if !crate::model_dialog::confirm_paragraph_style_macro(hwnd, &describe(before), &describe(after))? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                    {
                        return Ok(Some("문서 탭, 형식 또는 업무 기록이 바뀌었습니다. 다시 검토하세요."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    let result = self.preview.borrow_mut().apply_paragraph_style_macro(target, proposal.approve(), publish)
                        .map_err(|_| "대상 문단 또는 스타일이 변경됐거나 적용할 수 없습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 문단 스타일 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "본문 스타일을 적용하고 업무에 기록했습니다." } else { "문단 스타일 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RecordRectangleAxis(index) | MacroLibraryAction::RunRectangleAxis(index) => {
                    use jueony_editor_native::{PageLength, RectangleAxis};
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordRectangleAxis(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    if record && saved.is_some() {
                        return Ok(Some("이 이름에 이미 업무 기록이 있습니다. 다른 정의를 선택하세요."));
                    }
                    let tab = self.active_document_tab();
                    let (rectangle, selection, source, format) = {
                        let preview = self.preview.borrow();
                        let rectangle = self.visible_selected_rectangle(hwnd, &preview)
                            .ok_or("화면에 보이는 본문 사각형을 먼저 선택하세요.")?;
                        let selection = preview.rectangle_selection(rectangle)
                            .map_err(|_| "편집할 수 있는 직접 사각형을 선택하세요.")?;
                        let source = preview.view_source().map_err(|_| "원본 HWP 또는 HWPX 파일을 다시 여세요.")?;
                        (rectangle, selection, source, preview.preferred_format())
                    };

                    let request = if record {
                        let (width, height) = selection.size();
                        let initial = format!("{}, {}", width.0, height.0);
                        let Some(input) = crate::story_dialog::edit_single_line(
                            hwnd, "사각형 크기 기록", "너비, 높이 (HWPUNIT)", &initial,
                        )? else { return Ok(None) };
                        let (new_width, new_height) = input.split_once(',').and_then(|(width, height)| {
                            Some((width.trim().parse::<u32>().ok()?, height.trim().parse::<u32>().ok()?))
                        }).ok_or("너비와 높이를 쉼표로 구분한 정수로 입력하세요.")?;
                        if (new_width, new_height) == (width.0, height.0) { return Ok(None); }
                        Ok((PageLength(new_width), PageLength(new_height)))
                    } else {
                        Err(saved.as_ref().ok_or("이 정의에 저장된 사각형 크기 기록이 없습니다.")?)
                    };
                    use crate::preview::RectangleMacroProposal;
                    let proposal = self.preview.borrow().preview_rectangle_macro(selection, request)
                        .map_err(|_| "기록과 같은 형식·원본 내용·사각형 및 축 크기를 확인하세요.")?;
                    let context = format!("업무: {workspace_name}\n기록 이름: {}\n파일: {}", definition.name(), source.0.display());
                    let (before, after, both) = match &proposal {
                        RectangleMacroProposal::Axis(proposal) => {
                            let (axis, before, after) = proposal.review();
                            let axis = match axis { RectangleAxis::Width => "너비", RectangleAxis::Height => "높이" };
                            let describe = |extent: PageLength| format!("{context}\n{axis} {} HWPUNIT", extent.0);
                            (describe(before), describe(after), false)
                        }
                        RectangleMacroProposal::Size(proposal) => {
                            let (before, after) = proposal.review();
                            let describe = |(width, height): (PageLength, PageLength)| {
                                format!("{context}\n너비 {}, 높이 {} HWPUNIT", width.0, height.0)
                            };
                            (describe(before), describe(after), true)
                        }
                    };
                    if !crate::model_dialog::confirm_rectangle_macro(hwnd, &before, &after, both)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    {
                        let preview = self.preview.borrow();
                        if tab != self.active_document_tab() || format != preview.preferred_format()
                            || self.visible_selected_rectangle(hwnd, &preview) != Some(rectangle)
                            || preview.view_source().ok().as_ref() != Some(&source)
                            || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        {
                            return Ok(Some("문서 탭, 원본 파일, 선택 또는 업무 기록이 바뀌었습니다. 다시 검토하세요."));
                        }
                    }
                    if both && (!self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                        !session.lock_is_active() && session.document_change_ready()))
                        || window_tabs::document_protection(&self.tab_protection_store(), Some(source.0.as_path()))
                            != document_tab_session::TabProtection::Unprotected)
                    {
                        return Ok(Some("문서 보호 또는 입력 상태가 바뀌어 적용하지 않았습니다."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    let result = self.preview.borrow_mut().apply_rectangle_macro(selection, proposal, publish)
                        .map_err(|_| "선택한 사각형이 바뀌었거나 크기를 적용할 수 없습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 사각형 크기 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(match (both, record) {
                        (true, true) => "사각형의 두 축을 바꾸고 업무에 기록했습니다.",
                        (true, false) => "사각형 두 축 기록을 실행했습니다.",
                        (false, true) => "사각형의 한 축을 바꾸고 업무에 기록했습니다.",
                        (false, false) => "사각형 한 축 기록을 실행했습니다.",
                    }))
                }
                MacroLibraryAction::RecordPngResize(index) | MacroLibraryAction::RunPngResize(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordPngResize(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    if record && saved.is_some() {
                        return Ok(Some("이 이름에 이미 업무 기록이 있습니다. 다른 정의를 선택하세요."));
                    }
                    let tab = self.active_document_tab();
                    let (capture, format) = {
                        let preview = self.preview.borrow();
                        (preview.picture_resize_for_edit().map_err(|_| "크기를 바꿀 본문 PNG를 선택하세요.")?, preview.preferred_format())
                    };
                    let size = if record {
                        let initial = format!("{}, {}", capture.size.0.0, capture.size.1.0);
                        let Some(input) = crate::story_dialog::edit_single_line(
                            hwnd, "PNG 크기 기록", "너비, 높이 (HWPUNIT, 1/7200인치)", &initial,
                        )? else { return Ok(None) };
                        let (width, height) = input.split_once(',').and_then(|(width, height)| {
                            Some((width.trim().parse::<u32>().ok()?, height.trim().parse::<u32>().ok()?))
                        }).ok_or("너비와 높이를 쉼표로 구분해 양의 정수로 입력하세요.")?;
                        Ok((jueony_editor_native::PageLength(width), jueony_editor_native::PageLength(height)))
                    } else {
                        Err(saved.as_ref().ok_or("이 정의에 저장된 PNG 크기 기록이 없습니다.")?)
                    };
                    let proposal = self.preview.borrow().preview_png_resize_macro(capture, size)
                        .map_err(|_| "한 쪽의 단일 PNG와 기존 그림 크기 및 새 크기를 확인하세요.")?;
                    let [before, after] = proposal.review();
                    let describe = |(width, height): (jueony_editor_native::PageLength, jueony_editor_native::PageLength)| {
                        format!("너비 {} × 높이 {} HWPUNIT", width.0, height.0)
                    };
                    if !crate::model_dialog::confirm_png_resize_macro(hwnd, &describe(before), &describe(after))? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                    {
                        return Ok(Some("문서 탭, 형식 또는 업무 기록이 바뀌었습니다. 다시 검토하세요."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    let result = self.preview.borrow_mut().apply_png_resize_macro(capture, proposal.approve(), publish)
                        .map_err(|_| "선택한 PNG가 바뀌었거나 크기를 적용할 수 없습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 PNG 크기 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "PNG 크기를 바꾸고 업무에 기록했습니다." } else { "PNG 크기 기록을 실행했습니다." }))
                }
                MacroLibraryAction::PngPlacementRecording(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let saved = store.load_recording(workspace, definition.name())?;
                    if !self.active_document_allows_cell_edit() {
                        return Ok(Some("현재 문서의 편집 잠금을 확인하세요."));
                    }
                    let epoch = self.manual_model_tab_epoch.get();
                    let (capture, format, proposal) = {
                        let preview = self.preview.borrow();
                        let capture = preview.picture_placement_for_edit().ok_or("글자처럼 배치할 본문의 떠 있는 PNG를 선택하세요.")?;
                        let proposal = preview.preview_png_placement_macro(capture, saved.as_ref())
                            .map_err(|_| "기록과 같은 위치의 한 쪽 PNG와 변경 후 배치를 확인하세요.")?;
                        (capture, preview.preferred_format(), proposal)
                    };
                    let (before, mut after) = proposal.review();
                    if saved.is_none() { after.push_str(&format!("\r\n\r\n업무 기록 저장 이름: {}", definition.name())); }
                    if !crate::model_dialog::confirm_png_placement_macro(hwnd, &before, &after)? { return Ok(None); }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if self.manual_model_tab_epoch.get() != epoch || !self.active_document_allows_cell_edit()
                        || self.preview.borrow().preferred_format() != format
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                            !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("문서 탭, 형식 또는 업무 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
                    }
                    let publish = saved.is_none().then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    let result = self.preview.borrow_mut().apply_png_placement_macro(capture, proposal.approve(), publish)
                        .map_err(|_| "선택한 PNG나 원본이 바뀌었거나 배치를 적용할 수 없습니다.")?;
                    if result.is_err() { return Ok(Some("업무 기록을 저장하지 못해 PNG 배치 변경을 취소했습니다.")); }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if saved.is_none() { "PNG를 글자처럼 배치하고 업무에 기록했습니다." } else { "PNG 배치 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RecordSimpleRow(index) | MacroLibraryAction::RunSimpleRow(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordSimpleRow(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    match (record, saved.is_some()) {
                        (true, true) => return Ok(Some("이 이름에 이미 업무 기록이 있습니다.")),
                        (false, false) => return Ok(Some("저장된 빈 행 삽입 기록이 없습니다.")),
                        _ => {}
                    }
                    let (version, cell) = self.preview.borrow().current_table_row_break_macro()
                        .map_err(|_| "한 쪽의 단순 본문 표에서 셀을 선택하세요.")?;
                    let tab = self.active_document_tab();
                    let format = self.preview.borrow().preferred_format();
                    let review = self.preview.borrow().review_simple_row_macro(version, cell, saved.as_ref())
                        .map_err(|_| "기록과 같은 단순 표와 삽입 위치를 확인하세요.")?;
                    let (table, row, dimensions) = review.review();
                    let target = format!("업무: {}\n기록: {}\n구역 {} · 문단 {} · 표 {}",
                        workspace_name, definition.name(), table.anchor.section + 1, table.anchor.index + 1, table.control + 1);
                    let before = format!("{target}\n{}행 × {}열", dimensions.rows - 1, dimensions.columns);
                    let after = format!("{target}\n{}행 위치에 빈 행 삽입 · {}행 × {}열", u32::from(row) + 1, dimensions.rows, dimensions.columns);
                    if !crate::model_dialog::confirm_simple_row_macro(hwnd, &before, &after)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                    {
                        return Ok(Some("문서 탭 또는 업무 기록이 바뀌었습니다. 다시 검토하세요."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    self.preview.borrow_mut().apply_simple_row_macro(version, cell, review.approve(), publish)
                        .map_err(|_| "선택한 표가 바뀌었거나 빈 행을 삽입할 수 없습니다.")??;
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "빈 행을 삽입하고 업무에 기록했습니다." } else { "빈 행 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RecordSimpleColumn(index) | MacroLibraryAction::RecordLeftColumn(index) | MacroLibraryAction::RunSimpleColumn(index)
                    | MacroLibraryAction::RecordEmptyColumnDelete(index) | MacroLibraryAction::RunEmptyColumnDelete(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordSimpleColumn(_) | MacroLibraryAction::RecordLeftColumn(_) | MacroLibraryAction::RecordEmptyColumnDelete(_));
                    let delete = matches!(action, MacroLibraryAction::RecordEmptyColumnDelete(_) | MacroLibraryAction::RunEmptyColumnDelete(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    match (record, saved.is_some()) {
                        (true, true) => return Ok(Some("이 이름에 이미 업무 기록이 있습니다.")),
                        (false, false) => return Ok(Some("저장된 빈 열 삽입 기록이 없습니다.")),
                        _ => {}
                    }
                    let (version, cell) = self.preview.borrow().current_table_row_break_macro()
                        .map_err(|_| "한 쪽의 단순 본문 표에서 셀을 선택하세요.")?;
                    let tab = self.active_document_tab();
                    let format = self.preview.borrow().preferred_format();
                    let left = matches!(action, MacroLibraryAction::RecordLeftColumn(_))
                        || matches!(action, MacroLibraryAction::RunSimpleColumn(_))
                            && saved.as_ref().is_some_and(|recipe| recipe.is_left_table_column_recording());
                    let review = self.preview.borrow().review_simple_column_macro(version, cell, saved.as_ref(), delete, left)
                        .map_err(|_| "기록과 같은 단순 표와 삽입 위치를 확인하세요.")?;
                    let (source, column, dimensions) = review.review();
                    let table = source.table;
                    let target = format!("업무: {}\n기록: {}\n구역 {} · 문단 {} · 표 {} · {}행 {}열",
                        workspace_name, definition.name(), table.anchor.section + 1, table.anchor.index + 1, table.control + 1, u32::from(source.row) + 1, u32::from(source.column) + 1);
                    let before = format!("{target}\n{}행 × {}열", dimensions.rows, if delete { dimensions.columns + 1 } else { dimensions.columns - 1 });
                    let edit = if delete { "삭제" } else if left { "왼쪽 삽입" } else { "오른쪽 삽입" };
                    let after = format!("{target}\n{}열 위치에 빈 열 {edit} · {}행 × {}열", u32::from(column) + 1, dimensions.rows, dimensions.columns);
                    if !crate::model_dialog::confirm_simple_column_macro(hwnd, &before, &after)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                    {
                        return Ok(Some("문서 탭 또는 업무 기록이 바뀌었습니다. 다시 검토하세요."));
                    }
                    if !self.tsf.try_borrow().is_ok_and(|slot| {
                        slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready())
                    }) {
                        return Ok(Some("한글 입력이 반영된 뒤 빈 열을 다시 검토하세요."));
                    }
                    if left && window_tabs::document_protection(&self.tab_protection_store(), self.preview.borrow().file_path())
                        != document_tab_session::TabProtection::Unprotected
                    {
                        return Ok(Some("문서 보호 상태가 바뀌어 적용하지 않았습니다."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    self.preview.borrow_mut().apply_simple_column_macro(version, cell, review.approve(), delete, publish)
                        .map_err(|_| "선택한 표가 바뀌었거나 빈 열 편집을 완료할 수 없습니다.")??;
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "빈 열 편집을 업무에 기록했습니다." } else { "빈 열 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RecordEmptyRowDelete(index) | MacroLibraryAction::RunEmptyRowDelete(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordEmptyRowDelete(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    match (record, saved.is_some()) {
                        (true, true) => return Ok(Some("이 이름에 이미 업무 기록이 있습니다.")),
                        (false, false) => return Ok(Some("저장된 빈 행 삭제 기록이 없습니다.")),
                        _ => {}
                    }
                    let (version, cell) = self.preview.borrow().current_table_row_break_macro()
                        .map_err(|_| "한 쪽의 단순 본문 표에서 셀을 선택하세요.")?;
                    let tab = self.active_document_tab();
                    let format = self.preview.borrow().preferred_format();
                    let review = self.preview.borrow().review_empty_row_delete_macro(version, cell, saved.as_ref())
                        .map_err(|_| "기록과 같은 단순 표의 빈 행을 선택하세요.")?;
                    let (source, dimensions) = review.review();
                    let table = source.table;
                    let target = format!("업무: {}\n기록: {}\n구역 {} · 문단 {} · 표 {} · {}행 {}열",
                        workspace_name, definition.name(), table.anchor.section + 1, table.anchor.index + 1, table.control + 1, u32::from(source.row) + 1, u32::from(source.column) + 1);
                    let before = format!("{target}\n{}행 × {}열", dimensions.rows + 1, dimensions.columns);
                    let after = format!("{target}\n{}행 위치에 빈 행 삭제 · {}행 × {}열", u32::from(source.row) + 1, dimensions.rows, dimensions.columns);
                    if !crate::model_dialog::confirm_empty_row_delete_macro(hwnd, &before, &after)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                    {
                        return Ok(Some("문서 탭 또는 업무 기록이 바뀌었습니다. 다시 검토하세요."));
                    }
                    if !self.tsf.try_borrow().is_ok_and(|slot| {
                        slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready())
                    }) {
                        return Ok(Some("한글 입력이 반영된 뒤 빈 행을 다시 검토하세요."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    self.preview.borrow_mut().apply_empty_row_delete_macro(version, cell, review.approve(), publish)
                        .map_err(|_| "선택한 표가 바뀌었거나 빈 행 편집을 완료할 수 없습니다.")??;
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "빈 행 편집을 업무에 기록했습니다." } else { "빈 행 기록을 실행했습니다." }))
                }
                MacroLibraryAction::CellAlignmentRecording(index, alignment) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let saved = store.load_recording(workspace, definition.name())?;
                    let tab = self.active_document_tab().ok_or("활성 문서 탭을 확인하세요.")?;
                    if !self.active_document_allows_cell_edit() {
                        return Ok(Some("현재 문서의 편집 잠금을 확인하세요."));
                    }
                    let (target, review, comparison, proposal) =
                        self.preview.borrow().prepare_cell_alignment_recording(alignment, saved.as_ref())
                            .map_err(|_| "기록과 같은 2×2 표의 단일 셀을 선택하세요.")?;
                    let after = if saved.is_none() {
                        format!("{}\n\n업무 기록 저장 이름: {}", comparison.after, definition.name())
                    } else {
                        comparison.after
                    };
                    if !crate::model_dialog::confirm_cell_alignment_macro(hwnd, &comparison.before, &after, alignment)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if self.active_document_tab() != Some(tab) || !self.active_document_allows_cell_edit()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| {
                            slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready())
                        })
                    {
                        return Ok(Some("셀이나 업무 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
                    }
                    let publish = saved.is_none().then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    self.preview.borrow_mut().apply_cell_alignment_recording(target, review, proposal, publish)
                        .map_err(|_| "셀 정렬 기록을 적용하지 못했습니다.")?;
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some("승인한 셀 정렬을 적용했습니다."))
                }
                MacroLibraryAction::CellVerticalAlignmentRecording(index) => {
                    use jueony_editor_native::CellVerticalAlignment;
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let saved = store.load_recording(workspace, definition.name())?;
                    if !self.active_document_allows_cell_edit() {
                        return Ok(Some("현재 문서의 편집 잠금을 확인하세요."));
                    }
                    let epoch = self.manual_model_tab_epoch.get();
                    let (version, cell) = self.preview.borrow().current_table_row_break_macro()
                        .map_err(|_| "편집할 표의 셀 첫 문단에 커서를 두세요.")?;
                    let alignment = if saved.is_none() {
                        let Some(value) = crate::story_dialog::edit_single_line(
                            hwnd, "셀 세로 정렬 선택", "위, 가운데, 아래 중 하나", "가운데",
                        )? else { return Ok(None) };
                        Some(match value.trim() {
                            "위" => CellVerticalAlignment::Top,
                            "가운데" => CellVerticalAlignment::Center,
                            "아래" => CellVerticalAlignment::Bottom,
                            _ => return Ok(Some("셀 세로 정렬은 위, 가운데, 아래 중 하나를 입력하세요.")),
                        })
                    } else {
                        None
                    };
                    let proposal = self.preview.borrow().preview_cell_vertical_alignment_macro(version, cell, saved.as_ref(), alignment)
                        .map_err(|_| "기록과 같은 2×2 표의 셀 및 변경 전 세로 정렬을 확인하세요.")?;
                    let (before, after) = proposal.review();
                    let label = crate::comparison_text::vertical_alignment_label;
                    let location = format!("구역 {} · 문단 {} · 표 {} · 셀 {}행 {}열", cell.table.anchor.section + 1,
                        cell.table.anchor.index + 1, cell.table.control + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1);
                    let before = format!("{location}\n셀 세로 정렬 {}", label(before));
                    let mut after = format!("{location}\n셀 세로 정렬 {}", label(after));
                    if saved.is_none() {
                        after.push_str(&format!("\n\n업무 기록 저장 이름: {}", definition.name()));
                    }
                    if !crate::model_dialog::confirm_cell_vertical_alignment_macro(hwnd, &before, &after)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if self.manual_model_tab_epoch.get() != epoch || !self.active_document_allows_cell_edit()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                            !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("셀이나 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
                    }
                    let publish = saved.is_none().then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    let result = self.preview.borrow_mut().apply_cell_vertical_alignment_macro(version, cell, proposal, publish)
                        .map_err(|_| "선택한 셀이 변경됐거나 세로 정렬을 적용할 수 없습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 세로 정렬 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if saved.is_none() { "셀 세로 정렬을 바꾸고 업무에 기록했습니다." } else { "셀 세로 정렬 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RecipeExtension(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    self.run_recipe_extension(hwnd, &mut workspaces, workspace, revision, &store, definition)
                }
                MacroLibraryAction::CellBoldRecording(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let saved = store.load_recording(workspace, definition.name())?;
                    let tab = self.active_document_tab();
                    let (version, cell) = self.preview.borrow().current_table_row_break_macro()
                        .map_err(|_| "편집할 표의 셀 첫 문단에 커서를 두세요.")?;
                    let format = self.preview.borrow().preferred_format();
                    let proposal = self.preview.borrow().preview_cell_bold_macro(version, cell, saved.as_ref())
                        .map_err(|_| "지원하는 2×2 표의 셀과 굵기 기록을 확인하세요.")?;
                    let (before, mut after) = proposal.review_text(cell);
                    if saved.is_none() {
                        after.push_str(&format!("\n\n업무 기록 저장 이름: {}", definition.name()));
                    }
                    if !crate::model_dialog::confirm_cell_bold_macro(hwnd, &before, &after)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                            !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("셀이나 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
                    }
                    let publish = saved.is_none().then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    let result = self.preview.borrow_mut().apply_cell_bold_macro(version, cell, proposal.approve(), publish)
                        .map_err(|_| "선택한 셀이 변경됐거나 굵기를 적용할 수 없습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 굵기 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some("승인한 셀 굵기를 적용했습니다."))
                }
                MacroLibraryAction::RecordHeadingRepeat(index) | MacroLibraryAction::RunHeadingRepeat(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordHeadingRepeat(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    if record && saved.is_some() {
                        return Ok(Some("이 이름에 이미 업무 기록이 있습니다. 다른 정의를 선택하세요."));
                    }
                    let (version, cell) = self.preview.borrow().current_table_row_break_macro()
                        .map_err(|_| "편집할 표의 셀 첫 문단에 커서를 두세요.")?;
                    if !record && saved.is_none() {
                        return Ok(Some("이 정의에 저장된 제목 행 반복 기록이 없습니다."));
                    }
                    let tab = self.active_document_tab();
                    let epoch = self.manual_model_tab_epoch.get();
                    let format = self.preview.borrow().preferred_format();
                    let proposal = self.preview.borrow().preview_heading_repeat_macro(version, cell, saved.as_ref())
                        .map_err(|_| "기록과 일치하는 셀과 변경 전 제목 행 설정을 확인하세요.")?;
                    let [before, after] = proposal.review();
                    let describe = |settings: jueony_editor_native::TablePagination| format!(
                        "구역 {} · 문단 {} · 표 {} · 셀 {}행 {}열
행 단위 쪽 나눔 · 제목 행 {}개 · 반복 {}",
                        cell.table.anchor.section + 1, cell.table.anchor.index + 1, cell.table.control + 1,
                        u32::from(cell.row) + 1, u32::from(cell.column) + 1, settings.header_rows,
                        if settings.repeat_header { "켜짐" } else { "꺼짐" },
                    );
                    if !crate::model_dialog::confirm_heading_repeat_macro(hwnd, &describe(before), &describe(after))? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || epoch != self.manual_model_tab_epoch.get()
                        || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                    {
                        return Ok(Some("선택한 업무 정의나 기록이 변경되었습니다. 목록을 다시 여세요."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    let result = self.preview.borrow_mut().apply_heading_repeat_macro(version, cell, proposal.approve(), publish)
                        .map_err(|_| "선택한 셀이 변경됐거나 제목 행 반복을 적용할 수 없습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 제목 행 반복 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(match (record, after.repeat_header) {
                        (true, true) => "제목 행 반복을 켜고 업무에 기록했습니다.",
                        (true, false) => "제목 행 반복을 끄고 업무에 기록했습니다.",
                        (false, _) => "제목 행 반복 기록을 실행했습니다.",
                    }))
                }
                MacroLibraryAction::RecordTableRowBreak(index) | MacroLibraryAction::RecordTableCellBreak(index)
                | MacroLibraryAction::RecordTableNoBreak(index) | MacroLibraryAction::RunTableRowBreak(index) => {
                    use jueony_editor_native::TablePageBreak;
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record_mode = match action {
                        MacroLibraryAction::RecordTableRowBreak(_) => Some(TablePageBreak::Row),
                        MacroLibraryAction::RecordTableCellBreak(_) => Some(TablePageBreak::Cell),
                        MacroLibraryAction::RecordTableNoBreak(_) => Some(TablePageBreak::None),
                        _ => None,
                    };
                    let record = record_mode.is_some();
                    let saved = store.load_recording(workspace, definition.name())?;
                    if record && saved.is_some() {
                        return Ok(Some("이 이름에 이미 업무 기록이 있습니다. 다른 정의를 선택하세요."));
                    }
                    let (version, cell) = self.preview.borrow().current_table_row_break_macro()
                        .map_err(|_| "편집할 표의 셀 첫 문단에 커서를 두세요.")?;
                    if !record && saved.is_none() {
                        return Ok(Some("이 정의에 저장된 표 쪽 나눔 기록이 없습니다."));
                    }
                    let epoch = self.manual_model_tab_epoch.get();
                    let format = self.preview.borrow().preferred_format();
                    let proposal = self.preview.borrow().preview_table_row_break_macro(version, cell, saved.as_ref(), record_mode)
                        .map_err(|_| "기록과 일치하는 셀과 변경 전 쪽 나눔을 확인하세요.")?;
                    let (before, after) = proposal.review();
                    if !crate::model_dialog::confirm_table_page_break_macro(hwnd, (before, after))? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if self.manual_model_tab_epoch.get() != epoch || self.preview.borrow().preferred_format() != format
                        || !self.tsf.try_borrow().is_ok_and(|slot| {
                            slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready())
                        })
                    {
                        return Ok(Some("검토한 문서 탭 또는 입력 상태가 바뀌었습니다. 표 쪽 나눔을 다시 확인하세요."));
                    }
                    if !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved {
                        return Ok(Some("선택한 업무 정의나 기록이 변경되었습니다. 목록을 다시 여세요."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.insert_recording_for_reviewed_definition(definition, recipe)
                    });
                    let result = self.preview.borrow_mut().apply_table_row_break_macro(version, cell, proposal.approve(), publish)
                        .map_err(|_| "선택한 셀이 변경됐거나 쪽 나눔을 적용할 수 없습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 표 쪽 나눔 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(match (record, after) {
                        (true, TablePageBreak::Row) => "표 행 나눔을 바꾸고 업무에 기록했습니다.",
                        (true, TablePageBreak::Cell) => "표 쪽 나눔을 셀 단위로 바꾸고 업무에 기록했습니다.",
                        (true, TablePageBreak::None) => "표 쪽을 나누지 않도록 바꾸고 업무에 기록했습니다.",
                        (false, _) => "표 쪽 나눔 기록을 실행했습니다.",
                    }))
                }
                MacroLibraryAction::NestedCaptionEnd(index) | MacroLibraryAction::NestedBottomCaptionEnd(index) => {
                    let bottom = matches!(action, MacroLibraryAction::NestedBottomCaptionEnd(_));
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.as_ref().ok_or("업무 기록 저장소를 열 수 없습니다.")?;
                    let saved = store.load_recording(workspace, definition.name())?;
                    let live_thread = || {
                        let session = WorkspaceSession::existing(Some(directory.clone())).ok()??;
                        let (current, thread) = session.active_chat()?;
                        (current.id() == workspace).then_some(thread)
                    };
                    let thread = live_thread().ok_or("현재 업무의 대화를 선택하세요.")?;
                    let tab = self.active_document_tab();
                    let (target, file, format, before) = {
                        let preview = self.preview.borrow();
                        // A table nested two or more levels deep is bound through its owner chain.
                        let target = preview.capture_nested_caption_target(workspace, thread)
                            .map_err(|_| "캡션이 있는 중첩 표의 셀을 선택하세요.")?;
                        use jueony_editor_native::{NestedCaptionDirection::Vertical, NestedVerticalCaption::{Bottom, Top}};
                        let before = if bottom {
                            preview.read_positioned_nested_caption_target(&target, workspace, thread, Vertical(Bottom))
                        } else {
                            preview.read_nested_top_caption_end_target(&target, workspace, thread)
                                .or_else(|_| preview.read_positioned_nested_caption_target(&target, workspace, thread, Vertical(Top)))
                        }.map_err(|_| "선택한 방향에 편집 가능한 캡션 한 줄이 필요합니다.")?.to_owned();
                        (target, preview.view_source().map_err(file_error_message)?, preview.preferred_format(), before)
                    };
                    let request = if let Some(recipe) = &saved {
                        Err(recipe)
                    } else {
                        let (title, hint) = if bottom {
                            ("아래쪽 캡션 끝 글자 기록", "끝 영문자 한 글자를 추가하거나 삭제하세요.")
                        } else {
                            ("위쪽 캡션 끝 글자 기록", "끝 영문자 또는 한글 한 글자를 추가하거나 삭제하세요.")
                        };
                        let Some(text) = crate::story_dialog::edit_single_line(
                            hwnd, title, hint, &before,
                        )? else { return Ok(None) };
                        Ok(text)
                    };
                    let proposal = self.preview.borrow().preview_nested_caption_macro(&target, workspace, thread, request, bottom)
                        .map_err(|_| "선택한 캡션의 소유자·원문·서식·배치·형식을 확인하세요.")?;
                    if !crate::model_dialog::confirm_nested_caption_macro(hwnd, &file.0, &target.description(), proposal.review(), bottom)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if live_thread() != Some(thread) || self.active_document_tab() != tab
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                            !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("업무·선택 또는 입력 상태가 변경되어 적용하지 않았습니다."));
                    }
                    let mut preview = self.preview.borrow_mut();
                    if preview.preferred_format() != format || preview.view_source().ok().as_ref() != Some(&file)
                        || window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                            != document_tab_session::TabProtection::Unprotected
                    {
                        return Ok(Some("원본 또는 보호 상태가 변경되어 적용하지 않았습니다."));
                    }
                    let publish = saved.is_none().then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.save_reviewed_recording(definition, None, recipe)
                    });
                    if preview.apply_nested_caption_macro(target, workspace, thread, proposal.approve(), publish)
                        .map_err(|_| "선택한 캡션을 적용하지 못했습니다.")?.is_err()
                    {
                        return Ok(Some("업무 기록 저장 실패로 캡션 편집을 되돌렸습니다."));
                    }
                    self.sync_active_tsf(&mut preview);
                    drop(preview);
                    self.refresh_file_view(hwnd);
                    Ok(Some(if bottom { "아래쪽 캡션 끝 글자 기록을 적용했습니다." } else { "위쪽 캡션 끝 글자 기록을 적용했습니다." }))
                }
                MacroLibraryAction::RecordMasterLine(index) | MacroLibraryAction::RunMasterLine(index)
                | MacroLibraryAction::RunMasterLineInstitution(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordMasterLine(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    let tab = self.active_document_tab();
                    let format = self.preview.borrow().preferred_format();
                    let (at, before) = self.preview.borrow().current_master_line()
                        .map_err(|_| "현재 구역의 한 줄 바탕쪽을 읽을 수 없습니다.")?;
                    let before = before.ok_or("현재 구역에 직접 저장된 한 줄 바탕쪽이 필요합니다.")?;
                    let institution = if matches!(action, MacroLibraryAction::RunMasterLineInstitution(_)) {
                        if !saved.as_ref().is_some_and(|recipe| recipe.has_master_line_institution_slot()) {
                            return Ok(Some("바꿀 문구에 {{기관}}이 한 번 들어 있는 바탕쪽 치환 기록을 선택하세요."));
                        }
                        let Some(value) = crate::story_dialog::edit_single_line(
                            hwnd, "바탕쪽 기관 값 입력", "기관 이름을 입력하세요. 이 값은 현재 문서에만 적용합니다.", "",
                        )? else { return Ok(None) };
                        if self.preview.borrow().preferred_format() != format || self.active_document_tab() != tab {
                            return Ok(Some("문서가 바뀌었습니다. 문구를 다시 검토하세요."));
                        }
                        Some(value)
                    } else {
                        None
                    };
                    let request = if record {
                        let Some(text) = crate::story_dialog::edit_single_line(
                            hwnd, "바탕쪽 새 문구 입력", "새 한 줄 문구 (완전히 비우면 삭제 검토)", &before,
                        )? else { return Ok(None) };
                        if self.preview.borrow().preferred_format() != format || self.active_document_tab() != tab {
                            return Ok(Some("문서가 바뀌었습니다. 문구를 다시 검토하세요."));
                        }
                        Ok((!text.is_empty()).then_some(text))
                    } else {
                        Err(saved.as_ref().ok_or("이 정의에 저장된 바탕쪽 문구 기록이 없습니다.")?)
                    };
                    let proposal = self.preview.borrow().preview_master_line_macro(at, request, institution.as_deref())
                        .map_err(|_| "기존 문구와 서식이 일치하고 재열기에서 다른 조판이 유지되는 한 줄 바탕쪽이 필요합니다.")?;
                    let review = proposal.review();
                    let deleting = review.1.is_none();
                    if !crate::model_dialog::confirm_master_line_macro(hwnd, at.1.paragraph.section, review)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                            !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("문서나 업무 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.save_reviewed_recording(definition, saved.as_ref(), recipe)
                    });
                    if self.preview.borrow_mut().apply_master_line_macro(at, proposal.approve(), publish)
                        .map_err(|_| "승인한 바탕쪽 문구를 적용하지 못했습니다.")?.is_err()
                    {
                        return Ok(Some("업무 기록을 저장하지 못해 문구 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(match (record, deleting) {
                        (true, true) => "바탕쪽을 삭제하고 업무에 기록했습니다.",
                        (false, true) => "바탕쪽 삭제 기록을 실행했습니다.",
                        (true, false) => "바탕쪽 문구를 바꾸고 업무에 기록했습니다.",
                        (false, false) => "바탕쪽 문구 기록을 실행했습니다.",
                    }))
                }
                MacroLibraryAction::RecordMasterPosition(index) | MacroLibraryAction::RunMasterPosition(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordMasterPosition(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    if record && saved.is_some() {
                        return Ok(Some("이 이름에 이미 업무 기록이 있습니다. 다른 정의를 선택하세요."));
                    }
                    let (target, before) = self.preview.borrow().current_master_position()
                        .map_err(|_| "현재 구역에 편집 가능한 한 줄 바탕쪽이 필요합니다.")?;
                    let format = self.preview.borrow().preferred_format();
                    let proposal = if record {
                        let Some(input) = crate::story_dialog::edit_single_line(
                            hwnd, "바탕쪽 위치 기록", "가로 위치 (HWPUNIT 정수)", &before.0.to_string(),
                        )? else { return Ok(None) };
                        let position = input.trim().parse::<u32>()
                            .map_err(|_| "가로 위치를 0 이상의 정수로 입력하세요.")?;
                        if self.preview.borrow().preferred_format() != format {
                            return Ok(Some("문서 형식이 변경되었습니다. 다시 검토하세요."));
                        }
                        self.preview.borrow().preview_master_position_macro(target, jueony_editor_native::PageLength(position))
                    } else {
                        let recording = saved.as_ref().ok_or("이 정의에 저장된 바탕쪽 위치 기록이 없습니다.")?;
                        self.preview.borrow().preview_recorded_master_position(recording, target)
                    }.map_err(|_| "현재 구역의 바탕쪽 문구와 변경 전 위치 및 용지 범위를 확인하세요.")?;
                    if !crate::model_dialog::confirm_master_position_macro(hwnd, proposal.review())? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved {
                        return Ok(Some("선택한 업무 정의나 기록이 변경되었습니다. 목록을 다시 여세요."));
                    }
                    if !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                        !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("현재 입력을 마친 뒤 바탕쪽 위치 기록을 다시 실행하세요."));
                    }
                    let save = record.then_some((&store, definition));
                    let result = self.preview.borrow_mut().apply_master_position_macro(proposal.approve(), save)
                        .map_err(|_| "선택한 구역 또는 문서가 변경됐거나 위치를 적용할 수 없습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 위치 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "바탕쪽 위치를 바꾸고 업무에 기록했습니다." } else { "바탕쪽 위치 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RecordBackground(index) | MacroLibraryAction::RunBackground(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordBackground(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    let tab = self.active_document_tab();
                    let tab_epoch = self.manual_model_tab_epoch.get();
                    let format = self.preview.borrow().preferred_format();
                    let (recorded, proposal) = if record {
                        let (target, before) = self.preview.borrow().current_solid_background(None)
                            .map_err(|_| "현재 구역의 단색 배경을 읽을 수 없습니다.")?;
                        let initial = before.map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}")).unwrap_or_default();
                        let Some(input) = crate::story_dialog::edit_single_line(
                            hwnd, "구역 단색 배경 기록", "색상 #RRGGBB (비우면 지우기)", &initial,
                        )? else { return Ok(None) };
                        let color = parse_solid_background(&input)?;
                        self.preview.borrow().preview_background_recording(target, color)
                            .map(|proposal| (proposal.review().section, proposal))
                    } else {
                        let recording = saved.as_ref().ok_or("이 정의에 저장된 구역 배경 기록이 없습니다.")?;
                        self.preview.borrow().preview_background_at_selected_section(recording)
                    }.map_err(|_| "현재 구역과 변경 전 단색 배경을 확인하세요.")?;
                    if !crate::model_dialog::confirm_background_macro_target(hwnd, proposal.review(), recorded)? {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || tab_epoch != self.manual_model_tab_epoch.get()
                        || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                            !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("구역이나 업무 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.save_reviewed_recording(definition, saved.as_ref(), recipe)
                    });
                    let result = self.preview.borrow_mut().apply_background_recording(proposal.approve(), publish)
                        .map_err(|_| "승인한 구역 배경을 적용하지 못했습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 구역 배경 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "배경을 바꾸고 업무에 기록했습니다." } else { "구역 배경 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RecordSectionLineNumbers(index) | MacroLibraryAction::RunSectionLineNumbers(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordSectionLineNumbers(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    let tab = self.active_document_tab();
                    let tab_epoch = self.manual_model_tab_epoch.get();
                    let format = self.preview.borrow().preferred_format();
                    let captured = self.preview.borrow().current_section_line_numbers()
                        .map_err(|_| "현재 구역의 줄 번호을 읽을 수 없습니다.")?;
                    let request = if record {
                        let settings = captured.2;
                        let value = format!("{}, {}, {}, {}, {}", u8::from(settings.enabled), settings.restart as u8,
                            settings.start, settings.interval, settings.distance);
                        let Some(input) = crate::story_dialog::edit_single_line(hwnd, "본문 줄 번호 (HWPX)",
                            "표시(0/1), 재시작(쪽=1/구역=2), 시작 번호, 주기, 거리(HWPUNIT)", &value)? else { return Ok(None) };
                        let settings = window_line_numbers::parse_settings(&input).ok_or("지원되는 줄 번호 설정을 입력하세요.")?;
                        if settings == captured.2 {
                            return Ok(Some("구역 줄 번호를 유지했습니다."));
                        }
                        Ok(settings)
                    } else {
                        Err(saved.as_ref().ok_or("이 정의에 저장된 구역 줄 번호 기록이 없습니다.")?)
                    };
                    let (recorded, proposal) = self.preview.borrow().preview_section_line_numbers_macro(captured, request)
                        .map_err(|_| "현재 구역 및 기존 줄 번호을 확인하세요.")?;
                    let (before, after) = (captured.2, proposal.settings());
                    let accepted = if recorded == captured.1 {
                        crate::model_dialog::confirm_section_line_numbers_macro(hwnd, captured.1, before, after)?
                    } else {
                        crate::model_dialog::confirm_section_line_numbers_target(hwnd, recorded, captured.1, before, after)?
                    };
                    if !accepted {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || tab_epoch != self.manual_model_tab_epoch.get()
                        || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                            !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("구역이나 업무 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.save_reviewed_recording(definition, saved.as_ref(), recipe)
                    });
                    let result = self.preview.borrow_mut().apply_section_line_numbers_macro(captured, proposal.approve(), publish)
                        .map_err(|_| "승인한 줄 번호을 적용하지 못했습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 줄 번호 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "줄 번호을 바꾸고 업무에 기록했습니다." } else { "줄 번호 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RecordFixedColumns(index) | MacroLibraryAction::RunFixedColumns(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordFixedColumns(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    let tab = self.active_document_tab();
                    let (at, format) = {
                        let preview = self.preview.borrow();
                        (preview.body_insertion().map_err(|_| "현재 일반 본문 구역을 선택하세요.")?, preview.preferred_format())
                    };
                    let requested = if record { None } else {
                        Some(saved.as_ref().ok_or("이 정의에 구역 단 기록이 없습니다.")?)
                    };
                    let proposal = self.preview.borrow().preview_fixed_columns_macro(at, requested)
                        .map_err(|_| "현재 형식으로 재열어도 한 쪽과 이웃 구역이 유지되는 고정 단 전환을 선택하세요.")?;
                    let section = at.1.paragraph.section;
                    let confirmed = match proposal.remapped_from() {
                        Some(recorded) => crate::model_dialog::confirm_fixed_columns_remap(hwnd, recorded, section, proposal.review())?,
                        None => crate::model_dialog::confirm_fixed_columns_macro(hwnd, section, proposal.review())?,
                    };
                    if !confirmed {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                            !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("구역이나 업무 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.save_reviewed_recording(definition, saved.as_ref(), recipe)
                    });
                    let result = self.preview.borrow_mut().apply_fixed_columns_macro(at, proposal.approve(), publish)
                        .map_err(|_| "승인한 구역 단 전환을 적용하지 못했습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 구역 단 전환을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "구역 단을 바꾸고 업무에 기록했습니다." } else { "구역 단 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RecordSectionTabs(index) | MacroLibraryAction::RunSectionTabs(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordSectionTabs(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    let tab = self.active_document_tab();
                    let format = self.preview.borrow().preferred_format();
                    let captured = self.preview.borrow().current_section_tabs()
                        .map_err(|_| "현재 구역의 기본 탭 간격을 읽을 수 없습니다.")?;
                    let request = if record {
                        let Some(input) = crate::story_dialog::edit_single_line(hwnd, "구역 기본 탭 간격",
                            "반복 간격 (HWPUNIT, 10–999900)", &captured.2.0.to_string())? else { return Ok(None) };
                        let spacing = input.trim().parse::<u32>().ok().filter(|value| (10..=999_900).contains(value))
                            .ok_or("탭 간격을 10–999900 사이의 정수로 입력하세요.")?;
                        let spacing = jueony_editor_native::PageLength(spacing);
                        if spacing == captured.2 {
                            return Ok(Some("구역 기본 탭 간격을 유지했습니다."));
                        }
                        Ok(spacing)
                    } else {
                        Err(saved.as_ref().ok_or("이 정의에 저장된 구역 기본 탭 기록이 없습니다.")?)
                    };
                    let proposal = self.preview.borrow().preview_section_tabs_macro(captured, request)
                        .map_err(|_| "현재 구역 및 기존 기본 탭 간격을 확인하세요.")?;
                    let (before, after) = proposal.review();
                    let confirmed = match proposal.remapped_from() {
                        Some(recorded) => crate::model_dialog::confirm_section_tabs_remap(hwnd, recorded, captured.1, before, after)?,
                        None => crate::model_dialog::confirm_section_tabs_macro(hwnd, captured.1, before, after)?,
                    };
                    if !confirmed {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                            !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("구역이나 업무 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.save_reviewed_recording(definition, saved.as_ref(), recipe)
                    });
                    let result = self.preview.borrow_mut().apply_section_tabs_macro(captured, proposal.approve(), publish)
                        .map_err(|_| "승인한 기본 탭 간격을 적용하지 못했습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 기본 탭 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "기본 탭 간격을 바꾸고 업무에 기록했습니다." } else { "기본 탭 기록을 실행했습니다." }))
                }
                MacroLibraryAction::RecordSection(index) | MacroLibraryAction::RunSection(index) => {
                    let definition = definitions.get(index).ok_or("사용할 업무 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 정의의 저장소를 찾을 수 없습니다.")?;
                    let record = matches!(action, MacroLibraryAction::RecordSection(_));
                    let saved = store.load_recording(workspace, definition.name())?;
                    let tab = self.active_document_tab();
                    let tab_epoch = self.manual_model_tab_epoch.get();
                    let format = self.preview.borrow().preferred_format();
                    let proposal = if record {
                        let (version, section, before) = self.preview.borrow().current_page_setup()
                            .map_err(|_| "현재 구역의 용지 설정을 읽을 수 없습니다.")?;
                        let Some(updated) = edit_page_setup(hwnd, before)? else { return Ok(None) };
                        if updated == before {
                            return Ok(Some("구역 용지 설정이 변경되지 않았습니다."));
                        }
                        self.preview.borrow().preview_section_macro(version, section, updated).map(|proposal| (section, proposal))
                    } else {
                        let recording = saved.as_ref().ok_or("이 정의에 저장된 구역 기록이 없습니다.")?;
                        self.preview.borrow().preview_section_paper_at_selected_section(recording)
                    }.map_err(|_| "현재 구역의 위치와 변경 전 용지 설정을 확인하세요.")?;
                    let (recorded, proposal) = proposal;
                    let review = proposal.review();
                    let accepted = if recorded == review.section {
                        confirm_section_macro_edit(hwnd, review)?
                    } else {
                        crate::model_dialog::confirm_section_macro_target(hwnd, review, recorded)?
                    };
                    if !accepted {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    if tab != self.active_document_tab() || tab_epoch != self.manual_model_tab_epoch.get()
                        || format != self.preview.borrow().preferred_format()
                        || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
                        || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                            !session.lock_is_active() && session.document_change_ready()))
                    {
                        return Ok(Some("구역이나 업무 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
                    }
                    let publish = record.then_some(|recipe: &jueony_editor_native::macro_replay::DocumentMacro| {
                        store.save_reviewed_recording(definition, saved.as_ref(), recipe)
                    });
                    let result = self.preview.borrow_mut().apply_section_macro(proposal.approve(), publish)
                        .map_err(|_| "승인한 구역 변경을 적용하지 못했습니다.")?;
                    if result.is_err() {
                        return Ok(Some("업무 기록을 저장하지 못해 구역 용지 변경을 취소했습니다."));
                    }
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.view.set(View::fit());
                    self.refresh_file_view(hwnd);
                    Ok(Some(if record { "구역을 변경하고 업무에 기록했습니다." } else { "저장된 구역 기록을 실행했습니다." }))
                }
                MacroLibraryAction::BasicDraft(kind) => {
                    use jueony_editor_native::{DocumentFormat, business_template::drafts};
                    let Some(input) = read_basic_draft_variables(hwnd, kind)?
                        else { return Ok(None) };
                    let review = drafts::review(kind, &input.variables)
                        .map_err(|error| match error {
                            jueony_editor_native::macro_replay::ReplayError::InvalidVariable(name) =>
                                format!("필수 변수 {name}의 값을 확인하세요."),
                            _ => "기본 초안을 준비할 수 없습니다.".into(),
                        })?;
                    if !confirm_form_copy(hwnd, "", review.text())? {
                        return Ok(None);
                    }
                    let Some(output) = file_dialog::save_new_document(hwnd, DocumentFormat::Hwpx)
                        .map_err(|error| error.to_string())? else { return Ok(None) };
                    if !output.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("hwpx")) {
                        return Ok(Some("기본 초안은 HWPX 파일로 저장하세요."));
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let saved = review.approve().save_new_file(output).map_err(file_error_message)?;
                    if !self.create_document_tab(hwnd, Some(saved.path)) {
                        return Ok(Some("기본 초안을 저장했습니다. 새 탭에서 열지 못했습니다."));
                    }
                    self.record_recent_document(hwnd);
                    Ok(Some("기본 초안을 저장했습니다."))
                }
                MacroLibraryAction::CopyForm(index) | MacroLibraryAction::CopyFormFromFile(index)
                | MacroLibraryAction::CopyFormStory(index) | MacroLibraryAction::RegisteredForm(index) => {
                    use jueony_editor_native::business_template::{form_copy, form_link};
                    let registered = matches!(action, MacroLibraryAction::RegisteredForm(_));
                    let from_file = matches!(action, MacroLibraryAction::CopyFormFromFile(_)) || registered;
                    let story_page = if matches!(action, MacroLibraryAction::CopyFormStory(_)) {
                        Some(self.preview.borrow().page().ok_or("양식에서 사용할 쪽을 먼저 여세요.")?.index)
                    } else {
                        None
                    };
                    let definition = definitions.get(index).ok_or("사용할 치환 정의를 다시 선택하세요.")?;
                    let store = store.as_ref().ok_or("업무 양식 정의를 다시 선택하세요.")?;
                    let check_context = |workspaces: &mut WorkspaceStore| -> std::result::Result<(), Box<dyn std::error::Error>> {
                        current_macro_workspace(workspaces, workspace, revision)?;
                        if !from_file && (self.active_document_tab(), self.preview.borrow().document_version()) != library_document {
                            return Err("양식 원본 탭이나 문서가 변경되었습니다. 다시 선택하세요.".into());
                        }
                        if story_page.is_some_and(|page| self.preview.borrow().page().is_none_or(|current| current.index != page)) {
                            return Err("양식 원본의 쪽이 바뀌었습니다. 다시 선택하세요.".into());
                        }
                        if !store.list(workspace)?.contains(definition) {
                            return Err("업무 양식 정의가 변경되었습니다. 다시 선택하세요.".into());
                        }
                        Ok(())
                    };
                    check_context(&mut workspaces)?;
                    let form_tab_epoch = self.manual_model_tab_epoch.get();
                    let mut open_tab = false;
                    if registered {
                        let current = definition.local_template();
                        use crate::model_dialog::RegisteredFormAction;
                        let operation = if current.is_some() {
                            let Some(operation) = crate::model_dialog::choose_registered_form_action(hwnd)?
                                else { return Ok(None) };
                            operation
                        } else {
                            RegisteredFormAction::Relink
                        };
                        match operation {
                            RegisteredFormAction::Relink => {
                                let Some(path) = file_dialog::open_document(hwnd).map_err(|error| error.to_string())?
                                    else { return Ok(None) };
                                let (form, binding) = form_link::inspect_candidate(path).map_err(file_error_message)?;
                                if !crate::model_dialog::confirm_local_template_binding(
                                    hwnd, definition.name(), current.map(|value| value.path()), Some(binding.path()),
                                )? { return Ok(None); }
                                check_context(&mut workspaces)?;
                                let _workspace = workspaces.guard_workspace_activation(workspace.get(), revision)?;
                                store.set_local_template(workspace, definition, Some((&form, &binding)))?;
                                return Ok(Some("업무 정의에 양식을 연결했습니다."));
                            }
                            RegisteredFormAction::Detach => {
                                if !crate::model_dialog::confirm_local_template_binding(
                                    hwnd, definition.name(), current.map(|value| value.path()), None,
                                )? { return Ok(None); }
                                check_context(&mut workspaces)?;
                                let _workspace = workspaces.guard_workspace_activation(workspace.get(), revision)?;
                                store.set_local_template(workspace, definition, None)?;
                                return Ok(Some("업무 정의의 양식 연결을 해제했습니다."));
                            }
                            RegisteredFormAction::ViewOriginal => {
                                let binding = current.ok_or("업무 정의에 사용할 양식을 먼저 등록하세요.")?;
                                if !self.drain_tsf(hwnd, true) {
                                    return Ok(None);
                                }
                                if self.manual_model_tab_epoch.get() != form_tab_epoch
                                    || (self.active_document_tab(), self.preview.borrow().document_version()) != library_document
                                {
                                    return Err("양식 선택 중 탭 또는 문서가 바뀌었습니다. 다시 선택하세요.".into());
                                }
                                check_context(&mut workspaces)?;
                                let preview = {
                                    let _workspace = workspaces.guard_workspace_activation(workspace.get(), revision)?;
                                    let template = form_link::open_linked(binding)
                                        .map_err(|_| "등록한 양식 파일이 변경되었습니다. 등록 양식에서 다시 연결하세요.")?;
                                    let bytes = template.registered_view_bytes(binding).map_err(file_error_message)?;
                                    let name = binding.path().file_name().ok_or("등록 양식의 이름을 확인할 수 없습니다.")?
                                        .to_string_lossy().into_owned();
                                    Preview::new_read_only_reference(bytes, name)
                                        .map_err(|_| "등록 양식 원본을 열 수 없습니다.")?
                                };
                                self.persist_document_view_before_transition(hwnd);
                                if !self.publish_document_tab(hwnd, preview) {
                                    return Ok(None);
                                }
                                return Ok(Some("등록 양식 원본을 읽기 전용 탭에 열었습니다."));
                            }
                            RegisteredFormAction::SaveCopy => {}
                            RegisteredFormAction::OpenTab => open_tab = true,
                        }
                    }
                    let (source_path, active_source, template) = if registered {
                        let binding = definition.local_template().ok_or("업무 정의에 사용할 양식을 먼저 등록하세요.")?;
                        let template = form_link::open_linked(binding)
                            .map_err(|_| "등록한 양식 파일이 변경되었습니다. 등록 양식에서 다시 연결하세요.")?;
                        (binding.path().to_owned(), None, template)
                    } else if from_file {
                        let Some(source) = file_dialog::open_document(hwnd).map_err(|error| error.to_string())?
                            else { return Ok(None) };
                        check_context(&mut workspaces)?;
                        let template = form_copy::open_source(source.clone()).map_err(file_error_message)?;
                        (source, None, template)
                    } else {
                        let preview = self.preview.borrow();
                        if preview.file_path().is_none() || preview.has_unsaved_changes() {
                            return Ok(Some("양식 원본을 먼저 파일로 저장하세요."));
                        }
                        let (source, fingerprint) = preview.view_source().map_err(file_error_message)?;
                        let template = form_copy::open_source(source.clone()).map_err(file_error_message)?;
                        (source, Some((fingerprint, preview.preferred_format())), template)
                    };
                    let format = template.format();
                    let story_kind = if story_page.is_some() {
                        let Some(kind) = crate::story_dialog::edit_single_line(
                            hwnd, "양식 머리말·꼬리말 선택", "현재 쪽의 머리말 또는 꼬리말", "머리말",
                        )? else { return Ok(None) };
                        Some(match kind.trim() {
                            "머리말" => HeaderFooterKind::Header,
                            "꼬리말" => HeaderFooterKind::Footer,
                            _ => return Ok(Some("머리말 또는 꼬리말을 입력하세요.")),
                        })
                    } else {
                        None
                    };
                    let Some(input) = read_template_recipe(hwnd, Some((definition.needle_template(), definition.replacement_template())))?
                        else { return Ok(None) };
                    let check_active_source = |workspaces: &mut WorkspaceStore| -> std::result::Result<(), Box<dyn std::error::Error>> {
                        check_context(workspaces)?;
                        if let Some((source_fingerprint, source_format)) = active_source {
                            let preview = self.preview.borrow();
                            if preview.has_unsaved_changes() || preview.preferred_format() != source_format
                                || !preview.view_source().is_ok_and(|(path, fingerprint)| path == source_path && fingerprint == source_fingerprint)
                            {
                                return Err("양식 원본이 변경되었습니다. 다시 여세요.".into());
                            }
                        }
                        Ok(())
                    };
                    check_active_source(&mut workspaces)?;
                    let (needle, replacement) = input.recipe.resolve(&input.variables)?;
                    if needle == replacement {
                        return Ok(Some("양식에 적용할 치환 값이 원래 문구와 같습니다."));
                    }
                    let mut approved = if let Some((page, kind)) = story_page.zip(story_kind) {
                        let review = template.preview_story_replacement(page, kind, &needle, &replacement)
                            .map_err(|error| match error {
                                jueony_editor_native::macro_replay::ReplayError::MissingMatch => "현재 쪽의 머리말 또는 꼬리말에서 찾을 문구를 확인하세요.",
                                _ => "현재 쪽에 직접 지정된 머리말·꼬리말에서 문구와 표시 범위(최대 네 문단)를 확인하세요.",
                            })?;
                        let address = review.story();
                        let kind = match kind { HeaderFooterKind::Header => "머리말", HeaderFooterKind::Footer => "꼬리말" };
                        let pages = match address.pages {
                            HeaderFooterPages::All => "모든 쪽", HeaderFooterPages::Odd => "홀수 쪽", HeaderFooterPages::Even => "짝수 쪽",
                        };
                        let location = format!("{}쪽 · {}구역 · {pages} {kind}", u64::from(page) + 1, address.anchor.section + 1);
                        let (before, after) = review.text();
                        if !crate::model_dialog::confirm_template_copy(
                            hwnd, definition.name(), &source_path, &format!("{location}\n{before}"), &format!("{location}\n{after}"), false,
                        )? { return Ok(None); }
                        check_active_source(&mut workspaces)?;
                        review.approve()
                    } else {
                        let form = form_copy::replacement_form(
                            template, &input.needle_template, &input.replacement_template, &input.variables,
                        )?;
                        let check_file_source = || -> std::result::Result<(), Box<dyn std::error::Error>> {
                            if from_file {
                                form.verify_source().map_err(|_| "양식 원본이 변경되었습니다. 다시 여세요.")?;
                            }
                            Ok(())
                        };
                        check_file_source()?;
                        let review = form.preview(&input.variables).map_err(|error| match error {
                            jueony_editor_native::macro_replay::ReplayError::MissingMatch => "원본에 찾을 문구가 없습니다.",
                            _ => "양식 변수와 원본 내용을 확인하세요.",
                        })?;
                        if !crate::model_dialog::confirm_template_copy(hwnd, definition.name(), &source_path, &needle, &replacement, open_tab)? {
                            return Ok(None);
                        }
                        check_active_source(&mut workspaces)?;
                        check_file_source()?;
                        review.approve()
                    };
                    if open_tab {
                        if !self.drain_tsf(hwnd, true) {
                            return Ok(None);
                        }
                        if self.manual_model_tab_epoch.get() != form_tab_epoch
                            || (self.active_document_tab(), self.preview.borrow().document_version()) != library_document
                        {
                            return Err("양식 검토 중 탭 또는 문서가 바뀌었습니다. 다시 선택하세요.".into());
                        }
                        check_active_source(&mut workspaces)?;
                        let (bytes, format) = {
                            let _workspace = workspaces.guard_workspace_activation(workspace.get(), revision)?;
                            approved.verified_copy_bytes().map_err(file_error_message)?
                        };
                        if !self.open_reviewed_document_copy(hwnd, &bytes, format) {
                            return Ok(None);
                        }
                        return Ok(Some("검토한 업무 양식을 제목 없는 새 탭에 열었습니다."));
                    }
                    let Some(output) = file_dialog::save_new_document(hwnd, format)
                        .map_err(|error| error.to_string())? else { return Ok(None) };
                    check_active_source(&mut workspaces)?;
                    let saved = {
                        let _workspace = workspaces.guard_workspace_activation(workspace.get(), revision)?;
                        approved.save_new_file(output).map_err(file_error_message)?
                    };
                    if !self.create_document_tab(hwnd, Some(saved.path)) {
                        return Ok(Some("업무 양식 사본을 저장했습니다. 새 탭에서 열지 못했습니다."));
                    }
                    self.record_recent_document(hwnd);
                    Ok(Some("업무 양식 사본을 저장했습니다."))
                }
                MacroLibraryAction::Rename(index) => {
                    let definition = definitions.get(index).ok_or("이름을 바꿀 정의를 다시 선택하세요.")?;
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let store = store.ok_or("선택한 치환 정의 저장소를 찾을 수 없습니다.")?;
                    let recording = store.load_recording(workspace, definition.name())?;
                    let prompt = if recording.is_some() { "일반 업무 기록과 함께 바꿀 새 정의 이름" } else { "새 정의 이름" };
                    let Some(name) = crate::story_dialog::edit_single_line(
                        hwnd, "업무 반복 치환 이름 변경", prompt, definition.name(),
                    )? else { return Ok(None) };
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let _workspace = workspaces.guard_workspace_activation(workspace.get(), revision)?;
                    let renamed = store.rename_reviewed_definition(workspace, definition, &name, recording.as_ref())?;
                    Ok((renamed.name() != definition.name()).then_some("업무 반복 치환 정의 이름을 변경했습니다."))
                }
                MacroLibraryAction::DeleteRecording(index) => {
                    let definition = definitions.get(index).ok_or("삭제할 기록의 정의를 다시 선택하세요.")?;
                    let store = store.ok_or("선택한 업무 기록 저장소를 찾을 수 없습니다.")?;
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let Some(removal) = store.review_recording_removal(definition)? else {
                        return Ok(Some("선택한 정의에 저장된 업무 기록이 없습니다."));
                    };
                    let question: Vec<_> = format!(
                        "‘{workspace_name}’ 업무에서 ‘{}’에 저장된 일반 업무 기록을 삭제할까요?", definition.name(),
                    ).encode_utf16().chain([0]).collect();
                    let confirmed = unsafe {
                        MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("업무 기록 삭제"),
                            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING)
                    } == IDYES;
                    if !confirmed { return Ok(None); }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let _workspace = workspaces.guard_workspace_activation(workspace.get(), revision)?;
                    store.remove_reviewed_recording(removal)?;
                    Ok(Some("선택한 업무 기록을 삭제했습니다."))
                }
                MacroLibraryAction::Delete(index) => {
                    let definition = definitions.get(index).ok_or("삭제할 치환 정의를 다시 선택하세요.")?;
                    let question: Vec<_> = format!("이 업무에서 선택한 반복 치환 정의를 삭제할까요?\n\n{}", definition.name())
                        .encode_utf16().chain([0]).collect();
                    let confirmed = unsafe {
                        MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("반복 치환 정의 삭제"),
                            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING)
                    } == IDYES;
                    if !confirmed {
                        return Ok(None);
                    }
                    current_macro_workspace(&mut workspaces, workspace, revision)?;
                    let store = store.ok_or("선택한 치환 정의 저장소를 찾을 수 없습니다.")?;
                    let removed = store.remove(workspace, definition)?;
                    Ok(Some(if removed { "선택한 치환 정의를 삭제했습니다." } else { "선택한 치환 정의가 이미 없습니다." }))
                }
            }
        })();
        match result {
            Ok(Some(notice)) => self.set_notice(hwnd, notice),
            Ok(None) => {}
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }
}
