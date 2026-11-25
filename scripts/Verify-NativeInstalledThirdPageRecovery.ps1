#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceRoot,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string]$DocumentCliSha256,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [switch]$Hwp,
    [switch]$InspectPublicationBoundary
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$portable = "$SourceRoot/scripts/test-native-editor-portable-install.ps1"
$stories = "$SourceRoot/scripts/native-verification/Test-InstalledStoriesAndPicture.ps1"
$edits = "$PSScriptRoot/Verify-NativeInstalledEdits.ps1"
foreach ($item in @(
    @{file=$portable; names='Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument'},
    @{file=$stories; names='End-Dialog'},
    @{file=$edits; names='Use-Document','Get-InspectionCopy','Get-Section','Save-ProbeWindow','Select-BodyText'}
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
$workspace = Join-Path (New-Item -ItemType Directory (Join-Path $profile 'Jueony/Workspaces') -Force).FullName 'workspaces.json'
'{"schema":1,"state":{"revision":1,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 복구 업무","active_thread":2,"threads":[{"id":2,"title":"합성 채팅","messages":[]}]}]}}' |
    Set-Content -LiteralPath $workspace -Encoding utf8NoBOM
$workspaceHash = (Get-FileHash -LiteralPath $workspace).Hash
$recovery = Join-Path $profile 'Jueony/NativeRecovery/workspace-1'
[IO.Directory]::CreateDirectory($recovery) | Out-Null
Initialize-TestMenu
foreach ($file in "$SourceRoot/scripts/native-verification/Test-InstalledPdfReference.ps1",$stories,$edits,
    "$PSScriptRoot/Verify-NativeInstalledLocalMenuEntry.ps1") {
    $text = Get-Content -LiteralPath $file -Raw
    Add-Type -TypeDefinition ([regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
}
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class StorySelection {
    [DllImport("user32")] static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32")] static extern IntPtr SendMessageTimeoutW(IntPtr window,uint message,IntPtr w,IntPtr l,uint flags,uint timeout,out IntPtr result);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool MoveFileEx(string source,string target,uint flags);
    public static int Publish(string source,string target) => MoveFileEx(source,target,0) ? 0 : Marshal.GetLastWin32Error();
    public static int EditMessage(IntPtr dialog,uint message,int start,int end) {
        var edit = GetDlgItem(dialog,610);
        if (edit == IntPtr.Zero || SendMessageTimeoutW(edit,message,(IntPtr)start,(IntPtr)end,2,1500,out var result) == IntPtr.Zero)
            throw new InvalidOperationException("Could not communicate with the owned story edit.");
        return result.ToInt32();
    }
}
'@
$source = Get-FileHash -LiteralPath "$SourceRoot/apps/editor-native/tests/fixtures/object-stories.hwpx"
$xmlSeed = Join-Path $scratch 'three-pages.hwpx'
[IO.File]::Copy($source.Path,$xmlSeed)
$section = Get-Section $xmlSeed
$first = $section.DocumentElement.FirstChild
$shape = $first.SelectSingleNode('.//*[local-name()="rect"]')
$plain = $section.DocumentElement.LastChild.CloneNode($true)
$middle = $plain.CloneNode($true)
$middle.SetAttribute('id','100')
$middle.SetAttribute('pageBreak','1')
$middle.SelectSingleNode('.//*[local-name()="t"]').InnerText = '합성 둘째 쪽'
$last = $plain.CloneNode($true)
$last.SetAttribute('id','101')
$last.SetAttribute('pageBreak','1')
$textNode = $last.SelectSingleNode('.//*[local-name()="t"]')
$textNode.InnerText = '합성 셋째 쪽'
$copyShape = $shape.CloneNode($true)
$copyShape.SetAttribute('id','2112105173')
$copyShape.SetAttribute('instid','1038363350')
$null = $textNode.ParentNode.InsertBefore($copyShape,$textNode)
$null = $section.DocumentElement.AppendChild($middle)
$null = $section.DocumentElement.AppendChild($last)
if ($Hwp) {
    $textNode.InnerText = ''
    $trailing = $plain.CloneNode($true)
    $trailing.SetAttribute('id','102')
    $trailing.SelectSingleNode('.//*[local-name()="t"]').InnerText = '합성 셋째 쪽'
    $null = $section.DocumentElement.AppendChild($trailing)
}
$zip = [IO.Compression.ZipFile]::Open($xmlSeed,[IO.Compression.ZipArchiveMode]::Update)
try {
    $zip.GetEntry('Contents/section0.xml').Delete()
    $stream = $zip.CreateEntry('Contents/section0.xml').Open()
    try { $section.Save($stream) } finally { $stream.Dispose() }
} finally { $zip.Dispose() }
$document = $xmlSeed
$format = if ($Hwp) { 'hwp' } else { 'hwpx' }
if ($Hwp) {
    $document = Join-Path $scratch 'three-pages.hwp'
    $null = & $cli convert $xmlSeed $document
    if ($LASTEXITCODE -or !(Test-Path -LiteralPath $document)) { throw 'Installed CLI could not create the synthetic HWP input.' }
}
$report = & $cli inspect $document | ConvertFrom-Json
if ($LASTEXITCODE -or $report.format -cne $format -or $report.page_count -ne 3) { throw 'Synthetic input does not have three pages of the requested format.' }
$inputHash = (Get-FileHash -LiteralPath $document).Hash
function Test-Publication([string]$Directory) {
    if (!(Test-Path -LiteralPath $Directory -PathType Container)) { return 'directory absent' }
    $name = [guid]::NewGuid().ToString('N')
    $stage = Join-Path $Directory "$name.tmp"
    $target = Join-Path $Directory "$name.control"
    [IO.File]::WriteAllText($stage,'synthetic atomic publication control')
    try {
        $hash = (Get-FileHash -LiteralPath $stage).Hash
        if ($InspectPublicationBoundary) {
            $existingTarget = [IO.File]::Exists($target)
            $exclusive = [IO.File]::Open($stage,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
            $exclusive.Dispose()
            "fresh GUID target pre-existed=$existingTarget; exclusive stage open succeeded and closed."
        }
        $code = [StorySelection]::Publish($stage,$target)
        if (!$code -and (Get-FileHash -LiteralPath $target).Hash -ne $hash) { throw 'Atomic control bytes differed.' }
        "Win32 $code; source-present=$([IO.File]::Exists($stage)); target-present=$([IO.File]::Exists($target))"
    } finally {
        [IO.File]::Delete($stage)
        [IO.File]::Delete($target)
    }
}
function Describe-Directory([string]$Directory) {
    $item = Get-Item -LiteralPath $Directory -Force
    $drive = [IO.DriveInfo]::new([IO.Path]::GetPathRoot($item.FullName))
    "Filesystem=$($drive.DriveFormat); attributes=$($item.Attributes)."
    try {
        $acl = Get-Acl -LiteralPath $item.FullName -ErrorAction Stop
        $rules = @($acl.Access | Group-Object AccessControlType,IsInherited | ForEach-Object { "$($_.Name):$($_.Count)" })
        "ACL access rules (type/inherited/count): $($rules -join '; '); inheritance protected=$($acl.AreAccessRulesProtected)."
    } catch {
        "ACL read failed: $($_.Exception.GetType().Name): $($_.Exception.Message -replace [regex]::Escape($item.FullName),'<probe-directory>')."
    }
}
function Assert-RecoveryInputs {
    if ((Get-FileHash -LiteralPath $document).Hash -ne $inputHash -or (Get-FileHash -LiteralPath $source.Path).Hash -ne $source.Hash -or
        (Get-FileHash -LiteralPath $workspace).Hash -ne $workspaceHash) { throw 'A protected original or synthetic workspace changed.' }
    "PASS preserved synthetic input $format SHA-256 $inputHash, archived fixture, and workspace."
}

function Open-Story($Editor,[IntPtr]$Window) {
    [JueonyPortableQa.Menu]::Invoke($Window,'글상자 마지막 문단 편집')
    $dialog = Wait-EditorWindow $Editor '글상자 마지막 문단 편집'
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Window) { throw 'Wrong story editor owner.' }
    $dialog
}
$editedText = '새😀글'
$writer = Start-TestProcess $exe @($document) $scratch
$published = $false
try {
    $writerPid = $writer.Id
    $window = Wait-EditorWindow $writer "three-pages.$format — Jueony"
    if ($Hwp) {
        Select-BodyText $writer $window '합성 셋째 쪽'
        [ProbeEditMenu]::Key($window,39)
        [ProbeEditMenu]::Text($window,' 미저장 본문')
        [JueonyPortableQa.Menu]::Invoke($window,'이전 쪽')
        Start-Sleep -Milliseconds 250
        [JueonyPortableQa.Menu]::Invoke($window,'이전 쪽')
        Start-Sleep -Milliseconds 250
    }
    foreach ($page in 2,3) {
        [JueonyPortableQa.Menu]::Invoke($window,'다음 쪽')
        Start-Sleep -Milliseconds 250
    }
    Save-ProbeWindow $window 'third-before.png'
    [PictureHit]::Select($window,150,145)
    $story = Open-Story $writer $window
    if (![JueonyPortableQa.Menu]::SetDialogText($story,610,$editedText)) { throw 'Could not set the synthetic story text.' }
    $null = [StorySelection]::EditMessage($story,0x00b1,0,3)
    End-Dialog $story 1
    Start-Sleep -Milliseconds 250
    Save-ProbeWindow $window 'third-after-edit.png'
    $deadline = [DateTime]::UtcNow.AddSeconds(24)
    do {
        $companion = Get-ChildItem -LiteralPath $recovery -File -Filter '*.selection-v4' -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($companion) { break }
        if ($writer.HasExited) { throw 'Writer exited before auto recovery.' }
        if ([DateTime]::UtcNow -ge $deadline) {
            Save-ProbeWindow $window 'timer-timeout.png'
            $files = @(Get-ChildItem -LiteralPath (Join-Path $profile 'Jueony/NativeRecovery') -Recurse -File -ErrorAction SilentlyContinue |
                Select-Object -ExpandProperty Name)
            'Atomic publish control in test recovery folder:'
            if ($InspectPublicationBoundary) { Describe-Directory $recovery }
            Test-Publication $recovery
            'Atomic publish control in worktree scratch:'
            if ($InspectPublicationBoundary) { Describe-Directory $scratch }
            Test-Publication $scratch
            Assert-RecoveryInputs
            "FAIL product timer did not publish the companion within 24 seconds. Profile files: $($files -join ', ')."
            break
        }
        Start-Sleep -Milliseconds 250
    } while ($true)
    if ($companion) {
        $draft = [IO.Path]::ChangeExtension($companion.FullName,'snapshot')
        if (!(Test-Path -LiteralPath $draft)) { throw 'Primary recovery snapshot is missing.' }
        foreach ($file in $draft,$companion.FullName) {
            [IO.File]::Copy($file,(Join-Path $scratch ([IO.Path]::GetFileName($file))))
            "PASS product timer published $([IO.Path]::GetExtension($file)) SHA-256 $((Get-FileHash -LiteralPath $file).Hash)."
        }
        $published = $true
    }
    $writer.Kill()
    if (!$writer.WaitForExit(5000) -or !$writer.ExitCode) { throw 'Test-owned writer did not terminate abnormally.' }
    "PASS test-owned writer PID $writerPid forcibly terminated with $($writer.ExitCode)."
} finally { Stop-TestProcess $writer; $writer.Dispose() }

$restored = Join-Path $scratch "recovered.$format"
$reader = Start-TestProcess $exe @() $scratch
try {
    if ($reader.Id -eq $writerPid) { throw 'Recovery did not start a distinct process.' }
    if (!$published -and !$files.Count) {
        $owner = Wait-EditorWindow $reader 'Jueony'
        if ([JueonyPortableQa.Menu]::FindWindow($reader.Id,'Jueony 자동 복구') -ne [IntPtr]::Zero) {
            throw 'A recovery prompt appeared despite no recovery files in the disposable profile.'
        }
        [JueonyPortableQa.Menu]::Invoke($owner,'창 닫기')
        if (!$reader.WaitForExit(5000) -or $reader.ExitCode) { throw 'Control restart did not close normally.' }
        "PASS distinct reader PID $($reader.Id) started and closed without a recovery offer."
        Assert-RecoveryInputs
        throw 'Third-page selection recovery is blocked before restart by failed product timer publication.'
    }
    $prompt = Wait-EditorWindow $reader 'Jueony 자동 복구'
    $owner = [JueonyPortableQa.Menu]::Owner($prompt)
    if ($owner -eq [IntPtr]::Zero) { throw 'Recovery prompt has no owner.' }
    End-Dialog $prompt 6
    Start-Sleep -Milliseconds 250
    Save-ProbeWindow $owner 'third-restored.png'
    $story = Open-Story $reader $owner
    $range = [StorySelection]::EditMessage($story,0x00b0,0,0)
    if ([JueonyPortableQa.Menu]::DialogText($story,610) -cne $editedText -or $range -ne (3 -shl 16)) {
        throw "Restored story text or UTF-16 selection differs (packed range: $range)."
    }
    End-Dialog $story 2
    Save-TestDocument $owner $reader $restored
    $reader.Refresh()
    if (!$reader.CloseMainWindow() -or !$reader.WaitForExit(5000) -or $reader.ExitCode) { throw 'Restored editor did not close normally.' }
    "PASS distinct reader PID $($reader.Id) restored the edited story and UTF-16 selection 0..3 without another page or object selection."
} finally { Stop-TestProcess $reader; $reader.Dispose() }
$result = & $cli inspect $restored | ConvertFrom-Json
if ($LASTEXITCODE -or $result.format -cne $format -or $result.page_count -ne 3) { throw 'Restored Save As did not preserve three pages and the format.' }
$hash = (Get-FileHash -LiteralPath $restored).Hash
Use-Document $restored {}
if ((Get-FileHash -LiteralPath $restored).Hash -ne $hash) { throw 'Reopened copy changed.' }
Assert-RecoveryInputs
"PASS recovered $format saved and reopened SHA-256 $hash with all input hashes unchanged."
