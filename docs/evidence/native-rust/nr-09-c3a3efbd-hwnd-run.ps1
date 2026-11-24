param([Parameter(Mandatory)][string]$Binary)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$root = (Resolve-Path "$repo/build/rhwp-wrap/nr-09-task-12/b138a0c8").Path
$program = (Resolve-Path -LiteralPath $Binary).Path
if (!$program.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Use a binary built under the isolated benchmark root'
}

$launcher = Get-Content (Join-Path $PSScriptRoot 'nr-09-long-window-run.ps1') -Raw
$desktopCode = [regex]::Match($launcher, "(?s)Add-Type -TypeDefinition @'\r?\n(.*?)\r?\n'@")
if (!$desktopCode.Success) { throw 'Could not locate the existing inactive desktop launcher' }
Add-Type -TypeDefinition $desktopCode.Groups[1].Value

$run = (New-Item -ItemType Directory (Join-Path $root ('edit-' + [guid]::NewGuid().ToString('N')))).FullName
$shell = Join-Path $env:SystemRoot 'System32/cmd.exe'
$test = 'window::window_performance_test::large_document::native_large_document_baseline'
$variables = @('TEMP','TMP','LOCALAPPDATA','APPDATA','JUEONY_LARGE_WINDOW_PERF_SCOPED_REGRESSION','JUEONY_NR09_EDIT_SCOPE','JUEONY_NR09_CROSS_PAGE_CACHE')
$previous = @{}
foreach ($name in $variables) { $previous[$name] = [Environment]::GetEnvironmentVariable($name,'Process') }
try {
    Write-Output "run_directory=$run"
    Get-FileHash -LiteralPath $program
    $env:JUEONY_LARGE_WINDOW_PERF_SCOPED_REGRESSION = '1'
    $repeat = 0
    $proof = $null
    foreach ($mode in 'force','cached','cached','force') {
        $repeat++
        $env:JUEONY_NR09_EDIT_SCOPE = 'long'
        if ($mode -eq 'cached') { $env:JUEONY_NR09_CROSS_PAGE_CACHE = '1' }
        else { Remove-Item Env:JUEONY_NR09_CROSS_PAGE_CACHE -ErrorAction SilentlyContinue }
        $env:TEMP = (New-Item -ItemType Directory -Path "$run/$repeat/temp" -Force).FullName
        $env:TMP = $env:TEMP
        $env:LOCALAPPDATA = (New-Item -ItemType Directory -Path "$run/$repeat/local" -Force).FullName
        $env:APPDATA = (New-Item -ItemType Directory -Path "$run/$repeat/roaming" -Force).FullName
        $log = Join-Path $run "edit-$repeat-$mode.log"
        $command = 'cmd.exe /d /s /c ""' + $program + '" --exact ' + $test +
            ' --ignored --nocapture --test-threads=1 > "' + $log + '" 2>&1"'
        $buildsBefore = @(Get-Process cargo,rustc,clang,ld.lld -ErrorAction SilentlyContinue).Count
        $before = [JueonyDesktopRun]::CpuTicks()
        $status = [JueonyDesktopRun]::Run($shell,$command,$run,480000)
        $after = [JueonyDesktopRun]::CpuTicks()
        $buildsAfter = @(Get-Process cargo,rustc,clang,ld.lld -ErrorAction SilentlyContinue).Count
        $busy = 100 * (1 - ($after[0] - $before[0]) / ($after[1] - $before[1]))
        Write-Output ('repeat={0} cpu_busy_pct={1:F2} build_processes={2}->{3} exit={4} mode={5}' -f $repeat,$busy,$buildsBefore,$buildsAfter,$status,$mode)
        Get-FileHash -LiteralPath $log
        if ($status) {
            Get-Content -LiteralPath $log -Tail 25
            throw "Edit scope harness failed in repeat $repeat"
        }
        $observed = @(Select-String -LiteralPath $log -Pattern '^(fixture=|source_unchanged=|undo_proof |undo_saved |selection_pixels )' | ForEach-Object Line)
        if ($observed.Count -ne 10) { throw "Expected ten equivalence records in $mode repeat $repeat" }
        if ($null -eq $proof) { $proof = $observed -join "`n" }
        elseif (($observed -join "`n") -cne $proof) { throw "HWND equivalence differs in $mode repeat $repeat" }
        Select-String -LiteralPath $log -Pattern '^(run_id|fixture|source_unchanged)=|^(edit_scope|edit_effect|undo_effect) |^(single_|cross_|shift_|undo_proof|undo_saved|selection_pixels)' | ForEach-Object Line
    }
    Write-Output 'matched_proof_records=10 runs=4'
} finally {
    foreach ($name in $variables) { [Environment]::SetEnvironmentVariable($name,$previous[$name],'Process') }
}
