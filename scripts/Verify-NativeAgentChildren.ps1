#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$TestExecutable,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$executable = (Resolve-Path -LiteralPath $TestExecutable).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$before = (Get-FileHash -LiteralPath $executable).Hash

function Invoke-Scenario([string]$Id, [string]$Test, [string]$Format = '', [string]$Scenario = '') {
    $scratch = (New-Item -ItemType Directory -Path (Join-Path $output "$Id-tmp")).FullName
    $start = [Diagnostics.ProcessStartInfo]::new($executable)
    $start.CreateNoWindow = $true
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    foreach ($argument in '--exact', $Test, '--ignored', '--nocapture', '--test-threads=1') {
        $start.ArgumentList.Add($argument)
    }
    $start.Environment['TEMP'] = $scratch
    $start.Environment['TMP'] = $scratch
    $start.Environment['JUEONY_VERIFY_FORMAT'] = $Format
    $start.Environment['JUEONY_VERIFY_SCENARIO'] = $Scenario
    $child = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $child.StandardOutput.ReadToEndAsync()
        $stderr = $child.StandardError.ReadToEndAsync()
        $finished = $child.WaitForExit(30000)
        if (!$finished) {
            $child.Kill($true)
            $child.WaitForExit()
        }
        $log = $stdout.GetAwaiter().GetResult() + $stderr.GetAwaiter().GetResult()
        $logPath = Join-Path $output "$Id.log"
        Set-Content -LiteralPath $logPath -Value $log -NoNewline -Encoding utf8
        $passed = $finished -and $child.ExitCode -eq 0 -and $log -match '(?m)^test result: ok[.] 1 passed;'
        if ($Format) { $passed = $passed -and $log.Contains(("${Format}: $Scenario" + ', original preserved')) }
        @{
            id = $Id
            status = if ($passed) { 'PASS' } elseif (!$finished) { 'TIMEOUT' } else { 'FAIL' }
            exitCode = $child.ExitCode
            logSha256 = (Get-FileHash -LiteralPath $logPath).Hash
        }
    } finally {
        $child.Dispose()
    }
}

$results = @(Invoke-Scenario 'chat-model-menu' 'window::window_model_agent_test::native_model_agent_menu_integration')
$review = 'window::window_tabs_test::window_agent_review_test::native_agent_review_queue_integration'
foreach ($format in 'hwp', 'hwpx') {
    foreach ($scenario in 'Escape', 'Close', 'Stale', 'Apply', 'OwnerClose') {
        $results += Invoke-Scenario "$format-$scenario" $review $format $scenario
    }
}
if ((Get-FileHash -LiteralPath $executable).Hash -ne $before) { throw 'Test executable changed.' }
$failed = @($results | Where-Object status -ne 'PASS')
[ordered]@{
    status = if ($failed.Count) { 'AUTOMATED_FAIL' } else { 'AUTOMATED_PASS' }
    testExecutableSha256 = $before
    scenarios = $results
    manualChecks = @{ realAccounts = 'NOT_RUN'; hancom2024 = 'NOT_RUN'; physicalPrint = 'NOT_RUN' }
} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $output 'agent-children.json') -Encoding utf8
if ($failed.Count) { throw "Isolated child checks failed: $($failed.id -join ', ')." }
