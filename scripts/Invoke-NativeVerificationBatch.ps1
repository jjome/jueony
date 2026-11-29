#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{40}$')][string]$Commit,
    [Parameter(Mandatory)][ValidatePattern('^[a-z0-9][a-z0-9-]{0,95}$')][string]$CacheKey,
    [Parameter(Mandatory)][scriptblock]$Run,
    [string]$CacheRoot,
    [string]$CacheDirectory,
    [switch]$IsolatedCache,
    [System.Collections.IDictionary]$Inputs = @{}
)

$ErrorActionPreference = 'Stop'
function Assert-PlainAncestors([string]$path) {
    for ($parent = [IO.DirectoryInfo]::new($path); $null -ne $parent; $parent = $parent.Parent) {
        if ($parent.Exists -and ($parent.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Unexpected reparse point: $($parent.FullName)"
        }
    }
}
$repo = Split-Path -Parent $PSScriptRoot
if ($IsolatedCache -and ($CacheRoot -or $CacheDirectory)) {
    throw 'An isolated cache is created by the runner. Omit CacheRoot and CacheDirectory.'
}
if (!$IsolatedCache -and !$CacheRoot -and !$CacheDirectory) {
    $common = & git -C $repo rev-parse --path-format=absolute --git-common-dir
    if ($LASTEXITCODE) { throw 'Could not find the shared Git directory.' }
    $CacheRoot = Join-Path (Split-Path -Parent $common) 'build/cargo-cache'
}
$output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
if ($IsolatedCache) {
    $scratchParent = Join-Path $repo 'build/verification-scratch'
} else {
    if (!$CacheDirectory) { $CacheDirectory = Join-Path $CacheRoot $CacheKey }
    $cache = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($CacheDirectory)
    $prefix = $output.TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $cachePrefix = $cache.TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if ($cachePrefix.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) -or
        $prefix.StartsWith($cachePrefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'The shared cache and the evidence directory must be separate.'
    }
    Assert-PlainAncestors $cache
    $scratchParent = Split-Path -Parent $cache
}
Assert-PlainAncestors $output
Assert-PlainAncestors $scratchParent
& git -C $repo cat-file -e "$Commit^{commit}"
if ($LASTEXITCODE) { throw "Unknown verification commit: $Commit" }
$out = (New-Item -ItemType Directory -Path $output).FullName
$scratchParent = (New-Item -ItemType Directory -Path $scratchParent -Force).FullName
$scratchName = '.scratch-' + [guid]::NewGuid().ToString('N')
$scratch = (New-Item -ItemType Directory -Path (Join-Path $scratchParent $scratchName)).FullName
if ($IsolatedCache) { $cache = Join-Path $scratch 'cargo-target' }
$previousTarget = $env:CARGO_TARGET_DIR
$receipt = [ordered]@{
    commit = $Commit
    cacheKey = $CacheKey
    cacheMode = $(if ($IsolatedCache) { 'isolated' } else { 'shared' })
    commandSha256 = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData(
        [Text.Encoding]::UTF8.GetBytes($Run.ToString())))
    inputs = $Inputs
    status = 'FAILED'
    scratchRemoved = $false
}
try {
    $cache = (New-Item -ItemType Directory -Path $cache -Force).FullName
    if ($IsolatedCache) { $env:CARGO_TARGET_DIR = $cache }
    & $Run $out $scratch $cache
    $receipt.status = 'PASSED'
} catch {
    $receipt.error = $_.Exception.Message
    throw
} finally {
    if ($IsolatedCache) { $env:CARGO_TARGET_DIR = $previousTarget }
    Assert-PlainAncestors $scratch
    $receiptPath = Join-Path $out 'batch-receipt.json'
    $receipt | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $receiptPath -Encoding utf8
    $expected = Join-Path $scratchParent $scratchName
    $actual = Get-Item -LiteralPath $expected -Force
    if ($actual.FullName -ne $scratch -or !$actual.PSIsContainer -or
        ($actual.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        ((Get-Item -LiteralPath $out -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Scratch identity changed: $expected"
    }
    if (Get-ChildItem -LiteralPath $actual.FullName -Force -Recurse -Attributes ReparsePoint | Select-Object -First 1) {
        throw "Scratch contains a reparse point: $expected"
    }
    Remove-Item -LiteralPath $actual.FullName -Recurse -Force
    $receipt.scratchRemoved = $true
    $receipt | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $receiptPath -Encoding utf8
}
