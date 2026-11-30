#requires -Version 5.1
# Comparison step for N041: reopen every Hangul-saved document with the sealed jueony-doc.exe and
# classify what changed against the bundle baseline. A case passes only when every check ran.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$BundleDirectory,
    [Parameter(Mandatory)][string]$HancomRunDirectory,
    [Parameter(Mandatory)][string]$JueonyCli,
    [string]$PdfToText,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [switch]$AllowDifferentCli,
    [int]$TimeoutSeconds = 180
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Import-Module (Join-Path $PSScriptRoot 'HancomAutomation.psm1') -Force

$failKinds = @('REOPEN_FAILED', 'FORMAT_CHANGED', 'MARKER_MISSING', 'ORIGINAL_TEXT_MISSING', 'SOURCE_CHANGED', 'HANCOM_STEP_FAILED')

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

function New-Difference([string]$Kind, [string]$Detail) {
    $severity = 'DIFF'
    if ($script:failKinds -ccontains $Kind) { $severity = 'FAIL' }
    return [pscustomobject]@{ kind = $Kind; severity = $severity; detail = $Detail }
}

function Invoke-Cli([string[]]$Arguments) {
    $run = Invoke-HancomTool -FilePath $script:cli -ArgumentList $Arguments -TimeoutSeconds $TimeoutSeconds
    $json = $null
    if (!$run.TimedOut -and $run.ExitCode -eq 0) {
        try { $json = $run.StdOut | ConvertFrom-Json } catch { $json = $null }
    }
    return [pscustomobject]@{
        Ok = ($null -ne $json)
        Json = $json
        Message = "exit $($run.ExitCode), timedOut $($run.TimedOut): $($run.StdErr.Trim())"
    }
}

function Get-PageRanges([int]$PageCount) {
    $ranges = @()
    for ($first = 1; $first -le $PageCount; $first += 32) {
        $last = [Math]::Min($PageCount, $first + 31)
        if ($first -eq $last) { $ranges += "$first" } else { $ranges += "$first-$last" }
    }
    return ,$ranges
}

function Remove-Whitespace([string]$Text) {
    return [regex]::Replace($Text, '\s+', '')
}

# --- Inputs ---------------------------------------------------------------------------------
$bundle = Read-HancomBundle -BundleDirectory $BundleDirectory
$runDirectory = Resolve-FullPath $HancomRunDirectory
$runPath = Join-Path $runDirectory 'hancom-results.json'
if (!(Test-Path -LiteralPath $runPath -PathType Leaf)) { throw "hancom-results.json not found in $runDirectory" }
$run = [IO.File]::ReadAllText($runPath, [Text.Encoding]::UTF8) | ConvertFrom-Json
if ((Get-Prop $run 'schema') -ne 1 -or (Get-Prop $run 'kind') -cne 'n041-hancom-run') {
    throw 'Unexpected Hangul run record.'
}
if ((Get-Prop $run 'engineFingerprintId') -cne $bundle.EngineFingerprintId -or
    (Get-Prop (Get-Prop $run 'package') 'manifestSha256') -cne $bundle.Data.package.manifestSha256) {
    throw 'The Hangul run belongs to a different engine fingerprint or package manifest than this bundle.'
}
$script:cli = Resolve-FullPath $JueonyCli
$cliSha = Get-HancomFileSha256 -Path $script:cli
$cliMatches = ($cliSha -ceq $bundle.Data.package.cliSha256)
if (!$cliMatches -and !$AllowDifferentCli) {
    throw 'jueony-doc.exe differs from the CLI sealed in the bundle. Use the same package or pass -AllowDifferentCli.'
}
$pdfToTextPath = $null
$pdfToTextSha = $null
if ($PdfToText) {
    $pdfToTextPath = Resolve-FullPath $PdfToText
    $pdfToTextSha = Get-HancomFileSha256 -Path $pdfToTextPath
}
$output = (Resolve-FullPath $OutputDirectory).TrimEnd('\')
if (Test-Path -LiteralPath $output) { throw 'Choose a new output directory.' }
foreach ($protected in $bundle.Directory, $runDirectory) {
    if ($output.StartsWith($protected.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Choose an output directory outside the bundle and the Hangul run folder.'
    }
}
$out = (New-Item -ItemType Directory -Path $output).FullName
$reopenPdf = (New-Item -ItemType Directory -Path (Join-Path $out 'jueony-reopen-pdf')).FullName
$textDirectory = (New-Item -ItemType Directory -Path (Join-Path $out 'text')).FullName

$corpusCases = @{}
foreach ($case in @(Get-Prop $bundle.Corpus 'cases')) { $corpusCases[[string](Get-Prop $case 'id')] = $case }
$runCases = @{}
foreach ($case in @(Get-Prop $run 'cases')) { $runCases["$(Get-Prop $case 'id').$(Get-Prop $case 'format')"] = $case }

# --- Cases ----------------------------------------------------------------------------------
$results = @()
foreach ($case in $bundle.Cases) {
    $id = $case.Id
    $format = $case.Format
    $name = "$id.$format"
    $baseline = $case.Record
    $differences = @()
    $facts = [ordered]@{
        baselinePageCount = [int](Get-Prop (Get-Prop $baseline 'inspect') 'pageCount')
        jueonyPageCount = $null
        hancomPageCountOriginal = $null
        hancomReopenPageCount = $null
        baselineTableCounts = $null
        jueonyTableCounts = $null
        baselineCellCounts = $null
        jueonyCellCounts = $null
        baselineAuditIssues = $null
        jueonyAuditIssues = $null
        textChecks = 'NOT_RUN'
        reopenPdf = $null
        reopenPdfSha256 = $null
    }
    $record = [ordered]@{
        id = $id
        format = $format
        sourceSha256 = [string](Get-Prop $baseline 'sha256')
        hancomSavedSha256 = $null
        status = 'NOT_RUN'
        reason = $null
        differences = @()
        facts = $null
    }
    $hancom = $null
    if ($runCases.ContainsKey($name)) { $hancom = $runCases[$name] }
    $hancomStatus = [string](Get-Prop $hancom 'status')
    if ($null -eq $hancom -or $hancomStatus -eq 'NOT_RUN' -or $hancomStatus -eq '') {
        $record.reason = 'The Hangul step was not run for this document.'
        $record.facts = [pscustomobject]$facts
        $results += [pscustomobject]$record
        continue
    }
    $record.hancomSavedSha256 = Get-Prop $hancom 'savedSha256'
    $facts.hancomPageCountOriginal = Get-Prop $hancom 'pageCountOriginal'
    $facts.hancomReopenPageCount = Get-Prop $hancom 'reopenPageCount'
    if ($hancomStatus -ne 'PASS') {
        $differences += New-Difference 'HANCOM_STEP_FAILED' ([string](Get-Prop $hancom 'error'))
    } elseif ((Get-Prop $hancom 'sourceSha256') -cne $record.sourceSha256) {
        $differences += New-Difference 'SOURCE_CHANGED' 'The Hangul run used a source whose SHA-256 differs from the bundle document.'
    } else {
        $savedPath = Join-Path $runDirectory (Join-Path 'saved' $name)
        $savedSha = $null
        if (Test-Path -LiteralPath $savedPath -PathType Leaf) { $savedSha = Get-HancomFileSha256 -Path $savedPath }
        if ($savedSha -cne $record.hancomSavedSha256) {
            $differences += New-Difference 'SOURCE_CHANGED' 'The Hangul-saved file is missing or differs from the SHA-256 in hancom-results.json.'
        } else {
            $summary = Invoke-Cli @('inspect', $savedPath)
            if (!$summary.Ok) {
                $differences += New-Difference 'REOPEN_FAILED' "jueony-doc inspect: $($summary.Message)"
            } elseif ((Get-Prop $summary.Json 'format') -cne $format) {
                $differences += New-Difference 'FORMAT_CHANGED' "jueony-doc reports format $(Get-Prop $summary.Json 'format'); expected $format."
            } else {
                $pageCount = [int](Get-Prop $summary.Json 'page_count')
                $facts.jueonyPageCount = $pageCount
                $tables = @()
                $cells = @()
                $issues = 0
                $limited = $false
                $detailFailed = $null
                foreach ($range in (Get-PageRanges $pageCount)) {
                    $detail = Invoke-Cli @('inspect', $savedPath, $range)
                    $audit = Invoke-Cli @('audit', $savedPath, $range)
                    if (!$detail.Ok) { $detailFailed = "jueony-doc inspect ${range}: $($detail.Message)"; break }
                    if (!$audit.Ok) { $detailFailed = "jueony-doc audit ${range}: $($audit.Message)"; break }
                    foreach ($page in @(Get-Prop $detail.Json 'pages')) {
                        $tables += [int](Get-Prop $page 'table_count')
                        $cells += [int](Get-Prop $page 'table_cell_count')
                    }
                    $issues += @(Get-Prop $audit.Json 'issues').Count
                    $projected = Get-Prop $audit.Json 'projected_cell_issues'
                    if ($null -ne $projected) { $issues += @($projected).Count }
                    foreach ($flag in 'truncated', 'overlap_scan_limited', 'projected_cell_scan_limited') {
                        if ((Get-Prop $audit.Json $flag) -eq $true) { $limited = $true }
                    }
                }
                if ($detailFailed) {
                    $differences += New-Difference 'REOPEN_FAILED' $detailFailed
                } else {
                    $baselinePages = @(Get-Prop (Get-Prop $baseline 'inspect') 'pages')
                    $baselineTables = @($baselinePages | ForEach-Object { [int](Get-Prop $_ 'tableCount') })
                    $baselineCells = @($baselinePages | ForEach-Object { [int](Get-Prop $_ 'tableCellCount') })
                    $baselineAudit = Get-Prop $baseline 'audit'
                    $baselineIssues = [int](Get-Prop $baselineAudit 'issueCount')
                    $baselineProjected = Get-Prop $baselineAudit 'projectedCellIssueCount'
                    if ($null -ne $baselineProjected) { $baselineIssues += [int]$baselineProjected }
                    $facts.baselineTableCounts = ($baselineTables -join ',')
                    $facts.jueonyTableCounts = ($tables -join ',')
                    $facts.baselineCellCounts = ($baselineCells -join ',')
                    $facts.jueonyCellCounts = ($cells -join ',')
                    $facts.baselineAuditIssues = $baselineIssues
                    $facts.jueonyAuditIssues = $issues

                    if ($pageCount -ne $facts.baselinePageCount) {
                        $differences += New-Difference 'PAGE_COUNT' ("Jueony baseline $($facts.baselinePageCount) page(s); Hangul-saved file $pageCount page(s) in Jueony. " +
                            "Hangul counted $($facts.hancomPageCountOriginal) before the edit and $($facts.hancomReopenPageCount) after reopening. " +
                            'The appended marker paragraph may have moved to a new page; review before accepting.')
                    }
                    if ($facts.jueonyTableCounts -cne $facts.baselineTableCounts) {
                        $differences += New-Difference 'TABLE_COUNT' "Per-page table counts were [$($facts.baselineTableCounts)] and are [$($facts.jueonyTableCounts)]."
                    }
                    if ($facts.jueonyCellCounts -cne $facts.baselineCellCounts) {
                        $differences += New-Difference 'CELL_COUNT' "Per-page cell counts were [$($facts.baselineCellCounts)] and are [$($facts.jueonyCellCounts)]."
                    }
                    if ($issues -gt $baselineIssues) {
                        $differences += New-Difference 'LAYOUT_AUDIT_REGRESSION' "jueony-doc audit reported $issues issue(s); the baseline had $baselineIssues. Scan limited: $limited."
                    }
                    if ($null -ne $facts.hancomReopenPageCount -and [int]$facts.hancomReopenPageCount -ne $pageCount) {
                        $differences += New-Difference 'HANCOM_REOPEN_MISMATCH' "Hangul shows $($facts.hancomReopenPageCount) page(s) for its saved file; Jueony shows $pageCount."
                    }
                    if ($null -ne $facts.hancomPageCountOriginal -and [int]$facts.hancomPageCountOriginal -ne $facts.baselinePageCount) {
                        $differences += New-Difference 'HANCOM_REOPEN_MISMATCH' "Hangul opened the unedited document with $($facts.hancomPageCountOriginal) page(s); Jueony laid it out in $($facts.baselinePageCount)."
                    }

                    $pdfTarget = Join-Path $reopenPdf "$id-$format.pdf"
                    $export = Invoke-Cli @('export-pdf', $savedPath, $pdfTarget)
                    if (!$export.Ok -or !(Test-Path -LiteralPath $pdfTarget -PathType Leaf)) {
                        $differences += New-Difference 'REOPEN_FAILED' "jueony-doc export-pdf: $($export.Message)"
                    } else {
                        $facts.reopenPdf = "jueony-reopen-pdf/$id-$format.pdf"
                        $facts.reopenPdfSha256 = Get-HancomFileSha256 -Path $pdfTarget
                        if ($pdfToTextPath) {
                            $textTarget = Join-Path $textDirectory "$id-$format.txt"
                            $extract = Invoke-HancomTool -FilePath $pdfToTextPath -ArgumentList @('-enc', 'UTF-8', $pdfTarget, $textTarget) -TimeoutSeconds $TimeoutSeconds
                            if ($extract.TimedOut -or $extract.ExitCode -ne 0 -or !(Test-Path -LiteralPath $textTarget -PathType Leaf)) {
                                $facts.textChecks = 'TOOL_FAILED'
                                $differences += New-Difference 'TEXT_CHECK_NOT_RUN' "pdftotext failed with exit $($extract.ExitCode)."
                            } else {
                                $facts.textChecks = 'RUN'
                                $compact = Remove-Whitespace ([IO.File]::ReadAllText($textTarget, [Text.Encoding]::UTF8))
                                $marker = [string](Get-Prop $hancom 'markerText')
                                if (!$marker -or !$compact.Contains((Remove-Whitespace $marker))) {
                                    $differences += New-Difference 'MARKER_MISSING' 'The marker appended in Hangul is not in the text of the PDF that Jueony made from the Hangul-saved file.'
                                }
                                $corpusCase = $null
                                if ($corpusCases.ContainsKey($id)) { $corpusCase = $corpusCases[$id] }
                                foreach ($expectedText in @(Get-Prop (Get-Prop $corpusCase 'expected') 'textMarkers')) {
                                    if ($null -eq $expectedText) { continue }
                                    if (!$compact.Contains((Remove-Whitespace ([string]$expectedText)))) {
                                        $differences += New-Difference 'ORIGINAL_TEXT_MISSING' "Original text marker is missing: $expectedText"
                                    }
                                }
                            }
                        } else {
                            $differences += New-Difference 'TEXT_CHECK_NOT_RUN' 'No -PdfToText tool was supplied, so the marker and original text were not checked.'
                        }
                    }
                }
            }
            if ((Get-HancomFileSha256 -Path $savedPath) -cne $record.hancomSavedSha256) {
                $differences += New-Difference 'SOURCE_CHANGED' 'The Hangul-saved file changed while Jueony inspected it.'
            }
        }
    }
    if (!$cliMatches) {
        $differences += New-Difference 'CLI_MISMATCH' 'jueony-doc.exe differs from the CLI sealed in the bundle; this case cannot pass.'
    }
    $status = 'PASS'
    if (@($differences | Where-Object { $_.severity -eq 'FAIL' }).Count) { $status = 'FAIL' }
    elseif ($differences.Count) { $status = 'DIFF' }
    $record.status = $status
    $record.differences = @($differences)
    $record.facts = [pscustomobject]$facts
    $results += [pscustomobject]$record
}

# Corpus documents that never reached the bundle stay visible as NOT_RUN.
foreach ($missing in @(Get-Prop $bundle.Data 'missingCases')) {
    if ($null -eq $missing) { continue }
    $results += [pscustomobject]@{
        id = [string](Get-Prop $missing 'id')
        format = [string](Get-Prop $missing 'format')
        sourceSha256 = $null
        hancomSavedSha256 = $null
        status = 'NOT_RUN'
        reason = "Not in the bundle (generator: $(Get-Prop $missing 'generatorKind'))."
        differences = @()
        facts = $null
    }
}

# Inputs must be unchanged.
$null = Read-HancomBundle -BundleDirectory $bundle.Directory
if ((Get-HancomFileSha256 -Path $script:cli) -cne $cliSha) { throw 'jueony-doc.exe changed during the comparison.' }

$coverage = [pscustomobject]@{
    total = $results.Count
    passed = @($results | Where-Object { $_.status -eq 'PASS' }).Count
    diff = @($results | Where-Object { $_.status -eq 'DIFF' }).Count
    failed = @($results | Where-Object { $_.status -eq 'FAIL' }).Count
    notRun = @($results | Where-Object { $_.status -eq 'NOT_RUN' }).Count
}
$status = 'HANCOM_AUDIT_PASS'
if ($coverage.failed) { $status = 'HANCOM_AUDIT_FAIL' }
elseif ($coverage.diff) { $status = 'HANCOM_AUDIT_DIFF' }
elseif ($coverage.notRun -eq $coverage.total) { $status = 'NOT_RUN' }
elseif ($coverage.notRun) { $status = 'HANCOM_AUDIT_DIFF' }

$runHancom = Get-Prop $run 'hancom'
$fonts = @(foreach ($font in @(Get-Prop (Get-Prop $run 'environment') 'fonts')) {
    if ($null -eq $font) { continue }
    [pscustomobject]@{
        name = Get-Prop $font 'name'
        present = Get-Prop $font 'present'
        fileSha256 = Get-Prop $font 'fileSha256'
    }
})
$comparison = [pscustomobject]@{
    schema = 1
    kind = 'n041-roundtrip'
    createdUtc = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    engineFingerprintId = $bundle.EngineFingerprintId
    package = [pscustomobject]@{
        manifestSha256 = $bundle.Data.package.manifestSha256
        version = $bundle.Data.package.version
    }
    hancom = [pscustomobject]@{
        version = Get-Prop $runHancom 'version'
        executablePath = Get-Prop $runHancom 'executablePath'
        executableSha256 = Get-Prop $runHancom 'executableSha256'
        isHangul2024 = Get-Prop $runHancom 'isHangul2024'
    }
    fonts = @($fonts)
    status = $status
    incomplete = ($coverage.notRun -gt 0)
    coverage = $coverage
    hancomRunMode = Get-Prop $run 'mode'
    hancomRunSha256 = Get-HancomFileSha256 -Path $runPath
    bundleSha256 = Get-HancomFileSha256 -Path (Join-Path $bundle.Directory 'bundle.json')
    jueonyCliSha256 = $cliSha
    jueonyCliMatchesBundle = $cliMatches
    pdfToTextSha256 = $pdfToTextSha
    cases = @($results)
}
$null = Write-HancomJson -Path (Join-Path $out 'comparison.json') -Value $comparison -Depth 10

$lines = New-Object 'System.Collections.Generic.List[string]'
$lines.Add('# N041 Hangul round-trip comparison')
$lines.Add('')
$lines.Add("- Status: $status (passed $($coverage.passed), diff $($coverage.diff), failed $($coverage.failed), not run $($coverage.notRun))")
$lines.Add("- Engine fingerprint: $($bundle.EngineFingerprintId)")
$lines.Add("- Package manifest SHA-256: $($bundle.Data.package.manifestSha256)")
$lines.Add("- Hangul: $(Get-Prop $runHancom 'version') $(Get-Prop $runHancom 'executablePath') (Hangul 2024: $(Get-Prop $runHancom 'isHangul2024'))")
$fontSummary = (@($fonts | ForEach-Object { [string]$_.name + '=' + [string]$_.present }) -join ', ')
$lines.Add("- Fonts: $fontSummary")
$lines.Add('')
$lines.Add('| Case | Format | Status | Title | Differences |')
$lines.Add('| --- | --- | --- | --- | --- |')
foreach ($result in $results) {
    $title = ''
    if ($corpusCases.ContainsKey($result.id)) { $title = [string](Get-Prop $corpusCases[$result.id] 'title') }
    $notes = @($result.differences | ForEach-Object { "$($_.kind): $($_.detail)" })
    if ($result.reason) { $notes += [string]$result.reason }
    $cell = (($notes -join ' / ').Replace('|', '\|')).Replace("`r", ' ').Replace("`n", ' ')
    $lines.Add("| $($result.id) | $($result.format) | $($result.status) | $($title.Replace('|', '\|')) | $cell |")
}
$markdownPath = Join-Path $out 'comparison.md'
if (Test-Path -LiteralPath $markdownPath) { throw 'comparison.md already exists.' }
[IO.File]::WriteAllText($markdownPath, (($lines.ToArray()) -join "`n") + "`n", (New-Object Text.UTF8Encoding $false))

[pscustomobject]@{
    Status = $status
    OutputDirectory = $out
    Comparison = Join-Path $out 'comparison.json'
    Coverage = $coverage
}
if ($status -eq 'HANCOM_AUDIT_FAIL') { throw 'At least one case failed. See comparison.json.' }
