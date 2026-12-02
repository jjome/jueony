param(
    [Parameter(Mandatory)][string]$WaitSummary,
    [Parameter(Mandatory)][string]$Label,
    [Parameter(Mandatory)][string]$TestSteps
)
# Waits until the running test round writes "finished", then starts the next check-then-test round,
# so that only one build runs at a time.
$ErrorActionPreference = 'Stop'
$scratch = $PSScriptRoot
while (-not (Select-String -Path $WaitSummary -Pattern '^finished' -Quiet -ErrorAction SilentlyContinue)) {
    Start-Sleep -Seconds 30
}
# The check and test worktrees sit under the repository that holds this script.
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path
$int = Join-Path $repo '.claude\worktrees\integration'
$ver = Join-Path $repo '.claude\worktrees\verify'
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $scratch 'check-then-test.ps1') -Integration $int -Verify $ver -Label $Label -TestSteps $TestSteps
exit $LASTEXITCODE
