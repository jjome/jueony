param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference = 'Stop'

function Read-Phase($rows, $name) {
    $selected = @($rows | Select-String -Pattern "^$name index=(\d+) us=(\d+)$")
    if ($selected.Count -ne 73) { throw "Expected 73 records for $name" }
    for ($index = 0; $index -lt $selected.Count; $index++) {
        $match = $selected[$index].Matches[0]
        if ([int]$match.Groups[1].Value -ne $index) { throw "Unexpected source order in $name" }
        [double]$match.Groups[2].Value / 1000
    }
}
function Read-SinglePhase($rows, $name) {
    $selected = @($rows | Select-String -Pattern "^$($name)_us=(\d+)$")
    if ($selected.Count -ne 1) { throw "Expected exactly one record for $name" }
    [double]$selected[0].Matches[0].Groups[1].Value / 1000
}
foreach ($format in 'hwp','hwpx') {
    $prep = Get-Content -LiteralPath "$Directory/73-$format-prepare.err"
    foreach ($mode in 2,4) {
        $rows = Get-Content -LiteralPath "$Directory/73-$format-$mode.err"
        $raster = @(Read-Phase $rows 'page_raster')
        $convert = @(Read-Phase $rows 'rgb_convert')
        $deflate = @(Read-Phase $rows 'deflate')
        $sheets = for ($start = 0; $start -lt 73; $start += $mode) {
            $end = [Math]::Min($start + $mode - 1, 72)
            ($raster[$start..$end] | Measure-Object -Sum).Sum
        }
        $sorted = @($sheets | Sort-Object)
        [pscustomobject]@{
            format = $format
            up = $mode
            source_pdf_ms = Read-SinglePhase $prep 'source_pdf_prepare'
            pdf_load_ms = Read-SinglePhase $rows 'pdf_load'
            raster_ms = ($raster | Measure-Object -Sum).Sum
            sheet_raster_p50_ms = $sorted[[int][Math]::Ceiling($sorted.Count * 0.5)-1]
            sheet_raster_p95_ms = $sorted[[int][Math]::Ceiling($sorted.Count * 0.95)-1]
            rgb_ms = ($convert | Measure-Object -Sum).Sum
            deflate_ms = ($deflate | Measure-Object -Sum).Sum
            write_verify_ms = Read-SinglePhase $rows 'file_write_verify'
        }
    }
}
