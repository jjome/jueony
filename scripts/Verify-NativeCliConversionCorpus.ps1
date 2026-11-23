#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Cli,
    [Parameter(Mandatory)][string]$FillDirectory,
    [Parameter(Mandatory)][string]$CaretDirectory,
    [Parameter(Mandatory)][string]$PdfToText,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$cli = (Resolve-Path -LiteralPath $Cli).ProviderPath
$fill = (Resolve-Path -LiteralPath $FillDirectory).ProviderPath
$caret = (Resolve-Path -LiteralPath $CaretDirectory).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName

function Hash([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash }
function Invoke-Doc([string[]]$Arguments, [int]$ExpectedExit = 0) {
    $stdout = & $cli @Arguments 2>> "$output/cli.stderr.log"
    if ($LASTEXITCODE -ne $ExpectedExit) { throw "Unexpected exit $LASTEXITCODE for $($Arguments[0]); expected $ExpectedExit." }
    if ($ExpectedExit -eq 0) { $stdout -join "`n" }
}

function Read-Audit([string]$File, [string]$Format, [string[]]$Markers) {
    $raw = Invoke-Doc @('audit', $File, '1')
    $audit = $raw | ConvertFrom-Json
    if ($audit.source_format -ne $Format -or $audit.first_page -ne 1 -or $audit.last_page -ne 1 -or
        $audit.truncated -or $audit.overlap_scan_limited -or $audit.projected_cell_scan_limited -or
        $audit.projected_cell_issues -isnot [array] -or $raw.Contains([IO.Path]::GetFileName($File))) {
        throw "Audit contract mismatch for $File."
    }
    foreach ($marker in $Markers) {
        $literal = if ($marker -match '^[0-9]+$') { '"' + $marker + '"' } else { $marker }
        if ($raw.Contains($literal)) { throw 'Audit exposed a synthetic text marker.' }
    }
    $raw
}

$cases = @(
    @{ id = 'integer'; root = $fill; stem = 'FillTableIntegers-output'; markers = @('007', '010', '013', '보존') }
    @{ id = 'date'; root = $fill; stem = 'FillTableDatesMonthly-output'; markers = @('2024-01-31', '2024-02-29', '2024-03-31', '보존') }
    @{ id = 'nested'; root = $caret; stem = 'nested'; markers = @('표 앞', '표 뒤') }
)
$tracked = @{}
$tracked[$cli] = Hash $cli
foreach ($file in Get-ChildItem -LiteralPath $fill,$caret -File | Where-Object Extension -in '.hwp','.hwpx') {
    $tracked[$file.FullName] = Hash $file.FullName
}
$results = @()
try {
    foreach ($case in $cases) {
        foreach ($format in 'hwp', 'hwpx') {
            $opposite = if ($format -eq 'hwp') { 'hwpx' } else { 'hwp' }
            $name = "$($case.id)-$format"
            $source = Join-Path $case.root "$($case.stem).$format"
            $target = Join-Path $output "$name.$opposite"
            $converted = Invoke-Doc @('convert', $source, $target) | ConvertFrom-Json
            if ($converted.format -ne $opposite -or $converted.source_format -ne $format) { throw "$name conversion report differs." }
            $tracked[$target] = Hash $target
            Invoke-Doc @('convert', $source, $target) 1
            Invoke-Doc @('convert', $source, $source) 1
            Invoke-Doc @('audit', $source, '0') 2

            $bad = Join-Path $output "$name-corrupt.$format"
            Set-Content -LiteralPath $bad -Value 'invalid synthetic input' -NoNewline -Encoding utf8
            $tracked[$bad] = Hash $bad
            $unused = Join-Path $output "$name-uncreated.$opposite"
            Invoke-Doc @('convert', $bad, $unused) 1
            Invoke-Doc @('convert', $bad, $target) 1
            if (Test-Path -LiteralPath $unused) { throw "$name invalid source created a target." }

            $sourceAudit = Read-Audit $source $format $case.markers
            $targetAudit = Read-Audit $target $opposite $case.markers
            if ($case.id -eq 'nested') {
                if ($targetAudit -cne (Read-Audit $target $opposite $case.markers)) {
                    throw "$name projected audit changed between repeated reads."
                }
                foreach ($audit in @($sourceAudit, $targetAudit)) {
                    $owned = ($audit | ConvertFrom-Json).projected_cell_issues | Where-Object {
                        $_.kind -eq 'text_outside_cell' -and $_.cell.table.ancestors.Count -eq 2
                    }
                    if (!$owned) { throw "$name lost the depth-two projected overflow evidence." }
                }
            }
            $sourceAudit | Set-Content -LiteralPath "$output/$name-source-audit.json"
            $targetAudit | Set-Content -LiteralPath "$output/$name-target-audit.json"
            $pdf = Join-Path $output "$name.pdf"
            $null = Invoke-Doc @('export-pdf', $target, $pdf, '1')
            & $PdfToText -f 1 -l 1 -enc UTF-8 -layout $pdf "$output/$name.txt"
            if ($LASTEXITCODE) { throw "$name Poppler extraction failed." }
            $text = Get-Content -LiteralPath "$output/$name.txt" -Raw -Encoding utf8
            foreach ($marker in $case.markers) {
                if (!$text.Contains($marker)) { throw "$name conversion lost $marker." }
            }
            $results += @{
                name = $name
                inputSha256 = $tracked[$source]
                targetSha256 = $tracked[$target]
                sourceProjectedIssues = ($sourceAudit | ConvertFrom-Json).projected_cell_issues.Count
                targetProjectedIssues = ($targetAudit | ConvertFrom-Json).projected_cell_issues.Count
                pdfSha256 = Hash $pdf
            }
        }
    }
} finally {
    foreach ($file in $tracked.Keys) {
        if ((Hash $file) -ne $tracked[$file]) { throw "File unexpectedly changed: $file" }
    }
}
[ordered]@{
    status = 'AUTOMATED_PASS'
    cliSha256 = $tracked[$cli]
    popplerSha256 = Hash $PdfToText
    filesPreserved = $true
    conversions = $results
    manualChecks = @{ hancom2024 = 'NOT_RUN'; realAccounts = 'NOT_RUN'; physicalPrinting = 'NOT_RUN'; finalRelease = 'NOT_RUN' }
} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath "$output/cli-conversion.json" -Encoding utf8
