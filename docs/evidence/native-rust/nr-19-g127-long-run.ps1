param(
    [Parameter(Mandatory)][string]$Binary,
    [Parameter(Mandatory)][string]$Output,
    [switch]$PhaseProbe
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$root = (Resolve-Path "$repo/build/rhwp-wrap").Path
$program = (Resolve-Path -LiteralPath $Binary).Path
$run = [IO.Path]::GetFullPath($Output)
foreach ($path in $program,$run) {
    if (!$path.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Use isolated build paths' }
}
New-Item -ItemType Directory $run | Out-Null
$launcher = Get-Content "$PSScriptRoot/nr-09-long-window-run.ps1" -Raw
$cpuCode = [regex]::Match($launcher, "(?s)Add-Type -TypeDefinition @'\r?\n(.*?)\r?\n'@")
if (!$cpuCode.Success) { throw 'Missing system CPU counter' }
Add-Type -TypeDefinition $cpuCode.Groups[1].Value
$variables = 'TEMP','TMP','LOCALAPPDATA','APPDATA','USERPROFILE','JUEONY_G127_LONG_ROOT',
    'JUEONY_G127_LONG_PAGES','JUEONY_G127_LONG_FORMAT','JUEONY_G127_LONG_MODE'
$previous = @{}
foreach ($name in $variables) { $previous[$name] = [Environment]::GetEnvironmentVariable($name,'Process') }

function Measure-Case($pages, $format, $mode) {
    $env:JUEONY_G127_LONG_PAGES = [string]$pages
    $env:JUEONY_G127_LONG_FORMAT = $format
    $env:JUEONY_G127_LONG_MODE = $mode
    $tag = "$pages-$format-$mode"
    $before = [JueonyDesktopRun]::CpuTicks()
    $buildsBefore = @(Get-Process cargo,rustc,clang,ld.lld -ErrorAction SilentlyContinue).Count
    $test = if ($PhaseProbe) { 'print_preview_pdf::imposed_pdf_long_document_probe' }
        else { 'print_preview::pdf_copy::imposed_pdf_long_document_probe' }
    $job = Start-Process -FilePath $program -ArgumentList @(
        '--exact',$test,'--ignored','--test-threads=1','--nocapture'
    ) -WindowStyle Hidden -PassThru -WorkingDirectory $run -RedirectStandardOutput "$run/$tag.log" -RedirectStandardError "$run/$tag.err"
    $working = 0L
    $private = 0L
    $deadline = (Get-Date).AddMinutes(6)
    while (!$job.HasExited) {
        try {
            $job.Refresh()
            $working = [Math]::Max($working,$job.WorkingSet64)
            $private = [Math]::Max($private,$job.PrivateMemorySize64)
        } catch [InvalidOperationException] {
            if (!$job.HasExited) { throw }
        }
        if ((Get-Date) -gt $deadline) {
            $job.Kill()
            throw "$tag timed out"
        }
        Start-Sleep -Milliseconds 100
    }
    $job.WaitForExit()
    $after = [JueonyDesktopRun]::CpuTicks()
    $buildsAfter = @(Get-Process cargo,rustc,clang,ld.lld -ErrorAction SilentlyContinue).Count
    $busy = 100 * (1 - ($after[0] - $before[0]) / ($after[1] - $before[1]))
    '{0} cpu_pct={1:F2} builds={2}->{3} sampled_working={4} sampled_private={5} exit={6}' -f $tag,$busy,$buildsBefore,$buildsAfter,$working,$private,$job.ExitCode
    Get-Content -LiteralPath "$run/$tag.log","$run/$tag.err" -Tail 10
    if ($job.ExitCode -or !(Select-String -LiteralPath "$run/$tag.log" '1 passed; 0 failed' -Quiet)) { throw "$tag failed" }
}

try {
    foreach ($name in $variables[0..4]) {
        $folder = (New-Item -ItemType Directory -Force "$run/profile/$name").FullName
        [Environment]::SetEnvironmentVariable($name,$folder,'Process')
    }
    $env:JUEONY_G127_LONG_ROOT = $run
    Get-FileHash -LiteralPath $program
    $sizes = if ($PhaseProbe) { @(73) } else { @(17,73) }
    foreach ($pages in $sizes) {
        foreach ($format in 'hwp','hwpx') { Measure-Case $pages $format 'prepare' }
    }
    foreach ($case in @(
        @(17,'hwp','2'), @(17,'hwpx','4'), @(73,'hwp','4'), @(73,'hwpx','2'),
        @(73,'hwp','2'), @(73,'hwpx','4'), @(17,'hwp','4'), @(17,'hwpx','2')
    )) {
        if ($PhaseProbe -and $case[0] -ne 73) { continue }
        Measure-Case @case
    }
} finally {
    foreach ($name in $variables) { [Environment]::SetEnvironmentVariable($name,$previous[$name],'Process') }
}
