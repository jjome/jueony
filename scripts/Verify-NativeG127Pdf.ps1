#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Cli,
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][string]$PdfInfo,
    [Parameter(Mandatory)][string]$PdfToText,
    [Parameter(Mandatory)][string]$PdfToPpm
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Directory).Path
function Run-Checked([string]$Tool, [string[]]$Arguments) {
    $lines = & $Tool @Arguments
    if ($LASTEXITCODE) { throw "$Tool exited $LASTEXITCODE" }
    $lines -join "`n"
}
$records = foreach ($stock in 'a4-portrait','a4-landscape','letter-portrait','letter-landscape') {
    $width, $height = switch ($stock) {
        'a4-portrait' { 595.28,841.86 }
        'a4-landscape' { 841.86,595.28 }
        'letter-portrait' { 612.0,792.0 }
        'letter-landscape' { 792.0,612.0 }
    }
    foreach ($ext in 'hwp','hwpx') {
        $source = "$root/$stock.$ext"
        $before = (Get-FileHash -LiteralPath $source).Hash
        $stem = "$root/$stock-$ext"
        $cliPdf = "$stem-cli.pdf"
        $null = Run-Checked $Cli @('export-pdf', $source, $cliPdf)
        foreach ($case in @(
            @{Path=$cliPdf; Pages=1..5},
            @{Path="$stem.pdf"; Pages=1..5},
            @{Path="$stem-preview.pdf"; Pages=3..4}
        )) {
            $pdf = $case.Path
            $pages = @($case.Pages)
            $info = Run-Checked $PdfInfo @('-f','1','-l',[string]$pages.Count,$pdf)
            $sizes = [regex]::Matches($info, '(?m)^Page\s+\d+\s+size:\s+([\d.]+)\s+x\s+([\d.]+) pts')
            if ($sizes.Count -ne $pages.Count -or $info -notmatch "(?m)^Pages:\s+$($pages.Count)\s*$") {
                throw "Wrong page count for $pdf."
            }
            foreach ($size in $sizes) {
                if ([Math]::Abs([double]$size.Groups[1].Value - $width) -gt 0.02 -or
                    [Math]::Abs([double]$size.Groups[2].Value - $height) -gt 0.02) {
                    throw "Wrong paper dimensions for $pdf."
                }
            }
            $text = Run-Checked $PdfToText @('-enc','UTF-8',$pdf,'-')
            $actual = @($text -split '[\n\f]+' | ForEach-Object Trim | Where-Object {$_})
            $expected = @($pages | ForEach-Object {"G127 PAGE $_ " + ('X' * (4 * $_))})
            if (($actual -join '|') -cne ($expected -join '|')) { throw "Unexpected text order in $pdf." }
            [xml]$bbox = Run-Checked $PdfToText @('-bbox','-enc','UTF-8',$pdf,'-')
            $words = $bbox.SelectNodes("//*[local-name()='word']")
            if ($words.Count -ne 4 * $pages.Count) { throw "Unexpected word geometry in $pdf." }
            foreach ($word in $words) {
                if ([double]$word.xMin -lt 80 -or [double]$word.xMax -gt ($width - 80) -or
                    [double]$word.yMin -lt 40 -or [double]$word.yMax -gt ($height - 40)) {
                    throw "Text escaped the synthetic document margins in $pdf."
                }
            }
            Set-Content -LiteralPath "$pdf.info.txt" -Value $info
            Set-Content -LiteralPath "$pdf.text.txt" -Value $actual
            @{file=[IO.Path]::GetFileName($pdf); widthPt=$width; heightPt=$height; labels=$actual}
        }
        $null = Run-Checked $PdfToPpm @('-r','72','-png',"$stem-preview.pdf","$stem-preview")
        if ((Get-FileHash -LiteralPath $source).Hash -ne $before) { throw "$source changed." }
    }
}
[ordered]@{status='PASS'; pdfs=$records} | ConvertTo-Json -Depth 5 |
    Set-Content -LiteralPath "$root/pdf-results.json" -Encoding utf8
