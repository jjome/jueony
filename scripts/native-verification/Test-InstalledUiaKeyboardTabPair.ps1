#requires -Version 7.0
param([Parameter(Mandatory)][string]$Editor, [Parameter(Mandatory)][string]$Hwp, [Parameter(Mandatory)][string]$Hwpx)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$ast = [scriptblock]::Create((Get-Content "$root/scripts/test-native-editor-portable-install.ps1" -Raw)).Ast
foreach ($name in 'Initialize-TestMenu','Get-EffectiveLocalAppData','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow') {
    $node = $ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$true)
    . ([scriptblock]::Create($node.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony'))) { throw 'An empty disposable Known Folder is required.' }
Initialize-TestMenu
$previews = [scriptblock]::Create((Get-Content "$root/scripts/Verify-NativeInstalledPreviews.ps1" -Raw)).Ast
$selectFile = $previews.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq 'Select-File'},$true)
. ([scriptblock]::Create($selectFile.Extent.Text))
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class TabFocusProbe {
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32", SetLastError=true)] static extern bool PostMessageW(IntPtr hwnd, uint msg, UIntPtr word, IntPtr data);
    [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32", EntryPoint="SendMessageTimeoutW", SetLastError=true)]
    static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint message, UIntPtr word, IntPtr data, uint flags, uint timeout, out UIntPtr result);
    public static IntPtr TabStrip(IntPtr owner, int expectedPid) {
        IntPtr tab = FindWindowEx(owner, IntPtr.Zero, "SysTabControl32", null);
        if (tab == IntPtr.Zero || GetWindowThreadProcessId(tab, out uint pid) == 0 || pid != expectedPid)
            throw new InvalidOperationException("Owned native tab strip unavailable.");
        return tab;
    }
    public static int Selected(IntPtr owner, int expectedPid) {
        IntPtr tab = TabStrip(owner, expectedPid);
        if (SendMessageTimeout(tab, 0x130b, UIntPtr.Zero, IntPtr.Zero, 2, 1000, out UIntPtr result) == IntPtr.Zero)
            throw new InvalidOperationException("Could not query the tab selection.");
        return unchecked((int)result.ToUInt64());
    }
    public static void Key(IntPtr owner, int expectedPid, uint key) {
        IntPtr tab = TabStrip(owner, expectedPid);
        if (!PostMessageW(tab, 0x100, (UIntPtr)key, (IntPtr)1) ||
            !PostMessageW(tab, 0x101, (UIntPtr)key, new IntPtr(unchecked((int)0xC0000001))))
            throw new System.ComponentModel.Win32Exception();
    }
}
"@

function Read-PageUia([IntPtr]$Window, [int]$EditorPid) {
    $proxy = [TabFocusProbe]::FindWindowEx($Window,[IntPtr]::Zero,'Edit',$null)
    if ($proxy -eq [IntPtr]::Zero) { throw 'Page proxy HWND is unavailable.' }
    $element = [Windows.Automation.AutomationElement]::FromHandle($proxy)
    if ($element.Current.ProcessId -ne $EditorPid -or $element.Current.NativeWindowHandle -ne $proxy.ToInt32()) {
        throw 'UIA returned a provider outside the owned editor.'
    }
    $pattern = $null
    $hasValue = $element.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern,[ref]$pattern)
    [pscustomobject]@{
        Name = $element.Current.Name
        Text = if ($hasValue) { $pattern.Current.Value } else { $element.Current.Name }
        ValuePattern = $hasValue
        ReadOnly = if ($hasValue) { $pattern.Current.IsReadOnly }
        Proxy = '0x{0:x}' -f $proxy.ToInt64()
    }
}
function Wait-Page([IntPtr]$Window, [int]$EditorPid, [string]$Previous = '') {
    $deadline = [DateTime]::UtcNow.AddSeconds(4)
    do {
        $page = Read-PageUia $Window $EditorPid
        if ($page.Text -and $page.Text -cne $Previous) { return $page }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "UIA did not publish a new nonempty page. Last value: '$($page.Text)'"
}

$gui = (Resolve-Path -LiteralPath $Editor).Path
$scratch = (New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("jueony-uia-pair-" + [Guid]::NewGuid().ToString('N')))).FullName
$first = Join-Path $scratch 'source.hwp'
$second = Join-Path $scratch 'target.hwpx'
$inputs = @((Resolve-Path -LiteralPath $Hwp).Path, (Resolve-Path -LiteralPath $Hwpx).Path)
Copy-Item -LiteralPath $inputs[0] -Destination $first
Copy-Item -LiteralPath $inputs[1] -Destination $second
$hashes = (Get-FileHash -LiteralPath $inputs).Hash
if (Compare-Object $hashes (Get-FileHash -LiteralPath $first,$second).Hash) { throw 'Fixture copy mismatch.' }

# Match the G061 verifier's disposable workspace setup and Shell path.
$work = (New-Item -ItemType Directory -Force (Join-Path $profile 'Jueony/Workspaces')).FullName
'{"schema":1,"state":{"revision":1,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"합성 용지","active_thread":2,"threads":[{"id":2,"title":"합성","messages":[]}]}]}}' |
    Set-Content -LiteralPath (Join-Path $work 'workspaces.json') -Encoding utf8NoBOM

$process = Start-TestProcess $gui @($first) $scratch
try {
    $window = Wait-EditorWindow $process 'source.hwp — Jueony'
    $initial = Wait-Page $window $process.Id
    [JueonyPortableQa.Menu]::Command($window,1057)
    $picker = Wait-EditorWindow $process '문서 열기'
    if ([JueonyPortableQa.Menu]::Owner($picker) -ne $window) { throw 'Wrong file-picker owner.' }
    Start-Sleep -Milliseconds 500
    [Console]::Error.WriteLine("Shell owner=$window picker=$picker path=$second")
    Select-File $process $window '문서 열기' $second
    if ((Wait-EditorWindow $process 'target.hwpx — Jueony') -ne $window -or
        [JueonyPortableQa.Menu]::TabCount($window) -ne 2) { throw 'Two documents did not open in the same owner.' }
    $target = Wait-Page $window $process.Id $initial.Text

    $steps = foreach ($step in @(
        @{Key=0x25; Index=0; Title='source.hwp — Jueony'; Previous=$target.Text; Expected=$initial.Text},
        @{Key=0x27; Index=1; Title='target.hwpx — Jueony'; Previous=$initial.Text; Expected=$target.Text},
        @{Key=0x25; Index=0; Title='source.hwp — Jueony'; Previous=$target.Text; Expected=$initial.Text}
    )) {
        [TabFocusProbe]::Key($window,$process.Id,$step.Key)
        if ((Wait-EditorWindow $process $step.Title) -ne $window) { throw 'Tab switch changed owner HWND.' }
        $page = Wait-Page $window $process.Id $step.Previous
        $index = [TabFocusProbe]::Selected($window,$process.Id)
        if ($index -ne $step.Index -or $page.Text -cne $step.Expected -or
            $page.Text.Contains($step.Previous) -or $page.Proxy -ne $initial.Proxy) {
            throw 'The active tab and UIA page did not change together.'
        }
        [pscustomobject]@{Index=$index; Title=$step.Title; Page=$page}
    }
    if (!$process.CloseMainWindow() -or !$process.WaitForExit(5000) -or $process.ExitCode -ne 0) {
        throw 'Editor did not close normally.'
    }
    if ((Compare-Object $hashes (Get-FileHash -LiteralPath $inputs).Hash) -or
        (Compare-Object $hashes (Get-FileHash -LiteralPath $first,$second).Hash)) { throw 'A source or fixture copy changed.' }
    [pscustomobject]@{Pid=$process.Id; Owner='0x{0:x}' -f $window.ToInt64(); Steps=$steps; SourceHashes=$hashes;
        EditorSha256=(Get-FileHash -LiteralPath $gui).Hash; Exit=$process.ExitCode} | ConvertTo-Json -Compress -Depth 6
} finally { Stop-TestProcess $process; $process.Dispose() }
