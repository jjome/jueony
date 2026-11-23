#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory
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
