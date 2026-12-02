param(
    [Parameter(Mandatory)][string]$Root,
    [Parameter(Mandatory)][string]$LogDir,
    [Parameter(Mandatory)][string[]]$Steps,
    [int]$Jobs = 2,
    [int]$TestThreads = 2,
    # Optional cargo test selection, e.g. "--test,native_table_spans" or "--lib"; comma separated.
    [string]$Select = '',
    # Optional libtest name filter, e.g. "n007_".
    [string]$Filter = ''
)
# Runs test steps one after another with the NVMe watchdog. Steps: Wrapper, EditorDefault, EditorFeatures.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'safe-cargo.ps1')
Set-CargoEnvironment $Root
$gnu = 'x86_64-pc-windows-gnu'
$targetDir = Join-Path $Root 'build\target-test'
New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
$summaryPath = Join-Path $LogDir 'summary.txt'
Set-Content -Encoding utf8 -Path $summaryPath -Value "started $(Get-Date -Format o) at $((& git -C $Root rev-parse --short HEAD))"
# Isolated tests can run the same libtest inside Cargo's test process.
# Keep one final summary per Cargo target, including targets with zero matches.
function Get-CargoTestTotals([string]$Log, [bool]$Filtered) {
    $targets = [Collections.Generic.List[object]]::new()
    $target = $null
    foreach ($line in [IO.File]::ReadLines($Log)) {
        if ($line -match '^\s+(Running (unittests |tests[\\/]).+ \(.+\)|Doc-tests \S+)\s*$') {
            $target = @{ Expected = $null; Result = $null }
            $targets.Add($target)
            $nestedStart = $null
            $childTests = $null
        } elseif ($null -eq $target) {
            continue
        } elseif ($line -match '^running (\d+) tests?$') {
            $size = [int]$Matches[1]
            if ($null -eq $target.Expected) { $target.Expected = $size } else { $nestedStart = $size }
            $target.Result = $null
        } elseif ($line -match '^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out') {
            $counts = [int[]]@($Matches[2], $Matches[3], $Matches[4])
            $size = $counts[0] + $counts[1] + $counts[2] + [int]$Matches[5]
            if ($size -eq $target.Expected -and $size -ne $childTests -and ($Filtered -or [int]$Matches[6] -eq 0)) {
                $target.Result = $counts
            }
            $childTests = $null
            $nestedStart = $null
        } elseif ($line -match '^test .+ \.\.\.' -or $line -match '^(ok|FAILED|ignored)$') {
            if ($null -ne $nestedStart -and $line.StartsWith('test ')) { $childTests = $nestedStart }
            $nestedStart = $null
            $target.Result = $null
        }
    }
    $totals = @{ Passed = 0; Failed = 0; Ignored = 0; Complete = 0; Seen = $targets.Count }
    foreach ($target in $targets) {
        if ($null -ne $target.Result) {
            $totals.Passed += $target.Result[0]
            $totals.Failed += $target.Result[1]
            $totals.Ignored += $target.Result[2]
            $totals.Complete++
        }
    }
    $totals
}

$Steps = @($Steps | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
if (!$Steps.Count) { throw 'Specify at least one test step.' }
$roundCode = 0
foreach ($step in $Steps) {
    switch ($step) {
        'Wrapper' { $manifest = Join-Path $Root 'engine\rhwp-wrap\Cargo.toml'; $features = @() }
        'EditorDefault' { $manifest = Join-Path $Root 'apps\editor-native\Cargo.toml'; $features = @() }
        'EditorFeatures' { $manifest = Join-Path $Root 'apps\editor-native\Cargo.toml'; $features = @('--features', 'model-loopback-tests,native-isolated-desktop-tests') }
        default { throw "Unknown test step: $step" }
    }
    $log = Join-Path $LogDir "$step.log"
    $selection = @($Select -split ',' | Where-Object { $_ })
    # Several comma separated libtest name filters go after the separator, where libtest accepts more than one.
    $filterArgs = @($Filter -split ',' | Where-Object { $_ })
    # Editor tests register Win32 window classes and share process-wide document ids, so they run one at a time.
    $threads = if ($step -like 'Editor*') { 1 } else { $TestThreads }
    $cargoArgs = @('test', '--locked', '--offline', '--no-fail-fast', '--jobs', $Jobs, '--manifest-path', $manifest,
                   '--target-dir', $targetDir, '--target', $gnu) + $features + $selection + @('--', '--test-threads', $threads) + $filterArgs
    Add-Content -Encoding utf8 -Path $summaryPath -Value "running $step $(Get-Date -Format o)"
    $start = Get-Date
    $code = Invoke-SafeCargo $cargoArgs $log
    $counts = Get-CargoTestTotals $log ($filterArgs.Count -gt 0)
    $buildErrors = (Select-String -Path $log -Pattern '^error(\[E|: could not compile|: could not exec)' | Measure-Object).Count
    Add-Content -Encoding utf8 -Path $summaryPath -Value ("done {0} exit={1} passed={2} failed={3} ignored={4} build_errors={5} minutes={6:N1}" -f
        $step, $code, $counts.Passed, $counts.Failed, $counts.Ignored, $buildErrors, ((Get-Date) - $start).TotalMinutes)
    if ($code -ne 0 -and $roundCode -eq 0) { $roundCode = $code }
    if ($counts.Seen -eq 0 -or $counts.Complete -ne $counts.Seen) {
        Add-Content -Encoding utf8 -Path $summaryPath -Value "incomplete $step targets=$($counts.Complete)/$($counts.Seen)"
        if ($roundCode -eq 0) { $roundCode = 1 }
    }
    if (($counts.Failed -or $buildErrors) -and $roundCode -eq 0) { $roundCode = 1 }
    if ($code -eq 9001) { $roundCode = 9001; Add-Content -Encoding utf8 -Path $summaryPath -Value 'STOPPED: NVMe controller reset during the build'; break }
}
Add-Content -Encoding utf8 -Path $summaryPath -Value "finished $(Get-Date -Format o)"
exit $roundCode
