# Only the three N041 synthetic contracts use this structural check.
function Read-AuditZipXml($Archive, [string]$Name) {
    $entry = $Archive.GetEntry($Name)
    if ($null -eq $entry) { throw "Missing HWPX member: $Name" }
    $stream = $entry.Open()
    try {
        $settings = [Xml.XmlReaderSettings]::new()
        $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
        $settings.XmlResolver = $null
        $reader = [Xml.XmlReader]::Create($stream, $settings)
        try {
            $document = [Xml.XmlDocument]::new()
            $document.XmlResolver = $null
            $document.Load($reader)
        } finally { $reader.Dispose() }
    } finally { $stream.Dispose() }
    return ,$document
}

function Get-SyntheticCaseProof($Case, [string]$Path, $Pages) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $root = Read-AuditZipXml $archive 'Contents/section0.xml'
        $ns = [Xml.XmlNamespaceManager]::new($root.NameTable)
        $ns.AddNamespace('hp','http://www.hancom.co.kr/hwpml/2011/paragraph')
        $ns.AddNamespace('hh','http://www.hancom.co.kr/hwpml/2011/head')
        $ns.AddNamespace('hc','http://www.hancom.co.kr/hwpml/2011/core')
        $ns.AddNamespace('opf','http://www.idpf.org/2007/opf/')
        $sections = @($archive.Entries | Where-Object { $_.FullName -cmatch '^Contents/section\d+\.xml$' })
        if ($Case.id -ceq 'mixed-paper-sections') {
            if ($sections.Count -ne 2 -or $Pages.Count -ne 2) { throw 'Expected two paper sections and two pages.' }
            $markers = @($Case.expected.textMarkers)
            for ($index=0; $index -lt 2; $index++) {
                $section = Read-AuditZipXml $archive "Contents/section$index.xml"
                $text = @($section.DocumentElement.SelectNodes('hp:p',$ns) | ForEach-Object {
                    ($_.SelectNodes('hp:run/hp:t',$ns) | ForEach-Object { $_.InnerText }) -join ''
                })
                $spec = $Case.printChecks.pages[$index]
                if ($text.Count -ne 2 -or $text[0] -cne $markers[2*$index] -or $text[1] -cne $markers[2*$index+1] -or
                    [Math]::Abs(0.75*$Pages[$index].widthDip - $spec.widthPt) -gt 1 -or
                    [Math]::Abs(0.75*$Pages[$index].heightDip - $spec.heightPt) -gt 1) {
                    throw "Incorrect paragraphs or oriented paper dimensions in section $index."
                }
            }
            return [pscustomobject]@{sections=2; paragraphMarkers=4; orientedPaper=@('A4 portrait','Letter landscape')}
        }
        if ($sections.Count -ne 1) { throw "Unexpected multiple sections in $($Case.id)." }
        if ($Case.id -ceq 'explicit-font-runs') {
            $header = Read-AuditZipXml $archive 'Contents/header.xml'
            $want = @($Case.expected.runFonts)
            $paragraphs = @($root.DocumentElement.SelectNodes('hp:p',$ns))
            if ($paragraphs.Count -ne 1 -or $want.Count -ne 2 -or $want[0].family -ceq $want[1].family) {
                throw 'Expected one body paragraph and two distinct declared fonts.'
            }
            $runs = @($paragraphs[0].SelectNodes('hp:run[hp:t]',$ns) | Where-Object {
                ($_.SelectNodes('hp:t',$ns) | ForEach-Object { $_.InnerText }) -join ''
            })
            if ($runs.Count -ne $want.Count) { throw 'The two nonempty font runs did not survive.' }
            for ($i=0; $i -lt $runs.Count; $i++) {
                $value = ($runs[$i].SelectNodes('hp:t',$ns) | ForEach-Object { $_.InnerText }) -join ''
                $style = $runs[$i].GetAttribute('charPrIDRef')
                if ($value -cne $want[$i].text -or $style -cnotmatch '^\d+$') { throw "Incorrect text or style in run $i." }
                $refs = $header.SelectNodes("//hh:charPr[@id='$style']/hh:fontRef",$ns)
                if ($refs.Count -ne 1) { throw "Invalid font style for run $i." }
                foreach ($language in 'HANGUL','LATIN') {
                    $id = $refs[0].GetAttribute($language.ToLowerInvariant())
                    if ($id -cnotmatch '^\d+$') { throw "No $language font reference for run $i." }
                    $fonts = $header.SelectNodes("//hh:fontface[@lang='$language']/hh:font[@id='$id']",$ns)
                    if ($fonts.Count -ne 1 -or $fonts[0].GetAttribute('face') -cne $want[$i].family) {
                        throw "Incorrect $language font for run $i."
                    }
                }
            }
            return [pscustomobject]@{bodyRuns=2; families=@($want | ForEach-Object { $_.family }); scripts=@('HANGUL','LATIN')}
        }
        $fields = @($root.SelectNodes("//hp:fieldBegin[@type='CLICK_HERE']",$ns))
        $tables = $root.SelectNodes('//hp:tbl[hp:tr/hp:tc]',$ns).Count
        $images = @($root.SelectNodes('//hp:pic/hc:img',$ns))
        $text = @($root.DocumentElement.SelectNodes('hp:p/hp:run/hp:t',$ns) | ForEach-Object { $_.InnerText })
        $expected = $Case.expected.structuralCounts
        if ($Pages.Count -ne 2 -or $tables -lt 1 -or $tables -ne $expected.tables -or
            $fields.Count -lt 1 -or $fields.Count -ne $expected.clickHereFields -or
            $images.Count -lt 1 -or $images.Count -ne $expected.embeddedPngs -or
            $text -cnotcontains $Case.expected.textMarkers[0]) {
            throw "Composite structure mismatch in $([IO.Path]::GetFileName($Path)): pages=$($Pages.Count), tables=$tables, clickHereFields=$($fields.Count), pictures=$($images.Count)."
        }
        $begins = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        $ends = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($field in $root.SelectNodes('//hp:fieldBegin',$ns)) {
            $id = $field.GetAttribute('id')
            if ($id -cnotmatch '^\d+$' -or !$begins.Add($id)) { throw 'Invalid or duplicate field begin ID in composite input.' }
        }
        foreach ($end in $root.SelectNodes('//hp:fieldEnd',$ns)) {
            $id = $end.GetAttribute('beginIDRef')
            if (!$begins.Contains($id) -or !$ends.Add($id)) { throw 'Orphan or duplicate field end in composite input.' }
        }
        if (!$begins.SetEquals($ends)) { throw 'Missing field end in composite input.' }
        $package = Read-AuditZipXml $archive 'Contents/content.hpf'
        $digests = [Collections.Generic.List[string]]::new()
        foreach ($image in $images) {
            $id = $image.GetAttribute('binaryItemIDRef')
            if ($id -cnotmatch '^[A-Za-z0-9_-]+$') { throw 'Invalid image reference.' }
            $items = $package.SelectNodes("//opf:item[@id='$id']",$ns)
            if ($items.Count -ne 1) { throw 'Missing or ambiguous image declaration.' }
            $entry = $archive.GetEntry($items[0].GetAttribute('href'))
            if ($null -eq $entry) { throw 'Missing embedded image.' }
            $stream = $entry.Open()
            $sha = [Security.Cryptography.SHA256]::Create()
            try {
                $digests.Add([BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','').ToLowerInvariant())
            } finally { $sha.Dispose(); $stream.Dispose() }
        }
        $wanted = @($Case.expected.embeddedPngSha256)
        if ($wanted.Count -ne 2 -or $wanted[0] -ceq $wanted[1] -or ($wanted -join ',') -cne ($digests -join ',')) {
            throw 'Referenced embedded PNG digests differ from the ordered composite fixture.'
        }
        return [pscustomobject]@{pageCount=2; tables=$tables; clickHereFields=$fields.Count; embeddedPngs=$images.Count;
            embeddedPngSha256=$digests.ToArray()}
    } finally { $archive.Dispose() }
}
