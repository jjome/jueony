#requires -Version 7.0
param(
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{40}$')][string]$Commit,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$ToolsDirectory,
    [string]$ProbeCache,
    [string]$ReleaseCacheDirectory,
    [switch]$IsolatedCache,
    [string]$EngineSourceDirectory,
    [ValidateRange(1, 4)][int]$Jobs = 2,
    [switch]$PrepareOnly
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repo = Split-Path -Parent $PSScriptRoot
$tools = (Resolve-Path -LiteralPath $ToolsDirectory).Path
$probeCachePath = if ($ProbeCache) { (Resolve-Path -LiteralPath $ProbeCache).Path }
$engine = if ($EngineSourceDirectory) { (Resolve-Path -LiteralPath $EngineSourceDirectory).ProviderPath }
          else { Join-Path $repo 'build/rhwp-wrap/pinned-rhwp' }
$pinPath = Join-Path $engine '.jueony-prepared.json'
$pin = Get-Content -LiteralPath $pinPath -Raw | ConvertFrom-Json
$toolchain = Join-Path $tools 'rustup/toolchains/1.93.1-x86_64-pc-windows-gnu'
$mingw = Join-Path $tools 'downloads/llvm-mingw-20261117-ucrt-x86_64/bin'
$cargo = (Resolve-Path -LiteralPath "$toolchain/bin/cargo.exe").Path
$rustc = (Resolve-Path -LiteralPath "$toolchain/bin/rustc.exe").Path
$linker = (Resolve-Path -LiteralPath "$mingw/x86_64-w64-mingw32-gcc.exe").Path
$target = 'x86_64-pc-windows-gnu'
if ($pin.baseCommit -ne '1a76570e833917d15817415a53c09ad61ab3203f') { throw 'Unexpected engine base.' }
function Enter-ReleaseCache([string]$path) {
    $deadline = [DateTime]::UtcNow.AddMinutes(30)
    while ($true) {
        try { return [IO.File]::Open($path, 'OpenOrCreate', 'ReadWrite', 'None') }
        catch [IO.IOException] {
            if (($_.Exception.HResult -band 0xffff) -notin 32, 33 -or [DateTime]::UtcNow -ge $deadline) { throw }
            Start-Sleep -Seconds 2
        }
    }
}
$runCheckpoint = {
    param($out, $scratch, $releaseCache)
    $source = (New-Item -ItemType Directory -Path "$scratch/source").FullName
    $archive = "$scratch/checkpoint.tar"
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
    $engineCopy = (New-Item -ItemType Directory -Path "$source/build/rhwp-wrap/pinned-rhwp" -Force).FullName
    Get-ChildItem -LiteralPath $engine -Force |
        Where-Object { $_.Name -notin 'target', 'pkg', 'cargo-metadata.json' } |
        Copy-Item -Destination $engineCopy -Recurse
    & "$PSScriptRoot/New-NativeAgentVerificationSource.ps1" -SourceDirectory $source -OutputDirectory "$scratch/keyboard-source" -PageTextboxAudit
    $report = [ordered]@{
        commit = $Commit
        archiveSha256 = (Get-FileHash $archive).Hash
        engineSourceId = $pin.sourceId
        engineManifestSha256 = (Get-FileHash $pinPath).Hash
        cargoSha256 = (Get-FileHash $cargo).Hash
        rustcSha256 = (Get-FileHash $rustc).Hash
        target = $target
        runnerSha256 = (Get-FileHash -LiteralPath "$PSScriptRoot/Verify-NativeReleaseCheckpoint.ps1").Hash
        probeRunnerSha256 = (Get-FileHash -LiteralPath "$PSScriptRoot/Build-NativeCheckpointProbe.ps1").Hash
        sourceGeneratorSha256 = (Get-FileHash -LiteralPath "$PSScriptRoot/New-NativeAgentVerificationSource.ps1").Hash
        linkerSha256 = (Get-FileHash -LiteralPath $linker).Hash
        cargoLockSha256 = (Get-FileHash -LiteralPath "$source/apps/editor-native/Cargo.lock").Hash
        keyboardTest = 'window::body_span_paste_test::native_shift_selection_across_a_paginated_body_and_undo'
        release = 'NOT_RUN'
        keyboard = 'NOT_RUN'
    }
    function Write-Receipt {
        $report | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$out/results.json" -Encoding utf8
    }
    Copy-Item -LiteralPath $pinPath -Destination "$out/engine-input.json"
    Write-Receipt
    if ($PrepareOnly) { return }

    $environment = @{}
    try {
        $profile = (New-Item -ItemType Directory -Path "$scratch/profile").FullName
        $settings = @{
            CARGO_HOME = "$tools/cargo"; RUSTC = $rustc; PATH = "$mingw;$env:PATH"
            CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $linker
            CC_x86_64_pc_windows_gnu = $linker
            AR_x86_64_pc_windows_gnu = "$mingw/x86_64-w64-mingw32-ar.exe"
            LIBRARY_PATH = "$toolchain/lib/rustlib/$target/lib/self-contained"
            TMP = $profile; TEMP = $profile; APPDATA = $profile; LOCALAPPDATA = $profile
        }
        foreach ($name in $settings.Keys) {
            $environment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
            [Environment]::SetEnvironmentVariable($name, $settings[$name], 'Process')
        }
        $report.release = 'FAIL'
        $releaseGuard = Enter-ReleaseCache (Join-Path $releaseCache 'checkpoint.lock')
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
        if ($probeCachePath) {
            & "$PSScriptRoot/Build-NativeCheckpointProbe.ps1" -SourceDirectory "$scratch/keyboard-source" `
                -CargoTargetDirectory $probeCachePath -RustToolchainDirectory $toolchain -MingwBinDirectory $mingw `
                -OutputDirectory "$scratch/keyboard-build" -IsolatedDesktopTests
            $executable = "$scratch/keyboard-build/editor-app-tests.exe"
        } else {
            $keyboardEngine = (New-Item -ItemType Directory -Path "$scratch/keyboard-source/build/rhwp-wrap/pinned-rhwp").FullName
            Get-ChildItem -LiteralPath "$source/build/rhwp-wrap/pinned-rhwp" -Force |
                Copy-Item -Destination $keyboardEngine -Recurse
            $probeManifest = (Resolve-Path -LiteralPath "$scratch/keyboard-source/apps/editor-native/Cargo.toml").ProviderPath
            $probeMessages = "$out/keyboard-cargo.jsonl"
            $executable = "$scratch/editor-app-tests.exe"
            $probeGuard = Enter-ReleaseCache (Join-Path $releaseCache 'checkpoint.lock')
            try {
                & $cargo test --no-run --release --locked --offline --target $target --jobs $Jobs `
                    --manifest-path $probeManifest --target-dir $releaseCache --bin jueony-editor-native `
                    --features native-isolated-desktop-tests --message-format=json-render-diagnostics `
                    > $probeMessages 2> "$out/keyboard-build.log"
                $report.keyboardBuildExitCode = $LASTEXITCODE
                if ($LASTEXITCODE) { throw 'Keyboard checkpoint build failed.' }
                $probeExecutables = @(Get-Content -LiteralPath $probeMessages |
                    ForEach-Object { ConvertFrom-Json -InputObject $_ -AsHashtable } |
                    Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable -and $_.profile.test -and
                        $_.target.name -eq 'jueony-editor-native' -and [IO.Path]::GetFullPath($_.manifest_path) -eq $probeManifest } |
                    ForEach-Object { $_.executable } | Sort-Object -Unique)
                if ($probeExecutables.Count -ne 1) { throw 'Expected one keyboard test executable from Cargo.' }
                Copy-Item -LiteralPath $probeExecutables[0] -Destination $executable
            } finally { $probeGuard.Dispose() }
        }
        $report.keyboardExecutableSha256 = (Get-FileHash $executable).Hash
        & $executable --exact $report.keyboardTest `
            --test-threads=1 --nocapture *> "$out/keyboard.log"
        $report.keyboardExitCode = $LASTEXITCODE
        $log = Get-Content -LiteralPath "$out/keyboard.log" -Raw
        if ($report.keyboardExitCode -eq 0 -and $log -match '(?m)^test result: ok[.] 1 passed;' -and
            $log.Contains('pages.hwp: keyboard selection crossed') -and $log.Contains('pages.hwpx: keyboard selection crossed')) {
            $report.keyboard = 'PASS'
        }
        $report.keyboardLogSha256 = (Get-FileHash "$out/keyboard.log").Hash
    } finally {
        foreach ($name in $environment.Keys) {
            [Environment]::SetEnvironmentVariable($name, $environment[$name], 'Process')
        }
        if (Test-Path -LiteralPath "$scratch/keyboard-build" -PathType Container) {
            $keyboardEvidence = (New-Item -ItemType Directory -Path "$out/keyboard-build").FullName
            Get-ChildItem -LiteralPath "$scratch/keyboard-build" -File |
                Where-Object { $_.Extension -in '.log', '.json' } |
                Copy-Item -Destination $keyboardEvidence
        }
        Write-Receipt
    }
    if ($report.release -ne 'PASS' -or $report.keyboard -ne 'PASS') {
        throw "Checkpoint verification did not pass. See $out/results.json."
    }
}

if ($PrepareOnly) {
    $out = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
    & $runCheckpoint $out $out $null
    return
}
& "$PSScriptRoot/Invoke-NativeVerificationBatch.ps1" -Commit $Commit -OutputDirectory $OutputDirectory `
    -CacheKey 'windows-gnu-release-checkpoint' -CacheDirectory $ReleaseCacheDirectory -IsolatedCache:$IsolatedCache `
    -Inputs @{ engineSourceId = $pin.sourceId; target = $target; profile = 'release'; jobs = $Jobs } `
    -Run $runCheckpoint
