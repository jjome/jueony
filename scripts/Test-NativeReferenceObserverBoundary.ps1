$ErrorActionPreference = 'Stop'

# This is an isolated probe of Win32 behavior, with no product profile or path input.
$scratch = Join-Path ([IO.Path]::GetTempPath()) ('jueony-n035-notify-' + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($scratch) | Out-Null
try {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Threading;
using Microsoft.Win32.SafeHandles;

public sealed class N035DirectoryProbe : IDisposable {
    [StructLayout(LayoutKind.Sequential)]
    struct Overlapped {
        public IntPtr Internal, InternalHigh;
        public uint Offset, OffsetHigh;
        public IntPtr Event;
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, ExactSpelling = true, SetLastError = true)]
    static extern SafeFileHandle CreateFileW(string path, uint access, uint share, IntPtr security,
        uint creation, uint flags, IntPtr template);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool ReadDirectoryChangesW(SafeFileHandle directory, IntPtr buffer, uint size, bool subtree,
        uint filter, IntPtr returned, IntPtr operation, IntPtr callback);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetOverlappedResult(SafeFileHandle directory, IntPtr operation, out uint returned, bool wait);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool CancelIoEx(SafeFileHandle directory, IntPtr operation);

    const int Capacity = 4096;
    const int OperationAborted = 995;
    const int NotFound = 1168;
    readonly SafeFileHandle directory;
    readonly EventWaitHandle completed = new EventWaitHandle(false, EventResetMode.ManualReset);
    IntPtr operation, buffer;
    bool pending;

    public N035DirectoryProbe(string syntheticRoot, bool shareDelete = true) {
        const uint ListDirectory = 1, ShareReadWriteDelete = 7, OpenExisting = 3;
        const uint DirectoryFlags = 0x40000000 | 0x02000000 | 0x00200000; // overlapped, directory, open reparse point
        directory = CreateFileW(syntheticRoot, ListDirectory, shareDelete ? ShareReadWriteDelete : 3, IntPtr.Zero,
            OpenExisting, DirectoryFlags, IntPtr.Zero);
        if (directory.IsInvalid) {
            int error = Marshal.GetLastWin32Error();
            directory.Dispose();
            completed.Dispose();
            throw new Win32Exception(error);
        }
        operation = Marshal.AllocHGlobal(Marshal.SizeOf(typeof(Overlapped)));
        buffer = Marshal.AllocHGlobal(Capacity);
    }

    public void Arm() {
        if (pending) throw new InvalidOperationException("already pending");
        completed.Reset();
        Marshal.StructureToPtr(new Overlapped { Event = completed.SafeWaitHandle.DangerousGetHandle() }, operation, false);
        const uint FileName = 1, Size = 8, LastWrite = 16;
        if (!ReadDirectoryChangesW(directory, buffer, Capacity, false, FileName | Size | LastWrite,
                IntPtr.Zero, operation, IntPtr.Zero))
            throw new Win32Exception(Marshal.GetLastWin32Error());
        pending = true;
    }

    public string[] Finish(int milliseconds) {
        if (!pending || !completed.WaitOne(milliseconds)) throw new TimeoutException("directory completion");
        uint size;
        bool ok = GetOverlappedResult(directory, operation, out size, false);
        int error = Marshal.GetLastWin32Error();
        pending = false;
        if (!ok) throw new Win32Exception(error);
        if (size == 0 || size > Capacity) throw new InvalidOperationException("notification lost");
        var names = new List<string>();
        int offset = 0;
        while (offset < size) {
            if (size - offset < 12) throw new InvalidOperationException("truncated record");
            int next = Marshal.ReadInt32(buffer, offset);
            int length = Marshal.ReadInt32(buffer, offset + 8);
            if (length < 0 || length % 2 != 0 || length > size - offset - 12)
                throw new InvalidOperationException("invalid name length");
            names.Add(Marshal.PtrToStringUni(IntPtr.Add(buffer, offset + 12), length / 2));
            if (next == 0) break;
            if (next < 12 + length || next > size - offset)
                throw new InvalidOperationException("invalid record offset");
            offset += next;
        }
        return names.ToArray();
    }

    public bool Cancel() {
        if (!pending) return false;
        if (!CancelIoEx(directory, operation) && Marshal.GetLastWin32Error() != NotFound)
            throw new Win32Exception(Marshal.GetLastWin32Error());
        if (!completed.WaitOne(5000)) throw new TimeoutException("directory cancellation completion");
        uint size;
        bool ok = GetOverlappedResult(directory, operation, out size, false);
        int error = Marshal.GetLastWin32Error();
        pending = false;
        if (!ok && error != OperationAborted) throw new Win32Exception(error);
        return !ok;
    }

    public void Dispose() {
        try { Cancel(); }
        finally {
            if (!pending) {
                Marshal.FreeHGlobal(operation);
                Marshal.FreeHGlobal(buffer);
                directory.Dispose();
                completed.Dispose();
            }
        }
    }
}
'@

    $selected = Join-Path $scratch 'selected.txt'
    $excluded = Join-Path $scratch 'unselected.txt'
    $moved = Join-Path $scratch 'renamed.txt'
    [IO.File]::WriteAllText($selected, '101')
    [IO.File]::WriteAllText($excluded, '202')
    $stamp = [IO.File]::GetLastWriteTimeUtc($selected)
    function Invoke-ObservedChange([scriptblock]$Change) {
        $observer = [N035DirectoryProbe]::new($scratch)
        try {
            $observer.Arm()
            & $Change
            $observer.Finish(5000)
        } finally {
            $observer.Dispose()
        }
    }
    $names = Invoke-ObservedChange { [IO.File]::WriteAllText($excluded, '303') }
    if ($names -notcontains 'unselected.txt' -or $names -contains 'selected.txt') { throw 'Unselected change did not remain outside selection' }
    'Unselected file generated a root notification without matching the selected path.'

    $names = Invoke-ObservedChange {
        [IO.File]::WriteAllText($selected, '404')
        [IO.File]::SetLastWriteTimeUtc($selected, $stamp)
    }
    if ((Get-Item -LiteralPath $selected).Length -ne 3 -or [IO.File]::GetLastWriteTimeUtc($selected) -ne $stamp) {
        throw 'The synthetic file did not retain its length and modification time'
    }
    if ($names -notcontains 'selected.txt') { throw 'Same-size update not observed' }
    'Selected change observed with length and modification time restored.'

    $names = Invoke-ObservedChange { [IO.File]::Move($selected, $moved) }
    if ($names -notcontains 'selected.txt') { throw 'Rename did not report the old selected path' }
    'Rename reported the old selected path.'

    $names = Invoke-ObservedChange { [IO.File]::Delete($moved) }
    if ($names -notcontains 'renamed.txt') { throw 'Delete not observed' }
    'Delete was observed for the renamed path.'

    # A fresh handle avoids delivering buffered events from the previous cases.
    $idleObserver = [N035DirectoryProbe]::new($scratch)
    try {
        $idleObserver.Arm()
        if (-not $idleObserver.Cancel()) { throw 'Expected cancellation of an idle outstanding read' }
        'CancelIoEx completed the outstanding idle read with ERROR_OPERATION_ABORTED.'
    } finally {
        $idleObserver.Dispose()
    }

    $guardedRoot = Join-Path $scratch 'guarded-root'
    $movedRoot = Join-Path $scratch 'guarded-root-renamed'
    [IO.Directory]::CreateDirectory($guardedRoot) | Out-Null
    try {
        $guard = [N035DirectoryProbe]::new($guardedRoot, $false)
        try {
            $blocked = $false
            try { [IO.Directory]::Move($guardedRoot, $movedRoot) }
            catch [IO.IOException] { $blocked = $true }
            if (-not $blocked) { throw 'Expected the no-delete-share directory handle to prevent rename' }
            'A directory handle without delete sharing prevented root rename.'
        } finally {
            $guard.Dispose()
        }
        [IO.Directory]::Move($guardedRoot, $movedRoot)
        'Releasing the handle allowed the root rename.'
    } finally {
        foreach ($path in @($guardedRoot, $movedRoot)) {
            if ([IO.Directory]::Exists($path)) { [IO.Directory]::Delete($path) }
        }
    }
} finally {
    # The uniquely created directory has only the three named synthetic files.
    foreach ($name in @('selected.txt', 'unselected.txt', 'renamed.txt')) {
        [IO.File]::Delete((Join-Path $scratch $name))
    }
    [IO.Directory]::Delete($scratch)
}
