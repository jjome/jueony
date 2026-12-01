param(
    [string]$Output, [string]$HostLog, [string]$OldKit, [string]$NewKit,
    [string]$FixtureDirectory, [switch]$SyntheticScheduling,
    [ValidateSet('e2b459cd','a43c59f9')][string]$PortableNewProduct='e2b459cd',
    [ValidatePattern('^[0-9a-fA-F]{40}$')][string]$NewKitCommit,
    [ValidatePattern('^[0-9a-fA-F]{64}$')][string]$NewKitManifestSha256
)
$ErrorActionPreference = 'Stop'
if (($NewKitCommit -or $NewKitManifestSha256) -and
    (!$NewKitCommit -or !$NewKitManifestSha256 -or $PSBoundParameters.ContainsKey('PortableNewProduct'))) {
    throw 'Use both sealed candidate inputs without -PortableNewProduct.'
}
$newProduct = if ($NewKitCommit) { $NewKitCommit.ToLowerInvariant() } else { $PortableNewProduct }
$candidateSeal = $NewKitManifestSha256.ToUpperInvariant()
$candidateArguments = if ($NewKitCommit) {
    @{ NewKitCommit=$NewKitCommit; NewKitManifestSha256=$candidateSeal }
} else {
    @{ PortableNewProduct=$PortableNewProduct }
}

function Get-NextPair($Records) {
    foreach ($format in 'hwp','hwpx') {
        if (!($Records | Where-Object { $_.format -eq $format -and $_.index -eq 0 })) {
            $first = if ($format -eq 'hwp') { 'old' } else { 'new' }
            return @{ format=$format; index=0; phase='first'; firstProduct=$first }
        }
    }
    $next = foreach ($format in 'hwp','hwpx') {
        $rows = @($Records | Where-Object format -eq $format)
        $index = 1 + ($rows | Measure-Object index -Maximum).Maximum
        $first = if (($format -eq 'hwp') -eq ($index % 2 -eq 0)) { 'old' } else { 'new' }
        if (!($rows | Where-Object { $_.phase -eq 'prewarm' -and $_.status -eq 'valid' })) {
            @{ format=$format; index=$index; phase='prewarm'; firstProduct=$first }
            continue
        }
        $valid = @($rows | Where-Object { $_.phase -eq 'warm' -and $_.status -eq 'valid' })
        $oldFull = @($valid | Where-Object firstProduct -eq 'old').Count -ge 3
        $newFull = @($valid | Where-Object firstProduct -eq 'new').Count -ge 3
        if ($oldFull -and $newFull) { continue }
        if ($oldFull) { $first = 'new' }
        if ($newFull) { $first = 'old' }
        @{ format=$format; index=$index; phase='warm'; firstProduct=$first }
    }
    $next | Sort-Object { $_.index }, { $_.format } | Select-Object -First 1
}

if ($SyntheticScheduling) {
    $rows = @()
    while ($pair = Get-NextPair $rows) {
        if ($rows.Count -ge 24) { throw 'Scheduler did not converge.' }
        $status = 'valid'
        if (($pair.format -eq 'hwpx' -and $pair.index -eq 0) -or
            ($pair.format -eq 'hwp' -and $pair.index -in 1,3,5)) { $status = 'invalid' }
        $rows += [pscustomobject]($pair + @{status=$status})
    }
    foreach ($format in 'hwp','hwpx') {
        $formatRows = @($rows | Where-Object format -eq $format)
        $valid = @($formatRows | Where-Object { $_.status -eq 'valid' })
        $prewarm = @($valid | Where-Object phase -eq 'prewarm')
        $warm = @($valid | Where-Object phase -eq 'warm')
        if ($formatRows[0].phase -ne 'first' -or $prewarm.Count -ne 1 -or $prewarm[0].index -ge $warm[0].index) {
            throw "First observation and prewarm were not kept separate: $format"
        }
        foreach ($first in 'old','new') {
            if (@($warm | Where-Object firstProduct -eq $first).Count -ne 3) {
                throw "Invalid pairs broke order balance: $format/$first"
            }
        }
    }
    'Synthetic scheduling passed.'
    return
}

if (!$Output -or !$HostLog -or !$OldKit -or !$NewKit -or !$FixtureDirectory) {
    throw 'Output, HostLog, OldKit, NewKit and FixtureDirectory are required.'
}
$null = New-Item -ItemType Directory -Force $Output
$clockFile = Join-Path $Output 'deadline.utc'
if (!(Test-Path $clockFile)) { [datetime]::UtcNow.AddMinutes(10).ToString('o') | Set-Content $clockFile }
$deadline = [datetimeoffset]::Parse((Get-Content $clockFile -Raw).Trim()).UtcDateTime
$records = @(Get-ChildItem $Output -Filter 'pair-*.json' -File | ForEach-Object {
    Get-Content $_.FullName -Raw | ConvertFrom-Json
})
if ($records | Where-Object {
    !$_.phase -or !$_.firstProduct -or $_.newProduct -cne $newProduct -or
        [string]$_.candidateManifestSha256 -cne $candidateSeal
}) {
    throw 'Use a new output directory for this balanced product comparison.'
}
$pair = Get-NextPair $records
if (!$pair) { 'Complete: three valid warm pairs per order and format.'; return }

# Reserve the unchanged observer's two 15 s window waits, two 5 s close waits,
# both in-run 3 s load checks and room for cleanup and a final host sample.
$latestStart = $deadline.AddSeconds(-55)
if ([datetime]::UtcNow -ge $latestStart) { 'Time limit: no budget for another pair.'; return }
$repo = (Resolve-Path "$PSScriptRoot/../../..").Path
$ast = [scriptblock]::Create((Get-Content "$repo/scripts/test-native-editor-portable-install.ps1" -Raw)).Ast
$knownFolder = $ast.Find({param($n)
    $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq 'Get-EffectiveLocalAppData'
}, $true)
. ([scriptblock]::Create($knownFolder.Extent.Text))
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{([0-9a-f-]+)\}$' -or
    (Test-Path (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'An empty disposable Known Folder with no inherited institution policy is required.'
}
$profileId = [guid]::Parse($Matches[1]).ToString()
if ($records | Where-Object profileId -eq $profileId) { throw 'Use a fresh disposable Known Folder for each pair.' }

function Read-HostRows {
    @(Get-Content $HostLog -Tail 100 | Where-Object { $_ } | ConvertFrom-Json)
}
function Test-Quiet($Rows) {
    !($Rows | Where-Object { $_.cpu -gt 35 -or $_.builders -ne 0 -or $_.freeKiB -lt 2MB })
}
function Test-Coverage($Rows, [datetime]$Start, [datetime]$End) {
    if ($Rows.Count -lt 2 -or [datetime]$Rows[0].utc -gt $Start -or [datetime]$Rows[-1].utc -lt $End) { return $false }
    for ($i = 1; $i -lt $Rows.Count; $i++) {
        $gap = ([datetime]$Rows[$i].utc - [datetime]$Rows[$i-1].utc).TotalSeconds
        if ($gap -le 0 -or $gap -gt 3) { return $false }
    }
    return $true
}

$name = "pair-$($pair.format)-$($pair.index)"
$path = Join-Path $Output "$name.json"
$dir = Join-Path $Output $name
$row = [ordered]@{ format=$pair.format; index=$pair.index; phase=$pair.phase; firstProduct=$pair.firstProduct; newProduct=$newProduct;
    profileId=$profileId; status='missing'; reason='observer did not finish'; observations=0 }
if ($candidateSeal) { $row.candidateManifestSha256 = $candidateSeal }
function Save-Pair { $row | ConvertTo-Json -Depth 6 | Set-Content $path }
Save-Pair

$gateEnd = [datetime]::UtcNow.AddSeconds(15)
if ($latestStart -lt $gateEnd) { $gateEnd = $latestStart }
do {
    $now = [datetime]::UtcNow
    $recent = @(Read-HostRows | Where-Object { [datetime]$_.utc -ge $now.AddSeconds(-9) })
    $ready = $recent.Count -ge 3 -and [datetime]$recent[-1].utc -ge $now.AddSeconds(-2) -and
        (Test-Coverage $recent $now.AddSeconds(-5) $now.AddSeconds(-2)) -and (Test-Quiet $recent)
    if (!$ready) { Start-Sleep -Milliseconds 500 }
} until ($ready -or [datetime]::UtcNow -ge $gateEnd)
$row.prePairHost = $recent
if (!$ready -or [datetime]::UtcNow -ge $latestStart) {
    $row.reason = 'no continuous quiet pre-pair host window or insufficient time'
    Save-Pair
    return
}

try {
    & "$PSScriptRoot/nr-09-installed-open-73.ps1" -PortableE2b459cd -PairFormat $pair.format -PairIndex $pair.index `
        -FirstProduct $pair.firstProduct `
        -OldKit $OldKit -NewKit $NewKit -FixtureDirectory $FixtureDirectory -Output $dir @candidateArguments
    $row.reason = 'host coverage unavailable'
} catch {
    $row.reason = $_.Exception.Message
    $row.status = 'invalid'
    Save-Pair
    if ($row.reason -notin 'Host load or memory precondition failed.','Build overlap at document window observation.') { throw }
}

if (Test-Path "$dir/opens.jsonl") {
    $opens = @(Get-Content "$dir/opens.jsonl" | ConvertFrom-Json)
    $row.observations = $opens.Count
    if ($opens.Count -eq 2 -and $row.status -ne 'invalid') {
        Start-Sleep -Seconds 2
        $samples = @(Read-HostRows)
        $start = [datetime]$opens[0].startedUtc
        $end = [datetime]$opens[-1].observedUtc
        $before = @($samples | Where-Object { [datetime]$_.utc -le $start } | Select-Object -Last 1)
        $inside = @($samples | Where-Object { [datetime]$_.utc -gt $start -and [datetime]$_.utc -lt $end })
        $after = @($samples | Where-Object { [datetime]$_.utc -ge $end } | Select-Object -First 1)
        $row.overlapHost = $before + $inside + $after
        if (Test-Coverage $row.overlapHost $start $end) {
            # The leading sample's CPU interval ends before the measured pair.
            if (Test-Quiet ($inside + $after)) {
                $row.status = 'valid'
                $row.reason = 'both observations and host gate passed'
            } else {
                $row.status = 'invalid'
                $row.reason = 'host load, memory or build overlap'
            }
        }
    }
}
Save-Pair
$row | ConvertTo-Json -Depth 6 -Compress
