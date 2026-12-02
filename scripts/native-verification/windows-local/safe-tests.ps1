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
$Steps = @($Steps | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
foreach ($step in $Steps) {
    switch ($step) {
        'Wrapper' { $manifest = Join-Path $Root 'engine\rhwp-wrap\Cargo.toml'; $features = @() }
        'EditorDefault' { $manifest = Join-Path $Root 'apps\editor-native\Cargo.toml'; $features = @() }
        'EditorFeatures' { $manifest = Join-Path $Root 'apps\editor-native\Cargo.toml'; $features = @('--features', 'model-loopback-tests,native-isolated-desktop-tests') }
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
    $passed = 0; $failed = 0; $ignored = 0
    Select-String -Path $log -Pattern '^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored' | ForEach-Object {
        $passed += [int]$_.Matches[0].Groups[1].Value; $failed += [int]$_.Matches[0].Groups[2].Value; $ignored += [int]$_.Matches[0].Groups[3].Value
    }
    $buildErrors = (Select-String -Path $log -Pattern '^error(\[E|: could not compile|: could not exec)' | Measure-Object).Count
    Add-Content -Encoding utf8 -Path $summaryPath -Value ("done {0} exit={1} passed={2} failed={3} ignored={4} build_errors={5} minutes={6:N1}" -f
        $step, $code, $passed, $failed, $ignored, $buildErrors, ((Get-Date) - $start).TotalMinutes)
    if ($code -eq 9001) { Add-Content -Encoding utf8 -Path $summaryPath -Value 'STOPPED: NVMe controller reset during the build'; break }
}
Add-Content -Encoding utf8 -Path $summaryPath -Value "finished $(Get-Date -Format o)"
