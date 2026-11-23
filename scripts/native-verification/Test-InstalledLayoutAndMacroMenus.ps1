#requires -Version 7.0
param([Parameter(Mandatory)][string]$BuildRun,[Parameter(Mandatory)][string]$ScratchDirectory)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$run = (Resolve-Path -LiteralPath $BuildRun).Path
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$receipt = Get-Content "$run/kit-result.json" -Raw | ConvertFrom-Json
function Import-ProbeFunctions([string]$Path,[string[]]$Names) {
    $ast = [scriptblock]::Create((Get-Content $Path -Raw)).Ast
    foreach ($name in $Names) {
        $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
        [scriptblock]::Create($node.Extent.Text)
    }
}
foreach ($fn in Import-ProbeFunctions "$root/scripts/test-native-editor-portable-install.ps1" @(
    'Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow'
)) { . $fn }
foreach ($fn in Import-ProbeFunctions "$PSScriptRoot/Test-InstalledStoriesAndPicture.ps1" @(
    'Use-Editor','Open-EditDialog','End-Dialog','Set-DialogValue','Save-TestCopy'
)) { . $fn }
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony'))) { throw 'An empty disposable Known Folder is required.' }
Initialize-TestMenu
foreach ($helper in 'Test-InstalledPdfReference.ps1','Test-InstalledStoriesAndPicture.ps1') {
    $source = Get-Content "$PSScriptRoot/$helper" -Raw
    $definition = [regex]::Match($source,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value
    Add-Type -TypeDefinition $definition
}
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$install = & "$run/kit/Install-NativeEditorPortable.ps1" -PackageDirectory "$run/kit/package" -ExpectedManifestSha256 $receipt.ManifestSha256 -InstallRoot $scratch
$layoutFixture = "$run/import-retry/docx.hwpx"
$cellFixture = "$root/apps/editor-native/tests/fixtures/narrow-table.hwpx"
$orig = Get-FileHash -LiteralPath $layoutFixture,$cellFixture
$layout = "$scratch/layout.hwpx"
$cell = "$scratch/cell.hwpx"
[IO.File]::Copy($layoutFixture,$layout)
[IO.File]::Copy($cellFixture,$cell)
function Read-ZipXml([string]$File,[string]$Entry) {
    $zip = [IO.Compression.ZipFile]::OpenRead($File)
    try {
        $reader = [IO.StreamReader]::new($zip.GetEntry($Entry).Open())
        try { [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $zip.Dispose() }
}
function Assert-ColumnCount([int]$Count) {
    $section = Read-ZipXml $layout 'Contents/section0.xml'
    $cols = @($section.SelectNodes("//*[local-name()='colPr']") | ForEach-Object { $_.GetAttribute('colCount') })
    if ($cols -notcontains [string]$Count) { throw "Expected stored column count $Count, observed $($cols -join ',')." }
}
Use-Editor $layout {
    param($editor,$window)
    [PictureHit]::Select($window,125,90)
    [JueonyPortableQa.Menu]::Invoke($window,'같은 너비 2단 (간격 12pt)')
    Save-TestCopy $window $layout
}
Assert-ColumnCount 2
Use-Editor $layout {
    param($editor,$window)
    [JueonyPortableQa.Menu]::Invoke($window,'1단으로 되돌리기')
    Save-TestCopy $window $layout
}
Assert-ColumnCount 1
'PASS installed two columns and one-column reset saved.'
$workspaces = (New-Item (Join-Path $profile 'Jueony/Workspaces') -ItemType Directory -Force).FullName
$macros = (New-Item (Join-Path $profile 'Jueony/MacroDefinitions') -ItemType Directory -Force).FullName
$workspaceSnapshot = Join-Path $workspaces 'workspaces.json'
$macroSnapshot = Join-Path $macros 'macro-definitions-1.json'
'{"schema":1,"state":{"revision":1,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 업무","active_thread":2,"threads":[{"id":2,"title":"합성","messages":[]}]}]}}' |
    Set-Content -LiteralPath $workspaceSnapshot -Encoding utf8NoBOM
'{"schema":1,"workspace":1,"definitions":[{"name":"합성 정의","needle_template":"ㄱ🙂 왼쪽","replacement_template":"합성 셀"}]}' |
    Set-Content -LiteralPath $macroSnapshot -Encoding utf8NoBOM
$seeds = Get-FileHash -LiteralPath $workspaceSnapshot,$macroSnapshot,$cell,$layout
function Test-MacroEntry($Editor,$Window,[int]$Button,[string]$Title) {
    [JueonyPortableQa.Menu]::Invoke($Window,'업무 반복 치환 정의')
    $library = Wait-EditorWindow $Editor '저장된 반복 치환'
    if ([PdfReferenceList]::Count($library,611) -ne 1) { throw 'Synthetic macro definition is missing.' }
    [PdfReferenceList]::Select($library,611,$false)
    [PdfReferenceList]::Click($library,$Button)
    $modal = Wait-EditorWindow $Editor $Title
    End-Dialog $modal 2
}
Use-Editor $cell {
    param($editor,$window)
    [PictureHit]::Select($window,145,105)
    Test-MacroEntry $editor $window 619 '본문 반복 치환'
}
'PASS installed cell macro opened its input dialog and was canceled.'
Use-Editor $layout {
    param($editor,$window)
    Test-MacroEntry $editor $window 620 '용지 설정'
}
'PASS installed section macro opened page setup and was canceled.'
if ((Compare-Object $orig (Get-FileHash -LiteralPath $orig.Path) -Property Path,Hash) -or
    (Compare-Object $seeds (Get-FileHash -LiteralPath $seeds.Path) -Property Path,Hash)) { throw 'An original or canceled macro fixture changed.' }
$null = & "$run/kit/Package-NativeEditor.ps1" -VerifyDirectory $install.Directory -ExpectedManifestSha256 $receipt.ManifestSha256
'PASS originals, cancellation fixtures, and installed package hashes preserved.'
