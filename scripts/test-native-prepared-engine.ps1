#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$PreparedManifest,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$Cargo
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$verify = Join-Path $PSScriptRoot 'Test-NativePreparedEngine.ps1'
$manifest = Get-Content -LiteralPath $PreparedManifest -Raw

function Assert-Rejected([string]$Expected, [scriptblock]$Check) {
    try {
        $null = & $Check
    } catch {
        if (!$_.Exception.Message.StartsWith($Expected, [StringComparison]::Ordinal)) { throw }
        "PASS: $Expected"
        return
    }
    throw "Expected rejection: $Expected"
}

$reference = (New-Item -ItemType Directory -Path "$output/reference").FullName
$prepared = (New-Item -ItemType Directory -Path "$output/prepared").FullName
foreach ($root in @($reference, $prepared)) {
    $manifest | Set-Content -LiteralPath "$root/.jueony-prepared.json"
    'control' | Set-Content -LiteralPath "$root/Cargo.toml"
    New-Item -ItemType Directory -Path "$root/src" | Out-Null
    'pub struct Control;' | Set-Content -LiteralPath "$root/src/lib.rs"
}
# Bind a small independent pin to the dependency fixture, without copying the real engine.
$fixture = Join-Path $output 'dependency-fixture'
foreach ($directory in @('apps/editor-native/src', 'engine/rhwp-wrap/src', 'engine/patches', 'scripts')) {
    New-Item -ItemType Directory -Path "$fixture/$directory" -Force | Out-Null
}
'// synthetic Cargo target' | Set-Content -LiteralPath "$fixture/apps/editor-native/src/lib.rs"
'// synthetic wrapper target' | Set-Content -LiteralPath "$fixture/engine/rhwp-wrap/src/lib.rs"
"[package]`nname = 'rhwp-wrap'`nversion = '0.1.0'`n[dependencies]`nrhwp = { path = '../../../prepared' }" |
    Set-Content -LiteralPath "$fixture/engine/rhwp-wrap/Cargo.toml"
'synthetic patch' | Set-Content -LiteralPath "$fixture/engine/patches/fixture.patch"
'synthetic PowerShell builder' | Set-Content -LiteralPath "$fixture/scripts/Build-DocumentEngine.ps1"
'synthetic shell builder' | Set-Content -LiteralPath "$fixture/scripts/build-document-engine-wsl.sh"
$pin = $manifest | ConvertFrom-Json
$pin.patches = @([ordered]@{
    name = 'fixture.patch'
    sha256 = (Get-FileHash -LiteralPath "$fixture/engine/patches/fixture.patch").Hash.ToLowerInvariant()
})
$identity = $pin.baseCommit + ($pin.patches | ConvertTo-Json -Compress) +
    (Get-FileHash -LiteralPath "$fixture/scripts/Build-DocumentEngine.ps1").Hash +
    (Get-FileHash -LiteralPath "$fixture/scripts/build-document-engine-wsl.sh").Hash
$pin.sourceId = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData(
    [Text.Encoding]::UTF8.GetBytes($identity))).Substring(0, 16).ToLowerInvariant()
foreach ($root in @($reference, $prepared)) {
    $pin | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath "$root/.jueony-prepared.json"
    "[package]`nname = 'rhwp'`nversion = '0.8.7'" | Set-Content -LiteralPath "$root/Cargo.toml"
}

$editorManifest = "$fixture/apps/editor-native/Cargo.toml"
$wrapperOnly = @'
[package]
name = "jueony-editor-native"
version = "0.1.0"
edition = "2024"

[dependencies]
rhwp-wrap = { path = "../../engine/rhwp-wrap" }
'@
$wrapperOnly | Set-Content -LiteralPath $editorManifest
$metadataCargo = if ($Cargo) { $Cargo } elseif ($env:CARGO) { $env:CARGO } else { 'cargo' }
function Update-FixtureLock {
    & $metadataCargo generate-lockfile --offline --manifest-path $editorManifest
    if ($LASTEXITCODE -ne 0) { throw 'Could not lock the offline dependency fixture.' }
}
Update-FixtureLock
$runDependencyFixture = { & $verify -Repository $fixture -PreparedEngine $prepared -ReferenceEngine $reference -Cargo $Cargo }
$receipt = & $runDependencyFixture
if ($receipt.sourceId -cne $pin.sourceId -or $receipt.sourceFileCount -ne 2) {
    throw 'Wrapper-only dependency fixture failed.'
}
'PASS: wrapper-only editor dependency'
$fixturePin = $pin | ConvertTo-Json -Depth 6
$run = $runDependencyFixture
$receipt = & $run
if ($receipt.sourceFileCount -ne 2) { throw 'Positive control failed.' }
'PASS: matching control'

foreach ($case in @('count', 'target', 'hash', 'sourceId')) {
    $pin = $fixturePin | ConvertFrom-Json
    $expected = switch ($case) {
        'count'  { $pin.patches = @($pin.patches | Select-Object -Skip 1); 'Engine patch count differs.' }
        'target' { $pin.patches[0].name = 'wrong-target.patch'; 'Engine patch target differs' }
        'hash'   { $pin.patches[0].sha256 = '0' * 64; 'Engine patch SHA-256 differs' }
        'sourceId' { $pin.sourceId = '0' * 16; 'Prepared engine input identity differs.' }
    }
    $pin | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath "$prepared/.jueony-prepared.json"
    Assert-Rejected $expected $run
}
$fixturePin | Set-Content -LiteralPath "$prepared/.jueony-prepared.json"
'pub struct Replacement;' | Set-Content -LiteralPath "$prepared/src/lib.rs"
Assert-Rejected 'Prepared source SHA-256 differs' $run
Remove-Item -LiteralPath "$prepared/src/lib.rs"
Assert-Rejected 'Prepared source is missing' $run
Copy-Item -LiteralPath "$reference/src/lib.rs" -Destination "$prepared/src/lib.rs"
'evidence' | Set-Content -LiteralPath "$prepared/src/unexpected.rs"
Assert-Rejected 'Unexpected prepared source' $run
Remove-Item -LiteralPath "$prepared/src/unexpected.rs"

$engine = 'engine = { package = "rhwp", path = "../../../prepared" }'
foreach ($scope in @('normal', 'build', 'dev', 'target normal', 'target build', 'target dev')) {
    $manifest = switch ($scope) {
        'normal'        { "$wrapperOnly`n$engine" }
        'build'         { "$wrapperOnly`n[build-dependencies]`n$engine" }
        'dev'           { "$wrapperOnly`n[dev-dependencies]`n$engine" }
        'target normal' { "$wrapperOnly`n[target.'cfg(windows)'.dependencies]`n$engine" }
        'target build'  { "$wrapperOnly`n[target.'cfg(windows)'.build-dependencies]`n$engine" }
        'target dev'    { "$wrapperOnly`n[target.'cfg(windows)'.dev-dependencies]`n$engine" }
    }
    $manifest | Set-Content -LiteralPath $editorManifest
    Assert-Rejected 'editor-native directly depends on rhwp.' $runDependencyFixture
    "PASS: aliased direct dependency in $scope scope"
}

$bridge = "$fixture/engine/bridge"
New-Item -ItemType Directory -Path "$bridge/src" -Force | Out-Null
'// synthetic bridge target' | Set-Content -LiteralPath "$bridge/src/lib.rs"
$bridgePackage = "[package]`nname = 'bridge'`nversion = '0.1.0'`nedition = '2024'"
$bridgeEditor = "$wrapperOnly`nhelper = { package = 'bridge', path = '../../engine/bridge' }"
"$wrapperOnly`n[dev-dependencies]`ndev_helper = { package = 'bridge', path = '../../engine/bridge' }" |
    Set-Content -LiteralPath $editorManifest
"$bridgePackage`n[dependencies]`nfacade = { package = 'rhwp-wrap', path = '../rhwp-wrap' }" |
    Set-Content -LiteralPath "$bridge/Cargo.toml"
Update-FixtureLock
$null = & $runDependencyFixture
'PASS: aliased development bridge through the local wrapper'

foreach ($scope in @('normal', 'build', 'dev', 'optional', 'target normal', 'target build', 'target dev')) {
    $editorWithBridge = switch ($scope) {
        'normal'       { $bridgeEditor }
        'build'        { "$wrapperOnly`n[build-dependencies]`nhelper = { package = 'bridge', path = '../../engine/bridge' }" }
        'dev'          { "$wrapperOnly`n[dev-dependencies]`nhelper = { package = 'bridge', path = '../../engine/bridge' }" }
        'optional'     { "$wrapperOnly`nhelper = { package = 'bridge', path = '../../engine/bridge', optional = true }" }
        'target normal' { "$wrapperOnly`n[target.'cfg(windows)'.dependencies]`nhelper = { package = 'bridge', path = '../../engine/bridge' }" }
        'target build'  { "$wrapperOnly`n[target.'cfg(windows)'.build-dependencies]`nhelper = { package = 'bridge', path = '../../engine/bridge' }" }
        'target dev'    { "$wrapperOnly`n[target.'cfg(windows)'.dev-dependencies]`nhelper = { package = 'bridge', path = '../../engine/bridge' }" }
    }
    $editorWithBridge | Set-Content -LiteralPath $editorManifest
    "$bridgePackage`n[target.'cfg(windows)'.dependencies]`ncore_engine = { package = 'rhwp', path = '../../../prepared' }" |
        Set-Content -LiteralPath "$bridge/Cargo.toml"
    Update-FixtureLock
    Assert-Rejected 'editor-native bypasses local rhwp-wrap: jueony-editor-native -> bridge -> rhwp' $runDependencyFixture
    "PASS: aliased transitive bypass in $scope scope"
}

$bridgeEditor | Set-Content -LiteralPath $editorManifest
"$bridgePackage`n[target.'cfg(unix)'.dependencies]`ncore_engine = { package = 'rhwp', path = '../../../prepared' }" |
    Set-Content -LiteralPath "$bridge/Cargo.toml"
Update-FixtureLock
$null = & $runDependencyFixture
'PASS: Windows audit excludes the Unix-only transitive bypass'
Assert-Rejected 'editor-native bypasses local rhwp-wrap: jueony-editor-native -> bridge -> rhwp' {
    & $verify -Repository $fixture -PreparedEngine $prepared -ReferenceEngine $reference -Cargo $Cargo -AllTargets
}
