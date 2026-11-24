param([Parameter(Mandatory)][string]$Scratch, [Parameter(Mandatory)][string]$PreparedEngine, [ValidateSet("e1a59164", "dd2b6e79")][string]$Revision = "e1a59164")
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$root = [IO.Path]::GetFullPath($Scratch)
$allowed = Join-Path $repo 'build/rhwp-wrap'
if (!$root.StartsWith($allowed + '\', [StringComparison]::OrdinalIgnoreCase) -or (Test-Path $root)) {
    throw 'Choose a new directory under build/rhwp-wrap.'
}
$prepared = (Resolve-Path $PreparedEngine).Path
$pin = Get-Content "$prepared/.jueony-prepared.json" -Raw | ConvertFrom-Json
$patches = @(Get-ChildItem "$repo/engine/patches" -Filter '*.patch' -File | Sort-Object Name)
if ($pin.sourceId -ne '14adbbf83c779371' -or $pin.patches.Count -ne 255 -or $patches.Count -ne 255) {
    throw 'Unexpected prepared engine identity.'
}
for ($i = 0; $i -lt 255; $i++) {
    if ($patches[$i].Name -cne $pin.patches[$i].name -or
        (Get-FileHash $patches[$i].FullName).Hash -ne $pin.patches[$i].sha256) { throw "Patch mismatch at $i." }
}
New-Item -ItemType Directory -Path $root | Out-Null
git -C $repo archive --format=zip --output="$root/source.zip" "$Revision"
if ($LASTEXITCODE) { throw 'Could not archive the fixed revision.' }
$source = Join-Path $root 'source'
Expand-Archive "$root/source.zip" $source
New-Item -ItemType Directory -Force "$source/build/rhwp-wrap" | Out-Null
Copy-Item $prepared "$source/build/rhwp-wrap/pinned-rhwp" -Recurse

function Replace-Once([string]$file, [string]$old, [string]$new) {
    $text = [IO.File]::ReadAllText($file).Replace("`r", '')
    if ([regex]::Matches($text, [regex]::Escape($old)).Count -ne 1) { throw "Unexpected source anchor in $file." }
    [IO.File]::WriteAllText($file, $text.Replace($old, $new.Replace("`r", '')))
}
$wrapper = "$source/engine/rhwp-wrap/src/rhwp.rs"
$old = '                replace_body_scalars(core, target, start..start + count, replacement)?;'
Replace-Once $wrapper $old @"
                if std::env::var_os("JUEONY_NR09_LOCAL_REPLACE").is_some()
                    && (1..=8).contains(&count) && (1..=8).contains(&replacement.chars().count())
                    && !replacement.contains(['\r', '\n', '\t'])
                {
                    core.replace_body_text_local_native(target.section, target.paragraph, start, count, replacement)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                } else {
$old
                }
"@
foreach ($probe in @(
    @{ Path = 'commands/text_editing.rs'; Anchor = '    pub(crate) fn reflow_paragraph(&mut self, section_idx: usize, para_idx: usize) {'; Name = 'reflow' },
    @{ Path = 'queries/rendering.rs'; Anchor = '    pub(crate) fn recompose_paragraph(&mut self, section_idx: usize, para_idx: usize) {'; Name = 'recompose' },
    @{ Path = 'queries/rendering.rs'; Anchor = '    pub(crate) fn paginate(&mut self) {'; Name = 'paginate' }
)) {
    Replace-Once "$source/build/rhwp-wrap/pinned-rhwp/src/document_core/$($probe.Path)" $probe.Anchor (
        $probe.Anchor + "`n        eprintln!(`"nr09_count $($probe.Name)`");"
    )
}
$anchor = '    pub(super) fn caret_rect(&self, position: TextPosition) -> Result<CaretRect, CaretRectError> {'
Replace-Once $wrapper $anchor ($anchor + "`n        eprintln!(`"nr09_count caret`");")

$program = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'nr-09-9709a827-projection-port.rs')).Replace("`r", '')
$program = $program.Replace(', time::Instant', '')
$program = $program.Replace('edges[split - 8]..edges[split + 8]', 'edges[split - 4]..edges[split + 4]')
$start = $program.IndexOf('        let mut expected = [None, None, None];')
if ($start -lt 0) { throw 'Previous probe structure changed.' }
$program = $program.Substring(0, $start) + @"
        assert_eq!(original[range.clone()].chars().count(), 8);
        eprintln!("nr09_begin {label}");
        let mut version = write(&mut editor, v, TextRange { paragraph, bytes: range.clone() }, "검");
        let (rect, visible) = editor.page_after_caret(version, caret, 37).unwrap();
        eprintln!("nr09_end {label}");
        for stage in 0..3 {
            if stage == 1 { version = editor.undo(version).unwrap(); }
            if stage == 2 { version = editor.redo(version).unwrap(); }
            let expected = if stage == 1 { &original } else { &edited };
            assert_eq!(editor.paragraph(version, paragraph).unwrap(), expected);
            let saved = editor.encode_document(version, format).unwrap();
            fs::write(scratch.join(format!("{label}-{stage}.bin")), &saved).unwrap();
            let mut reopened = open();
            let reopened_version = reopened.open_document(&saved).unwrap();
            assert_eq!(reopened.paragraph(reopened_version, paragraph).unwrap(), expected);
            let count = editor.page_layout(version, 0..0).unwrap().total_pages;
            let all = editor.page_layout(version, 0..count).unwrap();
            let caret_rect = editor.caret_rect(version, caret).unwrap();
            let reopened_count = reopened.page_layout(reopened_version, 0..0).unwrap().total_pages;
            let reopened_layout = reopened.page_layout(reopened_version, 0..reopened_count).unwrap();
            fs::write(scratch.join(format!("{label}-{stage}.layout")),
                format!("{caret_rect:#?}\n{all:#?}\n{reopened_layout:#?}")).unwrap();
        }
        fs::write(scratch.join(format!("{label}-visible.layout")), format!("{rect:#?}\n{visible:#?}")).unwrap();
        assert_eq!(fs::read(scratch.join(format!("synthetic.{label}"))).unwrap(), input);
    }
}
"@
$examples = New-Item -ItemType Directory -Force "$source/apps/editor-native/examples"
[IO.File]::WriteAllText((Join-Path $examples.FullName 'nr09_local_replace.rs'), $program)
$source
