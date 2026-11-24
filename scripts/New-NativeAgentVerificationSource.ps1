#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [switch]$TableFill,
    [switch]$OpenAiPdf,
    [switch]$ClaudeWord,
    [switch]$EditingCheckpoint,
    [switch]$GeminiExcel,
    [switch]$LayoutObjects,
    [switch]$FourProviders,
    [switch]$KeyboardEvidence,
    [switch]$NotesEquations,
    [switch]$StyleBackgroundStory,
    [switch]$PageTextboxAudit,
    [switch]$ParityNumberingFields,
    [switch]$MemoViewBackup,
    [switch]$BulletMemoDelete,
    [switch]$MacroStyle
)

$ErrorActionPreference = 'Stop'
$source = (Resolve-Path -LiteralPath $SourceDirectory).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
Copy-Item -LiteralPath "$source/apps", "$source/engine" -Destination $output -Recurse
if (Test-Path -LiteralPath "$source/fixtures") {
    Copy-Item -LiteralPath "$source/fixtures" -Destination $output -Recurse
}

function Update-Source([string]$RelativePath, [scriptblock]$Edit) {
    $path = Join-Path $output "apps/editor-native/src/$RelativePath"
    $before = Get-Content -LiteralPath $path -Raw
    $after = & $Edit $before
    if ($after -ceq $before) { throw "The checkpoint source did not match $RelativePath." }
    Set-Content -LiteralPath $path -Value $after -NoNewline -Encoding utf8
}

Update-Source 'window_tabs_test.rs' {
    param($text)
    $anchor = '        (desktop.0.addr(), std::panic::catch_unwind(|| exercise(desktop.0.addr())))'
    $isolated = @'
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        // One scenario runs in this process. Windows owns desktop handle cleanup at process exit.
        assert!(unsafe { SetThreadDesktop(desktop) }.as_bool(), "{}", Error::from_thread());
        std::panic::catch_unwind(|| exercise(desktop.0.addr()))
'@
    $text.Replace($anchor, $isolated).
        Replace('    windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> windows::core::BOOL);', '').
        Replace('    let (address, result) = std::thread::spawn(move || {', '    let result = std::thread::spawn(move || {').
        Replace('    assert!(unsafe { CloseDesktop(HANDLE(address as *mut c_void)) }.as_bool());', '')
}

if (@(@($TableFill, $OpenAiPdf, $ClaudeWord, $EditingCheckpoint, $GeminiExcel, $LayoutObjects, $FourProviders, $MacroStyle, $KeyboardEvidence, $NotesEquations, $StyleBackgroundStory, $PageTextboxAudit, $ParityNumberingFields, $MemoViewBackup, $BulletMemoDelete) | Where-Object { $_ }).Count -gt 1) {
    throw 'Choose one verification overlay.'
}

if ($BulletMemoDelete) {
    Update-Source 'window_paragraph_tabs.rs' {
        param($text)
        $text.Replace('            return self.set_notice(hwnd, "글머리표 메뉴 위치를 확인할 수 없습니다.");',
            '            point = POINT { x: 32, y: 32 }; // Synthetic point on the inactive desktop.')
    }
}

if ($MemoViewBackup -or $BulletMemoDelete) {
    Update-Source 'window_point_memo_test.rs' {
        param($text)
        $save = 'state.preview.borrow_mut().save_file().unwrap();'
        $check = 'assert_eq!(editor.paragraph(reopened, at.paragraph).unwrap(), body);'
        $indent = if ($BulletMemoDelete) { '            ' } else { '                ' }
        $text.Replace($indent + $save, (@(
            'let stage = if undo { "undone" } else { "edited" };',
            'let output = scratch.path().join(format!("{stage}.{extension}"));',
            'state.preview.borrow_mut().save_new_file(output.clone()).unwrap();'
        ) | ForEach-Object { $indent + $_ }) -join "`n").
            Replace('let reopened = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();',
                'let reopened = editor.open_file(output).unwrap();').
            Replace($indent + $check, (@(
                $check,
                'assert_eq!(std::fs::read(&path).unwrap(), bytes);',
                'println!("{extension}: memo {stage} reopened, original preserved");'
            ) | ForEach-Object { $indent + $_ }) -join "`n")
    }
    if ($BulletMemoDelete) { return }
    Update-Source 'window_tabs_test.rs' {
        param($text)
        $text.Replace('        assert_eq!(std::fs::read(source).unwrap(), backup);', @'
        assert_eq!(std::fs::read(source).unwrap(), backup);
        assert_eq!(std::fs::read(existing).unwrap(), b"existing");
        println!("startup view: Shell cancel, backup, import and both document originals preserved");
'@)
    }
    return
}

if ($ParityNumberingFields) {
    Update-Source 'window_input_field_test.rs' {
        param($text)
        $text.Replace("`r`n", "`n").
            Replace('                state.preview.borrow_mut().save_file().unwrap();', @'
                let stage = if undo { "undone" } else { "edited" };
                let output = scratch.path().join(format!("{stage}.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
'@).Replace('                let reopened = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();',
            '                let reopened = editor.open_file(output).unwrap();').
            Replace('                assert_eq!(editor.paragraph(reopened, at.paragraph).unwrap(), body);', @'
                assert_eq!(editor.paragraph(reopened, at.paragraph).unwrap(), body);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                println!("{extension}: field {stage} reopened, original preserved");
'@)
    }
    Update-Source 'window_tabs_test.rs' {
        param($text)
        $text = $text.Replace("`r`n", "`n")
        $start = $text.IndexOf('fn native_paragraph_numbering_dialog_applies_and_clears_in_both_formats()')
        $end = $text.IndexOf('#[test]', $start + 1)
        $case = $text.Substring($start, $end - $start)
        $updated = $case.Replace('        let input = scratch.path().join("source.hwp");' + "`n" +
            '        std::fs::write(&input, editor.encode_document(version, DocumentFormat::Hwp).unwrap()).unwrap();' + "`n" +
            '        state.open_document_path(hwnd, input);', @'
        let source_extension = std::env::var("JUEONY_VERIFY_SCENARIO").unwrap();
        let source_format = match source_extension.as_str() {
            "hwp" => DocumentFormat::Hwp,
            "hwpx" => DocumentFormat::Hwpx,
            _ => panic!("invalid numbering fixture format"),
        };
        let input = scratch.path().join(format!("source.{source_extension}"));
        let original = editor.encode_document(version, source_format).unwrap();
        std::fs::write(&input, &original).unwrap();
        state.open_document_path(hwnd, input.clone());
'@).Replace('        verify(&mut editor, "undo-apply", None);', @'
        verify(&mut editor, "undo-apply", None);
        assert_eq!(std::fs::read(input).unwrap(), original);
        println!("{source_extension}: numbering apply, clear, Undo and original preserved");
'@)
        $text.Replace($case, $updated)
    }
    return
}

if ($PageTextboxAudit) {
    Update-Source 'window_body_span_paste_test.rs' {
        param($text)
        $text = $text.Replace("`r`n", "`n")
        $text.Replace('    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), None) };' + "`n" +
            '    let version = editor.open_document(&std::fs::read(path).unwrap()).unwrap();', @'
    let scratch = tempfile::tempdir_in(path.parent().unwrap()).unwrap();
    let copy = scratch.path().join(path.file_name().unwrap());
    window.state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
    let version = editor.open_file(copy).unwrap();
'@).Replace('            std::fs::write(&path, bytes).unwrap();', '            std::fs::write(&path, &bytes).unwrap();').
            Replace('            println!("{name}: keyboard selection crossed', '            assert_eq!(std::fs::read(&path).unwrap(), bytes);' + "`n" +
            '            println!("{name}: keyboard selection crossed')
    }
    Update-Source 'window_tabs_test.rs' {
        param($text)
        $anchor = '        let directory = PathBuf::from(std::env::var_os("JUEONY_AUDIT_FIXTURES").unwrap());'
        $text.Replace($anchor, @'
        unsafe extern "system" fn cancel(owner: HWND, _: u32, _: usize, _: u32) {
            use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, IDCANCEL};
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(owner)
                && unsafe { GetDlgItem(Some(dialog), 440) }.is_ok()
            {
                unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None) };
            }
        }
'@ + "`n" + $anchor).Replace('            assert_ne!(unsafe { SetTimer(Some(hwnd), 127, 10, Some(select)) }, 0);', @'
            let prior = state.preview.borrow().cell_view_overlay().0;
            assert_ne!(unsafe { SetTimer(Some(hwnd), 127, 10, Some(cancel)) }, 0);
            command(hwnd, MenuCommand::AuditCells);
            let _ = unsafe { KillTimer(Some(hwnd), 127) };
            assert_eq!(state.preview.borrow().cell_view_overlay().0, prior);
            assert_ne!(unsafe { SetTimer(Some(hwnd), 127, 10, Some(select)) }, 0);
'@).Replace('            assert!(!state.preview.borrow_mut().follow_cell_audit(&checked, &report.issues[1]));', @'
            assert!(!state.preview.borrow_mut().follow_cell_audit(&checked, &report.issues[1]));
            println!("{ext}: warning cancel, second-row navigation, stale binding and original preserved");
'@)
    }
    return
}

if ($StyleBackgroundStory) {
    Update-Source 'window_body_style.rs' {
        param($text)
        $text.Replace('    unsafe { GetCursorPos(&mut point) }.map_err(|_| "스타일 메뉴 위치를 확인할 수 없습니다.")?;', @'
    if unsafe { GetCursorPos(&mut point) }.is_err() {
        point = POINT { x: 32, y: 32 }; // Synthetic point on the inactive desktop.
    }
'@).Replace('                std::fs::write(&target_path, editor.encode_document(target, format).unwrap()).unwrap();', @'
                let target_bytes = editor.encode_document(target, format).unwrap();
                std::fs::write(&target_path, &target_bytes).unwrap();
'@).Replace('                state.open_document_path(hwnd, target_path);', '                state.open_document_path(hwnd, target_path.clone());').
            Replace('                assert!(std::fs::read(&absent).unwrap() == absent_bytes);', @'
                assert!(std::fs::read(&absent).unwrap() == absent_bytes);
                assert_eq!(std::fs::read(&target_path).unwrap(), target_bytes);
                println!("{source_ext} to {extension}: imported={matching_format}; source and target originals unchanged");
'@)
    }
    return
}

if ($NotesEquations) {
    Update-Source 'window_footnote_test.rs' {
        param($text)
        $text = $text.Replace("`r`n", "`n")
        $text.Replace('    state.preview.borrow_mut().save_file().unwrap();' + "`n" + '    let mut editor', @'
    let output = path.with_file_name(format!("updated.{extension}"));
    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
    let mut editor
'@).Replace('    let saved = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();', '    let saved = editor.open_file(output).unwrap();').
            Replace('    state.preview.borrow_mut().save_file().unwrap();' + "`n" + '    let restored = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();', @'
    let undo = path.with_file_name(format!("undone.{extension}"));
    state.preview.borrow_mut().save_new_file(undo.clone()).unwrap();
    let restored = editor.open_file(undo).unwrap();
'@).Replace('    assert_eq!(editor.body_note_text(restored, sibling_owner).unwrap(), sibling);', @'
    assert_eq!(editor.body_note_text(restored, sibling_owner).unwrap(), sibling);
    assert_eq!(std::fs::read(path).unwrap(), bytes);
    println!("{extension}: note cancel, apply, reopen, Undo and original preserved");
'@)
    }
    return
}

if ($MacroStyle) {
    Copy-Item -LiteralPath "$PSScriptRoot/native-verification/macro_win32.rs" -Destination "$output/apps/editor-native/src"
    Update-Source 'window.rs' {
        param($text)
        $text + @'

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "macro_win32.rs"]
mod independent_macro_test;
'@
    }
    Update-Source 'window_body_style.rs' {
        param($text)
        $text = $text.Replace("`r`n", "`n")
        $text.Replace('            let input = scratch.path().join("source.hwp");' + "`n" +
            '            std::fs::write(&input, editor.encode_document(version, DocumentFormat::Hwp).unwrap()).unwrap();' + "`n" +
            '            state.open_document_path(hwnd, input);', @'
            let extension = std::env::var("JUEONY_VERIFY_SCENARIO").unwrap();
            let format = match extension.as_str() {
                "hwp" => DocumentFormat::Hwp,
                "hwpx" => DocumentFormat::Hwpx,
                _ => panic!("invalid fixture format"),
            };
            let input = scratch.path().join(format!("source.{extension}"));
            let bytes = editor.encode_document(version, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
'@).Replace('                .any(|(id, name)| *id == created && name == NAME));', @'
                .any(|(id, name)| *id == created && name == NAME));
            assert_eq!(std::fs::read(input).unwrap(), bytes);
            println!("{extension}: style creation, cancel, Undo/Redo and original bytes");
'@)
    }
    Update-Source 'window_section_columns_test.rs' {
        param($text)
        $text.Replace('        assert_eq!(std::fs::read(path).unwrap(), bytes);', @'
        let output = scratch.path().join(format!("one-column.{suffix}"));
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let saved = editor.open_file(output).unwrap();
        assert_eq!(editor.section_columns(saved, 0), Ok((1, PageLength(0))));
        assert_eq!(editor.page_layout(saved, 0..reset_pages).unwrap(), reset_layout);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        println!("{suffix}: one column reopened and original preserved");
'@)
    }
    return
}

if ($LayoutObjects) {
    Update-Source 'window_section_columns_test.rs' {
        param($text)
        $text.Replace('        assert_eq!(std::fs::read(path).unwrap(), bytes);', @'
        let output = scratch.path().join(format!("two-columns.{suffix}"));
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let saved = editor.open_file(output).unwrap();
        assert_eq!(editor.section_columns(saved, 0), Ok((2, PageLength(1200))));
        assert_eq!(editor.page_layout(saved, 0..count).unwrap(), two_columns);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        println!("{suffix}: two columns reopened and original preserved");
'@)
    }
    Update-Source 'window_body_spacing_test.rs' {
        param($text)
        $text.Replace('            assert!(std::fs::read(input).unwrap() == input_bytes);', @'
            assert!(std::fs::read(input).unwrap() == input_bytes);
            println!("{extension}: spacing, Undo/Redo, reopen and original preserved");
'@)
    }
    Update-Source 'window_inherited_story_test.rs' {
        param($text)
        $text.Replace('        state.preview.borrow_mut().save_file().unwrap();', @'
        let output = scratch.path().join(format!("edited.{extension}"));
        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
'@).Replace('let saved = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();', 'let saved = editor.open_file(output).unwrap();').
            Replace('        assert_eq!(restored, original);', @'
        assert_eq!(restored, original);
        drop(preview);
        let undo = scratch.path().join(format!("undo.{extension}"));
        state.preview.borrow_mut().save_new_file(undo.clone()).unwrap();
        let restored = editor.open_file(undo).unwrap();
        let restored_address = editor.page_header_footer(restored, 1, kind).unwrap().unwrap();
        assert_eq!(editor.header_footer_text(restored, restored_address).unwrap(), original);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        println!("{extension} {kind:?}: inherited edit, focus, reopen, Undo and original preserved");
'@)
    }
    return
}

if ($EditingCheckpoint) {
    Update-Source 'window_section_merge_test.rs' {
        param($text)
        $anchor = 'fn hidden_win32_section_merge_keeps_the_page_break_and_neighbor_in_both_formats() {'
        $text.Replace($anchor, @'
fn hidden_win32_section_merge_keeps_the_page_break_and_neighbor_in_both_formats() {
    crate::window::on_test_desktop("SectionMerge", |_| exercise_merge());
}

fn exercise_merge() {
'@).Replace('        assert_eq!(std::fs::read(path).unwrap(), bytes);', @'
        let output = scratch.path().join(format!("joined.{suffix}"));
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let saved = editor.open_file(output).unwrap();
        assert_eq!(editor.page_layout(saved, 0..3).unwrap(), joined_layout);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        println!("{suffix}: merged and reopened, original preserved");
'@)
    }
    Update-Source 'window_body_style.rs' {
        param($text)
        $text.Replace('            return self.set_notice(hwnd, "스타일 메뉴 위치를 확인할 수 없습니다.");', '            point = POINT { x: 32, y: 32 }; // Synthetic position on the inactive desktop.').
            Replace('            let input = scratch.path().join("source.hwp");', @'
            let extension = std::env::var("JUEONY_VERIFY_SCENARIO").unwrap();
            let format = match extension.as_str() {
                "hwp" => DocumentFormat::Hwp,
                "hwpx" => DocumentFormat::Hwpx,
                _ => panic!("unexpected style fixture format: {extension}"),
            };
            let input = scratch.path().join(format!("source.{extension}"));
'@).Replace('editor.encode_document(original, DocumentFormat::Hwp)', 'editor.encode_document(original, format)').
            Replace('            assert!(std::fs::read(input).unwrap() == bytes);', @'
            assert!(std::fs::read(input).unwrap() == bytes);
            println!("{extension}: style cancel, stale selection, apply, undo and redo, original preserved");
'@)
    }
    Update-Source 'window_tabs_test.rs' {
        param($text)
        $start = $text.IndexOf('fn native_directed_body_drag_delete_roundtrips_both_formats()')
        $end = $text.IndexOf('fn native_section_default_tab_dialog_preserves_selection_and_neighbor()', $start)
        $case = $text.Substring($start, $end - $start)
        $before = $case
        foreach ($stage in 'undone', 'edited') {
            $pattern = 'command\(hwnd, MenuCommand::Save\);\s+(?=let ' + $stage + ' =)'
            $path = $stage + '_path'
            $replacement = 'let ' + $path + ' = scratch.path().join(format!("' + $stage + '-{name}"));' + "`n" +
                '            state.preview.borrow_mut().save_new_file(' + $path + '.clone()).unwrap();' + "`n" + '            '
            if ([regex]::Matches($case, $pattern).Count -ne 1) { throw "Missing Delete round-trip anchor for $stage." }
            $case = [regex]::Replace($case, $pattern, $replacement)
            $case = $case.Replace('let ' + $stage + ' = editor.open_document(&std::fs::read(&path)', 'let ' + $stage + ' = editor.open_document(&std::fs::read(&' + $path + ')')
        }
        $marker = '            println!("{name}: Win32 drag'
        if (!$case.Contains($marker)) { throw 'Missing Delete evidence anchor.' }
        $case = $case.Replace($marker, '            assert_eq!(std::fs::read(&path).unwrap(), bytes, "{name}: original bytes");' + "`n" + $marker)
        $text.Replace($before, $case)
    }
    Update-Source 'recovery_process_test.rs' {
        param($text)
        $text.Replace('KillTimer, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_CALLWNDPROCRET,', 'KillTimer, SetTimer,').
            Replace('    let ui_thread = unsafe { GetWindowThreadProcessId(window.hwnd, None) };', '').
            Replace('    let hook = unsafe { SetWindowsHookExW(WH_CALLWNDPROCRET, Some(inspect_loss_dialog), None, ui_thread) }.unwrap();', '').
            Replace('    unsafe { UnhookWindowsHookEx(hook) }.unwrap();', '').
            Replace('    use windows::Win32::UI::WindowsAndMessaging::{KillTimer, PostQuitMessage};', @'
    use windows::Win32::UI::WindowsAndMessaging::{GW_ENABLEDPOPUP, GW_OWNER, KillTimer, PostQuitMessage};
    if let Ok(dialog) = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }
        && unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(owner)
        && class_is(dialog, "#32770")
        && LOSS_DIALOG_CAPTIONS.with(|captions| captions.borrow().is_none())
    {
        read_loss_dialog(dialog);
    }
'@)
    }
}

if ($OpenAiPdf -or $ClaudeWord -or $GeminiExcel -or $FourProviders -or $KeyboardEvidence) {
    Update-Source 'reference_pdf_win32_driver.rs' {
        param($text)
        $start = $text.IndexOf('    let thread = unsafe { GetCurrentThreadId() };')
        $end = $text.IndexOf('    DRIVE.take();', $start)
        if ($start -lt 0 -or $end -le $start) { throw 'The PDF driver entry was not found.' }
        $drive = @'
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, KillTimer, SetTimer};
    unsafe extern "system" fn poll(owner: HWND, _: u32, _: usize, _: u32) {
        for title in ["연결된 참고 문서 선택", "참고 자료 인용문 선택", "참고 자료 인용문 전송 확인"] {
            let title = title.encode_utf16().chain([0]).collect::<Vec<_>>();
            let Ok(dialog) = (unsafe { FindWindowExW(None, None, windows::core::w!("#32770"), PCWSTR(title.as_ptr())) }) else {
                continue;
            };
            if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
                continue;
            }
            if !exercise(dialog) {
                let _ = unsafe { PostMessageW(Some(dialog), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
            return;
        }
    }
    let timer = unsafe { SetTimer(Some(owner), 132, 25, Some(poll)) };
    assert_ne!(timer, 0);
    let result = invoke();
    unsafe { let _ = KillTimer(Some(owner), timer); }
'@
        $text.Substring(0, $start) + $drive + "`n" + $text.Substring($end)
    }
}

if ($KeyboardEvidence) {
    Update-Source 'window_body_span_paste_test.rs' {
        param($text)
        $text = $text.Replace("`r`n", "`n")
        $text.Replace('    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), None) };' + "`n" +
            '    let version = editor.open_document(&std::fs::read(path).unwrap()).unwrap();', @'
    let scratch = tempfile::tempdir_in(path.parent().unwrap()).unwrap();
    let copy = scratch.path().join(path.file_name().unwrap());
    window.state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
    let version = editor.open_file(copy).unwrap();
'@).Replace('            println!("{name}: Shift+arrow', '            assert_eq!(std::fs::read(&path).unwrap(), bytes);' + "`n" +
            '            println!("{name}: Shift+arrow')
    }
    return
}

if ($FourProviders) { return }

if ($GeminiExcel) {
    Update-Source 'window_gemini_agent_test.rs' {
        param($text)
        $text.Replace('state.open_document_path(owner, plain_input);', 'state.open_document_path(owner, plain_input.clone());').
            Replace('        for (scenario, finish, slot, review) in [', @'
        assert_eq!(std::fs::read(&plain_input).unwrap(), original);
        println!("Gemini ordinary: loopback request and source bytes verified");
        for (scenario, finish, slot, review) in [
'@).Replace('            assert_eq!(std::fs::read(input).unwrap(), original);', @'
            assert_eq!(std::fs::read(input).unwrap(), original);
            println!("Gemini {scenario}: tool contract and source bytes verified");
'@)
    }
    Update-Source 'window_excel_reference_test.rs' {
        param($text)
        $text.Replace('            assert_eq!(std::fs::read(&path).unwrap(), invalid);', @'
            assert_eq!(std::fs::read(&path).unwrap(), invalid);
            println!("Excel {case:?}: rejected and workbook bytes verified");
'@).Replace('        assert_eq!(&std::fs::read(&path).unwrap(), expected);', @'
        assert_eq!(&std::fs::read(&path).unwrap(), expected);
        println!("Excel {case:?}: approval scope and workbook bytes verified");
'@)
    }
    return
}

if ($ClaudeWord) {
    Update-Source 'workspace_dialog.rs' {
        param($text)
        $test = @'
    fn legacy_import_native_preview_cancel_approve_and_conflict() {
        crate::window::on_test_desktop("WorkspaceImport", |_| exercise_legacy_import());
    }

    fn exercise_legacy_import() {
'@
        $text.Replace('    fn legacy_import_native_preview_cancel_approve_and_conflict() {', $test)
    }
    return
}

if ($OpenAiPdf) {
    Update-Source 'window_model_agent_test.rs' {
        param($text)
        $text = $text.Replace("`r`n", "`n")
        $wire = @'
            let input = scratch.path().join(format!("{scenario}.hwpx"));
'@
        $wireFilter = @'
            if std::env::var("JUEONY_VERIFY_SCENARIO").as_deref() != Ok(scenario) {
                continue;
            }
            let input = scratch.path().join(format!("{scenario}.hwpx"));
'@
        $pdfLoop = @'
    for case in [Approved, Cancelled, OtherChat, ChangedModel, ChangedDestination, ReplacedSource] {
'@
        $pdfFilter = @'
    let case = match std::env::var("JUEONY_VERIFY_SCENARIO").as_deref() {
        Ok("Approved") => Approved,
        Ok("Cancelled") => Cancelled,
        Ok("OtherChat") => OtherChat,
        Ok("ChangedModel") => ChangedModel,
        Ok("ChangedDestination") => ChangedDestination,
        Ok("ReplacedSource") => ReplacedSource,
        _ => panic!("Expected one PDF review scenario"),
    };
    {
'@
        $pdfFinal = @'
    assert_eq!(std::fs::read(&path).unwrap(), b"replaced while reviewing");
'@
        $pdfPreserve = @'
    let expected_pdf = if case == ReplacedSource { b"replaced while reviewing".as_slice() } else { &pdf };
    assert_eq!(std::fs::read(&path).unwrap(), expected_pdf);
    println!("pdf {case:?}: scope, dispatch and source bytes verified");
'@
        $updated = $text.Replace($wire, $wireFilter).Replace(
            '            assert_eq!(std::fs::read(input).unwrap(), original);',
            "            assert_eq!(std::fs::read(input).unwrap(), original);`n            println!(`"wire {scenario}: tool contract and source bytes verified`");"
        ).Replace($pdfLoop, $pdfFilter).Replace($pdfFinal, $pdfPreserve)
        if (!$updated.Contains('wire {scenario}: tool contract') -or !$updated.Contains('expected_pdf')) {
            throw 'Could not add scenario selection and preservation checks.'
        }
        $updated
    }
    return
}

if ($TableFill) {
    Update-Source 'window_tabs_test.rs' {
        param($text)
        $text = $text.Replace("`r`n", "`n")
        $first = $text.IndexOf('fn native_table_fill_modals_cancel_and_apply_in_both_formats()')
        $last = $text.IndexOf('fn answer_fill_dialog(', $first)
        if ($first -lt 0 -or $last -le $first) { throw 'The table fill test was not found.' }
        $test = $text.Substring($first, $last - $first)
        $snapshot = @'
                let snapshot = || {
                    let preview = state.preview.borrow();
                    let version = preview.paragraph_snapshot().unwrap().version;
                    let draft = preview.recovery_snapshot(version).unwrap();
                    let mut reader = jueony_editor_native::open();
                    let reopened = draft.restore(&mut reader).unwrap();
                    reader.encode_document(reopened, format).unwrap()
                };
                let before = revision();
                let original_snapshot = snapshot();
'@
        $collision = @'
                let occupied = scratch.join(format!("{menu:?}-occupied.{ext}"));
                let sentinel = b"keep existing target";
                std::fs::write(&occupied, sentinel).unwrap();
                assert_eq!(state.preview.borrow_mut().save_new_file(occupied.clone()),
                    Err(jueony_editor_native::FileError::TargetExists));
                assert_eq!(std::fs::read(occupied).unwrap(), sentinel);
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
'@
        $test = $test.Replace('let scratch = tempfile::tempdir().unwrap();',
            'let scratch = std::path::PathBuf::from(std::env::var_os("JUEONY_VERIFY_FILL_CASES").unwrap());').
            Replace('scratch.path().join(', 'scratch.join(').
            Replace('                let before = revision();', $snapshot).
            Replace('                assert_eq!(revision(), before);',
                "                assert_eq!(revision(), before);`n                assert_eq!(snapshot(), original_snapshot);").
            Replace('                command(hwnd, MenuCommand::Undo);',
                "                command(hwnd, MenuCommand::Undo);`n                assert_eq!(snapshot(), original_snapshot);").
            Replace('                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();', $collision).
            Replace('                assert_eq!(std::fs::read(input).unwrap(), original);', @'
                if title == "날짜 채우기" {
                    let leap = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
                    assert_eq!(editor.cell_paragraph(reopened, leap).unwrap(), "2024-02-29");
                }
                assert_eq!(std::fs::read(input).unwrap(), original);
                println!("{ext}: {title}, cancel and undo snapshot preserved, existing target unchanged, saved {expected}");
'@)
        if (!$test.Contains('original_snapshot') -or !$test.Contains('occupied')) {
            throw 'Could not add the fill preservation assertions.'
        }
        $text.Substring(0, $first) + $test + $text.Substring($last)
    }
    return
}

Update-Source 'window_agent_review_test.rs' {
    param($text)
    $text = $text.Replace("`r`n", "`n")
    $original = @'
    on_test_desktop("AgentReviewQueue", |_| {
        for scenario in [Scenario::Escape, Scenario::Close, Scenario::Stale, Scenario::Apply, Scenario::OwnerClose] {
            exercise(scenario);
            let mut message = MSG::default();
            unsafe { let _ = PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE); }
        }
    });
'@
    $both = @'
    on_test_desktop("AgentReviewQueue", |_| {
        let (extension, format) = match std::env::var("JUEONY_VERIFY_FORMAT").as_deref() {
            Ok("hwp") => ("hwp", DocumentFormat::Hwp),
            Ok("hwpx") => ("hwpx", DocumentFormat::Hwpx),
            _ => panic!("Expected one explicit fixture format"),
        };
        let scenario = match std::env::var("JUEONY_VERIFY_SCENARIO").as_deref() {
            Ok("Escape") => Scenario::Escape,
            Ok("Close") => Scenario::Close,
            Ok("Stale") => Scenario::Stale,
            Ok("Apply") => Scenario::Apply,
            Ok("OwnerClose") => Scenario::OwnerClose,
            _ => panic!("Expected one explicit review scenario"),
        };
        exercise(scenario, extension, format);
        println!("{extension}: {scenario:?}, original preserved");
    });
'@
    $updated = $text.Replace($original, $both).
        Replace('WM_QUIT, WS_CHILD', 'WS_CHILD').
        Replace('fn exercise(scenario: Scenario)', 'fn exercise(scenario: Scenario, extension: &str, format: DocumentFormat)').
        Replace('join("agent.hwpx")', 'join(format!("agent.{extension}"))').
        Replace('encode_document(authored, DocumentFormat::Hwpx)', 'encode_document(authored, format)').
        Replace('std::fs::read(input).unwrap()', 'std::fs::read(&input).unwrap()').
        Replace("    }`n}`n`nunsafe extern", "    }`n    assert_eq!(std::fs::read(&input).unwrap(), original);`n}`n`nunsafe extern")
    if (!$updated.Contains('exercise(scenario, extension, format);') -or
        [regex]::Matches($updated, [regex]::Escape('assert_eq!(std::fs::read(&input).unwrap(), original);')).Count -ne 2) {
        throw 'Could not add the source byte check after every tool scenario.'
    }
    $updated
}
