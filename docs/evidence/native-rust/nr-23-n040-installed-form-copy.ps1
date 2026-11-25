#requires -Version 7.0
param([string]$SourceRoot, [string]$InstallDirectory, [string]$ScratchDirectory)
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
if ((Get-FileHash -LiteralPath $manifest).Hash -ne '890674bc9734dac1fe51620e16d372d257e36db1027d5a22041d9ba0a4d8fbeb') {
    throw 'Installed manifest does not match.'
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
$unfilled = '시험용 합성 양식 SYN-N040-001 v1 / 상태: PLACEHOLDER'
$filled = '시험용 합성 양식 SYN-N040-001 v1 / 상태: 검토 완료'
$formName = 'SYN-N040-001 / v1 / 시험용 합성 양식'
$workspaces = (New-Item (Join-Path $area 'Workspaces') -ItemType Directory).FullName
$macros = (New-Item (Join-Path $area 'MacroDefinitions') -ItemType Directory).FullName
'{"schema":1,"state":{"revision":1,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 업무","active_thread":2,"threads":[{"id":2,"title":"합성","messages":[]}]}]}}' |
    Set-Content "$workspaces/workspaces.json" -Encoding utf8NoBOM
@{schema=1; workspace=1; definitions=@(@{name=$formName; needle_template=$unfilled;
    replacement_template='시험용 합성 양식 SYN-N040-001 v1 / 상태: ${term}'})} |
    ConvertTo-Json -Depth 5 -Compress | Set-Content "$macros/macro-definitions-1.json" -Encoding utf8NoBOM

$docx = "$scratch/synthetic-seed.docx"
$parts = @{
    '[Content_Types].xml' = '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>'
    '_rels/.rels' = '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>'
    'word/document.xml' = '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>' +
        [Security.SecurityElement]::Escape($unfilled) + '</w:t></w:r></w:p></w:body></w:document>'
}
$zip = [IO.Compression.ZipFile]::Open($docx,[IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($name in $parts.Keys) {
        $writer = [IO.StreamWriter]::new($zip.CreateEntry($name).Open(), [Text.UTF8Encoding]::new($false))
        try { $writer.Write($parts[$name]) } finally { $writer.Dispose() }
    }
} finally { $zip.Dispose() }
$seedHash = (Get-FileHash -LiteralPath $docx).Hash.ToLowerInvariant()
$null = & $cli import-docx --accept-text-loss $docx "$scratch/template.hwpx" $seedHash
if ($LASTEXITCODE) { throw 'Could not create the one-paragraph synthetic HWPX fixture.' }
$null = & $cli convert "$scratch/template.hwpx" "$scratch/template.hwp"
if ($LASTEXITCODE) { throw 'Could not create the same synthetic HWP fixture.' }

function Open-FormReview($Editor,[IntPtr]$Window) {
    [JueonyPortableQa.Menu]::Invoke($Window,'업무 반복 치환 정의')
    $library = Wait-EditorWindow $Editor '저장된 반복 치환'
    if ([JueonyPortableQa.Menu]::Owner($library) -ne $Window -or
        [JueonyPortableQa.Menu]::DialogText($library,610) -cne '합성 업무' -or
        [PdfReferenceList]::Count($library,611) -ne 1 -or
        [PdfReferenceList]::Entry($library,611,0) -cne $formName) { throw 'Synthetic form or workspace differs.' }
    [PdfReferenceList]::Select($library,611,$false)
    [PdfReferenceList]::Click($library,622)
    $variables = Wait-EditorWindow $Editor '본문 반복 치환'
    if ([JueonyPortableQa.Menu]::Owner($variables) -ne $Window -or
        [JueonyPortableQa.Menu]::DialogText($variables,590) -cne $unfilled -or
        ![JueonyPortableQa.Menu]::SetDialogText($variables,592,'term=검토 완료')) {
        throw 'The synthetic form variable input differs.'
    }
    End-Dialog $variables 1
    $review = Wait-EditorWindow $Editor '업무 양식 사본 확인'
    if ([JueonyPortableQa.Menu]::Owner($review) -ne $Window -or
        ![JueonyPortableQa.Menu]::DialogText($review,108).Contains($unfilled) -or
        ![JueonyPortableQa.Menu]::DialogText($review,109).Contains($filled)) {
        throw 'The review did not show the exact before and after text.'
    }
    return $review
}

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

$failures = [Collections.Generic.List[string]]::new()
foreach ($format in 'hwp','hwpx') {
    $source = "$scratch/template.$format"
    $target = "$scratch/approved.$format"
    $occupied = "$scratch/occupied.$format"
    [IO.File]::Copy($source,$occupied)
    $sourceHash = (Get-FileHash -LiteralPath $source).Hash
    $occupiedHash = (Get-FileHash -LiteralPath $occupied).Hash
    if (!(Get-Section $source).DocumentElement.InnerText.Contains($unfilled)) { throw 'Seed content differs.' }
    Use-Document $source {
        param($editor,$window)
        Assert-WindowTabCount $window 1
        End-Dialog (Open-FormReview $editor $window) 2
        if ((Test-Path -LiteralPath $target) -or [JueonyPortableQa.Menu]::Popup($window) -ne [IntPtr]::Zero) {
            throw 'Review cancellation opened a new destination or output.'
        }
        Assert-WindowTabCount $window 1
        "PASS $format term input and review cancellation."
        End-Dialog (Open-FormReview $editor $window) 1
        End-Dialog (Wait-EditorWindow $editor '새 파일로 저장') 2
        Assert-WindowTabCount $window 1
        if (Test-Path -LiteralPath $target) { throw 'Save destination cancellation created an output.' }
        "PASS $format explicit review approval and destination cancellation."
    }

    try {
        Use-Document $source {
            param($editor,$window)
            End-Dialog (Open-FormReview $editor $window) 1
            Send-FormDestination $editor $occupied
            Assert-WindowTabCount $window 1
        }
        "PASS $format existing destination rejected."
    } catch {
        $failures.Add("$format existing destination: $($_.Exception.Message)")
        Write-Output "BLOCKED $($failures[$failures.Count - 1])"
    }
    try {
        Use-Document $source {
            param($editor,$window)
            End-Dialog (Open-FormReview $editor $window) 1
            Send-FormDestination $editor $target
            $null = Wait-EditorWindow $editor "approved.$format — Jueony"
            Assert-WindowTabCount $window 2
            if (!(Test-Path -LiteralPath $target -PathType Leaf)) { throw 'The new output was not published.' }
            "PASS $format approved new file and separate tab."
        }
        $report = & $cli inspect $target | ConvertFrom-Json
        if ($LASTEXITCODE -or $report.format -cne $format) { throw 'Reopened output format differs.' }
        $reopened = (Get-Section $target).DocumentElement.InnerText
        if (!$reopened.Contains($filled) -or $reopened.Contains('PLACEHOLDER')) { throw 'Reopened form output differs.' }
        $targetHash = (Get-FileHash -LiteralPath $target).Hash
        Use-Document $target { param($editor,$window) Assert-WindowTabCount $window 1 }
        if ((Get-FileHash -LiteralPath $target).Hash -ne $targetHash) { throw 'Reopen changed the copy.' }
        "PASS $format separate-process reopen SHA-256 $targetHash."
    } catch {
        $failures.Add("$format new destination: $($_.Exception.Message)")
        Write-Output "BLOCKED $($failures[$failures.Count - 1])"
    }
    if ((Get-FileHash -LiteralPath $source).Hash -ne $sourceHash -or
        (Get-FileHash -LiteralPath $occupied).Hash -ne $occupiedHash) { throw 'Protected file bytes changed.' }
    "PASS $format source and existing target SHA-256 $sourceHash preserved."
}
if ($failures.Count) { throw ($failures -join [Environment]::NewLine) }