#requires -Version 7.0
param([Parameter(Mandatory)][string]$BuildRun,[Parameter(Mandatory)][string]$ScratchDirectory,[Parameter(Mandatory)][string]$WorkbookFixture)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$run = (Resolve-Path -LiteralPath $BuildRun).Path
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$receipt = Get-Content "$run/kit-result.json" -Raw | ConvertFrom-Json
$ast = [scriptblock]::Create((Get-Content "$root/scripts/test-native-editor-portable-install.ps1" -Raw)).Ast
foreach ($name in 'Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow') {
    $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
    . ([scriptblock]::Create($node.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony'))) { throw 'An empty disposable Known Folder is required.' }
Initialize-TestMenu
# Both reference formats use the same Windows list and button controls.
$referenceProbe = Get-Content "$PSScriptRoot/Test-InstalledPdfReference.ps1" -Raw
$definition = [regex]::Match($referenceProbe,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value
Add-Type -TypeDefinition $definition
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$linked = (New-Item "$scratch/references" -ItemType Directory).FullName
$fixture = (Resolve-Path -LiteralPath $WorkbookFixture).Path
$copy = "$linked/synthetic.xlsx"
[IO.File]::Copy($fixture,$copy)
$before = (Get-FileHash -LiteralPath $fixture).Hash
$profileDirectory = (New-Item (Join-Path $profile 'Jueony/Workspaces') -ItemType Directory -Force).FullName
$snapshot = Join-Path $profileDirectory 'workspaces.json'
@{schema=1;state=@{revision=1;next_id=4;active_workspace=1;workspaces=@(
    @{id=1;name='합성 참고 자료';active_thread=2;threads=@(@{id=2;title='합성';messages=@()});
      linked_folders=@(@{id=3;directory=('\\?\'+$linked)})}
)}} | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $snapshot -Encoding utf8NoBOM
$workspaceHash = (Get-FileHash -LiteralPath $snapshot).Hash
$install = & "$run/kit/Install-NativeEditorPortable.ps1" -PackageDirectory "$run/kit/package" -ExpectedManifestSha256 $receipt.ManifestSha256 -InstallRoot $scratch
function Set-Field($Dialog,[int]$Id,[string]$Value) {
    if (![JueonyPortableQa.Menu]::SetDialogText($Dialog,$Id,$Value)) { throw "Could not fill control $Id." }
}
function Cancel-Dialog([IntPtr]$Dialog) {
    [PdfReferenceList]::Click($Dialog,2)
    $deadline = [DateTime]::UtcNow.AddSeconds(6)
    while ([PdfReferenceList]::IsWindow($Dialog)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'Dialog did not close after cancel.' }
        Start-Sleep -Milliseconds 100
    }
}
$editor = Start-TestProcess $install.EditorExecutable @() $scratch
try {
    $window = Wait-EditorWindow $editor 'Jueony'
    $deadline = [DateTime]::UtcNow.AddSeconds(6)
    while ($true) {
        try { [JueonyPortableQa.Menu]::Invoke($window,'Gemini 요청'); break }
        catch { if ([DateTime]::UtcNow -ge $deadline) { throw }; Start-Sleep -Milliseconds 100 }
    }
    $inputDialog = Wait-EditorWindow $editor 'Gemini 요청'
    Set-Field $inputDialog 100 'gemini-synthetic'
    Set-Field $inputDialog 101 'synthetic-placeholder-never-sent'
    Set-Field $inputDialog 102 '합성 Gemini 검수 요청'
    [PdfReferenceList]::Click($inputDialog,1)
    $review = Wait-EditorWindow $editor 'Gemini 외부 전송 확인'
    if (![JueonyPortableQa.Menu]::DialogText($review,106).Contains('합성 Gemini 검수 요청')) { throw 'Gemini review omitted the synthetic prompt.' }
    Cancel-Dialog $review
    'PASS Gemini input and external transfer review canceled before sending.'
    [JueonyPortableQa.Menu]::Invoke($window,'참고 자료와 AI 요청')
    $browser = Wait-EditorWindow $editor '연결된 참고 문서 선택'
    if ([PdfReferenceList]::Count($browser,103) -ne 1) { throw 'Excel fixture was not listed.' }
    [PdfReferenceList]::Select($browser,103,$true)
    [PdfReferenceList]::Click($browser,1)
    $search = Wait-EditorWindow $editor '참고 자료 인용문 선택'
    Set-Field $search 107 '48000'
    [PdfReferenceList]::Click($search,108)
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    while ([PdfReferenceList]::Count($search,109) -ne 1) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'Excel search did not yield exactly one citation.' }
        Start-Sleep -Milliseconds 100
    }
    [PdfReferenceList]::Select($search,109,$false)
    if (![PdfReferenceList]::Entry($search,109,0).Contains('현행!B1')) { throw 'Excel citation location did not match the visible sheet and cell.' }
    if (![JueonyPortableQa.Menu]::DialogText($search,110).Contains('48000')) { throw 'Excel citation did not show the fixture value.' }
    Cancel-Dialog $search
    'PASS Excel reference browser and exact synthetic cell citation; canceled before provider input.'
    if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) {
        throw 'Installed editor did not close normally.'
    }
} finally { Stop-TestProcess $editor; $editor.Dispose() }
if ((Get-FileHash $fixture).Hash -ne $before -or (Get-FileHash $copy).Hash -ne $before -or
    (Get-FileHash $snapshot).Hash -ne $workspaceHash -or (Test-Path (Join-Path $profile 'Jueony/ModelCredentials'))) {
    throw 'An input or isolated profile fixture changed.'
}
$null = & "$run/kit/Package-NativeEditor.ps1" -VerifyDirectory $install.Directory -ExpectedManifestSha256 $receipt.ManifestSha256
'PASS workbook, copied workbook, workspace and installation hashes preserved; no credentials written.'
