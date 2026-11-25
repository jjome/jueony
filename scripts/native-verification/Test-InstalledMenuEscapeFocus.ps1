#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Editor,
    [Parameter(Mandatory)][string]$Hwp,
    [Parameter(Mandatory)][string]$Hwpx
)

$ErrorActionPreference = 'Stop'
$editor = (Resolve-Path -LiteralPath $Editor).Path
$profile = [Environment]::GetFolderPath('LocalApplicationData')
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony'))) {
    throw 'An empty disposable Windows Known Folder is required.'
}

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class MenuFocusProbe {
    [StructLayout(LayoutKind.Sequential)]
    public struct State {
        public int Size;
        public uint Flags;
        public IntPtr Active, Focus, Capture, MenuOwner, MoveSize, Caret;
        public int Left, Top, Right, Bottom;
    }
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] private static extern bool GetGUIThreadInfo(uint thread, ref State info);
    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool PostMessageW(IntPtr window, uint message, UIntPtr word, IntPtr data);
    public static State Read(IntPtr window, int expectedPid) {
        uint thread = GetWindowThreadProcessId(window, out uint pid);
        if (thread == 0 || pid != expectedPid) throw new InvalidOperationException("Unexpected window owner.");
        var state = new State { Size = Marshal.SizeOf<State>() };
        if (!GetGUIThreadInfo(thread, ref state)) throw new InvalidOperationException("Keyboard focus unavailable.");
        return state;
    }
    public static void Post(IntPtr window, int pid, uint message, uint word, int data) {
        Read(window, pid);
        if (!PostMessageW(window, message, (UIntPtr)word, (IntPtr)data))
            throw new System.ComponentModel.Win32Exception();
    }
}
"@

function Wait-MenuFocus([IntPtr]$Window, [int]$EditorPid, [scriptblock]$When) {
    $deadline = [DateTime]::UtcNow.AddSeconds(4)
    do {
        $state = [MenuFocusProbe]::Read($Window, $EditorPid)
        if (& $When $state) { return $state }
        Start-Sleep -Milliseconds 40
    } while ([DateTime]::UtcNow -lt $deadline)
    throw ('Focus condition timed out (flags={0:x}, focus={1:x}, menu={2:x}).' -f
        $state.Flags, $state.Focus.ToInt64(), $state.MenuOwner.ToInt64())
}

foreach ($fixture in @($Hwp, $Hwpx)) {
    $file = (Resolve-Path -LiteralPath $fixture).Path
    $hash = (Get-FileHash -LiteralPath $file).Hash
    $start = [Diagnostics.ProcessStartInfo]::new($editor)
    $start.UseShellExecute = $false
    $start.ArgumentList.Add($file)
    $process = [Diagnostics.Process]::Start($start)
    try {
        $deadline = [DateTime]::UtcNow.AddSeconds(10)
        do {
            $process.Refresh()
            $window = $process.MainWindowHandle
            if ($window -ne [IntPtr]::Zero -and $process.MainWindowTitle.Contains([IO.Path]::GetFileName($file))) { break }
            Start-Sleep -Milliseconds 100
        } while (!$process.HasExited -and [DateTime]::UtcNow -lt $deadline)
        if ($window -eq [IntPtr]::Zero -or !$process.MainWindowTitle.Contains([IO.Path]::GetFileName($file))) { throw 'Document editor HWND unavailable.' }

        $before = Wait-MenuFocus $window $process.Id { param($s) $s.Focus -eq $window }
        # SC_KEYMENU requests the native Edit menu mnemonic on this HWND only.
        [MenuFocusProbe]::Post($window, $process.Id, 0x112, 0xf100, [int][char]'E')
        $open = Wait-MenuFocus $window $process.Id { param($s) ($s.Flags -band 4) -and $s.MenuOwner -eq $window }
        [MenuFocusProbe]::Post($window, $process.Id, 0x100, 0x1b, 1)
        Start-Sleep -Milliseconds 250
        $firstEscape = [MenuFocusProbe]::Read($window, $process.Id)
        if ($firstEscape.Flags -band 0x1c) {
            [MenuFocusProbe]::Post($window, $process.Id, 0x100, 0x1b, 1)
        }
        $after = Wait-MenuFocus $window $process.Id { param($s) !($s.Flags -band 0x1c) -and $s.Focus -eq $window }
        $process.Refresh()
        $windowTitle = $process.MainWindowTitle
        [MenuFocusProbe]::Post($window, $process.Id, 0x10, 0, 0)
        if (!$process.WaitForExit(4000) -or $process.ExitCode -ne 0) { throw 'Editor did not exit normally.' }
        if ((Get-FileHash -LiteralPath $file).Hash -ne $hash) { throw 'The fixture changed.' }
        [pscustomobject]@{
            Format = [IO.Path]::GetExtension($file)
            Process = $process.Id
            WindowTitle = $windowTitle
            EditorHwnd = '0x{0:x}' -f $window.ToInt64()
            FocusBefore = '0x{0:x}' -f $before.Focus.ToInt64()
            MenuOwner = '0x{0:x}' -f $open.MenuOwner.ToInt64()
            MenuFlags = '0x{0:x}' -f $open.Flags
            FocusAfter = '0x{0:x}' -f $after.Focus.ToInt64()
            FlagsAfterFirstEscape = '0x{0:x}' -f $firstEscape.Flags
            FlagsAfter = '0x{0:x}' -f $after.Flags
            SourceSha256 = $hash
        } | ConvertTo-Json -Compress
    } finally {
        if (!$process.HasExited) { $process.Kill($true); $process.WaitForExit() }
        $process.Dispose()
    }
}
