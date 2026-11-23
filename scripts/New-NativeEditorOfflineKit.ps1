#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$verifier = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$package = & $verifier -VerifyDirectory $PackageDirectory -ExpectedManifestSha256 $ExpectedManifestSha256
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
    $null = & (Join-Path $stage 'Package-NativeEditor.ps1') -VerifyDirectory $payload -ExpectedManifestSha256 $ExpectedManifestSha256
    [IO.Directory]::Move($stage, $output)
} finally {
    $remaining = Get-Item -LiteralPath $stageEntry.FullName -Force -ErrorAction SilentlyContinue
    if ($remaining -and $remaining.PSIsContainer -and
        !$remaining.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        foreach ($directory in @((Join-Path $stageEntry.FullName 'package'), $stageEntry.FullName)) {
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
    ManifestSha256 = $package.ManifestSha256
}
