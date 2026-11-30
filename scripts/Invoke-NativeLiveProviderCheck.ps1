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
#>
[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'High')]
param(
    [Parameter(Mandatory)][ValidateSet('openai', 'claude', 'gemini', 'hyperclova')][string]$Provider,
    [ValidateSet('accounts', 'grounding', 'all')][string]$Suite = 'accounts',
    [ValidateSet('both', 'guarded', 'plain')][string]$GroundingStyle = 'both',
    [ValidatePattern('^[a-z0-9-]{1,64}$')][string[]]$GroundingCase = @(),
    [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9._:-]{1,200}$')][string]$Model,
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
    'gemini' { if ($Credential -eq 'google-account') { @('n027_', 'n024_') } else { @('n027_') } }
    'hyperclova' { @('n028_') }
}
$destinations = [Collections.Generic.List[string]]::new()
switch ($Provider) {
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
        (Get-Content -LiteralPath (Join-Path $repo 'fixtures/model-grounding-evaluation/cases.json') -Raw | ConvertFrom-Json).cases.Count
    }
    "; N037 sends $($caseCount * $(if ($GroundingStyle -eq 'both') { 2 } else { 1 })) synthetic citation requests"
} else { '' }
$summary = "Contact $($destinations -join ', ') with the saved $Provider credential and synthetic prompts$requests"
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
    JUEONY_LIVE_REVOKE = $(if ($Revoke) { '1' } else { '' })
    JUEONY_GOOGLE_DESKTOP_REGISTRATION = $(if ($GoogleRegistration) { $GoogleRegistration } else { $env:JUEONY_GOOGLE_DESKTOP_REGISTRATION })
    JUEONY_INSTITUTION_POLICY = $(if ($InstitutionPolicy) { $InstitutionPolicy } else { '' })
    JUEONY_LIVE_GROUNDING_STYLE = $GroundingStyle
    JUEONY_LIVE_GROUNDING_CASES = ($GroundingCase -join ',')
}
$cargo = Find-Cargo
if ($cargo.Home) {
    $variables.RUSTUP_HOME = Join-Path $cargo.Home 'rustup'
    $variables.CARGO_HOME = Join-Path $cargo.Home 'cargo'
}
$previous = @{}
$exitCode = $null
try {
    foreach ($name in $variables.Keys) {
        $previous[$name] = [Environment]::GetEnvironmentVariable($name)
        $value = $variables[$name]
        [Environment]::SetEnvironmentVariable($name, $(if ($value) { [string]$value } else { $null }))
    }
    $exitCode = 0
    if ($runAccounts) {
        $arguments = @('test', '--manifest-path', $manifest, '--test', 'live_provider_accounts', '--',
            '--ignored', '--test-threads=1', '--nocapture') + $filters
        & $cargo.Path @arguments 2>&1 | Tee-Object -FilePath $log -Append
        if ($LASTEXITCODE) { $exitCode = $LASTEXITCODE }
    }
    if ($runGrounding) {
        $arguments = @('test', '--manifest-path', $manifest, '--lib', '--',
            '--ignored', '--test-threads=1', '--nocapture', 'n037_live_grounding_citation_and_injection')
        & $cargo.Path @arguments 2>&1 | Tee-Object -FilePath $log -Append
        if ($LASTEXITCODE) { $exitCode = $LASTEXITCODE }
    }
} finally {
    foreach ($name in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($name, $previous[$name])
    }
}

# Credential-shaped text must not reach the evidence. Report the file and line only.
$patterns = @(
    '(?<![A-Za-z0-9])sk-[A-Za-z0-9_-]{16,}', '(?<![A-Za-z0-9])sk-ant-[A-Za-z0-9_-]{8,}', 'AIza[0-9A-Za-z_-]{30,}',
    'ya29\.[0-9A-Za-z_-]{20,}', '1//0[0-9A-Za-z_-]{20,}', '(?<![A-Za-z0-9])nv-[0-9A-Za-z]{20,}',
    'Bearer\s+[A-Za-z0-9._~+/=-]{16,}', 'x-goog-api-key\s*:'
)
$leaks = @()
foreach ($file in @($evidence, $log)) {
    $found = Select-String -LiteralPath $file -Pattern $patterns -AllMatches -ErrorAction SilentlyContinue
    foreach ($hit in $found) { $leaks += "$(Split-Path -Leaf $file):$($hit.LineNumber)" }
}

$rows = @(Get-Content -LiteralPath $evidence -Encoding utf8 | Where-Object { $_ } | ForEach-Object { $_ | ConvertFrom-Json })
$comparison = $null
if ($runGrounding -and ($rows | Where-Object { $_.id -eq 'N037' -and $_.case -ne 'summary' })) {
    $node = Find-Node
    if ($node) {
        & $node (Join-Path $repo 'scripts/evaluate-native-model-grounding.mjs') --out $out $evidence | Tee-Object -FilePath $log -Append
        if (!$LASTEXITCODE) { $comparison = Join-Path $out 'n037-comparison.md' }
    } else {
        Write-Warning 'node was not found. Run scripts/evaluate-native-model-grounding.mjs on results.jsonl later.'
    }
}
$receipt = [ordered]@{
    commit = (& git -C $repo rev-parse HEAD)
    provider = $Provider
    model = $Model
    toolModel = $ToolModel
    credential = $Credential
    institutionPolicySha256 = $(if ($InstitutionPolicy) { (Get-FileHash -Algorithm SHA256 -LiteralPath $InstitutionPolicy).Hash.ToLowerInvariant() } else { $null })
    blockedProbes = $BlockedProbe
    revoke = [bool]$Revoke
    suite = $Suite
    filters = $filters
    groundingStyle = $(if ($runGrounding) { $GroundingStyle } else { $null })
    groundingComparison = $comparison
    testExitCode = $exitCode
    evidenceSha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $evidence).Hash.ToLowerInvariant()
    cases = @($rows | ForEach-Object { [ordered]@{ id = $_.id; case = $_.case; outcome = $_.outcome; requestId = $_.request_id; httpStatus = $_.http_status } })
    credentialShapedText = $leaks
    status = $(if ($exitCode -eq 0 -and !$leaks) { 'PASSED' } else { 'FAILED' })
}
$receipt | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $out 'receipt.json') -Encoding utf8
Write-Host "Evidence: $out"
if ($leaks) { throw "Credential-shaped text found at $($leaks -join ', '). Delete $out before sharing it." }
if ($exitCode -ne 0) { throw "Live checks failed with exit code $exitCode. See $log." }
