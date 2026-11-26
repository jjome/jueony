param([Parameter(Mandatory)][string]$OutputPath)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$repo = Join-Path $PSScriptRoot '../..'
$source = Join-Path $repo 'apps/editor-native/tests/fixtures/nr17-page-overlap.hwpx'
$sourceArchive = [IO.Compression.ZipFile]::OpenRead($source)
$file = [IO.File]::Open($OutputPath, [IO.FileMode]::CreateNew)
$archive = [IO.Compression.ZipArchive]::new($file, [IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($item in $sourceArchive.Entries) {
        $entry = $archive.CreateEntry($item.FullName, [IO.Compression.CompressionLevel]::NoCompression)
        $entry.LastWriteTime = [DateTimeOffset]::new(2000, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
        $reader = $item.Open()
        $writer = $entry.Open()
        try {
            if ($item.FullName -ne 'Contents/section0.xml') {
                $reader.CopyTo($writer)
                continue
            }
            $utf8 = [Text.UTF8Encoding]::new($false)
            $xml = [IO.StreamReader]::new($reader, $utf8).ReadToEnd()
            $tables = [regex]::new('<hp:tbl\b.*?</hp:tbl>', 'Singleline')
            $cell = [regex]::new('<hp:tc\b.*?</hp:tc>', 'Singleline')
            $run = [regex]::new('<hp:run\b[^>]*>.*?</hp:run>', 'Singleline')
            $spans = @(foreach ($table in ($tables.Matches($xml) | Select-Object -First 2)) {
                $cells = $cell.Matches($table.Value)
                if ($cells.Count -ne 4) { throw 'Unexpected source table cell count' }
                foreach ($match in $cells) {
                    $first = $run.Match($match.Value)
                    if (!$first.Success) { throw 'Missing source cell text run' }
                    @{ Start = $table.Index + $match.Index + $first.Index; Length = $first.Length }
                }
            })
            if ($spans.Count -ne 8 -or [regex]::Matches($xml, 'vertOffset="70000"').Count -ne 2) {
                throw 'Unexpected source overlap fixture'
            }
            for ($i = $spans.Count - 1; $i -ge 0; $i--) {
                $field = '<hp:run charPrIDRef="0"><hp:ctrl><hp:fieldBegin id="{0}" type="CLICK_HERE" name="합성" editable="1" dirty="1"><hp:parameters cnt="1" name=""><hp:stringParam name="Command">Clickhere:set:44:Direction:wstring:2:입력 HelpState:wstring:0:  </hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl><hp:t>가😀나라마바사</hp:t><hp:ctrl><hp:fieldEnd beginIDRef="{0}"/></hp:ctrl></hp:run>' -f (100 + $i)
                $xml = $xml.Remove($spans[$i].Start, $spans[$i].Length).Insert($spans[$i].Start, $field)
            }
            $bytes = $utf8.GetBytes($xml.Replace('vertOffset="70000"', 'vertOffset="24000"'))
            $writer.Write($bytes, 0, $bytes.Length)
        } finally {
            $writer.Dispose()
            $reader.Dispose()
        }
    }
} finally {
    $archive.Dispose()
    $sourceArchive.Dispose()
}
