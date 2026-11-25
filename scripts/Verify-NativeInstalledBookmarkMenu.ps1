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
    [switch]$TableConversionMenus,
    [switch]$PageCopyAndCellSubdivision,
    [switch]$SaveAndReopenCopies,
    [switch]$TableJoinPngAndSelectionMenus,
    [switch]$CrossTabAndPreviewMenus,
    [switch]$AgentProposalMenus,
    [switch]$AgentColumnInsertionMenu,
    [uint32[]]$AbsentCommandIds
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$ast = [scriptblock]::Create((Get-Content -LiteralPath $PortableTestHelper -Raw)).Ast
foreach ($name in 'Start-TestProcess', 'Stop-TestProcess', 'Assert-InstalledGui', 'Get-EffectiveLocalAppData', 'Initialize-TestMenu',
    'Wait-EditorWindow', 'Save-TestDocument', 'Assert-InstalledCli') {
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
if ($PageCopyAndCellSubdivision -or $TableJoinPngAndSelectionMenus -or $CrossTabAndPreviewMenus -or $AgentProposalMenus -or $AbsentCommandIds) {
    Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class InstalledMenuGroup {
    [DllImport("user32")] static extern IntPtr GetMenu(IntPtr window);
    [DllImport("user32")] static extern IntPtr GetSubMenu(IntPtr menu, int position);
    [DllImport("user32")] static extern int GetMenuItemCount(IntPtr menu);
    [DllImport("user32")] static extern uint GetMenuItemID(IntPtr menu, int position);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern int GetMenuString(IntPtr menu, uint position, StringBuilder text, int size, uint flags);
    public static string Find(IntPtr window, uint command) {
        IntPtr menu = GetMenu(window);
        for (int i = 0; i < GetMenuItemCount(menu); i++) {
            IntPtr group = GetSubMenu(menu, i);
            for (int j = 0; j < GetMenuItemCount(group); j++) {
                if (GetMenuItemID(group, j) != command) continue;
                var label = new StringBuilder(128);
                GetMenuString(menu, (uint)i, label, label.Capacity, 0x400);
                return label.ToString();
            }
        }
        return string.Empty;
    }
}
'@
}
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
if ($PageCopyAndCellSubdivision) {
    $expected.Add('현재 쪽 본문 텍스트 복사 (앱 전용)', 1621)
    $expected.Add('셀을 지정한 행·열로 나누기…', 1780)
    $expected.Add('OpenAI 가로 병합 셀 문구 교체 제안…', 1615)
}
if ($TableJoinPngAndSelectionMenus) {
    $expected.Add('다음 표 붙이기…', 1782)
    $expected.Add('선택한 본문 PNG 복사 (앱 전용)', 1625)
    $expected.Add('본문 PNG 붙여넣기 (앱 전용)...', 1626)
    $expected.Add('사용자 스타일 번호 배정…', 1637)
    $expected.Add('선택 범위 읽기 확인', 1700)
}
$crossTabAndPreviewGroups = @{
    1041 = '파일(&F)'
    1057 = '파일(&F)'
    1627 = '편집(&E)'
    1628 = '편집(&E)'
    1701 = '편집(&E)'
    1702 = 'AI(&A)'
}
if ($CrossTabAndPreviewMenus) {
    $expected.Add('인쇄 미리보기', 1041)
    $expected.Add('새 탭에서 열기', 1057)
    $expected.Add('현재 본문 쪽 복사 (텍스트와 PNG)', 1627)
    $expected.Add('본문과 PNG를 문서 끝에 새 쪽으로 붙이기...', 1628)
    $expected.Add('기관 스타일 프로필 미리보기…', 1701)
    $expected.Add('OpenAI 선택 본문 후보 비교…', 1702)
}
$agentMenus = [ordered]@{
    'OpenAI 문단 스타일 이름 변경 제안…' = 1641
    'OpenAI 열 너비 변경 제안…' = 1642
    'OpenAI 한 줄 바탕쪽 제안…' = 1643
    'OpenAI 한 줄 바탕쪽 삭제 제안…' = 1644
    'OpenAI 아래에 빈 행 추가 제안…' = 1645
    'OpenAI 선택 본문 후보 비교…' = 1702
}
if ($AgentProposalMenus) {
    if ($AgentColumnInsertionMenu) { $agentMenus.Add('OpenAI 오른쪽에 빈 열 추가 제안…',1646) }
    foreach ($item in $agentMenus.GetEnumerator()) {
        if (!$expected.Contains($item.Key)) { $expected.Add($item.Key,$item.Value) }
    }
}
$install = @{EditorExecutable=$exe; CommandLineExecutable=(Join-Path $InstallDirectory 'jueony-doc.exe'); Version='portable'}
foreach ($document in $Documents) {
    $source = Get-FileHash -LiteralPath $document
    $copy = Join-Path $scratch ([IO.Path]::GetFileName($source.Path))
    [IO.File]::Copy($source.Path, $copy)
    Assert-InstalledGui $install $copy $scratch {
        param([IntPtr]$Window)
        foreach ($item in $expected.GetEnumerator()) {
            $actual = [JueonyPortableQa.Menu]::CommandId($Window, $item.Key)
            if ($actual -ne $item.Value) { throw "Installed menu ID differs for $($item.Key): $actual" }
            "PASS installed menu $actual $($item.Key)"
        }
        if ($CrossTabAndPreviewMenus) {
            foreach ($item in $crossTabAndPreviewGroups.GetEnumerator()) {
                $group = [InstalledMenuGroup]::Find($Window,$item.Key)
                if ($group -cne $item.Value) { throw "Installed command $($item.Key) belongs to $group instead of $($item.Value)." }
                "PASS installed command $($item.Key) belongs to $group."
            }
        }
        if ($AgentProposalMenus) {
            foreach ($id in $agentMenus.Values) {
                if ([InstalledMenuGroup]::Find($Window,$id) -cne 'AI(&A)') { throw "Proposal command $id is outside the AI menu." }
            }
        }
        foreach ($id in $AbsentCommandIds) {
            if ([InstalledMenuGroup]::Find($Window,$id)) { throw "Unexpected installed command $id." }
            "PASS command $id absent from the installed menu."
        }
        if ($PageCopyAndCellSubdivision) {
            foreach ($command in 1621,1780,1615) {
                $group = [InstalledMenuGroup]::Find($Window,$command)
                $required = if ($command -eq 1615) { 'AI(&A)' } else { '편집(&E)' }
                if ($group -cne $required) { throw "Installed menu group differs for ${command}: $group" }
                "PASS installed command $command belongs to $group."
            }
        }
        if ($TableJoinPngAndSelectionMenus) {
            foreach ($command in 1782,1625,1626,1637,1700) {
                if ([InstalledMenuGroup]::Find($Window,$command) -cne '편집(&E)') {
                    throw "Installed command $command is outside the Edit menu."
                }
                "PASS installed command $command belongs to 편집(&E)."
            }
            $png = [JueonyPortableQa.Menu]::CommandId($Window,'PNG 그림 넣기')
            if ($png -eq [uint32]::MaxValue -or [InstalledMenuGroup]::Find($Window,$png) -cne '편집(&E)') {
                throw 'Installed PNG insertion is unavailable in the Edit menu.'
            }
            "PASS installed PNG insertion command $png belongs to 편집(&E)."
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
    if ($SaveAndReopenCopies) {
        $saved = Join-Path $scratch ('saved-' + [IO.Path]::GetFileName($copy))
        $editor = Start-TestProcess $exe @($copy) $scratch
        try {
            $owner = Wait-EditorWindow $editor "$([IO.Path]::GetFileName($copy)) — Jueony"
            Save-TestDocument $owner $editor $saved
            $editor.Refresh()
            if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode) {
                throw 'Installed editor did not close after saving the copy.'
            }
        } finally { Stop-TestProcess $editor; $editor.Dispose() }
        $before = Assert-InstalledCli $install @($copy) $scratch -Report
        $after = Assert-InstalledCli $install @($saved) $scratch -Report
        if (($before | ConvertTo-Json -Compress) -cne ($after | ConvertTo-Json -Compress)) {
            throw 'Saved document inspection differs from the input.'
        }
        $savedHash = (Get-FileHash -LiteralPath $saved).Hash
        Assert-InstalledGui $install $saved $scratch
        if ((Get-FileHash -LiteralPath $saved).Hash -ne $savedHash) { throw 'Reopening changed the saved copy.' }
        "PASS installed Save As, CLI inspection and GUI reopen preserved $([IO.Path]::GetExtension($saved)) copy SHA-256 $savedHash."
    }
    if ((Get-FileHash -LiteralPath $source.Path).Hash -ne $source.Hash -or
        (Get-FileHash -LiteralPath $copy).Hash -ne $source.Hash) { throw 'Synthetic document bytes changed.' }
    "PASS installed editor closed $([IO.Path]::GetExtension($copy)) with the document bytes preserved."
}
