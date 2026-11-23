#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$BuildRun,
    [Parameter(Mandatory)][string]$ScratchDirectory
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$run = (Resolve-Path -LiteralPath $BuildRun).Path
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$kit = Join-Path $run 'kit'
$package = Join-Path $kit 'package'
$result = Get-Content (Join-Path $run 'package-result.json') -Raw | ConvertFrom-Json
$qa = Join-Path $root 'scripts/test-native-editor-portable-install.ps1'
$nodes = [scriptblock]::Create((Get-Content -LiteralPath $qa -Raw)).Ast
foreach ($name in 'Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument','Assert-WindowTabCount') {
    $fn = $nodes.Find({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -ceq $name},$true)
    . ([scriptblock]::Create($fn.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony'))) { throw 'An empty disposable Known Folder is required.' }
Initialize-TestMenu
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class SearchProbe {
    delegate bool Visit(IntPtr window, IntPtr context);
    [DllImport("user32")] static extern bool EnumWindows(Visit visit, IntPtr context);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32")] static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32")] public static extern bool IsWindow(IntPtr window);
    [DllImport("user32", EntryPoint = "SendMessageTimeoutW", ExactSpelling = true)]
    static extern IntPtr Send(IntPtr window, uint msg, UIntPtr param, IntPtr data, uint flags, uint ms, out UIntPtr result);
    public static IntPtr Find(uint pid, int control) {
        IntPtr dialog = IntPtr.Zero;
        EnumWindows((window, context) => {
            GetWindowThreadProcessId(window, out uint owner);
            if (owner != pid || GetDlgItem(window, control) == IntPtr.Zero) return true;
            dialog = window;
            return false;
        }, IntPtr.Zero);
        return dialog;
    }
    public static void Command(IntPtr dialog, uint id) {
        IntPtr control = GetDlgItem(dialog, (int)id);
        if (control == IntPtr.Zero || Send(dialog, 0x111, (UIntPtr)id, control, 2, 3000, out _) == IntPtr.Zero)
            throw new InvalidOperationException("Could not dispatch search dialog command " + id);
    }
    public static void NestedCells(IntPtr dialog) {
        IntPtr combo = GetDlgItem(dialog, 1901);
        if (combo == IntPtr.Zero ||
            Send(combo, 0x14e, (UIntPtr)2, IntPtr.Zero, 2, 1000, out _) == IntPtr.Zero ||
            Send(combo, 0x147, UIntPtr.Zero, IntPtr.Zero, 2, 1000, out UIntPtr choice) == IntPtr.Zero ||
            choice.ToUInt32() != 2)
            throw new InvalidOperationException("Could not select nested cell search.");
    }
}
'@
$scratch = (New-Item $ScratchDirectory -ItemType Directory).FullName
$install = & (Join-Path $kit 'Install-NativeEditorPortable.ps1') -PackageDirectory $package -ExpectedManifestSha256 $result.ManifestSha256 -InstallRoot $scratch
$original = @('section-default-tabs.hwpx','nested-cell-search.hwpx') | ForEach-Object {
    $source = Join-Path $root "apps/editor-native/tests/fixtures/$_"
    [IO.File]::Copy($source,(Join-Path $scratch $_))
    Get-FileHash -LiteralPath $source
}
$fixture = Join-Path $scratch 'section-default-tabs.hwpx'
$nested = Join-Path $scratch 'nested-cell-search.hwpx'
$copiesBefore = Get-FileHash -LiteralPath $fixture,$nested
function Use-Editor([string]$Document,[scriptblock]$Action) {
    $editor = Start-TestProcess $install.EditorExecutable @($Document) $scratch
    try {
        $title = "$([IO.Path]::GetFileName($Document)) — Jueony"
        $window = Wait-EditorWindow $editor $title
        & $Action $editor $window $title
        if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) {
            throw 'Installed editor did not close normally.'
        }
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
}
function Set-Field($Dialog,[int]$Id,[string]$Value) {
    if (![JueonyPortableQa.Menu]::SetDialogText($Dialog,$Id,$Value)) { throw "Could not fill control $Id." }
}
function End-Dialog([IntPtr]$Dialog,[uint32]$Command) {
    [JueonyPortableQa.Menu]::Command($Dialog,$Command)
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    while ([SearchProbe]::IsWindow($Dialog)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw "Dialog did not close after command $Command." }
        Start-Sleep -Milliseconds 100
    }
}
function Read-Sections([string]$File) {
    $zip = [IO.Compression.ZipFile]::OpenRead($File)
    try {
        foreach ($entry in $zip.Entries | Where-Object FullName -match '^Contents/section[0-9]+\.xml$') {
            $reader = [IO.StreamReader]::new($entry.Open())
            try { [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
        }
    } finally { $zip.Dispose() }
}
$tabSettings = '자동왼쪽:0; 자동오른쪽:1; 4500:오른쪽:2'
$tabOutput = Join-Path $scratch 'paragraph-tabs-saved.hwpx'
Use-Editor $fixture {
    param($editor,$window,$title)
    Assert-WindowTabCount $window 1
    [JueonyPortableQa.Menu]::Invoke($window,'새 문서 탭')
    Assert-WindowTabCount $window 2
    $null = Wait-EditorWindow $editor 'Jueony'
    [JueonyPortableQa.Menu]::Invoke($window,'문단 탭 위치')
    $dialog = Wait-EditorWindow $editor '문단 탭 위치'
    Set-Field $dialog 610 $tabSettings
    End-Dialog $dialog 1
    Save-TestDocument $window $editor $tabOutput
    [JueonyPortableQa.Menu]::Invoke($window,'현재 문서 탭 닫기')
    Assert-WindowTabCount $window 1
    $null = Wait-EditorWindow $editor $title
}
Use-Editor $tabOutput {
    param($editor,$window)
    [JueonyPortableQa.Menu]::Invoke($window,'문단 탭 위치')
    $dialog = Wait-EditorWindow $editor '문단 탭 위치'
    $readback = [JueonyPortableQa.Menu]::DialogText($dialog,610)
    End-Dialog $dialog 2
    if ($readback -cne $tabSettings) { throw "Unexpected saved tab settings: $readback" }
}
'PASS: new tab preserved original tab; paragraph tab settings saved and reopened.'
$searchOutput = Join-Path $scratch 'nested-search-saved.hwpx'
$marker = '검수표식'
Use-Editor $nested {
    param($editor,$window)
    [JueonyPortableQa.Menu]::Invoke($window,'본문 바꾸기')
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    do {
        $dialog = [SearchProbe]::Find($editor.Id,1901)
        if ($dialog -ne [IntPtr]::Zero) { break }
        if ([DateTime]::UtcNow -ge $deadline) { throw 'Scoped search dialog did not appear.' }
        Start-Sleep -Milliseconds 100
    } while ($true)
    [SearchProbe]::NestedCells($dialog)
    Set-Field $dialog 0x480 '한'
    Set-Field $dialog 0x481 $marker
    [SearchProbe]::Command($dialog,1)
    [SearchProbe]::Command($dialog,0x400)
    End-Dialog $dialog 2
    Save-TestDocument $window $editor $searchOutput
}
$sections = @(Read-Sections $searchOutput)
$matching = @(foreach ($section in $sections) {
    foreach ($node in $section.SelectNodes("//*[local-name()='t']")) {
        if ($node.InnerText.Contains($marker)) { $node }
    }
})
if ($matching.Count -ne 1 -or $matching[0].SelectNodes("ancestor::*[local-name()='tbl']").Count -lt 2) {
    throw 'Scoped search and replace did not publish one replacement within the nested table.'
}
'PASS: nested scope searched and replaced one match in a nested table.'
Use-Editor $fixture {
    param($editor,$window)
    [JueonyPortableQa.Menu]::Invoke($window,'OpenAI 요청')
    $inputDialog = Wait-EditorWindow $editor 'OpenAI 요청'
    Set-Field $inputDialog 100 'synthetic-offline'
    Set-Field $inputDialog 101 'synthetic-placeholder-never-sent'
    Set-Field $inputDialog 102 '합성 검수 요청'
    [JueonyPortableQa.Menu]::Command($inputDialog,1)
    $review = Wait-EditorWindow $editor 'OpenAI 외부 전송 확인'
    $prompt = [JueonyPortableQa.Menu]::DialogText($review,106)
    End-Dialog $review 2
    if (!$prompt.Contains('합성 검수 요청')) { throw 'The synthetic prompt is missing from the consent review.' }
}
if (Test-Path -LiteralPath (Join-Path $profile 'Jueony/ModelCredentials')) { throw 'Unexpected credential storage.' }
'PASS: synthetic AI input reached consent review and was canceled; no credential directory.'
if (Compare-Object $copiesBefore (Get-FileHash -LiteralPath $fixture,$nested) -Property Path,Hash) { throw 'Input copy changed.' }
if (Compare-Object $original (Get-FileHash -LiteralPath $original.Path) -Property Path,Hash) { throw 'Original fixture changed.' }
$null = & (Join-Path $kit 'Package-NativeEditor.ps1') -VerifyDirectory $package -ExpectedManifestSha256 $result.ManifestSha256
'PASS: original and copied fixtures and installed kit hashes preserved.'
