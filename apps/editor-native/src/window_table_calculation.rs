use super::*;

#[path = "table_calculation_dialog.rs"]
mod dialog;

const CALCULATION_STALE: &str = "선택 또는 원본이 바뀌었거나 원본을 읽을 수 없습니다. 다시 계산하세요.";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum FormulaFillOutput {
    StoredFormula,
    PlainValue,
}

impl WindowState {
    /// 계산식 (표 > 계산식, Ctrl+N,F, and 고치기 in a cell holding one): Hangul 2024's 계산식 window
    /// for the caret cell. 설정 puts the calculation field in at the caret, keeping the cell's text,
    /// or changes the cell's own field, as one edit.
    pub(super) fn run_table_formula(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) { return; }
        self.cancel_text_drag(hwnd);
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에는 계산식을 넣을 수 없습니다.");
        }
        let current = self.preview.try_borrow().ok().and_then(|preview| preview.caret_cell_formula());
        let Some(current) = current else {
            return self.set_notice(hwnd, "계산식은 표의 칸 안에서 넣습니다. 칸에 캐럿을 두세요.");
        };
        self.file_prompt.set(true);
        let chosen = crate::formula_dialog::formula(hwnd, current.as_ref().map(|found| (found.formula.as_str(), found.format.as_str())));
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = chosen else { return };
        let result = self.preview.borrow_mut().set_caret_cell_formula(&choice.formula, &choice.format);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(DocumentError::InvalidRange) => self.set_notice(hwnd, "계산식을 확인하세요. `??`나 `;;`가 든 계산식과 256바이트를 넘는 계산식은 넣을 수 없습니다."),
            Err(_) => self.set_notice(hwnd, "이 칸에는 계산식을 넣거나 고칠 수 없습니다. 계산식을 확인하세요."),
        }
    }

    pub(super) fn run_hwp_sum_copy(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.active_document_allows_cell_edit() { return; }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        let Some(target) = self.preview.borrow().calculation_target() else {
            return self.set_notice(hwnd, "저장 수식 셀이나 그 바로 오른쪽의 일반 셀을 선택하세요.");
        };
        let approval = self.preview.borrow().preview_hwp_sum_copy(&target);
        let Ok(approval) = approval else {
            return self.set_notice(hwnd, "현재 HWP에서 갱신 사본을 검증할 수 없습니다.");
        };
        let title = format!("SUM(A1:A2) {} → {} · HWP 갱신 사본 저장", approval.stored(), approval.calculated());
        self.file_prompt.set(true);
        let destination = crate::file_dialog::save_hwp_sum_copy(hwnd, &title);
        self.file_prompt.set(false);
        let path = match destination {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if self.active_document_tab() != tab || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, CALCULATION_STALE);
        }
        let saved = self.preview.borrow().save_hwp_sum_copy(&target, approval, path);
        match saved {
            Ok(()) => self.set_notice(hwnd, "검증된 HWP 갱신 사본을 저장했습니다."),
            Err(error) => self.set_notice(hwnd, file_error_message(error)),
        }
    }

    pub(super) fn run_table_formula_fill(&self, hwnd: HWND, output: FormulaFillOutput) {
        let writable_source = |preview: &Preview| match preview.view_source() {
            Ok(source) if std::fs::metadata(&source.0).is_ok_and(|metadata| !metadata.permissions().readonly()) => Ok(Some(source)),
            Err(jueony_editor_native::FileError::NoFileBinding) => Ok(None),
            _ => Err(()),
        };
        if self.file_prompt.get() || self.tsf_is_composing() {
            return self.set_notice(hwnd, "현재 수식 채우기를 실행할 수 없습니다.");
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에는 수식 채우기를 적용할 수 없습니다.");
        }
        let (target, source) = {
            let preview = self.preview.borrow();
            let target = preview.formula_fill_target();
            let source = writable_source(&preview);
            (target, source)
        };
        let Some(target) = target else {
            return self.set_notice(hwnd, "수식을 채울 셀 블록을 선택하세요.");
        };
        let Ok(source) = source else { return self.set_notice(hwnd, CALCULATION_STALE); };
        let approved_values = RefCell::new(None);
        let approval = dialog::approve_formula_fill(hwnd, output, &|template, format| {
            let preview = self.preview.try_borrow().map_err(|_| "현재 표를 읽을 수 없습니다.")?;
            let result = match output {
                FormulaFillOutput::StoredFormula => preview.preview_formula_fill(target, template),
                FormulaFillOutput::PlainValue => {
                    approved_values.replace(None);
                    preview.preview_formula_value_fill(target, template, format).map(|(summary, values)| {
                        approved_values.replace(Some(values));
                        summary
                    })
                }
            };
            result.map_err(|error| match error {
                    DocumentError::StaleVersion => "선택이 바뀌었습니다. 창을 닫고 다시 선택하세요.",
                    DocumentError::InvalidTableFormula => "수식 또는 표 범위 밖의 참조를 확인하세요.",
                    DocumentError::Unsupported if output == FormulaFillOutput::PlainValue =>
                        "이 표 구조에서는 계산값 채우기를 지원하지 않습니다.",
                    DocumentError::Unsupported => "이 표 구조에서는 수식 채우기를 지원하지 않습니다.",
                    _ => "선택한 셀을 채울 수 없습니다.",
                })
        });
        let approval = match approval {
            Ok(Some(approval)) => approval,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "수식 채우기 창을 열 수 없습니다."),
        };
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        if self.active_document_tab() != tab || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, CALCULATION_STALE);
        }
        let approved_values = approved_values.into_inner();
        self.run_edit_key(hwnd, |preview| {
            if writable_source(preview).as_ref() != Ok(&source) {
                return preview.show_notice(CALCULATION_STALE);
            }
            let result = match output {
                FormulaFillOutput::StoredFormula => preview.apply_formatted_formula_fill(
                    target, &approval.formula, approval.format, &approval.value)
                    .map(|()| "수식 채우기를 적용했습니다."),
                FormulaFillOutput::PlainValue => {
                    let Some(values) = approved_values.as_deref() else { return preview.show_notice(CALCULATION_STALE); };
                    preview.apply_formula_value_fill(target, &approval.formula, approval.format, values).map(|changed| {
                        if changed { "계산값 채우기를 적용했습니다." } else { "계산값이 기존 셀 값과 같습니다." }
                    })
                }
            };
            match result {
                Ok(notice) => preview.show_notice(notice),
                Err(DocumentError::StaleVersion) => preview.show_notice("선택이 바뀌었습니다. 다시 미리 보세요."),
                Err(_) if output == FormulaFillOutput::PlainValue => preview.show_notice("선택한 셀에 계산값을 저장할 수 없습니다."),
                Err(_) => preview.show_notice("선택한 셀에 수식을 저장할 수 없습니다."),
            }
        });
    }

    pub(super) fn run_stored_table_formula_edit(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) { return; }
        self.cancel_text_drag(hwnd);
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 저장 수식은 편집할 수 없습니다.");
        }
        let tab = self.active_document_tab();
        let prepared = {
            let preview = self.preview.borrow();
            preview.calculation_target().and_then(|target| {
                let (source, current) = preview.stored_formula_edit_source(&target)?;
                Some((target, source, current.expression().to_owned()))
            })
        };
        let Some((target, source, initial)) = prepared else {
            return self.set_notice(hwnd, "지원되는 HWPX 저장 수식 셀이나 그 바로 오른쪽 셀을 선택하세요.");
        };
        let reviewed = RefCell::new(None);
        self.file_prompt.set(true);
        let answer = dialog::approve_stored_formula_edit(hwnd, &initial, &|formula, format| {
            reviewed.replace(None);
            let preview = self.preview.try_borrow().map_err(|_| "현재 표를 읽을 수 없습니다.")?;
            let approval = preview.preview_selected_formula_edit(&target, source, formula, format)
                .map_err(|_| "직접 참조 수식과 표시 형식, 원본 및 선택을 확인하세요.")?;
            let result = format!("{}행 {}열 · {} → {}", u32::from(source.row) + 1,
                u32::from(source.column) + 1, approval.stored(), approval.calculated());
            reviewed.replace(Some(approval));
            Ok(result)
        });
        self.file_prompt.set(false);
        match answer {
            Ok(Some(_)) => {}
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "저장 수식 편집 창을 열 수 없습니다."),
        }
        if self.tsf_is_composing() || self.active_document_tab() != tab || !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, CALCULATION_STALE);
        }
        let Some(approval) = reviewed.into_inner() else { return self.set_notice(hwnd, CALCULATION_STALE); };
        self.run_edit_key(hwnd, |preview| {
            if super::window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                != super::document_tab_session::TabProtection::Unprotected
            {
                return preview.show_notice(CALCULATION_STALE);
            }
            match preview.apply_adjacent_sum_refresh(&target, approval) {
                Ok(true) => preview.show_notice("수식과 표시 형식을 문서에 적용했습니다. 저장으로 파일에 반영할 수 있습니다."),
                Ok(false) => preview.show_notice("기존 수식과 표시 형식이 같습니다."),
                Err(DocumentError::StaleVersion) => preview.show_notice(CALCULATION_STALE),
                Err(_) => preview.show_notice("저장 후 문서 보존을 확인할 수 없어 변경하지 않았습니다."),
            }
        });
    }

    pub(super) fn run_table_calculation(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return self.set_notice(hwnd, "현재 표 계산을 실행할 수 없습니다.");
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에는 표 계산을 적용할 수 없습니다.");
        }
        let can_apply = || self.active_document_tab() == tab && self.active_document_allows_cell_edit();
        let target = self.preview.borrow().calculation_target();
        let Some(target) = target else {
            return self.set_notice(hwnd, "결과를 입력할 단순 표 셀을 선택하세요.");
        };
        let refresh = self.preview.borrow().adjacent_sum_refresh(&target);
        let initial_formula = refresh.as_ref().map(|(_, approval)| approval.expression().to_owned())
            .or_else(|| self.preview.borrow().adjacent_stored_sum(&target));
        // N009: the stored formula cell itself may be the selection, not its right neighbour.
        let place = if target.is_stored_formula_cell() { "선택한 저장 수식" } else { "왼쪽 저장 수식" };
        let summary = refresh.as_ref().map(|(cell, approval)| format!(
            "{place} · {}행 {}열 · 필드 {}\r\n{}   저장 {} → 계산 {}",
            u32::from(cell.row) + 1, u32::from(cell.column) + 1, approval.field_id(),
            approval.expression(), approval.stored(), approval.calculated(),
        ));
        let refresh_approved = std::cell::Cell::new(false);
        let approval = dialog::approve_calculation(hwnd, &|formula, format| {
            self.preview.try_borrow().map_err(|_| "현재 표를 읽을 수 없습니다.")?
                .preview_calculation(&target, formula, format).map_err(|error| match error {
                DocumentError::StaleVersion => "선택이 바뀌었습니다. 창을 닫고 다시 계산하세요.",
                DocumentError::InvalidTableFormula => "수식과 참조 셀을 확인하세요.",
                _ => "선택한 셀을 계산할 수 없습니다.",
            })
        }, Some(&|formula, format, calculated| {
            self.preview.try_borrow().ok()?.sum_preview_matches_stored(&target, formula, format, calculated)
        }), initial_formula.as_deref(), summary.as_deref().map(|text| (text, &refresh_approved)));
        if refresh_approved.get() && !self.file_prompt.get() && !self.tsf_is_composing() {
            if !can_apply() {
                return self.set_notice(hwnd, "선택 또는 원본 보호 상태가 바뀌었습니다. 다시 계산하세요.");
            }
            if let Some((_, approval)) = refresh {
                self.run_edit_key(hwnd, |preview| match preview.apply_adjacent_sum_refresh(&target, approval) {
                    Ok(true) => preview.show_notice(&format!("{place} 결과를 갱신했습니다.")),
                    Ok(false) => preview.show_notice("저장된 수식 결과가 이미 같습니다."),
                    Err(DocumentError::StaleVersion) => preview.show_notice(CALCULATION_STALE),
                    Err(_) => preview.show_notice("저장 수식 결과를 갱신할 수 없습니다."),
                });
            }
            return;
        }
        let approval = match approval {
            Ok(Some(approval)) => approval,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "표 계산 창을 열 수 없습니다."),
        };
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        if !can_apply() {
            return self.set_notice(hwnd, "선택 또는 원본 보호 상태가 바뀌었습니다. 다시 계산하세요.");
        }
        self.run_edit_key(hwnd, |preview| {
            match preview.apply_calculation(&target, &approval.formula, approval.format, &approval.value) {
                Ok(true) => preview.show_notice("계산 결과를 셀에 입력했습니다."),
                Ok(false) => preview.show_notice("셀의 기존 값과 계산 결과가 같습니다."),
                Err(DocumentError::StaleVersion) => preview.show_notice(CALCULATION_STALE),
                Err(_) => preview.show_notice("계산 결과를 적용할 수 없습니다."),
            }
        });
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::preview::CalculationFormat;
    use super::super::window_tabs_test::{click_table_cell, shortcut};
    use jueony_editor_native::{CellParagraph, DocumentFormat, Paragraph, TableDimensions, TablePrecision, TextPosition};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetDlgItem, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, IDCANCEL, IDOK, KillTimer, SetDlgItemTextW,
        PeekMessageW, PM_REMOVE, SendMessageW, SW_SHOWNOACTIVATE, WM_QUIT, WS_POPUP,
    };

    #[derive(Clone, Copy)]
    enum Mode {
        Apply,
        Stale,
        Format { precision: TablePrecision, grouped: bool, expected: &'static str },
        FormulaApply,
        FormulaCancel,
        FormulaGrid { stale: bool, output: FormulaFillOutput },
        FixedValuesDependent,
        CalculationUnchanged,
        RecalculateAdjacentSum,
        StoredRefresh { supported: bool, stale: bool },
        EditStoredFormula,
        CalculationOverflow,
        FormulaOverflow,
    }

    struct Driver {
        preview: *const RefCell<Preview>,
        mode: Mode,
        cancel: bool,
        attempts: u16,
        observed: bool,
    }

    thread_local! {
        static DRIVER: RefCell<Option<Driver>> = const { RefCell::new(None) };
        static SOURCE_CHANGE: RefCell<Option<SourceChange>> = const { RefCell::new(None) };
        static SOURCE_LOCK: RefCell<Option<std::fs::File>> = const { RefCell::new(None) };
        static SAVE_ERROR_OBSERVED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    enum SourceChange {
        Replace(PathBuf),
        Lock(PathBuf),
        Readonly(PathBuf),
    }

    unsafe extern "system" fn close_save_error(code: i32, word: WPARAM, data: LPARAM) -> LRESULT {
        use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, CWPRETSTRUCT, GetClassNameW, PostMessageW, WM_INITDIALOG, WM_SHOWWINDOW};
        if code >= 0 && !SAVE_ERROR_OBSERVED.get() {
            let message = unsafe { &*(data.0 as *const CWPRETSTRUCT) };
            if matches!(message.message, WM_INITDIALOG | WM_SHOWWINDOW) {
                let mut class = [0_u16; 16];
                let class_len = unsafe { GetClassNameW(message.hwnd, &mut class) }.max(0) as usize;
                let mut title = [0_u16; 32];
                let length = unsafe { GetWindowTextW(message.hwnd, &mut title) }.max(0) as usize;
                if class[..class_len].iter().copied().eq("#32770".encode_utf16())
                    && title[..length].iter().copied().eq("Jueony".encode_utf16())
                    && unsafe { PostMessageW(Some(message.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
                {
                    SAVE_ERROR_OBSERVED.set(true);
                }
            }
        }
        unsafe { CallNextHookEx(None, code, word, data) }
    }

    #[test]
    #[ignore = "creates an inactive Win32 desktop and runs the calculation modal"]
    fn native_table_calculation_modal_round_trip() {
        const WORKER: &str = "JUEONY_CALCULATION_MODAL_TEST_WORKER";
        if std::env::var_os(WORKER).is_none() {
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "--nocapture",
                    "window::window_table_calculation::tests::native_table_calculation_modal_round_trip"])
                .env(WORKER, "1")
                .output().unwrap();
            let stdout = String::from_utf8_lossy(&result.stdout);
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(result.status.success(), "{stdout}\n{stderr}");
            print!("{stdout}");
            eprint!("{stderr}");
            return;
        }
        windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
            mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread_id: u32) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> windows::core::BOOL);
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
        windows::core::link!("kernel32.dll" "system" fn GetThreadLocale() -> u32);
        windows::core::link!("kernel32.dll" "system" fn SetThreadLocale(locale: u32) -> windows::core::BOOL);
        std::thread::spawn(|| {
            let initial_locale = unsafe { GetThreadLocale() };
            let test_locale = 0x040c; // French (France) uses a decimal comma.
            assert!(unsafe { SetThreadLocale(test_locale) }.as_bool());
            // Establish the process's default UI desktop before opening a private one.
            let default_owner = create_owner();
            let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
            unsafe { DestroyWindow(default_owner) }.unwrap();
            let name: Vec<_> = format!("Jueony-Calculation-{}", std::process::id()).encode_utf16().chain([0]).collect();
            let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), std::ptr::null(), 0, 0x0087, std::ptr::null()) };
            assert!(!desktop.is_invalid(), "{}", Error::from_thread());
            assert!(unsafe { SetThreadDesktop(desktop) }.as_bool(), "{}", Error::from_thread());
            let result = std::panic::catch_unwind(|| {
                for extension in ["hwp", "hwpx"] {
                    let formats = [
                        (TablePrecision::Integer, "1234", "1,234"),
                        (TablePrecision::OneDecimal, "1234.5", "1,234.5"),
                        (TablePrecision::TwoDecimals, "1234.46", "1,234.46"),
                    ].into_iter().flat_map(|(precision, plain, grouped)| [
                        Mode::Format { precision, grouped: false, expected: plain },
                        Mode::Format { precision, grouped: true, expected: grouped },
                    ]);
                    for mode in [Mode::Apply, Mode::Stale].into_iter().chain(formats) {
                        exercise(extension, mode);
                        assert_eq!(unsafe { GetThreadLocale() }, test_locale);
                        let mut message = MSG::default();
                        unsafe { let _ = PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE); }
                    }
                }
            });
            assert!(unsafe { SetThreadDesktop(previous) }.as_bool(), "failed to restore desktop: {}", Error::from_thread());
            assert!(unsafe { SetThreadLocale(initial_locale) }.as_bool());
            result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            if !unsafe { CloseDesktop(desktop) }.as_bool() {
                let error = Error::from_thread();
                assert_eq!(error.code(), HRESULT::from_win32(170), "{error}");
                // Windows may still own a reference on this desktop. The dedicated
                // worker exits after this test and releases the remaining handle.
                eprintln!("The isolated desktop is still busy and will be released at worker exit.");
            }
        }).join().unwrap();
    }

    #[test]
    #[ignore = "requires permission to create an inactive Win32 desktop"]
    fn native_g122_calculation_menu_formats_and_late_source_guard() {
        use super::super::window_tabs_test::edit_menu_enabled;
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};

        on_test_desktop("G122CalculationMenu", |_| {
            let window = Window::create().unwrap();
            let owner = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(owner).unwrap();
            let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path().join("work");
            std::fs::create_dir(&root).unwrap();
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::Workspaces).unwrap();
            let directory = profile.ensure().unwrap();
            let mut store = WorkspaceStore::open(&directory).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) =
                store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap() else { panic!() };
            store.set_work_root(workspace, Some(&root)).unwrap();
            let root_policy = store.state().workspace(workspace).unwrap().work_root().unwrap();
            let policy = WorkspaceMutations::for_workspace(root_policy, &directory, workspace).unwrap();
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let anchor = Paragraph { section: 0, index: 0 };
            let mut seed = editor.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 3).unwrap();
            let table = editor.tables(seed, anchor).unwrap()[0];
            let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
            for (column, replacement) in [(0, "2"), (1, "old"), (2, "neighbor")] {
                seed = editor.replace_cell_text(jueony_editor_native::ReplaceCellText {
                    version: seed, range: jueony_editor_native::CellTextRange { paragraph: cell(column), bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let menu = |command: MenuCommand| {
                unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), None) };
            };
            let run = |mode, cancel| {
                DRIVER.replace(Some(Driver { preview: &state.preview, mode, cancel, attempts: 0, observed: false }));
                assert_ne!(unsafe { SetTimer(Some(owner), 223, 25, Some(drive)) }, 0);
                menu(MenuCommand::CalculateTableCell);
                let _ = unsafe { KillTimer(Some(owner), 223) };
                assert!(DRIVER.take().is_some_and(|driver| driver.observed));
            };
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
                let bytes = editor.encode_document(seed, format).unwrap();
                let filename = format!("source.{extension}");
                let path = root.join(&filename);
                let relative = FolderRelativePath::parse(Path::new(&filename)).unwrap();
                state.load_view_profile(profile.with_area(ProfileArea::ViewPreferences));
                std::fs::write(&path, &bytes).unwrap();
                state.open_document_path(owner, path.clone());
                let command = MenuCommand::CalculateTableCell;
                assert!(state.preview.borrow().calculation_target().is_none());
                assert!(!edit_menu_enabled(owner, command));
                click_table_cell(&window, 0, 1, false);
                assert!(edit_menu_enabled(owner, command));
                policy.protect_file(&relative, true).unwrap();
                assert!(state.preview.borrow().calculation_target().is_some());
                assert!(!edit_menu_enabled(owner, command));
                let protected_version = stamp();
                menu(command);
                assert_eq!(state.preview.borrow().notice(), Some("보호된 문서에는 표 계산을 적용할 수 없습니다."));
                assert_eq!(stamp(), protected_version);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                policy.protect_file(&relative, false).unwrap();
                assert!(edit_menu_enabled(owner, command));
                state.view_profile.replace(None);
                for (precision, grouped, expected) in [
                    (TablePrecision::Integer, false, "1234"), (TablePrecision::Integer, true, "1,234"),
                    (TablePrecision::OneDecimal, false, "1234.5"), (TablePrecision::OneDecimal, true, "1,234.5"),
                    (TablePrecision::TwoDecimals, false, "1234.46"), (TablePrecision::TwoDecimals, true, "1,234.46"),
                ] {
                    state.preview.borrow_mut().open_file(path.clone()).unwrap();
                    click_table_cell(&window, 0, 1, false);
                    let before = stamp();
                    let mode = Mode::Format { precision, grouped, expected };
                    run(mode, true);
                    menu(MenuCommand::Undo);
                    assert_eq!(stamp(), before);
                    run(mode, false);
                    assert_eq!(stamp().revision, before.revision + 1, "{extension}/{expected}: {:?}", state.preview.borrow().notice());
                    if precision == TablePrecision::Integer && !grouped {
                        use std::os::windows::fs::OpenOptionsExt;
                        use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, SetWindowsHookExW, UnhookWindowsHookEx, WH_CALLWNDPROCRET};
                        let approved = stamp();
                        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
                        SAVE_ERROR_OBSERVED.set(false);
                        let ui_thread = unsafe { GetWindowThreadProcessId(owner, None) };
                        let hook = unsafe { SetWindowsHookExW(WH_CALLWNDPROCRET, Some(close_save_error), None, ui_thread) }.unwrap();
                        let saved = state.save_file(owner, false);
                        unsafe { UnhookWindowsHookEx(hook) }.unwrap();
                        assert!(!saved);
                        assert!(SAVE_ERROR_OBSERVED.get());
                        drop(lock);
                        assert_eq!(stamp(), approved);
                        assert!(state.preview.borrow().has_unsaved_changes());
                        assert_eq!(std::fs::read(&path).unwrap(), bytes);
                        println!("{extension}: failed document save showed an error and retained the unsaved calculation");
                    }
                    let output = scratch.path().join(format!("result-{expected}.{extension}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let saved = editor.open_file(output).unwrap();
                    assert_eq!(editor.cell_paragraph(saved, cell(1)), Ok(expected));
                    assert_eq!(editor.cell_paragraph(saved, cell(0)), Ok("2"));
                    assert_eq!(editor.cell_paragraph(saved, cell(2)), Ok("neighbor"));
                    menu(MenuCommand::Undo);
                    let undone = stamp();
                    menu(MenuCommand::Undo);
                    assert_eq!(stamp(), undone);
                    click_table_cell(&window, 0, 1, false);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "old");
                }
                for (case, action) in [("selection", None), ("sharing-lock", Some(SourceChange::Lock(path.clone()))),
                    ("same-bytes", Some(SourceChange::Replace(path.clone())))] {
                    state.preview.borrow_mut().open_file(path.clone()).unwrap();
                    click_table_cell(&window, 0, 1, false);
                    let before = stamp();
                    SOURCE_CHANGE.replace(action);
                    run(if case == "selection" { Mode::Stale } else { Mode::Apply }, false);
                    assert!(SOURCE_CHANGE.take().is_none());
                    assert_eq!(SOURCE_LOCK.take().is_some(), case == "sharing-lock");
                    assert_eq!(state.preview.borrow().notice(), Some(CALCULATION_STALE), "{extension}/{case}");
                    menu(MenuCommand::Undo);
                    assert_eq!(stamp(), before);
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    println!("{extension}/{case}: no success status, edit or Undo");
                }
                println!("{extension}: 6 independently formatted results, cancel, reopen and one Undo");
            }
        });
    }

    fn create_owner() -> HWND {
        unsafe { CreateWindowExW(
            WINDOW_EX_STYLE::default(), w!("STATIC"), w!("표 계산 테스트"),
            WS_POPUP, 0, 0, 300, 160, None, None, Some(GetModuleHandleW(None).unwrap().into()), None,
        ) }.unwrap()
    }

    #[test]
    fn native_formula_fill_menu_opens_and_saves_both_formats() {
        on_test_desktop("FormulaFill", |_| {
            let window = Window::create().unwrap();
            let owner = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(owner).unwrap();
            let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let command = |menu: MenuCommand| unsafe {
                SendMessageW(owner, WM_COMMAND, Some(WPARAM(menu as usize)), None)
            };
            for extension in ["hwp", "hwpx"] {
                let input = scratch.path().join(format!("source.{extension}"));
                let output = scratch.path().join(format!("filled.{extension}"));
                let original = {
                    use rhwp_wrap::{BodyParagraph, CellTextRange, DocumentEdit, NewDocument, TextPosition, TextRange};
                    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
                    let body = BodyParagraph { section: 0, paragraph: 0 };
                    fixture.apply(DocumentEdit::ReplaceText {
                        range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "X",
                    }).unwrap();
                    fixture.apply(DocumentEdit::InsertTable {
                        at: TextPosition { paragraph: body, byte: 1 }, rows: 3, columns: 2,
                    }).unwrap();
                    let table = fixture.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).unwrap()[0];
                    for (row, value) in [(0, "2"), (1, "4")] {
                        let paragraph = rhwp_wrap::CellParagraph { table, row, column: 0, paragraph: 0 };
                        fixture.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, value).unwrap();
                    }
                    let format = if extension == "hwp" { rhwp_wrap::DocumentFormat::Hwp } else { rhwp_wrap::DocumentFormat::Hwpx };
                    let bytes = fixture.encode(format).unwrap();
                    std::fs::write(&input, &bytes).unwrap();
                    bytes
                };
                state.open_document_path(owner, input.clone());
                shortcut(state, owner, VK_RIGHT.0, false, true);
                let mut review = state.preview.borrow().capture_agent_tool_review(None).unwrap();
                review.receive(vec![AgentToolCall {
                    id: "formula-stale".into(), name: REPLACE_BODY_TOOL.into(), slot: 0, replacement: "Y".into(),
                }]).unwrap();
                review.confirm().unwrap();
                click_table_cell(&window, 0, 1, false);
                shortcut(state, owner, VK_F5.0, false, false);
                shortcut(state, owner, VK_DOWN.0, false, false);
                assert!(state.preview.borrow().formula_fill_target().is_some());

                let revision = || state.preview.borrow().page_with_version().unwrap().0.revision;
                let has_result = || state.preview.borrow().page().unwrap().text.iter().any(|run| run.text == "6.00");
                let original_revision = revision();
                for mode in [Mode::FormulaCancel, Mode::FormulaApply] {
                    DRIVER.with(|driver| driver.replace(Some(Driver {
                        preview: &state.preview, mode, cancel: false, attempts: 0, observed: false,
                    })));
                    assert_ne!(unsafe { SetTimer(Some(owner), 222, 25, Some(drive)) }, 0);
                    command(MenuCommand::FillTableFormulas);
                    let _ = unsafe { KillTimer(Some(owner), 222) };
                    assert!(DRIVER.with(|driver| driver.borrow_mut().take().is_some_and(|driver| driver.observed)));
                    let applied = matches!(mode, Mode::FormulaApply);
                    assert_eq!(revision(), original_revision + u64::from(applied));
                    assert_eq!(has_result(), applied);
                }
                let filled_revision = revision();
                assert!(state.preview.borrow_mut().apply_agent_tool_review(review).is_err());
                assert_eq!(revision(), filled_revision);
                command(MenuCommand::Undo);
                assert!(!has_result());
                command(MenuCommand::Redo);
                assert!(has_result());
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut reopened_preview = Preview::new().unwrap();
                reopened_preview.open_file(output.clone()).unwrap();
                let page = reopened_preview.page().unwrap();
                for result in ["4.00", "6.00"] {
                    assert!(page.text.iter().any(|run| run.text == result));
                }
                let mut editor = jueony_editor_native::open();
                let reopened = editor.open_document(&std::fs::read(output).unwrap()).unwrap();
                assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index: 0 }).unwrap(), "X");
                let table = (0..3).find_map(|index| editor.tables(reopened, Paragraph { section: 0, index })
                    .ok()?.into_iter().next()).unwrap();
                for (row, value) in [(0, "2"), (1, "4")] {
                    let cell = CellParagraph { table, row, column: 0, paragraph: 0 };
                    assert_eq!(editor.cell_paragraph(reopened, cell).unwrap(), value);
                }
                assert_eq!(std::fs::read(&input).unwrap(), original);
                for change in [SourceChange::Lock(input.clone()), SourceChange::Replace(input.clone())] {
                    let locked = matches!(&change, SourceChange::Lock(_));
                    state.preview.borrow_mut().open_file(input.clone()).unwrap();
                    click_table_cell(&window, 0, 1, false);
                    shortcut(state, owner, VK_F5.0, false, false);
                    shortcut(state, owner, VK_DOWN.0, false, false);
                    assert!(state.preview.borrow().formula_fill_target().is_some());
                    let before = revision();
                    SOURCE_CHANGE.replace(Some(change));
                    DRIVER.replace(Some(Driver {
                        preview: &state.preview, mode: Mode::FormulaApply, cancel: false,
                        attempts: 0, observed: false,
                    }));
                    assert_ne!(unsafe { SetTimer(Some(owner), 222, 25, Some(drive)) }, 0);
                    command(MenuCommand::FillTableFormulas);
                    let _ = unsafe { KillTimer(Some(owner), 222) };
                    assert!(DRIVER.take().is_some_and(|driver| driver.observed));
                    assert!(SOURCE_CHANGE.take().is_none());
                    assert_eq!(SOURCE_LOCK.take().is_some(), locked);
                    assert_eq!(state.preview.borrow().notice(), Some(CALCULATION_STALE));
                    assert_eq!(revision(), before);
                    assert!(!has_result());
                    command(MenuCommand::Undo);
                    assert_eq!(revision(), before);
                    assert_eq!(std::fs::read(&input).unwrap(), original);
                }
                exercise_formula_grid(&window, scratch.path(), extension, FormulaFillOutput::StoredFormula);
                exercise_formula_grid(&window, scratch.path(), extension, FormulaFillOutput::PlainValue);
            }
            exercise_hwp_sum_copy(&window, scratch.path());
        });
    }

    fn exercise_hwp_sum_copy(window: &Window, scratch: &std::path::Path) {
        use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;
        use crate::window::window_tabs_test::{click_table_cell, edit_menu_enabled};
        use sha2::{Digest, Sha256};

        let state = &window.state;
        let hwnd = window.hwnd;
        let bytes = include_bytes!("../tests/fixtures/n009-verified-sum-copy.hwp");
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), "6edce8c3ee2498f02a934d41cd474dc39aace1baeb21d9a0e236da7d270c31a6");
        let source = scratch.join("sum-copy-source.hwp");
        std::fs::write(&source, bytes).unwrap();
        let mut editor = jueony_editor_native::open();
        let original = editor.open_file(source.clone()).unwrap();
        let original_source = editor.verified_streaming_view_source(original).unwrap();
        assert!(state.create_document_tab(hwnd, Some(source.clone())));
        window.draw_initial_frame().unwrap();
        click_table_cell(window, 0, 2, false);
        let before = state.preview.borrow().document_version();
        let tab = state.active_document_tab();
        let command = |menu: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
        assert!(edit_menu_enabled(hwnd, MenuCommand::SaveHwpSumCopy));
        let target = scratch.join("sum-copy-result.hwp");
        for cancel in [true, false] {
            FORM_SAVE_REQUEST.set(Some((target.clone(), cancel)));
            command(MenuCommand::SaveHwpSumCopy);
            assert!(FORM_SAVE_REQUEST.take().is_none(), "copy picker did not open: {:?}", state.preview.borrow().notice());
            assert_eq!(target.exists(), !cancel, "{:?}", state.preview.borrow().notice());
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().document_version(), before);
            assert_eq!(editor.verified_streaming_view_source(original).unwrap(), original_source);
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
        }
        let saved = std::fs::read(&target).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&saved)), "9cfc59ded8611f26434a63cbd130ae6f35fafedd0bbbd96648534ddc8463851b");
        let reopened = editor.open_file(target.clone()).unwrap();
        let table = editor.tables(original, Paragraph { section: 0, index: 0 }).unwrap()[0];
        let field = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        assert_eq!(editor.stored_formula_parts(original, field), Some(("=SUM(A1:A2)", "%.0f", "3")));
        assert_eq!(editor.stored_formula_parts(reopened, field), Some(("=SUM(A1:A2)", "%.0f", "9")));

        let approval = editor.preview_bound_hwp_sum_copy(original, field).unwrap();
        assert!(matches!(editor.save_bound_hwp_sum_copy(original, approval, target.clone()), Err(jueony_editor_native::FileError::TargetExists)));
        assert_eq!(std::fs::read(target).unwrap(), saved);
        let approval = editor.preview_bound_hwp_sum_copy(original, field).unwrap();
        let displaced = scratch.join("sum-copy-displaced.hwp");
        std::fs::rename(&source, &displaced).unwrap();
        std::fs::copy(&displaced, &source).unwrap();
        let replacement = editor.open_file(source.clone()).unwrap();
        let replacement = editor.verified_streaming_view_source(replacement).unwrap();
        assert_eq!(replacement.path, original_source.path);
        assert_eq!(replacement.content, original_source.content);
        assert_ne!(replacement.generation, original_source.generation);
        let displaced_document = editor.open_file(displaced.clone()).unwrap();
        assert_eq!(editor.verified_streaming_view_source(displaced_document).unwrap().generation, original_source.generation);
        let stale = scratch.join("sum-copy-stale.hwp");
        assert!(matches!(editor.save_bound_hwp_sum_copy(original, approval, stale.clone()), Err(jueony_editor_native::FileError::ExternalChange)));
        assert!(!stale.exists());
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        assert_eq!(std::fs::read(displaced).unwrap(), bytes);
        assert!(editor.undo(original).is_err());
        println!("HWP stored SUM sealed copy: UI cancel and save, exact candidate bytes, source FileId, occupied target and late source replacement verified");

        use jueony_editor_native::{CellTextRange, ReplaceCellText};
        let mut staged = reopened;
        for (row, replacement) in [(0, "4"), (1, "8")] {
            let paragraph = CellParagraph { row, column: 0, ..field };
            let previous = editor.cell_paragraph(staged, paragraph).unwrap();
            if previous != replacement {
                let range = CellTextRange { paragraph, bytes: 0..previous.len() };
                staged = editor.replace_cell_text(ReplaceCellText { version: staged, range, replacement }).unwrap().version;
            }
        }
        assert_eq!(editor.stored_formula_parts(staged, field), Some(("=SUM(A1:A2)", "%.0f", "9")));
        let growth_source = scratch.join("sum-copy-growth-source.hwp");
        let growth_bytes = editor.encode_document(staged, DocumentFormat::Hwp).unwrap();
        std::fs::write(&growth_source, &growth_bytes).unwrap();
        assert!(state.create_document_tab(hwnd, Some(growth_source.clone())));
        window.draw_initial_frame().unwrap();
        click_table_cell(window, 0, 2, false);
        assert!(edit_menu_enabled(hwnd, MenuCommand::SaveHwpSumCopy));
        let before = state.preview.borrow().document_version();
        let growth_target = scratch.join("sum-copy-growth-result.hwp");
        FORM_SAVE_REQUEST.set(Some((growth_target.clone(), false)));
        command(MenuCommand::SaveHwpSumCopy);
        assert!(FORM_SAVE_REQUEST.take().is_none(), "{:?}", state.preview.borrow().notice());
        let saved_growth = editor.open_file(growth_target).unwrap();
        assert_eq!(editor.stored_formula_parts(saved_growth, field), Some(("=SUM(A1:A2)", "%.0f", "12")));
        assert_eq!(state.preview.borrow().document_version(), before);
        command(MenuCommand::Undo);
        assert_eq!(state.preview.borrow().document_version(), before);
        assert_eq!(std::fs::read(growth_source).unwrap(), growth_bytes);
    }

    fn exercise_formula_grid(window: &Window, scratch: &std::path::Path, extension: &str, output: FormulaFillOutput) {
        use super::super::window_tabs_test::edit_menu_enabled;
        use jueony_editor_native::{CellTextRange, PageLength, ReplaceCellText, open};
        use windows::Win32::UI::Input::KeyboardAndMouse::{SetActiveWindow, SetFocus, VK_UP};

        let (hwnd, state) = (window.hwnd, &window.state);
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let inserted = editor.insert_table_with_width(blank, at, 4, 4, PageLength(41_500)).unwrap();
        let table = inserted.table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let inputs = [(0, 0, "2"), (0, 1, "3"), (1, 0, "5"), (1, 1, "7"), (2, 1, "3"), (3, 1, "이웃")];
        let mut version = inserted.version;
        for (row, column, replacement) in inputs {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let format = if extension == "hwp" { DocumentFormat::Hwp } else { DocumentFormat::Hwpx };
        let bytes = editor.encode_document(version, format).unwrap();
        if output == FormulaFillOutput::PlainValue {
            use jueony_editor_native::{TableFormulaFill, TableValueEdit};
            let request = TableFormulaFill {
                first: cell(2, 2), through: (2, 3), template: "=B3+$A$1",
                precision: TablePrecision::TwoDecimals, group_thousands: false,
            };
            assert_eq!(editor.preview_table_formula_values(version, request).unwrap(), ["5.00", "7.00"]);
            assert_eq!(editor.preview_table_formula_values(version, TableFormulaFill { template: "=C3+1", ..request }),
                Err(DocumentError::InvalidTableFormula));
            let changed_approval = ["4.00", "50.00", "7.00", "9.00"].map(str::to_owned);
            assert_eq!(editor.edit_table_values(version, TableValueEdit::FillFormulaValues {
                request: TableFormulaFill { through: (3, 3), template: "=A1+$A$1", ..request }, approved: &changed_approval,
            }), Err(DocumentError::InvalidRange));
            assert_eq!(editor.encode_document(version, format).unwrap(), bytes);
        }
        let (mode, fill) = match output {
            FormulaFillOutput::StoredFormula => ("formula", MenuCommand::FillTableFormulas),
            FormulaFillOutput::PlainValue => ("values", MenuCommand::FillTableFormulaValues),
        };
        let input = scratch.join(format!("grid-{mode}-input.{extension}"));
        std::fs::write(&input, &bytes).unwrap();
        state.open_document_path(hwnd, input.clone());
        let select = || {
            unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
            window.draw_initial_frame().unwrap();
            click_table_cell(window, 3, 3, false);
            for key in [VK_F5, VK_LEFT, VK_UP] { shortcut(state, hwnd, key.0, false, false); }
            let preview = state.preview.borrow();
            assert!(preview.formula_fill_target().is_some(), "{extension}: visible formula grid");
        };
        let command = |menu: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
        let revision = || state.preview.borrow().document_version().revision;
        select();
        assert!(edit_menu_enabled(hwnd, fill));
        let before = revision();
        let old_page = state.preview.borrow().page().unwrap().clone();
        let permissions = std::fs::metadata(&input).unwrap().permissions();
        let mut readonly = permissions.clone();
        readonly.set_readonly(true);
        std::fs::set_permissions(&input, readonly).unwrap();
        command(fill);
        std::fs::set_permissions(&input, permissions.clone()).unwrap();
        assert_eq!(state.preview.borrow().notice(), Some(CALCULATION_STALE));
        assert_eq!(revision(), before);
        assert_eq!(state.preview.borrow().page(), Some(&old_page));

        select();
        SOURCE_CHANGE.replace(Some(SourceChange::Readonly(input.clone())));
        DRIVER.replace(Some(Driver {
            preview: &state.preview, mode: Mode::FormulaGrid { stale: false, output },
            cancel: false, attempts: 0, observed: false,
        }));
        assert_ne!(unsafe { SetTimer(Some(hwnd), 222, 25, Some(drive)) }, 0);
        command(fill);
        let _ = unsafe { KillTimer(Some(hwnd), 222) };
        assert!(std::fs::metadata(&input).unwrap().permissions().readonly());
        std::fs::set_permissions(&input, permissions).unwrap();
        assert!(DRIVER.take().is_some_and(|driver| driver.observed));
        assert!(SOURCE_CHANGE.take().is_none());
        assert_eq!(state.preview.borrow().notice(), Some(CALCULATION_STALE));
        command(MenuCommand::Undo);
        assert_eq!(revision(), before);
        assert_eq!(state.preview.borrow().page(), Some(&old_page));
        assert_eq!(std::fs::read(&input).unwrap(), bytes);

        for (cancel, stale) in [(true, false), (false, true), (false, false)] {
            select();
            DRIVER.replace(Some(Driver {
                preview: &state.preview, mode: Mode::FormulaGrid { stale, output }, cancel, attempts: 0, observed: false,
            }));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 222, 25, Some(drive)) }, 0);
            command(fill);
            let _ = unsafe { KillTimer(Some(hwnd), 222) };
            assert!(DRIVER.take().is_some_and(|driver| driver.observed), "{extension}: grid preview, cancel={cancel}, stale={stale}");
            assert_eq!(revision(), before + u64::from(!cancel && !stale));
        }
        let edited_page = state.preview.borrow().page().unwrap().clone();
        assert_eq!(edited_page.table_cells, old_page.table_cells);
        command(MenuCommand::Undo);
        assert_eq!(state.preview.borrow().page(), Some(&old_page));
        let undone = revision();
        command(MenuCommand::Undo);
        assert_eq!(revision(), undone);
        command(MenuCommand::Redo);
        assert_eq!(state.preview.borrow().page(), Some(&edited_page));

        let saved_path = scratch.join(format!("grid-{mode}-output.{extension}"));
        state.preview.borrow_mut().save_new_file(saved_path.clone()).unwrap();
        let saved = editor.open_file(saved_path).unwrap();
        let page = editor.page_layout(saved, 0..1).unwrap().pages.remove(0);
        let expected = [
            (2, 2, "=A1+A1", "4.00"), (2, 3, "=B1+A1", "5.00"),
            (3, 2, "=A2+A1", "7.00"), (3, 3, "=B2+A1", "9.00"),
        ];
        for (row, column, formula, text) in expected {
            let target = cell(row, column);
            if output == FormulaFillOutput::StoredFormula {
                assert_eq!(editor.stored_formula_parts(saved, target), Some((formula, "%.2f", text)),
                    "{extension}: stored formula in cell {row},{column}");
            } else {
                assert_eq!(editor.stored_formula_parts(saved, target), None);
                assert_eq!(editor.cell_paragraph(saved, target), Ok(text));
            }
            let bounds = page.table_cells.iter().find(|cell| (cell.table, cell.row, cell.column) == (table, row, column)).unwrap().bounds;
            assert!(page.text.iter().any(|run| run.text == text && run.bounds.x >= bounds.x
                && run.bounds.x < bounds.x + bounds.width && run.bounds.y >= bounds.y
                && run.bounds.y < bounds.y + bounds.height), "{extension}: {text} inside cell {row},{column}");
        }
        for (row, column, text) in inputs {
            assert_eq!(editor.cell_paragraph(saved, cell(row, column)), Ok(text));
        }
        assert_eq!(std::fs::read(input).unwrap(), bytes);
        if output == FormulaFillOutput::PlainValue {
            let changed = editor.replace_cell_text(ReplaceCellText {
                version: saved, range: CellTextRange { paragraph: cell(0, 0), bytes: 0..1 }, replacement: "99",
            }).unwrap().version;
            for (row, column, _, text) in expected {
                assert_eq!(editor.cell_paragraph(changed, cell(row, column)), Ok(text));
            }

            let original = editor.open_document(&bytes).unwrap();
            let seeded = editor.replace_cell_text(ReplaceCellText {
                version: original, range: CellTextRange { paragraph: cell(2, 2), bytes: 0..0 }, replacement: "1",
            }).unwrap().version;
            let formula = editor.fill_table_formulas(seeded, jueony_editor_native::TableFormulaFill {
                first: cell(0, 3), through: (0, 3), template: "=C3",
                precision: TablePrecision::TwoDecimals, group_thousands: false,
            }).unwrap();
            let dependent = scratch.join(format!("grid-values-dependent.{extension}"));
            let dependent_bytes = editor.encode_document(formula, format).unwrap();
            std::fs::write(&dependent, &dependent_bytes).unwrap();
            state.open_document_path(hwnd, dependent.clone());
            select();
            let before = revision();
            DRIVER.replace(Some(Driver {
                preview: &state.preview, mode: Mode::FixedValuesDependent, cancel: true, attempts: 0, observed: false,
            }));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 222, 25, Some(drive)) }, 0);
            command(fill);
            let _ = unsafe { KillTimer(Some(hwnd), 222) };
            assert!(DRIVER.take().is_some_and(|driver| driver.observed), "{extension}: existing dependent was not rejected");
            command(MenuCommand::Undo);
            assert_eq!(revision(), before);
            assert_eq!(std::fs::read(dependent).unwrap(), dependent_bytes);
        }
        println!("{extension}/{mode}: rectangular overflow, cancellation, stale selection, one Undo, and four saved owners/results");
    }

    fn exercise(extension: &str, mode: Mode) {
        let owner = create_owner();
        let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
        let preview = RefCell::new(Preview::new().unwrap());
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(format!("calculated.{extension}"));
        let (original, target) = {
            let mut preview = preview.borrow_mut();
            let at = preview.body_insertion().unwrap();
            preview.insert_table(at, TableDimensions { rows: 2, columns: 3 }, None).unwrap();
            assert!(preview.committed_unit(u16::from(b'2')));
            preview.move_table_cell(false);
            for unit in "old".encode_utf16() { assert!(preview.committed_unit(unit)); }
            preview.save_new_file(path.clone()).unwrap();
            preview.open_file(path.clone()).unwrap();
            let bounds = preview.page().unwrap().table_cells.iter()
                .find(|cell| cell.row == 0 && cell.column == 1).unwrap().bounds;
            assert!(preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some());
            assert_eq!(preview.text_snapshot().unwrap().text, "old");
            (preview.page_with_version().unwrap().0, preview.calculation_target().unwrap())
        };
        let original_bytes = std::fs::read(&path).unwrap();

        let open_modal = |cancel| {
            DRIVER.with(|driver| driver.replace(Some(Driver {
                preview: &preview, mode, cancel, attempts: 0, observed: false,
            })));
            assert_ne!(unsafe { SetTimer(Some(owner), 221, 25, Some(drive)) }, 0);
            let approval = dialog::approve_calculation(owner, &|formula, format| {
                preview.borrow().preview_calculation(&target, formula, format).map_err(|_| "계산할 수 없습니다.")
            }, None, None, None).unwrap();
            let _ = unsafe { KillTimer(Some(owner), 221) };
            if !DRIVER.with(|driver| driver.borrow_mut().take().is_some_and(|driver| driver.observed)) {
                unsafe { DestroyWindow(owner) }.unwrap();
                panic!("calculation modal did not complete its expected checks");
            }
            approval
        };
        if matches!(mode, Mode::Format { .. }) {
            assert!(open_modal(true).is_none());
            let mut preview = preview.borrow_mut();
            preview.restore_history(false);
            preview.restore_history(true);
            assert_eq!(preview.page_with_version().unwrap().0, original);
            assert_eq!(preview.text_snapshot().unwrap().text, "old");
            assert!(std::fs::read(&path).unwrap() == original_bytes);
        }
        let approval = open_modal(false).unwrap();

        let mut preview = preview.borrow_mut();
        let apply = preview.apply_calculation(&target, &approval.formula, approval.format, &approval.value);
        let current = preview.page_with_version().unwrap().0;
        let expected = match mode {
            Mode::Apply => "3.00",
            Mode::Format { expected, .. } => expected,
            _ => "old",
        };
        match mode {
            Mode::Apply | Mode::Format { .. } => {
                assert_eq!(apply, Ok(true));
                assert_eq!(current.revision, original.revision + 1);
                preview.restore_history(false);
                assert_eq!(preview.text_snapshot().unwrap().text, "old");
                let undone = preview.page_with_version().unwrap().0;
                preview.restore_history(false);
                assert_eq!(preview.page_with_version().unwrap().0, undone);
                preview.restore_history(true);
                assert_eq!(preview.text_snapshot().unwrap().text, expected);
            }
            Mode::Stale => {
                assert_eq!(apply, Err(DocumentError::StaleVersion));
                assert_eq!(current, original);
                preview.restore_history(false);
                assert_eq!(preview.page_with_version().unwrap().0, original);
            }
            _ => unreachable!("only calculation approval scenarios use this fixture"),
        }
        let output = folder.path().join(format!("result.{extension}"));
        preview.save_new_file(output.clone()).unwrap();
        assert!(std::fs::read(&path).unwrap() == original_bytes, "calculation changed the input file");
        unsafe { DestroyWindow(owner) }.unwrap();
        let mut editor = jueony_editor_native::open();
        let reopened = editor.open_document(&std::fs::read(output).unwrap()).unwrap();
        let table = editor.tables(reopened, Paragraph { section: 0, index: 0 }).unwrap()[0];
        let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
        assert_eq!(editor.cell_paragraph(reopened, cell(0)).unwrap(), "2");
        assert_eq!(editor.cell_paragraph(reopened, cell(1)).unwrap(), expected);
        assert_eq!(editor.cell_paragraph(reopened, cell(2)).unwrap(), "");
        let layout = editor.page_layout(reopened, 0..1).unwrap();
        assert!(layout.pages[0].text.iter().any(|run| run.text == expected));
    }

    #[test]
    #[ignore = "requires permission to create an inactive Win32 desktop"]
    fn native_table_overflow_keeps_calculation_and_formula_dialogs_open() {
        on_test_desktop("TableOverflow", |_| {
            let window = Window::create().unwrap();
            let owner = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(owner).unwrap();
            let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            for extension in ["hwp", "hwpx"] {
                let path = scratch.path().join(format!("overflow.{extension}"));
                let mut fixture = jueony_editor_native::open();
                let blank = fixture.create_document().unwrap();
                let anchor = Paragraph { section: 0, index: 0 };
                let mut version = fixture.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 3).unwrap();
                let table = fixture.tables(version, anchor).unwrap()[0];
                for (row, replacement) in [(0, "1"), (1, "2")] {
                    let paragraph = jueony_editor_native::CellParagraph { table, row, column: 0, paragraph: 0 };
                    version = fixture.replace_cell_text(jueony_editor_native::ReplaceCellText {
                        version, range: jueony_editor_native::CellTextRange { paragraph, bytes: 0..0 }, replacement,
                    }).unwrap().version;
                }
                let stored = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
                version = fixture.fill_table_formulas(version, jueony_editor_native::TableFormulaFill {
                    first: stored, through: (0, 1), template: "=SUM(A1:A2)",
                    precision: TablePrecision::Integer, group_thousands: false,
                }).unwrap();
                fixture.save_new_file(version, path.clone()).unwrap();
                let bytes = std::fs::read(&path).unwrap();
                state.open_document_path(owner, path.clone());
                click_table_cell(&window, 0, 2, false);
                let before = state.preview.borrow().page_with_version().unwrap().0;
                for (mode, command) in [
                    (Mode::CalculationOverflow, MenuCommand::CalculateTableCell),
                    (Mode::FormulaOverflow, MenuCommand::FillTableFormulas),
                ] {
                    if matches!(mode, Mode::FormulaOverflow) {
                        shortcut(state, owner, VK_F5.0, false, false);
                        shortcut(state, owner, VK_DOWN.0, false, false);
                        assert!(state.preview.borrow().formula_fill_target().is_some());
                    }
                    DRIVER.with(|driver| driver.replace(Some(Driver {
                        preview: &state.preview, mode, cancel: false, attempts: 0, observed: false,
                    })));
                    assert_ne!(unsafe { SetTimer(Some(owner), 223, 25, Some(drive)) }, 0);
                    unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), None) };
                    let _ = unsafe { KillTimer(Some(owner), 223) };
                    assert!(DRIVER.with(|driver| driver.borrow_mut().take().is_some_and(|driver| driver.observed)));
                    let mut preview = state.preview.borrow_mut();
                    preview.restore_history(false);
                    assert_eq!(preview.page_with_version().unwrap().0, before);
                    assert!(std::fs::read(&path).unwrap() == bytes);
                }
                click_table_cell(&window, 0, 2, false);
                for unit in "3.00".encode_utf16() {
                    assert!(state.preview.borrow_mut().committed_unit(unit));
                }
                let current = || state.preview.borrow().page_with_version().unwrap().0;
                let previous = current();
                DRIVER.with(|driver| driver.replace(Some(Driver {
                    preview: &state.preview, mode: Mode::CalculationUnchanged, cancel: false, attempts: 0, observed: false,
                })));
                assert_ne!(unsafe { SetTimer(Some(owner), 223, 25, Some(drive)) }, 0);
                unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::CalculateTableCell as usize)), None) };
                let _ = unsafe { KillTimer(Some(owner), 223) };
                assert!(DRIVER.with(|driver| driver.borrow_mut().take().is_some_and(|driver| driver.observed)));
                assert_eq!(state.preview.borrow().notice(), Some("셀의 기존 값과 계산 결과가 같습니다."));
                assert_eq!(current(), previous);
                state.preview.borrow_mut().restore_history(false);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "3.0");

                click_table_cell(&window, 0, 2, false);
                let stale = state.preview.borrow().calculation_target().unwrap();
                click_table_cell(&window, 1, 0, false);
                shortcut(state, owner, windows::Win32::UI::Input::KeyboardAndMouse::VK_RIGHT.0, false, false);
                assert!(state.preview.borrow_mut().committed_unit(u16::from(b'0')));
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "20");
                click_table_cell(&window, 0, 2, false);
                let before_recalculation = current();
                assert_eq!(state.preview.borrow_mut().apply_calculation(
                    &stale, "=SUM(A1:A2)", CalculationFormat::default(), "3.00",
                ), Err(DocumentError::StaleVersion));
                assert_eq!(current(), before_recalculation);
                let before_result = state.preview.borrow().text_snapshot().unwrap().text.to_owned();
                assert_eq!(before_result, "3.0");
                DRIVER.with(|driver| driver.replace(Some(Driver {
                    preview: &state.preview, mode: Mode::RecalculateAdjacentSum, cancel: false, attempts: 0, observed: false,
                })));
                assert_ne!(unsafe { SetTimer(Some(owner), 223, 25, Some(drive)) }, 0);
                unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::CalculateTableCell as usize)), None) };
                let _ = unsafe { KillTimer(Some(owner), 223) };
                assert!(DRIVER.with(|driver| driver.borrow_mut().take().is_some_and(|driver| driver.observed)));
                assert_eq!(current().revision, before_recalculation.revision + 1);
                let after_result = state.preview.borrow().text_snapshot().unwrap().text.to_owned();
                assert_eq!(after_result, "21.00");
                let output = scratch.path().join(format!("recalculated.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = fixture.open_file(output).unwrap();
                let result = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
                assert_eq!(fixture.cell_paragraph(reopened, result).unwrap(), after_result);
                assert_eq!(fixture.cell_paragraph(reopened, CellParagraph { row: 1, column: 0, ..result }).unwrap(), "20");
                assert_eq!(fixture.adjacent_stored_sum(reopened, result).as_deref(), Some("=SUM(A1:A2)"));
                state.preview.borrow_mut().restore_history(false);
                click_table_cell(&window, 0, 2, false);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, before_result);
                click_table_cell(&window, 1, 0, false);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "20");
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                println!("{extension}: numeric input edit, explicit adjacent SUM recalculation, reopen and Undo");
                let supported = extension == "hwpx";
                for (cancel, stale) in [(true, false), (false, true), (false, false)] {
                    click_table_cell(&window, 0, 2, false);
                    let before = current();
                    DRIVER.with(|driver| driver.replace(Some(Driver {
                        preview: &state.preview, mode: Mode::StoredRefresh { supported, stale },
                        cancel, attempts: 0, observed: false,
                    })));
                    assert_ne!(unsafe { SetTimer(Some(owner), 223, 25, Some(drive)) }, 0);
                    unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::CalculateTableCell as usize)), None) };
                    let _ = unsafe { KillTimer(Some(owner), 223) };
                    assert!(DRIVER.with(|driver| driver.borrow_mut().take().is_some_and(|driver| driver.observed)));
                    if !supported || cancel || stale {
                        assert_eq!(current(), before);
                        if supported && stale {
                            assert_eq!(state.preview.borrow().notice(), Some(CALCULATION_STALE));
                        }
                        continue;
                    }
                    assert_eq!(current().revision, before.revision + 1);
                    let output = scratch.path().join("stored-refresh.hwpx");
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let saved = fixture.open_file(output).unwrap();
                    let refreshed = fixture.preview_stored_sum_refresh(saved, stored).unwrap();
                    assert_eq!((refreshed.expression(), refreshed.stored()), ("=SUM(A1:A2)", "21"));
                    assert_eq!(fixture.cell_paragraph(saved, result).unwrap(), "3.0");
                    state.preview.borrow_mut().restore_history(false);
                    let output = scratch.path().join("stored-undone.hwpx");
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let saved = fixture.open_file(output).unwrap();
                    let undone = fixture.preview_stored_sum_refresh(saved, stored).unwrap();
                    assert_eq!((undone.field_id(), undone.stored(), undone.calculated()),
                        (refreshed.field_id(), "3", "21"));
                    assert_eq!(fixture.cell_paragraph(saved, CellParagraph { row: 1, column: 0, ..result }).unwrap(), "20");
                }
                if supported {
                    let working = scratch.path().join("stored-formula-edit.hwpx");
                    state.preview.borrow_mut().save_new_file(working.clone()).unwrap();
                    state.open_document_path(owner, working.clone());
                    click_table_cell(&window, 0, 2, false);
                    let before = current();
                    DRIVER.with(|driver| driver.replace(Some(Driver {
                        preview: &state.preview, mode: Mode::EditStoredFormula,
                        cancel: false, attempts: 0, observed: false,
                    })));
                    assert_ne!(unsafe { SetTimer(Some(owner), 223, 25, Some(drive)) }, 0);
                    unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::EditStoredTableFormula as usize)), None) };
                    let _ = unsafe { KillTimer(Some(owner), 223) };
                    assert!(DRIVER.with(|driver| driver.borrow_mut().take().is_some_and(|driver| driver.observed)));
                    assert_eq!(current().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
                    unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), None) };
                    let saved = fixture.open_file(working).unwrap();
                    assert_eq!(fixture.stored_formula_parts(saved, stored), Some(("=AVERAGE(A1:A2)", "%.1f", "10.5")));
                    assert_eq!(fixture.cell_paragraph(saved, result), Ok("3.0"));
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                }
            }
        });
    }

    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&window| window != owner);
        let dialog = popup.filter(|&window| unsafe { GetDlgItem(Some(window), dialog::FORMULA.into()) }.is_ok());
        let Some(dialog) = dialog else {
            let expired = DRIVER.with(|driver| {
                let mut driver = driver.borrow_mut();
                let Some(driver) = driver.as_mut() else { return true };
                driver.attempts += 1;
                driver.attempts >= 120
            });
            if expired {
                let _ = unsafe { KillTimer(Some(owner), timer) };
                if let Some(popup) = popup {
                    unsafe { SendMessageW(popup, WM_CLOSE, None, None) };
                } else {
                    unsafe { PostQuitMessage(1) };
                }
            }
            return;
        };
        let _ = unsafe { KillTimer(Some(owner), timer) };
        let press = |id: usize| unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(id)), None) };
        let set = |formula| unsafe { SetDlgItemTextW(dialog, dialog::FORMULA.into(), formula) }.is_ok();
        let label = || {
            let mut text = [0_u16; 96];
            let field = unsafe { GetDlgItem(Some(dialog), dialog::RESULT.into()) }.ok()?;
            let count = unsafe { GetWindowTextW(field, &mut text) } as usize;
            String::from_utf16(&text[..count]).ok()
        };
        let owner_disabled = !unsafe { IsWindowEnabled(owner) }.as_bool();
        let (mode, cancel) = DRIVER.with(|driver| {
            driver.borrow().as_ref().map_or((None, true), |driver| (Some(driver.mode), driver.cancel))
        });
        if matches!(mode, Some(Mode::EditStoredFormula)) {
            let mut title = [0_u16; 64];
            let title_len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
            let field = unsafe { GetDlgItem(Some(dialog), dialog::FORMULA.into()) }.unwrap();
            let mut initial = [0_u16; 64];
            let length = unsafe { GetWindowTextW(field, &mut initial) }.max(0) as usize;
            let format = unsafe { GetDlgItem(Some(dialog), dialog::ONE_DECIMAL.into()) }.ok();
            let observed = owner_disabled && String::from_utf16_lossy(&title[..title_len]) == "왼쪽 저장 수식과 표시 형식 편집"
                && String::from_utf16_lossy(&initial[..length]) == "=SUM(A1:A2)"
                && set(w!("=AVERAGE(A1:A2)")) && format.is_some_and(|button| {
                    unsafe { SendMessageW(button, windows::Win32::UI::WindowsAndMessaging::BM_CLICK, None, None) };
                    press(dialog::PREVIEW.into());
                    label().is_some_and(|text| text == "저장값 → 결과  1행 2열 · 3 → 10.5")
                });
            DRIVER.with(|driver| {
                if let Some(driver) = driver.borrow_mut().as_mut() { driver.observed = observed; }
            });
            press(if observed { IDOK.0 } else { IDCANCEL.0 } as usize);
            return;
        }
        if let Some(Mode::StoredRefresh { supported, stale }) = mode {
            let button = unsafe { GetDlgItem(Some(dialog), dialog::REFRESH_STORED.into()) }.is_ok();
            let summary = unsafe { GetDlgItem(Some(dialog), dialog::STORED_SUMMARY.into()) }.ok().map(|field| {
                let mut units = [0_u16; 160];
                let length = unsafe { GetWindowTextW(field, &mut units) } as usize;
                String::from_utf16_lossy(&units[..length])
            });
            let observed = button == supported && if supported {
                summary.is_some_and(|text| text.contains("1행 2열") && text.contains("=SUM(A1:A2)") && text.contains("저장 3 → 계산 21"))
            } else { summary.is_none() };
            DRIVER.with(|driver| {
                if let Some(driver) = driver.borrow_mut().as_mut() {
                    driver.observed = observed;
                    if observed && supported && stale {
                        if let Some(preview) = unsafe { driver.preview.as_ref() } {
                            preview.borrow_mut().move_table_cell(false);
                        }
                    }
                }
            });
            if !supported { press(dialog::REFRESH_STORED.into()); }
            press(if observed && supported && !cancel { dialog::REFRESH_STORED.into() } else { IDCANCEL.0 as usize });
            return;
        }
        if matches!(mode, Some(Mode::CalculationUnchanged)) {
            let mut initial = [0_u16; 64];
            let field = unsafe { GetDlgItem(Some(dialog), dialog::FORMULA.into()) }.unwrap();
            let length = unsafe { GetWindowTextW(field, &mut initial) } as usize;
            let observed = String::from_utf16_lossy(&initial[..length]) == "=SUM(A1:A2)"
                && set(w!("=SUM(A1:A1)")) && {
                press(dialog::PREVIEW.into());
                label().is_some_and(|text| text == "결과  1.00 · 기존 값과 다름")
            } && set(w!("=SUM(A1:A2)")) && {
                press(dialog::PREVIEW.into());
                label().is_some_and(|text| text == "결과  3.00 · 기존 값과 같음")
            };
            DRIVER.with(|driver| {
                if let Some(driver) = driver.borrow_mut().as_mut() { driver.observed = observed; }
            });
            press(if observed { IDOK.0 } else { IDCANCEL.0 } as usize);
            return;
        }
        if matches!(mode, Some(Mode::RecalculateAdjacentSum)) {
            let mut initial = [0_u16; 64];
            let field = unsafe { GetDlgItem(Some(dialog), dialog::FORMULA.into()) }.unwrap();
            let length = unsafe { GetWindowTextW(field, &mut initial) } as usize;
            press(dialog::PREVIEW.into());
            let observed = String::from_utf16_lossy(&initial[..length]) == "=SUM(A1:A2)"
                && label().is_some_and(|text| text == "결과  21.00 · 기존 값과 다름");
            DRIVER.with(|driver| {
                if let Some(driver) = driver.borrow_mut().as_mut() { driver.observed = observed; }
            });
            press(if observed { IDOK.0 } else { IDCANCEL.0 } as usize);
            return;
        }
        if matches!(mode, Some(Mode::CalculationOverflow | Mode::FormulaOverflow | Mode::FixedValuesDependent)) {
            let (expression, error) = match mode {
                Some(Mode::CalculationOverflow) => (w!("=SUM(A1:A3)"), "수식과 참조 셀을 확인하세요."),
                Some(Mode::FixedValuesDependent) => (w!("=A1+$A$1"), "이 표 구조에서는 계산값 채우기를 지원하지 않습니다."),
                _ => (w!("=A2"), "수식 또는 표 범위 밖의 참조를 확인하세요."),
            };
            let observed = set(expression) && {
                press(dialog::PREVIEW.into());
                let failed = label().is_some_and(|text| text == error);
                press(IDOK.0 as usize);
                failed && label().is_some_and(|text| text.contains("먼저 미리 보세요"))
                    && !unsafe { IsWindowEnabled(owner) }.as_bool()
            };
            DRIVER.with(|driver| {
                if let Some(driver) = driver.borrow_mut().as_mut() { driver.observed = observed; }
            });
            press(IDCANCEL.0 as usize);
            return;
        }
        let grid = matches!(mode, Some(Mode::FormulaGrid { .. }));
        let formula = grid || matches!(mode, Some(Mode::FormulaApply | Mode::FormulaCancel));
        let (expression, expected) = match mode {
            Some(Mode::Format { expected, .. }) => (w!("=A1+1232.46"), expected),
            Some(Mode::FormulaGrid { output: FormulaFillOutput::PlainValue, .. }) => (w!("=A1+$A$1"), "4셀  4.00 → 9.00"),
            _ if grid => (w!("=A1+$A$1"), "4셀  =A1+A1 → =B2+A1"),
            _ if formula => (w!("=A1+$A$1"), "=A2+A1"),
            _ => (w!("=SUM(A1,1)"), "3.00"),
        };
        let click = |id: u16| {
            let Ok(button) = (unsafe { GetDlgItem(Some(dialog), id.into()) }) else { return false };
            unsafe { SendMessageW(button, windows::Win32::UI::WindowsAndMessaging::BM_CLICK, None, None) };
            true
        };
        let observed = (|| {
            if grid {
                if !set(w!("=D4")) { return false; }
                press(dialog::PREVIEW.into());
                if !label().is_some_and(|text| text == "수식 또는 표 범위 밖의 참조를 확인하세요.") { return false; }
            }
            if let Some(Mode::Format { precision, grouped, .. }) = mode {
                let selected = match precision {
                    TablePrecision::Integer => click(dialog::INTEGER),
                    TablePrecision::OneDecimal => click(dialog::ONE_DECIMAL),
                    TablePrecision::TwoDecimals => true,
                    TablePrecision::General => false,
                };
                if !selected || grouped && !click(dialog::GROUP_THOUSANDS) { return false; }
            }
            if !set(expression) { return false; }
            if !formula {
                press(IDOK.0 as usize);
                if !label().is_some_and(|text| text.contains("먼저 미리 보세요")) { return false; }
            }
            press(dialog::PREVIEW.into());
            if !label().is_some_and(|text| {
                if formula { text.contains(expected) } else { text == format!("결과  {expected}") }
            }) { return false; }
            if !formula {
                if !click(dialog::GROUP_THOUSANDS) { return false; }
                press(IDOK.0 as usize);
                if !label().is_some_and(|text| text.contains("먼저 미리 보세요")) { return false; }
                if !click(dialog::GROUP_THOUSANDS) { return false; }
                if !set(w!("=1234,46")) { return false; }
                press(dialog::PREVIEW.into());
                if !label().is_some_and(|text| matches!(text.as_str(), "계산할 수 없습니다." | "수식과 참조 셀을 확인하세요.")) {
                    return false;
                }
                if !set(expression) { return false; }
                press(IDOK.0 as usize);
                if !label().is_some_and(|text| text.contains("먼저 미리 보세요")) { return false; }
            }
            if !set(w!("=A1+2")) { return false; }
            press(IDOK.0 as usize);
            if !label().is_some_and(|text| text.contains("먼저 미리 보세요")) { return false; }
            if !formula {
                press(dialog::PREVIEW.into());
                if !label().is_some_and(|text| text.starts_with("결과  4")) { return false; }
            }
            if !set(expression) { return false; }
            if !formula {
                press(IDOK.0 as usize);
                if !label().is_some_and(|text| text.contains("먼저 미리 보세요")) { return false; }
            }
            press(dialog::PREVIEW.into());
            owner_disabled
        })();
        DRIVER.with(|driver| {
            let mut driver = driver.borrow_mut();
            let Some(driver) = driver.as_mut() else { return };
            driver.observed = observed;
            if observed && let Some(preview) = unsafe { driver.preview.as_ref() } {
                match driver.mode {
                    Mode::Stale => { preview.borrow_mut().move_table_cell(false); }
                    Mode::FormulaGrid { stale: true, .. } => { preview.borrow_mut().move_cell_view(1, 0); }
                    _ => {}
                }
            }
        });
        match SOURCE_CHANGE.with_borrow_mut(Option::take) {
            Some(SourceChange::Replace(path)) => {
                let mut displaced = path.as_os_str().to_owned();
                displaced.push(".displaced");
                std::fs::rename(&path, &displaced).unwrap();
                std::fs::copy(displaced, path).unwrap();
            }
            Some(SourceChange::Lock(path)) => {
                use std::os::windows::fs::OpenOptionsExt;
                let file = std::fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap();
                SOURCE_LOCK.replace(Some(file));
            }
            Some(SourceChange::Readonly(path)) => {
                let mut permissions = std::fs::metadata(&path).unwrap().permissions();
                permissions.set_readonly(true);
                std::fs::set_permissions(path, permissions).unwrap();
            }
            None => {}
        }
        press(if observed && !cancel && !matches!(mode, Some(Mode::FormulaCancel)) {
            IDOK.0 as usize
        } else {
            IDCANCEL.0 as usize
        });
    }
}
