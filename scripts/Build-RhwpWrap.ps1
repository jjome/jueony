#requires -Version 7.0
param(
    [ValidateSet('Prepare', 'Check', 'Build', 'Test')][string]$Action = 'Build',
    [ValidateSet('Wrapper', 'Editor')][string]$Component = 'Wrapper',
    [switch]$Release,
    [switch]$Offline,
    [switch]$IncludeIgnored,
    [ValidateRange(1, [int]::MaxValue)][int]$Jobs = 4
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'This native build script targets Windows. Run it in PowerShell 7 on Windows.' }
if ($IncludeIgnored -and $Action -ne 'Test') { throw '-IncludeIgnored requires -Action Test.' }

$root = Split-Path -Parent $PSScriptRoot
$build = Join-Path $root 'build/rhwp-wrap'
$pinnedSource = Join-Path $build 'pinned-rhwp'
$componentPath = if ($Component -eq 'Editor') { 'apps/editor-native' } else { 'engine/rhwp-wrap' }
$manifest = Join-Path $root "$componentPath/Cargo.toml"
$lock = Join-Path $root "$componentPath/Cargo.lock"
$environment = @{}

function Set-BuildEnvironment([string]$Name, [string]$Value) {
    if (!$environment.ContainsKey($Name)) {
        $environment[$Name] = [Environment]::GetEnvironmentVariable($Name, 'Process')
    }
    [Environment]::SetEnvironmentVariable($Name, $Value, 'Process')
}

function Prepare-EngineSource {
    # Use the bundled Python when available, ahead of the Windows Store alias.
    $node = Get-Command node.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($node) {
        $bundle = Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $node.Source))
        if ($bundle -and (Test-Path -LiteralPath (Join-Path $bundle 'python/python.exe') -PathType Leaf)) {
            Set-BuildEnvironment 'PATH' "$(Join-Path $bundle 'python');$env:PATH"
        }
    }

    $prepare = Join-Path $PSScriptRoot 'Build-DocumentEngine.ps1'
    $source = & pwsh -NoProfile -File $prepare -PrepareOnly | Select-Object -Last 1
    if ($LASTEXITCODE -ne 0 -or !$source) { throw 'Could not prepare the pinned rhwp source.' }

    $source = (Get-Item -LiteralPath $source).FullName
    $sourceManifest = Join-Path $source '.jueony-prepared.json'
    if (!(Test-Path -LiteralPath $sourceManifest -PathType Leaf)) { throw 'Prepared rhwp manifest is missing.' }

    $sourceHash = (Get-FileHash -LiteralPath $sourceManifest).Hash
    $existing = Get-Item -LiteralPath $pinnedSource -Force -ErrorAction SilentlyContinue
    if ($existing) {
        $existingManifest = Join-Path $pinnedSource '.jueony-prepared.json'
        if (!$existing.PSIsContainer -or $existing.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or
            !(Test-Path -LiteralPath $existingManifest -PathType Leaf)) {
            throw "Expected a generated rhwp source copy at $pinnedSource. Preserve the existing path and move it aside."
        }
        if ((Get-FileHash -LiteralPath $existingManifest).Hash -eq $sourceHash) { return $existingManifest }
    }

    $staged = Join-Path $build ('rhwp-stage-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $staged | Out-Null
    $skip = @('pkg', 'target', 'cargo-metadata.json', '.jueony-prepared.json')
    foreach ($item in (Get-ChildItem -LiteralPath $source -Force)) {
        if ($item.Name -notin $skip) { Copy-Item -LiteralPath $item.FullName -Destination $staged -Recurse }
    }
    Copy-Item -LiteralPath $sourceManifest -Destination $staged
    if ($existing) {
        # Keep the previous prepared input addressable when the source pin changes.
        Rename-Item -LiteralPath $pinnedSource -NewName ('previous-rhwp-' + [guid]::NewGuid().ToString('N'))
    }
    Rename-Item -LiteralPath $staged -NewName 'pinned-rhwp'
    return (Join-Path $pinnedSource '.jueony-prepared.json')
}

New-Item -ItemType Directory -Path $build -Force | Out-Null
$buildGuard = [IO.File]::Open((Join-Path $build 'build.lock'), [IO.FileMode]::OpenOrCreate,
                            [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
try {
    $sourceManifest = Prepare-EngineSource
    if ($Action -eq 'Prepare') { Write-Output $pinnedSource; return }
    if (!(Test-Path -LiteralPath $lock -PathType Leaf)) { throw "The checked-in Cargo.lock is missing for $Component." }

    $gnuHost = 'x86_64-pc-windows-gnu'
    $toolchain = "1.93.1-$gnuHost"
    $tools = Join-Path $root '.tools'
    $localCargo = Join-Path $tools 'cargo/bin/cargo.exe'
    $mingw = Join-Path $tools 'downloads/llvm-mingw-20261117-ucrt-x86_64/bin'
    $linker = Join-Path $mingw 'x86_64-w64-mingw32-gcc.exe'
    $runtimeLibraries = Join-Path $tools "rustup/toolchains/$toolchain/lib/rustlib/$gnuHost/lib/self-contained"
    $target = @()
    if ((Test-Path -LiteralPath $localCargo) -and (Test-Path -LiteralPath $linker) -and
        (Test-Path -LiteralPath (Join-Path $runtimeLibraries 'libgcc_eh.a'))) {
        $cargo = $localCargo
        Set-BuildEnvironment 'RUSTUP_HOME' (Join-Path $tools 'rustup')
        Set-BuildEnvironment 'CARGO_HOME' (Join-Path $tools 'cargo')
        Set-BuildEnvironment 'RUSTUP_TOOLCHAIN' $toolchain
        Set-BuildEnvironment 'CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER' $linker
        Set-BuildEnvironment 'CC_x86_64_pc_windows_gnu' $linker
        Set-BuildEnvironment 'AR_x86_64_pc_windows_gnu' (Join-Path $mingw 'x86_64-w64-mingw32-ar.exe')
        Set-BuildEnvironment 'LIBRARY_PATH' (($runtimeLibraries, $env:LIBRARY_PATH | Where-Object { $_ }) -join ';')
        Set-BuildEnvironment 'PATH' "$mingw;$(Split-Path -Parent $localCargo);$env:PATH"
        $target = @('--target', $gnuHost)
    } else {
        $cargo = (Get-Command cargo.exe -CommandType Application).Source
    }

    $arguments = @($Action.ToLowerInvariant(), '--locked', '--jobs', $Jobs, '--manifest-path', $manifest,
                   '--target-dir', (Join-Path $build 'target')) + $target
    if ($Offline) { $arguments += '--offline' }
    if ($Release) { $arguments += '--release' }
    if ($IncludeIgnored) { $arguments += @('--', '--include-ignored') }
    & $cargo @arguments
    if ($LASTEXITCODE -ne 0) { throw "Cargo $Action failed with exit code $LASTEXITCODE." }

    $sourceEvidence = Get-Content -LiteralPath $sourceManifest -Raw | ConvertFrom-Json
    $evidenceName = "verification-$($Component.ToLowerInvariant())-$($Action.ToLowerInvariant()).json"
    [ordered]@{
        action = $Action.ToLowerInvariant()
        component = $Component.ToLowerInvariant()
        includedIgnoredTests = [bool]$IncludeIgnored
        profile = $(if ($Release) { 'release' } else { 'dev' })
        cargo = (& $cargo --version)
        target = $(if ($target.Count) { $gnuHost } else { 'cargo-host' })
        engineCommit = $sourceEvidence.baseCommit
        sourceId = $sourceEvidence.sourceId
        patchCount = $sourceEvidence.patches.Count
        sourceManifestSha256 = (Get-FileHash -LiteralPath $sourceManifest).Hash.ToLowerInvariant()
        cargoLockSha256 = (Get-FileHash -LiteralPath $lock).Hash.ToLowerInvariant()
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $build $evidenceName) -Encoding utf8NoBOM
} finally {
    foreach ($name in $environment.Keys) { [Environment]::SetEnvironmentVariable($name, $environment[$name], 'Process') }
    $buildGuard.Dispose()
}
