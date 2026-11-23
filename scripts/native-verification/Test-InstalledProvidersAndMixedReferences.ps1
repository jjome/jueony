#requires -Version 7.0
param([Parameter(Mandatory)][string]$BuildRun,[Parameter(Mandatory)][string]$ScratchDirectory,[Parameter(Mandatory)][string]$CorpusDirectory)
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

$corpus = (Resolve-Path -LiteralPath $CorpusDirectory).Path
$originals = @('a.xlsx','b.pdf','c.docx' | ForEach-Object {
    $fixture = Join-Path $corpus $_
    [IO.File]::Copy($fixture,(Join-Path $linked $_))
    Get-FileHash -LiteralPath $fixture
})
$copies = Get-FileHash -LiteralPath (Get-ChildItem -LiteralPath $linked -File).FullName
$poppler = & "$run/kit/Test-NativeEditorPoppler.ps1" -Directory "$run/kit/poppler" -ExpectedManifestSha256 $receipt.PopplerManifestSha256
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

$previous = $env:JUEONY_PDFTOTEXT
try {
    $env:JUEONY_PDFTOTEXT = $poppler.PdfTextTool
    $editor = Start-TestProcess $install.EditorExecutable @() $scratch
} finally { $env:JUEONY_PDFTOTEXT = $previous }
try {
    $window = Wait-EditorWindow $editor 'Jueony'
    foreach ($provider in @(
        @{ Label='OpenAI'; Model='synthetic-openai' },
        @{ Label='Claude'; Model='claude-synthetic' },
        @{ Label='Gemini'; Model='gemini-synthetic' },
        @{ Label='HyperCLOVA X'; Model='HCX-005' }
    )) {
        $label = $provider.Label
        $deadline = [DateTime]::UtcNow.AddSeconds(6)
        while ($true) {
            try { [JueonyPortableQa.Menu]::Invoke($window,"$label 요청"); break }
            catch { if ([DateTime]::UtcNow -ge $deadline) { throw }; Start-Sleep -Milliseconds 100 }
        }
        $inputDialog = Wait-EditorWindow $editor "$label 요청"
        Set-Field $inputDialog 100 $provider.Model
        Set-Field $inputDialog 101 'synthetic-placeholder-never-sent'
        Set-Field $inputDialog 102 '합성 공급자 검수 요청'
        [PdfReferenceList]::Click($inputDialog,1)
        $review = Wait-EditorWindow $editor "$label 외부 전송 확인"
        if (![JueonyPortableQa.Menu]::DialogText($review,106).Contains('합성 공급자 검수 요청')) { throw "$label review omitted the synthetic prompt." }
        Cancel-Dialog $review
        "PASS $label input and transfer review canceled before sending."
    }
    [JueonyPortableQa.Menu]::Invoke($window,'참고 자료와 AI 요청')
    $browser = Wait-EditorWindow $editor '연결된 참고 문서 선택'
    if ([PdfReferenceList]::Count($browser,103) -ne 3) { throw 'Mixed fixture files were not listed.' }
    [PdfReferenceList]::Select($browser,103,$true,-1)
    [PdfReferenceList]::Click($browser,1)
    $search = Wait-EditorWindow $editor '참고 자료 인용문 선택'
    Set-Field $search 107 'CITE-48000'
    [PdfReferenceList]::Click($search,108)
    $expected = @('a.xlsx · 현행!C1','a.xlsx · 현행!C2','a.xlsx · 현행!C10','b.pdf · 1쪽','b.pdf · 3쪽','c.docx · 1번째 문단','c.docx · 3번째 문단')
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    while ([PdfReferenceList]::Count($search,109) -ne $expected.Count) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'Mixed citation search did not yield seven results.' }
        Start-Sleep -Milliseconds 100
    }
    for ($row=0; $row -lt $expected.Count; $row++) {
        $label = [PdfReferenceList]::Entry($search,109,$row)
        if ($label -cne $expected[$row]) { throw "Unexpected mixed citation row: $label" }
    }
    [PdfReferenceList]::Select($search,109,$false,3)
    if (![JueonyPortableQa.Menu]::DialogText($search,110).Contains('CITE-48000')) { throw 'Selected PDF excerpt did not contain the query.' }
    Cancel-Dialog $search
    'PASS seven ranked mixed citations; PDF excerpt selected and canceled before provider input.'
    if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) {
        throw 'Installed editor did not close normally.'
    }
} finally { Stop-TestProcess $editor; $editor.Dispose() }
if ((Compare-Object $originals (Get-FileHash -LiteralPath $originals.Path) -Property Path,Hash) -or
    (Compare-Object $copies (Get-FileHash -LiteralPath $copies.Path) -Property Path,Hash) -or
    (Get-FileHash $snapshot).Hash -ne $workspaceHash -or (Test-Path -LiteralPath (Join-Path $profile 'Jueony/ModelCredentials'))) {
    throw 'An input or isolated profile fixture changed.'
}
$null = & "$run/kit/Package-NativeEditor.ps1" -VerifyDirectory $install.Directory -ExpectedManifestSha256 $receipt.ManifestSha256
'PASS originals, copies, workspace and installation hashes preserved; no credentials written.'
