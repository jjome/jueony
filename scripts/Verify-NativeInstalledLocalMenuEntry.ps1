#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$PortableTestHelper,
    [Parameter(Mandatory)][string]$InstalledEditor,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string[]]$Documents,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [Parameter(Mandatory)][string]$SearchText,
    [switch]$SkipSelectionRead,
    [string[]]$RefreshDocuments,
    [string[]]$RefreshParagraphs,
    [switch]$MixedAutoRefresh
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($MixedAutoRefresh -and ($Documents.Count -ne 2 -or @($RefreshDocuments).Count -ne 1 -or
    @($RefreshParagraphs).Count -ne 3 -or !$SkipSelectionRead)) {
    throw 'Mixed automatic refresh requires two sources, one revision, three paragraphs, and SkipSelectionRead.'
}
if (!$MixedAutoRefresh -and ($RefreshDocuments -or $RefreshParagraphs) -and
    ($Documents.Count -ne 1 -or @($RefreshDocuments).Count -ne 2 -or @($RefreshParagraphs).Count -ne 3)) {
    throw 'Automatic refresh requires one source, two revisions, and their three expected paragraphs.'
}
$ast = [scriptblock]::Create((Get-Content -LiteralPath $PortableTestHelper -Raw)).Ast
foreach ($name in 'Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow') {
    $node = $ast.Find({
        param($item)
        $item -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $item.Name -ceq $name
    }, $true)
    if (!$node) { throw "Portable test helper is missing $name." }
    . ([scriptblock]::Create($node.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
$exe = (Resolve-Path -LiteralPath $InstalledEditor).Path
if ((Get-FileHash -LiteralPath $exe).Hash -ne $EditorSha256) { throw 'Installed editor hash differs.' }
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$workspace = Join-Path (New-Item -ItemType Directory -Path (Join-Path $profile 'Jueony/Workspaces') -Force).FullName 'workspaces.json'
Initialize-TestMenu
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class InstalledLocalMenu {
    const uint WM_GETTEXT = 0x000d, WM_COMMAND = 0x0111;
    const uint LB_SETSEL = 0x0185, LB_SETCURSEL = 0x0186, LB_GETCOUNT = 0x018b;
    const int LBN_SELCHANGE = 1, FindTextControl = 1152;
    delegate bool Visit(IntPtr window, IntPtr context);
    [DllImport("user32.dll", SetLastError=true)]
    public static extern bool PostMessageW(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32.dll")]
    public static extern bool IsWindow(IntPtr window);
    [DllImport("user32.dll")] static extern bool EnumWindows(Visit visit, IntPtr context);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr window, Visit visit, IntPtr context);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern IntPtr SendMessageTimeout(IntPtr window, uint message, UIntPtr wparam, StringBuilder text,
        uint flags, uint timeout, out UIntPtr result);
    public static bool SelectOnlyRow(IntPtr dialog, int id, bool multiSelect) {
        var list = GetDlgItem(dialog, id);
        if (list == IntPtr.Zero || SendMessageW(list, LB_GETCOUNT, IntPtr.Zero, IntPtr.Zero).ToInt64() != 1) return false;
        uint message = multiSelect ? LB_SETSEL : LB_SETCURSEL;
        if (SendMessageW(list, message, new IntPtr(multiSelect ? 1 : 0), IntPtr.Zero).ToInt64() < 0) return false;
        return PostMessageW(dialog, WM_COMMAND, new IntPtr((LBN_SELCHANGE << 16) | id), list);
    }
    public static bool SelectPair(IntPtr dialog, int id, int row) {
        var list = GetDlgItem(dialog, id);
        if (list == IntPtr.Zero || SendMessageW(list, LB_GETCOUNT, IntPtr.Zero, IntPtr.Zero).ToInt64() != 2) return false;
        if (row < 0) {
            if (SendMessageW(list, LB_SETSEL, new IntPtr(1), new IntPtr(-1)).ToInt64() < 0 ||
                SendMessageW(list, 0x0190, IntPtr.Zero, IntPtr.Zero).ToInt64() != 2) return false;
        } else if (SendMessageW(list, LB_SETCURSEL, new IntPtr(row), IntPtr.Zero).ToInt64() < 0) return false;
        return PostMessageW(dialog, WM_COMMAND, new IntPtr((LBN_SELCHANGE << 16) | id), list);
    }
    public static bool ButtonEnabled(IntPtr dialog, int id) {
        var button = GetDlgItem(dialog, id);
        return button != IntPtr.Zero && IsWindowEnabled(button);
    }
    public static bool ClickButton(IntPtr dialog, int id) {
        var button = GetDlgItem(dialog, id);
        return button != IntPtr.Zero && IsWindowEnabled(button)
            && PostMessageW(dialog, WM_COMMAND, new IntPtr(id), button);
    }
    public static bool PressRadio(IntPtr dialog, int id) {
        var button = GetDlgItem(dialog, id);
        return button != IntPtr.Zero && IsWindowEnabled(button)
            && PostMessageW(button, 0x00f5, IntPtr.Zero, IntPtr.Zero);
    }
    public static bool RadioChecked(IntPtr dialog, int id) {
        var button = GetDlgItem(dialog, id);
        return button != IntPtr.Zero && SendMessageW(button, 0x00f0, IntPtr.Zero, IntPtr.Zero).ToInt64() == 1;
    }
    public static IntPtr FindSearch(uint process) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((window, _) => {
            GetWindowThreadProcessId(window, out uint pid);
            if (pid != process || GetDlgItem(window, FindTextControl) == IntPtr.Zero) return true;
            found = window;
            return false;
        }, IntPtr.Zero);
        return found;
    }
    public static bool ContainsExactChildText(IntPtr dialog, string value) {
        bool found = false;
        EnumChildWindows(dialog, (child, context) => {
            var text = new StringBuilder(256);
            found = SendMessageTimeout(child, WM_GETTEXT, (UIntPtr)text.Capacity, text, 2, 1000, out _) != IntPtr.Zero
                && text.ToString() == value;
            return !found;
        }, IntPtr.Zero);
        return found;
    }
}
'@
$entries = @(
    @{ label='PNG 그림 넣기'; title='삽입할 PNG 그림 선택'; close=0x0010; parameter=0 },
    @{ label='사용자 스타일 번호 배정…'; title='사용자 스타일 번호 배정'; close=0x0111; parameter=2 }
)
function Wait-DialogClosed([IntPtr]$Dialog) {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    while ([InstalledLocalMenu]::IsWindow($Dialog)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'Owned dialog did not close.' }
        Start-Sleep -Milliseconds 100
    }
}
function Confirm-RefreshParagraph([IntPtr]$Dialog, [string]$Expected, [switch]$Invalidate, [int]$PairRow = -1) {
    $deadline = [DateTime]::UtcNow.AddSeconds(25)
    if ($Invalidate) {
        while ([InstalledLocalMenu]::ButtonEnabled($Dialog,117)) {
            if ([DateTime]::UtcNow -ge $deadline) { throw 'The previous original remained available after replacing the linked file.' }
            Start-Sleep -Milliseconds 100
        }
    }
    while (!$(if ($PairRow -lt 0) { [InstalledLocalMenu]::SelectOnlyRow($Dialog,109,$false) }
        else { [InstalledLocalMenu]::SelectPair($Dialog,109,$PairRow) })) {
        if ([DateTime]::UtcNow -ge $deadline) { throw "A single citation did not publish. Status: $([JueonyPortableQa.Menu]::DialogText($Dialog,100))" }
        Start-Sleep -Milliseconds 100
    }
    while (![InstalledLocalMenu]::ButtonEnabled($Dialog,117)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'The refreshed original could not be bound.' }
        Start-Sleep -Milliseconds 100
    }
    if (![InstalledLocalMenu]::ClickButton($Dialog,117)) { throw 'The refreshed original could not be opened.' }
    do {
        $paragraph = [JueonyPortableQa.Menu]::DialogText($Dialog,110).Trim()
        $status = [JueonyPortableQa.Menu]::DialogText($Dialog,118)
        if ($status -like '원본 읽기 전용*' -and $paragraph -ceq $Expected) { return }
        if ([DateTime]::UtcNow -ge $deadline) { throw "Refreshed original did not match the expected paragraph: $paragraph" }
        Start-Sleep -Milliseconds 100
    } while ($true)
}
$inputs = @(Get-FileHash -LiteralPath $Documents)
foreach ($source in $(if ($MixedAutoRefresh) { $inputs[0] } else { $inputs })) {
    $extension = [IO.Path]::GetExtension($source.Path)
    $copy = Join-Path $scratch ([IO.Path]::GetFileName($source.Path))
    [IO.File]::Copy($source.Path,$copy)
    $linkedDirectory = (New-Item -ItemType Directory -Path (Join-Path $scratch "linked$extension")).FullName
    $reference = Join-Path $linkedDirectory ([IO.Path]::GetFileName($source.Path))
    [IO.File]::Copy($source.Path,$reference)
    if ($MixedAutoRefresh) {
        $neighbor = Join-Path $linkedDirectory ([IO.Path]::GetFileName($inputs[1].Path))
        [IO.File]::Copy($inputs[1].Path,$neighbor)
    }
    @{ schema=1; state=@{ revision=1; next_id=4; active_workspace=1; workspaces=@(@{
        id=1; name='합성 업무'; active_thread=2; threads=@(@{id=2; title='합성 채팅'; messages=@()});
        linked_folders=@(@{id=3; directory=('\\?\' + $linkedDirectory)})
    }) } } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $workspace -Encoding utf8NoBOM
    $workspaceHash = (Get-FileHash -LiteralPath $workspace).Hash
    $editor = Start-TestProcess $exe @($copy) $scratch
    try {
        $owner = Wait-EditorWindow $editor "$([IO.Path]::GetFileName($copy)) — Jueony"
        foreach ($entry in $entries | Where-Object { !$RefreshDocuments }) {
            [JueonyPortableQa.Menu]::Invoke($owner,$entry.label)
            $dialog = Wait-EditorWindow $editor $entry.title
            if ([JueonyPortableQa.Menu]::Owner($dialog) -ne $owner) { throw "Unexpected owner for $($entry.title)." }
            if (![InstalledLocalMenu]::PostMessageW($dialog,$entry.close,[IntPtr]$entry.parameter,[IntPtr]::Zero)) {
                throw "Could not cancel $($entry.title)."
            }
            Wait-DialogClosed $dialog
            "PASS $([IO.Path]::GetExtension($copy)) $($entry.title) opened with the editor as owner and canceled."
        }
        $needle = $SearchText
        if (!$SkipSelectionRead) {
            [JueonyPortableQa.Menu]::Invoke($owner,'본문 찾기')
            $deadline = [DateTime]::UtcNow.AddSeconds(12)
            do {
                $search = [InstalledLocalMenu]::FindSearch($editor.Id)
                if ($search -ne [IntPtr]::Zero) { break }
                if ([DateTime]::UtcNow -ge $deadline) { throw 'Editor did not open its find dialog.' }
                Start-Sleep -Milliseconds 100
            } while ($true)
            if ([JueonyPortableQa.Menu]::Owner($search) -ne $owner -or ![JueonyPortableQa.Menu]::SetDialogText($search,1152,$needle)) {
                throw 'Owned find dialog or its synthetic query is unavailable.'
            }
            if (![InstalledLocalMenu]::ClickButton($search,1) -or ![InstalledLocalMenu]::ClickButton($search,2)) {
                throw 'Find Next or Cancel could not be dispatched to its enabled control.'
            }
            Wait-DialogClosed $search
            foreach ($approve in $false,$true) {
                [JueonyPortableQa.Menu]::Invoke($owner,'선택 범위 읽기 확인')
                $consent = Wait-EditorWindow $editor '문서 읽기 승인'
                if ([JueonyPortableQa.Menu]::Owner($consent) -ne $owner) { throw 'Selection review has the wrong owner.' }
                [JueonyPortableQa.Menu]::Command($consent,$(if ($approve) { 1 } else { 2 }))
                Wait-DialogClosed $consent
                if ($approve) {
                    $result = Wait-EditorWindow $editor '문서 읽기 결과'
                    if ([JueonyPortableQa.Menu]::Owner($result) -ne $owner -or ![InstalledLocalMenu]::ContainsExactChildText($result,$needle)) {
                        throw 'Read result does not match the approved selection or editor.'
                    }
                    [JueonyPortableQa.Menu]::Command($result,2)
                    Wait-DialogClosed $result
                } elseif ([JueonyPortableQa.Menu]::FindWindow($editor.Id,'문서 읽기 결과') -ne [IntPtr]::Zero) {
                    throw 'Cancel opened a read result.'
                }
            }
            "PASS $([IO.Path]::GetExtension($copy)) local selection review canceled then approved exact synthetic text."
        }
        [JueonyPortableQa.Menu]::Invoke($owner,'참고 자료와 AI 요청')
        $browser = Wait-EditorWindow $editor '연결된 참고 문서 선택'
        if ([JueonyPortableQa.Menu]::Owner($browser) -ne $owner -or
            !$(if ($MixedAutoRefresh) { [InstalledLocalMenu]::SelectPair($browser,103,-1) }
                else { [InstalledLocalMenu]::SelectOnlyRow($browser,103,$true) })) {
            throw 'Linked source browser has the wrong owner or could not select the expected synthetic files.'
        }
        $deadline = [DateTime]::UtcNow.AddSeconds(8)
        while (![InstalledLocalMenu]::ClickButton($browser,1)) {
            if ([DateTime]::UtcNow -ge $deadline) { throw 'Linked source search stayed disabled after selecting the synthetic file.' }
            Start-Sleep -Milliseconds 100
        }
        $citation = Wait-EditorWindow $editor '참고 자료 인용문 선택'
        if ([JueonyPortableQa.Menu]::Owner($citation) -ne $owner -or
            [InstalledLocalMenu]::ButtonEnabled($citation,117) -or
            ![JueonyPortableQa.Menu]::SetDialogText($citation,107,$needle)) { throw 'Linked citation dialog began in the wrong state.' }
        if (![InstalledLocalMenu]::ClickButton($citation,108)) { throw 'Linked citation search button was unavailable.' }
        if ($RefreshDocuments) {
            $revisions = @(Get-FileHash -LiteralPath $RefreshDocuments)
            if ($MixedAutoRefresh) {
                Confirm-RefreshParagraph $citation $RefreshParagraphs[1] -PairRow 1
                Confirm-RefreshParagraph $citation $RefreshParagraphs[0] -PairRow 0
            } else { Confirm-RefreshParagraph $citation $RefreshParagraphs[0] }
            "Initial manual search and read-only original: $($RefreshParagraphs[0])"
            for ($index = 0; $index -lt $revisions.Count; $index++) {
                $change = [Diagnostics.Stopwatch]::StartNew()
                if ($MixedAutoRefresh) {
                    $staged = Join-Path $linkedDirectory 'replacement.tmp'
                    [IO.File]::Copy($revisions[$index].Path,$staged)
                    [IO.File]::Replace($staged,$reference,(Join-Path $linkedDirectory 'previous.tmp'))
                } else { [IO.File]::WriteAllBytes($reference,[IO.File]::ReadAllBytes($revisions[$index].Path)) }
                if ((Get-FileHash -LiteralPath $reference).Hash -cne $revisions[$index].Hash) { throw 'Replacement bytes differ.' }
                if ($MixedAutoRefresh) {
                    Confirm-RefreshParagraph $citation $RefreshParagraphs[2] -Invalidate -PairRow 0
                    Confirm-RefreshParagraph $citation $RefreshParagraphs[1] -PairRow 1
                    "PASS same search window published exactly two read-only originals, 303 and unchanged 202, in $($change.ElapsedMilliseconds) ms."
                } else {
                    Confirm-RefreshParagraph $citation $RefreshParagraphs[$index + 1] -Invalidate
                    "Automatic refresh $($index + 1), $($change.ElapsedMilliseconds) ms, read-only original: $($RefreshParagraphs[$index + 1])"
                }
            }
            [JueonyPortableQa.Menu]::Command($citation,2)
            Wait-DialogClosed $citation
            foreach ($title in 'OpenAI 요청','OpenAI 외부 전송 확인','OpenAI 응답','모델 키 저장') {
                if ([JueonyPortableQa.Menu]::FindWindow($editor.Id,$title) -ne [IntPtr]::Zero) {
                    throw "Unexpected model window after citation cancellation: $title"
                }
            }
            if (Test-Path -LiteralPath (Join-Path $profile 'Jueony/ModelCredentials')) { throw 'Cancellation created a credential directory.' }
            $expectedReferenceHash = $revisions[-1].Hash
            'PASS canceled before citation approval and observed no model request or key dialog.'
        } else {
            $expectedReferenceHash = $source.Hash
            $deadline = [DateTime]::UtcNow.AddSeconds(8)
            while (![InstalledLocalMenu]::SelectOnlyRow($citation,109,$false)) {
                if ([DateTime]::UtcNow -ge $deadline) {
                    throw "Expected one synthetic linked citation. Status: $([JueonyPortableQa.Menu]::DialogText($citation,100))"
                }
                Start-Sleep -Milliseconds 100
            }
            while (![InstalledLocalMenu]::ButtonEnabled($citation,117)) {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'Original preview did not bind to the selected citation.' }
                Start-Sleep -Milliseconds 100
            }
            if (![InstalledLocalMenu]::ClickButton($citation,117)) { throw 'Bound original preview button was unavailable.' }
            while ([JueonyPortableQa.Menu]::DialogText($citation,118) -notlike '원본 읽기 전용*') {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'Original preview did not switch to read-only paragraph text.' }
                Start-Sleep -Milliseconds 100
            }
            if ([JueonyPortableQa.Menu]::DialogText($citation,110) -notlike "*$needle*") { throw 'Original preview lacks the synthetic text.' }
            [JueonyPortableQa.Menu]::Command($citation,2)
            Wait-DialogClosed $citation
            "PASS $extension linked original paragraph preview opened read-only, then canceled before citation approval."
        }
        $editor.Refresh()
        if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode) { throw 'Editor did not close normally.' }
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
    if ((Get-FileHash -LiteralPath $source.Path).Hash -ne $source.Hash -or
        (Get-FileHash -LiteralPath $copy).Hash -ne $source.Hash -or
        (Get-FileHash -LiteralPath $reference).Hash -ne $expectedReferenceHash -or
        (Get-FileHash -LiteralPath $workspace).Hash -ne $workspaceHash) { throw 'A protected input or workspace changed.' }
    if ($RefreshDocuments) {
        if ($MixedAutoRefresh -and ((Get-FileHash -LiteralPath $neighbor).Hash -ne $inputs[1].Hash -or
            (Get-FileHash -LiteralPath $inputs[1].Path).Hash -ne $inputs[1].Hash)) { throw 'The unchanged source differs.' }
        foreach ($revision in $revisions) {
            if ((Get-FileHash -LiteralPath $revision.Path).Hash -cne $revision.Hash) { throw 'A revision fixture changed.' }
        }
        if ($MixedAutoRefresh) {
            'PASS editor exited 0 and protected input, revision, linked file, and profile hashes matched.'
        } else {
            'PASS editor exited 0 and original, editor copy, both revision fixtures, latest linked file, and profile hashes matched.'
        }
    }
}
