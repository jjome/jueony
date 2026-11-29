#requires -Version 7.0
param(
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{40}$')][string]$Commit,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$ToolsDirectory,
    [string]$ProbeCache = 'build/task17/target',
    [string]$ReleaseCacheDirectory,
    [ValidateRange(1, 4)][int]$Jobs = 2,
    [switch]$PrepareOnly
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repo = Split-Path -Parent $PSScriptRoot
$tools = (Resolve-Path -LiteralPath $ToolsDirectory).Path
$probeCachePath = (Resolve-Path -LiteralPath $ProbeCache).Path
$engine = Join-Path $repo 'build/rhwp-wrap/pinned-rhwp'
$pinPath = Join-Path $engine '.jueony-prepared.json'
$pin = Get-Content -LiteralPath $pinPath -Raw | ConvertFrom-Json
$toolchain = Join-Path $tools 'rustup/toolchains/1.93.1-x86_64-pc-windows-gnu'
$mingw = Join-Path $tools 'downloads/llvm-mingw-20261117-ucrt-x86_64/bin'
$cargo = (Resolve-Path -LiteralPath "$toolchain/bin/cargo.exe").Path
$rustc = (Resolve-Path -LiteralPath "$toolchain/bin/rustc.exe").Path
$linker = (Resolve-Path -LiteralPath "$mingw/x86_64-w64-mingw32-gcc.exe").Path
$target = 'x86_64-pc-windows-gnu'
if (!$ReleaseCacheDirectory) { $ReleaseCacheDirectory = Join-Path $repo 'build/cargo-cache/windows-gnu-release-checkpoint' }
if ($pin.baseCommit -ne '1a76570e833917d15817415a53c09ad61ab3203f') { throw 'Unexpected engine base.' }
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$out = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$source = (New-Item -ItemType Directory -Path "$out/source").FullName
$archive = "$out/checkpoint.tar"
& git -C $repo archive -o $archive $Commit apps/editor-native engine scripts/Build-DocumentEngine.ps1 scripts/build-document-engine-wsl.sh apps/editor/src-tauri/src/storage.rs fixtures/rag-evaluation
if ($LASTEXITCODE) { throw 'Checkpoint archive failed.' }
$archiveId = cmd /d /c "git get-tar-commit-id < `"$archive`""
if ($archiveId -cne $Commit) { throw 'Checkpoint archive revision mismatch.' }
& tar -xf $archive -C $source
if ($LASTEXITCODE) { throw 'Checkpoint extraction failed.' }

$patches = @(Get-ChildItem -LiteralPath "$source/engine/patches" -Filter '*.patch' | Sort-Object Name)
if ($pin.patches.Count -ne $patches.Count) { throw 'Engine patch count differs.' }
for ($i = 0; $i -lt $patches.Count; $i++) {
    $patch = $patches[$i]
    if ($pin.patches[$i].name -cne $patch.Name -or
        $pin.patches[$i].sha256 -ne (Get-FileHash -LiteralPath $patch.FullName).Hash) {
        throw "Prepared engine patch differs: $($patch.Name)"
    }
}
$engineInput = $pin.baseCommit + ($pin.patches | ConvertTo-Json -Compress) +
    (Get-FileHash "$source/scripts/Build-DocumentEngine.ps1").Hash +
    (Get-FileHash "$source/scripts/build-document-engine-wsl.sh").Hash
$engineId = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($engineInput))).Substring(0,16)
if ($pin.sourceId -ne $engineId) { throw 'Prepared engine input identity differs.' }
$engineParent = (New-Item -ItemType Directory -Path "$source/build/rhwp-wrap" -Force).FullName
Copy-Item -LiteralPath $engine -Destination $engineParent -Recurse
& "$PSScriptRoot/New-NativeAgentVerificationSource.ps1" -SourceDirectory $source -OutputDirectory "$out/keyboard-source" -PageTextboxAudit
$report = [ordered]@{
    commit = $Commit
    archiveSha256 = (Get-FileHash $archive).Hash
    engineSourceId = $pin.sourceId
    engineManifestSha256 = (Get-FileHash $pinPath).Hash
    cargoSha256 = (Get-FileHash $cargo).Hash
    rustcSha256 = (Get-FileHash $rustc).Hash
    target = $target
    release = 'NOT_RUN'
    keyboard = 'NOT_RUN'
}
function Write-Receipt {
    $report | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$out/results.json" -Encoding utf8
}
Write-Receipt
if ($PrepareOnly) { return }

$environment = @{}
try {
    $scratch = (New-Item -ItemType Directory -Path "$out/tmp").FullName
    $settings = @{
        CARGO_HOME = "$tools/cargo"; RUSTC = $rustc; PATH = "$mingw;$env:PATH"
        CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $linker
        CC_x86_64_pc_windows_gnu = $linker
        AR_x86_64_pc_windows_gnu = "$mingw/x86_64-w64-mingw32-ar.exe"
        LIBRARY_PATH = "$toolchain/lib/rustlib/$target/lib/self-contained"
        TMP = $scratch; TEMP = $scratch; APPDATA = $scratch; LOCALAPPDATA = $scratch
    }
    foreach ($name in $settings.Keys) {
        $environment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $settings[$name], 'Process')
    }
    $report.release = 'FAIL'
    $releaseCache = (New-Item -ItemType Directory -Path $ReleaseCacheDirectory -Force).FullName
    $releaseGuard = [IO.File]::Open((Join-Path $releaseCache 'checkpoint.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
    try {
        $messages = "$out/release-cargo.jsonl"
        $editorManifest = (Resolve-Path -LiteralPath "$source/apps/editor-native/Cargo.toml").ProviderPath
        & $cargo build --release --locked --offline --target $target --jobs $Jobs --lib --bins `
            --manifest-path $editorManifest --target-dir $releaseCache `
            --message-format=json-render-diagnostics > $messages 2> "$out/release-build.log"
        $report.releaseExitCode = $LASTEXITCODE
        if ($LASTEXITCODE -eq 0) {
            $executables = @(Get-Content -LiteralPath $messages | ForEach-Object { ConvertFrom-Json -InputObject $_ -AsHashtable } |
                Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.kind -contains 'bin' -and $_.executable -and
                    [IO.Path]::GetFullPath($_.manifest_path) -eq $editorManifest } |
                ForEach-Object { $_.executable } | Sort-Object -Unique)
            if (!$executables.Count) { throw 'Cargo reported no release executables for the editor manifest.' }
            $destination = (New-Item -ItemType Directory -Path "$out/cargo-target/$target/release" -Force).FullName
            $report.releaseBinaries = @(foreach ($executable in $executables) {
                $sealed = Join-Path $destination (Split-Path -Leaf $executable)
                Copy-Item -LiteralPath $executable -Destination $sealed
                @{ name = Split-Path -Leaf $sealed; sha256 = (Get-FileHash -LiteralPath $sealed).Hash }
            })
            $report.release = 'PASS'
        }
    } finally { $releaseGuard.Dispose() }
    Write-Receipt

    $report.keyboard = 'FAIL'
    & "$PSScriptRoot/Build-NativeCheckpointProbe.ps1" -SourceDirectory "$out/keyboard-source" `
        -CargoTargetDirectory $probeCachePath -RustToolchainDirectory $toolchain -MingwBinDirectory $mingw `
        -OutputDirectory "$out/keyboard-build" -IsolatedDesktopTests
    $executable = "$out/keyboard-build/editor-app-tests.exe"
    $report.keyboardExecutableSha256 = (Get-FileHash $executable).Hash
    & $executable --exact window::body_span_paste_test::native_shift_selection_across_a_paginated_body_and_undo `
        --test-threads=1 --nocapture *> "$out/keyboard.log"
    $report.keyboardExitCode = $LASTEXITCODE
    $log = Get-Content -LiteralPath "$out/keyboard.log" -Raw
    if ($report.keyboardExitCode -eq 0 -and $log -match '(?m)^test result: ok[.] 1 passed;' -and
        $log.Contains('pages.hwp: keyboard selection crossed') -and $log.Contains('pages.hwpx: keyboard selection crossed')) {
        $report.keyboard = 'PASS'
    }
    $report.keyboardLogSha256 = (Get-FileHash "$out/keyboard.log").Hash
} finally {
    Write-Receipt
    foreach ($name in $environment.Keys) {
        [Environment]::SetEnvironmentVariable($name, $environment[$name], 'Process')
    }
}
if ($report.release -ne 'PASS' -or $report.keyboard -ne 'PASS') {
    throw "Checkpoint verification did not pass. See $out/results.json."
}
