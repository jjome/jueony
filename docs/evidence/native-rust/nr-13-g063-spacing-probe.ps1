param([string]$SampleDir = 'build/g063-two-paragraph', [string]$Output = 'build/g063-spacing')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
New-Item -ItemType Directory -Force $Output | Out-Null

function Read-Section($zip) {
    $entry = $zip.GetEntry('Contents/section0.xml')
    $reader = [IO.StreamReader]::new($entry.Open())
    try { $reader.ReadToEnd() } finally { $reader.Dispose() }
}

$source = [IO.Compression.ZipFile]::OpenRead((Resolve-Path "$SampleDir/two-paragraph-source.hwpx"))
try { [xml]$sourceXml = Read-Section $source } finally { $source.Dispose() }
$sourceParagraphs = $sourceXml.DocumentElement.SelectNodes("*[local-name()='p']")
foreach ($variant in @('without-first', 'without-second', 'without-both', 'source-with-rows')) {
    $input = if ($variant -eq 'source-with-rows') { 'source' } else { 'composed' }
    $file = Join-Path $Output "$variant.hwpx"
    Copy-Item -LiteralPath "$SampleDir/two-paragraph-$input.hwpx" -Destination $file -Force
    $zip = [IO.Compression.ZipFile]::Open((Resolve-Path $file), [IO.Compression.ZipArchiveMode]::Update)
    try {
        [xml]$xml = Read-Section $zip
        $paragraphs = $xml.DocumentElement.SelectNodes("*[local-name()='p']")
        if ($variant -eq 'source-with-rows') {
            $composed = [IO.Compression.ZipFile]::OpenRead((Resolve-Path "$SampleDir/two-paragraph-composed.hwpx"))
            try { [xml]$from = Read-Section $composed } finally { $composed.Dispose() }
            $fromParagraphs = $from.DocumentElement.SelectNodes("*[local-name()='p']")
            foreach ($i in 1,2) {
                if ($sourceParagraphs[$i].SelectSingleNode("*[local-name()='linesegarray']")) {
                    throw 'source unexpectedly has stored rows'
                }
                $row = $fromParagraphs[$i+3].SelectSingleNode("*[local-name()='linesegarray']")
                if (!$row) {throw 'stored row missing'}
                $null = $paragraphs[$i].AppendChild($xml.ImportNode($row, $true))
            }
        } else {
            $indices = switch ($variant) {
                'without-first' { 4 }
                'without-second' { 5 }
                default { 4; 5 }
            }
            foreach ($i in $indices) {
                $row = $paragraphs[$i].SelectSingleNode("*[local-name()='linesegarray']")
                if (!$row) {throw 'stored row missing'}
                $null = $paragraphs[$i].RemoveChild($row)
            }
        }
        $zip.GetEntry('Contents/section0.xml').Delete()
        $writer = [IO.StreamWriter]::new($zip.CreateEntry('Contents/section0.xml').Open())
        try { $writer.Write($xml.OuterXml) } finally { $writer.Dispose() }
    } finally { $zip.Dispose() }
}
