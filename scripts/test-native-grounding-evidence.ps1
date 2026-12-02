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

# Exercise the account verdict from the shared runner without loading credentials or launching Cargo.
$runner = [scriptblock]::Create((Get-Content -LiteralPath (Join-Path $PSScriptRoot 'Invoke-NativeLiveProviderCheck.ps1') -Raw)).Ast
$gate = $runner.Find({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
    $node.Name -ceq 'Get-AccountEvidenceGaps' }, $true)
. ([scriptblock]::Create($gate.Extent.Text))
$stream = [IO.MemoryStream]::new([Text.Encoding]::UTF8.GetBytes('model'))
try { $modelSha = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash.ToLowerInvariant() } finally { $stream.Dispose() }
$wire = @{ official_tls = $true; http_status = 200; request_id_sha256 = 'a' * 64; reported_model_sha256 = $modelSha }
$common = @{ id = 'N024/N027'; provider = 'gemini'; credential = 'google-account'; run = 1 }
$reply = $common + $wire + @{ case = 'minimal_reply'; outcome = 'ok'; selection_matches = $true; model = 'model'; reply_chars = 1;
    reply_sha256 = 'b' * 64; reported_model_matches_selection = $true }
$tool = $common + @{ case = 'structured_reply'; model = 'model'; outcome = 'ok' }
$cases = @($reply, $tool)
foreach ($pair in @('invalid_key/authentication_failed','unknown_model/model_not_found','empty_request/local_configuration',
    'cancel_before_send/cancelled','cancel_while_waiting/cancelled','time_limit/timed_out')) {
    $name, $outcome = $pair.Split('/')
    $cases += $common + @{ case = $name; outcome = $outcome }
}
$follow = $common.Clone()
$follow.run = 2 # The explicitly requested final revocation uses its own libtest process.
$lifecycle = @(($follow + @{case = 'account_status'; outcome = 'connected'; renewable = $true}),
    ($follow + $wire + @{case = 'account_request'; outcome = 'ok'}),
    ($follow + @{case = 'account_token_replacement'; outcome = 'ok'; access_replaced = $true; lease_seconds = 3600}),
    ($follow + $wire + @{case = 'account_request_after_reopen'; outcome = 'ok'}))
function Assert-AccountReceipt($Records, $Complete, $NeedLifecycle, $Pin) {
    $decoded = @($Records | ForEach-Object { $_ | ConvertTo-Json -Depth 5 -Compress | ConvertFrom-Json })
    $gaps = @(Get-AccountEvidenceGaps $decoded 'gemini' 'google-account' 'model' $Pin @() $NeedLifecycle)
    if (($gaps.Count -eq 0) -ne $Complete) { throw "Unexpected account verdict ($gaps)." }
}
Assert-AccountReceipt $cases $true $false
Assert-AccountReceipt $cases $false $true
Assert-AccountReceipt ($cases + $lifecycle) $true $true
Assert-AccountReceipt ($cases + $lifecycle[0..2]) $false $true
Assert-AccountReceipt ($cases + $lifecycle + @($lifecycle[3])) $false $true
Assert-AccountReceipt ($cases + @($tool)) $false $false
Assert-AccountReceipt ($cases + @(($common + @{case = 'structured_reply'; outcome = 'timed_out'}))) $false $false
Assert-AccountReceipt ($cases[1..($cases.Count - 1)]) $false $false
foreach ($change in @(@{official_tls = $false}, @{http_status = 401}, @{request_id_sha256 = $null}, @{credential = 'api-key'},
    @{model = 'other'}, @{selection_matches = $false}, @{reported_model_sha256 = ('d' * 64)}, @{reported_model_matches_selection = $false}, @{run = 7})) {
    $other = $reply.Clone()
    foreach ($name in $change.Keys) { $other[$name] = $change[$name] }
    Assert-AccountReceipt (@($other) + $cases[1..($cases.Count - 1)]) $false $false
}
$aliased = $reply.Clone()
$aliased.reported_model_sha256 = 'c' * 64
$aliased.reported_model_matches_selection = $false
Assert-AccountReceipt (@($aliased) + $cases[1..($cases.Count - 1)]) $true $false $aliased.reported_model_sha256
Assert-AccountReceipt (@($aliased) + $cases[1..($cases.Count - 1)]) $false $false ('d' * 64)
$otherTool = $tool.Clone()
$otherTool.model = 'other'
Assert-AccountReceipt (@($reply, $otherTool) + $cases[2..($cases.Count - 1)]) $false $false
'PASS account receipts require unique consistent cases, the selected and reported model, official TLS and IDs, and Google lifecycle proof.'
