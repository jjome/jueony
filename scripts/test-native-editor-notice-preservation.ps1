#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$PopplerDirectory,
    [Parameter(Mandatory)][string]$ExpectedPopplerManifestSha256,
    [Parameter(Mandatory)][string]$HwpFixture,
    [Parameter(Mandatory)][string]$HwpxFixture,
    [Parameter(Mandatory)][string]$ScratchDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (Test-Path -LiteralPath $ScratchDirectory) { throw 'Use a new scratch directory.' }
$scratch = (New-Item -Path $ScratchDirectory -ItemType Directory).FullName
$options = @{
    PackageDirectory = $PackageDirectory
    ExpectedManifestSha256 = $ExpectedManifestSha256
    PopplerDirectory = $PopplerDirectory
    ExpectedPopplerManifestSha256 = $ExpectedPopplerManifestSha256
    OutputDirectory = Join-Path $scratch 'kit'
}
$kit = & (Join-Path $PSScriptRoot 'New-NativeEditorOfflineKit.ps1') @options
$poppler = Join-Path $kit.Directory 'poppler'
$audit = Join-Path $PSScriptRoot 'Test-NativeEditorInstitutionKit.ps1'
$appNotices = @(
    'LICENSE.txt','THIRD_PARTY_NOTICES.md','rhwp-LICENSE.txt','rhwp-THIRD_PARTY_LICENSES.md',
    'Rust-COPYRIGHT-library.html','svg2pdf-LICENSE-APACHE.txt','svg2pdf-LICENSE-MIT.txt','svg2pdf-NOTICE.txt'
)
$optionalNotices = @(Get-ChildItem -LiteralPath $poppler -File | Where-Object Extension -in '.txt','.md' | Select-Object -ExpandProperty Name)
if ($optionalNotices -notcontains 'THIRD_PARTY_NOTICES.txt' -or $optionalNotices.Count -lt 2) {
    throw 'Supply a verified optional QA payload with its notice and at least one license file.'
}

function Get-Sha([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }

$contract = [ordered]@{
    schema = 1
    manifests = @{package=$kit.ManifestSha256; poppler=$kit.PopplerManifestSha256}
    assets = @(Get-ChildItem -LiteralPath $kit.Directory -File -Force | ForEach-Object {
        @{path=$_.Name;sha256=Get-Sha $_.FullName}
    })
    notices = @('package/THIRD_PARTY_NOTICES.md') + @($optionalNotices | ForEach-Object { "poppler/$_" })
    runtimePaths = @{editor='package/jueony-editor-native.exe';poppler='poppler/pdftotext.exe'}
    externalUrls = @()
}
$approved = Join-Path $scratch 'approved.json'
$contract | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $approved -Encoding utf8NoBOM
$approvedDigest = Get-Sha $approved
$null = & $audit -KitDirectory $kit.Directory -Declaration $approved -ExpectedDeclarationSha256 $approvedDigest

$contract.assets += @{path='institution-unavailable.dat';sha256='0' * 64}
$missing = Join-Path $scratch 'missing.json'
$contract | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $missing -Encoding utf8NoBOM
$rejected = $false
try { $null = & $audit -KitDirectory $kit.Directory -Declaration $missing -ExpectedDeclarationSha256 (Get-Sha $missing) }
catch {
    if (!$_.Exception.Message.Contains('Required institution asset is missing: institution-unavailable.dat')) { throw }
    $rejected = $true
}
if (!$rejected) { throw 'The unavailable institution asset was accepted.' }
'PASS unavailable asset rejected before installation.'

$installOptions = @{
    PackageDirectory = $kit.PackageDirectory
    ExpectedManifestSha256 = $kit.ManifestSha256
    HwpFixture = $HwpFixture
    HwpxFixture = $HwpxFixture
    ScratchDirectory = Join-Path $scratch 'install-retry'
}
$result = & (Join-Path $PSScriptRoot 'test-native-editor-portable-install.ps1') @installOptions
if ($result.Result -cne 'PASS') { throw 'Portable installation regression did not pass.' }
foreach ($name in $appNotices) {
    $hash = Get-Sha (Join-Path $PackageDirectory $name)
    foreach ($directory in $kit.PackageDirectory,$result.PreviousVersion,$result.InterruptedStage,$result.InstalledVersion) {
        if ((Get-Sha (Join-Path $directory $name)) -cne $hash) { throw "App notice changed: $name" }
    }
    "PASS app notice $hash $name in kit, old, interrupted stage and retried installation."
}
foreach ($name in @('poppler.json','pdftotext.exe') + $optionalNotices) {
    $hash = Get-Sha (Join-Path $PopplerDirectory $name)
    if ((Get-Sha (Join-Path $poppler $name)) -cne $hash) { throw "Optional payload changed: $name" }
    "PASS optional kit payload $hash $name preserved after app install and retry."
}
$null = & $audit -KitDirectory $kit.Directory -Declaration $approved -ExpectedDeclarationSha256 $approvedDigest
"PASS approved declaration $approvedDigest and both manifests still verify."
$result
