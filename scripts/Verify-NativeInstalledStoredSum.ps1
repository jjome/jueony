#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceRoot,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string]$DocumentCliSha256,
    [Parameter(Mandatory)][string]$ScratchDirectory
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$portable = "$SourceRoot/scripts/test-native-editor-portable-install.ps1"
$stories = "$SourceRoot/scripts/native-verification/Test-InstalledStoriesAndPicture.ps1"
$local = "$PSScriptRoot/Verify-NativeInstalledLocalMenuEntry.ps1"
$edits = "$PSScriptRoot/Verify-NativeInstalledEdits.ps1"
foreach ($item in @(
    @{ file=$portable; names='Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument' },
    @{ file=$stories; names=@('End-Dialog') },
    @{ file=$edits; names='Use-Document','Get-Section','Get-InspectionCopy','Save-ProbeWindow' }
)) {
    $ast = [scriptblock]::Create((Get-Content -LiteralPath $item.file -Raw)).Ast
    foreach ($name in $item.names) {
        $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
        if (!$node) { throw "Missing verification helper $name." }
        . ([scriptblock]::Create($node.Extent.Text))
    }
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
$exe = Join-Path $InstallDirectory 'jueony-editor-native.exe'
$cli = Join-Path $InstallDirectory 'jueony-doc.exe'
if ((Get-FileHash -LiteralPath $exe).Hash -ne $EditorSha256 -or (Get-FileHash -LiteralPath $cli).Hash -ne $DocumentCliSha256) {
    throw 'Installed executable hashes differ.'
}
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
Initialize-TestMenu
foreach ($file in "$SourceRoot/scripts/native-verification/Test-InstalledPdfReference.ps1",$stories,$edits,$local) {
    $text = Get-Content -LiteralPath $file -Raw
    Add-Type -TypeDefinition ([regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
}
Add-Type -AssemblyName System.Drawing
function Open-Owned($Editor,[IntPtr]$Window,[string]$Menu,[string]$Title) {
    [JueonyPortableQa.Menu]::Invoke($Window,$Menu)
    $dialog = Wait-EditorWindow $Editor $Title
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Window) { throw "Wrong owner for $Title." }
    $dialog
}
function Read-FirstRow([string]$Path) {
    $doc = Get-Section $Path
    $rows = $doc.SelectNodes('//*[local-name()="tbl"]/*[local-name()="tr"]')
    if ($rows.Count -ne 3) { throw 'Synthetic table row count differs.' }
    $cells = $rows[0].SelectNodes('./*[local-name()="tc"]')
    if ($cells.Count -ne 3) { throw 'Synthetic table column count differs.' }
    $field = $cells[1].SelectSingleNode('.//*[local-name()="fieldBegin"]')
    if (!$field -or !$field.InnerText.Contains('=SUM(A1:A2)')) { throw "Stored SUM expression missing in $Path." }
    $value = @($cells[1].SelectNodes('.//*[local-name()="t"]') | ForEach-Object InnerText) -join ''
    $operand = $rows[1].SelectSingleNode('./*[local-name()="tc"][1]').InnerText
    @{ value=$value; operand=$operand; field=$field.id }
}
$seed = Join-Path $scratch 'table-seed.hwpx'
$editor = Start-TestProcess $exe @() $scratch
try {
    $window = Wait-EditorWindow $editor 'Jueony'
    $dialog = Open-Owned $editor $window '표 만들기' '표 만들기'
    if (![JueonyPortableQa.Menu]::SetDialogText($dialog,580,'3') -or
        ![JueonyPortableQa.Menu]::SetDialogText($dialog,581,'3')) { throw 'Could not enter the synthetic 3×3 dimensions.' }
    End-Dialog $dialog 1
    Start-Sleep -Milliseconds 150
    Save-ProbeWindow $window 'table-seed.png'
    Save-TestDocument $window $editor $seed
    $editor.Refresh()
    if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode) { throw 'Seed editor did not close normally.' }
} finally { Stop-TestProcess $editor; $editor.Dispose() }
$seedHash = (Get-FileHash -LiteralPath $seed).Hash
$filled = Join-Path $scratch 'stored.hwpx'
function Save-StoredTable([string]$InputPath,[string]$OutputPath) {
    Use-Document $InputPath {
        param($editor,$window)
        [PictureHit]::Select($window,135,146)
        [ProbeEditMenu]::Text($window,'1')
        [PictureHit]::Select($window,135,164)
        [ProbeEditMenu]::Text($window,'2')
        [PictureHit]::Select($window,135,182)
        [ProbeEditMenu]::Text($window,'0')
        [PictureHit]::Select($window,323,146)
        [ProbeEditMenu]::Key($window,116)
        [ProbeEditMenu]::Key($window,40)
        $formula = Open-Owned $editor $window '수식 채우기...' '수식 채우기'
        if (![JueonyPortableQa.Menu]::SetDialogText($formula,610,'=SUM(A1:A2)') -or
            ![InstalledLocalMenu]::ClickButton($formula,612)) { throw 'Formula fill input or preview was unavailable.' }
        Start-Sleep -Milliseconds 150
        if (![JueonyPortableQa.Menu]::DialogText($formula,611).Contains('=SUM(A1:A2)')) { throw 'Unexpected single-cell formula preview.' }
        End-Dialog $formula 1
        Save-TestDocument $window $editor $OutputPath
    }
}
Save-StoredTable $seed $filled
$base = Read-FirstRow $filled
if ([decimal]$base.value -ne 3 -or $base.operand -ne '2') { throw "Synthetic formula seed differs: $($base | ConvertTo-Json -Compress)." }
$filledHash = (Get-FileHash -LiteralPath $filled).Hash
$hwp = Join-Path $scratch 'stored.hwp'
$hwpSeed = Join-Path $scratch 'table-seed.hwp'
$null = & $cli convert $seed $hwpSeed
if ($LASTEXITCODE -or !(Test-Path -LiteralPath $hwpSeed)) { throw 'Could not create the blank HWP table seed.' }
$hwpSeedHash = (Get-FileHash -LiteralPath $hwpSeed).Hash
Save-StoredTable $hwpSeed $hwp
$hwpHash = (Get-FileHash -LiteralPath $hwp).Hash
$after = Join-Path $scratch 'refreshed.hwpx'
$undo = Join-Path $scratch 'undone.hwpx'
Use-Document $filled {
    param($editor,$window)
    [PictureHit]::Select($window,135,164)
    [ProbeEditMenu]::Key($window,39)
    [ProbeEditMenu]::Text($window,'0')
    [PictureHit]::Select($window,509,146)
    foreach ($button in 2,617) {
        $dialog = Open-Owned $editor $window '표 계산...' '표 계산'
        $summary = [JueonyPortableQa.Menu]::DialogText($dialog,618)
        if ([JueonyPortableQa.Menu]::DialogText($dialog,610) -cne '=SUM(A1:A2)' -or
            ![InstalledLocalMenu]::ButtonEnabled($dialog,617) -or $summary -notmatch '21' -or $summary -notmatch '3') {
            throw "Unexpected stored SUM disclosure: $summary"
        }
        End-Dialog $dialog $button
        "PASS HWPX stored SUM dialog decision $button with disclosure: $($summary -replace '\s+',' ')."
    }
    Save-TestDocument $window $editor $after
    [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
    Save-TestDocument $window $editor $undo
}
$approved = Read-FirstRow $after
$undone = Read-FirstRow $undo
if ([decimal]$approved.value -ne 21 -or [decimal]$undone.value -ne 3 -or $approved.operand -ne '20' -or $undone.operand -ne '20' -or
    $approved.field -ne $base.field -or $undone.field -ne $base.field) {
    throw "Stored SUM approval or one Undo differed: $($approved | ConvertTo-Json -Compress); $($undone | ConvertTo-Json -Compress)."
}
Use-Document $hwp {
    param($editor,$window)
    [PictureHit]::Select($window,509,146)
    $dialog = Open-Owned $editor $window '표 계산...' '표 계산'
    if ([JueonyPortableQa.Menu]::DialogText($dialog,610) -cne '=SUM(A1:A2)') {
        throw 'The HWP negative control did not reopen with an adjacent stored SUM.'
    }
    if ([InstalledLocalMenu]::ButtonEnabled($dialog,617) -or [JueonyPortableQa.Menu]::DialogText($dialog,618)) {
        throw 'HWP unexpectedly exposed the stored SUM refresh.'
    }
    [JueonyPortableQa.Menu]::Command($dialog,617)
    Start-Sleep -Milliseconds 250
    if (![InstalledLocalMenu]::IsWindow($dialog)) { throw 'HWP accepted the unavailable stored SUM command.' }
    End-Dialog $dialog 2
    'PASS HWP omitted and rejected the stored SUM command.'
}
foreach ($copy in $after,$undo) {
    $hash = (Get-FileHash -LiteralPath $copy).Hash
    Use-Document $copy {}
    if ((Get-FileHash -LiteralPath $copy).Hash -ne $hash) { throw 'A reopened HWPX copy changed.' }
    "PASS reopened $([IO.Path]::GetFileName($copy)) SHA-256 $hash."
}
if ((Get-FileHash -LiteralPath $seed).Hash -ne $seedHash -or (Get-FileHash -LiteralPath $filled).Hash -ne $filledHash -or
    (Get-FileHash -LiteralPath $hwp).Hash -ne $hwpHash -or (Get-FileHash -LiteralPath $hwpSeed).Hash -ne $hwpSeedHash) { throw 'A protected original changed.' }
'PASS one Undo restored only the stored field; original HWP and HWPX fingerprints preserved.'
