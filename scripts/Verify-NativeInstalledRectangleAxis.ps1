#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceRoot,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string]$DocumentCliSha256,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [switch]$Hwp
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$portable = "$SourceRoot/scripts/test-native-editor-portable-install.ps1"
$stories = "$SourceRoot/scripts/native-verification/Test-InstalledStoriesAndPicture.ps1"
$edits = "$PSScriptRoot/Verify-NativeInstalledEdits.ps1"
foreach ($item in @(
    @{file=$portable; names='Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument'},
    @{file=$stories; names=@('End-Dialog')},
    @{file=$edits; names='Use-Document','Get-InspectionCopy','Get-Section','Save-ProbeWindow'}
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
Initialize-TestMenu
Add-Type -AssemblyName System.Drawing
foreach ($file in "$SourceRoot/scripts/native-verification/Test-InstalledPdfReference.ps1",$stories,$edits) {
    $text = Get-Content -LiteralPath $file -Raw
    Add-Type -TypeDefinition ([regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
}
$source = Get-FileHash -LiteralPath "$SourceRoot/apps/editor-native/tests/fixtures/basic-rectangle.hwpx"
if ($source.Hash -ne '89F1F24160BA93F1590F3DFC8E2B8A2F1010F95653AD2154001FCCB76ADCD084') { throw 'Rectangle fixture differs.' }
$format = if ($Hwp) { 'hwp' } else { 'hwpx' }
$inputPath = Join-Path $scratch "input.$format"
if ($Hwp) {
    $null = & $cli convert $source.Path $inputPath
    if ($LASTEXITCODE -or !(Test-Path -LiteralPath $inputPath)) { throw 'Installed CLI could not create the HWP fixture.' }
} else { [IO.File]::Copy($source.Path,$inputPath) }
$inputHash = (Get-FileHash -LiteralPath $inputPath).Hash

function Get-Rectangle([string]$Path) {
    $doc = Get-Section $Path
    $rectangles = $doc.SelectNodes('//*[local-name()="rect"]')
    if ($rectangles.Count -ne 1) { throw 'Fixture must contain one direct rectangle.' }
    $shape = $rectangles[0]
    $size = $shape.SelectSingleNode('./*[local-name()="sz"]')
    $fixed = @($shape.ChildNodes | Where-Object LocalName -in 'pos','lineShape','fillBrush','orgSz' | ForEach-Object OuterXml)
    @{ width=[int]$size.width; height=[int]$size.height; fixed=$fixed -join ''; text=$doc.DocumentElement.InnerText }
}
function Open-Properties($Editor,[IntPtr]$Window,[string]$Expected) {
    [PictureHit]::Select($Window,208,264)
    [ProbeEditMenu]::PopupKey($Window,80)
    try { $dialog = Wait-EditorWindow $Editor '선택 사각형 정보' } catch {
        Save-ProbeWindow $Window "p-failure-$($Editor.Id).png"
        "Expected editable dimensions $Expected; original SHA-256 $((Get-FileHash -LiteralPath $inputPath).Hash)." | Write-Host
        throw
    }
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Window -or [JueonyPortableQa.Menu]::DialogText($dialog,610) -cne $Expected) {
        throw 'The P key did not open editable rectangle properties with the expected values.'
    }
    $dialog
}
$before = Get-Rectangle $inputPath
foreach ($axis in 'width','height') {
    $arranged = @{width=$before.width; height=$before.height}
    $arranged[$axis] += 300
    $original = "$($before.width), $($before.height)"
    $requested = "$($arranged.width), $($arranged.height)"
    $after = Join-Path $scratch "$axis-approved.$format"
    $undo = Join-Path $scratch "$axis-undo.$format"
    Use-Document $inputPath {
        param($editor,$window)
        foreach ($button in 2,1) {
            $dialog = Open-Properties $editor $window $original
            if (![JueonyPortableQa.Menu]::SetDialogText($dialog,610,$requested)) { throw 'Rectangle extent field was unavailable.' }
            End-Dialog $dialog $button
            "P drawer closed after $axis decision $button."
        }
        End-Dialog (Open-Properties $editor $window $requested) 2
        Save-TestDocument $window $editor $after
        [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
        Start-Sleep -Milliseconds 300
        Save-TestDocument $window $editor $undo
    }
    foreach ($copy in @(@{path=$after; size=$arranged; display=$requested},@{path=$undo; size=$before; display=$original})) {
        $actual = Get-Rectangle $copy.path
        if ($actual.width -ne $copy.size.width -or $actual.height -ne $copy.size.height -or
            $actual.fixed -cne $before.fixed -or $actual.text -cne $before.text) {
            throw 'Stored size, opposite axis, placement, paint or adjacent text differed.'
        }
        $hash = (Get-FileHash -LiteralPath $copy.path).Hash
        Use-Document $copy.path {
            param($editor,$window)
            End-Dialog (Open-Properties $editor $window $copy.display) 2
        }
        if ((Get-FileHash -LiteralPath $copy.path).Hash -ne $hash) { throw 'Reopen changed the saved copy.' }
        "PASS $format P-key reopened $([IO.Path]::GetFileName($copy.path)) SHA-256 $hash."
    }
}
if ((Get-FileHash -LiteralPath $source.Path).Hash -ne $source.Hash -or (Get-FileHash -LiteralPath $inputPath).Hash -ne $inputHash) {
    throw 'Protected input changed.'
}
'PASS both cancellation and one Undo per rectangle axis; original hashes preserved.'
