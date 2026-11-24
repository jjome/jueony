#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceScripts,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string]$TableFixture,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [switch]$CreateTableFixture,
    [switch]$ExpectPublicationRollback
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$tools = Join-Path $SourceScripts 'native-verification'
foreach ($helper in @(
    @{ path="$SourceScripts/test-native-editor-portable-install.ps1"; names=@('Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument','Assert-InstalledGui') },
    @{ path="$tools/Test-InstalledStoriesAndPicture.ps1"; names=@('End-Dialog') }
)) {
    $ast = [scriptblock]::Create((Get-Content -LiteralPath $helper.path -Raw)).Ast
    foreach ($name in $helper.names) {
        $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
        if (!$node) { throw "Missing installed test helper: $name" }
        . ([scriptblock]::Create($node.Extent.Text))
    }
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
Initialize-TestMenu
foreach ($file in 'Test-InstalledPdfReference.ps1','Test-InstalledStoriesAndPicture.ps1') {
    $source = Get-Content -LiteralPath (Join-Path $tools $file) -Raw
    Add-Type -TypeDefinition ([regex]::Match($source,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
}
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class RowBreakMenu {
    [DllImport("user32")] static extern IntPtr GetMenu(IntPtr owner);
    [DllImport("user32")] static extern IntPtr GetSubMenu(IntPtr menu, int position);
    [DllImport("user32")] static extern IntPtr SendMessageW(IntPtr owner, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32")] static extern uint GetMenuState(IntPtr menu, uint item, uint flags);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int left, top, right, bottom; }
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr owner, out Rect rect);
    [DllImport("user32")] public static extern bool PrintWindow(IntPtr owner, IntPtr dc, uint flags);
    public static int[] Size(IntPtr owner) {
        if (!GetWindowRect(owner, out Rect rect)) throw new InvalidOperationException("Window size is unavailable.");
        return new[] { rect.right - rect.left, rect.bottom - rect.top };
    }
    public static bool IsEnabled(IntPtr owner, uint id) {
        IntPtr edit = GetSubMenu(GetMenu(owner), 1);
        if (edit == IntPtr.Zero) throw new InvalidOperationException("Edit menu was unavailable.");
        SendMessageW(owner, 0x117, edit, (IntPtr)1);
        uint state = GetMenuState(edit, id, 0);
        if (state == uint.MaxValue) throw new InvalidOperationException("Edit command was unavailable.");
        return (state & 3) == 0;
    }
}
'@
$editorPath = (Resolve-Path (Join-Path $InstallDirectory 'jueony-editor-native.exe')).Path
$cli = (Resolve-Path (Join-Path $InstallDirectory 'jueony-doc.exe')).Path
if ((Get-FileHash $editorPath).Hash -ne $EditorSha256) { throw 'Install binary hash differs.' }
$scratch = (New-Item -ItemType Directory $ScratchDirectory).FullName
$fixture = Get-FileHash -LiteralPath $TableFixture
$local = Join-Path $scratch 'input.hwpx'
if ($CreateTableFixture) {
    $seed = Start-TestProcess $editorPath @() $scratch
    try {
        $owner = Wait-EditorWindow $seed 'Jueony'
        [JueonyPortableQa.Menu]::Invoke($owner,'표 만들기')
        $dialog = Wait-EditorWindow $seed '표 만들기'
        if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $owner -or
            ![JueonyPortableQa.Menu]::SetDialogText($dialog,580,'2') -or
            ![JueonyPortableQa.Menu]::SetDialogText($dialog,581,'2')) { throw 'Owned table creation controls are unavailable.' }
        End-Dialog $dialog 1
        Save-TestDocument $owner $seed $local
        $seed.Refresh()
        if (!$seed.CloseMainWindow() -or !$seed.WaitForExit(5000) -or $seed.ExitCode) { throw 'Seed editor did not close normally.' }
    } finally { Stop-TestProcess $seed; $seed.Dispose() }
    'Created and saved the synthetic 2×2 table through the regular editor.'
} else {
    [IO.File]::Copy($fixture.Path,$local)
}
$workspaces = (New-Item (Join-Path $profile 'Jueony/Workspaces') -ItemType Directory -Force).FullName
$macros = (New-Item (Join-Path $profile 'Jueony/MacroDefinitions') -ItemType Directory -Force).FullName
$workspace = Join-Path $workspaces 'workspaces.json'
$definitions = foreach ($id in 1,3) {
    $file = Join-Path $macros "macro-definitions-$id.json"
    ('{"schema":1,"workspace":ID,"definitions":[{"name":"합성 정의","needle_template":"원본","replacement_template":"변경"}]}').Replace('ID',"$id") |
        Set-Content -LiteralPath $file -Encoding utf8NoBOM
    $file
}
'{"schema":1,"state":{"revision":1,"next_id":5,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 A","active_thread":2,"threads":[{"id":2,"title":"A","messages":[]}]},{"id":3,"name":"합성 B","active_thread":4,"threads":[{"id":4,"title":"B","messages":[]}]}]}}' |
    Set-Content -LiteralPath $workspace -Encoding utf8NoBOM
$baseline = @(Get-FileHash -LiteralPath (@($workspace,$local) + @($definitions)))
$recording = Join-Path $macros 'macro-definitions-1.recordings.json'
$other = Join-Path $macros 'macro-definitions-3.recordings.json'
$saved = Join-Path $scratch 'approved.hwpx'
$editor = Start-TestProcess $editorPath @($local) $scratch
try {
    $window = Wait-EditorWindow $editor 'input.hwpx — Jueony'
    $cellCommand = [JueonyPortableQa.Menu]::CommandId($window,'병합 시작 셀 지정')
    foreach ($approve in $false,$true) {
        $point = $null
        foreach ($y in (75..175 | Where-Object { $_ % 3 -eq 0 })) {
            [PictureHit]::Select($window,145,$y)
            if ([RowBreakMenu]::IsEnabled($window,$cellCommand) -and [RowBreakMenu]::IsEnabled($window,1548)) { $point = $y; break }
        }
        if (!$point) { throw 'No cell text caret with a table pagination target at the synthetic cell positions.' }
        "Cell text caret and table pagination target confirmed at page (145,$point)."
        [JueonyPortableQa.Menu]::Invoke($window,'업무 반복 치환 정의')
        $library = Wait-EditorWindow $editor '저장된 반복 치환'
        if ([JueonyPortableQa.Menu]::Owner($library) -ne $window) { throw 'Macro library owner differs from the opened editor.' }
        if ([JueonyPortableQa.Menu]::DialogText($library,610) -cne '합성 A' -or
            [PdfReferenceList]::Count($library,611) -ne 1 -or
            [PdfReferenceList]::Entry($library,611,0) -cne '합성 정의') { throw 'Synthetic workspace or definition differs.' }
        [PdfReferenceList]::Select($library,611,$false)
        [JueonyPortableQa.Menu]::Command($library,639)
        $review = Wait-EditorWindow $editor '표 행 나눔 기록 확인'
        if ([JueonyPortableQa.Menu]::Owner($review) -ne $window) { throw 'Row-break confirmation owner differs from the opened editor.' }
        if ([JueonyPortableQa.Menu]::DialogText($review,108) -cne '나누지 않음' -or
            [JueonyPortableQa.Menu]::DialogText($review,109) -cne '행 단위로 나눔') {
            throw 'The owned review showed an unexpected before/after value.'
        }
        [JueonyPortableQa.Menu]::Command($review,$(if ($approve) { 1 } else { 2 }))
        $deadline = [DateTime]::UtcNow.AddSeconds(8)
        while ([PdfReferenceList]::IsWindow($review)) {
            if ([DateTime]::UtcNow -ge $deadline) { throw 'The owned review did not close.' }
            Start-Sleep -Milliseconds 100
        }
        "Owned review closed after $(if ($approve) { 'approval' } else { 'cancellation' })."
        if ($approve) {
            $deadline = [DateTime]::UtcNow.AddSeconds(8)
            while (!(Test-Path -LiteralPath $recording) -and [DateTime]::UtcNow -lt $deadline) {
                Start-Sleep -Milliseconds 100
            }
        }
        $published = Test-Path -LiteralPath $recording
        $expectRecording = $approve -and !$ExpectPublicationRollback
        if (($approve -and $ExpectPublicationRollback) -or $published -ne $expectRecording -or (Test-Path -LiteralPath $other)) {
            "Recording inventory: $((Get-ChildItem -LiteralPath $macros -File).Name -join ', ')."
            Add-Type -AssemblyName System.Drawing.Common
            $size = [RowBreakMenu]::Size($window)
            $bitmap = [Drawing.Bitmap]::new($size[0],$size[1])
            try {
                $graphics = [Drawing.Graphics]::FromImage($bitmap)
                try {
                    $dc = $graphics.GetHdc()
                    try { $captured = [RowBreakMenu]::PrintWindow($window,$dc,2) } finally { $graphics.ReleaseHdc($dc) }
                } finally { $graphics.Dispose() }
                if ($captured) { $bitmap.Save((Join-Path $scratch 'publication-status.png'),[Drawing.Imaging.ImageFormat]::Png) }
            } finally { $bitmap.Dispose() }
            if ($published -ne $expectRecording -or (Test-Path -LiteralPath $other)) {
                throw 'Recording publication disagreed with approval or workspace ownership.'
            }
            if ($ExpectPublicationRollback -and !(Test-Path -LiteralPath (Join-Path $macros 'macro-definitions-1.recordings.lock'))) {
                throw 'The active workspace recording lock was not reached.'
            }
        }
    }
    Save-TestDocument $window $editor $saved
    $editor.Refresh()
    if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode) { throw 'Editor did not close normally.' }
} finally { Stop-TestProcess $editor; $editor.Dispose() }
if (!$ExpectPublicationRollback) {
    $record = Get-Content -LiteralPath $recording -Raw | ConvertFrom-Json
    if ($record.schema -ne 9 -or $record.workspace -ne 1 -or
        @($record.definitions).Count -ne 1 -or $record.definitions[0].name -cne '합성 정의') {
        throw 'Unexpected recording schema, workspace, or name.'
    }
}
$archive = [IO.Compression.ZipFile]::OpenRead($saved)
try {
    $reader = [IO.StreamReader]::new($archive.GetEntry('Contents/section0.xml').Open())
    try { [xml]$section = $reader.ReadToEnd() } finally { $reader.Dispose() }
    $table = $section.SelectSingleNode("//*[local-name()='tbl']")
    $expected = if ($ExpectPublicationRollback) { 'NONE' } else { 'CELL' }
    if (!$table -or $table.GetAttribute('pageBreak') -ne $expected) { throw "Saved table did not have pageBreak=$expected." }
} finally { $archive.Dispose() }
Assert-InstalledGui @{EditorExecutable=$editorPath} $saved $scratch
$null = & $cli inspect $saved
if ($LASTEXITCODE -or (Compare-Object $baseline @(Get-FileHash -LiteralPath $baseline.Path) -Property Path,Hash) -or
    (Get-FileHash -LiteralPath $fixture.Path).Hash -ne $fixture.Hash) { throw 'CLI inspection or original preservation failed.' }
if ($ExpectPublicationRollback) {
    'PASS installed N038 publication rollback, HWPX save/reopen with original page-break mode, and source preservation.'
} else {
    Copy-Item -LiteralPath $recording -Destination (Join-Path $scratch 'workspace-1.recordings.json')
    'PASS installed N038 cancel and approval, workspace 1 publication, workspace 3 isolation, HWPX save/reopen and original preservation.'
}
