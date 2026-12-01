#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Probe,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$MingwBinDirectory
)
$ErrorActionPreference = 'Stop'
$probePath = (Resolve-Path -LiteralPath $Probe).Path
if ([IO.Path]::GetFileName($probePath) -ne 'editor-app-tests.exe') {
    throw 'Use the standalone editor-app-tests.exe from Build-NativeCheckpointProbe.ps1.'
}
$out = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$mingw = (Resolve-Path -LiteralPath $MingwBinDirectory).Path
$cases = [ordered]@{
    document = 'window::window_tabs_test::native_page_break_updates_caret_and_round_trips_both_formats'
    focus = 'window::window_tabs_test::native_nested_caret_and_f5_block_restore_in_both_formats'
    render = 'render::target_loss_test::d2d_target_loss_recreates_the_window_target_and_repaints_the_same_document'
    blank_page = 'render::target_loss_test::g003_blank_page_follows_dpi_change_and_device_loss_in_a_real_window'
}
$results = foreach ($entry in $cases.GetEnumerator()) {
    $scratch = (New-Item -ItemType Directory -Path (Join-Path $out $entry.Key)).FullName
    $start = [Diagnostics.ProcessStartInfo]::new($probePath)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $scratch
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($arg in '--exact', $entry.Value, '--nocapture') { $start.ArgumentList.Add($arg) }
    $start.Environment.Clear()
    $start.Environment['SystemRoot'] = $env:SystemRoot
    $start.Environment['WINDIR'] = $env:SystemRoot
    foreach ($name in 'TMP','TEMP','LOCALAPPDATA','APPDATA','USERPROFILE') { $start.Environment[$name] = $scratch }
    $start.Environment['PATH'] = "$mingw;$env:SystemRoot/System32;$env:SystemRoot"
    $child = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $child.StandardOutput.ReadToEndAsync()
        $stderr = $child.StandardError.ReadToEndAsync()
        $timedOut = !$child.WaitForExit(45000)
        if ($timedOut) { $child.Kill($true); $child.WaitForExit() }
        $standard = $stdout.GetAwaiter().GetResult()
        $standard | Set-Content -LiteralPath (Join-Path $scratch 'stdout.log')
        $stderr.GetAwaiter().GetResult() | Set-Content -LiteralPath (Join-Path $scratch 'stderr.log')
        [ordered]@{
            case = $entry.Key; test = $entry.Value; exitCode = $child.ExitCode; timedOut = $timedOut
            passed = !$timedOut -and $child.ExitCode -eq 0 -and $standard -match '1 passed; 0 failed'
        }
    } finally { $child.Dispose() }
}
[ordered]@{ probeSha256 = (Get-FileHash -LiteralPath $probePath).Hash; cases = @($results) } |
    ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $out 'result.json')
if (@($results | Where-Object { !$_.passed }).Count) { exit 1 }
exit 0
