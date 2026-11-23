#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [switch]$TableFill,
    [switch]$OpenAiPdf,
    [switch]$ClaudeWord
)

$ErrorActionPreference = 'Stop'
$source = (Resolve-Path -LiteralPath $SourceDirectory).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
Copy-Item -LiteralPath "$source/apps", "$source/engine" -Destination $output -Recurse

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

if ((@($TableFill, $OpenAiPdf, $ClaudeWord) | Where-Object { $_ }).Count -gt 1) {
    throw 'Choose one verification overlay.'
}

if ($OpenAiPdf -or $ClaudeWord) {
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
