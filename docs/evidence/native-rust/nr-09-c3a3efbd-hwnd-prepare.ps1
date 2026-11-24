param([Parameter(Mandatory)][string]$Source)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$sourcePath = (Resolve-Path $Source).Path
$root = Join-Path $repo 'build/rhwp-wrap'
if (!$sourcePath.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Use the existing ignored source cache' }
$id = (Get-Content "$sourcePath/build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json" -Raw | ConvertFrom-Json).sourceId
if ($id -ne '51a97fdb577378f1') { throw 'Unexpected prepared engine' }
$zip = Join-Path (Split-Path $sourcePath) 'c3a3efbd-source.zip'
git -C $repo archive --format=zip --output=$zip c3a3efbd apps/editor-native engine/rhwp-wrap fixtures
if ($LASTEXITCODE) { throw 'Could not export fixed source' }
Expand-Archive $zip $sourcePath -Force
$previous = $env:GIT_CEILING_DIRECTORIES
try {
    $env:GIT_CEILING_DIRECTORIES = Split-Path $sourcePath
    $patch = "$repo/docs/evidence/native-rust/nr-09-1fd5fe4f-edit-timing.patch"
    git -C $sourcePath apply --unidiff-zero $patch
    if ($LASTEXITCODE) { throw 'Could not apply base HWND test' }
} finally { $env:GIT_CEILING_DIRECTORIES = $previous }

function Replace-Anchor($file, $anchor, $replacement) {
    $code = [IO.File]::ReadAllText($file).Replace("`r", '')
    $anchor = $anchor.Replace("`r", '')
    if ([regex]::Matches($code, [regex]::Escape($anchor)).Count -ne 1) { throw "Unexpected source anchor in $file" }
    [IO.File]::WriteAllText($file, $code.Replace($anchor, $replacement.Replace("`r", '')))
}
$wrapper = "$sourcePath/engine/rhwp-wrap/src/rhwp.rs"
Replace-Anchor $wrapper 'let page = self.project_page_inner(index, true, index == displayed && caret.is_some())?;' @'
let reuse = caret.is_some() && (index == displayed || std::env::var_os("JUEONY_NR09_CROSS_PAGE_CACHE").is_some());
        let page = self.project_page_inner(index, true, reuse)?;
'@
$test = "$sourcePath/apps/editor-native/src/window_large_document_performance_test.rs"
Replace-Anchor $test @'
        let before = Instant::now();
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
'@ @'
        if label == "cross" {
            use windows::Win32::UI::Input::KeyboardAndMouse::VK_NEXT;
            super::super::window_tabs_test::shortcut(&window.state, window.hwnd, VK_NEXT.0, true, false);
            repaint(&window, "show following page before Undo");
            assert_eq!(window.state.preview.borrow().page().unwrap().index, end_page);
        }
        let before = Instant::now();
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
'@
Replace-Anchor $test @'
    let cross = input(range, "cross");
'@ @'
    let cross = input(range, "cross");
    assert_eq!(window.state.preview.borrow().page().unwrap().index, start_page);
    if record {
        {
            let preview = window.state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            let caret = preview.active_caret_at(snapshot.caret).unwrap();
            let page = preview.page().unwrap();
            println!("undo_proof page={} byte={} x={} y={} height={} projection={:x}",
                page.index + 1, snapshot.caret, caret.x, caret.y, caret.height,
                Sha256::digest(format!("{page:?}").as_bytes()));
        }
        sample_selection_frame(&window, start_page, "undone");
        let saved = tempfile::tempdir().unwrap();
        let saved_path = saved.path().join(path.file_name().unwrap());
        window.state.preview.borrow_mut().save_new_file(saved_path.clone()).unwrap();
        let bytes = fs::read(&saved_path).unwrap();
        let mut editor = open();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.paragraph(reopened, start.paragraph).unwrap(), original);
        assert_eq!(editor.page_layout(reopened, 0..0).unwrap().total_pages, 73);
        println!("undo_saved bytes={} sha256={:x}", bytes.len(), Sha256::digest(bytes));
    }
'@
'Prepared fixed HWND source'
