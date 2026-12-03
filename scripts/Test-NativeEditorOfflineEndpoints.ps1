#requires -Version 7.0
# N045: classifies every network name embedded in an institution kit and fails closed on
# unknown hosts, undeclared product endpoints and policy rules the product decoder would reject.
# Static only: no kit executable is started and nothing is written unless -ReportPath is given.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$KitDirectory,
    [Parameter(Mandatory)][string]$Declaration,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9A-Fa-f]{64}\z')][string]$ExpectedDeclarationSha256,
    [string]$ClassificationPath,
    [string[]]$AcknowledgedEndpointId = @(),
    [string]$ReportPath,
    [switch]$InventoryOnly
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The native offline endpoint audit requires Windows.' }

function Get-BytesSha256([byte[]]$Bytes) {
    return [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes)).ToLowerInvariant()
}

# Region names describe file storage only. They do not change host classification or verify a signature.
function Get-PeEvidenceRanges([byte[]]$Bytes) {
    $length = $Bytes.LongLength
    if ($length -lt 64 -or [BitConverter]::ToUInt16($Bytes,0) -ne 0x5a4d) { return }
    $pe = [long][BitConverter]::ToUInt32($Bytes,60)
    if ($pe -lt 64 -or $pe + 24 -gt $length -or [BitConverter]::ToUInt32($Bytes,$pe) -ne 0x4550) { return }
    $count = [BitConverter]::ToUInt16($Bytes,$pe + 6)
    $optional = $pe + 24
    $optionalSize = [BitConverter]::ToUInt16($Bytes,$pe + 20)
    $sections = $optional + $optionalSize
    if ($count -lt 1 -or $count -gt 96 -or $optionalSize -lt 2 -or $sections + 40 * $count -gt $length) { return }
    $directory = switch ([BitConverter]::ToUInt16($Bytes,$optional)) { 0x10b { 96 }; 0x20b { 112 }; default { return } }
    if ($optionalSize -lt $directory) { return }
    $headers = [long][BitConverter]::ToUInt32($Bytes,$optional + 60)
    $entries = [long][BitConverter]::ToUInt32($Bytes,$optional + $directory - 4)
    if ($headers -lt $sections + 40 * $count -or $headers -gt $length -or $directory + 8 * $entries -gt $optionalSize) { return }

    $ranges = [Collections.Generic.List[object]]::new()
    for ($i=0; $i -lt $count; $i++) {
        $section = $sections + 40 * $i
        $size = [long][BitConverter]::ToUInt32($Bytes,$section + 16)
        if (!$size) { continue }
        $start = [long][BitConverter]::ToUInt32($Bytes,$section + 20)
        if ($start -lt $headers -or $start + $size -gt $length) { return }
        $resource = [Text.Encoding]::ASCII.GetString($Bytes,$section,8) -ceq ".rsrc`0`0`0"
        $ranges.Add(@{ start=$start; end=$start + $size; resource=$resource })
    }
    if ($entries -gt 4) {
        # Unlike the section directories, the security directory starts at a raw file offset.
        $security = $optional + $directory + 32
        $start = [long][BitConverter]::ToUInt32($Bytes,$security)
        $size = [long][BitConverter]::ToUInt32($Bytes,$security + 4)
        if ($size -or $start) {
            if ($size -lt 8 -or $start -lt $headers -or $start % 8 -or $size % 8 -or $start + $size -gt $length) { return }
            $ranges.Add(@{ start=$start; end=$start + $size; resource=$false; certificate=$true })
        }
    }
    $end = $headers
    $usable = [Collections.Generic.List[object]]::new()
    foreach ($range in ($ranges | Sort-Object { $_.start })) {
        if ($range.start -lt $end) { return }
        $end = $range.end
        if ($range.resource) { $usable.Add(@{ start=$range.start; end=$end; name='.rsrc' }) }
        if (!$range.ContainsKey('certificate')) { continue }
        $entryCount = 0
        for ($entry=$range.start; $entry -lt $end;) {
            if (++$entryCount -gt 128) { return }
            if ($end - $entry -lt 8) { return }
            $bytesInEntry = [long][BitConverter]::ToUInt32($Bytes,$entry)
            if ($bytesInEntry -lt 8 -or $entry + $bytesInEntry -gt $end) { return }
            $next = $entry + $bytesInEntry + (8 - $bytesInEntry % 8) % 8
            if ($next -gt $end) { return }
            if ([BitConverter]::ToUInt16($Bytes,$entry + 4) -eq 0x200 -and [BitConverter]::ToUInt16($Bytes,$entry + 6) -eq 2) {
                $usable.Add(@{ start=$entry + 8; end=$entry + $bytesInEntry; name='certificate-table' })
            }
            $entry = $next
        }
    }
    return $usable
}

function Split-KnownHosts([string]$Candidate, [string[]]$Known) {
    # Returns the known hosts whose concatenation is exactly the candidate, or $null.
    if ($Candidate.Length -eq 0) { return ,@() }
    foreach ($name in $Known) {
        if ($Candidate.StartsWith($name, [StringComparison]::Ordinal)) {
            $rest = Split-KnownHosts $Candidate.Substring($name.Length) $Known
            if ($null -ne $rest) { return ,(@($name) + @($rest)) }
        }
    }
    return $null
}

function Get-OccurrenceCount([string]$Text, [string]$Needle) {
    $count = 0
    $index = 0
    while (($index = $Text.IndexOf($Needle, $index, [StringComparison]::OrdinalIgnoreCase)) -ge 0) {
        $count++
        $index += $Needle.Length
    }
    return $count
}

# 1. Integrity and declaration shape come from the existing kit audit.
$kitAudit = & (Join-Path $PSScriptRoot 'Test-NativeEditorInstitutionKit.ps1') -KitDirectory $KitDirectory `
    -Declaration $Declaration -ExpectedDeclarationSha256 $ExpectedDeclarationSha256
if ($kitAudit.Status -cne 'OfflineAssetsVerified') { throw 'The institution kit audit did not verify the offline assets.' }
$root = (Get-Item -LiteralPath ([IO.Path]::GetFullPath($KitDirectory, (Get-Location).ProviderPath)) -Force).FullName

# 2. Classification data.
if (!$ClassificationPath) {
    $ClassificationPath = Join-Path $PSScriptRoot 'native-offline/endpoint-classification.json'
}
$classificationItem = Get-Item -LiteralPath $ClassificationPath -Force
if ($classificationItem.PSIsContainer -or $classificationItem.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or
    $classificationItem.Length -gt 1MB) { throw 'The endpoint classification must be a bounded regular file.' }
$classificationBytes = [IO.File]::ReadAllBytes($classificationItem.FullName)
$classificationSha = Get-BytesSha256 $classificationBytes
$classification = [Text.UTF8Encoding]::new($false, $true).GetString($classificationBytes) | ConvertFrom-Json -AsHashtable -Depth 8
if ($classification -isnot [Collections.IDictionary] -or $classification['schema'] -isnot [long] -or
    $classification['schema'] -ne 1 -or $classification['serviceEndpoints'] -isnot [Collections.IList] -or
    $classification['referenceHosts'] -isnot [Collections.IList] -or
    $classification['loopbackHosts'] -isnot [Collections.IList] -or
    $classification['acknowledgedRunOnLiterals'] -isnot [Collections.IList]) {
    throw 'Invalid endpoint classification schema.'
}
$hostShape = '\A(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,24}\z'
$endpoints = [Collections.Generic.List[Collections.IDictionary]]::new()
$endpointIds = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$serviceHosts = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($endpoint in $classification['serviceEndpoints']) {
    if ($endpoint -isnot [Collections.IDictionary] -or $endpoint['id'] -isnot [string] -or
        $endpoint['id'] -cnotmatch '\A[a-z0-9][a-z0-9-]*\z' -or !$endpointIds.Add($endpoint['id']) -or
        $endpoint['host'] -isnot [string] -or $endpoint['host'] -cnotmatch $hostShape -or
        $endpoint['governance'] -cnotin @('institution-policy', 'registration-gated') -or
        $endpoint['pathPatterns'] -isnot [Collections.IList] -or !$endpoint['pathPatterns'].Count) {
        throw 'Invalid service endpoint classification record.'
    }
    if ($endpoint['governance'] -ceq 'institution-policy' -and
        ($endpoint['policyProvider'] -isnot [string] -or $endpoint['modelPattern'] -isnot [string] -or
         $endpoint['pathTemplate'] -isnot [string])) {
        throw "Policy-governed endpoint lacks its provider, model pattern or path template: $($endpoint['id'])"
    }
    $endpoints.Add($endpoint)
    $null = $serviceHosts.Add($endpoint['host'])
}
$loopbackHosts = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($name in $classification['loopbackHosts']) {
    if ($name -isnot [string] -or !$loopbackHosts.Add($name)) { throw 'Invalid loopback host classification.' }
}
$referenceHosts = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
foreach ($record in $classification['referenceHosts']) {
    if ($record -isnot [Collections.IDictionary] -or $record['host'] -isnot [string] -or
        $record['host'] -cnotmatch $hostShape -or $record['basis'] -isnot [string] -or !$record['basis'] -or
        $serviceHosts.Contains($record['host']) -or !$referenceHosts.TryAdd($record['host'], $record['basis'])) {
        throw 'Invalid, duplicate or service-overlapping reference host classification.'
    }
}
$runOn = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
foreach ($record in $classification['acknowledgedRunOnLiterals']) {
    if ($record -isnot [Collections.IDictionary] -or $record['literal'] -isnot [string] -or
        $record['treatAs'] -isnot [string] -or $record['basis'] -isnot [string] -or !$record['basis'] -or
        !($serviceHosts.Contains($record['treatAs']) -or $referenceHosts.ContainsKey($record['treatAs']) -or
          $loopbackHosts.Contains($record['treatAs'])) -or !$runOn.TryAdd($record['literal'], $record['treatAs'])) {
        throw 'Invalid acknowledged run-on literal.'
    }
}
foreach ($id in $AcknowledgedEndpointId) {
    if (!$endpointIds.Contains($id)) { throw "Unknown acknowledged endpoint id: $id" }
}
$knownHosts = @(@($serviceHosts) + @($referenceHosts.Keys) + @($loopbackHosts) | Sort-Object { $_.Length } -Descending)

function Resolve-HostClass([string]$Candidate) {
    $name = $Candidate.ToLowerInvariant()
    if ($serviceHosts.Contains($name)) { return @{ class = 'service'; hosts = @($name) } }
    if ($loopbackHosts.Contains($name)) { return @{ class = 'loopback'; hosts = @($name) } }
    if ($referenceHosts.ContainsKey($name)) { return @{ class = 'reference'; hosts = @($name) } }
    if ($runOn.ContainsKey($name)) { return Resolve-HostClass $runOn[$name] }
    $parts = Split-KnownHosts $name $knownHosts
    if ($null -ne $parts -and $parts.Count -gt 1) { return @{ class = 'run-on-known'; hosts = @($parts) } }
    $prefix = $knownHosts | Where-Object { $name.StartsWith($_, [StringComparison]::Ordinal) } | Select-Object -First 1
    if ($name -cmatch $hostShape -or $name -cmatch '\A[0-9]{1,3}(?:\.[0-9]{1,3}){3}\z' -or $prefix) {
        return @{ class = 'unknown'; hosts = @($name); hint = $prefix }
    }
    return @{ class = 'fragment'; hosts = @() }
}

# 3. Inventory every kit file.
$urlPattern = [regex]::new(
    '(?i:https?)://(?<host>\[[0-9A-Fa-f:]+\]|[A-Za-z0-9](?:[A-Za-z0-9.-]*[A-Za-z0-9])?)(?<port>:[0-9]{1,5})?(?<rest>[/?#][\x21-\x7E]{0,96})?',
    [Text.RegularExpressions.RegexOptions]::CultureInvariant)
$encodedPattern = [regex]::new(
    '(?i:https?%3A%2F%2F)(?<host>[A-Za-z0-9](?:[A-Za-z0-9.-]*[A-Za-z0-9])?)',
    [Text.RegularExpressions.RegexOptions]::CultureInvariant)
$latin1 = [Text.Encoding]::GetEncoding(28591)
$hosts = [Collections.Generic.Dictionary[string,Collections.IDictionary]]::new([StringComparer]::Ordinal)
$fragments = [Collections.Generic.List[string]]::new()
$fragmentCount = 0
$payloadServiceHosts = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$scannedFiles = 0
$scannedBytes = 0L
$unknownEvidence = [Collections.Generic.List[Collections.IDictionary]]::new()
$skippedClassificationCopies = [Collections.Generic.List[string]]::new()

function Add-HostObservation([string]$Name, [string]$Class, [string]$Relative, [string]$Kind, [string]$Sample, [string]$Hint) {
    if (!$hosts.ContainsKey($Name)) {
        $hosts[$Name] = [ordered]@{
            host = $Name; class = $Class; hint = $Hint; urlLiteralCount = 0; bareCount = 0
            files = [Collections.Generic.SortedSet[string]]::new([StringComparer]::Ordinal)
            samples = [Collections.Generic.List[string]]::new()
        }
    }
    $entry = $hosts[$Name]
    if ($Kind -ceq 'bare') { $entry.bareCount++ } else { $entry.urlLiteralCount++ }
    $null = $entry.files.Add($Relative)
    if ($Sample -and $entry.samples.Count -lt 4 -and !$entry.samples.Contains($Sample)) { $entry.samples.Add($Sample) }
}

foreach ($file in Get-ChildItem -LiteralPath $root -Recurse -File -Force | Sort-Object FullName) {
    if ($file.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { throw "Reparse point in kit: $($file.FullName)" }
    if ($file.Length -gt 512MB) { throw "Kit file exceeds the endpoint scan limit: $($file.FullName)" }
    $relative = [IO.Path]::GetRelativePath($root, $file.FullName).Replace('\', '/')
    $bytes = [IO.File]::ReadAllBytes($file.FullName)
    $fileSha = Get-BytesSha256 $bytes
    if ($fileSha -ceq $classificationSha) {
        # The rule data names every host by design and is identified by its exact bytes.
        $skippedClassificationCopies.Add($relative)
        continue
    }
    $scannedFiles++
    $scannedBytes += $bytes.LongLength
    $isPayload = $relative.StartsWith('package/', [StringComparison]::Ordinal) -or
        $relative.StartsWith('poppler/', [StringComparison]::Ordinal)
    $views = [Collections.Generic.List[string]]::new()
    $views.Add($latin1.GetString($bytes))
    if ($bytes.Length -ge 4) {
        $even = $bytes.Length - ($bytes.Length % 2)
        $views.Add([Text.Encoding]::Unicode.GetString($bytes, 0, $even))
        $odd = ($bytes.Length - 1) - (($bytes.Length - 1) % 2)
        $views.Add([Text.Encoding]::Unicode.GetString($bytes, 1, $odd))
    }
    $unknownInFile = [ordered]@{}
    $peRanges = $null
    for ($viewIndex = 0; $viewIndex -lt $views.Count; $viewIndex++) {
        $view = $views[$viewIndex]
        foreach ($pattern in $urlPattern, $encodedPattern) {
            foreach ($match in $pattern.Matches($view)) {
                $candidate = $match.Groups['host'].Value
                $resolved = Resolve-HostClass $candidate
                if ($resolved.class -ceq 'unknown' -and ($ReportPath -or $InventoryOnly)) {
                    $hostName = $resolved.hosts[0]
                    if (!$unknownInFile.Contains($hostName)) {
                        $row = [ordered]@{ file=$relative; sha256=$fileSha; host=$hostName; count=0
                            locations=[Collections.Generic.List[Collections.IDictionary]]::new() }
                        $unknownInFile[$hostName] = $row
                        $unknownEvidence.Add($row)
                    }
                    $row = $unknownInFile[$hostName]
                    $row.count++
                    if ($row.locations.Count -lt 32) {
                        $group = $match.Groups['host']
                        # The UTF-16 views begin at byte 0 and 1 respectively. Regex offsets count code units.
                        $width = if ($viewIndex -eq 0) { 1 } else { 2 }
                        $start = if ($viewIndex -eq 2) { 1 } else { 0 }
                        $location = [ordered]@{ byteOffset=$start + $width * $group.Index; byteLength=$width * $group.Length
                            encoding=if ($width -eq 1) { 'ascii' } else { 'utf16le' }; percentEncodedScheme=($pattern -eq $encodedPattern) }
                        if ($null -eq $peRanges) { $peRanges = @(Get-PeEvidenceRanges $bytes) }
                        foreach ($range in $peRanges) {
                            if ($location.byteOffset -ge $range.start -and $location.byteOffset + $location.byteLength -le $range.end) {
                                $location.peRegion = $range.name
                                break
                            }
                        }
                        $row.locations.Add($location)
                    }
                }
                $sample = $match.Value
                if ($sample.Length -gt 120) { $sample = $sample.Substring(0, 120) }
                if ($resolved.class -ceq 'fragment') {
                    $fragmentCount++
                    if ($fragments.Count -lt 20 -and !$fragments.Contains("$relative :: $sample")) {
                        $fragments.Add("$relative :: $sample")
                    }
                    continue
                }
                foreach ($name in $resolved.hosts) {
                    $class = $resolved.class
                    if ($class -ceq 'run-on-known') { $class = (Resolve-HostClass $name).class }
                    Add-HostObservation $name $class $relative 'url' $sample $resolved['hint']
                    if ($class -ceq 'service' -and $isPayload) { $null = $payloadServiceHosts.Add($name) }
                }
            }
        }
        foreach ($name in $serviceHosts) {
            $count = Get-OccurrenceCount $view $name
            for ($index = 0; $index -lt $count; $index++) {
                Add-HostObservation $name 'service' $relative 'bare' $null $null
            }
            if ($count -and $isPayload) { $null = $payloadServiceHosts.Add($name) }
        }
    }
}

# 4. Declared URLs must be product endpoints, exactly as the product would address them.
$failures = [Collections.Generic.List[string]]::new()
$declaredEndpointIds = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$declaredServiceUrls = [Collections.Generic.List[string]]::new()
foreach ($record in $kitAudit.ExternalUrls) {
    $uri = [Uri]$record['url']
    $name = $uri.Host.ToLowerInvariant()
    if ($record['kind'] -ceq 'reference') {
        if ($serviceHosts.Contains($name)) {
            $failures.Add("A product service host cannot be declared as reference-only: $($record['url'])")
        }
        continue
    }
    $declaredServiceUrls.Add($record['url'])
    if ($record['url'] -cnotmatch '\Ahttps://[a-z0-9.-]+/[^?#]*\z') {
        $failures.Add("A declared service URL must be a lower-case https host with a path and no port, query or fragment: $($record['url'])")
        continue
    }
    $matched = $false
    foreach ($endpoint in $endpoints) {
        if ($endpoint['host'] -cne $name) { continue }
        foreach ($pattern in $endpoint['pathPatterns']) {
            if ($uri.AbsolutePath -cmatch $pattern) {
                $null = $declaredEndpointIds.Add($endpoint['id'])
                $matched = $true
            }
        }
    }
    if (!$matched) { $failures.Add("A declared service URL is not an endpoint of this product: $($record['url'])") }
}

# 5. A managed policy must contain only rules the product decoder accepts.
$policyReport = [ordered]@{ present = $false; sha256 = $null; deniesAll = $null; rules = @() }
$policyEndpointIds = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
if ($kitAudit.InstitutionPolicyPath) {
    $policyBytes = [IO.File]::ReadAllBytes($kitAudit.InstitutionPolicyPath)
    $policy = [Text.UTF8Encoding]::new($false, $true).GetString($policyBytes) | ConvertFrom-Json -AsHashtable -Depth 8
    $policyReport.present = $true
    $policyReport.sha256 = Get-BytesSha256 $policyBytes
    if ($policy.Count -ne 2 -or !$policy.Contains('version') -or !$policy.Contains('rules')) {
        $failures.Add('The managed policy has fields the product decoder rejects.')
    }
    $rules = [Collections.Generic.List[Collections.IDictionary]]::new()
    foreach ($rule in $policy['rules']) {
        $endpoint = $endpoints | Where-Object { $_['policyProvider'] -ceq $rule['provider'] } | Select-Object -First 1
        if ($rule.Count -ne 4 -or !$rule.Contains('provider') -or !$rule.Contains('model') -or
            !$rule.Contains('destination') -or !$rule.Contains('uploads') -or
            $rule['provider'] -isnot [string] -or $rule['model'] -isnot [string] -or !$endpoint) {
            $failures.Add('A managed policy rule has an unknown provider or fields the product decoder rejects.')
            continue
        }
        $expected = 'https://' + $endpoint['host'] + $endpoint['pathTemplate'].Replace('{model}', $rule['model'])
        if ($rule['model'] -cnotmatch $endpoint['modelPattern'] -or $rule['destination'] -cne $expected) {
            $failures.Add("A managed policy rule does not address the product endpoint for its provider and model: $($rule['provider']) $($rule['model'])")
            continue
        }
        $null = $policyEndpointIds.Add($endpoint['id'])
        $rules.Add([ordered]@{
            provider = $rule['provider']; model = $rule['model']; destination = $rule['destination']
            uploads = @($rule['uploads']); endpointId = $endpoint['id']
        })
    }
    $policyReport.deniesAll = ($rules.Count -eq 0)
    $policyReport.rules = @($rules)
}

# 6. Governance of every product endpoint whose host is embedded in the payload.
$endpointReport = foreach ($endpoint in $endpoints) {
    $embedded = $payloadServiceHosts.Contains($endpoint['host'])
    $declared = $declaredEndpointIds.Contains($endpoint['id'])
    $acknowledged = $AcknowledgedEndpointId -ccontains $endpoint['id']
    $state = 'not-embedded'
    if ($embedded) {
        if ($endpoint['governance'] -ceq 'institution-policy') {
            if ($policyReport.present) {
                $state = if ($policyEndpointIds.Contains($endpoint['id'])) { 'allowed-by-policy' } else { 'denied-by-policy' }
            } else {
                $state = 'UNMANAGED'
                $failures.Add("Embedded model endpoint has no managed institution policy: $($endpoint['id'])")
            }
        } elseif ($declared) {
            $state = 'declared'
        } elseif ($acknowledged) {
            $state = 'acknowledged'
        } else {
            $state = 'UNDECLARED'
            $failures.Add("Embedded endpoint is outside the institution policy and is neither declared nor acknowledged: $($endpoint['id'])")
        }
    }
    if ($policyEndpointIds.Contains($endpoint['id']) -and !$declared) {
        $failures.Add("A policy rule allows an endpoint that is not a declared service URL: $($endpoint['id'])")
    }
    [ordered]@{
        id = $endpoint['id']; host = $endpoint['host']; governance = $endpoint['governance']
        embeddedInPayload = $embedded; declaredAsService = $declared; acknowledged = $acknowledged; state = $state
    }
}
foreach ($entry in $hosts.Values) {
    if ($entry.class -ceq 'unknown') {
        $hint = if ($entry.hint) { " (possible run-on of $($entry.hint))" } else { '' }
        $failures.Add("Unclassified host$($hint): $($entry.host) in $(@($entry.files) -join ', ')")
    }
}

$report = [ordered]@{
    Status = if ($InventoryOnly) { 'InventoryOnly' } elseif ($failures.Count) { 'OfflineEndpointsRejected' } else { 'OfflineEndpointsVerified' }
    DeclarationSha256 = $kitAudit.DeclarationSha256
    PackageManifestSha256 = $kitAudit.PackageManifestSha256
    PopplerManifestSha256 = $kitAudit.PopplerManifestSha256
    ClassificationSha256 = $classificationSha
    ScannedFileCount = $scannedFiles
    ScannedBytes = $scannedBytes
    SkippedClassificationCopies = @($skippedClassificationCopies)
    Hosts = @($hosts.Values | Sort-Object { $_.class }, { $_.host } | ForEach-Object {
        [ordered]@{
            host = $_.host; class = $_.class; urlLiteralCount = $_.urlLiteralCount; bareCount = $_.bareCount
            files = @($_.files); samples = @($_.samples)
        }
    })
    Endpoints = @($endpointReport)
    DeclaredServiceUrls = @($declaredServiceUrls)
    Policy = $policyReport
    UnknownHostEvidence = @($unknownEvidence)
    NonHostSchemeFragmentCount = $fragmentCount
    NonHostSchemeFragmentSamples = @($fragments)
    Failures = @($failures)
    Limits = @(
        'A host assembled at run time from text that is not stored as a host name is not visible to this scan. Pair it with Test-NativeEditorOfflineRun.ps1.'
        'The product applies the managed policy only when it is started with the policy path and SHA-256, as Start-NativeEditorInstitution.ps1 does. Starting the EXE directly runs without the policy.'
    )
}
if ($ReportPath) {
    $target = [IO.Path]::GetFullPath($ReportPath, (Get-Location).ProviderPath)
    $stream = [IO.File]::Open($target, [IO.FileMode]::CreateNew)
    try {
        $encoded = [Text.UTF8Encoding]::new($false).GetBytes(($report | ConvertTo-Json -Depth 8))
        $stream.Write($encoded, 0, $encoded.Length)
    } finally { $stream.Dispose() }
}
if ($failures.Count -and !$InventoryOnly) {
    throw ("Offline endpoint audit rejected the kit:`n - " + ($failures -join "`n - "))
}
[pscustomobject]$report
