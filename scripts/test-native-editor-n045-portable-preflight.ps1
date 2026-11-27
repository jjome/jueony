#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$ArtifactDirectory,
    [Parameter(Mandatory)][string]$ScratchDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$zip = Join-Path $ArtifactDirectory 'Jueony-0.1.0-win-x64-portable-8a5090aef.zip'
$zipDigest = '02d41b1197d108016d8fc2ccd85bbac8442257c5bdda9665013b65953754f167'
$manifestDigest = '9773e3515ebc5f37d6523fa2904c1643b77120741d779ade35d496415d185df6'
if ((Get-FileHash -LiteralPath $zip).Hash -ne $zipDigest) { throw 'Portable ZIP SHA-256 mismatch.' }
if (Test-Path -LiteralPath $ScratchDirectory) { throw 'The scratch directory must be new.' }

$scratch = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$kit = Join-Path $scratch 'kit'
[IO.Compression.ZipFile]::ExtractToDirectory($zip, $kit)
if (@(Get-ChildItem -LiteralPath $kit -Recurse -File -Force).Count -ne 19 -or
    (Test-Path -LiteralPath (Join-Path $kit 'poppler'))) { throw 'Unexpected portable kit inventory.' }

$policyDirectory = (New-Item -ItemType Directory -Path (Join-Path $kit 'institution')).FullName
$policyPath = Join-Path $policyDirectory 'policy.json'
$destination = 'https://localhost:9443/v1/responses'
@{version=1; rules=@(@{provider='open_ai'; model='synthetic'; destination=$destination; uploads=@('prompt')})} |
    ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $policyPath -Encoding utf8NoBOM

$contract = @{
    schema = 1
    manifests = @{package=$manifestDigest; poppler=$null}
    assets = @(Get-ChildItem -LiteralPath $kit -File -Force | ForEach-Object {
        @{path=$_.Name; sha256=(Get-FileHash -LiteralPath $_.FullName).Hash}
    }) + @(@{path='institution/policy.json'; sha256=(Get-FileHash -LiteralPath $policyPath).Hash})
    notices = @('package/THIRD_PARTY_NOTICES.md', 'package/NATIVE-GIX-NOTICES.md')
    runtimePaths = @{editor='package/jueony-editor-native.exe'; institutionPolicy='institution/policy.json'}
    externalUrls = @()
}

function Get-InputSnapshot {
    Get-FileHash -LiteralPath $zip
    Get-ChildItem -LiteralPath $kit -Recurse -File -Force | Get-FileHash
}

$before = @(Get-InputSnapshot)
$audit = Join-Path $PSScriptRoot 'Test-NativeEditorInstitutionKit.ps1'
$cases = @(
    @{name='exact-service'; url=$destination; kind='service'; approved=$true}
    @{name='different-port'; url='https://localhost:9444/v1/responses'; kind='service'; approved=$false}
    @{name='different-path-case'; url='https://localhost:9443/v1/Responses'; kind='service'; approved=$false}
    @{name='reference-only'; url=$destination; kind='reference'; approved=$false}
)

foreach ($case in $cases) {
    $declaration = Join-Path $scratch "$($case.name).json"
    $contract.externalUrls = @(@{url=$case.url; kind=$case.kind})
    $contract | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $declaration -Encoding utf8NoBOM
    $digest = (Get-FileHash -LiteralPath $declaration).Hash
    try {
        $result = & $audit -KitDirectory $kit -Declaration $declaration -ExpectedDeclarationSha256 $digest
    } catch {
        if ($case.approved -or $_.Exception.Message -cne 'Managed policy destination is not a declared service URL.') {
            throw
        }
        Write-Output "PASS $($case.name): $($_.Exception.Message)"
        continue
    }
    if (!$case.approved -or $result.Status -cne 'OfflineAssetsVerified' -or
        $result.PackageManifestSha256 -ne $manifestDigest -or $null -ne $result.PopplerManifestSha256 -or
        $result.InstitutionPolicyPath -cne $policyPath -or $result.InstitutionAssetCount -ne 4) {
        throw "Unexpected audit result for $($case.name): $($result | ConvertTo-Json -Depth 8 -Compress)"
    }
    Write-Output "PASS $($case.name): $($result.Status)"
}

if (Compare-Object $before @(Get-InputSnapshot) -Property Path,Hash) { throw 'An audit input changed.' }
Write-Output "PASS ZIP and $($before.Count - 1) staged files retained their SHA-256 digests."
