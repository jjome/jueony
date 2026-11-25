#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceRoot,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string]$FixtureStem,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [ValidateSet('hwp','hwpx')][string[]]$Formats = @('hwp','hwpx')
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
foreach ($helper in @(
    @{path="$SourceRoot/scripts/test-native-editor-portable-install.ps1"; names='Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument'},
    @{path="$SourceRoot/scripts/native-verification/Test-InstalledStoriesAndPicture.ps1"; names=@('End-Dialog')},
    @{path="$SourceRoot/scripts/native-verification/Test-InstalledPdfReference.ps1"; names=@()},
    @{path="$PSScriptRoot/Verify-NativeInstalledEdits.ps1"; names='Get-InspectionCopy','Get-Section','Save-ProbeWindow'}
)) {
    $text = Get-Content -LiteralPath $helper.path -Raw
    $ast = [scriptblock]::Create($text).Ast
    foreach ($name in $helper.names) {
        $node = $ast.Find({param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
        if (!$node) { throw "Missing helper $name." }
        . ([scriptblock]::Create($node.Extent.Text))
    }
    $native = [regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@")
    if ($native.Success -and $helper.path -notlike '*test-native-editor-portable-install.ps1') {
        Add-Type -TypeDefinition $native.Groups[1].Value
    }
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
$exe = Join-Path $InstallDirectory 'jueony-editor-native.exe'
$cli = Join-Path $InstallDirectory 'jueony-doc.exe'
if ((Get-FileHash -LiteralPath $exe).Hash -ine $EditorSha256) { throw 'Installed GUI fingerprint differs.' }
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
Initialize-TestMenu
Add-Type -AssemblyName System.Drawing.Common
$workspace = (New-Item -ItemType Directory -Force (Join-Path $profile 'Jueony/Workspaces')).FullName
$macros = (New-Item -ItemType Directory (Join-Path $profile 'Jueony/MacroDefinitions')).FullName
$state = Join-Path $workspace 'workspaces.json'
$defs = Join-Path $macros 'macro-definitions-1.json'
$records = Join-Path $macros 'macro-definitions-1.recordings.json'
'{"schema":1,"state":{"revision":1,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 빈 행 업무","active_thread":2,"threads":[{"id":2,"title":"합성","messages":[]}]}]}}' |
    Set-Content -LiteralPath $state -Encoding utf8NoBOM
@{schema=1; workspace=1; definitions=@(
    @{name='fixture-hwp'; needle_template='AA'; replacement_template='BB'},
    @{name='fixture-hwpx'; needle_template='AA'; replacement_template='BB'}
)} | ConvertTo-Json -Depth 5 -Compress | Set-Content -LiteralPath $defs -Encoding utf8NoBOM
$protected = @(Get-FileHash -LiteralPath $state,$defs)
function Get-DocumentRows([string]$Document) {
    $xml = Get-Section $Document
    $tables = $xml.SelectNodes("//*[local-name()='tbl']")
    if ($tables.Count -ne 1 -or $tables[0].colCnt -ne '2') { throw 'Unexpected table shape.' }
    $values = foreach ($row in $tables[0].SelectNodes("./*[local-name()='tr']")) {
        ($row.SelectNodes("./*[local-name()='tc']") | ForEach-Object InnerText) -join ','
    }
    $values -join '|'
}
function Get-RecordingHash {
    if (Test-Path -LiteralPath $records) { (Get-FileHash -LiteralPath $records).Hash }
}
function Use-Document([string]$Path,[scriptblock]$Action) {
    $editor = Start-TestProcess $exe @($Path) $scratch -Capture
    $stdout = $editor.StandardOutput.ReadToEndAsync()
    $stderr = $editor.StandardError.ReadToEndAsync()
    try {
        $window = Wait-EditorWindow $editor "$([IO.Path]::GetFileName($Path)) — Jueony"
        & $Action $editor $window
        $editor.Refresh()
        if ((!$editor.HasExited -and (!$editor.CloseMainWindow() -or !$editor.WaitForExit(8000))) -or $editor.ExitCode) {
            throw 'Editor did not close normally.'
        }
    } finally {
        try {
            Stop-TestProcess $editor
            $stem = "$([IO.Path]::GetFileName($Path)).$($editor.Id)"
            Set-Content -LiteralPath (Join-Path $scratch "$stem.stdout.txt") -Value $stdout.GetAwaiter().GetResult() -NoNewline
            Set-Content -LiteralPath (Join-Path $scratch "$stem.stderr.txt") -Value $stderr.GetAwaiter().GetResult() -NoNewline
            "GUI $stem exit=$($editor.ExitCode) stdout=$stem.stdout.txt stderr=$stem.stderr.txt"
        } finally { $editor.Dispose() }
    }
}
foreach ($format in $Formats) {
    $original = (Resolve-Path -LiteralPath "$FixtureStem.$format").Path
    $source = Join-Path $scratch "source.$format"
    [IO.File]::Copy($original,$source)
    $protected += Get-FileHash -LiteralPath $source,$original
    $beforeRows = Get-DocumentRows $source
    if ($beforeRows -cne 'AA,AB|BA,BB') { throw "Unexpected fixture rows: $beforeRows." }
    $previousRecord = Get-RecordingHash
    foreach ($approve in $false,$true) {
        $scenario = if ($approve) { 'approved' } else { 'canceled' }
        $target = Join-Path $scratch "$scenario.$format"
        $result = @{ hash=$null; outcome='unobserved' }
        Use-Document $source {
            param($editor,$window)
            [PictureHit]::Select($window,133,169)
            [JueonyPortableQa.Menu]::Invoke($window,'업무 반복 치환 정의')
            $library = Wait-EditorWindow $editor '저장된 반복 치환'
            $index = if ($format -eq 'hwp') { 0 } else { 1 }
            if ([JueonyPortableQa.Menu]::Owner($library) -ne $window -or
                [JueonyPortableQa.Menu]::DialogText($library,610) -cne '합성 빈 행 업무' -or
                [PdfReferenceList]::Entry($library,611,$index) -cne "fixture-$format") { throw 'Unexpected macro library.' }
            [PdfReferenceList]::Select($library,611,$false,$index)
            [JueonyPortableQa.Menu]::Command($library,653)
            $review = Wait-EditorWindow $editor '표 빈 행 삽입 확인'
            if ([JueonyPortableQa.Menu]::Owner($review) -ne $window -or
                [JueonyPortableQa.Menu]::DialogText($review,108) -notlike '*2행 × 2열*' -or
                [JueonyPortableQa.Menu]::DialogText($review,109) -notlike '*2행 위치에 빈 행 삽입 · 3행 × 2열*') {
                throw 'Unexpected row insertion review.'
            }
            "$format owned review PID=$($editor.Id) owner=$window review=$review approved=$approve"
            End-Dialog $review $(if ($approve) { 1 } else { 2 })
            $deadline = [DateTime]::UtcNow.AddSeconds(5)
            while ([PdfReferenceList]::IsWindow($review)) {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'Row review did not close.' }
                Start-Sleep -Milliseconds 75
            }
            Start-Sleep -Milliseconds 250
            if ($approve) { Save-ProbeWindow $window "$format-approval.png" }
            $result.hash = Get-RecordingHash
            $result.outcome = if (!$approve) { 'canceled' } elseif ($result.hash -cne $previousRecord) { 'recorded' } else { 'not published' }
            if (!$approve -and $result.hash -cne $previousRecord) { throw 'Cancel modified the recording.' }
            Save-TestDocument $window $editor $target
        }
        $expectedRows = if ($result.outcome -eq 'recorded') { 'AA,AB|,|BA,BB' } else { $beforeRows }
        if ((Get-DocumentRows $target) -cne $expectedRows) { throw 'Saved row geometry or values differed.' }
        $report = & $cli inspect $target | ConvertFrom-Json
        if ($LASTEXITCODE -or $report.format -cne $format -or $report.page_count -ne 1) { throw 'Unexpected saved format or page count.' }
        $hash = (Get-FileHash -LiteralPath $target).Hash
        Use-Document $target { param($editor,$window) "Separate reopen PID=$($editor.Id)" }
        if ((Get-FileHash -LiteralPath $target).Hash -cne $hash -or (Get-RecordingHash) -cne $result.hash) {
            throw 'Reopen modified the document or recording file.'
        }
        "$format $($result.outcome), rows=$expectedRows, output=$hash, recording=$($result.hash), both editors exit 0"
    }
}
if (Compare-Object $protected @(Get-FileHash -LiteralPath $protected.Path) -Property Path,Hash) { throw 'Protected input changed.' }
'PASS original, input copies, definitions and workspace preserved.'
