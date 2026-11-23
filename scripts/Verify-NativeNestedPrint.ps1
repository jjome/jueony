#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceDirectory,
    [Parameter(Mandatory)][string]$CheckpointBuild,
    [Parameter(Mandatory)][string]$CargoTargetDirectory,
    [Parameter(Mandatory)][string]$RustToolchainDirectory,
    [Parameter(Mandatory)][string]$MingwBinDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$source = (Resolve-Path -LiteralPath $SourceDirectory).ProviderPath
$exact = (Resolve-Path -LiteralPath $CheckpointBuild).ProviderPath
$cache = (Resolve-Path -LiteralPath $CargoTargetDirectory).ProviderPath
$toolchain = (Resolve-Path -LiteralPath $RustToolchainDirectory).ProviderPath
$mingw = (Resolve-Path -LiteralPath $MingwBinDirectory).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -Type Directory -Path $OutputDirectory).FullName
$scratch = (New-Item -Type Directory -Path "$output/tmp").FullName
$target = 'x86_64-pc-windows-gnu'
$deps = "$cache/$target/debug/deps"
$rustc = "$toolchain/bin/rustc.exe"
$blake = @(Get-ChildItem "$cache/$target/debug/build/blake3*/out" -Directory)
if ($blake.Count -ne 1) { throw 'Expected one cached blake3 native output directory.' }
$editor = "$source/apps/editor-native"
$fixture = "$editor/tests/fixtures/nested-cell-state.hwpx"
$parity = Join-Path $PSScriptRoot 'native-verification/print_memory_parity.rs'
$nested = Join-Path $PSScriptRoot 'native-verification/nested_cell_snapshot.rs'
$tracked = @("$editor/src/print_sink.rs", $fixture, "$exact/editor-app-tests.exe",
    "$exact/editor-lib-tests.exe", "$exact/libjueony_editor_native.rlib", $parity, $nested)
$before = Get-FileHash -LiteralPath $tracked

function Invoke-Logged([string]$Executable, [string[]]$Arguments, [string]$Log) {
    & $Executable @Arguments *> (Join-Path $output $Log)
    if ($LASTEXITCODE) {
        Get-Content -LiteralPath (Join-Path $output $Log) -Tail 50
        throw "$Log failed with exit $LASTEXITCODE."
    }
}

function Invoke-ExactTest([string]$Executable, [string]$TestName, [string]$Log) {
    Invoke-Logged $Executable @('--exact', $TestName, '--nocapture', '--test-threads=1') $Log
    if (!(Select-String -LiteralPath (Join-Path $output $Log) -Pattern '^test result: ok[.] 1 passed;')) {
        throw "The exact filter did not run one passing test in $Log."
    }
}

$common = @('--edition=2024', '--target', $target, '-Cstrip=debuginfo', '-Ccodegen-units=4',
    "-Clinker=$mingw/x86_64-w64-mingw32-gcc.exe", '-L', "dependency=$deps", '-L', "dependency=$cache/debug/deps",
    '-L', "dependency=$exact", '-L', "native=$($blake[0].FullName)",
    '--extern', "jueony_editor_native=$exact/libjueony_editor_native.rlib")
$externs = @('--extern', "rhwp_wrap=$exact/librhwp_wrap.rlib")
foreach ($name in 'windows', 'windows_core', 'windows_numerics', 'serde', 'serde_json', 'zeroize', 'tempfile', 'sha2', 'png') {
    $libraries = @(Get-ChildItem -LiteralPath $deps -Filter "lib$name-*.rlib")
    $version = switch ($name) { 'sha2' { '0.10.9' } 'png' { '0.18.1' } default { '' } }
    if ($version) {
        $libraries = @($libraries | Where-Object {
            $depFile = Join-Path $deps ($_.BaseName.Substring(3) + '.d')
            (Get-Content -LiteralPath $depFile -TotalCount 1).Contains("$name-$version")
        })
    }
    if ($libraries.Count -ne 1) { throw "Expected one cached rlib for $name." }
    $externs += @('--extern', "$name=$($libraries[0].FullName)")
}

$previous = @{ PATH = $env:PATH; LIBRARY_PATH = $env:LIBRARY_PATH; TMP = $env:TMP; TEMP = $env:TEMP }
try {
    $env:PATH = "$mingw;$env:PATH"
    $env:LIBRARY_PATH = "$toolchain/lib/rustlib/$target/lib/self-contained"
    $env:TEMP = $scratch
    $env:TMP = $scratch
    Invoke-Logged $rustc ($common + @($nested, '-o', "$output/nested-probe.exe")) 'nested-build.log'
    Invoke-Logged "$output/nested-probe.exe" @($fixture, "$output/synthetic-profile") 'nested-run.log'
    Invoke-ExactTest "$exact/editor-lib-tests.exe" 'view_preferences::tests::real_nested_cell_paths_restore_in_hwp_and_hwpx' 'nested-exact.log'
    Invoke-ExactTest "$exact/editor-app-tests.exe" 'print_workflow::tests::print_worker_renders_only_relative_offsets_of_the_approved_contiguous_source' 'print-order-exact.log'
    Invoke-ExactTest "$exact/editor-app-tests.exe" 'print_sink::tests::winrt_color_pages_stream_in_selected_order_through_memory_dc_without_spooling' 'print-memory-exact.log'

    # The added test runs inside the existing test module to access its memory DC and fixture.
    $overlay = (New-Item -Type Directory -Path "$output/overlay").FullName
    Copy-Item -LiteralPath "$editor/src" -Destination $overlay -Recurse
    $null = New-Item -Type Directory -Path "$overlay/tests"
    Copy-Item -LiteralPath "$editor/tests/fixtures" -Destination "$overlay/tests" -Recurse
    Copy-Item -LiteralPath $parity -Destination "$overlay/src/checkpoint_print_parity.rs"
    $sink = Get-Content -LiteralPath "$editor/src/print_sink.rs" -Raw
    if (!$sink.Contains('fn imposition_fixture()') -or !$sink.TrimEnd().EndsWith('}')) {
        throw 'The expected print test module was not found.'
    }
    $sink = $sink.TrimEnd()
    $sink = $sink.Substring(0, $sink.Length - 1) + "    include!(`"checkpoint_print_parity.rs`");`n}`n"
    Set-Content -LiteralPath "$overlay/src/print_sink.rs" -Value $sink -NoNewline -Encoding utf8
    Invoke-Logged $rustc ($common + $externs + @('--test', "$overlay/src/main.rs", '-o', "$output/parity-tests.exe")) 'parity-build.log'
    Invoke-ExactTest "$output/parity-tests.exe" 'print_sink::tests::checkpoint_reverse_odd_and_even_paint_only_selected_slots' 'parity-memory.log'
} finally {
    foreach ($name in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process')
    }
    foreach ($inputFile in $before) {
        if ((Get-FileHash -LiteralPath $inputFile.Path).Hash -ne $inputFile.Hash) {
            throw "Checkpoint input changed: $($inputFile.Path)"
        }
    }
}
[ordered]@{
    status = 'AUTOMATED_PASS'
    fixtureAndBinariesPreserved = $true
    logs = @(Get-ChildItem -LiteralPath $output -Filter '*.log' -File | ForEach-Object {
        @{ name = $_.Name; sha256 = (Get-FileHash -LiteralPath $_.FullName).Hash }
    })
    manualChecks = @{ physicalF5AndTabSwitch = 'NOT_RUN'; physicalPrintAndSpooler = 'NOT_RUN';
        hancom2024 = 'NOT_RUN'; screenReaderAndIme = 'NOT_RUN'; realAgentAccounts = 'NOT_RUN'; finalRelease = 'NOT_RUN' }
} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$output/nested-print-checkpoint.json" -Encoding utf8
