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
foreach ($name in 'MacroDefinitions','Workspaces') {
    Copy-Item -LiteralPath (Join-Path $FixtureDirectory $name) -Destination $area -Recurse
}
$records = Join-Path $area 'MacroDefinitions/macro-definitions-1.recordings.json'
$recordHash = (Get-FileHash -LiteralPath $records).Hash
"Seeded preexisting recordings SHA-256 $recordHash"

function Get-Rectangle([string]$Path) {
    $xml = Get-Section $Path
    $rectangles = $xml.SelectNodes('//*[local-name()="rect"]')
    if ($rectangles.Count -ne 1) { throw 'Expected one direct Rectangle.' }
    $shape = $rectangles[0]
    $size = $shape.SelectSingleNode('./*[local-name()="sz"]')
    $fixed = @($shape.ChildNodes | Where-Object LocalName -in 'pos','lineShape','fillBrush','orgSz' | ForEach-Object OuterXml)
    @{ width=[int]$size.width; height=[int]$size.height; fixed=$fixed -join ''; text=$xml.DocumentElement.InnerText }
}
function Select-Rectangle($Editor,[IntPtr]$Window,[string]$Expected) {
    [PictureHit]::Select($Window,208,264)
    [ProbeEditMenu]::PopupKey($Window,80)
    $dialog = Wait-EditorWindow $Editor '선택 사각형 정보'
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Window -or [JueonyPortableQa.Menu]::DialogText($dialog,610) -cne $Expected) {
        throw 'The selected Rectangle had unexpected dimensions.'
    }
    End-Dialog $dialog 2
}
foreach ($format in 'hwp','hwpx') {
    $row = if ($format -eq 'hwp') { 0 } else { 1 }
    $inputPath = Join-Path $scratch "source.$format"
    [IO.File]::Copy((Join-Path $FixtureDirectory "source.$format"),$inputPath)
    $inputHash = (Get-FileHash -LiteralPath $inputPath).Hash
    $before = Get-Rectangle $inputPath
    $expected = @{width=$before.width; height=$before.height}
    $axis = if ($format -eq 'hwp') { 'width' } else { 'height' }
    $label = if ($format -eq 'hwp') { '너비' } else { '높이' }
    $expected[$axis] += 300
    $saved = Join-Path $scratch "replayed.$format"
    $restored = Join-Path $scratch "undone.$format"
    Use-Document $inputPath {
        param($editor,$window)
        foreach ($answer in 2,1) {
            Select-Rectangle $editor $window "$($before.width), $($before.height)"
            [JueonyPortableQa.Menu]::Invoke($window,'업무 반복 치환 정의')
            $library = Wait-EditorWindow $editor '저장된 반복 치환'
            if ([JueonyPortableQa.Menu]::Owner($library) -ne $window -or
                [JueonyPortableQa.Menu]::DialogText($library,610) -cne '합성 사각형 업무' -or
                [PdfReferenceList]::Entry($library,611,$row) -cne "fixture-$format") { throw 'Workspace or existing definition differs.' }
            [PdfReferenceList]::Select($library,611,$false,$row)
            [JueonyPortableQa.Menu]::Command($library,652)
            $review = Wait-EditorWindow $editor '사각형 한 축 변경 확인'
            if ([JueonyPortableQa.Menu]::Owner($review) -ne $window -or
                ![JueonyPortableQa.Menu]::DialogText($review,108).Contains("$label $($before[$axis]) HWPUNIT") -or
                ![JueonyPortableQa.Menu]::DialogText($review,109).Contains("$label $($expected[$axis]) HWPUNIT")) {
                throw 'Unexpected rectangle replay review.'
            }
            End-Dialog $review $answer
            "PASS $format existing-record review decision $answer."
        }
        Select-Rectangle $editor $window "$($expected.width), $($expected.height)"
        Save-TestDocument $window $editor $saved
        [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
        Start-Sleep -Milliseconds 300
        Select-Rectangle $editor $window "$($before.width), $($before.height)"
        [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
        Select-Rectangle $editor $window "$($before.width), $($before.height)"
        [JueonyPortableQa.Menu]::Invoke($window,'다시 실행')
        Select-Rectangle $editor $window "$($expected.width), $($expected.height)"
        [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
        Select-Rectangle $editor $window "$($before.width), $($before.height)"
        Save-TestDocument $window $editor $restored
    }
    foreach ($copy in @(@{path=$saved;size=$expected},@{path=$restored;size=$before})) {
        $actual = Get-Rectangle $copy.path
        if ($actual.width -ne $copy.size.width -or $actual.height -ne $copy.size.height -or
            $actual.fixed -cne $before.fixed -or $actual.text -cne $before.text) {
            throw 'Stored rectangle, opposite axis, location, paint, or text differed.'
        }
        $hash = (Get-FileHash -LiteralPath $copy.path).Hash
        Use-Document $copy.path {
            param($editor,$window)
            Select-Rectangle $editor $window "$($copy.size.width), $($copy.size.height)"
        }
        if ((Get-FileHash -LiteralPath $copy.path).Hash -ne $hash) { throw 'Reopen changed the saved copy.' }
        "PASS $format reopened $($copy.path) SHA-256 $hash."
    }
    if ((Get-FileHash -LiteralPath $inputPath).Hash -ne $inputHash -or (Get-FileHash -LiteralPath $records).Hash -ne $recordHash) {
        throw 'Original document or existing recording changed.'
    }
}
