param(
    [string]$Output, [string]$HostLog, [string]$OldKit, [string]$NewKit,
    [string]$FixtureDirectory, [switch]$SyntheticScheduling
)
$ErrorActionPreference = 'Stop'

function Get-NextPair($Records) {
    foreach ($format in 'hwp','hwpx') {
        if (!($Records | Where-Object { $_.format -eq $format -and $_.index -eq 0 })) {
            return @{ format=$format; index=0 }
        }
    }
    $next = foreach ($format in 'hwp','hwpx') {
        $rows = @($Records | Where-Object format -eq $format)
        if (@($rows | Where-Object { $_.index -gt 0 -and $_.status -eq 'valid' }).Count -lt 5) {
            @{ format=$format; index=1 + ($rows | Measure-Object index -Maximum).Maximum }
        }
    }
    $next | Sort-Object { $_.index }, { $_.format } | Select-Object -First 1
}

if ($SyntheticScheduling) {
    $rows = @()
    $expected = @('hwp:0','hwpx:0','hwp:1','hwpx:1','hwp:2','hwpx:2','hwp:3','hwpx:3','hwp:4','hwpx:4','hwp:5','hwpx:5','hwp:6')
    foreach ($item in $expected) {
        $pair = Get-NextPair $rows
        if ("$($pair.format):$($pair.index)" -cne $item) { throw "Unexpected pair order: $item" }
        $status = if ($item -in 'hwp:1','hwpx:0') { 'invalid' } else { 'valid' }
        $rows += [pscustomobject]@{format=$pair.format;index=$pair.index;status=$status}
    }
    if (Get-NextPair $rows) { throw 'Scheduler failed to stop after five valid warm pairs per format.' }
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
$pair = Get-NextPair $records
if (!$pair) { 'Complete: five valid warm pairs per format.'; return }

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
$row = [ordered]@{ format=$pair.format; index=$pair.index; profileId=$profileId; status='missing'; reason='observer did not finish'; observations=0 }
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
        -OldKit $OldKit -NewKit $NewKit -FixtureDirectory $FixtureDirectory -Output $dir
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
