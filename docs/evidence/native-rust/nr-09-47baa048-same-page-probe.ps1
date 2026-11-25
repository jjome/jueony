param([Parameter(Mandatory)][string]$Scratch)
$ErrorActionPreference = 'Stop'
$old = Join-Path $PSScriptRoot 'nr-09-e1a59164-local-replace-probe.ps1'
$code = [IO.File]::ReadAllText($old).Replace('$PSScriptRoot', "'" + $PSScriptRoot.Replace("'", "''") + "'")
$code = $code.Replace('e1a59164", "dd2b6e79', 'e1a59164", "dd2b6e79", "47baa048')
$engine = 'C:/Users/jjome/Documents/work/projects/jueony/jueony/build/rhwp-wrap/pinned-rhwp'
$source = & ([scriptblock]::Create($code)) -Scratch $Scratch -PreparedEngine $engine -Revision 47baa048
$root = [IO.Path]::GetFullPath($Scratch)
$previous = $env:GIT_CEILING_DIRECTORIES
try {
    $env:GIT_CEILING_DIRECTORIES = $root
    git -C $source apply --unidiff-zero docs/evidence/native-rust/nr-09-1fd5fe4f-edit-timing.patch
    if ($LASTEXITCODE) { throw 'Existing Win32 edit workload did not apply.' }
} finally {
    $env:GIT_CEILING_DIRECTORIES = $previous
}
$file = Join-Path $source 'apps/editor-native/src/window_large_document_performance_test.rs'
$test = [IO.File]::ReadAllText($file).Replace("`r", '')
$test = $test.Replace('if split < 8 || split + 8 >= boundaries.len()', 'if split < 16 || split + 8 >= boundaries.len()')
$test = $test.Replace('let left = split - 8;', 'let left = split - 16;')
$test = $test.Replace('let right = split + 8;', 'let right = split - 8;')
$test = $test.Replace('assert_eq!(end_page, start_page + 1);', 'assert_eq!(end_page, start_page);')
$anchor = '        let dispatch = before.elapsed();'
if ([regex]::Matches($test, [regex]::Escape($anchor)).Count -ne 1) { throw 'Unexpected input timing anchor.' }
$start = '        let before = Instant::now();' + [char]10 + '        unsafe { SendMessageW(window.hwnd, WM_CHAR'
if (!$test.Contains($start)) { throw 'Missing WM_CHAR anchor.' }
$test = $test.Replace($start, '        eprintln!("nr09_begin {label}");' + [char]10 + $start)
$test = $test.Replace($anchor, $anchor + [char]10 + '        eprintln!("nr09_end {label}");')
# Capture exact serialized state and full reopened projection at each stage.
$check = '    let input = |replace: std::ops::Range<usize>, label: &str| {'
if (!$test.Contains($check)) { throw 'Missing edit workload closure.' }
$test = $test.Replace($check, @"
    let capture = |label: &str, stage: &str| {
        let format = if path.extension().and_then(|ext| ext.to_str()) == Some("hwp") {
            DocumentFormat::Hwp
        } else { DocumentFormat::Hwpx };
        let preview = window.state.preview.borrow();
        let selection = preview.text_snapshot().unwrap();
        let caret = preview.active_caret_at(selection.caret).unwrap();
        let bytes = preview.serialize_for_page_approval_test(format);
        drop(preview);
        let mut reopened = open();
        let version = reopened.open_document(&bytes).unwrap();
        let pages = reopened.page_layout(version, 0..0).unwrap().total_pages;
        let layout = reopened.page_layout(version, 0..pages).unwrap();
        println!("nr09_snapshot {format:?} {label} {stage} caret={caret:?} bytes={:x} layout={:x}",
            Sha256::digest(&bytes), Sha256::digest(format!("{layout:?}").as_bytes()));
    };
$check
"@)
$test = $test.Replace('        check(&expected);', '        check(&expected);' + [char]10 + '        capture(label, "edit");')
$test = $test.Replace('        check(original);', '        check(original);' + [char]10 + @"
        capture(label, "undo");
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Redo as usize)), None) };
        check(&expected);
        capture(label, "redo");
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
        check(original);
"@)
$wrapper = Join-Path $source 'engine/rhwp-wrap/src/rhwp.rs'
$text = [IO.File]::ReadAllText($wrapper)
$condition = '                    && (1..=8).contains(&count) && (1..=8).contains(&replacement.chars().count())'
if (!$text.Contains($condition)) { throw 'Missing probe condition.' }
$text = $text.Replace($condition, @"
                    && count == 8 && replacement.chars().count() == 1
                    && body_paragraph(core, target).is_some_and(|paragraph|
                        supports_plain_body_edit(paragraph) && paragraph.controls.is_empty()
                            && paragraph.char_shapes.len() == 1)
"@)
[IO.File]::WriteAllText($wrapper, $text)

# Keep one window per input. The existing runner can run the same binary with the flag on or off.
$test = $test.Replace('(0..WARMUP + TRIALS).filter_map(|index|', '(0..2).filter_map(|index|')
[IO.File]::WriteAllText($file, $test)
$source
