#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$PortableTestHelper,
    [Parameter(Mandatory)][string]$ScratchDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$ast = [scriptblock]::Create((Get-Content -LiteralPath $PortableTestHelper -Raw)).Ast
$node = $ast.Find({
    param($item)
    $item -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $item.Name -ceq 'Get-EffectiveLocalAppData'
}, $true)
if (!$node) { throw 'Missing Windows Known Folder helper.' }
. ([scriptblock]::Create($node.Extent.Text))

Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class RecordingProfileMove {
    [DllImport("kernel32.dll", EntryPoint="MoveFileExW", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool MoveFileEx(string from, string to, uint flags);
    public static int Publish(string from, string to) {
        return MoveFileEx(from, to, 0) ? 0 : Marshal.GetLastWin32Error();
    }
}
'@

function Test-Publication([string]$Directory) {
    $stage = Join-Path $Directory 'stage.tmp'
    $target = Join-Path $Directory 'record.json'
    $lock = [IO.File]::Open((Join-Path $Directory 'record.lock'), 'CreateNew', 'ReadWrite', 'ReadWrite')
    try {
        $lock.Lock(0,[long]::MaxValue)
        [IO.File]::WriteAllText($stage, 'synthetic N038')
        $expected = (Get-FileHash -LiteralPath $stage).Hash
        $code = [RecordingProfileMove]::Publish($stage,$target)
        $stageExists = Test-Path -LiteralPath $stage
        $targetExists = Test-Path -LiteralPath $target
        [ordered]@{
            lock = 'PASS'
            moveFileExWin32 = $code
            stageExists = $stageExists
            targetExists = $targetExists
            verified = ($code -eq 0 -and !$stageExists -and $targetExists -and (Get-FileHash -LiteralPath $target).Hash -eq $expected)
        }
    } finally { $lock.Dispose() }
}

$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$before = Get-EffectiveLocalAppData
$previous = @{}
try {
    foreach ($name in 'LOCALAPPDATA','APPDATA','TEMP','TMP') {
        $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $scratch, 'Process')
    }
    $known = Get-EffectiveLocalAppData
} finally {
    foreach ($name in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process')
    }
}
$root = (git rev-parse --show-toplevel).Trim().Replace('/','\')
$inWorkspace = $known.StartsWith("$root\",[StringComparison]::OrdinalIgnoreCase)
$disposable = $known -match '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[0-9a-f-]+\}$'
$workspace = Test-Publication (New-Item -ItemType Directory (Join-Path $scratch 'workspace-control')).FullName
$official = $null
if ($disposable) {
    $official = Test-Publication (New-Item -ItemType Directory (Join-Path $known ('N038Probe-' + [guid]::NewGuid()))).FullName
}
$receipt = [ordered]@{
    appDataEnvironmentOverridesChangedKnownFolder = ($before -cne $known)
    knownFolderInsideWorkspace = $inWorkspace
    approvedDisposableKnownFolder = $disposable
    workspaceControl = $workspace
    officialKnownFolder = $official
    readyForInstalledRecording = ($disposable -and $official.verified)
}
$receipt | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $scratch 'result.json')
Get-Content -LiteralPath (Join-Path $scratch 'result.json')
