#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$PreparedManifest,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$verify = Join-Path $PSScriptRoot 'Test-NativePreparedEngine.ps1'
$manifest = Get-Content -LiteralPath $PreparedManifest -Raw

function Assert-Rejected([string]$Expected, [scriptblock]$Check) {
    try {
        $null = & $Check
    } catch {
        if (!$_.Exception.Message.StartsWith($Expected, [StringComparison]::Ordinal)) { throw }
        "PASS: $Expected"
        return
    }
    throw "Expected rejection: $Expected"
}

$reference = (New-Item -ItemType Directory -Path "$output/reference").FullName
$prepared = (New-Item -ItemType Directory -Path "$output/prepared").FullName
foreach ($root in @($reference, $prepared)) {
    $manifest | Set-Content -LiteralPath "$root/.jueony-prepared.json"
    'control' | Set-Content -LiteralPath "$root/Cargo.toml"
    New-Item -ItemType Directory -Path "$root/src" | Out-Null
    'pub struct Control;' | Set-Content -LiteralPath "$root/src/lib.rs"
}
$run = { & $verify -PreparedEngine $prepared -ReferenceEngine $reference }
$receipt = & $run
if ($receipt.sourceFileCount -ne 2) { throw 'Positive control failed.' }
'PASS: matching control'

foreach ($case in @('count', 'target', 'hash', 'sourceId')) {
    $pin = $manifest | ConvertFrom-Json
    $expected = switch ($case) {
        'count'  { $pin.patches = @($pin.patches | Select-Object -Skip 1); 'Engine patch count differs.' }
        'target' { $pin.patches[0].name = 'wrong-target.patch'; 'Engine patch target differs' }
        'hash'   { $pin.patches[0].sha256 = '0' * 64; 'Engine patch SHA-256 differs' }
        'sourceId' { $pin.sourceId = '0' * 16; 'Prepared engine input identity differs.' }
    }
    $pin | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath "$prepared/.jueony-prepared.json"
    Assert-Rejected $expected $run
}
$manifest | Set-Content -LiteralPath "$prepared/.jueony-prepared.json"
'pub struct Replacement;' | Set-Content -LiteralPath "$prepared/src/lib.rs"
Assert-Rejected 'Prepared source SHA-256 differs' $run
Remove-Item -LiteralPath "$prepared/src/lib.rs"
Assert-Rejected 'Prepared source is missing' $run
Copy-Item -LiteralPath "$reference/src/lib.rs" -Destination "$prepared/src/lib.rs"
'evidence' | Set-Content -LiteralPath "$prepared/src/unexpected.rs"
Assert-Rejected 'Unexpected prepared source' $run
