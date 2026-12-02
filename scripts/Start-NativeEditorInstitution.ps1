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
    [switch]$CheckOnly,
    [string]$CreateShortcutAt,
    [ValidatePattern('\A[a-z0-9-]+(?:,[a-z0-9-]+)*\z')][string]$ShortcutEndpointIds
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The institution launcher requires Windows.' }
if ($ShortcutEndpointIds) {
    if ($AcknowledgedEndpointId.Count) { throw 'Provide only one list of acknowledged endpoint IDs.' }
    $AcknowledgedEndpointId = $ShortcutEndpointIds.Split(',')
}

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
if ($CheckOnly -or $CreateShortcutAt) { $options.CheckOnly = $true } else { $options.LaunchEditor = $true }
$result = & (Join-Path $kit 'Install-NativeEditorPortable.ps1') @options

if ($CreateShortcutAt) {
    if ($CheckOnly) { throw 'Use -CheckOnly to verify or -CreateShortcutAt to write the verified shortcut.' }
    $output = [IO.Path]::GetFullPath($CreateShortcutAt, (Get-Location).ProviderPath)
    if ($output -notmatch '\A[A-Z]:\\' -or $output.Substring(2).Contains(':') -or
        [IO.DriveInfo]::new($output.Substring(0,3)).DriveType -eq [IO.DriveType]::Network -or
        [IO.Path]::GetExtension($output) -ine '.lnk' -or (Test-Path -LiteralPath $output)) {
        throw 'Choose a new .lnk file on a local drive.'
    }
    $parent = Get-Item -LiteralPath ([IO.Path]::GetDirectoryName($output)) -Force
    if (!$parent.PSIsContainer) { throw 'Choose an existing shortcut directory.' }
    for ($part = $parent; $part; $part = $part.Parent) {
        if ($part.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or
            $part.FullName -ieq $kit -or $part.FullName -ieq $result.PlannedDirectory) {
            throw 'Choose a shortcut directory outside the verified kit and installation, without reparse points.'
        }
    }
    $runtime = (Get-Item -LiteralPath (Join-Path $PSHOME 'pwsh.exe')).FullName
    $launcher = (Get-Item -LiteralPath (Join-Path $kit 'Start-NativeEditorInstitution.ps1')).FullName
    $declarationPath = (Get-Item -LiteralPath $Declaration).FullName
    # Windows filenames cannot contain a quotation mark. Double any final backslashes inside quotes (e.g. a drive root).
    $installArgument = $result.InstallRoot -replace '(\\+)\z', '$1$1'
    $arguments = '-NoProfile -NonInteractive -File "{0}" -Declaration "{1}" -ExpectedDeclarationSha256 {2} -InstallRoot "{3}"' -f
        $launcher, $declarationPath, $audit.DeclarationSha256, $installArgument
    if ($AcknowledgedEndpointId.Count) { $arguments += ' -ShortcutEndpointIds ' + ($AcknowledgedEndpointId -join ',') }
    $stage = Join-Path $parent.FullName ('.jueony-' + [guid]::NewGuid().ToString('N') + '.lnk')
    try {
        $shell = New-Object -ComObject WScript.Shell
        $link = $shell.CreateShortcut($stage)
        $link.TargetPath = $runtime
        $link.Arguments = $arguments
        $link.WorkingDirectory = $kit
        $link.Save()
        $saved = $shell.CreateShortcut($stage)
        if ($saved.TargetPath -ine $runtime -or $saved.Arguments -cne $arguments -or $saved.WorkingDirectory -ine $kit) {
            throw 'The saved shortcut changed the audited launcher arguments or paths.'
        }
        [IO.File]::Move($stage, $output)
    } finally {
        if ([IO.File]::Exists($stage)) { [IO.File]::Delete($stage) }
    }
    return [pscustomobject]@{Status='InstitutionShortcutCreated';Path=$output;TargetPath=$runtime;Arguments=$arguments}
}

[pscustomobject]@{
    Status = if ($CheckOnly) { 'InstitutionStartVerified' } else { 'InstitutionEditorStarted' }
    DeclarationSha256 = $audit.DeclarationSha256
    PackageManifestSha256 = $audit.PackageManifestSha256
    PolicySha256 = $audit.Policy.sha256
    PolicyDeniesAll = $audit.Policy.deniesAll
    AllowedDestinations = @($audit.Policy.rules | ForEach-Object { $_.destination } | Sort-Object -Unique)
    Install = $result
}
