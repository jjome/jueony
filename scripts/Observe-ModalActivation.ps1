<#
.SYNOPSIS
    Records owner and modal activation evidence for one process (N020 comparison).

.DESCRIPTION
    Read-only. It sends no input, activates no window and reads no window title.
    Run it once while a modal dialog is open in Jueony and once while the matching
    dialog is open in Hangul 2024, then compare the two JSON files:
    the modal must be an enabled, visible popup owned by a disabled document window,
    and the last active popup of that owner must be the modal.

.EXAMPLE
    .\scripts\Observe-ModalActivation.ps1 -ProcessId (Get-Process Hwp).Id -OutFile build\n020\hangul-style.json
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][int]$ProcessId,
    [string]$OutFile
)

$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class JueonyModalProbe
{
    public delegate bool EnumProc(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc callback, IntPtr data);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr window, uint command);
    [DllImport("user32.dll")] public static extern IntPtr GetLastActivePopup(IntPtr window);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr window, StringBuilder name, int length);
    [DllImport("kernel32.dll")] public static extern bool ProcessIdToSessionId(uint process, out uint session);
    [DllImport("kernel32.dll")] public static extern IntPtr OpenProcess(uint access, bool inherit, uint process);
    [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr handle);
    [DllImport("advapi32.dll")] public static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll")] public static extern bool GetTokenInformation(IntPtr token, int kind, IntPtr data, int length, out int needed);
    [DllImport("advapi32.dll")] public static extern IntPtr GetSidSubAuthorityCount(IntPtr sid);
    [DllImport("advapi32.dll")] public static extern IntPtr GetSidSubAuthority(IntPtr sid, uint index);

    // Mandatory integrity RID such as 0x2000 for medium, or -1 when it cannot be read.
    public static long Integrity(uint process)
    {
        IntPtr handle = OpenProcess(0x1000, false, process);
        if (handle == IntPtr.Zero) return -1;
        try
        {
            IntPtr token;
            if (!OpenProcessToken(handle, 0x0008, out token)) return -1;
            IntPtr data = Marshal.AllocHGlobal(128);
            try
            {
                int needed;
                if (!GetTokenInformation(token, 25, data, 128, out needed)) return -1;
                IntPtr sid = Marshal.ReadIntPtr(data);
                byte count = Marshal.ReadByte(GetSidSubAuthorityCount(sid));
                if (count == 0) return -1;
                return (uint)Marshal.ReadInt32(GetSidSubAuthority(sid, (uint)(count - 1)));
            }
            finally { Marshal.FreeHGlobal(data); CloseHandle(token); }
        }
        finally { CloseHandle(handle); }
    }
}
'@

function Get-ProcessEvidence([uint32]$Id) {
    $session = [uint32]0
    $hasSession = [JueonyModalProbe]::ProcessIdToSessionId($Id, [ref]$session)
    [ordered]@{
        processId = $Id
        session = if ($hasSession) { $session } else { $null }
        integrity = [JueonyModalProbe]::Integrity($Id)
    }
}

$GW_OWNER = 4
$GW_ENABLEDPOPUP = 6
$foreground = [JueonyModalProbe]::GetForegroundWindow()
$windows = New-Object System.Collections.Generic.List[object]
$callback = [JueonyModalProbe+EnumProc] {
    param($window, $data)
    $owner = [uint32]0
    $thread = [JueonyModalProbe]::GetWindowThreadProcessId($window, [ref]$owner)
    if ($owner -eq $ProcessId -and [JueonyModalProbe]::IsWindowVisible($window)) {
        $class = New-Object System.Text.StringBuilder 256
        [void][JueonyModalProbe]::GetClassName($window, $class, 256)
        $windows.Add([ordered]@{
            window = $window.ToInt64()
            class = $class.ToString()
            thread = $thread
            owner = [JueonyModalProbe]::GetWindow($window, $GW_OWNER).ToInt64()
            enabled = [JueonyModalProbe]::IsWindowEnabled($window)
            enabledPopup = [JueonyModalProbe]::GetWindow($window, $GW_ENABLEDPOPUP).ToInt64()
            lastActivePopup = [JueonyModalProbe]::GetLastActivePopup($window).ToInt64()
            foreground = ($window -eq $foreground)
        })
    }
    $true
}
[void][JueonyModalProbe]::EnumWindows($callback, [IntPtr]::Zero)

$disabledOwners = @($windows | Where-Object { -not $_.enabled })
$modals = @($windows | Where-Object { $_.enabled -and $_.owner -ne 0 -and ($disabledOwners.window -contains $_.owner) })
$evidence = [ordered]@{
    observedAt = (Get-Date).ToUniversalTime().ToString('o')
    observer = Get-ProcessEvidence ([uint32]$PID)
    target = Get-ProcessEvidence ([uint32]$ProcessId)
    foregroundInTarget = [bool]($windows | Where-Object { $_.foreground })
    windows = $windows
    # The same verdict the editor applies before it lets input reach a modal.
    verdict = [ordered]@{
        disabledOwners = $disabledOwners.Count
        ownedEnabledModals = $modals.Count
        lastActivePopupIsModal = [bool]($disabledOwners | Where-Object { $modals.window -contains $_.lastActivePopup })
        foregroundIsModal = [bool]($modals | Where-Object { $_.foreground })
    }
}

$json = $evidence | ConvertTo-Json -Depth 6
if ($OutFile) {
    $directory = Split-Path -Parent $OutFile
    if ($directory -and -not (Test-Path $directory)) { New-Item -ItemType Directory -Force $directory | Out-Null }
    $json | Out-File -FilePath $OutFile -Encoding utf8
}
$json
