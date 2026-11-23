#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$CaseDirectory,
    [Parameter(Mandatory)][string]$Cli,
    [Parameter(Mandatory)][string]$PdfInfo,
    [Parameter(Mandatory)][string]$PdfToText,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$cases = (Resolve-Path -LiteralPath $CaseDirectory).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -Type Directory -Path $OutputDirectory).FullName
$fingerprints = @{}
foreach ($file in Get-ChildItem -LiteralPath $cases -File) {
    $fingerprints[$file.Name] = (Get-FileHash -LiteralPath $file.FullName).Hash
}
$cliHash = (Get-FileHash -LiteralPath $Cli).Hash
$textEvidence = @()
$tableEvidence = @()
try {
    foreach ($format in 'hwp', 'hwpx') {
        foreach ($phase in 'before', 'after') {
            $pdf = Join-Path $cases "page-$phase-$format.pdf"
            $expectedPages = if ($phase -eq 'before') { 1 } else { 2 }
            $info = & $PdfInfo $pdf
            if ($LASTEXITCODE -or !($info -match "^Pages:\s+$expectedPages\s*$")) {
                throw "Unexpected PDF page count in $format $phase."
            }
            foreach ($page in 1..$expectedPages) {
                $textPath = Join-Path $output "page-$phase-$format-$page.txt"
                & $PdfToText -f $page -l $page -enc UTF-8 -layout $pdf $textPath
                if ($LASTEXITCODE) { throw "Could not read text in $format $phase page $page." }
                $text = (Get-Content -LiteralPath $textPath -Raw -Encoding utf8).Trim()
                $pattern = if ($phase -eq 'before') { '^앞쪽\s+Alpha\s*다음쪽\s+Bravo$' }
                    elseif ($page -eq 1) { '^앞쪽\s+Alpha$' }
                    else { '^다음쪽\s+Bravo$' }
                if ($text -cnotmatch $pattern) { throw "Unexpected text in $format $phase page $page." }
                $textEvidence += @{ format = $format; phase = $phase; page = $page; text = $text }
            }
        }
        foreach ($phase in 'source', 'merged', 'split') {
            $file = Join-Path $cases "table-$phase.$format"
            $expectedDirect = if ($phase -eq 'merged') { 2 } else { 4 }
            $result = & $Cli inspect $file 1
            if ($LASTEXITCODE) { throw "Could not inspect $format $phase table." }
            $report = $result | ConvertFrom-Json
            if ($report.format -ne $format -or $report.page_count -ne 1 -or
                $report.pages[0].table_count -ne 1 -or $report.pages[0].table_cell_count -ne $expectedDirect) {
                throw "Unexpected direct table structure in $format $phase."
            }
            $entry = @{ format = $format; phase = $phase; directCells = $expectedDirect }
            if ($format -eq 'hwpx') {
                $zip = [IO.Compression.ZipFile]::OpenRead($file)
                try {
                    $reader = [IO.StreamReader]::new($zip.GetEntry('Contents/section0.xml').Open())
                    try { [xml]$section = $reader.ReadToEnd() } finally { $reader.Dispose() }
                    $spans = @($section.SelectNodes('//*[local-name()="cellSpan"]') |
                        ForEach-Object { "$($_.colSpan)x$($_.rowSpan)" })
                    $expectedSpans = if ($phase -eq 'merged') { '2x1,1x1,1x1' } else { '1x1,1x1,1x1,1x1' }
                    if (($spans -join ',') -ne $expectedSpans) { throw "Unexpected XML spans in $phase HWPX." }
                    $entry.packageSpans = $spans
                } finally {
                    $zip.Dispose()
                }
            }
            $tableEvidence += $entry
        }
    }
} finally {
    foreach ($name in $fingerprints.Keys) {
        if ((Get-FileHash -LiteralPath (Join-Path $cases $name)).Hash -ne $fingerprints[$name]) {
            throw "Verification changed $name."
        }
    }
    if ((Get-FileHash -LiteralPath $Cli).Hash -ne $cliHash) { throw 'CLI binary changed.' }
}
[ordered]@{
    status = 'AUTOMATED_PASS'
    cliSha256 = $cliHash
    artifactsPreserved = $true
    artifactSha256 = $fingerprints
    pages = $textEvidence
    tables = $tableEvidence
    manualChecks = @{ hancom2024 = 'NOT_RUN'; desktopUiAndIme = 'NOT_RUN'; finalRelease = 'NOT_RUN' }
} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $output 'checkpoint-edits.json') -Encoding utf8
