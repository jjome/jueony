#requires -Version 7.0
param([Parameter(Mandatory)][string]$ScratchDirectory)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$baseline = Join-Path $ScratchDirectory 'baseline'
$null = & (Join-Path $PSScriptRoot 'test-package-native-editor.ps1') -ScratchDirectory $baseline
$audit = Join-Path $PSScriptRoot 'Test-NativeEditorInstitutionKit.ps1'
$declaration = Join-Path $ScratchDirectory 'institution.json'
$sha = { param($path) (Get-FileHash -LiteralPath $path).Hash.ToLowerInvariant() }
$kit = Join-Path $baseline 'kit with Poppler'
$manifest = @{
    schema = 1
    manifests = @{ package = & $sha (Join-Path $kit 'package/package.json'); poppler = & $sha (Join-Path $kit 'poppler/poppler.json') }
    assets = @()
    notices = @('package/THIRD_PARTY_NOTICES.md','poppler/THIRD_PARTY_NOTICES.txt','institution/NOTICE.txt')
    runtimePaths = @{ editor = 'package/jueony-editor-native.exe'; poppler = 'poppler/pdftotext.exe'; extra = 'institution/local.bin' }
    externalUrls = @(@{url = 'https://example.invalid/license'; kind = 'reference'})
}
$null = New-Item -Path (Join-Path $kit 'institution') -ItemType Directory
$asset = Join-Path $kit 'institution/local.bin'
'synthetic local runtime data' | Set-Content -LiteralPath $asset
'synthetic third-party notice' | Set-Content -LiteralPath (Join-Path $kit 'institution/NOTICE.txt')

function Write-Declaration {
    $manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $declaration -Encoding utf8NoBOM
    & $sha $declaration
}

function Assert-Rejected([string]$Expected, [string]$Digest = '') {
    if (!$Digest) { $Digest = Write-Declaration }
    try { $null = & $audit -KitDirectory $kit -Declaration $declaration -ExpectedDeclarationSha256 $Digest }
    catch {
        if (!$_.Exception.Message.Contains($Expected,[StringComparison]::OrdinalIgnoreCase)) { throw }
        "PASS rejected $Expected"
        return
    }
    throw "Expected rejection: $Expected"
}

$manifest.assets = @(foreach ($path in 'Install-NativeEditorPortable.ps1','New-NativeEditorAssociation.ps1','Package-NativeEditor.ps1','Test-NativeEditorPoppler.ps1','institution/NOTICE.txt','institution/local.bin') {
    @{ path = $path; sha256 = & $sha (Join-Path $kit $path) }
})
$trusted = Write-Declaration
$result = & $audit -KitDirectory $kit -Declaration $declaration -ExpectedDeclarationSha256 $trusted
if ($result.Status -cne 'OfflineAssetsVerified' -or $result.InstitutionAssetCount -ne 6 -or
    $result.PopplerManifestSha256 -cne $manifest.manifests.poppler -or $result.ExternalUrls.Count -ne 1) { throw 'Unexpected institution audit result.' }
'PASS complete Poppler kit and asset/notice/runtime/URL declarations'
Assert-Rejected 'declaration SHA-256 mismatch' ('0' * 64)

$assetBytes = [IO.File]::ReadAllBytes($asset)
'changed' | Set-Content -LiteralPath $asset
Assert-Rejected 'Institution asset SHA-256 mismatch'
[IO.File]::WriteAllBytes($asset,$assetBytes)
Remove-Item -LiteralPath $asset
Assert-Rejected 'Required institution asset is missing'
[IO.File]::WriteAllBytes($asset,$assetBytes)
$unexpected = Join-Path $kit 'undeclared.txt'
'unexpected' | Set-Content -LiteralPath $unexpected
Assert-Rejected 'Undeclared kit asset'
Remove-Item -LiteralPath $unexpected

$originalAssets = $manifest.assets
$manifest.assets += @{path='../outside.txt';sha256='0' * 64}
Assert-Rejected 'Invalid or duplicate institution asset record'
$manifest.assets = $originalAssets
$originalNotices = $manifest.notices
$manifest.notices = @('institution/NOTICE.txt')
Assert-Rejected 'Required third-party notice declaration is missing'
$manifest.notices = $originalNotices
$manifest.runtimePaths.extra = 'institution/missing.bin'
Assert-Rejected 'Invalid or missing runtime path'
$manifest.runtimePaths.extra = 'institution/local.bin'
$manifest.externalUrls = @(@{url='http://example.invalid/api';kind='service'})
Assert-Rejected 'Invalid or duplicate external URL declaration'
$null = $manifest.Remove('externalUrls')
Assert-Rejected 'Invalid institution declaration schema'
$manifest.externalUrls = @()

$tool = Join-Path $kit 'poppler/pdftotext.exe'
$toolBytes = [IO.File]::ReadAllBytes($tool)
'tampered' | Set-Content -LiteralPath $tool
Assert-Rejected 'Poppler file SHA-256 mismatch'
[IO.File]::WriteAllBytes($tool,$toolBytes)
$packageHash = $manifest.manifests.package
$manifest.manifests.package = '0' * 64
Assert-Rejected 'Package manifest SHA-256 differs'
$manifest.manifests.package = $packageHash
$manifest.manifests.poppler = $null
Assert-Rejected 'Undeclared kit directory'

$kit = Join-Path $baseline '오프라인 키트'
$manifest.assets = @($originalAssets | Where-Object { $_.path -in @('Install-NativeEditorPortable.ps1','New-NativeEditorAssociation.ps1','Package-NativeEditor.ps1') })
$manifest.notices = @('package/THIRD_PARTY_NOTICES.md')
$manifest.runtimePaths = @{ editor = 'package/jueony-editor-native.exe' }
$result = & $audit -KitDirectory $kit -Declaration $declaration -ExpectedDeclarationSha256 (Write-Declaration)
if ($result.Status -cne 'OfflineAssetsVerified' -or $null -ne $result.PopplerManifestSha256) { throw 'Unexpected default kit audit result.' }
'PASS default kit with an explicit empty URL declaration'

$extras = 'institution/NOTICE.txt','institution/font.bin','institution/ocr.bin'
$null = New-Item -Path (Join-Path $kit 'institution') -ItemType Directory
$manifest.assets += @(foreach ($path in $extras) {
    $file = Join-Path $kit $path
    "synthetic $path" | Set-Content -LiteralPath $file
    @{path = $path; sha256 = & $sha $file}
})
$manifest.notices += $extras[0]
$manifest.runtimePaths.font = $extras[1]
$manifest.runtimePaths.ocr = $extras[2]
$url = 'https://example.invalid/ocr#documentation'
$manifest.externalUrls = @(@{url=$url;kind='reference'})
$result = & $audit -KitDirectory $kit -Declaration $declaration -ExpectedDeclarationSha256 (Write-Declaration)
if ($result.Status -cne 'OfflineAssetsVerified' -or $result.InstitutionAssetCount -ne 6 -or
    $result.ExternalUrls[0].kind -cne 'reference' -or $result.ExternalUrls[0].url -cne $url) {
    throw 'Expected an approved documentation reference in the accessory kit.'
}
$manifest.externalUrls[0].kind = 'service'
Assert-Rejected 'Service URL must not contain a fragment'

Remove-Item -LiteralPath (Join-Path $kit $extras[2])
Assert-Rejected "Required institution asset is missing: $($extras[2])"
$manifest.assets = @($manifest.assets | Where-Object path -cne $extras[2])
$null = $manifest.runtimePaths.Remove('ocr')
$manifest.externalUrls[0].url = 'https://example.invalid/ocr'
$result = & $audit -KitDirectory $kit -Declaration $declaration -ExpectedDeclarationSha256 (Write-Declaration)
if ($result.Status -cne 'OfflineAssetsVerified' -or $result.InstitutionAssetCount -ne 5 -or
    $result.RuntimePaths.Contains('ocr') -or $result.RuntimePaths['font'] -cne $extras[1] -or
    $extras[0] -cnotin $result.Notices -or $result.ExternalUrls[0].kind -cne 'service') {
    throw 'Unexpected audit result for accessory kit without optional OCR.'
}
'PASS optional OCR omitted while font and notice remain verified'

# Exercise the managed-policy contract without contacting a provider.
$policyAsset = 'institution/policy.json'
$policyPath = Join-Path $kit $policyAsset
$destination = 'https://api.openai.com/v1/responses'
$rule = [ordered]@{provider='open_ai'; model='synthetic'; destination=$destination; uploads=@('prompt')}
$policy = @{version=1; rules=@($rule)}
$policyRecord = @{path=$policyAsset; sha256=''}
$manifest.assets += $policyRecord
$manifest.runtimePaths.institutionPolicy = $policyAsset
$manifest.externalUrls = @(@{url=$destination;kind='service'})
$packageFile = Join-Path $kit 'package/jueony-editor-native.exe'
$packageFileHash = & $sha $packageFile

function Write-ManagedPolicy {
    $policy | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $policyPath -Encoding utf8NoBOM
    $policyRecord.sha256 = & $sha $policyPath
}

Write-ManagedPolicy
$allowedPolicyHash = $policyRecord.sha256
$result = & $audit -KitDirectory $kit -Declaration $declaration -ExpectedDeclarationSha256 (Write-Declaration)
if ($result.Status -cne 'OfflineAssetsVerified' -or !$result.InstitutionPolicyPath -or (& $sha $result.InstitutionPolicyPath) -cne $allowedPolicyHash) {
    throw 'Expected the verified prompt-only policy to be accepted.'
}
"PASS prompt-only managed policy (SHA-256 $allowedPolicyHash)"
$rule.uploads = @()
Write-ManagedPolicy
$emptyPolicyHash = $policyRecord.sha256
if ($emptyPolicyHash -eq $allowedPolicyHash) { throw 'Policy fixtures unexpectedly share a digest.' }
Assert-Rejected 'Managed policy uploads must be a nonempty array.'
if ((& $sha $policyPath) -cne $emptyPolicyHash -or (& $sha $packageFile) -cne $packageFileHash) {
    throw 'Policy or synthetic kit payload changed during audit.'
}
"PASS empty uploads rejected with a verified digest (SHA-256 $emptyPolicyHash); synthetic payload SHA-256 $packageFileHash preserved."

$rule.uploads = @('prompt','selected_body','reference_excerpt')
Write-ManagedPolicy
$allClassesHash = $policyRecord.sha256
$result = & $audit -KitDirectory $kit -Declaration $declaration -ExpectedDeclarationSha256 (Write-Declaration)
if ($result.Status -cne 'OfflineAssetsVerified' -or !$result.InstitutionPolicyPath -or
    (& $sha $result.InstitutionPolicyPath) -cne $allClassesHash) {
    throw 'Expected all three distinct Rust upload classes to be accepted.'
}
"PASS all three distinct upload classes (SHA-256 $allClassesHash)"
$invalidUploads = @(
    @{ name='unknown'; uploads=@('prompt','attachment'); error='Invalid managed policy upload class.' }
    @{ name='case'; uploads=@('Prompt'); error='Invalid managed policy upload class.' }
    @{ name='type'; uploads=@(7); error='Invalid managed policy upload class.' }
    @{ name='duplicate'; uploads=@('prompt','prompt'); error='Duplicate managed policy upload class in one rule.' }
)
foreach ($case in $invalidUploads) {
    $rule.uploads = $case.uploads
    Write-ManagedPolicy
    $caseHash = $policyRecord.sha256
    Assert-Rejected $case.error
    if ((& $sha $policyPath) -cne $caseHash -or (& $sha $packageFile) -cne $packageFileHash) {
        throw "Policy or synthetic kit payload changed during case $($case.name)."
    }
    "PASS $($case.name) with a verified policy digest (SHA-256 $caseHash)"
}

$rule.uploads = @('prompt')
$secondRule = [ordered]@{provider='open_ai'; model='synthetic'; destination=$destination; uploads=@('reference_excerpt')}
$policy.rules = @($rule,$secondRule)
function Assert-PolicyAccepted([string]$Name) {
    Write-ManagedPolicy
    $digest = $policyRecord.sha256
    $result = & $audit -KitDirectory $kit -Declaration $declaration -ExpectedDeclarationSha256 (Write-Declaration)
    if ($result.Status -cne 'OfflineAssetsVerified' -or !$result.InstitutionPolicyPath -or
        (& $sha $result.InstitutionPolicyPath) -cne $digest) {
        throw "Expected acceptance: $Name"
    }
    "PASS ${Name} with verified policy SHA-256 $digest"
}
Assert-PolicyAccepted 'same model and destination with disjoint classes'
$secondRule.uploads = @('prompt')
$secondRule.model = 'Synthetic'
Assert-PolicyAccepted 'same destination with a case-distinct model'
$secondRule.model = 'synthetic'
Write-ManagedPolicy
$duplicateHash = $policyRecord.sha256
Assert-Rejected 'Duplicate managed policy upload class across rules for one model and destination.'
if ((& $sha $policyPath) -cne $duplicateHash -or (& $sha $packageFile) -cne $packageFileHash) {
    throw 'Policy or synthetic kit payload changed during the cross-rule audit.'
}
"PASS cross-rule collision with verified policy SHA-256 $duplicateHash; synthetic payload SHA-256 $packageFileHash preserved."
