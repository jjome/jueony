#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$CheckpointBuild,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$build = (Resolve-Path -LiteralPath $CheckpointBuild).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$cases = @(
    @{ name = 'forced-recovery'; exe = 'editor-app-tests'; args = @('--exact','window::recovery_process_test::forced_editor_exit_restores_both_native_formats','--ignored'); min = 1 }
    @{ name = 'write-baseline'; exe = 'editor-lib-tests'; args = @('native_storage::tests::'); min = 1 }
    @{ name = 'native_recovery_flow'; exe = 'native_recovery_flow'; args = @(); min = 1 }
    @{ name = 'native_multipage_storage'; exe = 'native_multipage_storage'; args = @(); min = 1 }
    @{ name = 'native_section_break'; exe = 'native_section_break'; args = @(); min = 1 }
    @{ name = 'native_body_fonts'; exe = 'native_body_fonts'; args = @(); min = 1 }
    @{ name = 'font-menu-contract'; exe = 'editor-app-tests'; args = @('body_font_menu_keeps_the_unicode_selection_and_saves_both_formats'); min = 1 }
    @{ name = 'native_table_values'; exe = 'native_table_values'; args = @(); min = 2 }
    @{ name = 'native_table_formula_fill'; exe = 'native_table_formula_fill'; args = @(); min = 2 }
    @{ name = 'manual-calculation-menu'; exe = 'editor-app-tests'; args = @('--exact','window::window_table_calculation::tests::native_table_calculation_modal_round_trip','--ignored'); min = 1 }
)
$results = foreach ($case in $cases) {
    $exe = Join-Path $build "$($case.exe).exe"
    $binaryHash = (Get-FileHash -LiteralPath $exe).Hash
    $tmp = (New-Item -ItemType Directory -Path (Join-Path $output "$($case.name)-tmp")).FullName
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.CreateNoWindow = $true
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    foreach ($arg in ($case.args + @('--nocapture','--test-threads=1'))) { $start.ArgumentList.Add($arg) }
    $start.Environment['TEMP'] = $tmp
    $start.Environment['TMP'] = $tmp
    foreach ($key in @($start.Environment.Keys)) {
        if ($key.StartsWith('JUEONY_RECOVERY_PROCESS_TEST_') -or $key -eq 'JUEONY_CALCULATION_MODAL_TEST_WORKER') {
            $null = $start.Environment.Remove($key)
        }
    }
    $child = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $child.StandardOutput.ReadToEndAsync()
        $stderr = $child.StandardError.ReadToEndAsync()
        $finished = $child.WaitForExit(180000)
        if (!$finished) {
            $child.Kill($true)
            $child.WaitForExit()
        }
        $log = $stdout.GetAwaiter().GetResult() + $stderr.GetAwaiter().GetResult()
        $file = Join-Path $output "$($case.name).log"
        Set-Content -LiteralPath $file -Value $log -NoNewline -Encoding utf8
        $summary = [regex]::Matches($log, '(?m)^test result: ok[.] ([0-9]+) passed;') | Select-Object -Last 1
        $passed = $finished -and $child.ExitCode -eq 0 -and $summary -and
            [int]$summary.Groups[1].Value -ge $case.min
        if ((Get-FileHash -LiteralPath $exe).Hash -ne $binaryHash) { throw "Changed executable: $exe" }
        @{
            name = $case.name
            status = if ($passed) { 'PASS' } elseif (!$finished) { 'TIMEOUT' } else { 'FAIL' }
            exitCode = $child.ExitCode
            testsPassed = if ($summary) { [int]$summary.Groups[1].Value }
            binarySha256 = $binaryHash
            logSha256 = (Get-FileHash -LiteralPath $file).Hash
        }
    } finally {
        $child.Dispose()
    }
}
$failed = @($results | Where-Object status -ne 'PASS')
[ordered]@{
    status = if ($failed.Count) { 'AUTOMATED_FAIL' } else { 'AUTOMATED_PASS' }
    cases = @($results)
    manualChecks = @{ hancom2024 = 'NOT_RUN'; physicalIme = 'NOT_RUN'; realAccounts = 'NOT_RUN'; physicalPrint = 'NOT_RUN' }
} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $output 'checkpoint.json') -Encoding utf8
if ($failed.Count) { throw "Checkpoint failures: $($failed.name -join ', ')." }
