#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$InstallRoot,
    [switch]$CheckOnly,
    [switch]$LaunchEditor,
    [switch]$ReuseVerifiedInstall,
    [string]$InstitutionPolicyPath,
    [ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedInstitutionPolicySha256,
    [ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedPopplerManifestSha256
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'Native portable installation requires Windows and PowerShell 7.' }
if ($CheckOnly -and $LaunchEditor) { throw '-CheckOnly cannot launch the editor.' }

function Get-LocalDirectory([string]$Path) {
    $location = Get-Location
    if ($location.Provider.Name -ne 'FileSystem') { throw 'Use a Windows filesystem location.' }
    $full = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($Path, $location.ProviderPath))
    if ($full -notmatch '\A[A-Z]:\\' -or $full.Substring(2).Contains(':') -or
        [IO.DriveInfo]::new($full.Substring(0, 3)).DriveType -eq [IO.DriveType]::Network) {
        throw 'Choose an existing directory on a local Windows drive.'
    }
    $current = [IO.Path]::GetPathRoot($full)
    $entry = Get-Item -LiteralPath $current -Force
    foreach ($part in $full.Substring($current.Length).Split('\', [StringSplitOptions]::RemoveEmptyEntries)) {
        $current = Join-Path $current $part
        $entry = Get-Item -LiteralPath $current -Force
        if (!$entry.PSIsContainer -or $entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw 'Input and installation directories must have no reparse points.'
        }
    }
    return $entry
}

function Get-VerifiedPayload([string]$Directory, [string]$TrustedDigest) {
    $item = Get-Item -LiteralPath (Join-Path $Directory 'package.json') -Force
    if ($item.PSIsContainer -or $item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or $item.Length -gt 1MB) {
        throw 'The verified source manifest is no longer a bounded regular file.'
    }
    $bytes = [IO.File]::ReadAllBytes($item.FullName)
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try { $digest = [BitConverter]::ToString($algorithm.ComputeHash($bytes)).Replace('-', '').ToLowerInvariant() }
    finally { $algorithm.Dispose() }
    if ($digest -cne $TrustedDigest.ToLowerInvariant()) { throw 'The verified source manifest changed before copying.' }
    $manifest = [Text.UTF8Encoding]::new($false, $true).GetString($bytes).TrimStart([char]0xfeff) |
        ConvertFrom-Json -AsHashtable -Depth 12
    return @('package.json') + @($manifest['files'] | ForEach-Object { $_['path'] })
}

function Get-VerifiedInstitutionPolicy([string]$Path, [string]$TrustedDigest) {
    if (![IO.Path]::IsPathFullyQualified($Path)) { throw 'Provide an absolute local institution policy path.' }
    $parent = Get-LocalDirectory ([IO.Path]::GetDirectoryName($Path))
    $entry = Get-Item -LiteralPath (Join-Path $parent.FullName ([IO.Path]::GetFileName($Path))) -Force
    if ($entry.PSIsContainer -or $entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or
        $entry.Name.Contains(':')) {
        throw 'The institution policy must be a regular local file.'
    }
    $stream = [IO.File]::Open($entry.FullName, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        if ($stream.Length -gt 64KB -or $stream.Length -eq 0) { throw 'Invalid institution policy file size.' }
        $digest = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash
        if ($digest -ine $TrustedDigest) { throw 'Institution policy SHA-256 differs from the expected digest.' }
        return [pscustomobject]@{ Path = $entry.FullName; Sha256 = $digest.ToLowerInvariant() }
    } finally {
        $stream.Dispose()
    }
}

if ([bool]$InstitutionPolicyPath -ne [bool]$ExpectedInstitutionPolicySha256) {
    throw 'Specify both the institution policy path and its trusted SHA-256.'
}
$institutionPolicy = if ($InstitutionPolicyPath) {
    Get-VerifiedInstitutionPolicy $InstitutionPolicyPath $ExpectedInstitutionPolicySha256
}

$pdfTextTool = if ($ExpectedPopplerManifestSha256) {
    $poppler = & (Join-Path $PSScriptRoot 'Test-NativeEditorPoppler.ps1') -Directory (Join-Path $PSScriptRoot 'poppler') `
        -ExpectedManifestSha256 $ExpectedPopplerManifestSha256
    $poppler.PdfTextTool
}

$verify = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$package = & $verify -VerifyDirectory $PackageDirectory -ExpectedManifestSha256 $ExpectedManifestSha256
$root = Get-LocalDirectory $InstallRoot
if ($root.FullName.Equals($package.Directory, [StringComparison]::OrdinalIgnoreCase) -or
    $root.FullName.StartsWith($package.Directory + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose an installation root outside the input package.'
}
$destination = Join-Path $root.FullName ('Jueony-{0}-win-x64' -f $package.Version)
$destinationExists = Test-Path -LiteralPath $destination
if ($destinationExists -and !$ReuseVerifiedInstall) { throw "Installation destination already exists: $destination" }
$null = Get-LocalDirectory $package.Directory
$names = @(Get-VerifiedPayload $package.Directory $package.ManifestSha256)
$existingInstall = if ($destinationExists) {
    $null = Get-LocalDirectory $destination
    & $verify -VerifyDirectory $destination -ExpectedManifestSha256 $package.ManifestSha256
}

function Start-InstalledEditorProcess([Diagnostics.ProcessStartInfo]$StartInfo, $Policy, [string]$PdfTextTool) {
    $StartInfo.UseShellExecute = $false
    if ($Policy) {
        $StartInfo.Environment['JUEONY_INSTITUTION_POLICY'] = $Policy.Path
        $StartInfo.Environment['JUEONY_INSTITUTION_POLICY_SHA256'] = $Policy.Sha256
    }
    if ($PdfTextTool) { $StartInfo.Environment['JUEONY_PDFTOTEXT'] = $PdfTextTool }
    return [Diagnostics.Process]::Start($StartInfo)
}

function New-InstallResult($Verified, [bool]$Reused) {
    $editor = Join-Path $destination 'jueony-editor-native.exe'
    $editorPid = if ($LaunchEditor) {
        $start = [Diagnostics.ProcessStartInfo]::new($editor)
        $start.WorkingDirectory = $destination
        $process = Start-InstalledEditorProcess $start $institutionPolicy $pdfTextTool
        try { $process.Id } finally { $process.Dispose() }
    }
    [pscustomobject]@{
        Directory = $destination
        Version = $Verified.Version
        Target = $Verified.Target
        ManifestSha256 = $Verified.ManifestSha256
        EditorExecutable = $editor
        EditorProcessId = $editorPid
        CommandLineExecutable = if ($names -ccontains 'jueony-doc.exe') { Join-Path $destination 'jueony-doc.exe' } else { $null }
        WorkspaceCommandLineExecutable = if ($names -ccontains 'jueony-workspace.exe') { Join-Path $destination 'jueony-workspace.exe' } else { $null }
        Reused = $Reused
        PdfTextTool = $pdfTextTool
        InstitutionPolicy = $institutionPolicy
    }
}

if ($CheckOnly) {
    [pscustomobject]@{
        Status = if ($existingInstall) { 'ExistingInstallVerified' } else { 'PreflightPassed' }
        PackageDirectory = $package.Directory
        InstallRoot = $root.FullName
        PlannedDirectory = $destination
        PdfTextTool = $pdfTextTool
        InstitutionPolicy = $institutionPolicy
        Version = $package.Version
        Target = $package.Target
        ManifestSha256 = $package.ManifestSha256
    }
    return
}

if ($existingInstall) {
    New-InstallResult $existingInstall $true
    return
}

$stage = Join-Path $root.FullName ('.jueony-install-' + [guid]::NewGuid().ToString('N'))
$stageEntry = New-Item -Path $stage -ItemType Directory
try {
    foreach ($name in $names) {
        $member = Get-Item -LiteralPath (Join-Path $package.Directory $name) -Force
        if ($member.PSIsContainer -or $member.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw "The verified input is no longer a regular file: $name"
        }
        [IO.File]::Copy($member.FullName, (Join-Path $stageEntry.FullName $name))
    }
    $installed = & $verify -VerifyDirectory $stageEntry.FullName -ExpectedManifestSha256 $package.ManifestSha256
    [IO.Directory]::Move($stageEntry.FullName, $destination)
} finally {
    if (Test-Path -LiteralPath $stage) {
        $remaining = Get-Item -LiteralPath $stage -Force
        if ($remaining.PSIsContainer -and !$remaining.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -and
            $remaining.FullName.Equals($stage, [StringComparison]::OrdinalIgnoreCase) -and
            $remaining.Parent.FullName.Equals($root.FullName, [StringComparison]::OrdinalIgnoreCase)) {
            foreach ($name in $names) {
                $path = Join-Path $remaining.FullName $name
                if (Test-Path -LiteralPath $path) {
                    $entry = Get-Item -LiteralPath $path -Force
                    if (!$entry.PSIsContainer -and !$entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
                        if ($entry.IsReadOnly) { $entry.IsReadOnly = $false }
                        [IO.File]::Delete($entry.FullName)
                    }
                }
            }
            [IO.Directory]::Delete($remaining.FullName)
        }
    }
}

New-InstallResult $installed $false
