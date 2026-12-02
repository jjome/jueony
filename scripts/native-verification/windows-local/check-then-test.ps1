param(
    [Parameter(Mandatory)][string]$Integration,
    [Parameter(Mandatory)][string]$Verify,
    [Parameter(Mandatory)][string]$Label,
    [string]$TestSteps = 'Wrapper',
    [string]$Select = '',
    [string]$Filter = ''
)
# One build at a time: type-check the integration tip; if all three checks pass, move the checked
# marker, move the verify worktree to that commit and run the requested test steps there.
$ErrorActionPreference = 'Stop'
$scratch = $PSScriptRoot
$commit = (& git -C $Integration rev-parse --short HEAD).Trim()
$checkLog = Join-Path $Integration "build\checks\$Label"
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $scratch 'check-native.ps1') -Root $Integration `
    -TargetDir (Join-Path $Integration 'build\target-check') -LogDir $checkLog -Jobs 2 | Out-Null
$summary = Get-Content (Join-Path $checkLog 'summary.txt')
$ok = @($summary | Where-Object { $_ -match 'exit=0 errors=0' }).Count -eq 3
$stopped = @($summary | Where-Object { $_ -match 'STOPPED' }).Count -gt 0
$result = Join-Path $Integration "build\checks\$Label\pipeline.txt"
if (!$ok) {
    Set-Content -Encoding utf8 -Path $result -Value "check failed at $commit (stopped=$stopped)"
    exit 1
}
& git -C $Integration branch -f claude/native-integration-checked $commit
& git -C $Verify checkout -q --detach $commit
$testLog = Join-Path $Verify "build\tests\$Label"
# Empty values would leave `-Select`/`-Filter` without an argument, so pass them only when set.
$testArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $scratch 'safe-tests.ps1'), '-Root', $Verify,
              '-LogDir', $testLog, '-Steps', $TestSteps, '-Jobs', '2', '-TestThreads', '2')
if ($Select) { $testArgs += @('-Select', $Select) }
if ($Filter) { $testArgs += @('-Filter', $Filter) }
& powershell.exe @testArgs | Out-Null
Set-Content -Encoding utf8 -Path $result -Value "checked $commit; tests in $testLog"
