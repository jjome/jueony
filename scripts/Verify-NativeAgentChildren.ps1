#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$TestExecutable,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [switch]$OpenAiPdf,
    [switch]$ClaudeWord,
    [string]$PdfToText,
    [string]$PdfFixture
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($OpenAiPdf -and $ClaudeWord) { throw 'Choose one Agent verification suite.' }
$executable = (Resolve-Path -LiteralPath $TestExecutable).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$before = (Get-FileHash -LiteralPath $executable).Hash
$pdfInputs = @()
if ($OpenAiPdf) {
    $PdfToText = (Resolve-Path -LiteralPath $PdfToText).ProviderPath
    $PdfFixture = (Resolve-Path -LiteralPath $PdfFixture).ProviderPath
    $pdfInputs = Get-FileHash -LiteralPath $PdfToText, $PdfFixture
}

function Invoke-Scenario([string]$Id, [string]$Test, [string]$Format = '', [string]$Scenario = '', [string]$Marker = '') {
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
    if ($OpenAiPdf) {
        $start.Environment['JUEONY_PDFTOTEXT'] = $PdfToText
        $start.Environment['JUEONY_PDF_UI_FIXTURE'] = $PdfFixture
    }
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
        if ($Marker) { $passed = $passed -and $log.Contains($Marker) }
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
if ($OpenAiPdf) {
    $wire = 'window::window_model_agent_test::native_openai_rewrite_wire_integration'
    foreach ($case in 'decline', 'stale', 'cancel', 'partial', 'unsupported', 'scope', 'apply') {
        $results += Invoke-Scenario "wire-$case" $wire -Scenario $case -Marker "wire ${case}: tool contract and source bytes verified"
    }
    $pdf = 'window::window_model_agent_test::native_pdf_chat_model_dispatch'
    foreach ($case in 'Approved', 'Cancelled', 'OtherChat', 'ChangedModel', 'ChangedDestination', 'ReplacedSource') {
        $results += Invoke-Scenario "pdf-$case" $pdf -Scenario $case -Marker "pdf ${case}: scope, dispatch and source bytes verified"
    }
} elseif ($ClaudeWord) {
    $results += Invoke-Scenario 'claude-wire' 'window::window_model_agent_test::window_claude_agent_test::native_claude_rewrite_winhttp_integration'
    $results += Invoke-Scenario 'word-reference' 'window::window_model_agent_test::native_word_reference_dispatch'
    $results += Invoke-Scenario 'workspace-import' 'workspace_dialog::tests::legacy_import_native_preview_cancel_approve_and_conflict'
} else {
    $review = 'window::window_tabs_test::window_agent_review_test::native_agent_review_queue_integration'
    foreach ($format in 'hwp', 'hwpx') {
        foreach ($scenario in 'Escape', 'Close', 'Stale', 'Apply', 'OwnerClose') {
            $results += Invoke-Scenario "$format-$scenario" $review $format $scenario
        }
    }
}
foreach ($file in $pdfInputs) {
    if ((Get-FileHash -LiteralPath $file.Path).Hash -ne $file.Hash) { throw 'PDF input or extractor changed.' }
}
if ((Get-FileHash -LiteralPath $executable).Hash -ne $before) { throw 'Test executable changed.' }
$failed = @($results | Where-Object status -ne 'PASS')
[ordered]@{
    status = if ($failed.Count) { 'AUTOMATED_FAIL' } else { 'AUTOMATED_PASS' }
    testExecutableSha256 = $before
    scenarios = $results
    pdfFixtureSha256 = if ($OpenAiPdf) { $pdfInputs[1].Hash }
    manualChecks = @{ realAccounts = 'NOT_RUN'; hancom2024 = 'NOT_RUN'; physicalPrint = 'NOT_RUN' }
} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $output 'agent-children.json') -Encoding utf8
if ($failed.Count) { throw "Isolated child checks failed: $($failed.id -join ', ')." }
