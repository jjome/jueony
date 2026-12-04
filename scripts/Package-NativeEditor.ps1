#requires -Version 7.0
[CmdletBinding(DefaultParameterSetName = 'Package')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Package')][string]$ReleaseDirectory,
    [Parameter(Mandatory, ParameterSetName = 'Package')][string]$EngineDirectory,
    [Parameter(Mandatory, ParameterSetName = 'Package')][string]$BuildEvidence,
    [Parameter(Mandatory, ParameterSetName = 'Package')][string]$RustCopyright,
    [Parameter(Mandatory, ParameterSetName = 'Package')]
    [ValidatePattern('\A[0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9]+(?:[.-][a-zA-Z0-9]+)*)?\z')][string]$Version,
    [Parameter(Mandatory, ParameterSetName = 'Package')][string]$OutputDirectory,
    [Parameter(ParameterSetName = 'Package')][switch]$IncludeCommandLine,
    [Parameter(ParameterSetName = 'Package')][switch]$IncludeWorkspaceCommandLine,
    [Parameter(Mandatory, ParameterSetName = 'Verify')][string]$VerifyDirectory,
    [Parameter(ParameterSetName = 'Verify')]
    [ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'Native editor packages require PowerShell 7 on Windows.' }

$packageTarget = 'x86_64-pc-windows-gnu'
$manifestName = 'package.json'
$editorName = 'jueony-editor-native.exe'
$cliName = 'jueony-doc.exe'
$workspaceCliName = 'jueony-workspace.exe'
$licenseNames = @(
    'LICENSE.txt',
    'NATIVE-CRATE-NOTICES.md',
    'THIRD_PARTY_NOTICES.md',
    'rhwp-LICENSE.txt',
    'rhwp-THIRD_PARTY_LICENSES.md',
    'Rust-COPYRIGHT-library.html',
    'svg2pdf-LICENSE-APACHE.txt',
    'svg2pdf-LICENSE-MIT.txt',
    'svg2pdf-NOTICE.txt'
)

function Get-LocalPath([string]$Path) {
    $location = Get-Location
    if ($location.Provider.Name -ne 'FileSystem') { throw 'Use a Windows filesystem location.' }
    $full = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($Path, $location.ProviderPath))
    if ($full -notmatch '\A[A-Z]:\\' -or $full.Substring(2).Contains(':')) {
        throw "Expected a local drive path: $Path"
    }
    if ([IO.DriveInfo]::new($full.Substring(0, 3)).DriveType -eq [IO.DriveType]::Network) {
        throw "Network paths are outside offline packaging: $Path"
    }
    return $full
}

function Get-RegularItem([string]$Path, [switch]$Directory) {
    $full = Get-LocalPath $Path
    $current = [IO.Path]::GetPathRoot($full)
    $entry = Get-Item -LiteralPath $current -Force
    foreach ($part in $full.Substring($current.Length).Split('\', [StringSplitOptions]::RemoveEmptyEntries)) {
        $current = Join-Path $current $part
        $entry = Get-Item -LiteralPath $current -Force
        if ($entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw "Reparse points are outside the package input: $current"
        }
    }
    if ($entry.PSIsContainer -ne [bool]$Directory) { throw "Unexpected path type: $full" }
    return $entry
}

function Get-Sha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Read-JsonObject([string]$Path) {
    $item = Get-RegularItem $Path
    if ($item.Length -eq 0 -or $item.Length -gt 1MB) { throw "Unexpected JSON size: $Path" }
    $bytes = [IO.File]::ReadAllBytes($item.FullName)
    $json = [Text.UTF8Encoding]::new($false, $true).GetString($bytes).TrimStart([char]0xfeff)
    $parsed = $json | ConvertFrom-Json -AsHashtable -Depth 12
    if ($parsed -isnot [Collections.IDictionary]) { throw "Expected a JSON object: $Path" }
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try { $digest = [BitConverter]::ToString($algorithm.ComputeHash($bytes)).Replace('-', '').ToLowerInvariant() }
    finally { $algorithm.Dispose() }
    return [pscustomobject]@{
        Data = $parsed
        Sha256 = $digest
    }
}

function Test-Hex($Value, [int]$Digits) {
    return $Value -is [string] -and $Value -cmatch "\A[0-9a-f]{$Digits}\z"
}

function Read-EnginePin([string]$EnginePath, [string]$EvidencePath, [string]$LockPath) {
    $prepared = Read-JsonObject $EnginePath
    $pin = $prepared.Data
    $evidence = (Read-JsonObject $EvidencePath).Data
    if (!(Test-Hex $pin['baseCommit'] 40) -or !(Test-Hex $pin['sourceId'] 16) -or
        $pin['patches'] -isnot [Collections.IList] -or !$pin['patches'].Count) {
        throw 'The prepared engine manifest has an invalid revision, source ID, or patch list.'
    }
    $patchNames = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($patch in $pin['patches']) {
        if ($patch -isnot [Collections.IDictionary] -or $patch['name'] -isnot [string] -or
            $patch['name'] -cnotmatch '\A[A-Za-z0-9][A-Za-z0-9._-]*\.patch\z' -or
            !(Test-Hex $patch['sha256'] 64) -or !$patchNames.Add($patch['name'])) {
            throw 'The prepared engine manifest contains an invalid or duplicate patch.'
        }
    }
    $lockHash = Get-Sha256 $LockPath
    if ($evidence['action'] -cne 'build' -or $evidence['component'] -cne 'editor' -or
        $evidence['profile'] -cne 'release' -or $evidence['target'] -cne $packageTarget -or
        $evidence['engineCommit'] -cne $pin['baseCommit'] -or $evidence['sourceId'] -cne $pin['sourceId'] -or
        $evidence['patchCount'] -ne $pin['patches'].Count -or
        $evidence['sourceManifestSha256'] -cne $prepared.Sha256 -or $evidence['cargoLockSha256'] -cne $lockHash) {
        throw 'The Windows x64 editor release evidence does not match the engine manifest and Cargo.lock.'
    }
    return [ordered]@{
        commit = $pin['baseCommit']
        sourceId = $pin['sourceId']
        patchCount = $pin['patches'].Count
        sourceManifestSha256 = $prepared.Sha256
        cargoLockSha256 = $lockHash
    }
}

function Assert-X64Executable([string]$Path, [int]$Subsystem) {
    $stream = [IO.File]::OpenRead($Path)
    try {
        $reader = [IO.BinaryReader]::new($stream)
        if ($stream.Length -lt 64 -or $reader.ReadUInt16() -ne 0x5a4d) {
            throw "Invalid DOS header: $Path"
        }
        $stream.Position = 60
        $header = $reader.ReadUInt32()
        if ($header -lt 64 -or $header + 24L -gt $stream.Length) { throw "Invalid PE header location: $Path" }
        $stream.Position = $header
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
            throw "Expected a Windows AMD64 executable: $Path"
        }
        $sections = $reader.ReadUInt16()
        $stream.Position += 12
        $optionalSize = $reader.ReadUInt16()
        $flags = $reader.ReadUInt16()
        $optional = $stream.Position
        if (!$sections -or $optionalSize -lt 112 -or $optional + $optionalSize + 40L * $sections -gt $stream.Length -or
            ($flags -band 0x2002) -ne 0x0002 -or $reader.ReadUInt16() -ne 0x020b) {
            throw "Invalid Windows PE32+ executable headers: $Path"
        }
        $stream.Position = $optional + 68
        if ($reader.ReadUInt16() -ne $Subsystem) { throw "Unexpected Windows subsystem: $Path" }
    } finally {
        $stream.Dispose()
    }
}

function Get-PayloadNames([bool]$HasCli, [bool]$HasWorkspaceCli, [string]$CargoLock) {
    $names = @('Cargo.lock', 'engine-source.json', 'native-build.json', $editorName) + $licenseNames
    $lock = Get-RegularItem $CargoLock
    if ($lock.Length -gt 4MB) { throw 'Cargo.lock exceeds the package metadata limit.' }
    if ([IO.File]::ReadAllText($lock.FullName) -cmatch '(?m)^name = "gix"\r?$') {
        $names += 'NATIVE-GIX-NOTICES.md'
    }
    if ($HasCli) { $names += $cliName }
    if ($HasWorkspaceCli) { $names += $workspaceCliName }
    [Array]::Sort($names, [StringComparer]::Ordinal)
    return $names
}

function Assert-CrateNotices([string]$CargoLock, [string]$Notices) {
    # Every locked registry crate needs a row in the crate notices, so a dependency change without
    # regenerated notices cannot be packaged or installed.
    $locked = [Text.RegularExpressions.Regex]::Matches([IO.File]::ReadAllText($CargoLock),
        '(?m)^\[\[package\]\]\r?\nname = "([^"]+)"\r?\nversion = "([^"]+)"\r?\nsource = "registry\+')
    $rows = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($match in [Text.RegularExpressions.Regex]::Matches([IO.File]::ReadAllText($Notices), '(?m)^\| ([^ |]+) \|')) {
        [void]$rows.Add($match.Groups[1].Value)
    }
    if (!$locked.Count) { throw 'Cargo.lock lists no registry crates.' }
    $missing = @($locked | ForEach-Object { '{0}-{1}' -f $_.Groups[1].Value, $_.Groups[2].Value } | Where-Object { !$rows.Contains($_) })
    if ($missing.Count) { throw "Crate notice missing for locked package: $($missing -join ', ')" }
}

function Assert-Package([string]$Path, [string]$TrustedDigest) {
    $root = (Get-RegularItem $Path -Directory).FullName
    $manifestPath = Join-Path $root $manifestName
    $parsed = Read-JsonObject $manifestPath
    $manifest = $parsed.Data
    $digest = $parsed.Sha256
    if ($TrustedDigest -and $digest -cne $TrustedDigest.ToLowerInvariant()) {
        throw 'Package manifest SHA-256 differs from the expected digest.'
    }
    if ($manifest['schemaVersion'] -isnot [long] -or $manifest['schemaVersion'] -ne 1 -or
        $manifest['target'] -isnot [string] -or $manifest['target'] -cne $packageTarget -or
        $manifest['appVersion'] -isnot [string] -or
        $manifest['appVersion'] -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9]+(?:[.-][a-zA-Z0-9]+)*)?\z' -or
        $manifest['includesCommandLine'] -isnot [bool] -or $manifest['files'] -isnot [Collections.IList] -or
        ($manifest.Contains('includesWorkspaceCommandLine') -and $manifest['includesWorkspaceCommandLine'] -isnot [bool])) {
        throw 'Invalid native package schema or target.'
    }
    $names = @(Get-PayloadNames $manifest['includesCommandLine'] ([bool]$manifest['includesWorkspaceCommandLine']) (Join-Path $root 'Cargo.lock'))
    $members = @(Get-ChildItem -LiteralPath $root -Force)
    if ($members.Count -ne ($names.Count + 1) -or $manifest['files'].Count -ne $names.Count) {
        throw 'Package file inventory differs from the declared payload.'
    }
    for ($index = 0; $index -lt $names.Count; $index++) {
        $name = $names[$index]
        $record = $manifest['files'][$index]
        if ($record -isnot [Collections.IDictionary] -or $record['path'] -cne $name -or
            $record['bytes'] -isnot [long] -or $record['bytes'] -le 0 -or !(Test-Hex $record['sha256'] 64)) {
            throw "Invalid file record for $name in the package inventory."
        }
        $member = Get-RegularItem (Join-Path $root $name)
        if ($member.Name -cne $name -or $member.Length -ne $record['bytes'] -or
            (Get-Sha256 $member.FullName) -cne $record['sha256']) {
            throw "Package file differs from the manifest: $name"
        }
    }
    Assert-CrateNotices (Join-Path $root 'Cargo.lock') (Join-Path $root 'NATIVE-CRATE-NOTICES.md')
    $pin = Read-EnginePin (Join-Path $root 'engine-source.json') (Join-Path $root 'native-build.json') (Join-Path $root 'Cargo.lock')
    if ($manifest['engine'] -isnot [Collections.IDictionary] -or $manifest['engine'].Count -ne $pin.Count) {
        throw 'Invalid package engine metadata.'
    }
    foreach ($key in $pin.Keys) {
        if ($manifest['engine'][$key] -cne $pin[$key]) { throw "Package engine metadata differs: $key" }
    }
    Assert-X64Executable (Join-Path $root $editorName) 2
    if ($manifest['includesCommandLine']) { Assert-X64Executable (Join-Path $root $cliName) 3 }
    if ($manifest['includesWorkspaceCommandLine']) { Assert-X64Executable (Join-Path $root $workspaceCliName) 3 }
    return [pscustomobject]@{
        Directory = $root
        Version = $manifest['appVersion']
        Target = $packageTarget
        ManifestSha256 = $digest
    }
}

if ($PSCmdlet.ParameterSetName -eq 'Verify') {
    Assert-Package $VerifyDirectory $ExpectedManifestSha256
    return
}

$repo = Split-Path -Parent $PSScriptRoot
$release = (Get-RegularItem $ReleaseDirectory -Directory).FullName
$engine = (Get-RegularItem $EngineDirectory -Directory).FullName
$output = Get-LocalPath $OutputDirectory
$parentPath = [IO.Path]::GetDirectoryName($output)
if (!$parentPath) { throw 'Choose a new output folder below an existing local directory.' }
$outputParent = (Get-RegularItem $parentPath -Directory).FullName
if (Test-Path -LiteralPath $output) { throw "Package destination already exists: $output" }

$inputs = @{
    'Cargo.lock' = Join-Path $repo 'apps/editor-native/Cargo.lock'
    'engine-source.json' = Join-Path $engine '.jueony-prepared.json'
    'native-build.json' = $BuildEvidence
    $editorName = Join-Path $release $editorName
    'LICENSE.txt' = Join-Path $repo 'LICENSE.txt'
    'THIRD_PARTY_NOTICES.md' = Join-Path $repo 'THIRD_PARTY_NOTICES.md'
    'NATIVE-CRATE-NOTICES.md' = Join-Path $repo 'NATIVE-CRATE-NOTICES.md'
    'NATIVE-GIX-NOTICES.md' = Join-Path $repo 'NATIVE-GIX-NOTICES.md'
    'rhwp-LICENSE.txt' = Join-Path $engine 'LICENSE'
    'rhwp-THIRD_PARTY_LICENSES.md' = Join-Path $engine 'THIRD_PARTY_LICENSES.md'
    'Rust-COPYRIGHT-library.html' = $RustCopyright
    'svg2pdf-LICENSE-APACHE.txt' = Join-Path $engine 'vendor/svg2pdf/LICENSE-APACHE'
    'svg2pdf-LICENSE-MIT.txt' = Join-Path $engine 'vendor/svg2pdf/LICENSE-MIT'
    'svg2pdf-NOTICE.txt' = Join-Path $engine 'vendor/svg2pdf/NOTICE'
}
if ($IncludeCommandLine) { $inputs[$cliName] = Join-Path $release $cliName }
if ($IncludeWorkspaceCommandLine) { $inputs[$workspaceCliName] = Join-Path $release $workspaceCliName }
$names = @(Get-PayloadNames $IncludeCommandLine.IsPresent $IncludeWorkspaceCommandLine.IsPresent $inputs['Cargo.lock'])
$records = @(
    foreach ($name in $names) {
        $sourceFile = Get-RegularItem $inputs[$name]
        if (!$sourceFile.Length) { throw "Empty package input: $($sourceFile.FullName)" }
        $inputs[$name] = $sourceFile.FullName
        [ordered]@{ path = $name; bytes = $sourceFile.Length; sha256 = Get-Sha256 $sourceFile.FullName }
    }
)
$enginePin = Read-EnginePin $inputs['engine-source.json'] $inputs['native-build.json'] $inputs['Cargo.lock']

$stage = Join-Path $outputParent ('.jueony-native-' + [guid]::NewGuid().ToString('N'))
$stageDirectory = New-Item -ItemType Directory -Path $stage
try {
    $stage = (Get-RegularItem $stageDirectory.FullName -Directory).FullName
    foreach ($name in $names) { [IO.File]::Copy($inputs[$name], (Join-Path $stage $name)) }
    $packageManifest = [ordered]@{
        schemaVersion = 1
        appVersion = $Version
        target = $packageTarget
        includesCommandLine = $IncludeCommandLine.IsPresent
        engine = $enginePin
        files = $records
    }
    if ($IncludeWorkspaceCommandLine) { $packageManifest['includesWorkspaceCommandLine'] = $true }
    $packageManifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $stage $manifestName) -Encoding utf8NoBOM
    $verified = Assert-Package $stage
    [IO.Directory]::Move($stage, $output)
    $verified.Directory = $output
    $verified
} finally {
    if (Test-Path -LiteralPath $stage) {
        $remaining = Get-RegularItem $stage -Directory
        if ($remaining.FullName -ceq $stage -and $remaining.Parent.FullName -ceq $outputParent) {
            foreach ($name in ($names + $manifestName)) {
                $stageFile = Join-Path $remaining.FullName $name
                if (Test-Path -LiteralPath $stageFile) {
                    $entry = Get-RegularItem $stageFile
                    if ($entry.IsReadOnly) { $entry.IsReadOnly = $false }
                    [IO.File]::Delete($entry.FullName)
                }
            }
            [IO.Directory]::Delete($remaining.FullName)
        }
    }
}
