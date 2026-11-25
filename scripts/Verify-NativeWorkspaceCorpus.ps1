#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$DocumentCli,
    [Parameter(Mandatory)][string]$DocumentCliSha256,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$cli = (Resolve-Path -LiteralPath $DocumentCli).Path
if ((Get-FileHash -LiteralPath $cli).Hash -ne $DocumentCliSha256) { throw 'Document CLI SHA-256 differs.' }
$destination = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $destination) { throw 'Choose a new output directory.' }

$service = Join-Path $repo 'fixtures/rag-evaluation/workspace-service'
$other = Join-Path $repo 'fixtures/rag-evaluation/workspace-other'
$seed = Join-Path $repo 'apps/editor-native/tests/fixtures/narrow-table.hwpx'
$reference = Join-Path $service 'service-budget-2026-v2.hwp'
$foreign = Join-Path $other 'other-budget-2026.hwpx'
$protected = @(Get-FileHash -LiteralPath $seed,$reference,$foreign)
$root = (New-Item -ItemType Directory -Path $destination).FullName
$workA = Join-Path $root 'workspace-a'
$workB = Join-Path $root 'workspace-b'
$working = Join-Path $workA 'working'
$copies = Join-Path $workA 'allowed-copies'
$versions = Join-Path $root 'version-inputs'
$external = Join-Path $root 'external'
$linked = Join-Path $external 'initial'
$relocated = Join-Path $external 'relocated'
$foreignDir = Join-Path $external 'other-workspace'
$null = New-Item -ItemType Directory -Path $working,$copies,$workB,$versions,$linked,$relocated,$foreignDir

function Read-Section([string]$Path) {
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $reader = [IO.StreamReader]::new($zip.GetEntry('Contents/section0.xml').Open())
        try { [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $zip.Dispose() }
}

function Get-BudgetCell([xml]$Section) {
    $tables = $Section.SelectNodes("//*[local-name()='tbl']")
    if ($tables.Count -ne 1) { throw 'Expected exactly one budget table.' }
    $cells = $tables[0].SelectNodes("./*[local-name()='tr']/*[local-name()='tc']")
    if ($cells.Count -ne 4) { throw 'Expected a two-row, two-column budget table.' }
    $address = "./*[local-name()='cellAddr' and @rowAddr='1' and @colAddr='1']"
    $target = @($cells | Where-Object { $_.SelectSingleNode($address) })
    $label = $tables[0].SelectSingleNode(".//*[local-name()='tc'][*[local-name()='cellAddr' and @rowAddr='1' and @colAddr='0']]")
    if ($target.Count -ne 1 -or !$label) { throw 'Budget cell address or row label differs.' }
    $text = $target[0].SelectNodes(".//*[local-name()='t']")
    if ($text.Count -ne 1) { throw 'Expected one text run in the target budget cell.' }
    [pscustomobject]@{ Value=$text[0]; Label=$label.SelectSingleNode(".//*[local-name()='t']") }
}

function Write-BudgetVariant([string]$Path,[string]$Amount) {
    [IO.File]::Copy($seed,$Path)
    $xml = Read-Section $Path
    $cell = Get-BudgetCell $xml
    if ($cell.Value.InnerText -cne '표😀서식') { throw 'Unexpected seed value.' }
    $cell.Label.InnerText = '장비비'
    $cell.Value.InnerText = $Amount
    $zip = [IO.Compression.ZipFile]::Open($Path,[IO.Compression.ZipArchiveMode]::Update)
    try {
        $zip.GetEntry('Contents/section0.xml').Delete()
        $stream = $zip.CreateEntry('Contents/section0.xml').Open()
        try { $xml.Save($stream) } finally { $stream.Dispose() }
    } finally { $zip.Dispose() }
}

function Invoke-DocCli([string[]]$Arguments) {
    $result = & $cli @Arguments 2>&1
    if ($LASTEXITCODE) { throw "Document CLI failed: $($Arguments[0]) ($LASTEXITCODE): $($result -join ' ')" }
    $result | ConvertFrom-Json
}

function Test-BudgetDocument([string]$Path,[string]$Format,[string]$Amount) {
    $report = Invoke-DocCli @('inspect',$Path,'1')
    if ($report.format -cne $Format -or $report.page_count -ne 1 -or
        $report.pages[0].table_count -ne 1 -or $report.pages[0].table_cell_count -ne 4) {
        throw "Unexpected document geometry: $Path"
    }
    $inspection = $Path
    if ($Format -eq 'hwp') {
        $inspection = Join-Path $versions "$([IO.Path]::GetFileNameWithoutExtension($Path)).inspection.hwpx"
        $null = Invoke-DocCli @('convert',$Path,$inspection)
    }
    $section = Read-Section $inspection
    $cell = Get-BudgetCell $section
    if ($cell.Value.InnerText -cne $Amount -or $cell.Label.InnerText -cne '장비비') { throw "Unexpected budget amount at row 2, column 2: $Path" }
    # Compare the rest of the budget table across the versions without relying on package bytes.
    $cell.Value.InnerText = ''
    $table = $section.SelectSingleNode("//*[local-name()='tbl']")
    $neighbors = @($table.SelectNodes("./*[local-name()='tr']/*[local-name()='tc']") | ForEach-Object InnerText)
    [pscustomobject]@{ Path=$Path; Sha256=(Get-FileHash -LiteralPath $Path).Hash; Neighbors=$neighbors }
}

$submittedHwpx = Join-Path $versions 'submitted.hwpx'
$currentHwpx = Join-Path $working 'budget.hwpx'
Write-BudgetVariant $submittedHwpx '12,000,000원'
Write-BudgetVariant $currentHwpx '14,500,000원'
$documents = foreach ($format in 'hwpx','hwp') {
    $submitted = Join-Path $versions "submitted.$format"
    $current = Join-Path $working "budget.$format"
    if ($format -eq 'hwp') {
        $null = Invoke-DocCli @('convert',$submittedHwpx,$submitted)
        $null = Invoke-DocCli @('convert',$currentHwpx,$current)
    }
    $old = Test-BudgetDocument $submitted $format '12,000,000원'
    $new = Test-BudgetDocument $current $format '14,500,000원'
    if (($old.Neighbors | ConvertTo-Json -Compress) -cne ($new.Neighbors | ConvertTo-Json -Compress) -or
        $old.Sha256 -eq $new.Sha256) { throw "Unexpected neighboring cell change or identical version hashes: $format" }
    [ordered]@{ format=$format; submitted=$old.Path; submittedSha256=$old.Sha256; current=$new.Path; currentSha256=$new.Sha256 }
}
$initialRef = Join-Path $linked 'linked-budget.hwp'
$movedRef = Join-Path $relocated 'linked-budget.hwp'
$otherRef = Join-Path $foreignDir 'other-budget.hwpx'
[IO.File]::Copy($reference,$initialRef)
[IO.File]::Copy($foreign,$otherRef)
$refHash = (Get-FileHash -LiteralPath $initialRef).Hash
$otherHash = (Get-FileHash -LiteralPath $otherRef).Hash
if ($refHash -ne $protected[1].Hash -or $otherHash -ne $protected[2].Hash -or $refHash -eq $otherHash -or
    (Test-Path -LiteralPath $movedRef)) { throw 'Reference fixture state differs.' }
foreach ($file in $protected) {
    if ((Get-FileHash -LiteralPath $file.Path).Hash -ne $file.Hash) { throw "Repository input changed: $($file.Path)" }
}

$manifest = [ordered]@{
    schema=1
    scope='NR-26 synthetic input checks'
    cliSha256=$DocumentCliSha256
    seedSha256=$protected[0].Hash
    documents=@($documents)
    comparison=[ordered]@{ versionName='결재 제출본'; section=1; page=1; row=2; column=2; label='장비비'; old='12,000,000원'; current='14,500,000원' }
    references=[ordered]@{ workspaceARoot=$workA; workspaceBRoot=$workB; initial=$initialRef; relocated=$movedRef; sha256=$refHash; workspaceBOnly=$otherRef; workspaceBOnlySha256=$otherHash }
    protection=[ordered]@{ ancestor=$working; allowedCopies=$copies; armAfter='prepare restore or edit'; expected='reject mutation; preserve current file and history; permit copy outside protected folder' }
    checks=[ordered]@{ input='PASS'; reconnect='NOT_RUN'; workspaceIsolation='NOT_RUN'; namedVersionAndCellNavigation='NOT_RUN'; lateProtection='NOT_RUN'; release='NOT_RUN' }
}
$manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $root 'corpus.json') -Encoding utf8NoBOM
$manifest | ConvertTo-Json -Depth 6
