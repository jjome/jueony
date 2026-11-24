param([string]$Engine = 'build/rhwp-wrap/pinned-rhwp')
$ErrorActionPreference = 'Stop'
$manifest = Get-Content -LiteralPath "$Engine/.jueony-prepared.json" -Raw | ConvertFrom-Json
$patches = @(Get-ChildItem engine/patches -Filter '*.patch' | Sort-Object Name)
if ($manifest.sourceId -ne '51a97fdb577378f1' -or $patches.Count -ne $manifest.patches.Count) {
    throw 'Prepared engine does not match the experiment'
}
for ($index = 0; $index -lt $patches.Count; $index++) {
    $patch = $patches[$index]
    $entry = $manifest.patches[$index]
    if ($patch.Name -cne $entry.name -or (Get-FileHash -LiteralPath $patch.FullName).Hash -ine $entry.sha256) {
        throw "Prepared engine mismatch at $($patch.Name)"
    }
}

function Read-Method($file, $name) {
    $code = Get-Content -LiteralPath $file -Raw
    $match = [regex]::Match($code, '(?ms)^(?<indent> *)' + '(?:pub(?:\(crate\))? )?fn ' + $name + '\(.*?^\k<indent>\}')
    if (!$match.Success) { throw "Could not identify $name in $file" }
    $match.Value
}
function Require-Sequence($body, $name, $sequence) {
    $position = 0
    foreach ($call in $sequence) {
        $position = $body.IndexOf($call, $position, [StringComparison]::Ordinal)
        if ($position -lt 0) { throw "$name does not contain the expected ordered call $call" }
        $position += $call.Length
    }
}

$core = "$Engine/src/document_core"
$render = "$core/queries/rendering.rs"
$document = "$core/commands/document.rs"
$edit = "$core/commands/text_editing.rs"
Require-Sequence (Read-Method $document 'begin_batch_native') 'begin_batch_native' @('self.batch_mode = true;')
Require-Sequence (Read-Method $document 'end_batch_native') 'end_batch_native' @('self.batch_mode = false;', 'self.paginate();')
Require-Sequence (Read-Method $render 'paginate_if_needed') 'paginate_if_needed' @('if !self.batch_mode', 'self.paginate();')
foreach ($name in 'delete_text_native','insert_text_at_caret_native') {
    $body = Read-Method $edit $name
    if ($body.Contains('batch_mode')) { throw "Review the new batch-mode branch in $name" }
    Require-Sequence $body $name @('paragraph_flow_end(', 'self.reflow_paragraph(', 'recalculate_section_vpos_with_origin(',
        'self.recompose_paragraph(', 'self.paginate_if_needed();', 'self.event_log.push(')
    "$name reflows and recomposes before the pagination-only batch gate"
}
$wrapper = 'engine/rhwp-wrap/src/rhwp.rs'
Require-Sequence (Read-Method $wrapper 'replace_body_scalars') 'replace_body_scalars' @('core.delete_text_native(', 'core.insert_text_native(')
Require-Sequence (Read-Method $wrapper 'atomic_edit<Outcome>') 'atomic_edit' @('save_snapshot_native()', 'apply(&mut self.core)', 'restore_snapshot_native(snapshot)')
"Verified prepared engine $($manifest.sourceId), $($patches.Count) patch hashes and ordered call boundaries"
