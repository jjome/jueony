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
        Proxy = '0x{0:x}' -f $proxy.ToInt64()
    }
}
function Wait-Page([IntPtr]$Window, [int]$EditorPid, [string]$Expected) {
    $deadline = [DateTime]::UtcNow.AddSeconds(4)
    do {
        $page = Read-PageUia $Window $EditorPid
        if ($page.Text.Contains($Expected)) { return $page }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "UIA did not publish '$Expected'. Last value: '$($page.Text)'"
}
$gui = (Resolve-Path -LiteralPath $Editor).Path
foreach ($case in @(@{Input=$Hwp; Expected='후속 본문'},@{Input=$Hwpx; Expected='본문 유지'})) {
    $file = (Resolve-Path -LiteralPath $case.Input).Path
    $hash = (Get-FileHash -LiteralPath $file).Hash
    $title = "$(Split-Path $file -Leaf) — Jueony"
    $process = Start-TestProcess $gui @($file) (Split-Path $gui)
    try {
        $window = Wait-EditorWindow $process $title
        $initial = Wait-Page $window $process.Id $case.Expected
        [JueonyPortableQa.Menu]::Invoke($window,'새 문서 탭')
        $deadline = [DateTime]::UtcNow.AddSeconds(4)
        do {
            $blank = Read-PageUia $window $process.Id
            $count = [JueonyPortableQa.Menu]::TabCount($window)
            if ($count -eq 2 -and !$blank.Text.Contains($case.Expected)) { break }
            Start-Sleep -Milliseconds 100
        } while ([DateTime]::UtcNow -lt $deadline)
        if ($count -ne 2 -or $blank.Text.Contains($case.Expected)) { throw 'New blank tab did not replace the UIA page.' }
        [TabFocusProbe]::Key($window,$process.Id,0x25)
        if ((Wait-EditorWindow $process $title) -ne $window) { throw 'Left changed the owner HWND.' }
        $afterLeft = Wait-Page $window $process.Id $case.Expected
        $selected = [TabFocusProbe]::Selected($window,$process.Id)
        [TabFocusProbe]::Key($window,$process.Id,0x27)
        $deadline = [DateTime]::UtcNow.AddSeconds(4)
        do {
            $afterRight = Read-PageUia $window $process.Id
            $rightIndex = [TabFocusProbe]::Selected($window,$process.Id)
            if ($rightIndex -eq 1 -and $afterRight.Text -ceq $blank.Text) { break }
            Start-Sleep -Milliseconds 100
        } while ([DateTime]::UtcNow -lt $deadline)
        [TabFocusProbe]::Key($window,$process.Id,0x25)
        if ((Wait-EditorWindow $process $title) -ne $window) { throw 'Return changed the owner HWND.' }
        $restored = Wait-Page $window $process.Id $case.Expected
        if ($selected -ne 0 -or $rightIndex -ne 1 -or [TabFocusProbe]::Selected($window,$process.Id) -ne 0 -or
            $initial.Text -cne $afterLeft.Text -or $initial.Text -cne $restored.Text -or
            $blank.Text -cne '' -or $afterRight.Text -cne '' -or
            @($initial.Proxy,$blank.Proxy,$afterLeft.Proxy,$afterRight.Proxy,$restored.Proxy |
                Select-Object -Unique).Count -ne 1) {
            throw 'UIA text and selected tab did not change together.'
        }
        if (!$process.CloseMainWindow() -or !$process.WaitForExit(5000) -or $process.ExitCode -ne 0) { throw 'Editor did not close normally.' }
        if ((Get-FileHash -LiteralPath $file).Hash -ne $hash) { throw 'The fixture changed.' }
        [pscustomobject]@{Pid=$process.Id; Hwnd='0x{0:x}' -f $window.ToInt64(); Title=$title; Count=$count;
            Before=$initial; AfterLeft=$afterLeft; AfterRight=$afterRight; Restored=$restored; Selection=@($selected,$rightIndex,0); SourceSha256=$hash} |
            ConvertTo-Json -Compress -Depth 4
    } finally {
        Stop-TestProcess $process
        $process.Dispose()
    }
}
