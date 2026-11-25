#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Kit,
    [Parameter(Mandatory)][string]$ScanPdf,
    [Parameter(Mandatory)][string]$ScratchDirectory
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$kitDirectory = (Resolve-Path -LiteralPath $Kit).Path
$run = Split-Path -Parent $kitDirectory
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$revision = '35d8c0c0268be05586946bdc22305e680172037d'
function Digest([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
$result = Get-Content (Join-Path $run 'kit-result.json') -Raw | ConvertFrom-Json
$packageResult = Get-Content (Join-Path $run 'package-result.json') -Raw | ConvertFrom-Json
$receipt = Get-Content (Join-Path $run 'build-receipt.json') -Raw | ConvertFrom-Json
$source = @(Get-Content (Join-Path $run 'source.log'))
if ($source[0] -cne $revision -or (Digest (Join-Path $run 'product.tar')) -ne $source[2] -or
    $receipt.sourceId -cne '2d33cc40da36477e' -or $receipt.patchCount -ne 256 -or
    @('check', 'build', 'package').Where({ (Get-Content (Join-Path $run "$_-exit.log") -Raw).Trim() -ne '0' }).Count) {
    throw 'Unexpected source or incomplete build provenance.'
}
$packageDirectory = Join-Path $kitDirectory 'package'
$manifestPath = Join-Path $packageDirectory 'package.json'
$manifestHash = Digest $manifestPath
if ($result.ManifestSha256 -ne $manifestHash -or $packageResult.ManifestSha256 -ne $manifestHash -or
    (Resolve-Path -LiteralPath $result.Directory).Path -ne $kitDirectory -or
    (Digest (Join-Path $run 'package/package.json')) -ne $manifestHash) { throw 'Unexpected kit manifest.' }
$manifest = Get-Content $manifestPath -Raw | ConvertFrom-Json
$hashes = [ordered]@{ 'package.json' = $manifestHash }
foreach ($name in 'jueony-editor-native.exe', 'jueony-doc.exe', 'jueony-workspace.exe') {
    $hashes[$name] = Digest (Join-Path $packageDirectory $name)
    $member = @($manifest.files | Where-Object path -CEQ $name)
    if ($member.Count -ne 1 -or $member[0].sha256 -ne $hashes[$name] -or
        (Digest (Join-Path $run "package/$name")) -ne $hashes[$name]) { throw "Unexpected kit executable $name" }
}
if ((Digest $ScanPdf) -ne '6a68830a17786502e4c6e9ca2d326462121b101d508abf539b457c854e04dcea') {
    throw 'Select the verified synthetic Korean OCR PDF.'
}

$qa = Join-Path $root 'scripts/test-native-editor-portable-install.ps1'
$nodes = [scriptblock]::Create((Get-Content -LiteralPath $qa -Raw)).Ast
foreach ($name in 'Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Assert-WindowTabCount') {
    $fn = $nodes.Find({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -ceq $name},$true)
    . ([scriptblock]::Create($fn.Extent.Text.Replace('new StringBuilder(512)', 'new StringBuilder(8192)')))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony'))) { throw 'An empty disposable Known Folder is required.' }
Initialize-TestMenu
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class G129OcrButton {
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll", EntryPoint="PostMessageW")]
    static extern bool PostMessage(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
    public static bool Click(IntPtr dialog, int id) {
        var button = GetDlgItem(dialog, id);
        return button != IntPtr.Zero && IsWindowEnabled(button) &&
            PostMessage(dialog, 0x111, (IntPtr)id, button);
    }
}
'@
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$install = & (Join-Path $kitDirectory 'Install-NativeEditorPortable.ps1') -PackageDirectory $packageDirectory `
    -ExpectedManifestSha256 $manifestHash -InstallRoot $scratch
foreach ($member in @($install.EditorExecutable, $install.CommandLineExecutable, $install.WorkspaceCommandLineExecutable)) {
    if ((Digest $member) -ne $hashes[(Split-Path -Leaf $member)]) { throw "Installed file differs: $member" }
}
$inputPdf = Join-Path $scratch 'scan.pdf'
[IO.File]::Copy((Resolve-Path -LiteralPath $ScanPdf).Path, $inputPdf)
$originalHash = Digest $inputPdf
$cancelled = Join-Path $scratch 'cancelled.hwpx'
$occupied = Join-Path $scratch 'occupied.hwpx'
$output = Join-Path $scratch 'ocr.hwpx'

function Wait-Until([scriptblock]$Condition, [string]$Failure) {
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    do {
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    throw $Failure
}

function Select-Path($Process, [string]$Title, [string]$Path) {
    $dialog = Wait-EditorWindow $Process $Title
    Wait-Until { [JueonyPortableQa.Menu]::SetFilename($dialog, $Path) } "Filename field unavailable in $Title"
    [JueonyPortableQa.Menu]::Command($dialog, 1)
}

function Open-Review($Process, [IntPtr]$Window, [string]$Target) {
    [JueonyPortableQa.Menu]::Command($Window, 1803)
    Select-Path $Process '가져올 PDF 선택' $inputPdf
    $language = Wait-EditorWindow $Process 'PDF OCR 쪽과 언어'
    if (![JueonyPortableQa.Menu]::SetDialogText($language, 610, '1 ko')) { throw 'Could not set the installed Korean OCR language.' }
    [JueonyPortableQa.Menu]::Command($language, 1)
    Select-Path $Process '새 HWPX 텍스트 사본 저장' $Target
    $review = Wait-EditorWindow $Process '스캔 PDF OCR 검토'
    if ([JueonyPortableQa.Menu]::Owner($review) -ne $Window) { throw 'Unexpected review owner HWND.' }
    Wait-Until { [JueonyPortableQa.Menu]::DialogText($review, 620).Contains('대한민국 한글 문서') } 'Korean OCR text did not appear.'
    $text = [JueonyPortableQa.Menu]::DialogText($review, 620)
    foreach ($entry in '쪽: 1', '언어: ko', '원본 SHA-256:', '검토 계획 SHA-256:', '이미지, 서식, 표, 링크, 주석은 보존되지 않습니다') {
        if (!$text.Contains($entry)) { throw "OCR review omitted $entry" }
    }
    Add-Content -LiteralPath (Join-Path $scratch 'review.log') -Value $text
    $review
}

function Close-Normally($Process) {
    if (!$Process.CloseMainWindow() -or !$Process.WaitForExit(10000) -or $Process.ExitCode -ne 0) {
        throw "Installed editor did not exit normally (PID $($Process.Id))."
    }
}

$process = Start-TestProcess $install.EditorExecutable @() $scratch
try {
    $window = Wait-EditorWindow $process 'Jueony'
    if (![JueonyPortableQa.Menu]::IsCommandEnabled($window, 1803)) { throw 'OCR menu 1803 unavailable.' }
    $tabs = [JueonyPortableQa.Menu]::TabCount($window)
    if ($tabs -lt 1) { throw 'No initial editor tab.' }
    $review = Open-Review $process $window $cancelled
    if (![G129OcrButton]::Click($review, 2)) { throw 'OCR Cancel button unavailable.' }
    Wait-Until { [JueonyPortableQa.Menu]::Popup($window) -eq [IntPtr]::Zero } 'OCR cancel did not close its review.'
    if (Test-Path -LiteralPath $cancelled) { throw 'Cancel wrote a file.' }
    Assert-WindowTabCount $window $tabs

    $review = Open-Review $process $window $occupied
    [IO.File]::WriteAllText($occupied, 'external target')
    $occupiedHash = Digest $occupied
    Wait-Until { [G129OcrButton]::Click($review, 1) } 'OCR approval button unavailable.'
    Wait-Until { [JueonyPortableQa.Menu]::Popup($window) -eq [IntPtr]::Zero } 'Occupied target review did not complete.'
    Assert-WindowTabCount $window $tabs
    if ((Digest $occupied) -ne $occupiedHash) { throw 'OCR overwrote the occupied target.' }

    $review = Open-Review $process $window $output
    Wait-Until { [G129OcrButton]::Click($review, 1) } 'OCR approval button unavailable.'
    $null = Wait-EditorWindow $process 'ocr.hwpx — Jueony'
    Assert-WindowTabCount $window ($tabs + 1)
    Close-Normally $process
} finally { Stop-TestProcess $process; $process.Dispose() }

$process = Start-TestProcess $install.EditorExecutable @($output) $scratch
try {
    $null = Wait-EditorWindow $process 'ocr.hwpx — Jueony'
    Close-Normally $process
} finally { Stop-TestProcess $process; $process.Dispose() }
$zip = [IO.Compression.ZipFile]::OpenRead($output)
try {
    $reader = [IO.StreamReader]::new($zip.GetEntry('Contents/section0.xml').Open())
    try { [xml]$section = $reader.ReadToEnd() } finally { $reader.Dispose() }
    if (!$section.DocumentElement.InnerText.Contains('대한민국 한글 문서')) { throw 'HWPX text differs from the acknowledged OCR review.' }
} finally { $zip.Dispose() }
if ((Digest $inputPdf) -ne $originalHash -or (Digest $ScanPdf) -ne $originalHash -or (Digest $occupied) -ne $occupiedHash) {
    throw 'Original or existing target changed.'
}
[ordered]@{ sourceCommit = $revision; engine = $receipt.sourceId; patchCount = $receipt.patchCount;
    kit = $kitDirectory; files = $hashes; sourceSha256 = $originalHash; existingTargetSha256 = $occupiedHash;
    approvedHwpxSha256 = (Digest $output); normalExitCodes = @(0, 0) } |
    ConvertTo-Json -Depth 5 | Tee-Object (Join-Path $scratch 'result.json')
