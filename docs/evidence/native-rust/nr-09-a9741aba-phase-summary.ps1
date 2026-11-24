param([Parameter(Mandatory)][string]$Log)
$ErrorActionPreference = 'Stop'
$records = [Collections.Generic.List[object]]::new()
$format = $null
$stage = $null
$sample = $null
foreach ($line in Get-Content -LiteralPath $Log) {
    if ($line -match '^fixture=(hwp|hwpx) ') { $format = $Matches[1] }
    if ($line -match '^phase_begin stage=(single|cross)$') {
        if ($stage -or !$format) { throw 'Unexpected sample start' }
        $stage = $Matches[1]
        $sample = @{}
    }
    if ($stage -and $line -match '^phase (\w+)_us=(\d+)') {
        $key = $Matches[1]
        $sample[$key] = [long]$sample[$key] + [long]$Matches[2]
    }
    if ($line -match '^phase_end stage=(single|cross)$') {
        if ($stage -ne $Matches[1]) { throw 'Unexpected sample end' }
        $records.Add([pscustomobject]@{ Format = $format; Stage = $stage; Phases = $sample })
        $stage = $null
    }
}
if ($stage -or $records.Count -ne 24) { throw "Expected 24 complete samples, got $($records.Count)" }
foreach ($group in $records | Group-Object Format,Stage) {
    if ($group.Count -ne 6) { throw "Expected 6 samples in $($group.Name)" }
    $trials = @($group.Group | Select-Object -Skip 1)
    $phases = $trials[0].Phases.Keys | Sort-Object
    foreach ($key in $phases) {
        if ($trials.Where({ !$_.Phases.ContainsKey($key) }).Count) { throw "Missing $key phase" }
        $times = @($trials | ForEach-Object { $_.Phases[$key] } | Sort-Object)
        [pscustomobject]@{ Workload = $group.Name; Phase = $key; MinUs = $times[0]; P50Us = $times[2]; MaxUs = $times[4] }
    }
}
