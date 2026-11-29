#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceDirectory,
    [Parameter(Mandatory)][string]$EngineSourceDirectory,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$EngineManifestSha256
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Get-PlainDirectory([string]$path) {
    $item = Get-Item -LiteralPath $path -Force
    if (!$item.PSIsContainer) { throw "Expected a directory: $path" }
    for ($parent = $item; $null -ne $parent; $parent = $parent.Parent) {
        if ($parent.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "Unexpected reparse point: $($parent.FullName)"
        }
    }
    return $item
}

$source = Get-PlainDirectory $SourceDirectory
if ($source.Parent.Name -cnotmatch '^\.scratch-[a-f0-9]{32}$') {
    throw 'Engine paths may be rewritten only in a source directory created inside a verification scratch folder.'
}
$engine = Get-PlainDirectory $EngineSourceDirectory
$prefix = $source.Parent.FullName + [IO.Path]::DirectorySeparatorChar
if ($engine.FullName.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) -or
    $engine.Name -cnotmatch '^source-[a-f0-9]{16}$' -or
    $engine.Parent.Name -cne 'rhwp-engine' -or $engine.Parent.Parent.Name -cne 'build') {
    throw 'Use an external canonical build/rhwp-engine/source-<id> directory.'
}

$pin = Get-Item -LiteralPath (Join-Path $engine.FullName '.jueony-prepared.json') -Force
if ($pin.PSIsContainer -or ($pin.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw 'Expected a regular prepared engine manifest.'
}
$pinSha = (Get-FileHash -LiteralPath $pin.FullName).Hash
if ($pinSha -ine $EngineManifestSha256) { throw 'Prepared engine manifest SHA-256 differs.' }
$pinData = Get-Content -LiteralPath $pin.FullName -Raw | ConvertFrom-Json
if ($pinData.baseCommit -cne '1a76570e833917d15817415a53c09ad61ab3203f' -or
    $engine.Name -cne "source-$($pinData.sourceId)") {
    throw 'Prepared engine identity differs from the canonical source address.'
}

$stable = $engine.FullName.Replace('\', '/')
$local = '../../build/rhwp-wrap/pinned-rhwp'
$rewrites = @(
    @{ Path = 'apps/editor-native/Cargo.toml'; Entries = @("$local/vendor/svg2pdf") }
    @{ Path = 'engine/rhwp-wrap/Cargo.toml'; Entries = @($local, "$local/vendor/svg2pdf") }
)
$prepared = foreach ($rewrite in $rewrites) {
    $path = Join-Path $source.FullName $rewrite.Path
    $null = Get-PlainDirectory (Split-Path -Parent $path)
    $file = Get-Item -LiteralPath $path -Force
    $lock = Get-Item -LiteralPath (Join-Path $file.DirectoryName 'Cargo.lock') -Force
    foreach ($inputFile in $file, $lock) {
        if ($inputFile.PSIsContainer -or ($inputFile.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Expected a regular Cargo input: $($inputFile.FullName)"
        }
    }
    $content = [IO.File]::ReadAllText($file.FullName)
    foreach ($entry in $rewrite.Entries) {
        $from = 'path = ' + (ConvertTo-Json -InputObject $entry -Compress)
        $to = 'path = ' + (ConvertTo-Json -InputObject ($entry.Replace($local, $stable)) -Compress)
        if ([regex]::Matches($content, [regex]::Escape($from)).Count -ne 1) {
            throw "Expected one Cargo path entry '$from' in $($rewrite.Path)."
        }
        $content = $content.Replace($from, $to)
    }
    @{
        path = $rewrite.Path
        fullPath = $file.FullName
        content = $content
        originalSha256 = (Get-FileHash -LiteralPath $file.FullName).Hash
        lockSha256 = (Get-FileHash -LiteralPath $lock.FullName).Hash
    }
}

[pscustomobject]@{
    enginePath = $engine.FullName
    engineSourceId = $pinData.sourceId
    engineManifestSha256 = $pinSha
    manifests = @(foreach ($manifest in $prepared) {
        [IO.File]::WriteAllText($manifest.fullPath, $manifest.content)
        @{
            path = $manifest.path
            originalSha256 = $manifest.originalSha256
            resolvedSha256 = (Get-FileHash -LiteralPath $manifest.fullPath).Hash
            lockSha256 = $manifest.lockSha256
        }
    })
}
