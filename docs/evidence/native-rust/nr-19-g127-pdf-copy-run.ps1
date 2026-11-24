param(
    [Parameter(Mandatory)][string]$Binary,
    [Parameter(Mandatory)][string]$Output
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$root = (Resolve-Path "$repo/build/rhwp-wrap").Path
$program = (Resolve-Path -LiteralPath $Binary).Path
$run = [IO.Path]::GetFullPath($Output)
foreach ($path in $program, $run) {
    if (!$path.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Use an isolated build path in this worktree'
    }
}
New-Item -ItemType Directory $run | Out-Null
$launcher = Get-Content "$PSScriptRoot/nr-09-long-window-run.ps1" -Raw
$desktop = [regex]::Match($launcher, "(?s)Add-Type -TypeDefinition @'\r?\n(.*?)\r?\n'@")
if (!$desktop.Success) { throw 'Cannot load inactive desktop launcher' }
Add-Type -TypeDefinition $desktop.Groups[1].Value
$variables = 'TEMP','TMP','LOCALAPPDATA','APPDATA','USERPROFILE','JUEONY_G127_OUTPUT','JUEONY_G127_PREVIEW_DIR'
$previous = @{}
foreach ($name in $variables) { $previous[$name] = [Environment]::GetEnvironmentVariable($name,'Process') }
try {
    foreach ($name in $variables[0..4]) {
        $profile = (New-Item -ItemType Directory -Path "$run/profile/$name" -Force).FullName
        [Environment]::SetEnvironmentVariable($name,$profile,'Process')
    }
    $env:JUEONY_G127_OUTPUT = "$run/matrix"
    Remove-Item Env:JUEONY_G127_PREVIEW_DIR -ErrorAction SilentlyContinue
    Get-FileHash -LiteralPath $program
    foreach ($test in @(
        'print_sink::tests::native_g127_sources_and_memory_sheets'
        'print_preview::pdf_copy::imposed_pdf_preserves_order_stock_and_blank_slots'
        'print_preview::tests::owned_preview_navigates_a_real_two_page_pdf'
    )) {
        $name = ($test -split '::')[-1]
        $log = "$run/$name.log"
        $command = 'cmd.exe /d /s /c ""' + $program + '" --exact ' + $test +
            ' --ignored --test-threads=1 --nocapture > "' + $log + '" 2>&1"'
        $status = [JueonyDesktopRun]::Run("$env:SystemRoot/System32/cmd.exe",$command,$run,360000)
        Get-Content -LiteralPath $log -Tail 12
        Get-FileHash -LiteralPath $log
        if ($status -or !(Select-String -LiteralPath $log -Pattern '1 passed; 0 failed' -Quiet)) {
            throw "$name failed with exit $status"
        }
    }
} finally {
    foreach ($name in $variables) { [Environment]::SetEnvironmentVariable($name,$previous[$name],'Process') }
}
