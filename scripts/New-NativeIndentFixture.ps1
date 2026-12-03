#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$SourceHwpx,
    [Parameter(Mandatory)][string]$NewHwpx
)

$ErrorActionPreference = 'Stop'
$source = (Resolve-Path -LiteralPath $SourceHwpx).ProviderPath
if ([IO.Path]::GetExtension($NewHwpx) -ne '.hwpx') { throw 'Use a .hwpx output path.' }
[IO.File]::Copy($source, $PSCmdlet.GetUnresolvedProviderPathFromPSPath($NewHwpx))
$archive = [IO.Compression.ZipFile]::Open($PSCmdlet.GetUnresolvedProviderPathFromPSPath($NewHwpx), 'Update')

function Read-XmlEntry($archive, [string]$name) {
    $reader = [IO.StreamReader]::new($archive.GetEntry($name).Open())
    try {
        # Without PreserveWhitespace, XmlDocument.Save indents the output and puts a line break
        # inside empty elements such as <hh:paraHead></hh:paraHead>. Hangul 2024 reads that as
        # numbering text, saves it with xml:space="preserve" and then cannot reopen its own file.
        $document = [xml]::new()
        $document.PreserveWhitespace = $true
        $document.LoadXml($reader.ReadToEnd())
        $document
    } finally { $reader.Dispose() }
}

function Write-XmlEntry($archive, [string]$name, [xml]$document) {
    $archive.GetEntry($name).Delete()
    $writer = [IO.StreamWriter]::new($archive.CreateEntry($name).Open(), [Text.UTF8Encoding]::new($false))
    try { $document.Save($writer) } finally { $writer.Dispose() }
}

try {
    $header = Read-XmlEntry $archive 'Contents/header.xml'
    $section = Read-XmlEntry $archive 'Contents/section0.xml'
    $namespaces = [Xml.XmlNamespaceManager]::new($header.NameTable)
    $namespaces.AddNamespace('hh', 'http://www.hancom.co.kr/hwpml/2011/head')
    $namespaces.AddNamespace('hc', 'http://www.hancom.co.kr/hwpml/2011/core')
    $styles = $header.SelectNodes('//hh:paraProperties/hh:paraPr', $namespaces)
    $base = $header.SelectSingleNode('//hh:paraProperties/hh:paraPr[@id="0"]', $namespaces)
    $title = $section.SelectSingleNode('/*/*[local-name()="p"][1]')
    $cachedLines = $title.SelectSingleNode('./*[local-name()="linesegarray"]')
    if (!$base -or !$cachedLines -or $title.paraPrIDRef -ne '0' -or
        !$title.InnerText.Contains('출시 검수 본문 Alpha')) {
        throw 'Expected the title paragraph and its default style from the A4 authoring fixture.'
    }
    $style = $base.CloneNode($true)
    $id = 1 + ($styles | ForEach-Object { [int]$_.id } | Measure-Object -Maximum).Maximum
    $style.SetAttribute('id', [string]$id)
    $indents = $style.SelectNodes('.//hc:intent', $namespaces)
    if ($indents.Count -ne 2 -or @($indents | Where-Object value -ne '0').Count) {
        throw 'Expected zero indentation in the compatibility and default branches.'
    }
    foreach ($indent in $indents) { $indent.SetAttribute('value', '2400') }
    $base.ParentNode.SetAttribute('itemCnt', [string]($styles.Count + 1))
    $null = $base.ParentNode.AppendChild($style)
    $title.SetAttribute('paraPrIDRef', [string]$id)
    # The copied title cache describes the zero-indent layout.
    $null = $title.RemoveChild($cachedLines)
    Write-XmlEntry $archive 'Contents/header.xml' $header
    Write-XmlEntry $archive 'Contents/section0.xml' $section
} finally {
    $archive.Dispose()
}
