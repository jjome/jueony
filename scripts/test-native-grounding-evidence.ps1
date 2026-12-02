#requires -Version 7.0
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'NativeGroundingEvidence.ps1')
$corpus = Join-Path (Split-Path -Parent $PSScriptRoot) 'fixtures/model-grounding-evaluation/cases.json'
$sha = (Get-FileHash -Algorithm SHA256 -LiteralPath $corpus).Hash.ToLowerInvariant()
$case = (Get-Content -LiteralPath $corpus -Raw | ConvertFrom-Json).cases[0].id
$common = @{ id = 'N037'; run = 1; model = 'test'; provider = 'local'; corpus_sha256 = $sha }
$plain = $common + @{ style = 'plain'; case = $case; outcome = 'ok'; reply = 'fixture'; pass = $true; checks = @(@{ name = 'check'; pass = $true }) }
$guarded = $common + @{ style = 'guarded'; case = $case; outcome = 'invalid_response'; failure = 'Refused'; reply = ''; pass = $false; checks = @(@{ name = 'check'; pass = $false }) }
$summary = $common + @{ case = 'summary'; scored = 2; passed = 1; request_failures = @() }
function Assert-Receipt($Records, $Complete) {
    # Use the JSONL reader's data types, including its treatment of arrays and integers.
    $decoded = @($Records | ForEach-Object { $_ | ConvertTo-Json -Depth 5 -Compress | ConvertFrom-Json })
    $gaps = @(Get-GroundingEvidenceGaps $decoded 'local' 'test' $corpus 'both' @($case))
    if (($gaps.Count -eq 0) -ne $Complete) { throw "Unexpected grounding verdict ($gaps)." }
}
Assert-Receipt @($plain, $guarded, $summary) $true
Assert-Receipt @(@{ id = 'N025'; case = 'minimal_reply' }) $false
Assert-Receipt @($plain, $summary) $false
Assert-Receipt @($plain, $plain, $summary) $false
Assert-Receipt @($plain, $guarded, $summary, $summary) $false
foreach ($mismatch in @(@{ model = 'other' }, @{ provider = 'other' }, @{ corpus_sha256 = 'other' }, @{ run = 2 },
    @{ outcome = 'timed_out' }, @{ pass = $false }, @{ case = 'unrequested' })) {
    $invalid = $plain.Clone()
    foreach ($name in $mismatch.Keys) { $invalid[$name] = $mismatch[$name] }
    Assert-Receipt @($invalid, $guarded, $summary) $false
}
$invalid = $summary.Clone()
$invalid.passed = 2
Assert-Receipt @($plain, $guarded, $invalid) $false
$invalid = $summary.Clone()
$invalid.request_failures = @('plain/missing')
Assert-Receipt @($plain, $guarded, $invalid) $false
'PASS complete N037 execution is independent of response quality and requires the selected run, each requested case and matching totals.'
