#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$PreparedEngine,
    [Parameter(Mandatory)][string]$ReferenceEngine,
    [string]$Repository = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Read-PreparedPin([string]$Directory) {
    $pin = Get-Content -LiteralPath (Join-Path $Directory '.jueony-prepared.json') -Raw | ConvertFrom-Json
    if ($pin.baseCommit -cne '1a76570e833917d15817415a53c09ad61ab3203f') { throw 'Unexpected engine base.' }
    if ($pin.patches.Count -ne $patches.Count) { throw 'Engine patch count differs.' }
    for ($i = 0; $i -lt $patches.Count; $i++) {
        if ($pin.patches[$i].name -cne $patches[$i].name) { throw "Engine patch target differs at index $i." }
        if ($pin.patches[$i].sha256 -ine $patches[$i].sha256) { throw "Engine patch SHA-256 differs: $($patches[$i].name)" }
    }
    if ($pin.sourceId -cne $sourceId) { throw 'Prepared engine input identity differs.' }
    return $pin
}

function Get-SourceInventory([string]$Directory) {
    $root = Get-Item -LiteralPath $Directory -Force
    if (!$root.PSIsContainer -or $root.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw "Expected a regular directory: $Directory"
    }
    $files = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    $pending = [Collections.Generic.Stack[string]]::new()
    $pending.Push($root.FullName)
    while ($pending.Count) {
        $parent = $pending.Pop()
        foreach ($item in (Get-ChildItem -LiteralPath $parent -Force)) {
            $relative = [IO.Path]::GetRelativePath($root.FullName, $item.FullName)
            if ($item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { throw "Unexpected reparse point: $relative" }
            if ($relative -cin @('pkg', 'target', 'cargo-metadata.json', 'jueony-build-wsl.sh', '.jueony-prepared.json')) { continue }
            if ($item.PSIsContainer) {
                $pending.Push($item.FullName)
            } else {
                $files.Add($relative, (Get-FileHash -LiteralPath $item.FullName).Hash)
            }
        }
    }
    return $files
}

$prepared = (Resolve-Path -LiteralPath $PreparedEngine).Path
$reference = (Resolve-Path -LiteralPath $ReferenceEngine).Path
if ($prepared.TrimEnd('\', '/') -ieq $reference.TrimEnd('\', '/')) { throw 'Use an independent prepared reference.' }
$patches = @(Get-ChildItem -LiteralPath "$Repository/engine/patches" -Filter '*.patch' -File | Sort-Object Name |
    ForEach-Object { [ordered]@{ name = $_.Name; sha256 = (Get-FileHash -LiteralPath $_.FullName).Hash.ToLowerInvariant() } })
if (!$patches.Count) { throw 'No engine patches found.' }
$engineInput = '1a76570e833917d15817415a53c09ad61ab3203f' + ($patches | ConvertTo-Json -Compress) +
    (Get-FileHash -LiteralPath "$Repository/scripts/Build-DocumentEngine.ps1").Hash +
    (Get-FileHash -LiteralPath "$Repository/scripts/build-document-engine-wsl.sh").Hash
$sourceId = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($engineInput))).Substring(0,16).ToLowerInvariant()
$null = Read-PreparedPin $prepared
$null = Read-PreparedPin $reference
$expected = Get-SourceInventory $reference
$actual = Get-SourceInventory $prepared
if (!$expected.Count) { throw 'Reference engine source is empty.' }
foreach ($path in $expected.Keys) {
    if (!$actual.ContainsKey($path)) { throw "Prepared source is missing: $path" }
    if ($actual[$path] -cne $expected[$path]) { throw "Prepared source SHA-256 differs: $path" }
}
foreach ($path in $actual.Keys) {
    if (!$expected.ContainsKey($path)) { throw "Unexpected prepared source: $path" }
}
[pscustomobject]@{ sourceId = $sourceId; patchCount = $patches.Count; sourceFileCount = $actual.Count }
