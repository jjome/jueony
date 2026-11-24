#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$PortableTestHelper,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string[]]$Documents,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [switch]$DocumentApprovalMenus,
    [switch]$BookmarkDeleteMenu,
    [switch]$PrimarySplitMenu,
    [switch]$TableConversionMenus
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$ast = [scriptblock]::Create((Get-Content -LiteralPath $PortableTestHelper -Raw)).Ast
foreach ($name in 'Start-TestProcess', 'Stop-TestProcess', 'Assert-InstalledGui', 'Get-EffectiveLocalAppData', 'Initialize-TestMenu') {
    $node = $ast.Find({
        param($candidate)
        $candidate -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $candidate.Name -ceq $name
    }, $true)
    if (!$node) { throw "Portable test helper is missing $name." }
    . ([scriptblock]::Create($node.Extent.Text))
}
if ((Get-EffectiveLocalAppData) -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'Installed menu verification requires the disposable Known Folder and no inherited institution policy.'
}
$exe = (Resolve-Path -LiteralPath (Join-Path $InstallDirectory 'jueony-editor-native.exe')).Path
if ((Get-FileHash -LiteralPath $exe).Hash -ne $EditorSha256) { throw 'Installed editor hash differs from the verified release.' }
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
Initialize-TestMenu
$expected = [ordered]@{'OpenAI 점 책갈피 제안…'=1599; '선택한 행 삭제'=1751; '선택한 열 삭제'=1752}
if ($DocumentApprovalMenus) {
    $expected.Add('OpenAI 점 책갈피 이름 변경 제안…', 1610)
    $expected.Add('현재 본문 쪽 삭제...', 1620)
    $expected.Add('문단 실선 테두리…', 1613)
}
if ($BookmarkDeleteMenu) {
    $expected.Add('OpenAI 점 책갈피 삭제 제안…', 1611)
}
if ($PrimarySplitMenu) {
    $expected.Add('OpenAI 가로 병합 셀 분할 제안…', 1614)
}
if ($TableConversionMenus) {
    $expected.Add('탭 구분 문자열을 표로', 1754)
    $expected.Add('표를 탭 구분 문자열로', 1755)
    $expected.Add('쉼표 구분 문자열을 표로', 1756)
    $expected.Add('세미콜론 구분 문자열을 표로', 1757)
    $expected.Add('표를 쉼표 구분 문자열로', 1758)
    $expected.Add('표를 세미콜론 구분 문자열로', 1759)
}
foreach ($document in $Documents) {
    $source = Get-FileHash -LiteralPath $document
    $copy = Join-Path $scratch ([IO.Path]::GetFileName($source.Path))
    [IO.File]::Copy($source.Path, $copy)
    Assert-InstalledGui @{EditorExecutable=$exe} $copy $scratch {
        param([IntPtr]$Window)
        foreach ($item in $expected.GetEnumerator()) {
            $actual = [JueonyPortableQa.Menu]::CommandId($Window, $item.Key)
            if ($actual -ne $item.Value) { throw "Installed menu ID differs for $($item.Key): $actual" }
            "PASS installed menu $actual $($item.Key)"
        }
        if ($DocumentApprovalMenus -and !$BookmarkDeleteMenu) {
            foreach ($suffix in '…', '...', '') {
                if ([JueonyPortableQa.Menu]::CommandId($Window, "OpenAI 점 책갈피 삭제 제안$suffix") -ne [uint32]::MaxValue) {
                    throw 'The internal A020 proposal unexpectedly appeared in the installed menu.'
                }
            }
            'PASS no OpenAI point bookmark deletion proposal menu.'
        }
    }
    if ((Get-FileHash -LiteralPath $source.Path).Hash -ne $source.Hash -or
        (Get-FileHash -LiteralPath $copy).Hash -ne $source.Hash) { throw 'Synthetic document bytes changed.' }
    "PASS installed editor closed $([IO.Path]::GetExtension($copy)) with the document bytes preserved."
}
