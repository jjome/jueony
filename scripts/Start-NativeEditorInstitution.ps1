#requires -Version 7.0
# N045: the institution entry point of a kit built with -IncludeInstitutionTools.
# Every start re-audits the kit against the separately trusted declaration, then opens the
# verified installation with the managed policy path and its SHA-256. The product applies the
# policy only when it is started this way.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Declaration,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9A-Fa-f]{64}\z')][string]$ExpectedDeclarationSha256,
    [Parameter(Mandatory)][string]$InstallRoot,
    [string]$KitDirectory = $PSScriptRoot,
    [string[]]$AcknowledgedEndpointId = @(),
    [switch]$CheckOnly
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The institution launcher requires Windows.' }

$audit = & (Join-Path $PSScriptRoot 'Test-NativeEditorOfflineEndpoints.ps1') -KitDirectory $KitDirectory `
    -Declaration $Declaration -ExpectedDeclarationSha256 $ExpectedDeclarationSha256 `
    -AcknowledgedEndpointId $AcknowledgedEndpointId
if ($audit.Status -cne 'OfflineEndpointsVerified') { throw 'The kit endpoints were not verified.' }
if (!$audit.Policy.present) { throw 'An institution start requires a managed policy in the kit.' }

$kit = (Get-Item -LiteralPath ([IO.Path]::GetFullPath($KitDirectory, (Get-Location).ProviderPath)) -Force).FullName
$options = @{
    PackageDirectory = Join-Path $kit 'package'
    ExpectedManifestSha256 = $audit.PackageManifestSha256
    InstallRoot = $InstallRoot
    ReuseVerifiedInstall = $true
    InstitutionPolicyPath = Join-Path $kit 'institution\policy.json'
    ExpectedInstitutionPolicySha256 = $audit.Policy.sha256
}
if ($audit.PopplerManifestSha256) { $options.ExpectedPopplerManifestSha256 = $audit.PopplerManifestSha256 }
if ($CheckOnly) { $options.CheckOnly = $true } else { $options.LaunchEditor = $true }
$result = & (Join-Path $kit 'Install-NativeEditorPortable.ps1') @options

[pscustomobject]@{
    Status = if ($CheckOnly) { 'InstitutionStartVerified' } else { 'InstitutionEditorStarted' }
    DeclarationSha256 = $audit.DeclarationSha256
    PackageManifestSha256 = $audit.PackageManifestSha256
    PolicySha256 = $audit.Policy.sha256
    PolicyDeniesAll = $audit.Policy.deniesAll
    AllowedDestinations = @($audit.Policy.rules | ForEach-Object { $_.destination } | Sort-Object -Unique)
    Install = $result
}
