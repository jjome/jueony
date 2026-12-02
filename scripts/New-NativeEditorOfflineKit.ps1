#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$PopplerDirectory,
    [ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedPopplerManifestSha256,
    [string]$InstitutionDeclaration,
    [ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedInstitutionDeclarationSha256,
    [string]$InstitutionPolicyPath,
    [switch]$IncludeInstitutionTools,
    [string]$EndpointReportPath,
    [string[]]$AcknowledgedEndpointId = @()
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ([bool]$InstitutionDeclaration -ne [bool]$ExpectedInstitutionDeclarationSha256) {
    throw 'Specify both the institution declaration and its trusted SHA-256.'
}
if ($EndpointReportPath -and !$IncludeInstitutionTools) {
    throw 'An endpoint report requires the institution tools audit.'
}
if ($IncludeInstitutionTools -and !$InstitutionDeclaration) {
    throw 'Bundled institution tools require a trusted institution declaration.'
}
if ($InstitutionPolicyPath -and !$InstitutionDeclaration) {
    throw 'A bundled institution policy requires a trusted institution declaration.'
}
function Copy-InstitutionPolicy([string]$Path, [string]$StageDirectory) {
    $full = [IO.Path]::GetFullPath($Path, (Get-Location).ProviderPath)
    if ($full -notmatch '\A[A-Z]:\\' -or $full.Substring(2).Contains(':') -or
        [IO.DriveInfo]::new($full.Substring(0, 3)).DriveType -eq [IO.DriveType]::Network) {
        throw 'Choose a local institution policy file.'
    }
    $ancestor = [IO.DirectoryInfo]::new([IO.Path]::GetDirectoryName($full))
    while ($ancestor) {
        if (!$ancestor.Exists -or $ancestor.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw 'Institution policy parent directories must have no reparse points.'
        }
        $ancestor = $ancestor.Parent
    }
    $entry = Get-Item -LiteralPath $full -Force
    if ($entry.PSIsContainer -or $entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or
        $entry.LinkType -eq 'HardLink') {
        throw 'The institution policy must be an ordinary file.'
    }
    $source = [IO.File]::Open($entry.FullName, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        if ($source.Length -lt 1 -or $source.Length -gt 64KB) { throw 'Invalid institution policy file size.' }
        $directory = [IO.Directory]::CreateDirectory((Join-Path $StageDirectory 'institution'))
        $target = [IO.File]::Open((Join-Path $directory.FullName 'policy.json'), [IO.FileMode]::CreateNew)
        try { $source.CopyTo($target) }
        finally { $target.Dispose() }
    } finally {
        $source.Dispose()
    }
}
$verifier = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$package = & $verifier -VerifyDirectory $PackageDirectory -ExpectedManifestSha256 $ExpectedManifestSha256
if ([bool]$PopplerDirectory -ne [bool]$ExpectedPopplerManifestSha256) {
    throw 'Specify both the Poppler directory and its trusted manifest SHA-256.'
}
$poppler = if ($PopplerDirectory) {
    & (Join-Path $PSScriptRoot 'Test-NativeEditorPoppler.ps1') -Directory $PopplerDirectory -ExpectedManifestSha256 $ExpectedPopplerManifestSha256
}
$output = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($OutputDirectory, (Get-Location).ProviderPath))
$parent = [IO.Path]::GetDirectoryName($output)
if (!$parent -or $output -notmatch '\A[A-Z]:\\' -or $output.Substring(2).Contains(':') -or
    [IO.DriveInfo]::new($output.Substring(0, 3)).DriveType -eq [IO.DriveType]::Network -or
    $output.StartsWith($package.Directory + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose a new local kit directory outside the input package.'
}
$ancestor = [IO.DirectoryInfo]::new($parent)
while ($ancestor) {
    if (!$ancestor.Exists -or $ancestor.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw 'The kit parent must exist and have no reparse points.'
    }
    $ancestor = $ancestor.Parent
}
if (Test-Path -LiteralPath $output) { throw 'The kit destination already exists.' }

$stage = Join-Path $parent ('.jueony-kit-' + [Guid]::NewGuid().ToString('N'))
$stageEntry = New-Item -Path $stage -ItemType Directory
$institutionAudit = $null
$endpointAudit = $null
try {
    $payload = [IO.Directory]::CreateDirectory((Join-Path $stage 'package')).FullName
    foreach ($member in Get-ChildItem -LiteralPath $package.Directory -File -Force) {
        if ($member.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw "The input package contains a reparse point: $($member.Name)"
        }
        [IO.File]::Copy($member.FullName, (Join-Path $payload $member.Name))
    }
    foreach ($name in @('Package-NativeEditor.ps1', 'Install-NativeEditorPortable.ps1', 'New-NativeEditorAssociation.ps1')) {
        [IO.File]::Copy((Join-Path $PSScriptRoot $name), (Join-Path $stage $name))
    }
    if ($IncludeInstitutionTools) {
        $tools = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'native-offline/institution-tools.json') -Raw |
            ConvertFrom-Json -AsHashtable
        if ($tools['schema'] -ne 1 -or $tools['files'] -isnot [Collections.IList]) { throw 'Invalid institution tool list.' }
        $null = [IO.Directory]::CreateDirectory((Join-Path $stage 'native-offline'))
        foreach ($name in $tools['files']) {
            if ($name -isnot [string] -or $name -cnotmatch '\A(?:native-offline/)?[A-Za-z0-9][A-Za-z0-9._-]*\z') {
                throw 'Invalid institution tool path.'
            }
            [IO.File]::Copy((Join-Path $PSScriptRoot $name), (Join-Path $stage $name))
        }
    }
    if ($poppler) {
        $dependency = [IO.Directory]::CreateDirectory((Join-Path $stage 'poppler')).FullName
        foreach ($member in Get-ChildItem -LiteralPath $poppler.Directory -File -Force) {
            if ($member.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
                throw "Invalid Poppler member: $($member.Name)"
            }
            [IO.File]::Copy($member.FullName, (Join-Path $dependency $member.Name))
        }
        $diagnostic = 'Test-NativeEditorPoppler.ps1'
        [IO.File]::Copy((Join-Path $PSScriptRoot $diagnostic), (Join-Path $stage $diagnostic))
        $null = & (Join-Path $stage $diagnostic) -Directory $dependency -ExpectedManifestSha256 $ExpectedPopplerManifestSha256
    }
    $null = & (Join-Path $stage 'Package-NativeEditor.ps1') -VerifyDirectory $payload -ExpectedManifestSha256 $ExpectedManifestSha256
    if ($InstitutionPolicyPath) {
        Copy-InstitutionPolicy $InstitutionPolicyPath $stage
    }
    if ($InstitutionDeclaration) {
        $audit = Join-Path $PSScriptRoot 'Test-NativeEditorInstitutionKit.ps1'
        $institutionAudit = & $audit -KitDirectory $stage -Declaration $InstitutionDeclaration `
            -ExpectedDeclarationSha256 $ExpectedInstitutionDeclarationSha256
    }
    if ($IncludeInstitutionTools) {
        # Fail closed before publishing: unknown hosts and undeclared endpoints stop the kit.
        $endpointAudit = & (Join-Path $PSScriptRoot 'Test-NativeEditorOfflineEndpoints.ps1') -KitDirectory $stage `
            -Declaration $InstitutionDeclaration -ExpectedDeclarationSha256 $ExpectedInstitutionDeclarationSha256 `
            -AcknowledgedEndpointId $AcknowledgedEndpointId -ReportPath $EndpointReportPath
    }
    [IO.Directory]::Move($stage, $output)
} finally {
    $remaining = Get-Item -LiteralPath $stageEntry.FullName -Force -ErrorAction SilentlyContinue
    if ($remaining -and $remaining.PSIsContainer -and
        !$remaining.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        foreach ($directory in @((Join-Path $stageEntry.FullName 'package'), (Join-Path $stageEntry.FullName 'poppler'), (Join-Path $stageEntry.FullName 'institution'), (Join-Path $stageEntry.FullName 'native-offline'), $stageEntry.FullName)) {
            if (![IO.Directory]::Exists($directory)) { continue }
            $entry = Get-Item -LiteralPath $directory -Force
            if ($entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { continue }
            foreach ($file in Get-ChildItem -LiteralPath $directory -File -Force) {
                if (!$file.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
                    if ($file.IsReadOnly) { $file.IsReadOnly = $false }
                    [IO.File]::Delete($file.FullName)
                }
            }
            [IO.Directory]::Delete($directory)
        }
    }
}

[pscustomobject]@{
    Directory = $output
    PackageDirectory = Join-Path $output 'package'
    Installer = Join-Path $output 'Install-NativeEditorPortable.ps1'
    InstitutionDeclarationSha256 = if ($institutionAudit) { $institutionAudit.DeclarationSha256 } else { $null }
    InstitutionPolicyPath = if ($InstitutionPolicyPath) { Join-Path $output 'institution/policy.json' } else { $null }
    InstitutionLauncher = if ($IncludeInstitutionTools) { Join-Path $output 'Start-NativeEditorInstitution.ps1' } else { $null }
    EndpointClassificationSha256 = if ($IncludeInstitutionTools) { $endpointAudit.ClassificationSha256 } else { $null }
    ManifestSha256 = $package.ManifestSha256
    PopplerManifestSha256 = if ($poppler) { $poppler.ManifestSha256 } else { $null }
    PopplerDirectory = if ($poppler) { Join-Path $output 'poppler' } else { $null }
    PopplerVerifier = if ($poppler) { Join-Path $output 'Test-NativeEditorPoppler.ps1' } else { $null }
}
