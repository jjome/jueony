# Returns evidence gaps for one invocation, before results from different runs can be compared.
function Get-GroundingEvidenceGaps($Rows, $Provider, $Model, $CorpusPath, $Style, $CaseIds) {
    $bytes = [IO.File]::ReadAllBytes($CorpusPath)
    $stream = [IO.MemoryStream]::new($bytes)
    try { $digest = (Get-FileHash -Algorithm SHA256 -InputStream $stream).Hash.ToLowerInvariant() }
    finally { $stream.Dispose() }
    $corpus = [Text.Encoding]::UTF8.GetString($bytes).TrimStart([char]0xFEFF) | ConvertFrom-Json
    $ids = @($corpus.cases | ForEach-Object { $_.id })
    if (!$ids.Count -or $ids -ccontains 'summary') { 'invalid_corpus_case_ids'; return }
    $selected = if ($CaseIds) { $CaseIds } else { $ids }
    $styles = if ($Style -ceq 'both') { 'guarded', 'plain' } else { $Style }
    $missing = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($caseId in $selected) {
        if ($ids -cnotcontains $caseId) { 'unknown_requested_case'; return }
        foreach ($promptStyle in $styles) {
            if (!$missing.Add("$promptStyle/$caseId")) { 'duplicate_requested_case'; return }
        }
    }
    $expected = $missing.Count
    $ledger = @($Rows | Where-Object { $_.id -ceq 'N037' })
    $summaries = @($ledger | Where-Object { $_.case -ceq 'summary' })
    if ($summaries.Count -ne 1) { 'one_grounding_summary'; return }
    $summary = $summaries[0]
    if ($summary.run -isnot [long] -and $summary.run -isnot [int]) { 'missing_run_id'; return }
    $passed = 0
    foreach ($row in $ledger) {
        if ($row.provider -cne $Provider -or $row.model -cne $Model -or $row.corpus_sha256 -cne $digest -or
            ![object]::Equals($row.run, $summary.run)) { 'grounding_run_identity'; return }
        if ($row.case -ceq 'summary') { continue }
        if (!$missing.Remove("$($row.style)/$($row.case)")) { 'duplicate_or_unrequested_grounding_case'; return }
        $answered = $row.outcome -ceq 'ok' -and $null -eq $row.failure
        # These outcomes are scored as empty answers by the Rust evaluator.
        $empty = $row.outcome -ceq 'invalid_response' -and $row.failure -cin 'Refused', 'EmptyResponse', 'Incomplete' -and $row.reply -ceq ''
        if ((!$answered -and !$empty) -or $row.reply -isnot [string] -or $row.pass -isnot [bool] -or
            $row.checks -isnot [array] -or !$row.checks.Count) { 'unscored_grounding_response'; return }
        $allPass = $true
        foreach ($check in $row.checks) {
            if ($check.pass -isnot [bool] -or [string]::IsNullOrEmpty($check.name)) { 'invalid_grounding_check'; return }
            if (!$check.pass) { $allPass = $false }
        }
        if ($row.pass -ne $allPass) { 'grounding_case_score'; return }
        if ($allPass) { $passed++ }
    }
    if ($missing.Count) { 'missing_grounding_cases' }
    if (($summary.scored -isnot [long] -and $summary.scored -isnot [int]) -or $summary.scored -ne $expected -or
        ($summary.passed -isnot [long] -and $summary.passed -isnot [int]) -or $summary.passed -ne $passed -or
        $summary.request_failures -isnot [array] -or $summary.request_failures.Count) { 'grounding_summary_totals' }
}
