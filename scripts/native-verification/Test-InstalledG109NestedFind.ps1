#requires -Version 7.0
param([Parameter(Mandatory)][string]$Kit, [Parameter(Mandatory)][string]$ScratchDirectory)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$kitDirectory = (Resolve-Path -LiteralPath $Kit).Path
$run = Split-Path -Parent $kitDirectory
$revision = '35d8c0c0268be05586946bdc22305e680172037d'
$trusted = '890674bc9734dac1fe51620e16d372d257e36db1027d5a22041d9ba0a4d8fbeb'
function Digest([string]$Path) { (Get-FileHash -LiteralPath $Path).Hash.ToLowerInvariant() }
$receipt = Get-Content (Join-Path $run 'build-receipt.json') -Raw | ConvertFrom-Json
$kitReceipt = Get-Content (Join-Path $run 'kit-result.json') -Raw | ConvertFrom-Json
$package = Join-Path $kitDirectory 'package'
if ((Get-Content (Join-Path $run 'source.log') -TotalCount 1) -cne $revision -or
    $receipt.sourceId -cne '2d33cc40da36477e' -or $receipt.patchCount -ne 256 -or
    $kitReceipt.ManifestSha256 -ne $trusted -or (Digest (Join-Path $package 'package.json')) -ne $trusted) {
    throw 'Use the exact verified 35d8c0c0 kit.'
}
$qa = Join-Path $root 'scripts/test-native-editor-portable-install.ps1'
$nodes = [scriptblock]::Create((Get-Content -LiteralPath $qa -Raw)).Ast
foreach ($name in 'Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument') {
    $fn = $nodes.Find({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -ceq $name},$true)
    . ([scriptblock]::Create($fn.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony'))) { throw 'An empty disposable Known Folder is required.' }
Initialize-TestMenu
$feature = [scriptblock]::Create((Get-Content (Join-Path $PSScriptRoot 'Test-InstalledFeatureDialogs.ps1') -Raw)).Ast
$searchProbe = $feature.Find({ param($node) $node -is [System.Management.Automation.Language.CommandAst] -and $node.GetCommandName() -eq 'Add-Type' }, $true)
& ([scriptblock]::Create($searchProbe.Extent.Text))
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class G109Direction {
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr dialog, int id);
    [DllImport("user32.dll")] static extern bool CheckRadioButton(IntPtr dialog, int first, int last, int selected);
    public static bool Set(IntPtr dialog, bool forward) => GetDlgItem(dialog, 1056) != IntPtr.Zero &&
        GetDlgItem(dialog, 1057) != IntPtr.Zero && CheckRadioButton(dialog, 1056, 1057, forward ? 1057 : 1056);
}
'@

$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$install = & (Join-Path $kitDirectory 'Install-NativeEditorPortable.ps1') -PackageDirectory $package `
    -ExpectedManifestSha256 $trusted -InstallRoot $scratch
$fixture = Join-Path $root 'apps/editor-native/tests/fixtures/nested-cell-search.hwpx'
$fixtureHash = '48118d8afbc573274e1bf8e7c2407f233c13d4d024886c33758d66227a257565'
if ((Digest $fixture) -ne $fixtureHash) { throw 'Unexpected nested search fixture.' }
$inputHwpx = Join-Path $scratch 'nested.hwpx'
[IO.File]::Copy($fixture, $inputHwpx)

function Use-Cli([string[]]$Arguments) {
    $cli = Start-TestProcess $install.CommandLineExecutable $Arguments $scratch -Capture
    try {
        $report = $cli.StandardOutput.ReadToEndAsync()
        $diagnostics = $cli.StandardError.ReadToEndAsync()
        if (!$cli.WaitForExit(10000) -or $cli.ExitCode -ne 0) { throw "CLI $Arguments failed: $($diagnostics.Result)" }
        $report.Result | ConvertFrom-Json
    } finally { Stop-TestProcess $cli; $cli.Dispose() }
}
function Read-Nested([string]$Path) {
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $reader = [IO.StreamReader]::new($zip.GetEntry('Contents/section0.xml').Open())
        try { [xml]$xml = $reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $zip.Dispose() }
    [ordered]@{
        text = @($xml.SelectNodes("//*[local-name()='t']") | ForEach-Object { $_.InnerText }) -join '|'
        table = @($xml.SelectNodes("//*[local-name()='tbl' or local-name()='cellAddr' or local-name()='cellSpan']") |
            ForEach-Object {
                $depth = $_.SelectNodes("ancestor::*[local-name()='tbl']").Count
                "$($_.LocalName):$depth`:$($_.Attributes.Value -join ',')"
            }) -join '|'
        markerDepth = @($xml.SelectNodes("//*[local-name()='t' and contains(.,'검수표식')]") | ForEach-Object {
            $_.SelectNodes("ancestor::*[local-name()='tbl']").Count
        })
    }
}
function Find-Dialog($Process) {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $dialog = [SearchProbe]::Find($Process.Id, 1901)
        if ($dialog -ne [IntPtr]::Zero) { return $dialog }
        Start-Sleep -Milliseconds 50
    } while ([DateTime]::UtcNow -lt $deadline)
    throw 'Nested search dialog unavailable.'
}
function Set-Field($Dialog, [int]$Id, [string]$Text) {
    if (![JueonyPortableQa.Menu]::SetDialogText($Dialog, $Id, $Text)) { throw "Could not fill control $Id" }
}
function Close-Editor($Editor) {
    if (!$Editor.CloseMainWindow() -or !$Editor.WaitForExit(10000) -or $Editor.ExitCode -ne 0) { throw 'Editor did not exit normally.' }
}

$inputHwp = Join-Path $scratch 'nested.hwp'
$null = Use-Cli @('convert', $inputHwpx, $inputHwp)
$results = foreach ($extension in 'hwpx', 'hwp') {
    $inputPath = Join-Path $scratch "nested.$extension"
    $sourceHash = Digest $inputPath
    $edited = Join-Path $scratch "edited.$extension"
    $undone = Join-Path $scratch "undone.$extension"
    $editor = Start-TestProcess $install.EditorExecutable @($inputPath) $scratch
    try {
        $window = Wait-EditorWindow $editor "nested.$extension — Jueony"
        [JueonyPortableQa.Menu]::Invoke($window, '본문 찾기')
        $find = Find-Dialog $editor
        [SearchProbe]::NestedCells($find)
        Set-Field $find 0x480 '한'
        foreach ($forward in $true, $true, $false) {
            if (![G109Direction]::Set($find, $forward)) { throw 'Find direction control unavailable.' }
            [SearchProbe]::Command($find, 1)
        }
        [SearchProbe]::Command($find, 2)

        [JueonyPortableQa.Menu]::Invoke($window, '본문 바꾸기')
        $replace = Find-Dialog $editor
        [SearchProbe]::NestedCells($replace)
        Set-Field $replace 0x480 '한'
        Set-Field $replace 0x481 '검수표식'
        [SearchProbe]::Command($replace, 1)
        [SearchProbe]::Command($replace, 0x400)
        [SearchProbe]::Command($replace, 2)
        Save-TestDocument $window $editor $edited
        [JueonyPortableQa.Menu]::Invoke($window, '실행 취소')
        Save-TestDocument $window $editor $undone
        Close-Editor $editor
    } finally { Stop-TestProcess $editor; $editor.Dispose() }

    $editor = Start-TestProcess $install.EditorExecutable @($edited) $scratch
    try { $null = Wait-EditorWindow $editor "edited.$extension — Jueony"; Close-Editor $editor }
    finally { Stop-TestProcess $editor; $editor.Dispose() }
    $baselineXml = $inputPath
    $editedXml = $edited
    $undoneXml = $undone
    if ($extension -eq 'hwp') {
        $baselineXml = Join-Path $scratch 'hwp-baseline.hwpx'
        $editedXml = Join-Path $scratch 'hwp-edited.hwpx'
        $undoneXml = Join-Path $scratch 'hwp-undone.hwpx'
        $null = Use-Cli @('convert', $inputPath, $baselineXml)
        $null = Use-Cli @('convert', $edited, $editedXml)
        $null = Use-Cli @('convert', $undone, $undoneXml)
    }
    $before = Read-Nested $baselineXml
    $after = Read-Nested $editedXml
    $undo = Read-Nested $undoneXml
    if ($after.markerDepth.Count -ne 1 -or $after.markerDepth[0] -ne 2 -or
        $after.text -cne $before.text.Replace('한📝한', '검수표식📝한') -or $before.table -cne $after.table -or
        $before.text -cne $undo.text -or $before.table -cne $undo.table -or (Digest $inputPath) -ne $sourceHash) {
        throw "$extension nested selection, adjacent text, table structure, Undo, or input hash differs: $($after.text)"
    }
    [ordered]@{ format = $extension; sourceSha256 = $sourceHash; savedSha256 = Digest $edited; undoSha256 = Digest $undone; path = $edited }
}
if ((Digest $fixture) -ne $fixtureHash) { throw 'Repository fixture changed.' }
[ordered]@{ basis = $revision; manifest = $trusted; results = @($results) } | ConvertTo-Json -Depth 5 |
    Tee-Object (Join-Path $scratch 'result.json')
