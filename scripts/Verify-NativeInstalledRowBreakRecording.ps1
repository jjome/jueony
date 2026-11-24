#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceScripts,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string]$TableFixture,
    [Parameter(Mandatory)][string]$ScratchDirectory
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
$editorPath = (Resolve-Path (Join-Path $InstallDirectory 'jueony-editor-native.exe')).Path
$cli = (Resolve-Path (Join-Path $InstallDirectory 'jueony-doc.exe')).Path
if ((Get-FileHash $editorPath).Hash -ne $EditorSha256) { throw 'Install binary hash differs.' }
$scratch = (New-Item -ItemType Directory $ScratchDirectory).FullName
$fixture = Get-FileHash -LiteralPath $TableFixture
$local = Join-Path $scratch 'input.hwpx'
[IO.File]::Copy($fixture.Path,$local)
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
    foreach ($approve in $false,$true) {
        [PictureHit]::Select($window,145,105)
        [JueonyPortableQa.Menu]::Invoke($window,'업무 반복 치환 정의')
        $library = Wait-EditorWindow $editor '저장된 반복 치환'
        if ([PdfReferenceList]::Count($library,611) -ne 1) { throw 'Synthetic definition is missing.' }
        [PdfReferenceList]::Select($library,611,$false)
        [JueonyPortableQa.Menu]::Command($library,639)
        $review = Wait-EditorWindow $editor '표 행 나눔 기록 확인'
        End-Dialog $review $(if ($approve) { 1 } else { 2 })
        if ($approve) {
            $deadline = [DateTime]::UtcNow.AddSeconds(8)
            while (!(Test-Path -LiteralPath $recording) -and [DateTime]::UtcNow -lt $deadline) {
                Start-Sleep -Milliseconds 100
            }
        }
        if ((Test-Path -LiteralPath $recording) -ne $approve -or (Test-Path -LiteralPath $other)) {
            throw 'Recording publication disagreed with approval or workspace ownership.'
        }
    }
    Save-TestDocument $window $editor $saved
    $editor.Refresh()
    if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode) { throw 'Editor did not close normally.' }
} finally { Stop-TestProcess $editor; $editor.Dispose() }
$record = Get-Content -LiteralPath $recording -Raw | ConvertFrom-Json
if ($record.schema -ne 9 -or $record.workspace -ne 1) { throw 'Unexpected recording schema or workspace.' }
$archive = [IO.Compression.ZipFile]::OpenRead($saved)
try {
    $reader = [IO.StreamReader]::new($archive.GetEntry('Contents/section0.xml').Open())
    try { [xml]$section = $reader.ReadToEnd() } finally { $reader.Dispose() }
    $table = $section.SelectSingleNode("//*[local-name()='tbl']")
    if (!$table -or $table.GetAttribute('pageBreak') -ne 'CELL') { throw 'Saved table is missing row-based page break.' }
} finally { $archive.Dispose() }
Assert-InstalledGui @{EditorExecutable=$editorPath} $saved $scratch
$null = & $cli inspect $saved
if ($LASTEXITCODE -or (Compare-Object $baseline @(Get-FileHash -LiteralPath $baseline.Path) -Property Path,Hash) -or
    (Get-FileHash -LiteralPath $fixture.Path).Hash -ne $fixture.Hash) { throw 'CLI inspection or original preservation failed.' }
Copy-Item -LiteralPath $recording -Destination (Join-Path $scratch 'workspace-1.recordings.json')
"PASS installed N038 cancel and approval, workspace 1 publication, workspace 3 isolation, HWPX save/reopen and original preservation."
