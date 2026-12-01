#requires -Version 5.1
<#
.SYNOPSIS
Computes the engine fingerprint that links wrapper tests, the packaged editor and Hangul comparisons.

.DESCRIPTION
engineFingerprintId is the lowercase SHA-256 of the UTF-8 text
"{commit}`n{sourceId}`n{patchCount}`n{sourceManifestSha256}" with LF separators and no trailing newline.
The four values come from a prepared engine directory (.jueony-prepared.json) or from the engine object
of a verified package manifest. The script reads files and Git metadata only.

patchSetSha256 is the lowercase SHA-256 of one "{name}`t{sha256}`n" line per patch of the prepared engine,
in ordinal name order; checkoutPatchSetSha256 is the same hash of engine/patches/*.patch in this checkout.
The wrapper-only record (engine/rhwp-wrap/tests/r15_wrapper_record.rs) and the editor record
(apps/editor-native/tests/r15_regression_record.rs) compute both with the same formulas.

Runs in Windows PowerShell 5.1 and PowerShell 7. -PackageDirectory calls Package-NativeEditor.ps1, which
needs PowerShell 7.
#>
[CmdletBinding()]
param(
    [string]$EngineDirectory,
    [string]$PackageDirectory,
    [ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [string]$RepositoryRoot,
    [string]$OutputPath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$EngineDirectory -and !$PackageDirectory) {
    throw 'Specify a prepared engine directory, a package directory, or both.'
}
if ($PackageDirectory -and !$ExpectedManifestSha256) {
    throw 'A package fingerprint requires the trusted package manifest SHA-256.'
}
if (!$RepositoryRoot) { $RepositoryRoot = Split-Path -Parent $PSScriptRoot }
$repo = (Resolve-Path -LiteralPath $RepositoryRoot).ProviderPath

function Get-BytesSha256([byte[]]$Bytes) {
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try { $hash = $algorithm.ComputeHash($Bytes) } finally { $algorithm.Dispose() }
    return ([BitConverter]::ToString($hash) -replace '-', '').ToLowerInvariant()
}

function Get-TextSha256([string]$Text) {
    return Get-BytesSha256 ((New-Object Text.UTF8Encoding $false).GetBytes($Text))
}

function Get-FileSha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-EngineFingerprintId($Engine) {
    $text = '{0}{4}{1}{4}{2}{4}{3}' -f $Engine.commit, $Engine.sourceId, $Engine.patchCount,
        $Engine.sourceManifestSha256, "`n"
    return Get-TextSha256 $text
}

function Get-PatchSetSha256($Patches) {
    # One "name TAB sha256 LF" line per patch in ordinal name order.
    [string[]]$lines = @($Patches | ForEach-Object { "$($_.name)`t$(([string]$_.sha256).ToLowerInvariant())`n" })
    # TAB sorts below every file name character, so ordinal line order is ordinal name order.
    [Array]::Sort($lines, [StringComparer]::Ordinal)
    return Get-TextSha256 ($lines -join '')
}

function Assert-EngineFields($Engine, [string]$Origin) {
    if ($Engine.commit -isnot [string] -or $Engine.commit -cnotmatch '\A[0-9a-f]{40}\z' -or
        $Engine.sourceId -isnot [string] -or $Engine.sourceId -cnotmatch '\A[0-9a-f]{16}\z' -or
        $Engine.patchCount -lt 1 -or
        $Engine.sourceManifestSha256 -isnot [string] -or $Engine.sourceManifestSha256 -cnotmatch '\A[0-9a-f]{64}\z') {
        throw "Invalid engine identity in $Origin."
    }
}

function Read-RegularFile([string]$Path, [long]$Limit) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or $item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or
        $item.Length -lt 1 -or $item.Length -gt $Limit) {
        throw "Expected a bounded regular file: $Path"
    }
    return [IO.File]::ReadAllBytes($item.FullName)
}

function ConvertFrom-JsonBytes([byte[]]$Bytes) {
    $text = (New-Object Text.UTF8Encoding $false, $true).GetString($Bytes).TrimStart([char]0xfeff)
    return $text | ConvertFrom-Json
}

function Test-Property($Object, [string]$Name) {
    return $null -ne $Object -and $null -ne $Object.PSObject.Properties[$Name]
}

function Read-CargoPackage([string]$ManifestPath) {
    $name = $null
    $version = $null
    $inPackage = $false
    foreach ($line in [IO.File]::ReadAllLines($ManifestPath)) {
        if ($line -match '^\s*\[(.+)\]\s*$') { $inPackage = $Matches[1] -ceq 'package'; continue }
        if (!$inPackage) { continue }
        if (!$name -and $line -match '^\s*name\s*=\s*"([^"]+)"') { $name = $Matches[1] }
        if (!$version -and $line -match '^\s*version\s*=\s*"([^"]+)"') { $version = $Matches[1] }
    }
    if (!$name -or !$version) { throw "Cargo package name or version was not found: $ManifestPath" }
    return [ordered]@{ crate = $name; version = $version }
}

function Invoke-Git([string[]]$Arguments) {
    $result = & git -C $repo @Arguments 2>$null
    if ($LASTEXITCODE -ne 0) { throw "git $($Arguments -join ' ') failed in $repo." }
    return @($result)
}

function Get-TreeState([string]$RelativePath) {
    $tree = (Invoke-Git @('rev-parse', "HEAD:$RelativePath") | Select-Object -First 1)
    $status = Invoke-Git @('status', '--porcelain', '--', $RelativePath)
    return [ordered]@{ treeId = [string]$tree; dirty = [bool]($status.Count) }
}

$checkoutPatches = @(Get-ChildItem -LiteralPath (Join-Path $repo 'engine/patches') -File -Filter '*.patch' |
    Where-Object { $_.Extension -ceq '.patch' } |
    ForEach-Object { [pscustomobject]@{ name = $_.Name; sha256 = Get-FileSha256 $_.FullName } })
$checkoutPatchSet = Get-PatchSetSha256 $checkoutPatches

$engineFromDirectory = $null
if ($EngineDirectory) {
    $directory = Get-Item -LiteralPath $EngineDirectory -Force
    if (!$directory.PSIsContainer -or $directory.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw 'Expected a prepared engine directory.'
    }
    $pinBytes = Read-RegularFile (Join-Path $directory.FullName '.jueony-prepared.json') 1MB
    $pin = ConvertFrom-JsonBytes $pinBytes
    if (!(Test-Property $pin 'patches') -or $pin.patches -isnot [Collections.IList]) {
        throw 'The prepared engine manifest has no patch list.'
    }
    $pinnedPatchSet = Get-PatchSetSha256 @($pin.patches)
    $engineFromDirectory = [ordered]@{
        commit = $pin.baseCommit
        sourceId = $pin.sourceId
        patchCount = [int]@($pin.patches).Count
        sourceManifestSha256 = Get-BytesSha256 $pinBytes
        patchSetSha256 = $pinnedPatchSet
        checkoutPatchSetSha256 = $checkoutPatchSet
        patchSetMatchesCheckout = ($pinnedPatchSet -ceq $checkoutPatchSet)
    }
    Assert-EngineFields $engineFromDirectory 'the prepared engine manifest'
}

$appLockSha256 = Get-FileSha256 (Join-Path $repo 'apps/editor-native/Cargo.lock')
$engineFromPackage = $null
$packageRecord = $null
if ($PackageDirectory) {
    $verified = & (Join-Path $PSScriptRoot 'Package-NativeEditor.ps1') -VerifyDirectory $PackageDirectory `
        -ExpectedManifestSha256 $ExpectedManifestSha256
    $manifestBytes = Read-RegularFile (Join-Path $verified.Directory 'package.json') 1MB
    if ((Get-BytesSha256 $manifestBytes) -cne $verified.ManifestSha256) {
        throw 'The package manifest changed after verification.'
    }
    $manifest = ConvertFrom-JsonBytes $manifestBytes
    $engineFromPackage = [ordered]@{
        commit = $manifest.engine.commit
        sourceId = $manifest.engine.sourceId
        patchCount = [int]$manifest.engine.patchCount
        sourceManifestSha256 = $manifest.engine.sourceManifestSha256
        patchSetSha256 = $null
        checkoutPatchSetSha256 = $checkoutPatchSet
        patchSetMatchesCheckout = $null
    }
    Assert-EngineFields $engineFromPackage 'the package manifest'
    $files = [ordered]@{}
    foreach ($record in @($manifest.files)) { $files[$record.path] = $record.sha256 }
    $packageRecord = [ordered]@{
        manifestSha256 = $verified.ManifestSha256
        version = $verified.Version
        target = $verified.Target
        cargoLockSha256 = $manifest.engine.cargoLockSha256
        cargoLockMatchesApp = ($manifest.engine.cargoLockSha256 -ceq $appLockSha256)
        files = $files
    }
}

$engine = $engineFromDirectory
if (!$engine) { $engine = $engineFromPackage }
$fingerprintId = Get-EngineFingerprintId $engine
if ($engineFromDirectory -and $engineFromPackage) {
    if ((Get-EngineFingerprintId $engineFromPackage) -cne $fingerprintId) {
        throw 'The prepared engine directory and the package were built from different engine fingerprints.'
    }
    if (!$packageRecord.cargoLockMatchesApp) {
        throw 'The package Cargo.lock SHA-256 differs from apps/editor-native/Cargo.lock in this checkout.'
    }
}

$wrapper = Read-CargoPackage (Join-Path $repo 'engine/rhwp-wrap/Cargo.toml')
$wrapper.cargoLockSha256 = Get-FileSha256 (Join-Path $repo 'engine/rhwp-wrap/Cargo.lock')
$wrapperTree = Get-TreeState 'engine/rhwp-wrap'
$wrapper.treeId = $wrapperTree.treeId
$wrapper.dirty = $wrapperTree.dirty

$app = Read-CargoPackage (Join-Path $repo 'apps/editor-native/Cargo.toml')
$app.cargoLockSha256 = $appLockSha256
$app.commit = [string](Invoke-Git @('rev-parse', 'HEAD') | Select-Object -First 1)
$appTree = Get-TreeState 'apps/editor-native'
$app.treeId = $appTree.treeId
$app.dirty = $appTree.dirty

$result = [ordered]@{
    schema = 1
    engineFingerprintId = $fingerprintId
    engine = $engine
    wrapper = $wrapper
    app = $app
    package = $packageRecord
}

if ($OutputPath) {
    $target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputPath)
    if (Test-Path -LiteralPath $target) { throw 'The fingerprint output path already exists.' }
    $json = $result | ConvertTo-Json -Depth 8
    $stream = [IO.File]::Open($target, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
    try {
        $bytes = (New-Object Text.UTF8Encoding $false).GetBytes($json)
        $stream.Write($bytes, 0, $bytes.Length)
    } finally { $stream.Dispose() }
}

[pscustomobject]$result
