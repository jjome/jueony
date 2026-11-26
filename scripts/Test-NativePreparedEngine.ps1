#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$PreparedEngine,
    [Parameter(Mandatory)][string]$ReferenceEngine,
    [string]$Repository = (Split-Path -Parent $PSScriptRoot),
    [string]$Cargo,
    [switch]$AllTargets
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

function Resolve-MetadataCargo {
    if ($Cargo) { return $Cargo }
    if ($env:CARGO) { return $env:CARGO }
    $project = Split-Path -Parent $PSScriptRoot
    # Use the same pinned toolchain as Build-RhwpWrap.ps1, bypassing its rustup proxy.
    $launcher = '.tools/rustup/toolchains/1.93.1-x86_64-pc-windows-gnu/bin/cargo.exe'
    $local = Join-Path $project $launcher
    if (Test-Path -LiteralPath $local -PathType Leaf) { return $local }
    $git = Get-Command git -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($git -and (Test-Path -LiteralPath (Join-Path $project '.git') -PathType Leaf)) {
        $common = & $git.Source -C $project rev-parse --path-format=absolute --git-common-dir
        if ($LASTEXITCODE -eq 0 -and $common) {
            $local = Join-Path (Split-Path -Parent $common) $launcher
            if (Test-Path -LiteralPath $local -PathType Leaf) { return $local }
        }
    }
    return 'cargo'
}

function Assert-EditorEngineDependency([string]$Root) {
    $manifest = (Resolve-Path -LiteralPath "$Root/apps/editor-native/Cargo.toml").Path
    $wrapper = (Resolve-Path -LiteralPath "$Root/engine/rhwp-wrap").Path
    $program = Resolve-MetadataCargo
    $json = & $program metadata --offline --locked --no-deps --format-version 1 --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { throw 'Could not read editor-native Cargo dependency metadata.' }
    $metadata = $json | ConvertFrom-Json
    $editor = @($metadata.packages | Where-Object {
        $_.name -ceq 'jueony-editor-native' -and [IO.Path]::GetFullPath($_.manifest_path) -eq $manifest
    })
    if ($editor.Count -ne 1) { throw 'Expected the editor-native package in Cargo metadata.' }
    $direct = @($editor[0].dependencies | Where-Object { $_.name -ceq 'rhwp' })
    if ($direct.Count) {
        throw 'editor-native directly depends on rhwp. Use the local rhwp-wrap dependency.'
    }
    $adapter = @($editor[0].dependencies | Where-Object {
        $_.name -ceq 'rhwp-wrap' -and $null -eq $_.kind -and $null -eq $_.target -and
            !$_.optional -and $_.path -and [IO.Path]::GetFullPath($_.path) -eq $wrapper
    })
    if ($adapter.Count -ne 1) { throw 'Expected one unconditional local rhwp-wrap dependency in editor-native.' }

    # The standard Windows audit uses the same target as the native release.
    $platform = if ($AllTargets) { @() } else { @('--filter-platform', 'x86_64-pc-windows-gnu') }
    $json = & $program metadata --offline --locked --all-features --format-version 1 --manifest-path $manifest @platform
    if ($LASTEXITCODE -ne 0) { throw 'Could not resolve the offline editor-native Cargo dependency graph.' }
    $graph = $json | ConvertFrom-Json
    $canonicalWrapper = Join-Path $wrapper 'Cargo.toml'
    $wrapperPackage = @($graph.packages | Where-Object {
        $_.name -ceq 'rhwp-wrap' -and [IO.Path]::GetFullPath($_.manifest_path) -eq $canonicalWrapper
    })
    if ($wrapperPackage.Count -ne 1 -or !$graph.resolve) {
        throw 'Expected the local rhwp-wrap in the resolved Cargo graph.'
    }

    # Removing the exact local wrapper leaves only paths that can bypass it.
    $packages = [Collections.Generic.Dictionary[string,object]]::new([StringComparer]::Ordinal)
    foreach ($package in $graph.packages) { $packages.Add($package.id, $package) }
    $nodes = [Collections.Generic.Dictionary[string,object]]::new([StringComparer]::Ordinal)
    foreach ($node in $graph.resolve.nodes) { $nodes.Add($node.id, $node) }
    $pending = [Collections.Generic.Queue[object]]::new()
    $visited = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $rootId = $editor[0].id
    $null = $visited.Add($rootId)
    $pending.Enqueue(@{ Id = $rootId; Path = $editor[0].name })
    while ($pending.Count) {
        $entry = $pending.Dequeue()
        if (!$nodes.ContainsKey($entry.Id)) { throw 'Incomplete editor-native Cargo dependency graph.' }
        foreach ($edge in $nodes[$entry.Id].deps) {
            if ($edge.pkg -ceq $wrapperPackage[0].id -or !$visited.Add($edge.pkg)) { continue }
            if (!$packages.ContainsKey($edge.pkg)) { throw 'Incomplete editor-native Cargo package metadata.' }
            $name = $packages[$edge.pkg].name
            $path = "$($entry.Path) -> $name"
            if ($name -ceq 'rhwp') { throw "editor-native bypasses local rhwp-wrap: $path" }
            $pending.Enqueue(@{ Id = $edge.pkg; Path = $path })
        }
    }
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
Assert-EditorEngineDependency $Repository
[pscustomobject]@{ sourceId = $sourceId; patchCount = $patches.Count; sourceFileCount = $actual.Count }
