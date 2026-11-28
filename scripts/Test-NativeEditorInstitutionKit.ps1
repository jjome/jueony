#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$KitDirectory,
    [Parameter(Mandatory)][string]$Declaration,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9A-Fa-f]{64}\z')][string]$ExpectedDeclarationSha256
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The native institution kit audit requires Windows.' }

function Get-LocalAuditItem([string]$Path, [switch]$Directory) {
    $full = [IO.Path]::GetFullPath($Path, (Get-Location).ProviderPath)
    if ($full -notmatch '\A[A-Z]:\\' -or $full.Substring(2).Contains(':') -or
        [IO.DriveInfo]::new($full.Substring(0,3)).DriveType -eq [IO.DriveType]::Network) {
        throw "Expected a local audit path: $Path"
    }
    $item = Get-Item -LiteralPath $full -Force
    if ($item.PSIsContainer -ne $Directory.IsPresent) { throw "Unexpected item type: $Path" }
    for ($entry = $item; $entry; $entry = if ($entry -is [IO.FileInfo]) { $entry.Directory } else { $entry.Parent }) {
        if ($entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { throw "Reparse point in audit path: $Path" }
    }
    return $item
}

function Test-Digest($Value) {
    return $Value -is [string] -and $Value -match '\A[0-9A-Fa-f]{64}\z'
}

function Test-KitPath($Value) {
    if ($Value -isnot [string]) { return $false }
    foreach ($segment in $Value.Split('/')) {
        if ($segment -notmatch '\A[A-Za-z0-9_][A-Za-z0-9._-]*\z' -or $segment.EndsWith('.') -or
            $segment -match '\A(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\.|\z)') { return $false }
    }
    return $true
}

$root = Get-LocalAuditItem $KitDirectory -Directory
$inputFile = Get-LocalAuditItem $Declaration
$bytes = [IO.File]::ReadAllBytes($inputFile.FullName)
$digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
if ($digest -ne $ExpectedDeclarationSha256) { throw 'Institution declaration SHA-256 mismatch.' }
$contract = [Text.UTF8Encoding]::new($false,$true).GetString($bytes) | ConvertFrom-Json -AsHashtable
if ($contract -isnot [Collections.IDictionary] -or $contract.Count -ne 6 -or
    $contract['schema'] -isnot [long] -or $contract['schema'] -ne 1 -or
    $contract['manifests'] -isnot [Collections.IDictionary] -or
    $contract['assets'] -isnot [Collections.IList] -or
    $contract['notices'] -isnot [Collections.IList] -or
    $contract['runtimePaths'] -isnot [Collections.IDictionary] -or
    $contract['externalUrls'] -isnot [Collections.IList]) { throw 'Invalid institution declaration schema.' }

$manifests = $contract['manifests']
if ($manifests.Count -ne 2 -or !$manifests.Contains('poppler') -or !(Test-Digest $manifests['package']) -or
    ($null -ne $manifests['poppler'] -and !(Test-Digest $manifests['poppler']))) {
    throw 'Invalid package or Poppler manifest declaration.'
}

$package = & (Join-Path $PSScriptRoot 'Package-NativeEditor.ps1') -VerifyDirectory (Join-Path $root.FullName 'package') -ExpectedManifestSha256 $manifests['package']
$poppler = if ($manifests['poppler']) {
    & (Join-Path $PSScriptRoot 'Test-NativeEditorPoppler.ps1') -Directory (Join-Path $root.FullName 'poppler') -ExpectedManifestSha256 $manifests['poppler']
}
$verified = [Collections.Generic.Dictionary[string,IO.FileInfo]]::new([StringComparer]::Ordinal)
foreach ($part in @(@{Name='package'; Result=$package}, @{Name='poppler'; Result=$poppler})) {
    if (!$part.Result) { continue }
    foreach ($file in Get-ChildItem -LiteralPath $part.Result.Directory -File -Force) {
        $verified.Add("$($part.Name)/$($file.Name)",$file)
    }
}

$assets = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($record in $contract['assets']) {
    if ($record -isnot [Collections.IDictionary] -or $record.Count -ne 2 -or
        !(Test-KitPath $record['path']) -or $record['path'] -match '\A(package|poppler)(/|\z)' -or
        !(Test-Digest $record['sha256']) -or !$assets.TryAdd($record['path'],$record['sha256'])) {
        throw 'Invalid or duplicate institution asset record.'
    }
}

$pending = [Collections.Generic.Stack[IO.DirectoryInfo]]::new()
$pending.Push($root)
while ($pending.Count) {
    foreach ($entry in Get-ChildItem -LiteralPath $pending.Pop().FullName -Force) {
        $relative = [IO.Path]::GetRelativePath($root.FullName,$entry.FullName).Replace('\','/')
        if ($entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { throw "Reparse point in kit: $relative" }
        if ($entry.PSIsContainer) {
            if ($relative -ceq 'package' -or ($poppler -and $relative -ceq 'poppler')) { continue }
            if (!($assets.Keys | Where-Object { $_.StartsWith("$relative/",[StringComparison]::Ordinal) } | Select-Object -First 1)) {
                throw "Undeclared kit directory: $relative"
            }
            $pending.Push($entry)
        } else {
            if (!$assets.ContainsKey($relative)) { throw "Undeclared kit asset: $relative" }
            if ((Get-FileHash -LiteralPath $entry.FullName).Hash -ne $assets[$relative]) {
                throw "Institution asset SHA-256 mismatch: $relative"
            }
            $verified.Add($relative,$entry)
        }
    }
}
foreach ($path in $assets.Keys) {
    if (!$verified.ContainsKey($path)) { throw "Required institution asset is missing: $path" }
}
foreach ($path in 'Install-NativeEditorPortable.ps1','Package-NativeEditor.ps1','New-NativeEditorAssociation.ps1') {
    if (!$verified.ContainsKey($path)) { throw "Required kit script is missing: $path" }
}
if ($poppler -and !$verified.ContainsKey('Test-NativeEditorPoppler.ps1')) { throw 'Required Poppler diagnostic script is missing.' }

$notices = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($path in $contract['notices']) {
    if (!(Test-KitPath $path) -or !$verified.ContainsKey($path) -or $verified[$path].Length -eq 0 -or !$notices.Add($path)) {
        throw "Invalid, missing or duplicate third-party notice: $path"
    }
}
if (!$notices.Contains('package/THIRD_PARTY_NOTICES.md') -or
    ($poppler -and !$notices.Contains('poppler/THIRD_PARTY_NOTICES.txt'))) {
    throw 'Required third-party notice declaration is missing.'
}

$runtime = $contract['runtimePaths']
foreach ($role in $runtime.Keys) {
    $path = $runtime[$role]
    if ($role -cnotmatch '\A[a-z][a-zA-Z0-9]*\z' -or !(Test-KitPath $path) -or
        !$verified.ContainsKey($path) -or $verified[$path].Length -eq 0) { throw "Invalid or missing runtime path: $role" }
}
if ($runtime['editor'] -cne 'package/jueony-editor-native.exe' -or
    ($poppler -and $runtime['poppler'] -cne 'poppler/pdftotext.exe') -or (!$poppler -and $runtime.Contains('poppler'))) {
    throw 'Required native runtime path declaration is missing or incorrect.'
}

$urls = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$serviceUrls = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($record in $contract['externalUrls']) {
    [Uri]$uri = $null
    if ($record -isnot [Collections.IDictionary] -or $record.Count -ne 2 -or
        $record['url'] -isnot [string] -or $record['url'] -cnotmatch '\Ahttps?://[^\s\\]+\z' -or
        ![Uri]::TryCreate($record['url'],[UriKind]::Absolute,[ref]$uri) -or !$uri.Host -or $uri.UserInfo -or
        $record['kind'] -cnotin @('reference','service') -or ($record['kind'] -ceq 'service' -and $uri.Scheme -cne 'https') -or
        !$urls.Add($uri.AbsoluteUri)) { throw 'Invalid or duplicate external URL declaration.' }
    if ($record['kind'] -ceq 'service') {
        if ($uri.Fragment) { throw 'Service URL must not contain a fragment.' }
        $null = $serviceUrls.Add($record['url'])
    }
}

$policyAsset = 'institution/policy.json'
$policyPath = $null
if ($runtime.Contains('institutionPolicy') -or $assets.ContainsKey($policyAsset)) {
    if ($runtime['institutionPolicy'] -cne $policyAsset -or !$assets.ContainsKey($policyAsset)) {
        throw 'Managed policy must be declared as institution/policy.json and as the institutionPolicy runtime path.'
    }
    $item = Get-LocalAuditItem $verified[$policyAsset].FullName
    if ($item.LinkType -eq 'HardLink') { throw "Hard-linked managed policy: $policyAsset" }
    if ($item.Length -gt 64KB) { throw 'Managed policy exceeds the runtime file size limit.' }
    $policyBytes = [IO.File]::ReadAllBytes($item.FullName)
    if ([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($policyBytes)) -ne $assets[$policyAsset]) {
        throw 'Managed policy SHA-256 mismatch.'
    }
    $policy = [Text.UTF8Encoding]::new($false,$true).GetString($policyBytes) | ConvertFrom-Json -AsHashtable
    if ($policy -isnot [Collections.IDictionary] -or $policy['version'] -isnot [long] -or
        $policy['version'] -ne 1 -or $policy['rules'] -isnot [Collections.IList]) { throw 'Invalid managed policy structure.' }
    # Rust keys validated rules by exact destination and model-name strings.
    $seenRuleUploads = [Collections.Generic.HashSet[ValueTuple[string,string,string]]]::new()
    foreach ($rule in $policy['rules']) {
        if ($rule -isnot [Collections.IDictionary] -or $rule['destination'] -isnot [string] -or
            !$serviceUrls.Contains($rule['destination'])) { throw 'Managed policy destination is not a declared service URL.' }
        if ($rule['uploads'] -isnot [Collections.IList] -or $rule['uploads'].Count -eq 0) {
            throw 'Managed policy uploads must be a nonempty array.'
        }
        $seenUploads = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($upload in $rule['uploads']) {
            if ($upload -isnot [string] -or $upload -cnotin @('prompt','selected_body','reference_excerpt')) {
                throw 'Invalid managed policy upload class.'
            }
            if (!$seenUploads.Add($upload)) { throw 'Duplicate managed policy upload class in one rule.' }
            if ($rule['model'] -is [string] -and
                !$seenRuleUploads.Add([ValueTuple[string,string,string]]::new($rule['destination'], $rule['model'], $upload))) {
                throw 'Duplicate managed policy upload class across rules for one model and destination.'
            }
        }
    }
    $policyPath = $item.FullName
}

[pscustomobject]@{
    Status = 'OfflineAssetsVerified'
    DeclarationSha256 = $digest
    PackageManifestSha256 = $package.ManifestSha256
    PopplerManifestSha256 = if ($poppler) { $poppler.ManifestSha256 } else { $null }
    InstitutionAssetCount = $assets.Count
    Notices = $contract['notices']
    RuntimePaths = $runtime
    ExternalUrls = $contract['externalUrls']
    InstitutionPolicyPath = $policyPath
}
