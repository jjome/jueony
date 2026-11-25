#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$ScratchDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$verify = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$install = Join-Path $PSScriptRoot 'Install-NativeEditorPortable.ps1'
$package = & $verify -VerifyDirectory $PackageDirectory -ExpectedManifestSha256 $ExpectedManifestSha256
$root = [IO.Path]::GetFullPath($ScratchDirectory, (Get-Location).ProviderPath)
if (Test-Path -LiteralPath $root) { throw 'Choose a fresh scratch directory.' }
if ($root.StartsWith($package.Directory + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose a scratch directory outside the source package.'
}
$null = [IO.Directory]::CreateDirectory($root)
$occupied = Join-Path $root "Jueony-$($package.Version)-win-x64"
$nested = Join-Path $occupied 'legacy-data'
$null = [IO.Directory]::CreateDirectory($nested)
$record = Join-Path $nested 'synthetic.bin'
$notice = Join-Path $occupied 'THIRD_PARTY_NOTICES.md'
[IO.File]::WriteAllBytes($record, [byte[]]@(0, 13, 10, 255))
[IO.File]::WriteAllText($notice, 'Existing notice in a partial version directory.')
$before = @(Get-FileHash -LiteralPath $record,$notice)

$failure = $null
try { $null = & $install -PackageDirectory $package.Directory -ExpectedManifestSha256 $ExpectedManifestSha256 -InstallRoot $root }
catch { $failure = $_.Exception.Message }
if ($failure -cne "Installation destination already exists: $occupied") {
    throw "Unexpected rejection: $failure"
}
$recovered = Join-Path $root 'preserved-partial-version'
[IO.Directory]::Move($occupied, $recovered)
$installed = & $install -PackageDirectory $package.Directory -ExpectedManifestSha256 $ExpectedManifestSha256 -InstallRoot $root
$null = & $verify -VerifyDirectory $installed.Directory -ExpectedManifestSha256 $ExpectedManifestSha256
$after = @(Get-FileHash -LiteralPath (Join-Path $recovered 'legacy-data/synthetic.bin'),(Join-Path $recovered 'THIRD_PARTY_NOTICES.md'))
if ( (Compare-Object $before.Hash $after.Hash -SyncWindow 0) -or
    @(Get-ChildItem -LiteralPath $recovered -Recurse -Force -File).Count -ne 2 -or
    @(Get-ChildItem -LiteralPath $root -Force).Count -ne 2) {
    throw 'Collision or retry changed preserved data or left staging content.'
}
[pscustomobject]@{ Result = 'PASS'; Rejection = $failure; Installed = $installed.Directory; Preserved = $recovered; ManifestSha256 = $installed.ManifestSha256 }
