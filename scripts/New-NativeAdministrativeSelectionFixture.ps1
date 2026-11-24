#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Output,
    [string]$Fixture = "$PSScriptRoot/../apps/editor-native/tests/fixtures/nr17-merged-ltr.hwpx"
)
$ErrorActionPreference = 'Stop'
[IO.File]::Copy((Resolve-Path -LiteralPath $Fixture).Path, [IO.Path]::GetFullPath($Output))
$zip = [IO.Compression.ZipFile]::Open([IO.Path]::GetFullPath($Output), 'Update')
try {
    $entry = $zip.GetEntry('Contents/section0.xml')
    $reader = [IO.StreamReader]::new($entry.Open())
    try { [xml]$xml = $reader.ReadToEnd() } finally { $reader.Dispose() }
    $entry.Delete()
    $ns = [Xml.XmlNamespaceManager]::new($xml.NameTable)
    $ns.AddNamespace('hp', 'http://www.hancom.co.kr/hwpml/2011/paragraph')
    $table = $xml.SelectSingleNode('//hp:tbl', $ns)
    $rows = $table.SelectNodes('hp:tr', $ns)
    $merged = $rows[0]
    $ordinary = $rows[1]
    $oneCellParagraph = $table.ParentNode.ParentNode.CloneNode($true)
    $oneCellParagraph.SetAttribute('id', '40')
    $oneCellTable = $oneCellParagraph.SelectSingleNode('.//hp:tbl', $ns)
    $oneCellTable.SetAttribute('id', '2')
    $oneCellTable.SetAttribute('rowCnt', '1')
    $oneCellTable.SetAttribute('colCnt', '1')
    foreach ($row in @($oneCellTable.SelectNodes('hp:tr', $ns))) { [void]$oneCellTable.RemoveChild($row) }
    $oneRow = $ordinary.CloneNode($true)
    [void]$oneRow.RemoveChild($oneRow.LastChild)
    $oneRow.SelectSingleNode('.//hp:cellAddr', $ns).SetAttribute('rowAddr', '0')
    $oneRow.SelectSingleNode('.//hp:t', $ns).InnerText = '원래한칸'
    $oneCellTable.SelectSingleNode('hp:sz', $ns).SetAttribute('width', '9000')
    [void]$oneCellTable.AppendChild($oneRow)

    $table.SetAttribute('rowCnt', '6')
    $ordinary.SelectNodes('hp:tc/hp:cellAddr', $ns) | ForEach-Object { $_.SetAttribute('rowAddr', '5') }
    for ($row = 0; $row -lt 5; $row++) {
        $copy = $merged.CloneNode($true)
        $copy.SelectSingleNode('.//hp:cellAddr', $ns).SetAttribute('rowAddr', [string]$row)
        $copy.SelectSingleNode('.//hp:t', $ns).InnerText = "병합$row"
        [void]$table.InsertBefore($copy, $ordinary)
    }
    [void]$table.RemoveChild($merged)
    [void]$xml.DocumentElement.AppendChild($oneCellParagraph)
    $writer = [IO.StreamWriter]::new($zip.CreateEntry('Contents/section0.xml').Open(), [Text.UTF8Encoding]::new($false))
    try { $xml.Save($writer) } finally { $writer.Dispose() }
} finally { $zip.Dispose() }
