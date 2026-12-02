param(
    [Parameter(Mandatory)][string]$Root,
    [Parameter(Mandatory)][string]$TargetDir,
    [Parameter(Mandatory)][string]$LogDir,
    [string[]]$Components = @('Wrapper', 'Editor', 'EditorDefault'),
    [int]$Jobs = 3
)
# `cargo check --all-targets --keep-going` for the wrapper, the editor with the test features, and
# the editor with default features. One build at a time; stops if the NVMe controller resets.
$ErrorActionPreference = 'Stop'
# `powershell -File` passes a comma list as one string; split it back into components.
$Components = @($Components | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
. (Join-Path $PSScriptRoot 'safe-cargo.ps1')
Set-CargoEnvironment $Root
$gnu = 'x86_64-pc-windows-gnu'
New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
$summary = @()
foreach ($component in $Components) {
    switch ($component) {
        'Editor' { $manifest = Join-Path $Root 'apps\editor-native\Cargo.toml'; $features = @('--features', 'model-loopback-tests,native-isolated-desktop-tests') }
        'EditorDefault' { $manifest = Join-Path $Root 'apps\editor-native\Cargo.toml'; $features = @() }
        default { $manifest = Join-Path $Root 'engine\rhwp-wrap\Cargo.toml'; $features = @() }
    }
    $log = Join-Path $LogDir "check-$($component.ToLowerInvariant()).log"
    $cargoArgs = @('check', '--locked', '--offline', '--all-targets', '--keep-going', '--jobs', $Jobs, '--message-format', 'short',
                   '--manifest-path', $manifest, '--target-dir', $TargetDir, '--target', $gnu) + $features
    $start = Get-Date
    $code = Invoke-SafeCargo $cargoArgs $log
    $errors = (Select-String -Path $log -Pattern ': error(\[|:)' -ErrorAction SilentlyContinue | Measure-Object).Count
    $summary += "$component exit=$code errors=$errors seconds=$([int]((Get-Date) - $start).TotalSeconds) log=$log"
    if ($code -eq 9001) { $summary += 'STOPPED: NVMe controller reset during the build'; break }
}
$summary | Set-Content -Encoding utf8 (Join-Path $LogDir 'summary.txt')
$summary
