#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$CorpusDirectory,
    [Parameter(Mandatory)][string]$PdfInfo,
    [Parameter(Mandatory)][string]$PdfToText,
    [Parameter(Mandatory)][string]$PdfToPpm,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$corpus = (Resolve-Path -LiteralPath $CorpusDirectory).ProviderPath
$toolHashes = [ordered]@{
    pdfinfo = (Get-FileHash -LiteralPath $PdfInfo).Hash
    pdftotext = (Get-FileHash -LiteralPath $PdfToText).Hash
    pdftoppm = (Get-FileHash -LiteralPath $PdfToPpm).Hash
}
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$header = '출시 검수 머리말 Bravo'
$title = '출시 검수 본문 Alpha'
$cells = @('항목 Charlie', '결과 Delta', '저장 Echo', '확인 Foxtrot')

function Read-Page($pdf, $page, $prefix) {
    $info = (& $PdfInfo -box -f $page -l $page $pdf | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "pdfinfo failed for $pdf page $page" }
    $info | Set-Content -LiteralPath "$prefix.info.txt"
    $box = [regex]::Match($info, '(?m)^Page\s+\d+\s+MediaBox:\s+0\.00\s+0\.00\s+(?<w>\d+\.\d+)\s+(?<h>\d+\.\d+)[ \t]*\r?$')
    if ($info -notmatch '(?m)^Pages:\s+2\s*$' -or !$box.Success -or
        [math]::Abs([double]$box.Groups['w'].Value - 595.28) -gt 0.05 -or
        [math]::Abs([double]$box.Groups['h'].Value - 841.86) -gt 0.05) {
        throw "Expected two portrait A4 PDF pages in $pdf."
    }
    & $PdfToText -f $page -l $page -layout -nopgbrk -enc UTF-8 $pdf "$prefix.txt"
    if ($LASTEXITCODE -ne 0) { throw "pdftotext failed for $pdf page $page" }
    & $PdfToPpm -f $page -l $page -r 96 -png -singlefile $pdf $prefix
    if ($LASTEXITCODE -ne 0) { throw "pdftoppm failed for $pdf page $page" }
    Get-Content -LiteralPath "$prefix.txt" -Encoding utf8 -Raw
}

$files = @('a4.hwp', 'a4.hwpx', 'a4-hwp.pdf', 'a4-hwpx.pdf')
$hashes = [ordered]@{}
foreach ($file in $files) {
    $hashes[$file] = (Get-FileHash -LiteralPath (Join-Path $corpus $file)).Hash
}
$baselineText = @{}
$baselineImages = @{}
$pageBreak = @{}
foreach ($format in @('hwp', 'hwpx')) {
    $pdf = Join-Path $corpus "a4-$format.pdf"
    $bodyNumbers = @()
    foreach ($page in 1..2) {
        $prefix = Join-Path $output "$format-$page"
        $text = (Read-Page $pdf $page $prefix).Replace("`r`n", "`n")
        $compactText = [regex]::Replace($text, '\s+', ' ').Trim()
        if ([regex]::Matches($compactText, [regex]::Escape($header)).Count -ne 1 -or
            !$compactText.StartsWith($header, [StringComparison]::Ordinal) -or
            $compactText.Contains($title) -ne ($page -eq 1)) {
            throw "$format page ${page}: expected running header and first-page body title."
        }
        $numbers = @([regex]::Matches($compactText, '본문 (\d{2}) 문서 배치 확인') | ForEach-Object { [int]$_.Groups[1].Value })
        if (!$numbers.Count) { throw "$format page ${page}: no body paragraphs." }
        $bodyNumbers += $numbers
        if ($page -eq 1) { $pageBreak[$format] = $numbers[-1] }
        foreach ($cell in $cells) {
            $expectedCount = if ($page -eq 2) { 1 } else { 0 }
            if ([regex]::Matches($compactText, [regex]::Escape($cell)).Count -ne $expectedCount) {
                throw "$format page ${page}: unexpected occurrence count for $cell."
            }
        }
        $imageHash = (Get-FileHash -LiteralPath "$prefix.png").Hash
        if ($format -eq 'hwp') {
            $baselineText[$page] = $text
            $baselineImages[$page] = $imageHash
        } elseif ($text -cne $baselineText[$page] -or $imageHash -ne $baselineImages[$page]) {
            throw "The HWP and HWPX PDF outputs differ on page $page. See the extracted text and PNGs."
        }
    }
    if (($bodyNumbers -join ',') -ne ((1..44) -join ',')) { throw "$format body sequence differs." }
}
foreach ($file in $files) {
    if ((Get-FileHash -LiteralPath (Join-Path $corpus $file)).Hash -ne $hashes[$file]) {
        throw "Corpus file changed during verification: $file"
    }
}
[ordered]@{
    status = 'AUTOMATED_PASS'
    popplerSha256 = $toolHashes
    corpusSha256 = $hashes
    pageOneLastBodyParagraph = $pageBreak
    pagePngSha256 = [ordered]@{ '1' = $baselineImages[1]; '2' = $baselineImages[2] }
} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $output 'authoring-pair.json') -Encoding utf8
