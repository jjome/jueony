#requires -Version 7.0
[CmdletBinding(DefaultParameterSetName='Verify')]
param(
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory,ParameterSetName='Prepare')][switch]$PrepareOnly,
    [Parameter(Mandatory,ParameterSetName='Verify')][string]$Cli,
    [Parameter(Mandatory,ParameterSetName='Verify')][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$CliSha256,
    [switch]$Pair,
    [Parameter(ParameterSetName='Verify')][ValidatePattern('^[0-9a-fA-F]{40}$')][string]$ProductCommit
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$product='4bde1a73077857d6b1cbd5c802e2eba786611eba'
if (!$PrepareOnly) {
    if ($Pair) {
        if (!$ProductCommit) { throw 'Two-item verification requires the release product commit from the build receipt.' }
        git merge-base --is-ancestor 389f035f531955d58ee9032127219a3af07219c1 $ProductCommit
        if ($LASTEXITCODE) { throw 'The release product commit does not contain the two-item change.' }
        $product=$ProductCommit
    }
    $Cli=(Resolve-Path -LiteralPath $Cli).Path
    if ((Get-FileHash -LiteralPath $Cli).Hash -ne $CliSha256) { throw 'Unexpected release CLI SHA-256.' }
    $manifestPath=Join-Path (Split-Path -Parent $Cli) 'package.json'
    $manifest=Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
    $listed=@($manifest.files | Where-Object path -CEQ 'jueony-doc.exe')
    if ($listed.Count -ne 1 -or $listed[0].sha256 -ne $CliSha256 -or $manifest.engine.patchCount -ne 257) {
        throw 'Expected the release package CLI and its 257-patch engine.'
    }
    $profile=[Environment]::GetFolderPath('LocalApplicationData')
    if ($profile -notmatch '\\AC\\#!sandbox\.\{[0-9a-f-]+\}$' -or
        (Test-Path -LiteralPath (Join-Path $profile 'Jueony')) -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
        throw 'An empty disposable Windows Known Folder is required.'
    }
    "Product receipt $product, CLI $CliSha256, package $((Get-FileHash -LiteralPath $manifestPath).Hash)"
}
if (Test-Path -LiteralPath $Directory) { throw 'Use a new scratch directory.' }
$root=(New-Item -ItemType Directory -Path $Directory).FullName
$env:TEMP=$root
$env:TMP=$root
$word='http://schemas.openxmlformats.org/wordprocessingml/2006/main'
$rels='http://schemas.openxmlformats.org/package/2006/relationships'
$relType='http://schemas.openxmlformats.org/officeDocument/2006/relationships'

function New-Fixture([string]$Path,[string[]]$Labels,[string]$Override) {
    $paragraphXml=($Labels | ForEach-Object {
        "<w:p><w:pPr><w:numPr><w:ilvl w:val='0'/><w:numId w:val='4'/></w:numPr></w:pPr><w:r><w:t>$_</w:t></w:r></w:p>"
    }) -join ''
    $parts=[ordered]@{
        '[Content_Types].xml'='<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/></Types>'
        '_rels/.rels'="<Relationships xmlns='$rels'><Relationship Id='rId1' Type='$relType/officeDocument' Target='word/document.xml'/></Relationships>"
        'word/_rels/document.xml.rels'="<Relationships xmlns='$rels'><Relationship Id='rId1' Type='$relType/numbering' Target='numbering.xml'/></Relationships>"
        'word/document.xml'="<w:document xmlns:w='$word'><w:body>$paragraphXml<w:sectPr/></w:body></w:document>"
        'word/numbering.xml'="<w:numbering xmlns:w='$word'><w:abstractNum w:abstractNumId='2'><w:multiLevelType w:val='singleLevel'/><w:lvl w:ilvl='0'><w:start w:val='7'/><w:numFmt w:val='decimal'/><w:suff w:val='space'/><w:lvlText w:val='%1.'/></w:lvl></w:abstractNum><w:num w:numId='4'><w:abstractNumId w:val='2'/>$Override</w:num></w:numbering>"
    }
    $zip=[IO.Compression.ZipFile]::Open($Path,[IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach($part in $parts.GetEnumerator()) {
            $entry=$zip.CreateEntry($part.Key)
            $entry.LastWriteTime=[DateTimeOffset]::new(2026,1,1,0,0,0,[TimeSpan]::Zero)
            $writer=[IO.StreamWriter]::new($entry.Open())
            try { $writer.Write($part.Value) } finally { $writer.Dispose() }
        }
    } finally { $zip.Dispose() }
}
function Read-Xml([string]$Path,[string]$Part) {
    $zip=[IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $reader=[IO.StreamReader]::new($zip.GetEntry($Part).Open())
        try { [xml]$reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $zip.Dispose() }
}
function Invoke-Release([string]$Name,[int]$ExitCode,[string[]]$Arguments) {
    $output=& $Cli @Arguments 2> "$root/$Name.stderr.log"
    $actual=$LASTEXITCODE
    $output | Set-Content -LiteralPath "$root/$Name.stdout.log"
    if ($actual -ne $ExitCode) { throw "$Name exited $actual (expected $ExitCode)." }
    $output -join "`n"
}
$labels=@('Item Alpha')
if ($Pair) { $labels += 'Item Beta' }
foreach($override in $false,$true) {
    $name=if($override){'start-override'}elseif($Pair){'pair-decimal'}else{'single-decimal'}
    $startOverride=if($override){"<w:lvlOverride w:ilvl='0'><w:startOverride w:val='9'/></w:lvlOverride>"}else{''}
    $source="$root/$name.docx"
    New-Fixture $source $labels $startOverride
    $sha=(Get-FileHash -LiteralPath $source).Hash
    $body=Read-Xml $source 'word/document.xml'
    $numbers=Read-Xml $source 'word/numbering.xml'
    $ids=@($body.SelectNodes("//*[local-name()='numId']") | ForEach-Object { $_.GetAttribute('val',$word) })
    $levels=@($body.SelectNodes("//*[local-name()='ilvl']") | ForEach-Object { $_.GetAttribute('val',$word) })
    if ($ids.Count -ne $labels.Count -or $levels.Count -ne $labels.Count -or
        @($ids | Where-Object { $_ -cne '4' }).Count -or @($levels | Where-Object { $_ -cne '0' }).Count -or
        $numbers.SelectNodes("//*[local-name()='startOverride']").Count -ne [int]$override) {
        throw 'Wrong synthetic structure.'
    }
    if ($PrepareOnly) { "PASS prepared $name DOCX $sha"; continue }
    $review=Invoke-Release "$name-review" 0 @('review-docx',$source) | ConvertFrom-Json
    $prefix=if($override){$null}else{7}
    $notice=if($override){"on $($labels.Count) top-level body paragraph(s) will be omitted"}
        elseif($Pair){'List labels 7. and 8. are retained as plain text'}
        else{'List label 7. is retained as plain text'}
    if ($review.source_sha256 -ne $sha -or $review.paragraph_count -ne $labels.Count -or
        $review.explicitly_numbered_body_paragraphs -ne $labels.Count -or $review.preserved_decimal_prefix -ne $prefix -or
        !(@($review.losses | Where-Object { $_.Contains($notice) }).Count)) {
        throw "Incorrect approved review for $name."
    }
    $target="$root/$name.hwpx"
    $null=Invoke-Release "$name-invalid" 1 @('import-docx','--accept-text-loss',$source,$target,('0'*64))
    if (Test-Path -LiteralPath $target) { throw 'Wrong approval created a file.' }
    $saved=Invoke-Release "$name-save" 0 @('import-docx','--accept-text-loss',$source,$target,$review.source_sha256) | ConvertFrom-Json
    if ($saved.source_sha256 -ne $sha -or $saved.preserved_decimal_prefix -ne $prefix) { throw 'Save/review mismatch.' }
    $written=(Get-FileHash -LiteralPath $target).Hash
    $inspection=Invoke-Release "$name-inspect" 0 @('inspect',$target) | ConvertFrom-Json
    if ($inspection.format -ne 'hwpx' -or $inspection.page_count -ne 1) { throw 'HWPX engine reopen failed.' }
    $section=Read-Xml $target 'Contents/section0.xml'
    $paragraphs=$section.DocumentElement.SelectNodes("*[local-name()='p']")
    $actual=@(foreach($paragraph in $paragraphs) {
        ($paragraph.SelectNodes(".//*[local-name()='t']") | ForEach-Object InnerText) -join ''
    })
    $wanted=@(for($i=0;$i -lt $labels.Count;$i++) {
        if($override){$labels[$i]}else{"$(7+$i). $($labels[$i])"}
    })
    if ($actual.Count -ne $wanted.Count -or ($actual -join "`n") -cne ($wanted -join "`n")) {
        throw "Wrong stored sequence for $name."
    }
    $null=Invoke-Release "$name-occupied" 1 @('import-docx','--accept-text-loss',$source,$target,$review.source_sha256)
    if ((Get-FileHash -LiteralPath $target).Hash -ne $written -or (Get-FileHash -LiteralPath $source).Hash -ne $sha) {
        throw 'Source or existing target changed.'
    }
    "PASS $name text='$($actual -join " | ")' DOCX=$sha HWPX=$written"
}
