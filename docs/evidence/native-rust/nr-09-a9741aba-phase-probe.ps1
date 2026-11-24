param([Parameter(Mandatory)][string]$Scratch)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$destination = [IO.Path]::GetFullPath($Scratch)
$root = Join-Path $repo 'build/rhwp-wrap'
if (!$destination.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase) -or (Test-Path $destination)) {
    throw 'Select a new directory below build/rhwp-wrap'
}
New-Item -ItemType Directory $destination | Out-Null
git -C $repo archive --format=zip --output="$destination/source.zip" a9741abaf109d03f29804e6949d8295a74478a87
if ($LASTEXITCODE) { throw 'Could not export fixed source' }
Expand-Archive "$destination/source.zip" "$destination/source"
$source = "$destination/source"
New-Item -ItemType Directory -Force "$source/build/rhwp-wrap" | Out-Null
Copy-Item "$root/pinned-rhwp" "$source/build/rhwp-wrap/pinned-rhwp" -Recurse
$ceiling = $env:GIT_CEILING_DIRECTORIES
try {
    $env:GIT_CEILING_DIRECTORIES = $destination
    git -C $source apply --unidiff-zero docs/evidence/native-rust/nr-09-1fd5fe4f-edit-timing.patch
    if ($LASTEXITCODE) { throw 'Previous workload patch does not apply' }
} finally {
    $env:GIT_CEILING_DIRECTORIES = $ceiling
}

function Add-Probe($file, $anchor, $replacement, $expected = 1) {
    $code = [IO.File]::ReadAllText($file).Replace("`r", '')
    if ([regex]::Matches($code, [regex]::Escape($anchor)).Count -ne $expected) {
        throw "Unexpected phase anchor in $file"
    }
    [IO.File]::WriteAllText($file, $code.Replace($anchor, $replacement.Replace("`r", '')))
}

$wrapper = "$source/engine/rhwp-wrap/src/rhwp.rs"
Add-Probe $wrapper '        let snapshot = self.core.save_snapshot_native();' @'
        let phase = std::time::Instant::now();
        let snapshot = self.core.save_snapshot_native();
        eprintln!("phase rollback_snapshot_us={}", phase.elapsed().as_micros());
'@
Add-Probe $wrapper '            snapshot: self.core.save_snapshot_native(),' @'
            snapshot: {
                let phase = std::time::Instant::now();
                let snapshot = self.core.save_snapshot_native();
                eprintln!("phase history_snapshot_us={}", phase.elapsed().as_micros());
                snapshot
            },
'@
Add-Probe $wrapper '        let caret = self.caret_rect(position).ok();' @'
        let phase = std::time::Instant::now();
        let caret = self.caret_rect(position).ok();
        eprintln!("phase caret_us={}", phase.elapsed().as_micros());
'@
Add-Probe $wrapper '        let page = self.project_page_inner(index, true, index == displayed && caret.is_some())?;' @'
        let phase = std::time::Instant::now();
        let reuse = index == displayed && caret.is_some();
        let page = self.project_page_inner(index, true, reuse)?;
        eprintln!("phase projection_us={} reuse={} page={}", phase.elapsed().as_micros(), reuse, index + 1);
'@
$native = "$source/build/rhwp-wrap/pinned-rhwp/src/document_core/commands/text_editing.rs"
foreach ($operation in 'insert_text_at_caret_native', 'delete_text_native') {
    $code = [IO.File]::ReadAllText($native).Replace("`r", '')
    $start = $code.IndexOf(" fn $operation(")
    $end = $code.IndexOf("`n    pub", $start + 1)
    if ($start -lt 0 -or $end -lt 0) { throw "Cannot locate $operation" }
    $method = $code.Substring($start, $end - $start)
    if (!$method.Contains('self.reflow_paragraph(section_idx, para_idx);') -or !$method.Contains('self.paginate_if_needed();')) {
        throw "Layout anchors changed in $operation"
    }
    $instrumented = $method.Replace('self.reflow_paragraph(section_idx, para_idx);',
        "let phase = std::time::Instant::now();`n            self.reflow_paragraph(section_idx, para_idx);")
    $instrumented = $instrumented.Replace('self.paginate_if_needed();',
        "self.paginate_if_needed();`n            eprintln!(`"phase ${operation}_layout_us={}`", phase.elapsed().as_micros());")
    [IO.File]::WriteAllText($native, $code.Substring(0, $start) + $instrumented + $code.Substring($end))
}
$test = "$source/apps/editor-native/src/window_large_document_performance_test.rs"
Add-Probe $test @'
        let before = Instant::now();
        unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM('검' as usize)), Some(LPARAM(1))) };
        let dispatch = before.elapsed();
'@ @'
        eprintln!("phase_begin stage={label}");
        let before = Instant::now();
        unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM('검' as usize)), Some(LPARAM(1))) };
        let dispatch = before.elapsed();
        eprintln!("phase_end stage={label}");
'@
Write-Output $source
