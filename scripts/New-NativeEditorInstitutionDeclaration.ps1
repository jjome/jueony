#requires -Version 7.0
# N045: writes the institution declaration for a kit that New-NativeEditorOfflineKit.ps1 will
# build from the same inputs. The caller records the returned SHA-256 outside the kit.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$OutputPath,
    [string]$PopplerDirectory,
    [ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedPopplerManifestSha256,
    [string]$InstitutionPolicyPath,
    [switch]$IncludeInstitutionTools,
    [string[]]$ServiceUrl = @(),
    [string[]]$ReferenceUrl = @()
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The institution declaration generator requires Windows.' }
if ([bool]$PopplerDirectory -ne [bool]$ExpectedPopplerManifestSha256) {
    throw 'Specify both the Poppler directory and its trusted manifest SHA-256.'
}

function Get-Sha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

$target = [IO.Path]::GetFullPath($OutputPath, (Get-Location).ProviderPath)
if (Test-Path -LiteralPath $target) { throw 'The declaration destination already exists.' }

$package = & (Join-Path $PSScriptRoot 'Package-NativeEditor.ps1') -VerifyDirectory $PackageDirectory `
    -ExpectedManifestSha256 $ExpectedManifestSha256
$poppler = if ($PopplerDirectory) {
    & (Join-Path $PSScriptRoot 'Test-NativeEditorPoppler.ps1') -Directory $PopplerDirectory `
        -ExpectedManifestSha256 $ExpectedPopplerManifestSha256
}

# Kit root scripts are byte copies of the scripts beside this file.
$scripts = [Collections.Generic.List[string]]::new()
foreach ($name in 'Install-NativeEditorPortable.ps1', 'New-NativeEditorAssociation.ps1', 'Package-NativeEditor.ps1') {
    $scripts.Add($name)
}
if ($poppler) { $scripts.Add('Test-NativeEditorPoppler.ps1') }
if ($IncludeInstitutionTools) {
    $tools = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'native-offline/institution-tools.json') -Raw |
        ConvertFrom-Json -AsHashtable
    if ($tools['schema'] -ne 1 -or $tools['files'] -isnot [Collections.IList]) { throw 'Invalid institution tool list.' }
    foreach ($name in $tools['files']) {
        if ($name -isnot [string] -or $name -cnotmatch '\A[A-Za-z0-9][A-Za-z0-9._/-]*\z' -or $name.Contains('..')) {
            throw 'Invalid institution tool path.'
        }
        $scripts.Add($name)
    }
}
$assets = [Collections.Generic.List[Collections.IDictionary]]::new()
foreach ($name in ($scripts | Sort-Object -Unique)) {
    $assets.Add([ordered]@{ path = $name; sha256 = Get-Sha256 (Join-Path $PSScriptRoot $name) })
}
$runtime = [ordered]@{ editor = 'package/jueony-editor-native.exe' }
if (Test-Path -LiteralPath (Join-Path $package.Directory 'jueony-doc.exe')) { $runtime.documentCli = 'package/jueony-doc.exe' }
if (Test-Path -LiteralPath (Join-Path $package.Directory 'jueony-workspace.exe')) { $runtime.workspaceCli = 'package/jueony-workspace.exe' }
if ($poppler) { $runtime.poppler = 'poppler/pdftotext.exe' }
if ($InstitutionPolicyPath) {
    $policy = Get-Item -LiteralPath ([IO.Path]::GetFullPath($InstitutionPolicyPath, (Get-Location).ProviderPath)) -Force
    if ($policy.PSIsContainer -or $policy.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or
        $policy.Length -lt 1 -or $policy.Length -gt 64KB) { throw 'The institution policy must be a bounded regular file.' }
    $assets.Add([ordered]@{ path = 'institution/policy.json'; sha256 = Get-Sha256 $policy.FullName })
    $runtime.institutionPolicy = 'institution/policy.json'
}

$notices = [Collections.Generic.List[string]]::new()
$notices.Add('package/THIRD_PARTY_NOTICES.md')
foreach ($name in 'NATIVE-CRATE-NOTICES.md', 'NATIVE-GIX-NOTICES.md', 'rhwp-THIRD_PARTY_LICENSES.md') {
    if (Test-Path -LiteralPath (Join-Path $package.Directory $name)) { $notices.Add("package/$name") }
}
if ($poppler) { $notices.Add('poppler/THIRD_PARTY_NOTICES.txt') }

$urls = [Collections.Generic.List[Collections.IDictionary]]::new()
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($entry in @($ServiceUrl | ForEach-Object { @{ url = $_; kind = 'service' } }) +
                   @($ReferenceUrl | ForEach-Object { @{ url = $_; kind = 'reference' } })) {
    if (!$seen.Add($entry.url)) { throw "Duplicate external URL: $($entry.url)" }
    $urls.Add([ordered]@{ url = $entry.url; kind = $entry.kind })
}

$contract = [ordered]@{
    schema = 1
    manifests = [ordered]@{
        package = $package.ManifestSha256
        poppler = if ($poppler) { $poppler.ManifestSha256 } else { $null }
    }
    assets = @($assets)
    notices = @($notices)
    runtimePaths = $runtime
    externalUrls = @($urls)
}
$stream = [IO.File]::Open($target, [IO.FileMode]::CreateNew)
try {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes(($contract | ConvertTo-Json -Depth 6))
    $stream.Write($bytes, 0, $bytes.Length)
} finally { $stream.Dispose() }

[pscustomobject]@{
    Path = $target
    Sha256 = Get-Sha256 $target
    AssetCount = $assets.Count
    Notices = @($notices)
    RuntimePaths = $runtime
    ExternalUrlCount = $urls.Count
}
