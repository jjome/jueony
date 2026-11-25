#requires -Version 7.0
param([string]$SourceRoot, [string]$InstallDirectory, [string]$FixtureDirectory, [string]$ScratchDirectory)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$portable = "$SourceRoot/scripts/test-native-editor-portable-install.ps1"
$stories = "$SourceRoot/scripts/native-verification/Test-InstalledStoriesAndPicture.ps1"
$edits = "$SourceRoot/scripts/Verify-NativeInstalledEdits.ps1"
foreach ($item in @(
    @{file=$portable; names='Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument'},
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
if ((Get-FileHash -LiteralPath $manifest).Hash -ne '7d2f0e5cc6a2d8d0025a79f9e06119efc00c5be5d41adf9d686180cf9de8843e') {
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
foreach ($file in "$SourceRoot/scripts/native-verification/Test-InstalledPdfReference.ps1",$stories) {
    $text = Get-Content -LiteralPath $file -Raw
    Add-Type -TypeDefinition ([regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
}
if ((Get-FileHash -LiteralPath $exe).Hash -ne 'd6072e4cc1be0478dba7b89b29c9b239ec6dec2deba937665462d73279b452bb') {
    throw 'GUI hash differs from the specified artifact.'
}
$setup = (New-Item -ItemType Directory -Path (Join-Path $profile 'Jueony/Workspaces') -Force).FullName
$snapshot = Join-Path $setup 'workspaces.json'
'{"schema":1,"state":{"revision":1,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 동의 취소","active_thread":2,"threads":[{"id":2,"title":"합성","messages":[],"model_settings":{"version":1,"workspace":1,"thread":2,"provider":"open_ai","model":"gpt-4.1-mini"}}]}]}}' |
    Set-Content -LiteralPath $snapshot -Encoding utf8NoBOM
$workspaceHash = (Get-FileHash -LiteralPath $snapshot).Hash
$credentialFolder = Join-Path $profile 'Jueony/ModelCredentials'
$failures = [Collections.Generic.List[string]]::new()
foreach ($entry in @(
    @{ id=1661; menu='OpenAI 제목행 반복 변경 제안…'; prompt='로컬에서 확인한 제목행 반복 변경을 제안하세요.' },
    @{ id=1662; menu='OpenAI 문단 번호 모양 복제 제안…'; prompt='로컬 슬롯의 문단 번호 모양 복제를 제안하세요.' }
)) {
    foreach ($format in 'hwp','hwpx') {
        $source = Join-Path $FixtureDirectory "$($entry.id).$format"
        $path = Join-Path $scratch "$($entry.id).$format"
        [IO.File]::Copy($source,$path)
        $sourceHash = (Get-FileHash -LiteralPath $source).Hash
        try {
            Use-Document $path {
                param($editor,$window)
                if ([JueonyPortableQa.Menu]::CommandId($window,$entry.menu) -ne $entry.id) {
                    throw 'Actual installed menu ID differs.'
                }
                if ($entry.id -eq 1661) {
                    $point = (Get-Content -LiteralPath (Join-Path $FixtureDirectory "1661-$format-point.txt") -Raw).Trim().Split(',')
                    $culture = [Globalization.CultureInfo]::InvariantCulture
                    [PictureHit]::Select($window,[double]::Parse($point[0],$culture),[double]::Parse($point[1],$culture))
                }
                [JueonyPortableQa.Menu]::Invoke($window,$entry.menu)
                if ($entry.id -eq 1662) {
                    $local = Wait-EditorWindow $editor 'AI 문단 번호 모양 복제'
                    $number = (Get-Content -LiteralPath (Join-Path $FixtureDirectory '1662-input.txt') -Raw).Trim()
                    if ([JueonyPortableQa.Menu]::Owner($local) -ne $window -or
                        ![JueonyPortableQa.Menu]::SetDialogText($local,610,$number)) { throw 'Local numbering selection unavailable.' }
                    End-Dialog $local 1
                }
                $input = Wait-EditorWindow $editor 'OpenAI 요청'
                if ([JueonyPortableQa.Menu]::Owner($input) -ne $window -or
                    [JueonyPortableQa.Menu]::DialogText($input,100) -cne 'gpt-4.1-mini' -or
                    [JueonyPortableQa.Menu]::DialogText($input,102) -cne $entry.prompt -or
                    ![JueonyPortableQa.Menu]::SetDialogText($input,101,'synthetic-placeholder-never-sent')) {
                    throw 'Expected owned request form and fixed prompt are unavailable.'
                }
                End-Dialog $input 1
                $review = Wait-EditorWindow $editor 'OpenAI 외부 전송 확인'
                $actualOwner = [JueonyPortableQa.Menu]::Owner($review)
                $actualPrompt = [JueonyPortableQa.Menu]::DialogText($review,106)
                End-Dialog $review 2
                if ($actualOwner -ne $window -or $actualPrompt -cne $entry.prompt) {
                    throw 'Unexpected consent owner or payload.'
                }
            }
            "PASS $($entry.id) $format installed consent canceled and editor exited normally."
        } catch {
            $failures.Add("$($entry.id) ${format}: $($_.Exception.Message)")
            Write-Output "BLOCKED $($failures[$failures.Count - 1])"
        }
        if ((Get-FileHash -LiteralPath $source).Hash -ne $sourceHash -or
            (Get-FileHash -LiteralPath $path).Hash -ne $sourceHash -or
            (Get-FileHash -LiteralPath $snapshot).Hash -ne $workspaceHash -or
            (Test-Path -LiteralPath $credentialFolder)) { throw 'Fixture, work copy, workspace, or credential state changed.' }
        "PASS $($entry.id) $format source/copy $sourceHash and workspace unchanged; no credential directory."
    }
}
if ($failures.Count) { throw ($failures -join [Environment]::NewLine) }
