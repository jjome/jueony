[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $HwpLog,
    [Parameter(Mandatory)] [string] $HwpxLog,
    [string] $WindowPairs,
    [string] $OldKitId,
    [string] $NewKitId
)

$ErrorActionPreference = 'Stop'
$culture = [Globalization.CultureInfo]::InvariantCulture
$checks = [Collections.Generic.List[object]]::new()
$incomplete = [Collections.Generic.List[string]]::new()

function Read-Milliseconds($Value) {
    $number = [double]::Parse([string]$Value, [Globalization.NumberStyles]::Float, $culture)
    if ([double]::IsNaN($number) -or [double]::IsInfinity($number) -or $number -le 0) {
        throw "Invalid positive timing: $Value"
    }
    $number
}

function Add-BudgetCheck($Path, $Format, $Metric, $Measured, $Reference, $Ratio, $Floor) {
    $limit = $Reference + [math]::Max($Reference * ($Ratio - 1), $Floor)
    $checks.Add([pscustomobject]@{
        path = $Path; format = $Format; metric = $Metric
        measuredMs = [math]::Round($Measured, 3); referenceMs = [math]::Round($Reference, 3)
        limitMs = [math]::Round($limit, 3); passed = $Measured -le $limit
    })
}

$metrics = @('blank_first_page', 'open_first_page', 'edit_first_page', 'next_page')
# Windows release references from nr-09-release-baseline.md, in metric order.
$reference = @{
    hwp = @{ bytes = 15360; p50 = @(9.370, 21.174, 16.501, 6.542); p95 = @(33.237, 37.676, 20.926, 13.529) }
    hwpx = @{ bytes = 9271; p50 = @(10.320, 22.515, 17.316, 7.954); p95 = @(13.585, 48.569, 30.343, 10.207) }
}
$logs = @{ hwp = $HwpLog; hwpx = $HwpxLog }
foreach ($format in 'hwp', 'hwpx') {
    $lines = @(Get-Content -LiteralPath $logs[$format])
    $baseline = $reference[$format]
    if ($lines.Count -ne 6 -or $lines[0] -cne "format=$format pages=2 bytes=$($baseline.bytes) warmup=3 trials=30" -or
        $lines[1] -cne 'metric,min_ms,p50_ms,p95_ms,max_ms') {
        throw "Unexpected editor_baseline header or row count: $format"
    }
    $rows = @($lines[1..5] | ConvertFrom-Csv)
    for ($i = 0; $i -lt $metrics.Count; $i++) {
        $row = $rows[$i]
        $minimum, $p50, $p95, $maximum = @(
            Read-Milliseconds $row.min_ms
            Read-Milliseconds $row.p50_ms
            Read-Milliseconds $row.p95_ms
            Read-Milliseconds $row.max_ms
        )
        if ($row.metric -cne $metrics[$i] -or $minimum -gt $p50 -or $p50 -gt $p95 -or $p95 -gt $maximum) {
            throw "Unexpected metric sequence or quantiles: $format/$($row.metric)"
        }
        Add-BudgetCheck 'editor_baseline' $format "$($row.metric)/p50" $p50 $baseline.p50[$i] 1.30 5
        Add-BudgetCheck 'editor_baseline' $format "$($row.metric)/p95" $p95 $baseline.p95[$i] 1.50 8
    }
}

function Get-Median($Values) {
    $sorted = @($Values | Sort-Object)
    $middle = [int][math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { return $sorted[$middle] }
    ($sorted[$middle - 1] + $sorted[$middle]) / 2
}

if (!$WindowPairs) {
    $incomplete.Add('73-page window result not supplied')
} else {
    if (!$OldKitId -or !$NewKitId -or $OldKitId -eq $NewKitId) {
        throw 'Specify the distinct measured kit IDs with -WindowPairs.'
    }
    $pairs = @(Get-ChildItem -LiteralPath $WindowPairs -Filter 'pair-*.json' -File | ForEach-Object {
        Get-Content -LiteralPath $_.FullName -Raw | ConvertFrom-Json
    })
    $profiles = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($format in 'hwp', 'hwpx') {
        $timesByOrder = @{}
        foreach ($first in 'old', 'new') {
            $valid = @($pairs | Where-Object {
                $_.format -ceq $format -and $_.firstProduct -ceq $first -and
                $_.phase -ceq 'warm' -and $_.status -ceq 'valid'
            } | Sort-Object index)
            if ($valid.Count -lt 3) {
                $incomplete.Add("73-page $format/$first has $($valid.Count) valid warm pairs; need three")
                continue
            }
            $timesByOrder[$first] = @(foreach ($pair in ($valid | Select-Object -First 3)) {
                if (!$pair.profileId -or !$profiles.Add([string]$pair.profileId) -or
                    $pair.observations -ne 2 -or $pair.newProduct -cne $NewKitId) {
                    throw "Invalid pair identity: $format/$($pair.index)"
                }
                $directory = Join-Path $WindowPairs "pair-$format-$($pair.index)"
                $opens = @(Get-Content -LiteralPath (Join-Path $directory 'opens.jsonl') | ConvertFrom-Json)
                $oldIndex = if ($first -eq 'old') { 0 } else { 1 }
                $newIndex = 1 - $oldIndex
                if ($opens.Count -ne 2 -or $opens[$oldIndex].kit -cne $OldKitId -or
                    $opens[$newIndex].kit -cne $NewKitId -or @($opens | Where-Object {
                        $_.format -cne $format -or $_.pair -ne $pair.index
                    }).Count -ne 0 -or [datetime]$opens[0].observedUtc -gt [datetime]$opens[1].startedUtc) {
                    throw "Observation does not match pair: $format/$($pair.index)"
                }
                [pscustomobject]@{
                    old = Read-Milliseconds $opens[$oldIndex].milliseconds
                    new = Read-Milliseconds $opens[$newIndex].milliseconds
                }
            })
        }
        if ($timesByOrder.Count -eq 2) {
            # Compare the same execution position across the balanced orders.
            Add-BudgetCheck '73-page-process-to-title' $format 'run-first/p50' `
                (Get-Median $timesByOrder.new.new) (Get-Median $timesByOrder.old.old) 1.25 25
            Add-BudgetCheck '73-page-process-to-title' $format 'run-second/p50' `
                (Get-Median $timesByOrder.old.new) (Get-Median $timesByOrder.new.old) 1.25 25
        }
    }
}

$status = if ($checks | Where-Object { !$_.passed }) { 'regression' }
    elseif ($incomplete.Count) { 'incomplete' } else { 'pass' }
[pscustomobject]@{ status = $status; checks = $checks.ToArray(); incomplete = $incomplete.ToArray() } |
    ConvertTo-Json -Depth 4
if ($status -eq 'regression') { exit 1 }
if ($status -eq 'incomplete') { exit 2 }
