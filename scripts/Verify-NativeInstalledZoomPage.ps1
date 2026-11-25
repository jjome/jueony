#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceRoot,
    [Parameter(Mandatory)][string]$InstallDirectory,
    [Parameter(Mandatory)][string]$EditorSha256,
    [Parameter(Mandatory)][string]$Document,
    [Parameter(Mandatory)][string]$ScratchDirectory
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
foreach ($helper in @(
    @{ path = "$SourceRoot/scripts/test-native-editor-portable-install.ps1"; names = 'Get-EffectiveLocalAppData','Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Wait-EditorWindow' },
    @{ path = "$PSScriptRoot/Verify-NativeInstalledEdits.ps1"; names = 'Use-Document','Save-ProbeWindow' }
)) {
    $text = Get-Content -LiteralPath $helper.path -Raw
    $ast = [scriptblock]::Create($text).Ast
    foreach ($name in $helper.names) {
        $node = $ast.Find({param($item) $item -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $item.Name -ceq $name},$true)
        if (!$node) { throw "Missing helper $name." }
        . ([scriptblock]::Create($node.Extent.Text))
    }
    if ($helper.names -contains 'Save-ProbeWindow') {
        Add-Type -TypeDefinition ([regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value)
    }
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
    (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
$exe = (Resolve-Path -LiteralPath (Join-Path $InstallDirectory 'jueony-editor-native.exe')).Path
if ((Get-FileHash -LiteralPath $exe).Hash -ine $EditorSha256) { throw 'Installed editor hash differs.' }
$original = Get-FileHash -LiteralPath $Document
$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$copy = Join-Path $scratch ([IO.Path]::GetFileName($original.Path))
[IO.File]::Copy($original.Path,$copy)
Initialize-TestMenu
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class ZoomPageSnapshot {
    [StructLayout(LayoutKind.Sequential)]
    struct Rect { public int left, top, right, bottom; }
    [DllImport("user32", CharSet=CharSet.Unicode)]
    static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string className, string text);
    [DllImport("user32")]
    static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32", CharSet=CharSet.Unicode)]
    static extern IntPtr SendMessageTimeoutW(IntPtr window, uint message, UIntPtr parameter, StringBuilder text, uint flags, uint timeout, out UIntPtr result);
    public static string Read(IntPtr owner) {
        var edit = IntPtr.Zero;
        while ((edit = FindWindowExW(owner, edit, "EDIT", null)) != IntPtr.Zero) {
            if (!GetWindowRect(edit, out Rect rect) || rect.right - rect.left != 1 || rect.bottom - rect.top != 1)
                continue;
            var response = new StringBuilder(4097);
            return SendMessageTimeoutW(edit, 0x000d, (UIntPtr)response.Capacity, response, 2, 1000, out _) == IntPtr.Zero
                ? "" : response.ToString();
        }
        return "";
    }
}
'@
function Wait-PageSnapshot([IntPtr]$Window, [string]$Expected) {
    $deadline = [DateTime]::UtcNow.AddSeconds(6)
    do {
        $snapshot = [ZoomPageSnapshot]::Read($Window).Trim()
        if ($snapshot -ceq $Expected) { return }
        if ([DateTime]::UtcNow -ge $deadline) { throw "Expected page text '$Expected', observed '$snapshot'." }
        Start-Sleep -Milliseconds 100
    } while ($true)
}
Use-Document $copy {
    param($editor,$window)
    Wait-PageSnapshot $window '앞'
    [JueonyPortableQa.Menu]::Invoke($window,'다음 쪽')
    Wait-PageSnapshot $window '뒤'
    foreach ($step in @(
        @{ menu='실제 크기'; capture='01-actual.png' },
        @{ menu='쪽 맞춤'; capture='02-fit.png' },
        @{ menu='실제 크기'; capture='03-actual.png' }
    )) {
        [JueonyPortableQa.Menu]::Invoke($window,$step.menu)
        Start-Sleep -Milliseconds 250
        Wait-PageSnapshot $window '뒤'
        Save-ProbeWindow $window $step.capture
        if (!(Test-Path -LiteralPath (Join-Path $scratch $step.capture))) { throw 'Missing status capture.' }
        "$($step.menu) -> page 2 text '뒤'; $($step.capture)"
    }
}
if ((Get-FileHash -LiteralPath $original.Path).Hash -cne $original.Hash -or
    (Get-FileHash -LiteralPath $copy).Hash -cne $original.Hash) { throw 'Protected document bytes changed.' }
"PASS editor exited 0, original and copy SHA-256 $($original.Hash)"
