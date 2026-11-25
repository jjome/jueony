#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$HwpFixture,
    [Parameter(Mandatory)][string]$HwpxFixture,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [switch]$GuiSmoke,
    [switch]$ProfileSmoke,
    [switch]$TabbedPageBreakSmoke,
    [switch]$MissingWorkspaceCliRetry,
    [string]$DisposableProfileRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'Portable installation regression requires Windows.' }
if ($ProfileSmoke -and !$GuiSmoke) { throw 'Profile smoke requires GUI smoke.' }
if ($TabbedPageBreakSmoke -and !$GuiSmoke) { throw 'Tabbed page break smoke requires GUI smoke.' }
if ($MissingWorkspaceCliRetry -and $GuiSmoke) { throw 'The missing-module retry probe uses CLI smoke only.' }

function Get-LocalExistingItem([string]$Path, [switch]$Directory) {
    $full = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($Path, (Get-Location).ProviderPath))
    if ($full -notmatch '\A[A-Z]:\\' -or $full.Substring(2).Contains(':') -or
        [IO.DriveInfo]::new($full.Substring(0, 3)).DriveType -eq [IO.DriveType]::Network) {
        throw 'Test inputs must be local Windows paths.'
    }
    $current = [IO.Path]::GetPathRoot($full)
    $item = Get-Item -LiteralPath $current -Force
    foreach ($part in $full.Substring($current.Length).Split('\', [StringSplitOptions]::RemoveEmptyEntries)) {
        $current = Join-Path $current $part
        $item = Get-Item -LiteralPath $current -Force
        if ($item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw 'Test inputs must have no reparse points.'
        }
    }
    if ($item.PSIsContainer -ne [bool]$Directory) { throw "Wrong test input type: $full" }
    return $item
}

function Assert-Failure([scriptblock]$Action, [string]$Message) {
    try { $null = & $Action } catch {
        if ($_.Exception.Message -like "*$Message*") { return }
        throw
    }
    throw "Expected a failure containing: $Message"
}

function Copy-Package([string]$Source, [string]$Destination) {
    $new = New-Item -Path $Destination -ItemType Directory
    foreach ($member in Get-ChildItem -LiteralPath $Source -File -Force) {
        [IO.File]::Copy($member.FullName, (Join-Path $new.FullName $member.Name))
    }
}

function Start-TestProcess([string]$Executable, [string[]]$Arguments, [string]$Directory, [switch]$Capture) {
    $start = [Diagnostics.ProcessStartInfo]::new($Executable)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $Directory
    $start.Environment['PATH'] = "$(Join-Path $env:SystemRoot 'System32');$env:SystemRoot"
    $start.RedirectStandardOutput = $Capture.IsPresent
    $start.RedirectStandardError = $Capture.IsPresent
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    return [Diagnostics.Process]::Start($start)
}

function Stop-TestProcess([Diagnostics.Process]$Process) {
    # Stop the exact process created for this regression, including its own children.
    if (!$Process.HasExited) {
        try { $Process.Kill($true) } catch [InvalidOperationException] { if (!$Process.HasExited) { throw } }
        if (!$Process.WaitForExit(5000)) { throw 'The test-owned child did not exit after termination.' }
    }
}

function Assert-InstalledCli($Install, [string[]]$Documents, [string]$Directory, [switch]$Report) {
    if (!$Install.CommandLineExecutable) { throw 'The test requires a package with the CLI.' }
    foreach ($document in $Documents) {
        $cli = Start-TestProcess $Install.CommandLineExecutable @('inspect', $document) $Directory -Capture
        try {
            $output = $cli.StandardOutput.ReadToEndAsync()
            $diagnostics = $cli.StandardError.ReadToEndAsync()
            if (!$cli.WaitForExit(20000)) { throw 'The packaged CLI did not respond in 20 seconds.' }
            if ($cli.ExitCode -ne 0) { throw "Packaged CLI failed ($($cli.ExitCode)): $($diagnostics.GetAwaiter().GetResult())" }
            $result = $output.GetAwaiter().GetResult() | ConvertFrom-Json
            $format = [IO.Path]::GetExtension($document).TrimStart('.').ToLowerInvariant()
            if ($result.format -cne $format -or $result.page_count -lt 1) { throw "Unexpected installed CLI response for $format." }
            Write-Host "Installed $($Install.Version) CLI inspected $format ($($result.page_count) pages)."
            if ($Report) { $result }
        } finally { Stop-TestProcess $cli; $cli.Dispose() }
    }
}

function Assert-InstalledGui($Install, [string]$Document, [string]$Directory, [scriptblock]$CheckWindow) {
    $gui = Start-TestProcess $Install.EditorExecutable @($Document) $Directory
    try {
        $title = "$(Split-Path -Leaf $Document) — Jueony"
        $deadline = [DateTime]::UtcNow.AddSeconds(20)
        do {
            if ($gui.HasExited) { throw "Installed GUI exited early: $($gui.ExitCode)" }
            $gui.Refresh()
            if (($gui.MainWindowHandle -ne [IntPtr]::Zero) -and $gui.MainWindowTitle -ceq $title) {
                if ($CheckWindow) { & $CheckWindow $gui.MainWindowHandle }
                if (!$gui.CloseMainWindow() -or !$gui.WaitForExit(5000) -or $gui.ExitCode -ne 0) {
                    throw 'Installed editor did not close its synthetic document normally.'
                }
                return
            }
            Start-Sleep -Milliseconds 50
        } while ([DateTime]::UtcNow -lt $deadline)
        $gui.Refresh()
        throw ('Installed GUI did not show the synthetic document title in 20 seconds. Executable: "{0}" Document: "{1}" Handle: {2} Expected: "{3}" Observed: "{4}"' -f
            $Install.EditorExecutable, $Document, $gui.MainWindowHandle, $title, $gui.MainWindowTitle)
    } finally { Stop-TestProcess $gui; $gui.Dispose() }
}

function Initialize-TestMenu {
    if (!('JueonyPortableQa.Menu' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
namespace JueonyPortableQa {
    public static class Menu {
        delegate bool VisitWindow(IntPtr window, IntPtr context);
        [DllImport("user32.dll")] static extern IntPtr GetMenu(IntPtr window);
        [DllImport("user32.dll")] static extern IntPtr GetSubMenu(IntPtr menu, int position);
        [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr menu);
        [DllImport("user32.dll")] static extern uint GetMenuItemID(IntPtr menu, int position);
        [DllImport("user32.dll")] static extern uint GetMenuState(IntPtr menu, uint item, uint flags);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern int GetMenuString(IntPtr menu, uint position, StringBuilder text, int size, uint flags);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern bool PostMessage(IntPtr window, uint message, UIntPtr command, IntPtr data);
        [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr window, uint relation);
        [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr dialog, int id);
        [DllImport("user32.dll")] static extern bool EnumWindows(VisitWindow visit, IntPtr context);
        [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, VisitWindow visit, IntPtr context);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder title, int size);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string className, string title);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern IntPtr SendMessageTimeout(IntPtr window, uint message, UIntPtr parameter,
            string text, uint flags, uint timeout, out UIntPtr result);
        [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageTimeoutW", ExactSpelling = true)]
        static extern IntPtr ReadWindowText(IntPtr window, uint message, UIntPtr parameter,
            StringBuilder text, uint flags, uint timeout, out UIntPtr result);

        static uint Find(IntPtr menu, string label) {
            int count = GetMenuItemCount(menu);
            for (int position = 0; position < count; position++) {
                var text = new StringBuilder(256);
                GetMenuString(menu, (uint)position, text, text.Capacity, 0x400);
                uint id = GetMenuItemID(menu, position);
                if (id != uint.MaxValue && text.ToString().Split('\t')[0].Replace("&", "") == label)
                    return id;
                IntPtr submenu = GetSubMenu(menu, position);
                if (submenu != IntPtr.Zero) {
                    uint child = Find(submenu, label);
                    if (child != uint.MaxValue) return child;
                }
            }
            return uint.MaxValue;
        }

        public static void Invoke(IntPtr window, string label) {
            uint command = Find(GetMenu(window), label);
            if (command == uint.MaxValue)
                throw new InvalidOperationException("Could not invoke menu command: " + label);
            Command(window, command);
        }

        public static uint CommandId(IntPtr window, string label) {
            return Find(GetMenu(window), label);
        }

        static uint FindState(IntPtr menu, uint command) {
            int count = GetMenuItemCount(menu);
            for (int position = 0; position < count; position++) {
                if (GetMenuItemID(menu, position) == command)
                    return GetMenuState(menu, (uint)position, 0x400);
                uint state = FindState(GetSubMenu(menu, position), command);
                if (state != uint.MaxValue) return state;
            }
            return uint.MaxValue;
        }

        public static bool IsCommandEnabled(IntPtr window, uint command) {
            uint state = FindState(GetMenu(window), command);
            return state != uint.MaxValue && (state & 3) == 0;
        }

        public static void Command(IntPtr window, uint command) {
            if (!PostMessage(window, 0x111, (UIntPtr)command, IntPtr.Zero))
                throw new InvalidOperationException("Could not send dialog command: " + command);
        }

        public static IntPtr Popup(IntPtr owner) {
            IntPtr popup = GetWindow(owner, 6);
            return popup == owner ? IntPtr.Zero : popup;
        }

        public static IntPtr Owner(IntPtr window) { return GetWindow(window, 4); }

        public static IntPtr FindWindow(uint processId, string title) {
            IntPtr found = IntPtr.Zero;
            EnumWindows((window, context) => {
                GetWindowThreadProcessId(window, out uint owner);
                if (owner != processId) return true;
                var text = new StringBuilder(256);
                GetWindowText(window, text, text.Capacity);
                if (text.ToString() != title) return true;
                found = window;
                return false;
            }, IntPtr.Zero);
            return found;
        }

        public static bool SetFilename(IntPtr dialog, string filename) {
            IntPtr field = IntPtr.Zero;
            EnumChildWindows(dialog, (window, context) => {
                var name = new StringBuilder(64);
                GetClassName(window, name, name.Capacity);
                if (name.ToString() != "Edit") return true;
                field = window;
                return false;
            }, IntPtr.Zero);
            return field != IntPtr.Zero &&
                SendMessageTimeout(field, 0x000c, UIntPtr.Zero, filename, 2, 1000, out _) != IntPtr.Zero;
        }

        public static int TabCount(IntPtr owner) {
            IntPtr strip = FindWindowEx(owner, IntPtr.Zero, "SysTabControl32", null);
            if (strip == IntPtr.Zero ||
                SendMessageTimeout(strip, 0x1304, UIntPtr.Zero, null, 2, 1000, out UIntPtr count) == IntPtr.Zero)
                return -1;
            return (int)count.ToUInt32();
        }

        public static bool SetDialogText(IntPtr dialog, int id, string text) {
            IntPtr field = GetDlgItem(dialog, id);
            return field != IntPtr.Zero &&
                SendMessageTimeout(field, 0x000c, UIntPtr.Zero, text, 2, 1000, out _) != IntPtr.Zero;
        }

        public static string DialogText(IntPtr dialog, int id) {
            var text = new StringBuilder(512);
            IntPtr field = GetDlgItem(dialog, id);
            if (field != IntPtr.Zero)
                ReadWindowText(field, 0x000d, (UIntPtr)text.Capacity, text, 2, 1000, out _);
            return text.ToString();
        }

        public static string WorkspaceListEntry(IntPtr dialog, uint row) {
            var text = new StringBuilder(1024);
            IntPtr list = GetDlgItem(dialog, 300);
            if (list != IntPtr.Zero)
                ReadWindowText(list, 0x0189, (UIntPtr)row, text, 2, 1000, out _);
            return text.ToString();
        }
    }
}
'@
    }
}

function Invoke-ViewProfileSmoke($Install, [string]$Document, [string]$Directory, [string]$KnownProfile) {
    $folder = Join-Path $KnownProfile 'Jueony/ViewPreferences'
    if (Test-Path -LiteralPath $folder) { throw 'Choose a profile without an existing view snapshot.' }
    $null = New-Item -Path $folder -ItemType Directory -Force
    $file = Join-Path $folder 'view-preferences.json'
    '{"schema":1,"generation":7,"view":{"mode":"percent","percent":137}}' |
        Set-Content -LiteralPath $file -Encoding utf8NoBOM -NoNewline
    Assert-InstalledGui $Install $Document $Directory {
        param([IntPtr]$Window)
        [JueonyPortableQa.Menu]::Invoke($Window, '실제 크기')
        [JueonyPortableQa.Menu]::Invoke($Window, '현재 배율을 시작 보기로 저장')
        $deadline = [DateTime]::UtcNow.AddSeconds(10)
        do {
            $state = Get-Content -LiteralPath $file -Raw | ConvertFrom-Json
            if ($state.schema -eq 1 -and $state.generation -eq 8 -and $state.view.mode -ceq 'actual_size') { return }
            Start-Sleep -Milliseconds 100
        } while ([DateTime]::UtcNow -lt $deadline)
        throw "The view snapshot did not advance to generation 8. Last observed generation: $($state.generation)."
    }
    Copy-Item -LiteralPath $file -Destination (Join-Path $Directory 'saved-view-profile.json')
}

function Invoke-WorkspaceProfileSmoke($Install, [string]$Document, [string]$Directory, [string]$KnownProfile) {
    $folder = Join-Path $KnownProfile 'Jueony/Workspaces'
    if (Test-Path -LiteralPath $folder) { throw 'Choose a profile without an existing workspace snapshot.' }
    $null = New-Item -Path $folder -ItemType Directory -Force
    $file = Join-Path $folder 'workspaces.json'
    '{"schema":1,"state":{"revision":7,"next_id":3,"active_workspace":1,"workspaces":[{"id":1,"name":"이전 업무","active_thread":2,"threads":[{"id":2,"title":"이전 채팅","messages":[{"role":"user","text":"합성 메시지"}]}]}]}}' |
        Set-Content -LiteralPath $file -Encoding utf8NoBOM -NoNewline
    Assert-InstalledGui $Install $Document $Directory {
        param([IntPtr]$Window)
        [JueonyPortableQa.Menu]::Invoke($Window, '업무와 채팅 관리')
        $deadline = [DateTime]::UtcNow.AddSeconds(10)
        do {
            $dialog = [JueonyPortableQa.Menu]::Popup($Window)
            if ($dialog -ne [IntPtr]::Zero) { break }
            Start-Sleep -Milliseconds 100
        } while ([DateTime]::UtcNow -lt $deadline)
        if ($dialog -eq [IntPtr]::Zero) { throw 'The workspace dialog did not open.' }
        try {
            $entry = [JueonyPortableQa.Menu]::WorkspaceListEntry($dialog, 0)
            if (!$entry.StartsWith('이전 업무', [StringComparison]::Ordinal)) {
                throw "The workspace dialog did not show the schema 1 entry. Observed: $entry"
            }
            Write-Host "Opened schema 1 workspace: $entry"
            # Workspace name, rename, and cancel are the installed dialog's control IDs.
            if (![JueonyPortableQa.Menu]::SetDialogText($dialog, 302, '저장한 업무')) {
                throw 'The workspace name field was unavailable.'
            }
            [JueonyPortableQa.Menu]::Command($dialog, 305)
            $deadline = [DateTime]::UtcNow.AddSeconds(10)
            do {
                $state = Get-Content -LiteralPath $file -Raw | ConvertFrom-Json
                $workspace = $state.state.workspaces[0]
                if ($state.schema -eq 1 -and $state.state.revision -eq 8 -and
                    $workspace.name -ceq '저장한 업무' -and $workspace.threads[0].messages[0].text -ceq '합성 메시지') {
                    return
                }
                Start-Sleep -Milliseconds 100
            } while ([DateTime]::UtcNow -lt $deadline)
            $status = [JueonyPortableQa.Menu]::DialogText($dialog, 311)
            throw "The workspace snapshot did not advance to revision 8. Last observed revision: $($state.state.revision). Dialog status: $status"
        } finally {
            [JueonyPortableQa.Menu]::Command($dialog, 2)
            $deadline = [DateTime]::UtcNow.AddSeconds(5)
            while ([JueonyPortableQa.Menu]::Popup($Window) -ne [IntPtr]::Zero) {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'The workspace dialog did not close.' }
                Start-Sleep -Milliseconds 100
            }
        }
    }
    Copy-Item -LiteralPath $file -Destination (Join-Path $Directory 'saved-workspace-profile.json')
}

function Wait-EditorWindow([Diagnostics.Process]$Process, [string]$Title) {
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    do {
        $window = [JueonyPortableQa.Menu]::FindWindow($Process.Id, $Title)
        if ($window -ne [IntPtr]::Zero) { return $window }
        if ($Process.HasExited) { throw "The editor exited before opening '$Title'." }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "The editor did not open '$Title'."
}

function Save-TestDocument([IntPtr]$Window, [Diagnostics.Process]$Process, [string]$Output) {
    [JueonyPortableQa.Menu]::Invoke($Window, '새 이름으로 저장')
    $dialog = Wait-EditorWindow $Process '새 파일로 저장'
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    while (![JueonyPortableQa.Menu]::SetFilename($dialog, $Output)) {
        if ([DateTime]::UtcNow -ge $deadline) { throw 'The save filename field was unavailable.' }
        Start-Sleep -Milliseconds 100
    }
    [JueonyPortableQa.Menu]::Command($dialog, 1) # IDOK publishes the selected new path.
    $null = Wait-EditorWindow $Process "$([IO.Path]::GetFileName($Output)) — Jueony"
}

function Assert-WindowTabCount([IntPtr]$Window, [int]$Expected) {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $count = [JueonyPortableQa.Menu]::TabCount($Window)
        if ($count -eq $Expected) { return }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "Expected $Expected editor tabs, observed $count."
}

function Invoke-TabbedPageBreakSmoke($Install, [string]$Document, [string]$Directory) {
    $editor = Start-TestProcess $Install.EditorExecutable @($Document) $Directory
    try {
        $title = "$([IO.Path]::GetFileName($Document)) — Jueony"
        $window = Wait-EditorWindow $editor $title
        Assert-WindowTabCount $window 1
        [JueonyPortableQa.Menu]::Invoke($window, '새 문서 탭')
        Assert-WindowTabCount $window 2
        $null = Wait-EditorWindow $editor 'Jueony'
        [JueonyPortableQa.Menu]::Invoke($window, '쪽 나누기')
        $output = Join-Path $Directory '탭 쪽 나누기.hwpx'
        Save-TestDocument $window $editor $output
        $result = Assert-InstalledCli $Install @($output) $Directory -Report
        if ($result.page_count -ne 2) { throw 'The saved blank tab did not contain exactly two pages after page break.' }
        [JueonyPortableQa.Menu]::Invoke($window, '현재 문서 탭 닫기')
        Assert-WindowTabCount $window 1
        $null = Wait-EditorWindow $editor $title
        if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) {
            throw 'The tabbed editor did not close normally.'
        }
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
}

function Invoke-RecoveryProfileSmoke($Install, [string]$Document, [string]$Directory, [string]$KnownProfile) {
    $folder = Join-Path $KnownProfile 'Jueony/NativeRecovery'
    $null = New-Item -Path $folder -ItemType Directory -Force
    if (@(Get-ChildItem -LiteralPath $folder -Filter 'draft-*.snapshot' -Force).Count) {
        throw 'Choose a profile without existing recovery drafts.'
    }
    $key = '0123456789ABCDEFGHIJKLMN'
    $fixture = Join-Path $folder "draft-$key.snapshot"
    $payload = [IO.File]::ReadAllBytes($Document)
    # Schema 1 encodes an HWPX draft with a document ID and revision, then the digest and payload.
    $header = [byte[]]::new(60)
    [Text.Encoding]::ASCII.GetBytes('JUEONYRC').CopyTo($header, 0)
    $header[8] = 1
    $header[10] = 2
    [Text.Encoding]::ASCII.GetBytes($key).CopyTo($header, 12)
    [BitConverter]::GetBytes([uint64]1).CopyTo($header, 36)
    [BitConverter]::GetBytes([uint64]7).CopyTo($header, 44)
    [BitConverter]::GetBytes([uint64]$payload.Length).CopyTo($header, 52)
    $digest = [Security.Cryptography.SHA256]::HashData([byte[]]($header + $payload))
    [IO.File]::WriteAllBytes($fixture, [byte[]]($header + $digest + $payload))
    $before = (Get-FileHash -LiteralPath $fixture).Hash
    $editor = Start-TestProcess $Install.EditorExecutable @() $Directory
    try {
        $prompt = Wait-EditorWindow $editor 'Jueony 자동 복구'
        $owner = [JueonyPortableQa.Menu]::Owner($prompt)
        if ($owner -eq [IntPtr]::Zero) { throw 'The recovery prompt has no owner.' }
        [JueonyPortableQa.Menu]::Command($prompt, 6) # IDYES restores an untitled draft.
        $deadline = [DateTime]::UtcNow.AddSeconds(10)
        while ([JueonyPortableQa.Menu]::FindWindow($editor.Id, 'Jueony 자동 복구') -ne [IntPtr]::Zero) {
            if ([DateTime]::UtcNow -ge $deadline) { throw 'The recovery prompt did not close.' }
            Start-Sleep -Milliseconds 100
        }
        $output = Join-Path $Directory '복구 검수.hwpx'
        Save-TestDocument $owner $editor $output
        $source = Assert-InstalledCli $Install @($Document) $Directory -Report
        $restored = Assert-InstalledCli $Install @($output) $Directory -Report
        if (($source | ConvertTo-Json -Depth 10 -Compress) -cne ($restored | ConvertTo-Json -Depth 10 -Compress)) {
            throw 'The saved recovery document differs from the source in CLI inspection.'
        }
        if ((Get-FileHash -LiteralPath $fixture).Hash -cne $before) { throw 'The recovery fixture changed.' }
        if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode -ne 0) {
            throw 'The recovered editor did not close normally.'
        }
    } finally { Stop-TestProcess $editor; $editor.Dispose() }
}

function Get-EffectiveLocalAppData {
    if (!('JueonyPortableQa.KnownFolder' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace JueonyPortableQa {
    public static class KnownFolder {
        [DllImport("shell32.dll", ExactSpelling = true)]
        private static extern int SHGetKnownFolderPath(ref Guid id, uint flags, IntPtr token, out IntPtr result);

        public static string LocalAppData() {
            var id = new Guid("F1B32785-6FBA-4FCF-9D55-7B8E7F157091");
            IntPtr result = IntPtr.Zero;
            try {
                Marshal.ThrowExceptionForHR(SHGetKnownFolderPath(ref id, 0, IntPtr.Zero, out result));
                return Marshal.PtrToStringUni(result);
            } finally { Marshal.FreeCoTaskMem(result); }
        }
    }
}
'@
    }
    return [JueonyPortableQa.KnownFolder]::LocalAppData()
}

function Test-ReparseRejection([string]$Target, [string]$Alias, [scriptblock]$Probe) {
    try { $null = New-Item -Path $Alias -ItemType Junction -Target $Target } catch {
        $exception = $_.Exception
        if ($exception -is [UnauthorizedAccessException] -or
            ($exception -is [ComponentModel.Win32Exception] -and $exception.NativeErrorCode -in @(5, 1314))) {
            Write-Host 'Windows junction creation is unavailable in this test environment.'
            return 'NOT_RUN'
        }
        throw
    }
    & $Probe
    if (!(Get-Item -LiteralPath $Alias -Force).Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw 'The reparse fixture was replaced.'
    }
    return 'PASS'
}

$installer = Join-Path $PSScriptRoot 'Install-NativeEditorPortable.ps1'
$verify = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$package = & $verify -VerifyDirectory $PackageDirectory -ExpectedManifestSha256 $ExpectedManifestSha256
$scratch = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($ScratchDirectory, (Get-Location).ProviderPath))
if ($scratch -notmatch '\A[A-Z]:\\' -or $scratch.Substring(2).Contains(':')) { throw 'Choose a new local test folder.' }
$parent = [IO.Path]::GetDirectoryName($scratch)
if (!$parent) { throw 'Choose a new local test folder.' }
$null = Get-LocalExistingItem $parent -Directory
if ((Test-Path -LiteralPath $scratch) -or $scratch.StartsWith($package.Directory + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose a new test folder outside the verified input package.'
}
if ($GuiSmoke) {
    if (!$DisposableProfileRoot) { throw 'GUI smoke requires an explicit disposable profile root.' }
    $profile = Get-LocalExistingItem $DisposableProfileRoot -Directory
    $knownProfile = Get-EffectiveLocalAppData
    $prefix = $profile.FullName + '\'
    if (!$knownProfile -or
        (!$knownProfile.Equals($profile.FullName, [StringComparison]::OrdinalIgnoreCase) -and
         !$knownProfile.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase))) {
        throw 'GUI smoke requires the Windows Known Folder inside the explicit disposable profile.'
    }
    $null = Get-LocalExistingItem $knownProfile -Directory
    if (Test-Path -LiteralPath (Join-Path $knownProfile 'Jueony')) {
        throw 'GUI smoke requires an empty Jueony profile.'
    }
}
$inputs = @(Get-LocalExistingItem $HwpFixture; Get-LocalExistingItem $HwpxFixture)
if ($inputs[0].Extension -ine '.hwp' -or $inputs[1].Extension -ine '.hwpx') { throw 'Provide synthetic HWP and HWPX fixtures.' }
New-Item -Path $scratch -ItemType Directory | Out-Null
$root = Join-Path $scratch '설치 폴더'
$documentsDirectory = Join-Path $scratch '합성 문서'
New-Item -Path $root, $documentsDirectory -ItemType Directory | Out-Null
$neighbor = Join-Path $root '기존 사용자 데이터.txt'
'Existing adjacent data.' | Set-Content -LiteralPath $neighbor
$neighborHash = (Get-FileHash -LiteralPath $neighbor -Algorithm SHA256).Hash
$docs = @(
    foreach ($fixture in $inputs) {
        $copy = Join-Path $documentsDirectory ('테스트 문서' + $fixture.Extension.ToLowerInvariant())
        [IO.File]::Copy($fixture.FullName, $copy)
        $copy
    }
)
$originalDocuments = Get-FileHash -LiteralPath $docs -Algorithm SHA256
$older = & $installer -PackageDirectory $package.Directory -ExpectedManifestSha256 $ExpectedManifestSha256 -InstallRoot $root
$null = & $verify -VerifyDirectory $older.Directory -ExpectedManifestSha256 $older.ManifestSha256
Assert-InstalledCli $older $docs $scratch
Assert-Failure { & $installer -PackageDirectory $package.Directory -ExpectedManifestSha256 $ExpectedManifestSha256 -InstallRoot $root } 'destination already exists'
Assert-Failure { & $installer -PackageDirectory $package.Directory -ExpectedManifestSha256 ('0' * 64) -InstallRoot $root } 'differs from the expected digest'

# Keep the real executables and provenance. Change only the test version label in a local copy.
$upgrade = Join-Path $scratch '새 버전 입력'
Copy-Package $package.Directory $upgrade
$upgradeManifest = Join-Path $upgrade 'package.json'
$manifest = Get-Content -LiteralPath $upgradeManifest -Raw | ConvertFrom-Json -AsHashtable
$upgradeVersion = ($package.Version.Split('-')[0]) + '-install.qa.2026'
if ($upgradeVersion -ceq $package.Version) { $upgradeVersion += '.2' }
$manifest['appVersion'] = $upgradeVersion
$manifest | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $upgradeManifest -Encoding utf8NoBOM
$upgradeSha = (Get-FileHash -LiteralPath $upgradeManifest -Algorithm SHA256).Hash.ToLowerInvariant()
$null = & $verify -VerifyDirectory $upgrade -ExpectedManifestSha256 $upgradeSha
$newVersion = Join-Path $root ('Jueony-{0}-win-x64' -f $upgradeVersion)
if ($MissingWorkspaceCliRetry) {
    $module = 'jueony-workspace.exe'
    if (!$manifest['includesWorkspaceCommandLine']) { throw "The selected kit must declare $module." }
    $modulePath = Join-Path $upgrade $module
    $held = Join-Path $scratch $module
    [IO.File]::Move($modulePath, $held)
    Assert-Failure { & $installer -PackageDirectory $upgrade -ExpectedManifestSha256 $upgradeSha -InstallRoot $root } 'file inventory differs from the declared payload'
    if ((Test-Path -LiteralPath $newVersion) -or
        @(Get-ChildItem -LiteralPath $root -Force -Filter '.jueony-install-*').Count) {
        throw 'A missing module left a published version or staging content.'
    }
    $null = & $verify -VerifyDirectory $older.Directory -ExpectedManifestSha256 $older.ManifestSha256
    [IO.File]::Move($held, $modulePath)
    $newer = & $installer -PackageDirectory $upgrade -ExpectedManifestSha256 $upgradeSha -InstallRoot $root
    $null = & $verify -VerifyDirectory $newer.Directory -ExpectedManifestSha256 $upgradeSha
    $null = & $verify -VerifyDirectory $older.Directory -ExpectedManifestSha256 $older.ManifestSha256
    Assert-InstalledCli $newer $docs $scratch
    if ((Compare-Object $originalDocuments (Get-FileHash -LiteralPath $docs -Algorithm SHA256) -Property Path,Hash) -or
        (Get-FileHash -LiteralPath $neighbor -Algorithm SHA256).Hash -cne $neighborHash -or
        @(Get-ChildItem -LiteralPath $root -Force -Filter '.jueony-install-*').Count) {
        throw 'Retry changed adjacent data or left staging content.'
    }
    [pscustomobject]@{
        Result = 'PASS'
        MissingModule = $module
        Rejection = 'Package file inventory differs from the declared payload.'
        PreviousVersion = $older.Directory
        InstalledVersion = $newer.Directory
        ManifestSha256 = $newer.ManifestSha256
    }
    return
}
'Existing path with the new version name.' | Set-Content -LiteralPath $newVersion
$collisionHash = (Get-FileHash -LiteralPath $newVersion -Algorithm SHA256).Hash
Assert-Failure { & $installer -PackageDirectory $upgrade -ExpectedManifestSha256 $upgradeSha -InstallRoot $root } 'destination already exists'
if ((Get-FileHash -LiteralPath $newVersion -Algorithm SHA256).Hash -cne $collisionHash) { throw 'Existing file destination changed.' }
[IO.File]::Delete($newVersion)

$tampered = Join-Path $scratch '변조 입력'
Copy-Package $upgrade $tampered
'Tampered in test scratch.' | Set-Content -LiteralPath (Join-Path $tampered 'THIRD_PARTY_NOTICES.md')
Assert-Failure { & $installer -PackageDirectory $tampered -ExpectedManifestSha256 $upgradeSha -InstallRoot $root } 'file differs from the manifest'
if (Test-Path -LiteralPath $newVersion) { throw 'A tampered package published a version folder.' }

$publisher = @(Select-String -LiteralPath $installer -Pattern '^\s*\[IO\.Directory\]::Move\(')
if ($publisher.Count -ne 1) { throw 'The test could not identify the atomic installation publication line.' }
$pauseScript = Join-Path $scratch 'pause-before-publish.ps1'
@'
param($Installer, [int]$PublishLine, $Package, $Digest, $Root, $Signal)
$ErrorActionPreference = 'Stop'
$env:JUEONY_INSTALL_TEST_SIGNAL = $Signal
$null = Set-PSBreakpoint -Script $Installer -Line $PublishLine -Action {
    [IO.File]::WriteAllText($env:JUEONY_INSTALL_TEST_SIGNAL, 'Verified staging before atomic publish.')
    Start-Sleep -Seconds 30
}
& $Installer -PackageDirectory $Package -ExpectedManifestSha256 $Digest -InstallRoot $Root
'@ | Set-Content -LiteralPath $pauseScript -Encoding utf8NoBOM
$signal = Join-Path $scratch 'publication-paused'
$pwsh = (Get-Process -Id $PID).Path
$process = Start-TestProcess $pwsh @('-NoProfile', '-NonInteractive', '-File', $pauseScript, $installer,
    [string]$publisher[0].LineNumber, $upgrade, $upgradeSha, $root, $signal) $scratch
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(60)
    while (!(Test-Path -LiteralPath $signal)) {
        if ($process.HasExited) { throw "Update child exited before its verified stage: $($process.ExitCode)" }
        if ([DateTime]::UtcNow -ge $deadline) { throw 'The update did not reach its publication pause in 60 seconds.' }
        Start-Sleep -Milliseconds 25
    }
    Stop-TestProcess $process
} finally { Stop-TestProcess $process; $process.Dispose() }

$staged = @(Get-ChildItem -LiteralPath $root -Directory -Force -Filter '.jueony-install-*')
if ($staged.Count -ne 1 -or (Test-Path -LiteralPath $newVersion)) {
    throw 'Interrupted update changed the published versions.'
}
$null = & $verify -VerifyDirectory $staged[0].FullName -ExpectedManifestSha256 $upgradeSha
$orphan = $staged[0].FullName
$orphanMarker = Join-Path $orphan 'unmanaged-retry-sentinel.bin'
[IO.File]::WriteAllBytes($orphanMarker, [byte[]]@(0, 13, 10, 255))
$orphanBefore = @(Get-ChildItem -LiteralPath $orphan -Force -File | Get-FileHash -Algorithm SHA256)
$null = & $verify -VerifyDirectory $older.Directory -ExpectedManifestSha256 $older.ManifestSha256
Assert-InstalledCli $older $docs $scratch

$newer = & $installer -PackageDirectory $upgrade -ExpectedManifestSha256 $upgradeSha -InstallRoot $root
$remainingStages = @(Get-ChildItem -LiteralPath $root -Directory -Force -Filter '.jueony-install-*')
if ($remainingStages.Count -ne 1 -or $remainingStages[0].FullName -cne $orphan) {
    throw 'Retry removed the interrupted stage or left another temporary stage.'
}
$orphanAfter = @(Get-ChildItem -LiteralPath $orphan -Force -File | Get-FileHash -Algorithm SHA256)
if (Compare-Object $orphanBefore $orphanAfter -Property Path,Hash) {
    throw 'Retry changed files in the interrupted stage.'
}
$null = & $verify -VerifyDirectory $newer.Directory -ExpectedManifestSha256 $upgradeSha
$null = & $verify -VerifyDirectory $older.Directory -ExpectedManifestSha256 $older.ManifestSha256
Assert-InstalledCli $newer $docs $scratch
$guiStatus = 'NOT_RUN'
$viewStatus = 'NOT_RUN'
$workspaceStatus = 'NOT_RUN'
$recoveryStatus = 'NOT_RUN'
$tabStatus = 'NOT_RUN'
if ($GuiSmoke) {
    foreach ($document in $docs) { Assert-InstalledGui $older $document $scratch; Assert-InstalledGui $newer $document $scratch }
    $guiStatus = 'PASS'
    if ($TabbedPageBreakSmoke -or $ProfileSmoke) { Initialize-TestMenu }
    if ($TabbedPageBreakSmoke) {
        Invoke-TabbedPageBreakSmoke $newer $docs[1] $scratch
        $tabStatus = 'PASS'
    }
    if ($ProfileSmoke) {
        $profileErrors = @()
        try {
            Invoke-ViewProfileSmoke $newer $docs[1] $scratch $knownProfile
            $viewStatus = 'PASS'
        } catch { $profileErrors += "View profile: $($_.Exception.Message)" }
        try {
            Invoke-WorkspaceProfileSmoke $newer $docs[1] $scratch $knownProfile
            $workspaceStatus = 'PASS'
        } catch { $profileErrors += "Workspace profile: $($_.Exception.Message)" }
        try {
            Invoke-RecoveryProfileSmoke $newer $docs[1] $scratch $knownProfile
            $recoveryStatus = 'PASS'
        } catch { $profileErrors += "Recovery profile: $($_.Exception.Message)" }
        if ($profileErrors.Count) { throw ($profileErrors -join [Environment]::NewLine) }
    }
}
if (Compare-Object $originalDocuments (Get-FileHash -LiteralPath $docs -Algorithm SHA256) -Property Path,Hash) {
    throw 'A synthetic input document was changed.'
}
if ((Get-FileHash -LiteralPath $neighbor -Algorithm SHA256).Hash -cne $neighborHash) { throw 'An adjacent user file changed.' }
$null = & $verify -VerifyDirectory $package.Directory -ExpectedManifestSha256 $ExpectedManifestSha256
$inputJunction = Join-Path $scratch 'input-junction'
$outputJunction = Join-Path $scratch 'output-junction'
$reparseInput = Test-ReparseRejection $upgrade $inputJunction {
    Assert-Failure { & $installer -PackageDirectory $inputJunction -ExpectedManifestSha256 $upgradeSha -InstallRoot $root } 'Reparse points'
}
$reparseOutput = Test-ReparseRejection $root $outputJunction {
    Assert-Failure { & $installer -PackageDirectory $upgrade -ExpectedManifestSha256 $upgradeSha -InstallRoot $outputJunction } 'no reparse points'
}
[pscustomobject]@{
    Result = 'PASS'
    Scratch = $scratch
    PreviousVersion = $older.Directory
    InstalledVersion = $newer.Directory
    InterruptedStage = $staged[0].FullName
    InterruptedStagePreservation = 'PASS'
    GuiSmoke = $guiStatus
    ViewProfileSmoke = $viewStatus
    WorkspaceProfileSmoke = $workspaceStatus
    RecoveryProfileSmoke = $recoveryStatus
    TabbedPageBreakSmoke = $tabStatus
    ReparseInput = $reparseInput
    ReparseOutput = $reparseOutput
}
