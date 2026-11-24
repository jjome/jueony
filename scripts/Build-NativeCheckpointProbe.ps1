#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceDirectory,
    [Parameter(Mandatory)][string]$CargoTargetDirectory,
    [Parameter(Mandatory)][string]$RustToolchainDirectory,
    [Parameter(Mandatory)][string]$MingwBinDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [switch]$IsolatedDesktopTests,
    [switch]$ModelLoopbackTests,
    [string]$ExistingCheckpointBuild
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$target = 'x86_64-pc-windows-gnu'
$source = (Resolve-Path -LiteralPath $SourceDirectory).ProviderPath
$cache = (Resolve-Path -LiteralPath $CargoTargetDirectory).ProviderPath
$toolchain = (Resolve-Path -LiteralPath $RustToolchainDirectory).ProviderPath
$mingw = (Resolve-Path -LiteralPath $MingwBinDirectory).ProviderPath
$out = (New-Item -Type Directory -Path $OutputDirectory).FullName
$libraryDirectory = if ($ExistingCheckpointBuild) {
    (Resolve-Path -LiteralPath $ExistingCheckpointBuild).ProviderPath
} else { $out }
$deps = Join-Path $cache "$target/debug/deps"
$compiler = Join-Path $toolchain 'bin/rustc.exe'
$linker = Join-Path $mingw 'x86_64-w64-mingw32-gcc.exe'
$runtime = Join-Path $toolchain "lib/rustlib/$target/lib/self-contained"
$blake = @(Get-ChildItem "$cache/$target/debug/build/blake3*/out" -Directory)
if ($blake.Count -ne 1) { throw 'Expected one cached blake3 native output directory.' }
$common = @('--target', $target, '-Cstrip=debuginfo', '-Ccodegen-units=4',
    "-Clinker=$linker", '-L', "dependency=$deps", '-L', "dependency=$cache/debug/deps",
    '-L', "dependency=$libraryDirectory", '-L', "native=$($blake[0].FullName)")

function Resolve-Crate([string]$name, [string]$version = '') {
    $matches = @(Get-ChildItem -LiteralPath $deps -Filter "lib$name-*.rlib")
    if ($version) {
        $matches = @($matches | Where-Object {
            $depFile = Join-Path $deps ($_.BaseName.Substring(3) + '.d')
            (Get-Content -LiteralPath $depFile -TotalCount 1).Contains("$name-$version")
        })
    }
    if ($matches.Count -ne 1) { throw "Expected one cached rlib for $name $version." }
    $matches[0].FullName
}

function Build([string]$name, [string[]]$arguments) {
    & $compiler @common @arguments *> (Join-Path $out "$name-build.log")
    if ($LASTEXITCODE) {
        Get-Content -LiteralPath (Join-Path $out "$name-build.log") -Tail 60
        throw "$name build failed with exit $LASTEXITCODE"
    }
}

$wrapper = Join-Path $source 'engine/rhwp-wrap/src/lib.rs'
$editor = Join-Path $source 'apps/editor-native/src'
$rhwp = Join-Path $deps 'librhwp.rlib'
$linkWrapper = @('--extern', "rhwp=$rhwp", '--extern', "png=$(Resolve-Crate png 0.18.1)")
$artifacts = @{
    rhwp = $rhwp
    sha2 = Resolve-Crate sha2 0.10.9
    png = Resolve-Crate png 0.18.1
}
foreach ($name in 'tempfile', 'serde', 'serde_json', 'windows_core', 'windows_numerics', 'windows', 'zeroize') {
    $artifacts[$name] = Resolve-Crate $name
}
$editorManifest = Join-Path $source 'apps/editor-native/Cargo.toml'
foreach ($entry in @(@{ name = 'roxmltree'; version = '0.21.1' }, @{ name = 'zip'; version = '8.6.0' })) {
    if (Select-String -LiteralPath $editorManifest -Pattern "^$($entry.name)\s*=") {
        $artifacts[$entry.name] = Resolve-Crate $entry.name $entry.version
    }
}
if (Select-String -LiteralPath "$source/engine/rhwp-wrap/Cargo.toml" -Pattern '^serde_json\s*=') {
    $linkWrapper += @('--extern', "serde_json=$($artifacts.serde_json)")
}
if (Select-String -LiteralPath "$source/engine/rhwp-wrap/Cargo.toml" -Pattern '^serde\s*=') {
    $linkWrapper += @('--extern', "serde=$($artifacts.serde)")
}
$externs = foreach ($name in ($artifacts.Keys | Where-Object { $_ -ne 'rhwp' } | Sort-Object)) {
    '--extern'; "$name=$($artifacts[$name])"
}
$externs += @('--extern', "rhwp_wrap=$libraryDirectory/librhwp_wrap.rlib")
$toolHashes = [ordered]@{}
foreach ($name in ($artifacts.Keys | Sort-Object)) {
    $toolHashes[$name] = (Get-FileHash -LiteralPath $artifacts[$name]).Hash
}
$toolHashes.rustc = (Get-FileHash -LiteralPath $compiler).Hash
$toolHashes.linker = (Get-FileHash -LiteralPath $linker).Hash
$toolHashes | ConvertTo-Json | Set-Content -LiteralPath "$out/build-input-sha256.json"

$previous = @{ PATH = $env:PATH; LIBRARY_PATH = $env:LIBRARY_PATH; TMP = $env:TMP; TEMP = $env:TEMP;
    CARGO_MANIFEST_DIR = $env:CARGO_MANIFEST_DIR; CARGO_PKG_VERSION = $env:CARGO_PKG_VERSION }
$scratch = (New-Item -Type Directory -Path "$out/tmp").FullName
try {
    $env:PATH = "$mingw;$env:PATH"
    $env:LIBRARY_PATH = $runtime
    $env:TMP = $scratch
    $env:TEMP = $scratch
    $env:CARGO_MANIFEST_DIR = Split-Path -Parent $editor
    $version = Select-String -LiteralPath $editorManifest -Pattern '^version *= *"([^"]+)"' | Select-Object -First 1
    if (!$version) { throw 'The editor Cargo package version was not found.' }
    $env:CARGO_PKG_VERSION = $version.Matches[0].Groups[1].Value
    $features = @()
    if ($IsolatedDesktopTests) { $features += @('--cfg', 'feature="native-isolated-desktop-tests"') }
    if ($ModelLoopbackTests) { $features += @('--cfg', 'feature="model-loopback-tests"') }
    $appExterns = $externs + @('--extern', "jueony_editor_native=$libraryDirectory/libjueony_editor_native.rlib")
    if (!$ExistingCheckpointBuild) {
        Build wrapper (@('--edition=2021', '--crate-name=rhwp_wrap', '--crate-type=rlib',
            '-o', "$out/librhwp_wrap.rlib", $wrapper) + $linkWrapper)
        Build editor-lib (@('--edition=2024', '--crate-name=jueony_editor_native', '--crate-type=rlib',
            '-o', "$out/libjueony_editor_native.rlib", "$editor/lib.rs") + $features + $externs)
        Build cli (@('--edition=2024', '--crate-name=jueony_doc', '-o', "$out/jueony-doc.exe",
            "$editor/bin/jueony-doc.rs") + $appExterns)
        Build wrapper-tests (@('--edition=2021', '--test', '--crate-name=rhwp_wrap',
            '-o', "$out/wrapper-tests.exe", $wrapper) + $linkWrapper)
        Build editor-lib-tests (@('--edition=2024', '--test', '--crate-name=jueony_editor_native',
            '-o', "$out/editor-lib-tests.exe", "$editor/lib.rs") + $features + $externs)
    }
    Build editor-app-tests (@('--edition=2024', '--test', '-o', "$out/editor-app-tests.exe",
        "$editor/main.rs") + $features + $appExterns)
} finally {
    foreach ($name in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process')
    }
}
