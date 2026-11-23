#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Cli,
    [Parameter(Mandatory)][string]$ExpectedCliSha256,
    [Parameter(Mandatory)][string]$AuthoringDirectory,
    [Parameter(Mandatory)][string]$AssetDirectory,
    [Parameter(Mandatory)][string]$IndentHwpx,
    [Parameter(Mandatory)][string]$PdfToText,
    [Parameter(Mandatory)][string]$PdfToPpm,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Get-Sha256([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}

function Invoke-Cli([string[]]$Arguments, [int]$ExpectedExit = 0) {
    $result = & $Cli @Arguments 2>> (Join-Path $output 'cli.stderr.log')
    if ($LASTEXITCODE -ne $ExpectedExit) {
        throw "Unexpected CLI exit $LASTEXITCODE for $($Arguments[0]); expected $ExpectedExit."
    }
    if ($ExpectedExit -eq 0) { ($result -join "`n") | ConvertFrom-Json }
}

# The table and header cases share the two-page authoring pair.
$index = @(
    @{ id = 'blank'; checks = @('blank-page'); stem = 'blank'; root = $AssetDirectory; pages = 1; tables = @(0); cells = @(0) }
    @{ id = 'table-header'; checks = @('table', 'running-header'); stem = 'a4'; root = $AuthoringDirectory; pages = 2; tables = @(0, 1); cells = @(0, 4) }
    @{ id = 'picture'; checks = @('inline-picture'); stem = 'picture'; root = $AssetDirectory; pages = 1; tables = @(0); cells = @(0) }
    @{ id = 'indent'; checks = @('first-line-indent'); stem = 'indent'; root = $AssetDirectory; pages = 2; tables = @(0, 1); cells = @(0, 4) }
)
$inputs = @{}
foreach ($case in $index) {
    foreach ($format in 'hwp', 'hwpx') {
        $path = if ($case.id -eq 'indent' -and $format -eq 'hwpx') {
            $IndentHwpx
        } else {
            Join-Path $case.root "$($case.stem).$format"
        }
        $path = (Resolve-Path -LiteralPath $path).ProviderPath
        $inputs["$($case.id)-$format"] = @{ path = $path; sha256 = (Get-Sha256 $path) }
    }
}
if ((Get-Sha256 $Cli) -ne $ExpectedCliSha256) { throw 'Checkpoint CLI hash mismatch.' }
$toolHashes = @{ pdftotext = (Get-Sha256 $PdfToText); pdftoppm = (Get-Sha256 $PdfToPpm) }
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$results = [ordered]@{}
$differences = @()
try {
    foreach ($case in $index) {
        foreach ($format in 'hwp', 'hwpx') {
            $name = "$($case.id)-$format"
            $source = $inputs[$name].path
            $range = if ($case.pages -eq 1) { '1' } else { '1-2' }
            $structure = Invoke-Cli @('inspect', $source, $range)
            if ($structure.format -ne $format -or $structure.page_count -ne $case.pages -or
                $structure.pages.Count -ne $case.pages -or
                ($structure.pages.table_count -join ',') -ne ($case.tables -join ',') -or
                ($structure.pages.table_cell_count -join ',') -ne ($case.cells -join ',')) {
                throw "$name failed the document structure check."
            }
            $pdf = Join-Path $output "$name.pdf"
            $null = Invoke-Cli @('export-pdf', $source, $pdf, $range)
            $pdfHash = Get-Sha256 $pdf
            Invoke-Cli @('export-pdf', $source, $pdf, $range) 1
            if ((Get-Sha256 $pdf) -ne $pdfHash) { throw "$name changed an existing output file." }
            $bbox = Join-Path $output "$name.html"
            & $PdfToText -bbox-layout -enc UTF-8 $pdf $bbox
            if ($LASTEXITCODE -ne 0) { throw "$name Poppler text extraction failed." }
            [xml]$layout = Get-Content -LiteralPath $bbox -Raw -Encoding utf8
            $pages = $layout.SelectNodes('//*[local-name()="page"]')
            if ($pages.Count -ne $case.pages) { throw "$name PDF page count differs." }
            foreach ($page in $pages) {
                if ([math]::Abs([double]$page.width - 595.28) -gt 0.05 -or
                    [math]::Abs([double]$page.height - 841.86) -gt 0.05) {
                    throw "$name expected portrait A4."
                }
            }
            $result = [ordered]@{
                status = 'PASS'
                checks = $case.checks
                sourceSha256 = $inputs[$name].sha256
                pdfSha256 = $pdfHash
                pages = $case.pages
                existingOutputPreserved = $true
            }
            if ($case.id -in 'table-header', 'indent') {
                $pageOne = $pages[0].SelectNodes('.//*[local-name()="word"]')
                $pageTwo = $pages[1].SelectNodes('.//*[local-name()="word"]')
                $title = @($pageOne | Where-Object InnerText -ceq 'Alpha')
                if ($title.Count -ne 1 -or
                    @($pageOne | Where-Object InnerText -ceq 'Bravo').Count -ne 1 -or
                    @($pageTwo | Where-Object InnerText -ceq 'Bravo').Count -ne 1) {
                    throw "$name title or running header was lost."
                }
                foreach ($marker in 'Charlie', 'Delta', 'Echo', 'Foxtrot') {
                    if (@($pageTwo | Where-Object InnerText -ceq $marker).Count -ne 1) {
                        throw "$name table marker $marker was lost."
                    }
                }
                $result.titleAlphaXPt = [double]$title[0].xMin
                if ($case.id -eq 'indent') {
                    $shift = $result.titleAlphaXPt - $results["table-header-$format"].titleAlphaXPt
                    $result.expectedFirstLineShiftPt = 24.0
                    $result.firstLineShiftPt = $shift
                    if ([math]::Abs($shift - 24.0) -gt 0.1) {
                        $result.status = 'FAIL'
                        $differences += "$name first-line shift is $shift pt; expected 24 pt."
                    }
                }
            } else {
                if ($pages[0].SelectNodes('.//*[local-name()="word"]').Count -ne 0) {
                    throw "$name expected no selectable text."
                }
                $prefix = Join-Path $output $name
                & $PdfToPpm -png -r 96 -singlefile $pdf $prefix
                if ($LASTEXITCODE -ne 0) { throw "$name rasterization failed." }
                $result.pngSha256 = Get-Sha256 "$prefix.png"
                if ($case.id -eq 'picture' -and $result.pngSha256 -eq $results["blank-$format"].pngSha256) {
                    throw "$name rendered as a blank page."
                }
            }
            $results[$name] = $result
        }
        if ($case.id -in 'picture', 'blank' -and
            $results["$($case.id)-hwp"].pngSha256 -ne $results["$($case.id)-hwpx"].pngSha256) {
            throw "$($case.id) raster differs across formats."
        }
    }
} finally {
    foreach ($inputFile in $inputs.Values) {
        if ((Get-Sha256 $inputFile.path) -ne $inputFile.sha256) { throw 'A corpus source file changed.' }
    }
    if ((Get-Sha256 $Cli) -ne $ExpectedCliSha256) { throw 'The checkpoint binary changed.' }
}
[ordered]@{
    status = if ($differences.Count) { 'AUTOMATED_FAIL' } else { 'AUTOMATED_PASS' }
    checkpointCliSha256 = $ExpectedCliSha256.ToUpperInvariant()
    popplerSha256 = $toolHashes
    cases = $results
    differences = $differences
    sourcesPreserved = $true
    manualChecks = [ordered]@{
        hancom2024EditAndSave = 'NOT_RUN'
        screenReaderAndIme = 'NOT_RUN'
        realAgentAccounts = 'NOT_RUN'
        physicalPrinting = 'NOT_RUN'
        offlineCleanInstallation = 'NOT_RUN'
        finalIntegratedBuild = 'NOT_RUN'
    }
} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $output 'release-corpus.json') -Encoding utf8
if ($differences.Count) { throw ($differences -join [Environment]::NewLine) }
