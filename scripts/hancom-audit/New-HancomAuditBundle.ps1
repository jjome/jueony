#requires -Version 5.1
# Build PC step: seals the corpus documents, the Jueony baseline facts and the engine fingerprint
# into one folder that is carried to the PC with Hangul 2024.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$CorpusDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$CorpusManifest,
    [string]$RepositoryRoot,
    [string[]]$CaseId,
    [switch]$AllowMissingCases,
    [int]$TimeoutSeconds = 180
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Import-Module (Join-Path $PSScriptRoot 'HancomAutomation.psm1') -Force
. (Join-Path $PSScriptRoot 'Get-SyntheticCaseProof.ps1')

function Get-Prop($Object, [string]$Name) {
    if ($null -eq $Object) { return $null }
    $property = $Object.PSObject.Properties[$Name]
    if ($property) { return $property.Value }
    return $null
}

function Resolve-FullPath([string]$Path) {
    if ([IO.Path]::IsPathRooted($Path)) { return [IO.Path]::GetFullPath($Path) }
    return [IO.Path]::GetFullPath((Join-Path (Get-Location).ProviderPath $Path))
}

function Get-RegularFile([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Expected a regular file: $Path"
    }
    return $item
}

function Read-Utf8Json([string]$Path) {
    return ([IO.File]::ReadAllText((Get-RegularFile $Path).FullName, [Text.Encoding]::UTF8) | ConvertFrom-Json)
}

function Invoke-Cli([string[]]$Arguments) {
    $run = Invoke-HancomTool -FilePath $script:cli -ArgumentList $Arguments -TimeoutSeconds $TimeoutSeconds
    if ($run.TimedOut) { throw "jueony-doc timed out: $($Arguments[0])" }
    if ($run.ExitCode -ne 0) {
        throw "jueony-doc $($Arguments[0]) exited with $($run.ExitCode): $($run.StdErr.Trim())"
    }
    return ($run.StdOut | ConvertFrom-Json)
}

function Get-PageRanges([int]$PageCount) {
    $ranges = @()
    for ($first = 1; $first -le $PageCount; $first += 32) {
        $last = [Math]::Min($PageCount, $first + 31)
        if ($first -eq $last) { $ranges += "$first" } else { $ranges += "$first-$last" }
    }
    return ,$ranges
}

function Test-SameNumbers($Left, $Right) {
    return ((@($Left) -join ',') -ceq (@($Right) -join ','))
}

# --- Inputs ---------------------------------------------------------------------------------
# "powershell -File ... -CaseId a,b" passes one string, so split on commas here.
if ($CaseId) { $CaseId = @($CaseId | ForEach-Object { "$_".Split(',') } | ForEach-Object { $_.Trim() } | Where-Object { $_ }) }
if (!$CorpusManifest) { $CorpusManifest = Join-Path $PSScriptRoot 'corpus.json' }
if (!$RepositoryRoot) { $RepositoryRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot) }
$repository = Resolve-FullPath $RepositoryRoot
$package = Resolve-FullPath $PackageDirectory
$corpusDirectory = Resolve-FullPath $CorpusDirectory
$output = (Resolve-FullPath $OutputDirectory).TrimEnd('\')
foreach ($directory in $package, $corpusDirectory) {
    if (!(Test-Path -LiteralPath $directory -PathType Container)) { throw "Folder not found: $directory" }
}
if (Test-Path -LiteralPath $output) { throw 'Choose a new output directory.' }
$outputParent = [IO.Path]::GetDirectoryName($output)
if (!$outputParent -or !(Test-Path -LiteralPath $outputParent -PathType Container)) {
    throw 'The parent of the output directory must exist.'
}

# --- Package verification (same checks as the package manifest, without PowerShell 7) --------
$manifestPath = Join-Path $package 'package.json'
$manifestSha = Get-HancomFileSha256 -Path (Get-RegularFile $manifestPath).FullName
if ($manifestSha -cne $ExpectedManifestSha256.ToLowerInvariant()) {
    throw 'Package manifest SHA-256 differs from the expected digest.'
}
$manifest = Read-Utf8Json $manifestPath
$files = @(Get-Prop $manifest 'files')
if ((Get-Prop $manifest 'schemaVersion') -ne 1 -or $files.Count -eq 0 -or
    (Get-Prop $manifest 'includesCommandLine') -ne $true) {
    throw 'The package must be a schema 1 native package that includes jueony-doc.exe.'
}
if (@(Get-ChildItem -LiteralPath $package -Force).Count -ne ($files.Count + 1)) {
    throw 'Package file inventory differs from the manifest.'
}
$packageSha = @{}
foreach ($record in $files) {
    $name = Get-Prop $record 'path'
    if ($name -isnot [string] -or $name -cnotmatch '\A[A-Za-z0-9][A-Za-z0-9._-]*\z') {
        throw 'Invalid package file record.'
    }
    $member = Get-RegularFile (Join-Path $package $name)
    $sha = Get-HancomFileSha256 -Path $member.FullName
    if ($member.Length -ne [long](Get-Prop $record 'bytes') -or $sha -cne (Get-Prop $record 'sha256')) {
        throw "Package file differs from the manifest: $name"
    }
    $packageSha[$name] = $sha
}
$engine = Get-Prop $manifest 'engine'
$fingerprint = Get-EngineFingerprintId -Engine $engine
if (!$packageSha.ContainsKey('engine-source.json') -or !$packageSha.ContainsKey('Cargo.lock') -or
    !$packageSha.ContainsKey('jueony-doc.exe') -or
    $packageSha['engine-source.json'] -cne (Get-Prop $engine 'sourceManifestSha256') -or
    $packageSha['Cargo.lock'] -cne (Get-Prop $engine 'cargoLockSha256')) {
    throw 'Package engine metadata does not match engine-source.json and Cargo.lock.'
}
$script:cli = Join-Path $package 'jueony-doc.exe'
$cliSha = $packageSha['jueony-doc.exe']

# --- Corpus plan ----------------------------------------------------------------------------
$corpusItem = Get-RegularFile $CorpusManifest
$corpus = Read-Utf8Json $corpusItem.FullName
if ((Get-Prop $corpus 'schema') -ne 1 -or (Get-Prop $corpus 'kind') -cne 'hancom-audit-corpus') {
    throw 'Unexpected corpus manifest.'
}
$plan = @()
$missing = @()
$knownIds = @{}
foreach ($case in @(Get-Prop $corpus 'cases')) {
    $id = Get-Prop $case 'id'
    if ($id -isnot [string] -or $id -cnotmatch '\A[a-z0-9][a-z0-9-]{0,63}\z' -or $knownIds.ContainsKey($id)) {
        throw "Invalid or duplicate corpus case id: $id"
    }
    $knownIds[$id] = $true
    if ($CaseId -and ($CaseId -cnotcontains $id)) { continue }
    $generatorKind = [string](Get-Prop (Get-Prop $case 'generator') 'kind')
    $resolved = @{}
    foreach ($format in @(Get-Prop $case 'formats')) {
        if ($format -cnotin @('hwp', 'hwpx')) { throw "Unsupported corpus format in ${id}: $format" }
        $fileName = Get-Prop (Get-Prop $case 'fileNames') $format
        $candidate = $null
        if ($fileName) { $candidate = Join-Path $corpusDirectory $fileName }
        $fallback = Get-Prop (Get-Prop $case 'repoFallback') $format
        $convertFrom = Get-Prop (Get-Prop $case 'convertFallback') $format
        if ($candidate -and (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            $resolved[$format] = @{ Kind = 'corpus-directory'; Path = $candidate }
        } elseif ($fallback -and (Test-Path -LiteralPath (Join-Path $repository $fallback) -PathType Leaf)) {
            $resolved[$format] = @{ Kind = 'repo-fixture'; Path = (Join-Path $repository $fallback) }
        } elseif ($convertFrom) {
            $resolved[$format] = @{ Kind = 'cli-convert'; From = [string]$convertFrom }
        } else {
            $missing += [pscustomobject]@{ id = $id; format = $format; generatorKind = $generatorKind; expectedFile = $fileName }
        }
    }
    # A converted format needs its source format to be available.
    foreach ($format in @($resolved.Keys)) {
        $entry = $resolved[$format]
        if ($entry.Kind -eq 'cli-convert' -and
            (!$resolved.ContainsKey($entry.From) -or $resolved[$entry.From].Kind -eq 'cli-convert')) {
            $resolved.Remove($format)
            $missing += [pscustomobject]@{ id = $id; format = $format; generatorKind = $generatorKind; expectedFile = "convert from $($entry.From)" }
        }
    }
    $plan += [pscustomobject]@{ Case = $case; Id = $id; Resolved = $resolved }
}
if ($CaseId) {
    foreach ($wanted in $CaseId) { if (!$knownIds.ContainsKey($wanted)) { throw "Unknown case id: $wanted" } }
}
if ($missing.Count -and !$AllowMissingCases) {
    $list = ($missing | ForEach-Object { "$($_.id).$($_.format) [$($_.generatorKind)] $($_.expectedFile)" }) -join '; '
    throw "Corpus documents are missing. Supply them or pass -AllowMissingCases to record the gap: $list"
}
if (!@($plan | Where-Object { $_.Resolved.Count -gt 0 }).Count) { throw 'No corpus document is available.' }

# --- Stage ----------------------------------------------------------------------------------
$stage = Join-Path $outputParent ('.hancom-bundle-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $stage
$completed = $false
try {
    $documents = (New-Item -ItemType Directory -Path (Join-Path $stage 'documents')).FullName
    $pdfs = (New-Item -ItemType Directory -Path (Join-Path $stage 'jueony-pdf')).FullName
    [IO.File]::Copy($corpusItem.FullName, (Join-Path $stage 'corpus.json'))
    $corpusSha = Get-HancomFileSha256 -Path (Join-Path $stage 'corpus.json')
    $protected = @{}
    $records = @()
    $crossFormat = @()
    foreach ($entry in $plan) {
        $case = $entry.Case
        $id = $entry.Id
        $expected = Get-Prop $case 'expected'
        $order = @($entry.Resolved.Keys | Where-Object { $entry.Resolved[$_].Kind -ne 'cli-convert' }) +
            @($entry.Resolved.Keys | Where-Object { $entry.Resolved[$_].Kind -eq 'cli-convert' })
        $perFormat = @{}
        foreach ($format in $order) {
            $source = $entry.Resolved[$format]
            $target = Join-Path $documents "$id.$format"
            if ($source.Kind -eq 'cli-convert') {
                $null = Invoke-Cli @('convert', (Join-Path $documents "$id.$($source.From)"), $target)
            } else {
                $sourceItem = Get-RegularFile $source.Path
                $protected[$sourceItem.FullName] = Get-HancomFileSha256 -Path $sourceItem.FullName
                [IO.File]::Copy($sourceItem.FullName, $target)
                if ((Get-HancomFileSha256 -Path $target) -cne $protected[$sourceItem.FullName]) {
                    throw "The staged copy differs from its source: $id.$format"
                }
            }
            $documentSha = Get-HancomFileSha256 -Path $target
            $summary = Invoke-Cli @('inspect', $target)
            $pageCount = [int](Get-Prop $summary 'page_count')
            if ((Get-Prop $summary 'format') -cne $format -or $pageCount -lt 1) {
                throw "jueony-doc inspect reported an unexpected format or page count for $id.$format"
            }
            $pages = @()
            $issueCount = 0
            $projectedIssueCount = 0
            $truncated = $false
            foreach ($range in (Get-PageRanges $pageCount)) {
                $detail = Invoke-Cli @('inspect', $target, $range)
                foreach ($page in @(Get-Prop $detail 'pages')) {
                    $pages += [pscustomobject]@{
                        page = [int](Get-Prop $page 'page')
                        widthDip = [double](Get-Prop $page 'width_dip')
                        heightDip = [double](Get-Prop $page 'height_dip')
                        tableCount = [int](Get-Prop $page 'table_count')
                        tableCellCount = [int](Get-Prop $page 'table_cell_count')
                    }
                }
                $audit = Invoke-Cli @('audit', $target, $range)
                $issueCount += @(Get-Prop $audit 'issues').Count
                $projected = Get-Prop $audit 'projected_cell_issues'
                if ($null -ne $projected) { $projectedIssueCount += @($projected).Count }
                foreach ($flag in 'truncated', 'overlap_scan_limited', 'projected_cell_scan_limited') {
                    if ((Get-Prop $audit $flag) -eq $true) { $truncated = $true }
                }
            }
            if ($pages.Count -ne $pageCount) { throw "jueony-doc inspect returned an incomplete page list for $id.$format" }
            $structure = $null
            $savedBy = [string](Get-Prop (Get-Prop $case 'wrapperSaved') $format)
            if ($id -cin @('mixed-paper-sections','explicit-font-runs','composite-body-field-table-picture')) {
                if ($source.Kind -ceq 'corpus-directory') {
                    $fallback = Get-Prop (Get-Prop $case 'repoFallback') $format
                    if (!$fallback -or !(Test-Path -LiteralPath (Join-Path $repository $fallback) -PathType Leaf) -or
                        (Get-HancomFileSha256 -Path (Join-Path $repository $fallback)) -cne $documentSha) { $savedBy = 'unknown' }
                }
                if ($format -ceq 'hwp') {
                    # Inspect a fresh HWPX serialization after reopening the binary HWP.
                    $probe = Join-Path $stage "$id-hwp-proof.hwpx"
                    try {
                        $null = Invoke-Cli @('convert', $target, $probe)
                        $structure = Get-SyntheticCaseProof $case $probe $pages
                    } finally { [IO.File]::Delete($probe) }
                } else {
                    $structure = Get-SyntheticCaseProof $case $target $pages
                }
            }
            $tableCounts = @($pages | ForEach-Object { $_.tableCount })
            $cellCounts = @($pages | ForEach-Object { $_.tableCellCount })

            $sealed = 0
            $checked = 0
            $expectedPages = Get-Prop $expected 'pageCount'
            if ($null -eq $expectedPages) { $sealed++ }
            else {
                $checked++
                if ([int]$expectedPages -ne $pageCount) {
                    throw "$id.$format has $pageCount pages; corpus.json expects $expectedPages."
                }
            }
            foreach ($pair in @(@{ Name = 'tableCounts'; Actual = $tableCounts }, @{ Name = 'cellCounts'; Actual = $cellCounts })) {
                $wanted = Get-Prop $expected $pair.Name
                if ($null -eq $wanted) { $sealed++; continue }
                $checked++
                if (!(Test-SameNumbers $wanted $pair.Actual)) {
                    throw "$id.$format $($pair.Name) are [$($pair.Actual -join ',')]; corpus.json expects [$(@($wanted) -join ',')]."
                }
            }
            $expectedSource = 'corpus'
            if ($sealed -gt 0 -and $checked -eq 0) { $expectedSource = 'sealed-at-bundle' }
            elseif ($sealed -gt 0) { $expectedSource = 'partially-sealed-at-bundle' }

            $pdfTarget = Join-Path $pdfs "$id-$format.pdf"
            $export = Invoke-Cli @('export-pdf', $target, $pdfTarget)
            if ([int](Get-Prop $export 'page_count') -ne $pageCount) {
                throw "jueony-doc export-pdf wrote an unexpected page count for $id.$format"
            }
            $perFormat[$format] = @{ PageCount = $pageCount; Tables = ($tableCounts -join ','); Cells = ($cellCounts -join ',') }
            $records += [pscustomobject]@{
                id = $id
                format = $format
                file = "documents/$id.$format"
                sha256 = $documentSha
                bytes = (Get-Item -LiteralPath $target).Length
                sourceKind = $source.Kind
                wrapperSaved = $savedBy
                expectedSource = $expectedSource
                inspect = [pscustomobject]@{ pageCount = $pageCount; pages = @($pages) }
                audit = [pscustomobject]@{
                    issueCount = $issueCount
                    projectedCellIssueCount = $projectedIssueCount
                    truncated = $truncated
                }
                jueonyPdf = "jueony-pdf/$id-$format.pdf"
                jueonyPdfSha256 = Get-HancomFileSha256 -Path $pdfTarget
            }
            if ($null -ne $structure) { $records[-1] | Add-Member -NotePropertyName syntheticStructure -NotePropertyValue $structure }
        }
        if ($perFormat.ContainsKey('hwp') -and $perFormat.ContainsKey('hwpx')) {
            $crossFormat += [pscustomobject]@{
                id = $id
                pageCountsAgree = ($perFormat['hwp'].PageCount -eq $perFormat['hwpx'].PageCount)
                tableCountsAgree = ($perFormat['hwp'].Tables -ceq $perFormat['hwpx'].Tables)
                cellCountsAgree = ($perFormat['hwp'].Cells -ceq $perFormat['hwpx'].Cells)
            }
        }
    }
    foreach ($path in @($protected.Keys)) {
        if ((Get-HancomFileSha256 -Path $path) -cne $protected[$path]) { throw "A corpus source changed: $path" }
    }
    foreach ($name in @($packageSha.Keys)) {
        if ((Get-HancomFileSha256 -Path (Join-Path $package $name)) -cne $packageSha[$name]) {
            throw "A package file changed: $name"
        }
    }
    $bundle = [pscustomobject]@{
        schema = 1
        kind = 'hancom-audit-bundle'
        createdUtc = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
        engineFingerprintId = $fingerprint
        engine = [pscustomobject]@{
            commit = Get-Prop $engine 'commit'
            sourceId = Get-Prop $engine 'sourceId'
            patchCount = [int](Get-Prop $engine 'patchCount')
            sourceManifestSha256 = Get-Prop $engine 'sourceManifestSha256'
            cargoLockSha256 = Get-Prop $engine 'cargoLockSha256'
        }
        package = [pscustomobject]@{
            manifestSha256 = $manifestSha
            version = Get-Prop $manifest 'appVersion'
            cliSha256 = $cliSha
        }
        corpusManifestSha256 = $corpusSha
        corpusId = Get-Prop $corpus 'corpusId'
        cases = @($records)
        crossFormat = @($crossFormat)
        missingCases = @($missing)
    }
    $null = Write-HancomJson -Path (Join-Path $stage 'bundle.json') -Value $bundle -Depth 10
    $null = Read-HancomBundle -BundleDirectory $stage
    [IO.Directory]::Move($stage, $output)
    $completed = $true
} finally {
    if (!$completed -and (Test-Path -LiteralPath $stage)) {
        $remaining = Get-Item -LiteralPath $stage -Force
        if ($remaining.PSIsContainer -and !($remaining.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
            $remaining.Name -cmatch '\A\.hancom-bundle-[0-9a-f]{32}\z') {
            Remove-Item -LiteralPath $remaining.FullName -Recurse -Force
        }
    }
}

[pscustomobject]@{
    Directory = $output
    EngineFingerprintId = $fingerprint
    PackageManifestSha256 = $manifestSha
    CaseCount = $records.Count
    MissingCases = @($missing)
    BundleSha256 = Get-HancomFileSha256 -Path (Join-Path $output 'bundle.json')
}
