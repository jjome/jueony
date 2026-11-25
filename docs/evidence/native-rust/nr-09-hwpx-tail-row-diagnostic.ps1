param(
    [Parameter(Mandatory)]
    [string]$Win32Log
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Read-Section($byteLine) {
    $match = [regex]::Match($byteLine, '^\s*(?:left|right): \[(?<bytes>[0-9, ]+)\]$')
    if (!$match.Success) { throw 'Missing serialized byte array in Win32 assertion.' }
    $bytes = [byte[]]($match.Groups['bytes'].Value.Split(',').Trim())
    $stream = [IO.MemoryStream]::new($bytes)
    $archive = [IO.Compression.ZipArchive]::new($stream)
    try {
        $entry = $archive.GetEntry('Contents/section0.xml')
        if ($null -eq $entry) { throw 'Missing Contents/section0.xml.' }
        $reader = [IO.StreamReader]::new($entry.Open())
        try { return [xml]$reader.ReadToEnd() }
        finally { $reader.Dispose() }
    } finally {
        $archive.Dispose()
        $stream.Dispose()
    }
}

$lines = Get-Content -LiteralPath $Win32Log
$candidate = Read-Section ($lines | Where-Object { $_ -match '^\s*left: \[' } | Select-Object -First 1)
$baseline = Read-Section ($lines | Where-Object { $_ -match '^\s*right: \[' } | Select-Object -First 1)
$query = "/*/*[local-name()='p'][last()]"
$candidateTail = $candidate.SelectSingleNode($query)
$baselineTail = $baseline.SelectSingleNode($query)
$cacheQuery = "*[local-name()='linesegarray']"
if ($null -eq $candidateTail -or $null -eq $baselineTail) { throw 'Missing trailing body paragraph.' }
if ($candidateTail.InnerText -ne '' -or $baselineTail.InnerText -ne '') { throw 'Expected empty trailing paragraphs.' }
$baselineCache = $baselineTail.SelectSingleNode($cacheQuery)
if ($null -ne $candidateTail.SelectSingleNode($cacheQuery) -or $null -eq $baselineCache) {
    throw 'Expected a trailing row cache only in the baseline.'
}
$rows = $baselineCache.SelectNodes("*[local-name()='lineseg']")
if ($rows.Count -ne 1 -or $rows[0].GetAttribute('vertpos') -ne '0') {
    throw 'Expected one baseline row at page-relative vertical position zero.'
}
[void]$baselineTail.RemoveChild($baselineCache)
if ($candidate.OuterXml -cne $baseline.OuterXml) {
    throw 'Section XML also differs outside the trailing row cache.'
}
'PASS: section0.xml differs only by the baseline empty trailing paragraph row at vertpos=0.'
