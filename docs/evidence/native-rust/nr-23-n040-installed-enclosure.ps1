#requires -Version 7.0
param([string]$SourceRoot, [string]$InstallDirectory, [string]$ScratchDirectory, [Parameter(Mandatory)][ValidatePattern("^[0-9a-fA-F]{64}$")][string]$ManifestSha256, [Parameter(Mandatory)][ValidatePattern("^[0-9a-fA-F]{64}$")][string]$GuiSha256, [Parameter(Mandatory)][ValidatePattern("^[0-9a-fA-F]{64}$")][string]$CliSha256)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$portable = "$SourceRoot/scripts/test-native-editor-portable-install.ps1"
$stories = "$SourceRoot/scripts/native-verification/Test-InstalledStoriesAndPicture.ps1"
$edits = "$SourceRoot/scripts/Verify-NativeInstalledEdits.ps1"
foreach ($item in @(
    @{file=$portable; names='Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument','Assert-WindowTabCount'},
    @{file=$stories; names=@('End-Dialog')},
    @{file=$edits; names='Use-Document','Get-InspectionCopy','Get-Section'}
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
$manifest = Join-Path $InstallDirectory 'package.json'
if ((Get-FileHash -LiteralPath $manifest).Hash -ne $ManifestSha256) {
    throw 'Installed manifest does not match.'
}
if ((Get-FileHash -LiteralPath $exe).Hash -ne $GuiSha256 -or (Get-FileHash -LiteralPath $cli).Hash -ne $CliSha256) {
    throw 'Installed binaries do not match the delivered fingerprints.'
}
$package = Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json
foreach ($path in @($exe,$cli)) {
    $entry = $package.files | Where-Object path -eq ([IO.Path]::GetFileName($path))
    if ((Get-FileHash -LiteralPath $path).Hash -ne $entry.sha256) { throw 'Installed binary hash differs.' }
    Write-Output "$path SHA-256 $($entry.sha256)"
}
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
Initialize-TestMenu
foreach ($file in "$SourceRoot/scripts/native-verification/Test-InstalledPdfReference.ps1",$stories,$edits) {
    $text = Get-Content -LiteralPath $file -Raw
    Add-Type -TypeDefinition ([regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
}
$area = (New-Item -ItemType Directory -Path (Join-Path $profile 'Jueony')).FullName
$workspaces = (New-Item (Join-Path $area 'Workspaces') -ItemType Directory).FullName
$macros = (New-Item (Join-Path $area 'MacroDefinitions') -ItemType Directory).FullName
'{"schema":1,"state":{"revision":1,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 업무","active_thread":2,"threads":[{"id":2,"title":"합성","messages":[]}]}]}}' |
    Set-Content "$workspaces/workspaces.json" -Encoding utf8NoBOM
function Send-FormDestination($Editor,[string]$Target) {
    $Target = [IO.Path]::GetFullPath($Target)
    $save = Wait-EditorWindow $Editor '새 파일로 저장'
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    while (![JueonyPortableQa.Menu]::SetFilename($save,$Target)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'Shell filename field unavailable.' }
        Start-Sleep -Milliseconds 100
    }
    [JueonyPortableQa.Menu]::Command($save,1)
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    while ([PdfReferenceList]::IsWindow($save)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw "Shell did not accept the destination '$Target' after IDOK." }
        Start-Sleep -Milliseconds 100
    }
}

function Open-LetterReview($Editor,[IntPtr]$Window,[string]$Enclosure) {
    [JueonyPortableQa.Menu]::Invoke($Window,'업무 반복 치환 정의')
    $library = Wait-EditorWindow $Editor '저장된 반복 치환'
    if ([JueonyPortableQa.Menu]::Owner($library) -ne $Window -or
        [JueonyPortableQa.Menu]::DialogText($library,610) -cne '합성 업무') { throw 'Wrong workspace or window.' }
    [PdfReferenceList]::Click($library,625)
    $dialog = Wait-EditorWindow $Editor '기본 초안 변수'
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Window) { throw 'Wrong draft dialog owner.' }
    $values = "title=안내`r`nrecipient=업무팀`r`nrequest=회신"
    $expected = '공문 · 제목: 안내 / 수신: 업무팀 / 요청: 회신'
    if ($Enclosure) {
        $values += "`r`nenclosure=$Enclosure"
        $expected += " / 붙임: $Enclosure"
    }
    if (![JueonyPortableQa.Menu]::SetDialogText($dialog,592,$values)) { throw 'Cannot set synthetic variables.' }
    End-Dialog $dialog 1
    $review = Wait-EditorWindow $Editor '업무 양식 사본 확인'
    $actual = [JueonyPortableQa.Menu]::DialogText($review,109).Replace("`r`n","`n")
    if ([JueonyPortableQa.Menu]::Owner($review) -ne $Window -or $actual -cne "연습용 기본 초안`n$expected") {
        throw "Wrong review text: [$actual]."
    }
    $review
}

$source = "$scratch/source.hwpx"
[IO.File]::Copy("$SourceRoot/apps/editor-native/tests/fixtures/narrow-table.hwpx",$source)
$occupied = "$scratch/occupied.hwpx"
[IO.File]::Copy($source,$occupied)
$sourceHash = (Get-FileHash -LiteralPath $source).Hash
$occupiedHash = (Get-FileHash -LiteralPath $occupied).Hash
$target = "$scratch/approved.hwpx"
$enclosure = '합성 붙임 📝 𐀀'
Use-Document $source {
    param($editor,$window)
    foreach ($title in '', $enclosure) {
        End-Dialog (Open-LetterReview $editor $window $title) 2
        if ((Test-Path -LiteralPath $target) -or [JueonyPortableQa.Menu]::Popup($window) -ne [IntPtr]::Zero) {
            throw 'Review cancellation created an output or opened the save dialog.'
        }
        Assert-WindowTabCount $window 1
        "PASS exact review and cancellation, enclosure [$title]."
    }
}
$occupiedFailure = $null
try {
    Use-Document $source {
        param($editor,$window)
        End-Dialog (Open-LetterReview $editor $window $enclosure) 1
        Send-FormDestination $editor $occupied
        Assert-WindowTabCount $window 1
    }
    'PASS existing output rejected.'
} catch { $occupiedFailure = $_; "BLOCKED existing output rejection: $_" }
if ((Get-FileHash -LiteralPath $occupied).Hash -ne $occupiedHash) { throw 'Existing output bytes changed.' }
Use-Document $source {
    param($editor,$window)
    End-Dialog (Open-LetterReview $editor $window $enclosure) 1
    Send-FormDestination $editor $target
    $null = Wait-EditorWindow $editor 'approved.hwpx — Jueony'
    Assert-WindowTabCount $window 2
}
$report = & $cli inspect $target | ConvertFrom-Json
if ($LASTEXITCODE -or $report.format -cne 'hwpx') { throw 'Reopened file is not HWPX.' }
$paragraphs = @((Get-Section $target).SelectNodes('//*[local-name()="p"]') | ForEach-Object { $_.InnerText })
if ($paragraphs.Count -ne 2 -or $paragraphs[0] -cne '연습용 기본 초안' -or
    $paragraphs[1] -cne "공문 · 제목: 안내 / 수신: 업무팀 / 요청: 회신 / 붙임: $enclosure") {
    throw 'Saved HWPX paragraphs differ from the approval review.'
}
$targetHash = (Get-FileHash -LiteralPath $target).Hash
Use-Document $target { param($editor,$window) Assert-WindowTabCount $window 1 }
if ((Get-FileHash -LiteralPath $target).Hash -ne $targetHash -or
    (Get-FileHash -LiteralPath $source).Hash -ne $sourceHash -or
    (Get-FileHash -LiteralPath $occupied).Hash -ne $occupiedHash) { throw 'Protected file bytes changed.' }
"PASS HWPX approval, new tab, separate process reopen. SHA-256 $targetHash"
if ($occupiedFailure) { throw $occupiedFailure }
