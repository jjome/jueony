#requires -Version 7.0
<#
.SYNOPSIS
Runs the opt-in real-account checks (N024-N028) for one model provider.

.DESCRIPTION
This script never receives a key. Before running it, save the provider key from the editor
(model request dialog, then "이 Windows 계정에 암호화해 저장할까요?" -> 예), or connect the
Google account from the editor menu "Gemini Google 계정 연결…". The tests read the key or the
account record from the DPAPI folder of the current Windows account.

The checks contact the provider's official address. Each run asks for confirmation unless
-Confirm:$false is given. Evidence goes to build/live-accounts/<provider>-<time>/:
results.jsonl (one row per case, request IDs and failure classes, no credential), test.log,
and receipt.json.

.EXAMPLE
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider openai -Model gpt-4.1-mini

.EXAMPLE
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider gemini -Model gemini-2.5-flash -Credential google-account `
    -GoogleRegistration C:\Jueony\google-desktop.json -Revoke

.EXAMPLE
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider hyperclova -Model HCX-007 -ToolModel HCX-005 `
    -InstitutionPolicy C:\Jueony\institution-policy.json -UnauthorizedModel HCX-DASH-002 -BlockedProbe openai,claude,gemini

.EXAMPLE
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider claude -Model claude-sonnet-5-5 -Suite grounding
Sends the 17 synthetic N037 cases in both prompt styles (34 requests) and writes n037-comparison.md.

.EXAMPLE
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider local -Suite grounding -LocalPort 8080 -Model qwen35-review -GroundingCorpus C:\Jueony\grounding-cases.json
Sends the selected corpus to the already running local Chat Completions model without a credential.
#>
[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'High')]
param(
    [Parameter(Mandatory)][ValidateSet('openai', 'claude', 'gemini', 'hyperclova', 'local')][string]$Provider,
    [ValidateSet('accounts', 'grounding', 'all')][string]$Suite = 'accounts',
    [ValidateRange(1, 65535)][int]$LocalPort,
    [string]$GroundingCorpus,
    [ValidateSet('both', 'guarded', 'plain')][string]$GroundingStyle = 'both',
    [ValidatePattern('^[a-z0-9-]{1,64}$')][string[]]$GroundingCase = @(),
    [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9._:-]{1,200}$')][string]$Model,
    [ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedReportedModelSha256,
    [ValidatePattern('^[A-Za-z0-9._:-]{1,200}$')][string]$ToolModel,
    [ValidateSet('key', 'google-account')][string]$Credential = 'key',
    [string]$GoogleRegistration,
    [string]$InstitutionPolicy,
    [ValidatePattern('^HCX-[A-Z0-9-]{1,40}$')][string]$UnauthorizedModel,
    [ValidateSet('openai', 'claude', 'gemini')][string[]]$BlockedProbe = @(),
    [switch]$Revoke,
    [string]$CredentialDirectory,
    [string]$OutputRoot
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$manifest = Join-Path $repo 'apps/editor-native/Cargo.toml'
. (Join-Path $PSScriptRoot 'NativeGroundingEvidence.ps1')

if ($Provider -eq 'local') {
    if ($Suite -ne 'grounding' -or !$LocalPort) { throw 'Local evaluation requires -Suite grounding and -LocalPort.' }
    if ($PSBoundParameters.ContainsKey('Credential') -or $CredentialDirectory -or $GoogleRegistration -or $Revoke) {
        throw 'The local model does not use account credentials.'
    }
} elseif ($LocalPort -or $GroundingCorpus) {
    throw '-LocalPort and -GroundingCorpus require -Provider local.'
}
$corpusPath = Join-Path $repo 'fixtures/model-grounding-evaluation/cases.json'
if ($GroundingCorpus) {
    $corpusPath = (Get-Item -LiteralPath $GroundingCorpus -ErrorAction Stop).FullName
    if (!(Test-Path -LiteralPath $corpusPath -PathType Leaf)) { throw 'Choose a grounding corpus JSON file.' }
}

if ($Revoke -and ($Credential -ne 'google-account' -or $Provider -ne 'gemini' -or $Suite -eq 'grounding')) {
    throw '-Revoke requires -Provider gemini -Credential google-account and -Suite accounts or all.'
}
if ($Credential -eq 'google-account' -and $Provider -ne 'gemini') {
    throw 'A Google account connection serves Gemini only.'
}
if ($Credential -eq 'google-account' -and !$GoogleRegistration -and !$env:JUEONY_GOOGLE_DESKTOP_REGISTRATION) {
    throw 'Name the Google desktop registration file with -GoogleRegistration.'
}
if (($InstitutionPolicy -or $UnauthorizedModel -or $BlockedProbe) -and $Provider -ne 'hyperclova') {
    throw 'Institution network checks run with -Provider hyperclova.'
}
foreach ($path in @($GoogleRegistration, $InstitutionPolicy, $CredentialDirectory) | Where-Object { $_ }) {
    if (![IO.Path]::IsPathRooted($path) -or !(Test-Path -LiteralPath $path)) {
        throw "Use an existing absolute path: $path"
    }
}

# Capture the reviewed fingerprint before confirmation. Children inherit the same path and pin.
function Get-LivePolicyEnvironment([string]$ExplicitPath) {
    $path = if ($ExplicitPath) { $ExplicitPath } else { [Environment]::GetEnvironmentVariable('JUEONY_INSTITUTION_POLICY') }
    $pin = [Environment]::GetEnvironmentVariable('JUEONY_INSTITUTION_POLICY_SHA256')
    $settings = @{ JUEONY_INSTITUTION_POLICY = $path; JUEONY_INSTITUTION_POLICY_SHA256 = $null }
    if ($null -eq $path) {
        if ($null -ne $pin) { throw 'Institution policy fingerprint has no configured policy path.' }
        return $settings
    }
    if (![IO.Path]::IsPathFullyQualified($path) -or !(Test-Path -LiteralPath $path -PathType Leaf)) {
        throw 'Institution policy must be an existing file at an absolute path.'
    }
    $digest = (Get-FileHash -LiteralPath $path -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()
    if ($null -ne $pin -and $pin -ine $digest) { throw 'Institution policy differs from its configured fingerprint.' }
    $settings.JUEONY_INSTITUTION_POLICY_SHA256 = $digest
    return $settings
}
$policyEnvironment = Get-LivePolicyEnvironment $InstitutionPolicy
$reviewedPolicySha256 = $policyEnvironment.JUEONY_INSTITUTION_POLICY_SHA256

function Find-Cargo {
    $onPath = Get-Command cargo -ErrorAction SilentlyContinue
    if ($onPath) { return @{ Path = $onPath.Source; Home = $null } }
    # A worktree has no .tools of its own. Use the shared checkout's pinned toolchain.
    $common = & git -C $repo rev-parse --path-format=absolute --git-common-dir
    if ($LASTEXITCODE) { throw 'Could not find the shared Git directory.' }
    $tools = Join-Path (Split-Path -Parent $common) '.tools'
    $cargo = Join-Path $tools 'cargo/bin/cargo.exe'
    if (!(Test-Path -LiteralPath $cargo)) { throw 'cargo was not found on PATH or in the shared .tools folder.' }
    return @{ Path = $cargo; Home = $tools }
}

function Find-Node {
    $onPath = Get-Command node -ErrorAction SilentlyContinue
    if ($onPath) { return $onPath.Source }
    $common = & git -C $repo rev-parse --path-format=absolute --git-common-dir
    if ($LASTEXITCODE) { return $null }
    $tools = Join-Path (Split-Path -Parent $common) '.tools'
    $node = Get-ChildItem -LiteralPath $tools -Directory -Filter 'node-*' -ErrorAction SilentlyContinue |
        ForEach-Object { Join-Path $_.FullName 'node.exe' } | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    return $node
}

$filters = switch ($Provider) {
    'openai' { @('n025_') }
    'claude' { @('n026_') }
    'gemini' { if ($Credential -eq 'google-account' -and !$Revoke) { @('n027_', 'n024_') } else { @('n027_') } }
    'hyperclova' { @('n028_') }
}
$destinations = [Collections.Generic.List[string]]::new()
switch ($Provider) {
    'local' { $destinations.Add("http://127.0.0.1:$LocalPort/v1/chat/completions") }
    'openai' { $destinations.Add('https://api.openai.com/v1/responses') }
    'claude' { $destinations.Add('https://api.anthropic.com/v1/messages') }
    'gemini' { $destinations.Add("https://generativelanguage.googleapis.com/v1beta/models/${Model}:generateContent") }
    'hyperclova' { $destinations.Add("https://clovastudio.stream.ntruss.com/v3/chat-completions/$Model") }
}
if ($Credential -eq 'google-account') { $destinations.Add('https://oauth2.googleapis.com/token') }
if ($Revoke) { $destinations.Add('https://oauth2.googleapis.com/revoke') }
foreach ($probe in $BlockedProbe) {
    $destinations.Add("blocked-route probe with a synthetic key: $probe")
}
$runAccounts = $Suite -in 'accounts', 'all'
$runGrounding = $Suite -in 'grounding', 'all'
$requests = if ($runGrounding) {
    $caseCount = if ($GroundingCase) { $GroundingCase.Count } else {
        (Get-Content -LiteralPath $corpusPath -Raw -Encoding utf8 | ConvertFrom-Json).cases.Count
    }
    "; N037 sends $($caseCount * $(if ($GroundingStyle -eq 'both') { 2 } else { 1 })) citation requests from $corpusPath"
} else { '' }
$identity = if ($Provider -eq 'local') { "local model $Model without credentials" } else { "saved $Provider credential" }
$summary = "Contact $($destinations -join ', ') using $identity$requests"
if ($reviewedPolicySha256) { $summary += "; institution policy SHA-256 $reviewedPolicySha256" }
if ($Revoke) { $summary += '; revoke the verified Google grant once, only after preceding checks pass' }
if (!$PSCmdlet.ShouldProcess($summary, 'Run real-account checks')) { return }

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
if (!$OutputRoot) { $OutputRoot = Join-Path $repo 'build/live-accounts' }
$out = (New-Item -ItemType Directory -Force -Path (Join-Path $OutputRoot "$Provider-$stamp")).FullName
$evidence = Join-Path $out 'results.jsonl'
$log = Join-Path $out 'test.log'
New-Item -ItemType File -Path $evidence | Out-Null

$variables = [ordered]@{
    JUEONY_LIVE_ACCOUNT = $Provider
    JUEONY_LIVE_MODEL = $Model
    JUEONY_LIVE_TOOL_MODEL = $ToolModel
    JUEONY_LIVE_CREDENTIAL = $Credential
    JUEONY_LIVE_CREDENTIAL_DIR = $CredentialDirectory
    JUEONY_LIVE_EVIDENCE = $evidence
    JUEONY_LIVE_UNAUTHORIZED_MODEL = $UnauthorizedModel
    JUEONY_LIVE_BLOCKED_PROBES = ($BlockedProbe -join ',')
    JUEONY_LIVE_REVOKE = ''
    JUEONY_GOOGLE_DESKTOP_REGISTRATION = $(if ($GoogleRegistration) { $GoogleRegistration } else { $env:JUEONY_GOOGLE_DESKTOP_REGISTRATION })
    JUEONY_LIVE_LOCAL_PORT = $LocalPort
    JUEONY_LIVE_GROUNDING_CORPUS = $(if ($GroundingCorpus) { $corpusPath })
    JUEONY_LIVE_GROUNDING_STYLE = $GroundingStyle
    JUEONY_LIVE_GROUNDING_CASES = ($GroundingCase -join ',')
} + $policyEnvironment
$cargo = Find-Cargo
if ($cargo.Home) {
    $variables.RUSTUP_HOME = Join-Path $cargo.Home 'rustup'
    $variables.CARGO_HOME = Join-Path $cargo.Home 'cargo'
}
function Invoke-LiveCargo([string[]]$TestArguments, [switch]$FinalRevocation) {
    $previous = @{}
    try {
        foreach ($name in $variables.Keys) {
            $previous[$name] = [Environment]::GetEnvironmentVariable($name)
            $value = $variables[$name]
            [Environment]::SetEnvironmentVariable($name, ($value ? [string]$value : [NullString]::Value))
        }
        if ($FinalRevocation) { $env:JUEONY_LIVE_REVOKE = '1' }
        & $cargo.Path @TestArguments 2>&1 | Tee-Object -FilePath $log -Append | Out-Host
        return $LASTEXITCODE
    } finally {
        foreach ($name in $previous.Keys) {
            # Preserve an inherited empty value separately from a missing entry.
            [Environment]::SetEnvironmentVariable($name, ($previous[$name] ?? [NullString]::Value))
        }
    }
}

$exitCode = 0
$accountArguments = @('test', '--manifest-path', $manifest, '--test', 'live_provider_accounts', '--',
    '--ignored', '--test-threads=1', '--nocapture')
if ($runAccounts) {
    $exitCode = Invoke-LiveCargo ($accountArguments + $filters)
}
if ($runGrounding) {
    $groundingExit = Invoke-LiveCargo @('test', '--manifest-path', $manifest, '--lib', '--',
        '--ignored', '--test-threads=1', '--nocapture', 'n037_live_grounding_citation_and_injection')
    if ($groundingExit) { $exitCode = $groundingExit }
}

# Credential-shaped text must not reach the evidence. Report the file and line only.
$patterns = @(
    '(?<![A-Za-z0-9])sk-[A-Za-z0-9_-]{16,}', '(?<![A-Za-z0-9])sk-ant-[A-Za-z0-9_-]{8,}', 'AIza[0-9A-Za-z_-]{30,}',
    'ya29\.[0-9A-Za-z_-]{20,}', '1//0[0-9A-Za-z_-]{20,}', '(?<![A-Za-z0-9])nv-[0-9A-Za-z]{20,}',
    'Bearer\s+[A-Za-z0-9._~+/=-]{16,}', 'x-goog-api-key\s*:'
)
function Get-CredentialLeakLocations {
    foreach ($file in @($evidence, $log)) {
        $found = Select-String -LiteralPath $file -Pattern $patterns -AllMatches -ErrorAction SilentlyContinue
        foreach ($hit in $found) { "$(Split-Path -Leaf $file):$($hit.LineNumber)" }
    }
}
function Read-LiveEvidence {
    Get-Content -LiteralPath $evidence -Encoding utf8 | Where-Object { $_ } | ForEach-Object { $_ | ConvertFrom-Json }
}
$leaks = @(Get-CredentialLeakLocations)
$rows = @(Read-LiveEvidence)
# Operates only on the freshly-created ledger. Grounding and local fixture rows cannot verify an account.
function Get-AccountEvidenceGaps($Rows, $Provider, $Credential, $Model, $ExpectedReportedModelSha256, $BlockedProbe,
        [bool]$RequireLifecycle = $false, [bool]$RequireRevocation = $false, [string]$ToolModel, [string]$ExpectedPolicySha256) {
    $task = @{ openai = 'N025'; claude = 'N026'; gemini = 'N027'; hyperclova = 'N028' }[$Provider]
    $source = if ($Credential -eq 'google-account') { 'google-account' } else { 'api-key' }
    if ($source -eq 'google-account') { $task = 'N024/N027' }
    $account = @($Rows | Where-Object { $_.id -ceq $task -and $_.provider -ceq $Provider -and $_.credential -ceq $source })
    if (@($Rows | Where-Object { $_.id -cne 'N037' }).Count -ne $account.Count) { 'foreign_account_evidence' }
    $required = [ordered]@{
        minimal_reply = @('ok')
        structured_reply = @('ok')
        invalid_key = @('authentication_failed', 'permission_denied')
        unknown_model = @('model_not_found', 'request_rejected')
        empty_request = @('local_configuration')
        cancel_before_send = @('cancelled')
        cancel_while_waiting = @('cancelled')
        time_limit = @('timed_out')
    }
    if ($Provider -eq 'gemini') { $required.invalid_key += 'request_rejected' }
    if ($RequireLifecycle) {
        $required.account_status = @('connected', 'expired')
        $required.account_request = @('ok')
        $required.account_token_replacement = @('ok')
        $required.account_request_after_reopen = @('ok')
    }
    if ($RequireRevocation) { $required.account_revocation = @('ok') }
    if ($Provider -eq 'hyperclova') {
        $required.unknown_model = @('local_configuration')
        $required.institution_approved_route = @('ok')
        $approved = @($account | Where-Object { $_.case -ceq 'institution_approved_route' })
        if ($ExpectedPolicySha256 -notmatch '^[a-f0-9]{64}$' -or $approved.Count -ne 1 -or
            $approved[0].policy_sha256 -isnot [string] -or $approved[0].policy_sha256 -ine $ExpectedPolicySha256) {
            'institution_policy_sha256'
        }
        # One row per policy-denied model, which can legitimately include multiple models.
        $denied = @($account | Where-Object { $_.case -ceq 'institution_route_outside_policy' })
        $deniedModels = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        if (!$denied.Count) { 'institution_route_outside_policy' }
        foreach ($item in $denied) {
            if ($item.model -cnotin 'HCX-005', 'HCX-007', 'HCX-DASH-002' -or $item.model -ceq $Model -or
                !$deniedModels.Add($item.model) -or $item.outcome -cne 'policy_denied' -or ![object]::Equals($item.network_used, $false)) {
                'institution_route_outside_policy'; break
            }
        }
        $required.institution_unauthorized_model = @('permission_denied', 'authentication_failed', 'model_not_found')
        $required.institution_cancel_while_waiting = @('cancelled')
        if (!$BlockedProbe) { 'institution_blocked_destination' }
        foreach ($probe in $BlockedProbe) {
            $attempts = @($account | Where-Object { $_.case -ceq 'institution_blocked_destination' -and $_.probe -ceq $probe })
            if ($attempts.Count -ne 1 -or $attempts[0].outcome -cnotin 'network_blocked', 'timed_out') {
                "institution_blocked_destination/$probe"
            }
        }
    }
    foreach ($case in $required.Keys) {
        $attempts = @($account | Where-Object { $_.case -ceq $case })
        if ($attempts.Count -ne 1 -or $attempts[0].outcome -cnotin $required[$case]) { $case }
    }
    $minimal = @($account | Where-Object { $_.case -ceq 'minimal_reply' })
    if ($minimal.Count -ne 1) { 'one_minimal_reply'; return }
    $reply = $minimal[0]
    $ordinary = @($account | Where-Object { $_.case -cnotlike 'account_*' })
    if (($reply.run -isnot [long] -and $reply.run -isnot [int]) -or
            @($ordinary | Where-Object { ![object]::Equals($_.run, $reply.run) }).Count) { 'mixed_account_runs' }
    $structured = $account | Where-Object { $_.case -ceq 'structured_reply' } | Select-Object -First 1
    $expectedToolModel = if ($ToolModel) { $ToolModel } else { $Model }
    if ($structured.model -cne $expectedToolModel) { 'selected_tool_model' }
    if (![object]::Equals($reply.official_tls, $true) -or ($reply.http_status -isnot [long] -and $reply.http_status -isnot [int]) -or
            $reply.http_status -lt 200 -or $reply.http_status -ge 300) {
        'official_tls_response'
    }
    if (![object]::Equals($reply.selection_matches, $true) -or $reply.model -cne $Model -or
            ($reply.reply_chars -isnot [long] -and $reply.reply_chars -isnot [int]) -or $reply.reply_chars -le 0 -or
            $reply.reply_sha256 -notmatch '^[a-f0-9]{64}$') {
        'selected_model_reply'
    }
    if ($reply.request_id_sha256 -notmatch '^[a-f0-9]{64}$' -and $reply.response_id_sha256 -notmatch '^[a-f0-9]{64}$') {
        'provider_request_or_response_id'
    }
    if ($Provider -eq 'hyperclova') {
        $route = "https://clovastudio.stream.ntruss.com/v3/chat-completions/$Model"
        if ($reply.destination -cne $route -or !($account | Where-Object { $_.case -eq 'institution_approved_route' -and
                [object]::Equals($_.official_tls, $true) -and $_.destination -ceq $route })) {
            'approved_model_url'
        }
    } else {
        $stream = [IO.MemoryStream]::new([Text.Encoding]::UTF8.GetBytes($Model))
        try { $selectionSha = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash.ToLowerInvariant() }
        finally { $stream.Dispose() }
        $expectedSha = if ($ExpectedReportedModelSha256) { $ExpectedReportedModelSha256 } else { $selectionSha }
        if ($reply.reported_model_sha256 -notmatch '^[a-f0-9]{64}$' -or $reply.reported_model_sha256 -ine $expectedSha -or
                ![object]::Equals($reply.reported_model_matches_selection, ($expectedSha -ieq $selectionSha))) { 'reported_model' }
    }
    if ($RequireLifecycle) {
        $lifecycle = @($account | Where-Object { $_.case -clike 'account_*' })
        $status = $lifecycle | Where-Object { $_.case -ceq 'account_status' } | Select-Object -First 1
        $replacement = $lifecycle | Where-Object { $_.case -ceq 'account_token_replacement' } | Select-Object -First 1
        if (($status.run -isnot [long] -and $status.run -isnot [int]) -or
                @($lifecycle | Where-Object { ![object]::Equals($_.run, $status.run) }).Count) { 'mixed_lifecycle_runs' }
        if (![object]::Equals($status.renewable, $true) -or ![object]::Equals($replacement.access_replaced, $true) -or
                ($replacement.lease_seconds -isnot [long] -and $replacement.lease_seconds -isnot [int]) -or
                $replacement.lease_seconds -le 0) { 'account_token_replacement_proof' }
        foreach ($row in $lifecycle | Where-Object { $_.case -cin 'account_request', 'account_request_after_reopen' }) {
            if (![object]::Equals($row.official_tls, $true) -or ($row.http_status -isnot [long] -and $row.http_status -isnot [int]) -or
                    $row.http_status -lt 200 -or $row.http_status -ge 300 -or $row.reported_model_sha256 -ine $expectedSha -or
                    ($row.request_id_sha256 -notmatch '^[a-f0-9]{64}$' -and $row.response_id_sha256 -notmatch '^[a-f0-9]{64}$')) {
                "account_request_proof/$($row.case)"
            }
        }
    }
}

$accountEvidenceGaps = @(if ($runAccounts) {
    Get-AccountEvidenceGaps $rows $Provider $Credential $Model $ExpectedReportedModelSha256 $BlockedProbe ($Credential -eq 'google-account' -and !$Revoke) $false $ToolModel $reviewedPolicySha256
})
$groundingEvidenceGaps = @(if ($runGrounding) {
    Get-GroundingEvidenceGaps $rows $Provider $Model $corpusPath $GroundingStyle $GroundingCase
})
$comparison = $null
if ($runGrounding -and ($rows | Where-Object { $_.id -eq 'N037' -and $_.case -ne 'summary' })) {
    $node = Find-Node
    if ($node) {
        & $node (Join-Path $repo 'scripts/evaluate-native-model-grounding.mjs') --cases $corpusPath --out $out $evidence | Tee-Object -FilePath $log -Append
        if (!$LASTEXITCODE) { $comparison = Join-Path $out 'n037-comparison.md' } else { $exitCode = $LASTEXITCODE }
    } else {
        Write-Warning 'node was not found. Run scripts/evaluate-native-model-grounding.mjs on results.jsonl later.'
    }
}
$revocationStatus = if ($Revoke) { 'skipped' } else { 'not_requested' }
if ($Revoke -and $exitCode -eq 0 -and !$leaks -and !$accountEvidenceGaps -and
        (!$runGrounding -or ($comparison -and !$groundingEvidenceGaps))) {
    Write-Host 'All preceding checks passed. Verifying the stored Google grant, then revoking it once.'
    $revocationStatus = 'unconfirmed'
    $exitCode = Invoke-LiveCargo ($accountArguments + @('--exact', 'n024_google_account_lease_replacement_reopen_and_revocation')) -FinalRevocation
    $rows = @(Read-LiveEvidence)
    $leaks = @(Get-CredentialLeakLocations)
    $accountEvidenceGaps = @(Get-AccountEvidenceGaps $rows $Provider $Credential $Model $ExpectedReportedModelSha256 $BlockedProbe $true $true $ToolModel $reviewedPolicySha256)
    $confirmation = @($rows | Where-Object { $_.id -ceq 'N024/N027' -and $_.provider -ceq 'gemini' -and
            $_.credential -ceq 'google-account' -and $_.case -ceq 'account_revocation' -and $_.outcome -ceq 'ok' -and
            [object]::Equals($_.record_removed, $true) -and $_.renewal_after_revocation -ceq 'ReconsentRequired' })
    if ($confirmation.Count -eq 1) { $revocationStatus = 'confirmed' }
    else { $accountEvidenceGaps += 'account_revocation' }
} elseif ($Revoke) {
    $accountEvidenceGaps += 'revocation_not_attempted'
}
$receipt = [ordered]@{
    commit = (& git -C $repo rev-parse HEAD)
    provider = $Provider
    model = $Model
    toolModel = $ToolModel
    credential = $(if ($Provider -ne 'local') { $Credential })
    institutionPolicySha256 = $reviewedPolicySha256
    blockedProbes = $BlockedProbe
    revoke = [bool]$Revoke
    revocationStatus = $revocationStatus
    suite = $Suite
    filters = $filters
    groundingStyle = $(if ($runGrounding) { $GroundingStyle } else { $null })
    groundingLocalPort = $(if ($Provider -eq 'local') { $LocalPort })
    groundingCorpusSha256 = $(if ($runGrounding) { (Get-FileHash -Algorithm SHA256 -LiteralPath $corpusPath).Hash.ToLowerInvariant() })
    groundingComparison = $comparison
    groundingEvidenceGaps = $groundingEvidenceGaps
    accountEvidenceScope = $(if ($runAccounts) {
        if ($Credential -eq 'google-account') { 'N024/N027' } else { @{ openai = 'N025'; claude = 'N026'; gemini = 'N027'; hyperclova = 'N028' }[$Provider] }
    })
    accountEvidenceGaps = $accountEvidenceGaps
    expectedReportedModelSha256 = $(if ($runAccounts) { $ExpectedReportedModelSha256 })
    testExitCode = $exitCode
    evidenceSha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $evidence).Hash.ToLowerInvariant()
    cases = @($rows | ForEach-Object {
        $case = [ordered]@{ id = $_.id; case = $_.case; outcome = $_.outcome; httpStatus = $_.http_status }
        if ($_.id -eq 'N037') {
            $case.requestId = $_.request_id
        } else {
            $case.requestIdSha256 = $_.request_id_sha256
            $case.responseIdSha256 = $_.response_id_sha256
        }
        $case
    })
    credentialShapedText = $leaks
    status = $(if ($exitCode -eq 0 -and !$leaks) { 'PASSED' } else { 'FAILED' })
}
if ($receipt.status -eq 'PASSED' -and ($accountEvidenceGaps.Count -or $groundingEvidenceGaps.Count)) { $receipt.status = 'INCOMPLETE' }
$receipt | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $out 'receipt.json') -Encoding utf8
Write-Host "Evidence: $out"
if ($leaks) { throw "Credential-shaped text found at $($leaks -join ', '). Delete $out before sharing it." }
if ($exitCode -ne 0) { throw "Live checks failed with exit code $exitCode. See $log." }
if ($groundingEvidenceGaps.Count) { throw "Incomplete grounding evidence: $($groundingEvidenceGaps -join ', '). See receipt.json." }
if ($accountEvidenceGaps.Count) { throw "Incomplete account evidence: $($accountEvidenceGaps -join ', '). See receipt.json." }
