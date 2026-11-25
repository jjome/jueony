#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceRoot,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [Parameter(Mandatory)][ValidateSet('Gallery','Candidate','Pdf','NestedRead','MalformedPolicy')][string]$Probe,
    [string]$WorkspaceCliSha256,
    [switch]$Hwp,
    [string]$DocumentCliSha256,
    [string]$PdfInfo,
    [string]$SparsePdfFixture,
    [string]$SparsePdfRange = '1,3,5',
    [switch]$ReverseSparsePdf,
    [ValidateSet(1641,1642,1643,1644,1645,1646,1654,1655,1656,1657,1658,1659,1660,1663,1664,1665,1666,1667,1702)][int]$ConsentMenu = 1702,
    [string]$ConsentDocument,
    [string]$ConsentSelection,
    [int[]]$ConsentCellPoint,
    [int[]]$ConsentRectangleEndPoint,
    [switch]$ConfirmRectangleCells,
    [switch]$SeedConsentMasterLine,
    [ValidateSet('Normal','PreviewOnly','TwoUp','FourUp','Both')][string]$ShutdownScenario = 'Both',
    [ValidateSet('WindowMessage','FileMenu')][string]$CloseRoute = 'WindowMessage',
    [ValidateRange(15,120)][int]$ObserveSeconds = 45
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($Probe -ne 'Candidate' -and $ConsentMenu -ne 1702) { throw 'Consent menu selection requires the cancellation probe.' }
if ($ConfirmRectangleCells -and $ConsentMenu -ne 1656) { throw 'Cell confirmation requires the rectangle proposal.' }
if ($SeedConsentMasterLine -and ($Probe -ne 'Candidate' -or $ConsentMenu -ne 1644)) {
    throw 'A synthetic master line can only be seeded for the deletion proposal cancellation.'
}
foreach ($item in @(
    @{ file="$SourceRoot/scripts/test-native-editor-portable-install.ps1"; names='Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow','Save-TestDocument' },
    @{ file="$SourceRoot/scripts/native-verification/Test-InstalledStoriesAndPicture.ps1"; names=@('End-Dialog') },
    @{ file="$PSScriptRoot/Verify-NativeInstalledEdits.ps1"; names='Select-BodyText','Use-Document','Get-Section','Get-InspectionCopy','Save-ProbeWindow' }
)) {
    $ast = [scriptblock]::Create((Get-Content -LiteralPath $item.file -Raw)).Ast
    foreach ($name in $item.names) {
        $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
        if (!$node) { throw "Missing verification helper: $name." }
        . ([scriptblock]::Create($node.Extent.Text))
    }
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
$exe = (Resolve-Path -LiteralPath (Join-Path $InstallDirectory 'jueony-editor-native.exe')).Path
if ((Get-FileHash -LiteralPath $exe).Hash -ne $EditorSha256) { throw 'Installed editor hash differs.' }
$scratch = (New-Item -ItemType Directory $ScratchDirectory).FullName
Initialize-TestMenu
foreach ($file in "$SourceRoot/scripts/native-verification/Test-InstalledPdfReference.ps1","$PSScriptRoot/Verify-NativeInstalledLocalMenuEntry.ps1") {
    $text = Get-Content -LiteralPath $file -Raw
    Add-Type -TypeDefinition ([regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
}
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PreviewControls {
    [DllImport("user32")] static extern IntPtr GetDlgItem(IntPtr dialog, int id);
    [DllImport("user32", EntryPoint="GetWindowLongW")] static extern int GetWindowLong(IntPtr window, int index);
    [DllImport("user32")] static extern bool CheckDlgButton(IntPtr dialog, int id, uint state);
    public static bool ReverseOrder(IntPtr dialog) => CheckDlgButton(dialog,613,1);
    public static bool ReadOnlyTextWithoutApply(IntPtr dialog, int id) {
        var text = GetDlgItem(dialog,id);
        return text != IntPtr.Zero && (GetWindowLong(text,-16) & 0x800) != 0 && GetDlgItem(dialog,1) == IntPtr.Zero;
    }
}
'@
function Select-File($Editor,[IntPtr]$Owner,[string]$Title,[string]$Path) {
    $dialog = Wait-EditorWindow $Editor $Title
    if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Owner) { throw "Wrong owner for $Title." }
    if (!$Path) {
        End-Dialog $dialog 2
        return
    }
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    while (![JueonyPortableQa.Menu]::SetFilename($dialog,$Path)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw "Filename field unavailable in $Title." }
        Start-Sleep -Milliseconds 100
    }
    [JueonyPortableQa.Menu]::Command($dialog,1)
}
$fixtureRoot = "$SourceRoot/apps/editor-native/tests/fixtures"
$format = if ($Hwp) { 'hwp' } else { 'hwpx' }
$fixture = if ($Probe -eq 'Pdf') { "$fixtureRoot/win32-point-memo.$format" } elseif ($Probe -eq 'NestedRead') {
    "$fixtureRoot/g132-nested-span.hwpx"
} else {
    "$SourceRoot/fixtures/rag-evaluation/temporary/temporary-service-meeting-20261012.$format"
}
if ($SparsePdfFixture) {
    if ($Probe -ne 'Pdf' -or [IO.Path]::GetExtension($SparsePdfFixture) -ine ".$format") { throw 'Sparse PDF fixture format differs.' }
    $fixture = $SparsePdfFixture
} elseif ($ReverseSparsePdf) { throw 'Specify a five-page fixture for reverse order.' }
if ($Probe -eq 'Candidate') {
    if ($ConsentMenu -ne 1702 -and !$ConsentDocument) { throw 'This proposal requires an explicit synthetic document fixture.' }
    if ($ConsentMenu -in 1664,1666,1667 -and !$ConsentSelection) { throw 'Supply an interior anchor in a synthetic body paragraph.' }
    if ($ConsentDocument) {
        if ([IO.Path]::GetExtension($ConsentDocument) -ine ".$format") { throw 'Synthetic document format differs from the probe.' }
        $fixture = $ConsentDocument
    }
    if ($ConsentMenu -in 1642,1645,1646,1656,1665) {
        if (!$ConsentCellPoint -or $ConsentCellPoint.Count -ne 2) { throw 'Supply the page-relative DIP coordinates of the synthetic cell caret.' }
        if ($ConsentMenu -eq 1656 -and (!$ConsentRectangleEndPoint -or $ConsentRectangleEndPoint.Count -ne 2)) {
            throw 'Supply the page-relative DIP coordinates of the ending cell.'
        }
        $hitSource = Get-Content -LiteralPath "$SourceRoot/scripts/native-verification/Test-InstalledStoriesAndPicture.ps1" -Raw
        Add-Type -TypeDefinition ([regex]::Match($hitSource,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
    }
    if ($ConfirmRectangleCells) {
        Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class RectangleProbeGeometry {
    [StructLayout(LayoutKind.Sequential)]
    struct Rect { public int left, top, right, bottom; }
    [StructLayout(LayoutKind.Sequential)]
    struct Point { public int x, y; }
    [DllImport("user32")] static extern bool GetClientRect(IntPtr window, out Rect rect);
    [DllImport("user32")] static extern bool ClientToScreen(IntPtr window, ref Point point);
    [DllImport("user32")] static extern uint GetDpiForWindow(IntPtr window);
    public static int[] Read(IntPtr window) {
        var origin = new Point();
        if (!GetClientRect(window, out Rect rect) || !ClientToScreen(window, ref origin))
            throw new InvalidOperationException("Window geometry is unavailable.");
        return new[] {rect.right, rect.bottom, origin.x, origin.y, (int)GetDpiForWindow(window)};
    }
}
'@
    }
}
$original = Get-FileHash -LiteralPath $fixture
$document = Join-Path $scratch "verified.$format"
if ($Probe -eq 'NestedRead') {
    $cli = Join-Path $InstallDirectory 'jueony-doc.exe'
    if (!$DocumentCliSha256 -or (Get-FileHash -LiteralPath $cli).Hash -ne $DocumentCliSha256) { throw 'Installed document CLI hash differs.' }
}
if ($Probe -eq 'NestedRead' -and $Hwp) {
    $null = & $cli convert $original.Path $document
    if ($LASTEXITCODE -or !(Test-Path -LiteralPath $document)) { throw 'Could not generate the synthetic HWP nested seed.' }
} else {
    [IO.File]::Copy($original.Path,$document)
}
$protected = @($original,(Get-FileHash -LiteralPath $document))
if ($Probe -ne 'Pdf') {
    $workspaces = (New-Item -ItemType Directory (Join-Path $profile 'Jueony/Workspaces') -Force).FullName
    $state = Join-Path $workspaces 'workspaces.json'
    $chat = @{id=2; title='합성 채팅'; messages=@()}
    if ($Probe -in 'Candidate','MalformedPolicy') {
        $chat.model_settings = @{version=1; workspace=1; thread=2; provider='open_ai'; model='gpt-4.1-mini'}
    }
    @{schema=1; state=@{revision=1; next_id=3; active_workspace=1; workspaces=@(
        @{id=1; name='합성 업무'; active_thread=2; threads=@($chat)}
    )}} | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $state -Encoding utf8NoBOM
    $protected += Get-FileHash -LiteralPath $state
}
if ($Probe -in 'Candidate','MalformedPolicy') {
    $malformed = $Probe -eq 'MalformedPolicy'
    if ($malformed) {
        $policy = Join-Path $scratch 'malformed-policy.json'
        [IO.File]::WriteAllText($policy,'{"version":1,"rules":[')
        $protected += Get-FileHash -LiteralPath $policy
    }
    if ($malformed -or $ConsentMenu -ne 1702) {
        $editScript = Get-Content -LiteralPath "$PSScriptRoot/Verify-NativeInstalledEdits.ps1" -Raw
        Add-Type -TypeDefinition ([regex]::Match($editScript,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
        Add-Type -AssemblyName System.Drawing
    }
    try {
        if ($malformed) { $env:JUEONY_INSTITUTION_POLICY = $policy }
        Use-Document $document {
            param($editor,$window)
            $verifyTabs = $ConsentMenu -in 1663,1664,1665,1666,1667
            $tabsBefore = if ($verifyTabs) { [JueonyPortableQa.Menu]::TabCount($window) }
            if ($ConfirmRectangleCells) {
                $geometry = [RectangleProbeGeometry]::Read($window)
                "clientPx=$($geometry[0])x$($geometry[1]) originScreenPx=$($geometry[2]),$($geometry[3]) dpi=$($geometry[4])"
                [PictureHit]::Select($window,$ConsentCellPoint[0],$ConsentCellPoint[1])
                [ProbeEditMenu]::Key($window,0x74)
                Save-ProbeWindow $window 'rectangle-start-f5.png'
                [ProbeEditMenu]::Key($window,0x1b)
                [PictureHit]::Select($window,$ConsentRectangleEndPoint[0],$ConsentRectangleEndPoint[1])
                [ProbeEditMenu]::Key($window,0x74)
                Save-ProbeWindow $window 'rectangle-end-f5.png'
                [ProbeEditMenu]::Key($window,0x1b)
                foreach ($capture in 'rectangle-start-f5.png','rectangle-end-f5.png') {
                    if (!(Test-Path -LiteralPath (Join-Path $scratch $capture))) { throw "Missing $capture." }
                }
                return
            }
            if ($SeedConsentMasterLine) {
                [JueonyPortableQa.Menu]::Invoke($window,'양쪽 공통 바탕쪽 문구...')
                $seedDialog = Wait-EditorWindow $editor '양쪽 공통 바탕쪽 문구'
                if ([JueonyPortableQa.Menu]::Owner($seedDialog) -ne $window -or
                    ![JueonyPortableQa.Menu]::SetDialogText($seedDialog,610,'합성 기존 바탕쪽')) {
                    throw 'Could not seed a synthetic master line.'
                }
                End-Dialog $seedDialog 1
            }
            $selection = if ($ConsentSelection) { $ConsentSelection } elseif ($ConsentMenu -eq 1702) { '총사업비' }
            if ($Probe -eq 'Candidate' -and $ConsentMenu -in 1642,1645,1646,1656,1665) {
                [PictureHit]::Select($window,$ConsentCellPoint[0],$ConsentCellPoint[1])
                if ($ConsentMenu -eq 1656) {
                    $startId = [JueonyPortableQa.Menu]::CommandId($window,'병합 시작 셀 지정')
                    if (![ProbeEditMenu]::Enabled($window,$startId)) {
                        throw 'The first point did not enable the installed mark-start menu.'
                    }
                    [JueonyPortableQa.Menu]::Invoke($window,'병합 시작 셀 지정')
                    Save-ProbeWindow $window 'rectangle-mark-start.png'
                    [PictureHit]::Select($window,$ConsentRectangleEndPoint[0],$ConsentRectangleEndPoint[1])
                    $mergeId = [JueonyPortableQa.Menu]::CommandId($window,'셀 병합')
                    $mergeEnabled = [ProbeEditMenu]::Enabled($window,$mergeId)
                    "Rectangle mark-start ID $startId, direct merge ID $mergeId enabled after refresh: $mergeEnabled"
                    Save-ProbeWindow $window 'rectangle-end-before-ai.png'
                }
            } elseif ($selection) {
                Select-BodyText $editor $window $selection
                if ($ConsentMenu -in 1664,1666,1667) {
                    [ProbeEditMenu]::Key($window,0x27) # Collapse the match to an ordinary body caret.
                }
            }
            if ($ConsentMenu -eq 1660) {
                [JueonyPortableQa.Menu]::Invoke($window,'다음 쪽')
            }
            $label = switch ($ConsentMenu) {
                1654 { 'OpenAI 선택 본문 읽기 제안…' }
                1655 { 'OpenAI 문단 스타일 생성 제안…' }
                1656 { 'OpenAI 사각 셀 병합 제안…' }
                1657 { 'OpenAI 문단 개요 수준 제안…' }
                1658 { 'OpenAI 머리말·꼬리말 한 줄 치환 제안…' }
                1659 { 'OpenAI 현재 구역 기본 탭 간격 제안…' }
                1660 { 'OpenAI 현재 쪽 표 넘침 읽기 제안…' }
                1663 { 'OpenAI 새 문서 본문 초안…' }
                1664 { 'OpenAI 본문 여러 문단 삽입 제안…' }
                1665 { 'OpenAI 표 쪽 나눔 모드 변경 제안…' }
                1666 { 'OpenAI 본문 구역 나누기 제안…' }
                1667 { 'OpenAI 이전 구역과 합치기 제안…' }
            }
            if ($label -and [JueonyPortableQa.Menu]::CommandId($window,$label) -ne $ConsentMenu) {
                throw "The installed menu did not map '$label' to $ConsentMenu."
            }
            [JueonyPortableQa.Menu]::Command($window,$ConsentMenu)
            if ($ConsentMenu -eq 1666) {
                try { $target = Wait-EditorWindow $editor '구역 나누기 대상 확인' } catch {
                    Save-ProbeWindow $window 'local-proposal-status.png'
                    throw
                }
                if ([JueonyPortableQa.Menu]::Owner($target) -ne $window -or
                    [JueonyPortableQa.Menu]::DialogText($target,65535) -notlike "*$ConsentSelection*" -or
                    ![InstalledLocalMenu]::ClickButton($target,6)) { throw 'The synthetic split target could not be confirmed.' }
            }
            $settings = switch ($ConsentMenu) {
                1641 { @{ title='AI 문단 스타일 새 이름'; value='합성 변경 이름' } }
                1642 { @{ title='OpenAI 열 너비 제안'; value='44.097' } }
                1643 { @{ title='AI 한 줄 바탕쪽'; value='합성 미리보기 문구' } }
                1655 { @{ title='AI 새 문단 스타일'; value='합성 검수 새 스타일' } }
                1657 { @{ title='AI 문단 개요 수준'; value='1' } }
                1658 { @{ title='AI 머리말·꼬리말 한 줄 치환'; value='합성 검수 한 줄 치환' } }
                1659 { @{ title='구역 기본 탭 간격 제안 설정'; value='6500'; before='4000' } }
                1664 { @{ title='본문 여러 문단 삽입 제안'; value="합성 삽입 첫 문단`r`n합성 삽입 둘째 문단" } }
            }
            if ($ConsentMenu -eq 1658) {
                $deadline = [DateTime]::UtcNow.AddSeconds(10)
                do {
                    $chooser = [JueonyPortableQa.Menu]::FindWindow($editor.Id,'AI 한 줄 치환 대상')
                    $line = [JueonyPortableQa.Menu]::FindWindow($editor.Id,$settings.title)
                    if ($chooser -ne [IntPtr]::Zero) {
                        if ([JueonyPortableQa.Menu]::Owner($chooser) -ne $window -or
                            ![InstalledLocalMenu]::ClickButton($chooser,6)) { throw 'Header target selection was unavailable.' }
                        break
                    }
                    if ($line -ne [IntPtr]::Zero) { break }
                    if ($editor.HasExited -or [DateTime]::UtcNow -ge $deadline) {
                        Save-ProbeWindow $window 'local-proposal-status.png'
                        throw 'Neither the story chooser nor the line input became available.'
                    }
                    Start-Sleep -Milliseconds 100
                } while ($true)
            }
            if ($ConsentMenu -eq 1654) {
                $read = Wait-EditorWindow $editor '문서 읽기 승인'
                if ([JueonyPortableQa.Menu]::Owner($read) -ne $window -or
                    ![InstalledLocalMenu]::ClickButton($read,1)) { throw 'Local selection read approval was unavailable.' }
            }
            if ($settings) {
                $local = Wait-EditorWindow $editor $settings.title
                if ($settings.ContainsKey('before') -and [JueonyPortableQa.Menu]::DialogText($local,610) -cne $settings.before) {
                    throw 'The initial value in the local proposal dialog differed.'
                }
                if ([JueonyPortableQa.Menu]::Owner($local) -ne $window -or
                    ![JueonyPortableQa.Menu]::SetDialogText($local,610,$settings.value)) { throw 'Local proposal input was unavailable.' }
                End-Dialog $local 1
            }
            if ($ConsentMenu -eq 1665) {
                $mode = Wait-EditorWindow $editor 'AI 표 쪽 나눔 모드 선택'
                if ([JueonyPortableQa.Menu]::Owner($mode) -ne $window -or
                    ![InstalledLocalMenu]::RadioChecked($mode,642) -or
                    ![InstalledLocalMenu]::PressRadio($mode,644)) { throw 'The expected table page-break radio choice was unavailable.' }
                $deadline = [DateTime]::UtcNow.AddSeconds(5)
                while (![InstalledLocalMenu]::RadioChecked($mode,644)) {
                    if ([DateTime]::UtcNow -ge $deadline) { throw 'Row mode did not become selected.' }
                    Start-Sleep -Milliseconds 100
                }
                End-Dialog $mode 1
            }
            try { $input = Wait-EditorWindow $editor 'OpenAI 요청' } catch {
                if ($malformed -or $ConsentMenu -ne 1702) { Save-ProbeWindow $window 'local-proposal-status.png' }
                if ($ConsentMenu -eq 1656) {
                    $editor.Refresh()
                    if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(15000) -or $editor.ExitCode -ne 0) {
                        throw 'The editor did not close normally after the rectangle proposal was rejected.'
                    }
                    foreach ($expected in $protected) {
                        if ((Get-FileHash -LiteralPath $expected.Path).Hash -cne $expected.Hash) {
                            throw 'A protected input changed after the rectangle proposal was rejected.'
                        }
                    }
                    'PASS preserved protected files and exited 0 after no request window.'
                }
                throw
            }
            if ([JueonyPortableQa.Menu]::Owner($input) -ne $window -or
                [JueonyPortableQa.Menu]::DialogText($input,100) -cne 'gpt-4.1-mini' -or
                ![JueonyPortableQa.Menu]::SetDialogText($input,101,'synthetic-only-no-network')) { throw 'Synthetic OpenAI request dialog differed.' }
            $draftPrompt = '합성 새 문서의 짧은 초안을 작성하세요.'
            if ($ConsentMenu -eq 1663 -and
                ([JueonyPortableQa.Menu]::DialogText($input,102) -ne '' -or
                 ![JueonyPortableQa.Menu]::SetDialogText($input,102,$draftPrompt))) {
                throw 'The draft prompt did not start empty or was unavailable.'
            }
            if (![InstalledLocalMenu]::ClickButton($input,1)) { throw 'Could not continue to local network disclosure.' }
            $review = Wait-EditorWindow $editor 'OpenAI 외부 전송 확인'
            $disclosure = [JueonyPortableQa.Menu]::DialogText($review,106)
            if ([JueonyPortableQa.Menu]::Owner($review) -ne $window -or
                [JueonyPortableQa.Menu]::DialogText($review,107) -cne 'https://api.openai.com/v1/responses' -or
                [string]::IsNullOrWhiteSpace($disclosure) -or
                $disclosure -match '(?i)(?:\b[a-z]:[\\/]|\\\\|file://)' -or
                ($ConsentMenu -eq 1702 -and !$disclosure.TrimEnd().EndsWith($selection,[StringComparison]::Ordinal))) {
                throw 'External review did not show the expected proposal disclosure and destination.'
            }
            if ($ConsentMenu -eq 1660 -and
                ($disclosure -notmatch '"page_index"\s*:\s*1' -or $disclosure -notmatch 'table_cell_text_overflow')) {
                throw 'The disclosure did not describe the expected second-page cell overflow.'
            }
            $expectedPrompt = switch ($ConsentMenu) {
                1663 { $draftPrompt }
                1664 { '로컬 슬롯의 본문 여러 문단 삽입을 제안하세요.' }
                1665 { '로컬에서 확인한 표 쪽 나눔 모드 변경을 제안하세요.' }
                1666 { '로컬에서 확인한 본문 구역 나누기를 제안하세요.' }
                1667 { '로컬에서 확인한 인접 본문 구역 합치기를 제안하세요.' }
            }
            if (($expectedPrompt -and !$disclosure.TrimEnd().EndsWith($expectedPrompt,[StringComparison]::Ordinal)) -or
                ($ConsentMenu -eq 1664 -and $disclosure.Contains('합성 삽입',[StringComparison]::Ordinal)) -or
                ($ConsentMenu -in 1666,1667 -and $disclosure.Contains($ConsentSelection,[StringComparison]::Ordinal))) {
                throw 'The external disclosure differed from the expected prompt.'
            }
            if ($malformed) {
                # The exact release always prompts about a new key before spawning a request.
                # An unexpected key-storage prompt is left unanswered and the test-owned process is stopped.
                End-Dialog $review 1
                Start-Sleep -Milliseconds 500
                if ([JueonyPortableQa.Menu]::FindWindow($editor.Id,'모델 키 저장') -ne [IntPtr]::Zero) {
                    throw 'Malformed policy unexpectedly reached the pre-dispatch key storage prompt.'
                }
                Save-ProbeWindow $window 'malformed-policy-notice.png'
                if (!(Test-Path -LiteralPath (Join-Path $scratch 'malformed-policy-notice.png'))) {
                    throw 'Could not capture the installed policy notice.'
                }
                'EVIDENCE malformed policy returned from external consent without reaching the pre-dispatch key-storage prompt.'
            } else {
                End-Dialog $review 2
                if ([JueonyPortableQa.Menu]::FindWindow($editor.Id,'모델 키 저장') -ne [IntPtr]::Zero) {
                    throw 'External consent cancellation unexpectedly reached key storage.'
                }
                "PASS command $ConsentMenu opened external consent without a local path; canceled with synthetic key."
            }
            if ([JueonyPortableQa.Menu]::FindWindow($editor.Id,'OpenAI 응답') -ne [IntPtr]::Zero) {
                throw 'External consent cancellation unexpectedly showed a response.'
            }
            if ($verifyTabs -and ($tabsBefore -ne 1 -or [JueonyPortableQa.Menu]::TabCount($window) -ne $tabsBefore)) {
                throw 'Cancellation did not preserve the single open document tab.'
            }
            if ($SeedConsentMasterLine) {
                [JueonyPortableQa.Menu]::Invoke($window,'실행 취소')
                [JueonyPortableQa.Menu]::Invoke($window,'창 닫기')
                $deadline = [DateTime]::UtcNow.AddSeconds(8)
                while (!$editor.HasExited) {
                    $discard = [JueonyPortableQa.Menu]::FindWindow($editor.Id,'Jueony')
                    if ($discard -ne [IntPtr]::Zero -and [JueonyPortableQa.Menu]::Owner($discard) -eq $window -and
                        [JueonyPortableQa.Menu]::DialogText($discard,65535).Contains('저장하지 않은 변경 사항')) {
                        End-Dialog $discard 7
                        break
                    }
                    if ([DateTime]::UtcNow -ge $deadline) { throw 'Could not exit after discarding the synthetic edit.' }
                    Start-Sleep -Milliseconds 100
                }
                if (!$editor.WaitForExit(8000) -or $editor.ExitCode) { throw 'Seeded document did not close normally.' }
            }
        }
    } finally {
        if ($malformed) { Remove-Item Env:JUEONY_INSTITUTION_POLICY }
    }
    if (Test-Path -LiteralPath (Join-Path $profile 'Jueony/ModelCredentials')) { throw 'Cancellation created a credential directory.' }
}
if ($Probe -eq 'NestedRead') {
    foreach ($file in "$SourceRoot/scripts/native-verification/Test-InstalledStoriesAndPicture.ps1","$PSScriptRoot/Verify-NativeInstalledEdits.ps1") {
        $text = Get-Content -LiteralPath $file -Raw
        Add-Type -TypeDefinition ([regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
    }
    Add-Type -AssemblyName System.Drawing
    function Test-ReadDialog($Editor,[IntPtr]$Window,[string]$Confirm,[string]$Result,[string]$Expected,[string[]]$Disclosure) {
        foreach ($button in 2,1) {
            [JueonyPortableQa.Menu]::Command($Window,1700)
            $review = Wait-EditorWindow $Editor $Confirm
            $description = [JueonyPortableQa.Menu]::DialogText($review,65535)
            if ([JueonyPortableQa.Menu]::Owner($review) -ne $Window) { throw 'Wrong selection consent owner.' }
            foreach ($part in $Disclosure) {
                if (!$description.Contains($part)) { throw "Selection disclosure lacks '$part': $description" }
            }
            End-Dialog $review $button
            if ($button -eq 2) {
                if ([JueonyPortableQa.Menu]::FindWindow($Editor.Id,$Result) -ne [IntPtr]::Zero) { throw 'Cancel opened a read result.' }
            } else {
                $dialog = Wait-EditorWindow $Editor $Result
                if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $Window -or
                    ![InstalledLocalMenu]::ContainsExactChildText($dialog,$Expected)) { throw 'Read result differed from the approved text.' }
                End-Dialog $dialog 2
            }
        }
        "PASS $format $Confirm canceled then approved exact Korean text '$Expected'."
    }
    function Test-ReadCopy([string]$InputPath,[string]$SavePath,[scriptblock]$Read) {
        $baseReport = (& $cli inspect $InputPath 1) | ConvertFrom-Json
        if ($LASTEXITCODE -or $baseReport.format -cne $format) { throw 'Could not inspect the original format.' }
        Use-Document $InputPath {
            param($editor,$window)
            & $Read $editor $window
            Save-TestDocument $window $editor $SavePath
        }
        $savedReport = (& $cli inspect $SavePath 1) | ConvertFrom-Json
        if ($LASTEXITCODE -or ($baseReport | ConvertTo-Json -Compress) -cne ($savedReport | ConvertTo-Json -Compress)) {
            throw 'Saved read-only document inspection differs.'
        }
        $before = (Get-Section $InputPath).DocumentElement.InnerText
        if ((Get-Section $SavePath).DocumentElement.InnerText -cne $before) { throw 'Read-only copy lost text.' }
        $hash = (Get-FileHash -LiteralPath $SavePath).Hash
        Use-Document $SavePath {}
        if ((Get-FileHash -LiteralPath $SavePath).Hash -ne $hash) { throw 'Copy changed during GUI reopen.' }
        "PASS $format saved/reopened $([IO.Path]::GetFileName($SavePath)) SHA-256 $hash."
    }
    Test-ReadCopy $document (Join-Path $scratch "nested-saved.$format") {
        param($editor,$window)
        Save-ProbeWindow $window 'nested-source.png'
        [PictureHit]::Select($window,184,166)
        Test-ReadDialog $editor $window '중첩 셀 읽기 확인' '중첩 셀 읽기 결과' '왼쪽' @('부모 셀','부모 문단','선택 셀','읽기 전용')
    }
    $bodySource = Get-FileHash -LiteralPath "$SourceRoot/fixtures/rag-evaluation/temporary/temporary-service-meeting-20261012.$format"
    $body = Join-Path $scratch "body.$format"
    [IO.File]::Copy($bodySource.Path,$body)
    $protected += @($bodySource,(Get-FileHash -LiteralPath $body))
    Test-ReadCopy $body (Join-Path $scratch "body-saved.$format") {
        param($editor,$window)
        Select-BodyText $editor $window '총사업비'
        Test-ReadDialog $editor $window '문서 읽기 승인' '문서 읽기 결과' '총사업비' @('로컬 읽기 전용','총사업비')
    }
}
if ($Probe -eq 'Gallery') {
    $workspaceCli = Join-Path $InstallDirectory 'jueony-workspace.exe'
    if ((Get-FileHash -LiteralPath $workspaceCli).Hash -ne $WorkspaceCliSha256) { throw 'Installed workspace CLI hash differs.' }
    if ($Hwp) {
        $cli = Join-Path $InstallDirectory 'jueony-doc.exe'
        if (!$DocumentCliSha256 -or (Get-FileHash -LiteralPath $cli).Hash -ne $DocumentCliSha256) { throw 'Installed document CLI hash differs.' }
    }
    function Get-Header([string]$Path) {
        $zip = [IO.Compression.ZipFile]::OpenRead((Get-InspectionCopy $Path))
        try {
            $reader = [IO.StreamReader]::new($zip.GetEntry('Contents/header.xml').Open())
            try { [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
        } finally { $zip.Dispose() }
    }
    function Get-ParagraphAlignment([xml]$Header,[string]$ShapeId) {
        $shape = $Header.SelectSingleNode("//*[local-name()='paraPr' and @id='$ShapeId']")
        $shape.SelectSingleNode("./*[local-name()='align']").horizontal.ToLowerInvariant()
    }
    $needlePath = '//*[local-name()="sec"]/*[local-name()="p"][contains(.,"총사업비")]'
    $target = (Get-Section $document).SelectSingleNode($needlePath)
    $header = Get-Header $document
    $style = $header.SelectSingleNode("//*[local-name()='style' and @id='$($target.styleIDRef)']")
    if (!$style) { throw 'Fixture paragraph declaration was unavailable.' }
    $alignment = if ($Hwp) { Get-ParagraphAlignment $header $style.paraPrIDRef } else { 'justify' }
    if ($Hwp) {
        $direct = if ($alignment -eq 'right') { 'left' } else { 'right' }
        $alignCommand = if ($direct -eq 'right') { '오른쪽 정렬' } else { '왼쪽 정렬' }
        $directCopy = Join-Path $scratch 'direct-format.hwp'
        Use-Document $document {
            param($editor,$window)
            Select-BodyText $editor $window '총사업비'
            [JueonyPortableQa.Menu]::Invoke($window,$alignCommand)
            Save-TestDocument $window $editor $directCopy
        }
        $directParagraph = (Get-Section $directCopy).SelectSingleNode($needlePath)
        $directHeader = Get-Header $directCopy
        if (!$directParagraph -or $directParagraph.styleIDRef -cne $style.id -or $directParagraph.InnerText -cne $target.InnerText -or
            (Get-ParagraphAlignment $directHeader $directParagraph.paraPrIDRef) -cne $direct) {
            throw 'HWP direct alignment was not saved separately from the original stored style.'
        }
        $document = $directCopy
        $protected += Get-FileHash -LiteralPath $document
        "PASS HWP saved direct alignment $direct and retained stored style $($style.id) alignment $alignment."
    }
    $gallery = Join-Path $scratch 'gallery.json'
    @{
        format='jueony-style-gallery-profile'; version=1; id='test.institution'; name='합성 기관 보고서'; organization='합성 기관'
        gallery=@(@{id='report'; label='보고서'; package=@{format='jueony-styles'; version=1; styles=@(@{
            name=[string]$style.name; englishName='AgencyTitle'; type=0; next=0
            char=@{
                fontFamilies=@('합성 글꼴')*7; fontSize=3700; bold=$false; italic=$false; underline=$false; strikethrough=$false
                subscript=$false; superscript=$false; emboss=$false; engrave=$false; kerning=$false
                underlineColor='#000000'; strikeColor='#000000'; textColor='#000000'; shadeColor='#ffffff'; shadowColor='#000000'
                underlineType='None'; shadowType=0; outlineType=0; emphasisDot=0; underlineShape=0; strikeShape=0
                shadowOffsetX=0; shadowOffsetY=0; ratios=@(100)*7; spacings=@(0)*7; relativeSizes=@(100)*7; charOffsets=@(0)*7
            }
            para=@{
                alignment=$alignment; lineSpacingType='Percent'; lineSpacing=160; marginLeft=0; marginRight=0; indent=0
                spacingBefore=0; spacingAfter=0; widowOrphan=$false; keepWithNext=$false; keepLines=$false; pageBreakBefore=$false
                fontLineHeight=$false; singleLine=$false; autoSpaceKrEn=$false; autoSpaceKrNum=$false; verticalAlign=0
                englishBreakUnit=0; koreanBreakUnit=0
            }
        })}})
        shortcuts=@(@{slot=2; styleName=[string]$style.name})
    } | ConvertTo-Json -Depth 14 | Set-Content -LiteralPath $gallery -Encoding utf8NoBOM
    $protected += Get-FileHash -LiteralPath $gallery
    $verified = & $workspaceCli preview-style-gallery $gallery $workspaces 1 | ConvertFrom-Json
    if ($LASTEXITCODE -or $verified.workspace_id -ne 1 -or $verified.declared_shortcuts[0].slot -ne 2) {
        throw 'Installed workspace CLI could not verify the synthetic profile.'
    }
    $view = Join-Path $profile 'Jueony/ViewPreferences'
    Use-Document $document {
        param($editor,$window)
        Select-BodyText $editor $window '총사업비'
        [JueonyPortableQa.Menu]::Command($window,1701)
        Select-File $editor $window '기관 스타일 프로필 선택' ''
        [JueonyPortableQa.Menu]::Command($window,1701)
        Select-File $editor $window '기관 스타일 프로필 선택' $gallery
        $review = Wait-EditorWindow $editor '기관 스타일 프로필 미리보기'
        $shown = [JueonyPortableQa.Menu]::DialogText($review,610)
        if ([JueonyPortableQa.Menu]::Owner($review) -ne $window -or ![PreviewControls]::ReadOnlyTextWithoutApply($review,610) -or
            $shown -notlike "*현재 문단 스타일 [$($style.id)] $($style.name)*".Replace('[','`[').Replace(']','`]') -or
            !$shown.Contains('같은 이름 · 다른 정의') -or !$shown.Contains('글자 크기 37pt') -or
            !$shown.Contains($verified.source_sha256) -or !$shown.Contains($verified.entries[0].styles[0].definition_sha256)) {
            throw "Read-only gallery did not show the stored paragraph and profile comparison: $shown"
        }
        if ($Hwp -and (!$shown.Contains("정렬 $alignment") -or ($shown -split "\r?\n" |
            Where-Object { $_ -like '프로필의 다른 기본 서식:*' -and $_.Contains('정렬') }))) {
            throw "Gallery comparison used direct alignment $direct in place of stored style alignment $alignment."
        }
        End-Dialog $review 2
        'PASS N013 canceled picker, CLI digest matched, GUI read-only stored style comparison showed the same-name size difference.'
    }
    if ((Test-Path -LiteralPath $view) -and (Get-ChildItem -LiteralPath $view -Filter '*.style-shortcuts.json')) {
        throw 'Read-only profile created a shortcut assignment.'
    }
}
if ($Probe -eq 'Pdf') {
    Add-Type @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
public sealed class EditorShutdown : IDisposable {
    delegate void EventProc(IntPtr hook, uint evt, IntPtr window, int obj, int child, uint thread, uint time);
    delegate bool EnumProc(IntPtr window, IntPtr data);
    [StructLayout(LayoutKind.Sequential)] struct Message {
        public IntPtr window; public uint message; public UIntPtr wParam; public IntPtr lParam;
        public uint time; public int x, y; public uint extra;
    }
    [DllImport("user32")] static extern IntPtr SetWinEventHook(uint first, uint last, IntPtr module, EventProc callback, uint pid, uint thread, uint flags);
    [DllImport("user32")] static extern bool UnhookWinEvent(IntPtr hook);
    [DllImport("user32")] static extern bool PeekMessageW(out Message message, IntPtr window, uint first, uint last, uint remove);
    [DllImport("user32")] static extern IntPtr DispatchMessageW(ref Message message);
    [DllImport("user32")] public static extern bool PostMessageW(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);
    [DllImport("user32")] public static extern bool IsWindow(IntPtr window);
    [DllImport("user32")] static extern bool EnumWindows(EnumProc callback, IntPtr data);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    readonly EventProc callback;
    readonly IntPtr hook;
    readonly Stopwatch clock = Stopwatch.StartNew();
    public long DestroyMs { get; private set; } = -1;
    public EditorShutdown(uint pid, IntPtr owner) {
        callback = (handle, evt, window, obj, child, thread, time) => {
            if (window == owner && obj == 0 && child == 0) DestroyMs = clock.ElapsedMilliseconds;
        };
        Pump();
        hook = SetWinEventHook(0x8001,0x8001,IntPtr.Zero,callback,pid,0,0);
        if (hook == IntPtr.Zero) throw new InvalidOperationException("Object-destroy observation could not be registered.");
    }
    public void Pump() { while (PeekMessageW(out var message,IntPtr.Zero,0,0,1)) DispatchMessageW(ref message); }
    public static string Windows(uint pid) {
        var windows = new List<string>();
        EnumWindows((window, _) => {
            GetWindowThreadProcessId(window,out uint owner);
            if (owner != pid) return true;
            var name = new StringBuilder(128);
            GetClassName(window,name,name.Capacity);
            windows.Add(window.ToInt64().ToString("X") + "/" + name + "/" + (IsWindowVisible(window) ? "visible" : "hidden"));
            return true;
        },IntPtr.Zero);
        return windows.Count == 0 ? "none" : string.Join(",",windows);
    }
    public void Dispose() { if (hook != IntPtr.Zero) UnhookWinEvent(hook); GC.KeepAlive(callback); }
}
'@
    function Observe-EditorShutdown($Editor,[IntPtr]$Window) {
        $observer = [EditorShutdown]::new($Editor.Id,$Window)
        try {
            $stopwatch = [Diagnostics.Stopwatch]::StartNew()
            $Editor.Refresh()
            $initialCpu = $Editor.TotalProcessorTime.TotalMilliseconds
            "Close route=$CloseRoute scenario=$ShutdownScenario pid=$($Editor.Id) hwnd=$($Window.ToInt64().ToString('X'))."
            if ($CloseRoute -eq 'FileMenu') {
                [JueonyPortableQa.Menu]::Invoke($Window,'창 닫기')
            } elseif (![EditorShutdown]::PostMessageW($Window,0x0010,[IntPtr]::Zero,[IntPtr]::Zero)) { throw 'WM_CLOSE queue rejected.' }
            $gone = $false
            $nextSample = 1000
            do {
                $observer.Pump()
                $ms = $stopwatch.ElapsedMilliseconds
                if (!$gone -and ![EditorShutdown]::IsWindow($Window)) {
                    $gone = $true
                    "Owner HWND disappeared at ${ms}ms."
                }
                $Editor.Refresh()
                if ($Editor.HasExited) {
                    "EXIT after ${ms}ms code=$($Editor.ExitCode) destroy-event-ms=$($observer.DestroyMs) windows=$([EditorShutdown]::Windows($Editor.Id))."
                    if ($Editor.ExitCode) { throw 'Editor exited abnormally.' }
                    return
                }
                if ($ms -ge $nextSample) {
                    try {
                        $threads = @($Editor.Threads | ForEach-Object {
                            if ($_.ThreadState -eq 'Wait') { "Wait/$($_.WaitReason)" } else { [string]$_.ThreadState }
                        } | Group-Object | ForEach-Object { "$($_.Name):$($_.Count)" }) -join ','
                        $cpu = [math]::Round($Editor.TotalProcessorTime.TotalMilliseconds - $initialCpu)
                        "WAIT ${ms}ms cpu-delta=${cpu}ms threads=$threads windows=$([EditorShutdown]::Windows($Editor.Id)) destroy-event-ms=$($observer.DestroyMs)."
                    } catch [InvalidOperationException] {
                        $Editor.Refresh()
                        if (!$Editor.HasExited) { throw }
                    }
                    $nextSample = if ($nextSample -eq 1000) { 8000 } else { $nextSample + 8000 }
                }
                Start-Sleep -Milliseconds 100
            } while ($stopwatch.Elapsed.TotalSeconds -lt $ObserveSeconds)
            throw "TIMEOUT $ObserveSeconds seconds after $CloseRoute; cleanup is limited to PID $($Editor.Id) created by this run."
        } finally { $observer.Dispose() }
    }
    Use-Document $document {
        param($editor,$window)
        if ($ShutdownScenario -eq 'Normal') {
            Observe-EditorShutdown $editor $window
            return
        }
        if ($SparsePdfFixture) {
            [JueonyPortableQa.Menu]::Command($window,1041)
            $range = Wait-EditorWindow $editor '인쇄 미리보기 범위'
            if ([JueonyPortableQa.Menu]::Owner($range) -ne $window -or [JueonyPortableQa.Menu]::DialogText($range,610) -cne '1-5') {
                throw 'The fixed input did not open with the five-page range.'
            }
            End-Dialog $range 2
            Start-Sleep -Milliseconds 150
            if ([JueonyPortableQa.Menu]::Popup($window) -ne [IntPtr]::Zero) { throw 'Range cancellation opened another dialog.' }
            'PASS canceled page range before preview.'
        }
        [JueonyPortableQa.Menu]::Command($window,1041)
        if ($SparsePdfFixture) {
            $range = Wait-EditorWindow $editor '인쇄 미리보기 범위'
            if ([JueonyPortableQa.Menu]::Owner($range) -ne $window -or ![JueonyPortableQa.Menu]::SetDialogText($range,610,$SparsePdfRange)) {
                throw 'Could not enter the sparse range.'
            }
            "Entered sparse range: $SparsePdfRange"
            End-Dialog $range 1
            $order = Wait-EditorWindow $editor '인쇄할 쪽과 순서'
            if ([JueonyPortableQa.Menu]::Owner($order) -ne $window -or
                ($ReverseSparsePdf -and ![PreviewControls]::ReverseOrder($order))) { throw 'Could not set the preview order.' }
            End-Dialog $order 1
        }
        $preview = Wait-EditorWindow $editor '인쇄 미리보기'
        if ([JueonyPortableQa.Menu]::Owner($preview) -ne $window) { throw 'Wrong print preview owner.' }
        if ([InstalledLocalMenu]::ButtonEnabled($preview,587)) { throw 'Single-page preview unexpectedly enables N-up PDF copy.' }
        $modes = switch ($ShutdownScenario) { 'TwoUp' { 2 }; 'FourUp' { 4 }; 'Both' { 2;4 } }
        if ($ShutdownScenario -eq 'PreviewOnly') {
            $deadline = [DateTime]::UtcNow.AddSeconds(20)
            while (![InstalledLocalMenu]::ButtonEnabled($preview,585)) {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'Preview-only render did not finish.' }
                Start-Sleep -Milliseconds 100
            }
        }
        foreach ($mode in $modes) {
            $id = @{2=585;4=586}[$mode]
            $deadline = [DateTime]::UtcNow.AddSeconds(20)
            while (![InstalledLocalMenu]::ClickButton($preview,$id)) {
                if ([DateTime]::UtcNow -ge $deadline) { throw "Could not set ${mode}-up preview." }
                Start-Sleep -Milliseconds 100
            }
            Start-Sleep -Milliseconds 150
            while (![InstalledLocalMenu]::ButtonEnabled($preview,587)) {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'PDF copy did not become available.' }
                Start-Sleep -Milliseconds 100
            }
            if ($SparsePdfFixture) {
                $label = [JueonyPortableQa.Menu]::DialogText($preview,582)
                $expected = if ($ReverseSparsePdf) { if ($mode -eq 2) {'문서 5, 3쪽'} else {'문서 5, 3, 1쪽'} }
                    else { if ($mode -eq 2) {'문서 1, 3쪽'} else {'문서 1, 3, 5쪽'} }
                if (!$label.EndsWith($expected)) { throw "Unexpected sparse preview label: $label." }
                "PASS sparse preview label $label."
            }
            if ($mode -eq 2) {
                if (![InstalledLocalMenu]::ClickButton($preview,587)) { throw 'Could not open PDF cancel path.' }
                Select-File $editor $preview 'PDF로 내보내기' ''
                if (Get-ChildItem -LiteralPath $scratch -Filter '*.pdf') { throw 'PDF cancellation wrote an output.' }
                'PASS G127 save dialog cancellation preserved output directory.'
            }
            $output = Join-Path $scratch "preview-$mode.pdf"
            if (![InstalledLocalMenu]::ClickButton($preview,587)) { throw 'Could not open PDF copy path.' }
            Select-File $editor $preview 'PDF로 내보내기' $output
            $deadline = [DateTime]::UtcNow.AddSeconds(20)
            while (!(Test-Path -LiteralPath $output) -or ![InstalledLocalMenu]::ButtonEnabled($preview,587)) {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'Preview PDF did not publish.' }
                Start-Sleep -Milliseconds 100
            }
            $pdf = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($output))
            $boxes = [regex]::Matches($pdf,'/MediaBox\s*\[0(?:\.0)?\s+0(?:\.0)?\s+([\d.]+)\s+([\d.]+)\]')
            $sheets = if ($SparsePdfFixture -and $mode -eq 2) { 2 } else { 1 }
            $slots = @([regex]::Matches($pdf,'/P([0-3])\s+Do\b') | ForEach-Object { $_.Groups[1].Value }) -join ','
            $expectedSlots = if (!$SparsePdfFixture) { '0,1' } elseif ($mode -eq 2) { '0,1,0' } else { '0,1,2' }
            $wrongSize = @($boxes | Where-Object { [math]::Abs([double]$_.Groups[1].Value - 595.28) -gt 0.1 -or
                [math]::Abs([double]$_.Groups[2].Value - 841.89) -gt 0.1 })
            if (!$pdf.StartsWith('%PDF-') -or [regex]::Matches($pdf,'/Type\s+/Page\b').Count -ne $sheets -or
                $boxes.Count -ne $sheets -or $wrongSize.Count -or $slots -cne $expectedSlots) {
                throw "Unexpected ${mode}-up PDF A4 sheet or placed slot count."
            }
            if ($PdfInfo) {
                $info = (& $PdfInfo $output) -join "`n"
                if ($LASTEXITCODE -or $info -notmatch "(?m)^Pages:\s+$sheets\s*$") { throw 'Poppler disagreed with the PDF page count.' }
            }
            "PASS G127 ${mode}-up preview PDF saved $sheets A4 sheet(s), slots $slots, SHA-256 $((Get-FileHash -LiteralPath $output).Hash)."
        }
        if ($ShutdownScenario -eq 'Both' -and (Get-FileHash "$scratch/preview-2.pdf").Hash -eq (Get-FileHash "$scratch/preview-4.pdf").Hash) {
            throw 'Different preview arrangements yielded identical PDF bytes.'
        }
        End-Dialog $preview 2
        if ($ShutdownScenario -eq 'PreviewOnly' -and (Get-ChildItem -LiteralPath $scratch -Filter '*.pdf')) {
            throw 'Preview-only control unexpectedly wrote a PDF.'
        }
        Observe-EditorShutdown $editor $window
    }
}
foreach ($file in $protected) {
    if ((Get-FileHash -LiteralPath $file.Path).Hash -ne $file.Hash) { throw 'Protected source or profile changed.' }
}
'PASS protected synthesized inputs and profile bytes preserved.'
