#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9A-Fa-f]{64}\z')][string]$ExpectedPackageManifestSha256,
    [Parameter(Mandatory)][string]$HwpFixture,
    [Parameter(Mandatory)][string]$HwpxFixture,
    [Parameter(Mandatory)][string]$ScratchDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The institution release smoke test requires Windows.' }
if (Test-Path -LiteralPath $ScratchDirectory) { throw 'Use a new scratch directory.' }
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$source = (Resolve-Path -LiteralPath $PackageDirectory).Path
$fixtures = @(foreach ($path in $HwpFixture,$HwpxFixture) { Get-FileHash -LiteralPath (Resolve-Path -LiteralPath $path).Path })
$kitOptions = @{
    PackageDirectory = $source
    ExpectedManifestSha256 = $ExpectedPackageManifestSha256
    OutputDirectory = Join-Path $scratch 'kit'
}
$kit = & (Join-Path $PSScriptRoot 'New-NativeEditorOfflineKit.ps1') @kitOptions
$audit = Join-Path $PSScriptRoot 'Test-NativeEditorInstitutionKit.ps1'
$declaration = Join-Path $scratch 'institution.json'
$assets = (New-Item -Path (Join-Path $kit.Directory 'institution') -ItemType Directory).FullName
[IO.File]::Copy($fixtures[0].Path,(Join-Path $assets 'sample.hwp'))
[IO.File]::Copy($fixtures[1].Path,(Join-Path $assets 'sample.hwpx'))
'Synthetic test documents for institution release verification.' |
    Set-Content -LiteralPath (Join-Path $assets 'NOTICE.txt') -Encoding utf8NoBOM

function Get-Inventory([string]$Directory) {
    Get-ChildItem -LiteralPath $Directory -Recurse -File -Force | Get-FileHash | Select-Object Path,Hash
}

function Assert-Unchanged($Inventory) {
    $after = Get-FileHash -LiteralPath $Inventory.Path
    if (Compare-Object $Inventory $after -Property Path,Hash) { throw 'Protected files changed.' }
}

$contract = [ordered]@{
    schema = 1
    manifests = @{package = $kit.ManifestSha256; poppler = $null}
    assets = @(foreach ($entry in Get-Inventory $kit.Directory) {
        $relative = [IO.Path]::GetRelativePath($kit.Directory,$entry.Path).Replace('\','/')
        if (!$relative.StartsWith('package/')) { @{path = $relative; sha256 = $entry.Hash.ToLowerInvariant()} }
    })
    notices = @('package/THIRD_PARTY_NOTICES.md','institution/NOTICE.txt')
    runtimePaths = @{editor='package/jueony-editor-native.exe'; documentCli='package/jueony-doc.exe'}
    externalUrls = @()
}
$contract | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $declaration -Encoding utf8NoBOM
$digest = (Get-FileHash -LiteralPath $declaration).Hash.ToLowerInvariant()
$sourceBefore = @(Get-Inventory $source)
$kitBefore = @(Get-Inventory $kit.Directory)
$installRoot = (New-Item -Path (Join-Path $scratch 'installed') -ItemType Directory).FullName
$auditResult = & $audit -KitDirectory $kit.Directory -Declaration $declaration -ExpectedDeclarationSha256 $digest
if ($auditResult.Status -cne 'OfflineAssetsVerified' -or @(Get-ChildItem -LiteralPath $installRoot -Force).Count) {
    throw 'Institution preflight did not finish independently of installation.'
}
Assert-Unchanged $kitBefore
$auditResult | ConvertTo-Json -Depth 6
'PASS institution preflight passed without publishing an installation.'

$install = & $kit.Installer -PackageDirectory $kit.PackageDirectory -ExpectedManifestSha256 $kit.ManifestSha256 -InstallRoot $installRoot
$installedBefore = @(Get-Inventory $installRoot)
foreach ($format in 'hwp','hwpx') {
    $output = & $install.CommandLineExecutable inspect (Join-Path $assets "sample.$format")
    $report = $output | ConvertFrom-Json
    if ($LASTEXITCODE -or $report.format -cne $format -or $report.page_count -lt 1) {
        throw "Installed product CLI did not inspect $format."
    }
    "PASS installed $($install.Version) product CLI inspected $format ($($report.page_count) pages)."
}

$rejected = Join-Path $scratch 'rejected-kit'
$null = Copy-Item -LiteralPath $kit.Directory -Destination $rejected -Recurse -PassThru
'modified release fixture' | Set-Content -LiteralPath (Join-Path $rejected 'institution/sample.hwp')
$denied = $false
try {
    $null = & $audit -KitDirectory $rejected -Declaration $declaration -ExpectedDeclarationSha256 $digest
} catch {
    if (!$_.Exception.Message.Contains('Institution asset SHA-256 mismatch: institution/sample.hwp')) { throw }
    $denied = $true
}
if (!$denied) { throw 'The altered institution kit passed preflight.' }
Assert-Unchanged ($fixtures + $sourceBefore + $kitBefore + $installedBefore)
if (@(Get-ChildItem -LiteralPath $installRoot -Force).Count -ne 1) { throw 'Rejected preflight changed the installation inventory.' }
if ((Get-FileHash -LiteralPath (Join-Path $rejected 'package/package.json')).Hash -ne $kit.ManifestSha256) {
    throw 'Rejected preflight changed the candidate package manifest.'
}
'PASS tampered candidate rejected before install; published installation, source fixtures, approved kit and manifests preserved.'
