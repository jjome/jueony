#requires -Version 5.1
<#
.SYNOPSIS
N042 step 2 (any PC with Poppler). Compares each Hangul PDF from Export-HancomPrintSet.ps1
with the sealed Jueony baseline PDF of the same bundle document.

.DESCRIPTION
Runs on Windows PowerShell 5.1 or PowerShell 7 and needs no Hangul installation.
Inputs are read only and their SHA-256 is checked before and after the run.
The comparison is fail-closed:
  FAIL    - an input is missing or differs from its sealed SHA-256, or a tool failed.
  BLOCKED - the PDFs are not comparable evidence (unknown producer, different fonts,
            unidentified Hangul, or no position was measured).
  DIFF    - a classified layout defect above the recorded tolerance.
  PASS    - every check ran and stayed inside the recorded tolerance.
Document text is not written to the report unless -IncludeTextContext is given.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$BundleDirectory,
    [Parameter(Mandatory = $true)][string]$HancomPrintDirectory,
    [Parameter(Mandatory = $true)][string]$PdfInfo,
    [Parameter(Mandatory = $true)][string]$PdfToText,
    [Parameter(Mandatory = $true)][string]$PdfFonts,
    [string]$PdfToPpm,
    [string]$TolerancePath,
    [Parameter(Mandatory = $true)][string]$OutputDirectory,
    [ValidateSet('SavePdf', 'PrintPdf')][string]$Source = 'SavePdf',
    [ValidateSet('Bundle', 'HancomPc')][string]$JueonyBaseline = 'Bundle',
    [string[]]$CaseId,
    [ValidateRange(5, 3600)][int]$ToolTimeoutSeconds = 120,
    [switch]$IncludeTextContext
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$utf8 = [Text.Encoding]::UTF8
$latin1 = [Text.Encoding]::GetEncoding(28591)
$invariant = [Globalization.CultureInfo]::InvariantCulture

# ---------------------------------------------------------------- helpers
function Get-Sha256Lower([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-TextSha256([string]$Text) {
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try { $bytes = $algorithm.ComputeHash($utf8.GetBytes($Text)) }
    finally { $algorithm.Dispose() }
    return ([BitConverter]::ToString($bytes)).Replace('-', '').ToLowerInvariant()
}

function Get-Prop($Object, [string]$Name) {
    if ($null -eq $Object) { return $null }
    if ($Object -is [Collections.IDictionary]) {
        if ($Object.Contains($Name)) { return $Object[$Name] }
        return $null
    }
    $property = $Object.PSObject.Properties[$Name]
    if ($null -eq $property) { return $null }
    return $property.Value
}

function Get-Required($Object, [string]$Name) {
    $value = Get-Prop $Object $Name
    if ($null -eq $value) { throw "Required field is missing: $Name" }
    return $value
}

function Read-JsonFile([string]$Path) {
    return ([IO.File]::ReadAllText($Path, $utf8) | ConvertFrom-Json)
}

function Write-NewTextFile([string]$Path, [string]$Text) {
    if (Test-Path -LiteralPath $Path) { throw "Refusing to overwrite an existing file: $Path" }
    [IO.File]::WriteAllText($Path, $Text, (New-Object Text.UTF8Encoding $false))
}

function Resolve-ExistingDirectory([string]$Path, [string]$Label) {
    $full = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path)
    if (!(Test-Path -LiteralPath $full -PathType Container)) { throw "$Label does not exist: $Path" }
    return (Get-Item -LiteralPath $full -Force).FullName
}

function Resolve-SafeRelativeFile([string]$Root, [string]$Relative) {
    if ([string]::IsNullOrEmpty($Relative)) { return $null }
    $current = $Root
    foreach ($segment in $Relative.Split('/')) {
        if ($segment -notmatch '\A[A-Za-z0-9_][A-Za-z0-9._-]*\z' -or $segment.EndsWith('.')) {
            throw "Unsafe relative path: $Relative"
        }
        $current = Join-Path $current $segment
    }
    if (!(Test-Path -LiteralPath $current -PathType Leaf)) { return $null }
    $item = Get-Item -LiteralPath $current -Force
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Reparse point in input: $Relative" }
    return $item.FullName
}

function Get-LocalEngineFingerprintId($Engine) {
    $text = [string]::Format($invariant, "{0}`n{1}`n{2}`n{3}",
        (Get-Required $Engine 'commit'), (Get-Required $Engine 'sourceId'),
        (Get-Required $Engine 'patchCount'), (Get-Required $Engine 'sourceManifestSha256'))
    return Get-TextSha256 $text
}

function ConvertTo-Number([string]$Text) {
    return [double]::Parse($Text, [Globalization.NumberStyles]::Float, $invariant)
}

function Format-Number($Value) {
    if ($null -eq $Value) { return '-' }
    return ([double]$Value).ToString('0.###', $invariant)
}

function ConvertTo-ArgumentString([string[]]$Arguments) {
    $parts = foreach ($argument in $Arguments) {
        if ($argument.Length -and $argument -notmatch '[\s"]') {
            $argument
        } else {
            $escaped = [regex]::Replace($argument, '(\\*)"', '$1$1\"')
            $escaped = [regex]::Replace($escaped, '(\\+)\z', '$1$1')
            '"' + $escaped + '"'
        }
    }
    return ($parts -join ' ')
}

function Invoke-Tool([string]$FilePath, [string[]]$Arguments, [Text.Encoding]$Encoding) {
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = $FilePath
    $start.Arguments = ConvertTo-ArgumentString $Arguments
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = $Encoding
    $start.StandardErrorEncoding = $Encoding
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $timedOut = !$process.WaitForExit($ToolTimeoutSeconds * 1000)
        if ($timedOut) {
            try { $process.Kill() } catch { Write-Verbose 'The timed-out process had already exited.' }
            $process.WaitForExit()
        }
        return [pscustomobject]@{
            ExitCode = $process.ExitCode
            StdOut = $stdout.GetAwaiter().GetResult()
            StdErr = $stderr.GetAwaiter().GetResult()
            TimedOut = $timedOut
        }
    } finally {
        $process.Dispose()
    }
}

function Assert-ToolRun($Run, [string]$Name) {
    if ($Run.TimedOut) { throw "$Name timed out." }
    if ($Run.ExitCode -ne 0) { throw ('{0} failed with exit {1}: {2}' -f $Name, $Run.ExitCode, $Run.StdErr.Trim()) }
}

function New-Difference([string]$Kind, [string]$Severity, $Page, [string]$Detail, $Measured, $Tolerance) {
    return [ordered]@{
        kind = $Kind; severity = $Severity; page = $Page; detail = $Detail; measured = $Measured; tolerance = $Tolerance
    }
}

function ConvertTo-PlainText([string]$Text) {
    if (!$Text) { return '' }
    $value = $Text.Normalize([Text.NormalizationForm]::FormC)
    return [regex]::Replace($value, '[\s\u200B\u200C\u200D\uFEFF\u00AD]', '')
}

function Get-FirstDifference([string]$Left, [string]$Right) {
    $limit = [math]::Min($Left.Length, $Right.Length)
    for ($index = 0; $index -lt $limit; $index++) {
        if ([int]$Left[$index] -ne [int]$Right[$index]) { return $index }
    }
    if ($Left.Length -ne $Right.Length) { return $limit }
    return -1
}

# ---------------------------------------------------------------- Poppler readers
function Get-InfoField([string]$Text, [string]$Name) {
    $match = [regex]::Match($Text, '(?m)^' + [regex]::Escape($Name) + ':[ \t]*(.*?)[ \t]*\r?$')
    if ($match.Success) { return $match.Groups[1].Value }
    return ''
}

function Read-PdfInfo([string]$Pdf) {
    $meta = Invoke-Tool $tools['pdfinfo'] @('-enc', 'UTF-8', $Pdf) $utf8
    Assert-ToolRun $meta 'pdfinfo'
    $pagesMatch = [regex]::Match($meta.StdOut, '(?m)^Pages:\s+(\d+)\s*$')
    if (!$pagesMatch.Success) { throw 'pdfinfo did not report a page count.' }
    $count = [int]$pagesMatch.Groups[1].Value
    if ($count -lt 1) { throw 'The PDF has no pages.' }
    $boxes = Invoke-Tool $tools['pdfinfo'] @('-box', '-f', '1', '-l', [string]$count, $Pdf) $utf8
    Assert-ToolRun $boxes 'pdfinfo -box'
    $rotations = @{}
    foreach ($match in [regex]::Matches($boxes.StdOut, '(?m)^Page\s+(\d+)\s+rot:\s+(\d+)')) {
        $rotations[[int]$match.Groups[1].Value] = [int]$match.Groups[2].Value
    }
    $media = @{}
    $boxPattern = '(?m)^Page\s+(\d+)\s+MediaBox:\s+(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)'
    foreach ($match in [regex]::Matches($boxes.StdOut, $boxPattern)) {
        $media[[int]$match.Groups[1].Value] = @(
            (ConvertTo-Number $match.Groups[2].Value), (ConvertTo-Number $match.Groups[3].Value),
            (ConvertTo-Number $match.Groups[4].Value), (ConvertTo-Number $match.Groups[5].Value))
    }
    $pages = New-Object System.Collections.ArrayList
    for ($number = 1; $number -le $count; $number++) {
        if (!$media.ContainsKey($number)) { throw "pdfinfo did not report the MediaBox of page $number." }
        $box = $media[$number]
        $width = [math]::Abs($box[2] - $box[0])
        $height = [math]::Abs($box[3] - $box[1])
        $rotation = 0
        if ($rotations.ContainsKey($number)) { $rotation = $rotations[$number] }
        if ($rotation -eq 90 -or $rotation -eq 270) { $swap = $width; $width = $height; $height = $swap }
        $null = $pages.Add([pscustomobject]@{ Number = $number; WidthPt = $width; HeightPt = $height; Rotation = $rotation })
    }
    return [pscustomobject]@{
        PageCount = $count
        Producer = Get-InfoField $meta.StdOut 'Producer'
        Creator = Get-InfoField $meta.StdOut 'Creator'
        Pages = $pages
    }
}

function ConvertTo-FontFamily([string]$Name) {
    if (!$Name) { return '' }
    if ($Name.StartsWith('hex:', [StringComparison]::Ordinal)) { return $Name }
    $value = [regex]::Replace($Name, '\A[A-Z]{6}\+', '')
    $value = ($value -split '[,-]')[0]
    $value = [regex]::Replace($value, '\s+', '')
    return $value.ToLowerInvariant()
}

function Read-PdfFonts([string]$Pdf) {
    # Latin-1 keeps the raw name bytes. Non-ASCII names become a stable hex label.
    $run = Invoke-Tool $tools['pdffonts'] @($Pdf) $latin1
    Assert-ToolRun $run 'pdffonts'
    $rowPattern = '\A(?<name>.+?)\s+(?<type>CID TrueType \(OT\)|CID Type 0C \(OT\)|TrueType \(OT\)|Type 1C \(OT\)|' +
        'CID TrueType|CID Type 0C|CID Type 0|Type 1C|Type 1|Type 3|TrueType)\s+(?<encoding>\S+)\s+' +
        '(?<emb>yes|no)\s+(?<sub>yes|no)\s+(?<uni>yes|no)\s+(?<object>\d+)\s+(?<generation>\d+)\s*\z'
    $fonts = New-Object System.Collections.ArrayList
    $inTable = $false
    foreach ($line in ($run.StdOut -split '\r?\n')) {
        if (!$inTable) {
            if ($line -match '\A-{8,}') { $inTable = $true }
            continue
        }
        if (!$line.Trim().Length) { continue }
        $match = [regex]::Match($line, $rowPattern)
        if (!$match.Success) { throw 'pdffonts printed a row this script cannot read.' }
        $raw = [regex]::Replace($match.Groups['name'].Value, '\A[A-Z]{6}\+', '')
        $label = $raw
        if ($raw -notmatch '\A[\x20-\x7E]*\z') {
            $label = 'hex:' + ([BitConverter]::ToString($latin1.GetBytes($raw))).Replace('-', '').ToLowerInvariant()
        }
        $null = $fonts.Add([pscustomobject]@{
            Name = $label
            Family = ConvertTo-FontFamily $label
            Type = $match.Groups['type'].Value
            Embedded = ($match.Groups['emb'].Value -ceq 'yes')
            Subset = ($match.Groups['sub'].Value -ceq 'yes')
        })
    }
    if (!$inTable) { throw 'pdffonts did not print its table header.' }
    return $fonts
}

function ConvertTo-Word($Node) {
    $text = ConvertTo-PlainText $Node.InnerText
    if (!$text.Length) { return $null }
    return [pscustomobject]@{
        Text = $text
        XMin = ConvertTo-Number $Node.GetAttribute('xMin')
        YMin = ConvertTo-Number $Node.GetAttribute('yMin')
        XMax = ConvertTo-Number $Node.GetAttribute('xMax')
        YMax = ConvertTo-Number $Node.GetAttribute('yMax')
    }
}

function New-TextUnit([object[]]$Words) {
    $xMin = [double]::MaxValue
    $yMax = [double]::MinValue
    foreach ($word in $Words) {
        if ($word.XMin -lt $xMin) { $xMin = $word.XMin }
        if ($word.YMax -gt $yMax) { $yMax = $word.YMax }
    }
    return [pscustomobject]@{ Words = $Words; XMin = $xMin; YMax = $yMax }
}

function Read-PdfLayout([string]$Pdf, [string]$HtmlPath, [double]$RowTolerance) {
    $run = Invoke-Tool $tools['pdftotext'] @('-bbox-layout', '-enc', 'UTF-8', $Pdf, $HtmlPath) $utf8
    Assert-ToolRun $run 'pdftotext -bbox-layout'
    $markup = [IO.File]::ReadAllText($HtmlPath, $utf8)
    $markup = [regex]::Replace($markup, '(?s)<!DOCTYPE[^>]*>', '')
    $markup = [regex]::Replace($markup, '(?s)<head>.*?</head>', '')
    $markup = [regex]::Replace($markup, '[\x00-\x08\x0B\x0C\x0E-\x1F]', '')
    $document = New-Object System.Xml.XmlDocument
    $document.XmlResolver = $null
    $document.LoadXml($markup)
    $pages = New-Object System.Collections.ArrayList
    $number = 0
    foreach ($pageNode in $document.SelectNodes('//*[local-name()="page"]')) {
        $number++
        $units = New-Object System.Collections.ArrayList
        $lineNodes = $pageNode.SelectNodes('.//*[local-name()="line"]')
        if ($lineNodes.Count -gt 0) {
            foreach ($lineNode in $lineNodes) {
                $words = @(foreach ($wordNode in $lineNode.SelectNodes('./*[local-name()="word"]')) {
                    $word = ConvertTo-Word $wordNode
                    if ($null -ne $word) { $word }
                })
                if ($words.Count) { $null = $units.Add((New-TextUnit $words)) }
            }
        } else {
            foreach ($wordNode in $pageNode.SelectNodes('.//*[local-name()="word"]')) {
                $word = ConvertTo-Word $wordNode
                if ($null -ne $word) { $null = $units.Add((New-TextUnit @($word))) }
            }
        }
        $sorted = @($units | Sort-Object -Property @{ Expression = { $_.YMax } }, @{ Expression = { $_.XMin } })
        $groups = New-Object System.Collections.ArrayList
        $current = $null
        foreach ($unit in $sorted) {
            if ($null -eq $current -or [math]::Abs($unit.YMax - $current.Anchor) -gt $RowTolerance) {
                $current = [pscustomobject]@{ Anchor = $unit.YMax; Units = (New-Object System.Collections.ArrayList) }
                $null = $groups.Add($current)
            }
            $null = $current.Units.Add($unit)
        }
        $builder = New-Object System.Text.StringBuilder
        $owner = New-Object 'System.Collections.Generic.List[int]'
        $wordList = New-Object System.Collections.ArrayList
        $rows = New-Object System.Collections.ArrayList
        foreach ($group in $groups) {
            $start = $builder.Length
            foreach ($unit in @($group.Units | Sort-Object -Property @{ Expression = { $_.XMin } })) {
                foreach ($word in $unit.Words) {
                    $index = $wordList.Add($word)
                    $null = $builder.Append($word.Text)
                    for ($offset = 0; $offset -lt $word.Text.Length; $offset++) { $owner.Add($index) }
                }
            }
            if ($builder.Length -gt $start) {
                $null = $rows.Add([pscustomobject]@{ Start = $start; End = $builder.Length })
            }
        }
        $null = $pages.Add([pscustomobject]@{
            Number = $number
            Text = $builder.ToString()
            Rows = $rows
            Words = $wordList
            Owner = $owner
        })
    }
    return [pscustomobject]@{ Pages = $pages }
}

function Find-MarkerOccurrences($Layout, [string]$Marker) {
    $found = New-Object System.Collections.ArrayList
    if ($Marker.Length) {
        foreach ($page in $Layout.Pages) {
            $from = 0
            while ($from -le $page.Text.Length - $Marker.Length) {
                $at = $page.Text.IndexOf($Marker, $from, [StringComparison]::Ordinal)
                if ($at -lt 0) { break }
                $wordIndex = $page.Owner[$at]
                $word = $page.Words[$wordIndex]
                $inside = 0
                $probe = $at
                while ($probe -gt 0 -and $page.Owner[$probe - 1] -eq $wordIndex) { $probe--; $inside++ }
                $x = $word.XMin
                if ($inside -gt 0) { $x = $word.XMin + ($word.XMax - $word.XMin) * $inside / $word.Text.Length }
                $null = $found.Add([pscustomobject]@{
                    Page = $page.Number; X = $x; Y = $word.YMin; Interpolated = ($inside -gt 0)
                })
                $from = $at + $Marker.Length
            }
        }
    }
    return $found
}

function Get-RasterDiff([string]$LeftPng, [string]$RightPng, [int]$Threshold) {
    Add-Type -AssemblyName System.Drawing
    if (-not ('JueonyN042.RasterDiff' -as [type])) {
        Add-Type -Language CSharp -TypeDefinition @'
namespace JueonyN042 {
    public static class RasterDiff {
        public static long Count(byte[] left, byte[] right, int threshold) {
            long different = 0;
            int length = left.Length < right.Length ? left.Length : right.Length;
            for (int i = 0; i + 3 < length; i += 4) {
                int b = left[i] - right[i]; if (b < 0) b = -b;
                int g = left[i + 1] - right[i + 1]; if (g < 0) g = -g;
                int r = left[i + 2] - right[i + 2]; if (r < 0) r = -r;
                if (b > threshold || g > threshold || r > threshold) different++;
            }
            return different;
        }
    }
}
'@
    }
    $left = New-Object System.Drawing.Bitmap $LeftPng
    try {
        $right = New-Object System.Drawing.Bitmap $RightPng
        try {
            $sizes = '{0}x{1} vs {2}x{3} px' -f $left.Width, $left.Height, $right.Width, $right.Height
            # Hangul 2024 writes the MediaBox in whole points (595x841 for A4), so its pages render up to
            # one or two pixels smaller. Such pages are compared on their common top-left area; a larger
            # size difference is a real paper difference and stays incomparable.
            if ([math]::Abs($left.Width - $right.Width) -gt 2 -or [math]::Abs($left.Height - $right.Height) -gt 2) {
                return [pscustomobject]@{ Comparable = $false; Ratio = $null; Detail = $sizes }
            }
            $width = [math]::Min($left.Width, $right.Width)
            $height = [math]::Min($left.Height, $right.Height)
            $pixelFormat = [System.Drawing.Imaging.PixelFormat]::Format32bppArgb
            $readOnly = [System.Drawing.Imaging.ImageLockMode]::ReadOnly
            $area = New-Object System.Drawing.Rectangle 0, 0, $width, $height
            $buffers = foreach ($bitmap in $left, $right) {
                $data = $bitmap.LockBits($area, $readOnly, $pixelFormat)
                try {
                    # Copy row by row: the two bitmaps can have different strides when their widths differ.
                    $rowBytes = $width * 4
                    $bytes = New-Object byte[] ($rowBytes * $height)
                    for ($row = 0; $row -lt $height; $row++) {
                        $source = [IntPtr]::Add($data.Scan0, $row * $data.Stride)
                        [Runtime.InteropServices.Marshal]::Copy($source, $bytes, $row * $rowBytes, $rowBytes)
                    }
                    , $bytes
                } finally {
                    $bitmap.UnlockBits($data)
                }
            }
            $different = [JueonyN042.RasterDiff]::Count($buffers[0], $buffers[1], $Threshold)
            $total = [double]$width * $height
            $detail = "$different px differ"
            if ($left.Width -ne $right.Width -or $left.Height -ne $right.Height) { $detail += " in the common ${width}x$height area ($sizes)" }
            return [pscustomobject]@{ Comparable = $true; Ratio = ($different / $total); Detail = $detail }
        } finally {
            $right.Dispose()
        }
    } finally {
        $left.Dispose()
    }
}

# ---------------------------------------------------------------- tolerances
function Test-Approval($Approval) {
    if ($null -eq $Approval) { return $false }
    foreach ($name in 'approvedBy', 'approvedOn', 'reason', 'evidence') {
        $value = Get-Prop $Approval $name
        if ($value -isnot [string] -or !$value.Trim().Length) { return $false }
    }
    return ([string](Get-Prop $Approval 'approvedOn')) -match '\A\d{4}-\d{2}-\d{2}\z'
}

$strictBaseline = [ordered]@{
    paperSizePt = 0.05
    markerPositionPt = 0.5
    lineCountDelta = 0
    lineBoundaryDelta = 0
    pageCountDelta = 0
    pageBreakShiftChars = 0
    rasterDiffRatio = $null
}

function ConvertTo-ToleranceValue([string]$Key, $Value) {
    if ($null -eq $Value) {
        if ($Key -ceq 'rasterDiffRatio') { return $null }
        throw "Tolerance $Key must be a number."
    }
    if ($Value -is [string] -or $Value -is [bool]) { throw "Tolerance $Key must be a number." }
    $number = [double]$Value
    if ([double]::IsNaN($number) -or [double]::IsInfinity($number) -or $number -lt 0) {
        throw "Tolerance $Key must be a finite non-negative number."
    }
    if ($Key -ceq 'rasterDiffRatio' -and $number -gt 1) { throw 'rasterDiffRatio must be between 0 and 1.' }
    return $number
}

function Test-Loosened([string]$Key, $Value) {
    $strict = $strictBaseline[$Key]
    if ($null -eq $strict) { return ($null -ne $Value) }
    return ([double]$Value -gt [double]$strict)
}

function Read-ProducerRules($Node, [string]$Name) {
    $rules = New-Object System.Collections.ArrayList
    foreach ($rule in @(Get-Prop $Node $Name)) {
        if ($null -eq $rule) { continue }
        $field = [string](Get-Required $rule 'field')
        $pattern = [string](Get-Required $rule 'pattern')
        if ($field -cne 'Producer' -and $field -cne 'Creator') { throw "Producer rule field must be Producer or Creator: $field" }
        $null = New-Object System.Text.RegularExpressions.Regex $pattern
        $null = $rules.Add([pscustomobject]@{ Field = $field; Pattern = $pattern })
    }
    return $rules
}

function Test-ProducerRules($Rules, [string]$Producer, [string]$Creator) {
    foreach ($rule in $Rules) {
        $value = $Producer
        if ($rule.Field -ceq 'Creator') { $value = $Creator }
        if ([regex]::IsMatch($value, $rule.Pattern)) { return $true }
    }
    return $false
}

if (!$TolerancePath) { $TolerancePath = Join-Path $PSScriptRoot 'tolerances.json' }
$toleranceFull = (Resolve-Path -LiteralPath $TolerancePath).ProviderPath
$toleranceSha = Get-Sha256Lower $toleranceFull
$toleranceFile = Read-JsonFile $toleranceFull
if ([int](Get-Required $toleranceFile 'schema') -ne 1 -or
    [string](Get-Required $toleranceFile 'kind') -cne 'n042-print-tolerances') {
    throw 'Unsupported tolerance file schema or kind.'
}
$defaultsNode = Get-Required $toleranceFile 'defaults'
$defaults = [ordered]@{}
$loosened = New-Object System.Collections.ArrayList
foreach ($key in @($strictBaseline.Keys)) {
    $property = $defaultsNode.PSObject.Properties[$key]
    if ($null -eq $property) { throw "The tolerance file defaults lack: $key" }
    $value = ConvertTo-ToleranceValue $key $property.Value
    $defaults[$key] = $value
    if (Test-Loosened $key $value) { $null = $loosened.Add($key) }
}
$defaultsApproval = Get-Prop $toleranceFile 'defaultsApproval'
if ($loosened.Count -and !(Test-Approval $defaultsApproval)) {
    throw "The tolerance file loosens $($loosened -join ', ') without a complete defaultsApproval record."
}

$analysis = [ordered]@{ rowGroupingPt = 2.0; rasterDpi = 96; rasterChannelThreshold = 32 }
$analysisNode = Get-Prop $toleranceFile 'analysis'
foreach ($key in @($analysis.Keys)) {
    $value = Get-Prop $analysisNode $key
    if ($null -ne $value) {
        if ($value -is [string] -or $value -is [bool] -or [double]$value -le 0) { throw "analysis.$key must be a positive number." }
        $analysis[$key] = [double]$value
    }
}

$overrides = @(foreach ($override in @(Get-Prop $toleranceFile 'overrides')) {
    if ($null -eq $override) { continue }
    $overrideCase = [string](Get-Required $override 'caseId')
    $overrideFormat = ([string](Get-Required $override 'format')).ToLowerInvariant()
    $overrideKey = [string](Get-Required $override 'key')
    if (!$strictBaseline.Contains($overrideKey)) { throw "Unknown tolerance key in overrides: $overrideKey" }
    if ($overrideFormat -cne 'hwp' -and $overrideFormat -cne 'hwpx' -and $overrideFormat -cne '*') {
        throw "Override format must be hwp, hwpx or *: $overrideFormat"
    }
    $property = $override.PSObject.Properties['value']
    if ($null -eq $property) { throw "Override for $overrideCase/$overrideKey has no value." }
    $approval = Get-Prop $override 'approval'
    if (!(Test-Approval $approval)) { throw "Override for $overrideCase/$overrideKey has no complete approval record." }
    [pscustomobject]@{
        CaseId = $overrideCase; Format = $overrideFormat; Key = $overrideKey
        Value = (ConvertTo-ToleranceValue $overrideKey $property.Value); Approval = $approval
    }
})

$fontSubstitutions = @(foreach ($entry in @(Get-Prop $toleranceFile 'approvedFontSubstitutions')) {
    if ($null -eq $entry) { continue }
    $approval = Get-Prop $entry 'approval'
    if (!(Test-Approval $approval)) { throw 'An approved font substitution has no complete approval record.' }
    $jueonyFamily = ConvertTo-FontFamily ([string](Get-Prop $entry 'jueony'))
    $hancomFamily = ConvertTo-FontFamily ([string](Get-Prop $entry 'hancom'))
    if (!$jueonyFamily -and !$hancomFamily) { throw 'An approved font substitution names no font.' }
    [pscustomobject]@{
        Jueony = $jueonyFamily; Hancom = $hancomFamily; CaseId = Get-Prop $entry 'caseId'; Approval = $approval
    }
})

$producerNode = Get-Required $toleranceFile 'producers'
$jueonyRules = @(Read-ProducerRules $producerNode 'jueony')
$hancomRules = @(Read-ProducerRules $producerNode 'hancom')
if ($Source -eq 'PrintPdf') { $hancomRules = @(Read-ProducerRules $producerNode 'hancomPrint') }

function Get-EffectiveTolerance([string]$Id, [string]$Format) {
    $effective = [ordered]@{}
    foreach ($key in @($defaults.Keys)) { $effective[$key] = $defaults[$key] }
    $applied = New-Object System.Collections.ArrayList
    foreach ($override in $overrides) {
        if ($override.CaseId -ceq $Id -and ($override.Format -ceq '*' -or $override.Format -ceq $Format)) {
            $effective[$override.Key] = $override.Value
            $null = $applied.Add([ordered]@{ key = $override.Key; value = $override.Value; approval = $override.Approval })
        }
    }
    return [pscustomobject]@{ Values = $effective; Applied = @($applied) }
}

# ---------------------------------------------------------------- inputs
$tools = [ordered]@{
    pdfinfo = (Resolve-Path -LiteralPath $PdfInfo).ProviderPath
    pdftotext = (Resolve-Path -LiteralPath $PdfToText).ProviderPath
    pdffonts = (Resolve-Path -LiteralPath $PdfFonts).ProviderPath
}
if ($PdfToPpm) { $tools['pdftoppm'] = (Resolve-Path -LiteralPath $PdfToPpm).ProviderPath }
$toolHashes = [ordered]@{}
foreach ($name in @($tools.Keys)) { $toolHashes[$name + 'Sha256'] = Get-Sha256Lower $tools[$name] }

$bundleRoot = Resolve-ExistingDirectory $BundleDirectory 'The bundle directory'
$bundlePath = Join-Path $bundleRoot 'bundle.json'
if (!(Test-Path -LiteralPath $bundlePath -PathType Leaf)) { throw 'bundle.json is missing from the bundle directory.' }
$bundleSha = Get-Sha256Lower $bundlePath
$bundle = Read-JsonFile $bundlePath
if ([int](Get-Required $bundle 'schema') -ne 1 -or [string](Get-Required $bundle 'kind') -cne 'hancom-audit-bundle') {
    throw 'Unsupported bundle schema or kind.'
}
$fingerprint = Get-LocalEngineFingerprintId (Get-Required $bundle 'engine')
if ($fingerprint -cne [string](Get-Required $bundle 'engineFingerprintId')) {
    throw 'bundle.json engineFingerprintId does not match its engine record.'
}
$package = Get-Required $bundle 'package'

$printRoot = Resolve-ExistingDirectory $HancomPrintDirectory 'The Hangul print directory'
$setPath = Join-Path $printRoot 'hancom-print-set.json'
if (!(Test-Path -LiteralPath $setPath -PathType Leaf)) { throw 'hancom-print-set.json is missing from the Hangul print directory.' }
$setSha = Get-Sha256Lower $setPath
$set = Read-JsonFile $setPath
if ([int](Get-Required $set 'schema') -ne 1 -or [string](Get-Required $set 'kind') -cne 'n042-hancom-print-set') {
    throw 'Unsupported Hangul print set schema or kind.'
}
if ([string](Get-Required $set 'engineFingerprintId') -cne $fingerprint) {
    throw 'The Hangul print set was made for a different engine fingerprint.'
}
$setBundleSha = Get-Prop $set 'bundleManifestSha256'
if ($setBundleSha -and ([string]$setBundleSha -cne $bundleSha)) {
    throw 'The Hangul print set was made from a different bundle.json.'
}
$setPackage = Get-Prop $set 'package'
if ([string](Get-Prop $setPackage 'manifestSha256') -cne [string](Get-Required $package 'manifestSha256')) {
    throw 'The Hangul print set names a different package manifest.'
}
$hancom = Get-Prop $set 'hancom'
$hancomVersion = Get-Prop $hancom 'version'
if (!$hancomVersion) { $hancomVersion = Get-Prop $hancom 'automationVersion' }
$hancomIdentified = [bool]$hancomVersion

$warnings = New-Object System.Collections.ArrayList
$corpusPath = Join-Path $bundleRoot 'corpus.json'
if (!(Test-Path -LiteralPath $corpusPath -PathType Leaf)) { throw 'corpus.json is missing from the bundle directory.' }
$corpus = Read-JsonFile $corpusPath
$corpusSha = Get-Sha256Lower $corpusPath
$declaredCorpusSha = Get-Prop $bundle 'corpusManifestSha256'
$corpusMatches = ($declaredCorpusSha -and ([string]$declaredCorpusSha).ToLowerInvariant() -ceq $corpusSha)
if (!$corpusMatches) {
    $null = $warnings.Add('corpus.json SHA-256 differs from bundle.json corpusManifestSha256; confirm the marker list belongs to this bundle.')
}
if ($JueonyBaseline -eq 'HancomPc' -and
    ([string](Get-Prop $set 'jueonyCliSha256')).ToLowerInvariant() -cne ([string](Get-Required $package 'cliSha256')).ToLowerInvariant()) {
    throw 'The Hangul PC re-export was not made with the jueony-doc.exe sealed in bundle.json.'
}

$allCases = @(Get-Required $bundle 'cases')
if ($CaseId) {
    foreach ($wanted in $CaseId) {
        if (@($allCases | Where-Object { [string]$_.id -ceq $wanted }).Count -eq 0) { throw "Unknown case id: $wanted" }
    }
}
$setCases = @(Get-Required $set 'cases')
$protected = New-Object System.Collections.ArrayList
$plans = @(foreach ($case in $allCases) {
    $id = [string](Get-Required $case 'id')
    if ($CaseId -and ($CaseId -cnotcontains $id)) { continue }
    $format = ([string](Get-Required $case 'format')).ToLowerInvariant()
    if ($id -notmatch '\A[A-Za-z0-9][A-Za-z0-9._-]*\z') { throw "Unsafe case id: $id" }
    $plan = [pscustomobject]@{
        Id = $id; Format = $format; Name = "$id-$format"; Case = $case
        SourceSha = ([string](Get-Required $case 'sha256')).ToLowerInvariant()
        JueonyPdf = $null; JueonySha = $null; HancomPdf = $null; HancomSha = $null
        HancomPageCount = $null; Failure = $null; Skip = $null
    }
    $record = @($setCases | Where-Object {
        [string]$_.id -ceq $id -and ([string]$_.format).ToLowerInvariant() -ceq $format
    }) | Select-Object -First 1

    if ($JueonyBaseline -eq 'Bundle') {
        $jueonyRelative = [string](Get-Required $case 'jueonyPdf')
        $jueonyExpected = ([string](Get-Required $case 'jueonyPdfSha256')).ToLowerInvariant()
        $jueonyRoot = $bundleRoot
    } else {
        $jueonyRelative = [string](Get-Prop $record 'jueonyLocalPdf')
        $jueonyExpected = ([string](Get-Prop $record 'jueonyLocalPdfSha256')).ToLowerInvariant()
        $jueonyRoot = $printRoot
    }
    if (!$jueonyRelative) {
        $plan.Skip = 'No Jueony baseline PDF is recorded for the selected -JueonyBaseline.'
    } else {
        $plan.JueonyPdf = Resolve-SafeRelativeFile $jueonyRoot $jueonyRelative
        if (!$plan.JueonyPdf) {
            $plan.Failure = "The Jueony baseline PDF is missing: $jueonyRelative"
        } else {
            $plan.JueonySha = Get-Sha256Lower $plan.JueonyPdf
            $null = $protected.Add([pscustomobject]@{ Path = $plan.JueonyPdf; Sha = $plan.JueonySha })
            if ($plan.JueonySha -cne $jueonyExpected) { $plan.Failure = 'The Jueony baseline PDF differs from its sealed SHA-256.' }
        }
    }

    if (!$plan.Failure -and !$plan.Skip) {
        if ($null -eq $record) {
            $plan.Skip = 'hancom-print-set.json has no record for this case.'
        } elseif ([string](Get-Prop $record 'status') -cne 'EXPORTED') {
            $plan.Skip = 'The Hangul export of this case did not finish: ' + [string](Get-Prop $record 'error')
        } elseif (([string](Get-Prop $record 'sourceSha256')).ToLowerInvariant() -cne $plan.SourceSha) {
            $plan.Failure = 'The Hangul export used a different source document than the bundle.'
        } else {
            $relativeName = 'savePdf'
            if ($Source -eq 'PrintPdf') { $relativeName = 'printPdf' }
            $hancomRelative = [string](Get-Prop $record $relativeName)
            $hancomExpected = ([string](Get-Prop $record ($relativeName + 'Sha256'))).ToLowerInvariant()
            if (!$hancomRelative -or !$hancomExpected) {
                $plan.Skip = "The Hangul print set has no $Source output for this case."
            } else {
                $plan.HancomPdf = Resolve-SafeRelativeFile $printRoot $hancomRelative
                if (!$plan.HancomPdf) {
                    $plan.Failure = "The Hangul PDF is missing: $hancomRelative"
                } else {
                    $plan.HancomSha = Get-Sha256Lower $plan.HancomPdf
                    $null = $protected.Add([pscustomobject]@{ Path = $plan.HancomPdf; Sha = $plan.HancomSha })
                    if ($plan.HancomSha -cne $hancomExpected) { $plan.Failure = 'The Hangul PDF differs from its recorded SHA-256.' }
                    $plan.HancomPageCount = Get-Prop $record 'hancomPageCount'
                }
            }
        }
    }
    $plan
})
if (!$plans.Count) { throw 'No bundle case was selected.' }

$paperSizes = @{
    a3 = @(841.890, 1190.551); a4 = @(595.276, 841.890); a5 = @(419.528, 595.276)
    b4 = @(728.504, 1031.811); b5 = @(515.906, 728.504)
    letter = @(612.0, 792.0); legal = @(612.0, 1008.0)
}

# ---------------------------------------------------------------- comparison
$outputFull = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
if (Test-Path -LiteralPath $outputFull) { throw 'Choose a new output directory.' }
$out = (New-Item -ItemType Directory -Path $outputFull).FullName
$workRoot = (New-Item -ItemType Directory -Path (Join-Path $out 'work')).FullName

$caseRecords = New-Object System.Collections.ArrayList
foreach ($plan in $plans) {
    $differences = New-Object System.Collections.ArrayList
    $notes = New-Object System.Collections.ArrayList
    $metrics = [ordered]@{}
    $tolerance = Get-EffectiveTolerance $plan.Id $plan.Format
    $limit = $tolerance.Values
    if ($plan.Failure) {
        $null = $differences.Add((New-Difference 'INPUT_MISMATCH' 'FAIL' $null $plan.Failure $null $null))
    } elseif ($plan.Skip) {
        $null = $notes.Add($plan.Skip)
    } else {
        try {
            $work = (New-Item -ItemType Directory -Path (Join-Path $workRoot $plan.Name)).FullName
            if ($plan.JueonySha -ceq $plan.HancomSha) {
                $null = $differences.Add((New-Difference 'INPUT_MISMATCH' 'FAIL' $null 'Both sides are the same PDF bytes.' $null $null))
            }
            if (!$hancomIdentified) {
                $null = $differences.Add((New-Difference 'HANCOM_UNIDENTIFIED' 'BLOCKED' $null `
                    'The print set records no Hangul version.' $null $null))
            }
            $infoJ = Read-PdfInfo $plan.JueonyPdf
            $infoH = Read-PdfInfo $plan.HancomPdf
            $metrics['pageCountJueony'] = $infoJ.PageCount
            $metrics['pageCountHancom'] = $infoH.PageCount
            $metrics['producerJueony'] = $infoJ.Producer
            $metrics['creatorJueony'] = $infoJ.Creator
            $metrics['producerHancom'] = $infoH.Producer
            $metrics['creatorHancom'] = $infoH.Creator

            # Cross-producer check: each side must be recognized as its own producer.
            $producerJ = "Producer='$($infoJ.Producer)' Creator='$($infoJ.Creator)'"
            $producerH = "Producer='$($infoH.Producer)' Creator='$($infoH.Creator)'"
            if (!(Test-ProducerRules $jueonyRules $infoJ.Producer $infoJ.Creator)) {
                $null = $differences.Add((New-Difference 'PRODUCER_UNVERIFIED' 'BLOCKED' $null `
                    'The Jueony baseline matches no producers.jueony rule.' $producerJ $null))
            } elseif (Test-ProducerRules $hancomRules $infoJ.Producer $infoJ.Creator) {
                $null = $differences.Add((New-Difference 'PRODUCER_UNVERIFIED' 'BLOCKED' $null `
                    'The Jueony baseline also matches a Hangul producer rule.' $producerJ $null))
            }
            if (!(Test-ProducerRules $hancomRules $infoH.Producer $infoH.Creator)) {
                $null = $differences.Add((New-Difference 'PRODUCER_UNVERIFIED' 'BLOCKED' $null `
                    'The Hangul PDF matches no Hangul producer rule for this -Source.' $producerH $null))
            }

            # Sealed counts must agree with what the PDFs really contain.
            $inspect = Get-Prop $plan.Case 'inspect'
            $inspectCount = Get-Prop $inspect 'pageCount'
            if ($null -ne $inspectCount -and [int]$inspectCount -ne $infoJ.PageCount) {
                $null = $differences.Add((New-Difference 'INPUT_MISMATCH' 'FAIL' $null `
                    'The Jueony baseline PDF does not cover the page count sealed in the bundle.' `
                    "inspect=$inspectCount pdf=$($infoJ.PageCount)" $null))
            }
            if ($null -ne $plan.HancomPageCount -and [int]$plan.HancomPageCount -ne $infoH.PageCount) {
                $null = $differences.Add((New-Difference 'INPUT_MISMATCH' 'FAIL' $null `
                    'The Hangul PDF page count differs from the page count Hangul reported for the open document.' `
                    "hangul=$($plan.HancomPageCount) pdf=$($infoH.PageCount)" $null))
            }

            if ([math]::Abs($infoJ.PageCount - $infoH.PageCount) -gt $limit['pageCountDelta']) {
                $null = $differences.Add((New-Difference 'PAGE_COUNT' 'DIFF' $null 'Page counts differ.' `
                    "jueony=$($infoJ.PageCount) hancom=$($infoH.PageCount)" $limit['pageCountDelta']))
            }
            $commonPages = [math]::Min($infoJ.PageCount, $infoH.PageCount)

            # Paper size and orientation.
            for ($index = 0; $index -lt $commonPages; $index++) {
                $pageJ = $infoJ.Pages[$index]
                $pageH = $infoH.Pages[$index]
                if ([math]::Abs($pageJ.WidthPt - $pageH.WidthPt) -gt $limit['paperSizePt'] -or
                    [math]::Abs($pageJ.HeightPt - $pageH.HeightPt) -gt $limit['paperSizePt']) {
                    $measured = '{0}x{1} vs {2}x{3} pt' -f (Format-Number $pageJ.WidthPt), (Format-Number $pageJ.HeightPt),
                        (Format-Number $pageH.WidthPt), (Format-Number $pageH.HeightPt)
                    $null = $differences.Add((New-Difference 'PAPER_SIZE' 'DIFF' ($index + 1) `
                        'Jueony and Hangul page sizes differ.' $measured $limit['paperSizePt']))
                }
            }
            foreach ($inspectPage in @(Get-Prop $inspect 'pages')) {
                if ($null -eq $inspectPage) { continue }
                $pageNumber = [int](Get-Required $inspectPage 'page')
                if ($pageNumber -lt 1 -or $pageNumber -gt $infoJ.PageCount) { continue }
                $expectedWidth = [double](Get-Required $inspectPage 'widthDip') * 0.75
                $expectedHeight = [double](Get-Required $inspectPage 'heightDip') * 0.75
                $pageJ = $infoJ.Pages[$pageNumber - 1]
                if ([math]::Abs($pageJ.WidthPt - $expectedWidth) -gt $limit['paperSizePt'] -or
                    [math]::Abs($pageJ.HeightPt - $expectedHeight) -gt $limit['paperSizePt']) {
                    $measured = '{0}x{1} pt vs page definition {2}x{3} pt' -f (Format-Number $pageJ.WidthPt),
                        (Format-Number $pageJ.HeightPt), (Format-Number $expectedWidth), (Format-Number $expectedHeight)
                    $null = $differences.Add((New-Difference 'PAPER_SIZE' 'DIFF' $pageNumber `
                        'The Jueony PDF page differs from the page definition sealed in the bundle.' $measured $limit['paperSizePt']))
                }
            }
            $corpusCase = @(@(Get-Prop $corpus 'cases') | Where-Object { $null -ne $_ -and [string](Get-Prop $_ 'id') -ceq $plan.Id }) |
                Select-Object -First 1
            # corpus.json lists the expected paper per page (printChecks.pages). A single top-level
            # paper/orientation pair is read as a page 1 check.
            $printChecks = Get-Prop $corpusCase 'printChecks'
            $pageChecks = @(@(Get-Prop $printChecks 'pages') | Where-Object { $null -ne $_ })
            if (!$pageChecks.Count -and (Get-Prop $printChecks 'paper')) {
                $pageChecks = @([pscustomobject]@{
                    page = 1; paper = Get-Prop $printChecks 'paper'; orientation = Get-Prop $printChecks 'orientation'
                    widthPt = $null; heightPt = $null
                })
            }
            if (!$pageChecks.Count) {
                $null = $notes.Add('corpus.json has no print check for this case; only the two PDFs and the sealed page definition were compared.')
            }
            foreach ($check in $pageChecks) {
                $pageNumber = [int](Get-Prop $check 'page')
                if ($pageNumber -lt 1) { continue }
                $wantedOrientation = ([string](Get-Prop $check 'orientation')).ToLowerInvariant()
                $wantedPaper = ([string](Get-Prop $check 'paper')).ToLowerInvariant()
                $nominal = $null
                $checkWidth = Get-Prop $check 'widthPt'
                $checkHeight = Get-Prop $check 'heightPt'
                if ($null -ne $checkWidth -and $null -ne $checkHeight) {
                    $nominal = @([math]::Min([double]$checkWidth, [double]$checkHeight), [math]::Max([double]$checkWidth, [double]$checkHeight))
                } elseif ($paperSizes.ContainsKey($wantedPaper)) {
                    $nominal = $paperSizes[$wantedPaper]
                } elseif ($wantedPaper) {
                    $null = $notes.Add("Corpus paper '$wantedPaper' on page $pageNumber has no nominal size; only the two PDFs were compared.")
                }
                foreach ($side in @(@('Jueony', $infoJ), @('Hangul', $infoH))) {
                    # A missing page is already reported as PAGE_COUNT.
                    if ($pageNumber -gt $side[1].PageCount) { continue }
                    $sheet = $side[1].Pages[$pageNumber - 1]
                    $orientation = 'portrait'
                    if ($sheet.WidthPt -gt $sheet.HeightPt) { $orientation = 'landscape' }
                    if (($wantedOrientation -ceq 'portrait' -or $wantedOrientation -ceq 'landscape') -and
                        $orientation -cne $wantedOrientation) {
                        $null = $differences.Add((New-Difference 'PAPER_SIZE' 'DIFF' $pageNumber `
                            "$($side[0]) page orientation differs from the corpus expectation." `
                            $orientation $wantedOrientation))
                    }
                    if ($null -ne $nominal) {
                        $short = [math]::Min($sheet.WidthPt, $sheet.HeightPt)
                        $long = [math]::Max($sheet.WidthPt, $sheet.HeightPt)
                        if ([math]::Abs($short - $nominal[0]) -gt $limit['paperSizePt'] -or
                            [math]::Abs($long - $nominal[1]) -gt $limit['paperSizePt']) {
                            $null = $differences.Add((New-Difference 'PAPER_SIZE' 'DIFF' $pageNumber `
                                "$($side[0]) page differs from the corpus paper $wantedPaper." `
                                ('{0}x{1} pt' -f (Format-Number $short), (Format-Number $long)) $limit['paperSizePt']))
                        }
                    }
                }
            }

            # Font fingerprint. A difference blocks the case: positions were not produced with the same fonts.
            $fontsJ = @(Read-PdfFonts $plan.JueonyPdf)
            $fontsH = @(Read-PdfFonts $plan.HancomPdf)
            $familiesJ = @($fontsJ | ForEach-Object { $_.Family } | Sort-Object -Unique)
            $familiesH = @($fontsH | ForEach-Object { $_.Family } | Sort-Object -Unique)
            $onlyJ = @($familiesJ | Where-Object { $familiesH -cnotcontains $_ })
            $onlyH = @($familiesH | Where-Object { $familiesJ -cnotcontains $_ })
            $coveredJ = New-Object System.Collections.ArrayList
            $coveredH = New-Object System.Collections.ArrayList
            $appliedSubstitutions = New-Object System.Collections.ArrayList
            foreach ($substitution in $fontSubstitutions) {
                if ($substitution.CaseId -and [string]$substitution.CaseId -cne $plan.Id) { continue }
                $jueonyOk = (!$substitution.Jueony) -or ($onlyJ -ccontains $substitution.Jueony)
                $hancomOk = (!$substitution.Hancom) -or ($onlyH -ccontains $substitution.Hancom)
                if ($jueonyOk -and $hancomOk) {
                    if ($substitution.Jueony) { $null = $coveredJ.Add($substitution.Jueony) }
                    if ($substitution.Hancom) { $null = $coveredH.Add($substitution.Hancom) }
                    $null = $appliedSubstitutions.Add([ordered]@{
                        jueony = $substitution.Jueony; hancom = $substitution.Hancom; approval = $substitution.Approval
                    })
                }
            }
            $remainingJ = @($onlyJ | Where-Object { $coveredJ -cnotcontains $_ })
            $remainingH = @($onlyH | Where-Object { $coveredH -cnotcontains $_ })
            $metrics['fontsJueony'] = @($fontsJ | ForEach-Object { [ordered]@{ name = $_.Name; family = $_.Family; type = $_.Type; embedded = $_.Embedded } })
            $metrics['fontsHancom'] = @($fontsH | ForEach-Object { [ordered]@{ name = $_.Name; family = $_.Family; type = $_.Type; embedded = $_.Embedded } })
            $metrics['fontSubstitutionsApplied'] = @($appliedSubstitutions)
            if ($remainingJ.Count -or $remainingH.Count) {
                $null = $differences.Add((New-Difference 'FONT_SUBSTITUTION' 'BLOCKED' $null `
                    'The two PDFs use different font families without an approved substitution.' `
                    ([ordered]@{ onlyJueony = $remainingJ; onlyHancom = $remainingH }) $null))
            }

            # Text, line breaks and page breaks.
            $layoutJ = Read-PdfLayout $plan.JueonyPdf (Join-Path $work 'jueony.bbox.html') $analysis['rowGroupingPt']
            $layoutH = Read-PdfLayout $plan.HancomPdf (Join-Path $work 'hancom.bbox.html') $analysis['rowGroupingPt']
            $textJ = (@($layoutJ.Pages | ForEach-Object { $_.Text }) -join '')
            $textH = (@($layoutH.Pages | ForEach-Object { $_.Text }) -join '')
            $rowsJ = 0
            foreach ($page in $layoutJ.Pages) { $rowsJ += $page.Rows.Count }
            $rowsH = 0
            foreach ($page in $layoutH.Pages) { $rowsH += $page.Rows.Count }
            $metrics['textCharsJueony'] = $textJ.Length
            $metrics['textCharsHancom'] = $textH.Length
            $metrics['textSha256Jueony'] = Get-TextSha256 $textJ
            $metrics['textSha256Hancom'] = Get-TextSha256 $textH
            $metrics['rowCountJueony'] = $rowsJ
            $metrics['rowCountHancom'] = $rowsH
            $sameText = [string]::Equals($textJ, $textH, [StringComparison]::Ordinal)
            if (!$sameText) {
                $at = Get-FirstDifference $textJ $textH
                $measured = [ordered]@{ firstDifferenceAt = $at; charsJueony = $textJ.Length; charsHancom = $textH.Length }
                if ($IncludeTextContext) {
                    $fromJ = [math]::Min([math]::Max(0, $at - 10), $textJ.Length)
                    $fromH = [math]::Min([math]::Max(0, $at - 10), $textH.Length)
                    $measured['contextJueony'] = $textJ.Substring($fromJ, [math]::Min(20, $textJ.Length - $fromJ))
                    $measured['contextHancom'] = $textH.Substring($fromH, [math]::Min(20, $textH.Length - $fromH))
                }
                $null = $differences.Add((New-Difference 'TEXT_CONTENT' 'DIFF' $null `
                    'Extracted text differs after whitespace removal and NFC normalization.' $measured $null))
                $null = $notes.Add('Line-break and page-break classification was skipped because the extracted text differs.')
            } else {
                $endJ = 0
                $endH = 0
                for ($index = 0; $index -lt [math]::Min($layoutJ.Pages.Count, $layoutH.Pages.Count); $index++) {
                    $endJ += $layoutJ.Pages[$index].Text.Length
                    $endH += $layoutH.Pages[$index].Text.Length
                    if ([math]::Abs($endJ - $endH) -gt $limit['pageBreakShiftChars']) {
                        $null = $differences.Add((New-Difference 'PAGE_BREAK_SHIFT' 'DIFF' ($index + 1) `
                            'The page ends at a different character although the document text is the same.' `
                            ([ordered]@{ jueonyEndChar = $endJ; hancomEndChar = $endH; deltaChars = ($endH - $endJ) }) `
                            $limit['pageBreakShiftChars']))
                    }
                }
                $boundariesJ = New-Object 'System.Collections.Generic.HashSet[int]'
                $pageOfBoundary = @{}
                $offset = 0
                foreach ($page in $layoutJ.Pages) {
                    foreach ($row in $page.Rows) {
                        $null = $boundariesJ.Add($offset + $row.End)
                        $pageOfBoundary[$offset + $row.End] = $page.Number
                    }
                    $offset += $page.Text.Length
                }
                $boundariesH = New-Object 'System.Collections.Generic.HashSet[int]'
                $offset = 0
                foreach ($page in $layoutH.Pages) {
                    foreach ($row in $page.Rows) { $null = $boundariesH.Add($offset + $row.End) }
                    $offset += $page.Text.Length
                }
                $changed = New-Object 'System.Collections.Generic.HashSet[int]'
                foreach ($value in $boundariesJ) { $null = $changed.Add($value) }
                $changed.SymmetricExceptWith($boundariesH)
                $metrics['lineBoundaryDifferences'] = $changed.Count
                if ([math]::Abs($rowsJ - $rowsH) -gt $limit['lineCountDelta'] -or $changed.Count -gt $limit['lineBoundaryDelta']) {
                    $firstChanged = (@($changed) | Sort-Object | Select-Object -First 1)
                    $firstPage = $null
                    if ($null -ne $firstChanged -and $pageOfBoundary.ContainsKey($firstChanged)) {
                        $firstPage = $pageOfBoundary[$firstChanged]
                    }
                    $null = $differences.Add((New-Difference 'TEXT_REFLOW' 'DIFF' $firstPage `
                        'The same text breaks into lines at different characters.' `
                        ([ordered]@{ rowsJueony = $rowsJ; rowsHancom = $rowsH; differingBoundaries = $changed.Count; firstBoundaryChar = $firstChanged }) `
                        ([ordered]@{ lineCountDelta = $limit['lineCountDelta']; lineBoundaryDelta = $limit['lineBoundaryDelta'] })))
                }
            }
            $pageMetrics = New-Object System.Collections.ArrayList
            for ($index = 0; $index -lt [math]::Max($layoutJ.Pages.Count, $layoutH.Pages.Count); $index++) {
                $entry = [ordered]@{ page = $index + 1; rowsJueony = $null; rowsHancom = $null; charsJueony = $null; charsHancom = $null
                    textEqual = $null; firstRowEqual = $null; lastRowEqual = $null }
                $pageJ = $null
                $pageH = $null
                if ($index -lt $layoutJ.Pages.Count) { $pageJ = $layoutJ.Pages[$index]; $entry['rowsJueony'] = $pageJ.Rows.Count; $entry['charsJueony'] = $pageJ.Text.Length }
                if ($index -lt $layoutH.Pages.Count) { $pageH = $layoutH.Pages[$index]; $entry['rowsHancom'] = $pageH.Rows.Count; $entry['charsHancom'] = $pageH.Text.Length }
                if ($null -ne $pageJ -and $null -ne $pageH) {
                    $entry['textEqual'] = [string]::Equals($pageJ.Text, $pageH.Text, [StringComparison]::Ordinal)
                    if ($pageJ.Rows.Count -and $pageH.Rows.Count) {
                        $firstJ = $pageJ.Text.Substring($pageJ.Rows[0].Start, $pageJ.Rows[0].End - $pageJ.Rows[0].Start)
                        $firstH = $pageH.Text.Substring($pageH.Rows[0].Start, $pageH.Rows[0].End - $pageH.Rows[0].Start)
                        $lastRowJ = $pageJ.Rows[$pageJ.Rows.Count - 1]
                        $lastRowH = $pageH.Rows[$pageH.Rows.Count - 1]
                        $lastJ = $pageJ.Text.Substring($lastRowJ.Start, $lastRowJ.End - $lastRowJ.Start)
                        $lastH = $pageH.Text.Substring($lastRowH.Start, $lastRowH.End - $lastRowH.Start)
                        $entry['firstRowEqual'] = [string]::Equals($firstJ, $firstH, [StringComparison]::Ordinal)
                        $entry['lastRowEqual'] = [string]::Equals($lastJ, $lastH, [StringComparison]::Ordinal)
                        if ($IncludeTextContext) {
                            $entry['firstRowJueony'] = $firstJ; $entry['firstRowHancom'] = $firstH
                            $entry['lastRowJueony'] = $lastJ; $entry['lastRowHancom'] = $lastH
                        }
                    }
                }
                $null = $pageMetrics.Add($entry)
            }
            $metrics['pages'] = @($pageMetrics)

            # Object positions through the corpus marker words.
            $markers = New-Object System.Collections.ArrayList
            foreach ($marker in @(Get-Prop (Get-Prop $corpusCase 'expected') 'textMarkers')) {
                $text = $null
                if ($marker -is [string]) { $text = $marker } elseif ($null -ne $marker) { $text = Get-Prop $marker 'text' }
                $plain = ConvertTo-PlainText ([string]$text)
                if ($plain.Length -and ($markers -cnotcontains $plain)) { $null = $markers.Add($plain) }
            }
            $measuredMarkers = 0
            $sumDx = 0.0
            $sumDy = 0.0
            $maxDx = 0.0
            $maxDy = 0.0
            $markerMetrics = New-Object System.Collections.ArrayList
            foreach ($marker in $markers) {
                $foundJ = @(Find-MarkerOccurrences $layoutJ $marker)
                $foundH = @(Find-MarkerOccurrences $layoutH $marker)
                if ($foundJ.Count -ne $foundH.Count -or !$foundJ.Count) {
                    $null = $differences.Add((New-Difference 'MARKER_MISSING' 'DIFF' $null `
                        'A corpus marker occurs a different number of times, or not at all.' `
                        ([ordered]@{ marker = $marker; jueony = $foundJ.Count; hancom = $foundH.Count }) $null))
                }
                for ($index = 0; $index -lt [math]::Min($foundJ.Count, $foundH.Count); $index++) {
                    $left = $foundJ[$index]
                    $right = $foundH[$index]
                    if ($left.Page -ne $right.Page) {
                        $null = $differences.Add((New-Difference 'OBJECT_POSITION' 'DIFF' $left.Page `
                            'A corpus marker is on a different page.' `
                            ([ordered]@{ marker = $marker; jueonyPage = $left.Page; hancomPage = $right.Page }) $null))
                        continue
                    }
                    $dx = $right.X - $left.X
                    $dy = $right.Y - $left.Y
                    $measuredMarkers++
                    $sumDx += [math]::Abs($dx)
                    $sumDy += [math]::Abs($dy)
                    if ([math]::Abs($dx) -gt $maxDx) { $maxDx = [math]::Abs($dx) }
                    if ([math]::Abs($dy) -gt $maxDy) { $maxDy = [math]::Abs($dy) }
                    $null = $markerMetrics.Add([ordered]@{
                        marker = $marker; page = $left.Page; dxPt = [math]::Round($dx, 3); dyPt = [math]::Round($dy, 3)
                        interpolated = ($left.Interpolated -or $right.Interpolated)
                    })
                    if ([math]::Abs($dx) -gt $limit['markerPositionPt'] -or [math]::Abs($dy) -gt $limit['markerPositionPt']) {
                        $null = $differences.Add((New-Difference 'OBJECT_POSITION' 'DIFF' $left.Page `
                            'A corpus marker is displaced.' `
                            ([ordered]@{ marker = $marker; dxPt = [math]::Round($dx, 3); dyPt = [math]::Round($dy, 3) }) `
                            $limit['markerPositionPt']))
                    }
                }
            }
            $metrics['markerCount'] = $markers.Count
            $metrics['measuredMarkers'] = $measuredMarkers
            $metrics['maxMarkerDxPt'] = [math]::Round($maxDx, 3)
            $metrics['maxMarkerDyPt'] = [math]::Round($maxDy, 3)
            if ($measuredMarkers) {
                $metrics['meanMarkerDxPt'] = [math]::Round($sumDx / $measuredMarkers, 3)
                $metrics['meanMarkerDyPt'] = [math]::Round($sumDy / $measuredMarkers, 3)
            } else {
                $metrics['meanMarkerDxPt'] = $null
                $metrics['meanMarkerDyPt'] = $null
            }
            $metrics['markers'] = @($markerMetrics)

            # Optional raster comparison.
            $rasterEnforced = $false
            if ($tools.Contains('pdftoppm')) {
                $rasterDirectory = (New-Item -ItemType Directory -Path (Join-Path $work 'raster')).FullName
                $rasterMetrics = New-Object System.Collections.ArrayList
                $maxRatio = 0.0
                $dpi = [string][int]$analysis['rasterDpi']
                for ($number = 1; $number -le $commonPages; $number++) {
                    $prefixJ = Join-Path $rasterDirectory "jueony-p$number"
                    $prefixH = Join-Path $rasterDirectory "hancom-p$number"
                    foreach ($pair in @(@($plan.JueonyPdf, $prefixJ), @($plan.HancomPdf, $prefixH))) {
                        $run = Invoke-Tool $tools['pdftoppm'] @('-f', [string]$number, '-l', [string]$number, '-r', $dpi,
                            '-png', '-singlefile', $pair[0], $pair[1]) $utf8
                        Assert-ToolRun $run 'pdftoppm'
                    }
                    $raster = Get-RasterDiff "$prefixJ.png" "$prefixH.png" ([int]$analysis['rasterChannelThreshold'])
                    $ratio = $null
                    if ($raster.Comparable) {
                        $ratio = [math]::Round($raster.Ratio, 6)
                        if ($raster.Ratio -gt $maxRatio) { $maxRatio = $raster.Ratio }
                    }
                    $null = $rasterMetrics.Add([ordered]@{ page = $number; comparable = $raster.Comparable; diffRatio = $ratio; detail = $raster.Detail })
                    if ($null -ne $limit['rasterDiffRatio'] -and (!$raster.Comparable -or $raster.Ratio -gt $limit['rasterDiffRatio'])) {
                        $null = $differences.Add((New-Difference 'RASTER_DIFF' 'DIFF' $number `
                            'The rendered pages differ above the approved pixel ratio.' $raster.Detail $limit['rasterDiffRatio']))
                    }
                }
                $metrics['raster'] = @($rasterMetrics)
                $metrics['maxRasterDiffRatio'] = [math]::Round($maxRatio, 6)
                $rasterEnforced = ($null -ne $limit['rasterDiffRatio'])
            } elseif ($null -ne $limit['rasterDiffRatio']) {
                $null = $notes.Add('A raster tolerance is approved but -PdfToPpm was not supplied, so no raster check ran.')
            }
            if (!$measuredMarkers -and !$rasterEnforced) {
                $null = $differences.Add((New-Difference 'POSITION_UNMEASURED' 'BLOCKED' $null `
                    'No marker position was measured and no approved raster tolerance was enforced.' $null $null))
            }
        } catch {
            $null = $differences.Add((New-Difference 'TOOL_ERROR' 'FAIL' $null $_.Exception.Message $null $null))
        }
    }

    $status = 'PASS'
    if ($plan.Skip -and !$differences.Count) { $status = 'NOT_RUN' }
    foreach ($severity in 'DIFF', 'BLOCKED', 'FAIL') {
        if (@($differences | Where-Object { $_['severity'] -ceq $severity }).Count) { $status = $severity }
    }
    $null = $caseRecords.Add([ordered]@{
        id = $plan.Id
        format = $plan.Format
        sourceSha256 = $plan.SourceSha
        jueonyPdfSha256 = $plan.JueonySha
        hancomPdfSha256 = $plan.HancomSha
        status = $status
        differences = @($differences)
        notes = @($notes)
        tolerances = [ordered]@{ values = $limit; overridesApplied = $tolerance.Applied }
        metrics = $metrics
    })
}

foreach ($entry in $protected) {
    if ((Get-Sha256Lower $entry.Path) -cne $entry.Sha) { throw "A compared PDF changed during the run: $($entry.Path)" }
}
if ((Get-Sha256Lower $bundlePath) -cne $bundleSha -or (Get-Sha256Lower $setPath) -cne $setSha) {
    throw 'bundle.json or hancom-print-set.json changed during the run.'
}

$statuses = @($caseRecords | ForEach-Object { $_['status'] })
$ran = @($statuses | Where-Object { $_ -cne 'NOT_RUN' })
$overall = 'NOT_RUN'
if ($ran.Count) {
    if (($statuses -ccontains 'FAIL') -or ($statuses -ccontains 'BLOCKED')) {
        $overall = 'HANCOM_AUDIT_FAIL'
    } elseif ($statuses -ccontains 'DIFF') {
        $overall = 'HANCOM_AUDIT_DIFF'
    } elseif ($ran.Count -eq $statuses.Count) {
        $overall = 'HANCOM_AUDIT_PASS'
    } else {
        # Passing cases next to cases that never ran are not a passing set.
        $null = $warnings.Add("Only $($ran.Count) of $($statuses.Count) selected cases ran; the set stays NOT_RUN.")
    }
}

$environment = Get-Prop $set 'environment'
$report = [ordered]@{
    schema = 1
    kind = 'n042-print'
    createdUtc = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ', $invariant)
    status = $overall
    source = $Source
    jueonyBaseline = $JueonyBaseline
    engineFingerprintId = $fingerprint
    engine = Get-Required $bundle 'engine'
    package = [ordered]@{
        manifestSha256 = Get-Required $package 'manifestSha256'
        version = Get-Prop $package 'version'
        cliSha256 = Get-Prop $package 'cliSha256'
    }
    bundleManifestSha256 = $bundleSha
    printSetSha256 = $setSha
    corpusManifestSha256 = $corpusSha
    corpusManifestMatchesBundle = [bool]$corpusMatches
    hancom = [ordered]@{
        version = $hancomVersion
        executablePath = Get-Prop $hancom 'executablePath'
        executableSha256 = Get-Prop $hancom 'executableSha256'
        exportMode = Get-Prop $set 'mode'
    }
    printer = Get-Prop $set 'printer'
    fonts = [ordered]@{
        corpus = Get-Prop $corpus 'fonts'
        hancomPc = Get-Prop $environment 'fonts'
    }
    tools = $toolHashes
    tolerances = [ordered]@{
        fileSha256 = $toleranceSha
        strictBaseline = $strictBaseline
        defaults = $defaults
        defaultsApproval = $defaultsApproval
        analysis = $analysis
        producerRules = [ordered]@{
            jueony = @($jueonyRules | ForEach-Object { [ordered]@{ field = $_.Field; pattern = $_.Pattern } })
            hancom = @($hancomRules | ForEach-Object { [ordered]@{ field = $_.Field; pattern = $_.Pattern } })
        }
    }
    warnings = @($warnings)
    cases = @($caseRecords)
}
Write-NewTextFile (Join-Path $out 'comparison.json') (($report | ConvertTo-Json -Depth 14) + "`n")

# ---------------------------------------------------------------- Markdown summary
# Korean column titles are decoded at run time so this script stays ASCII-only.
$titles = @('\uC0AC\uB840', '\uD615\uC2DD', '\uCABD \uC218', '\uC6A9\uC9C0', '\uAE00\uC904', '\uCABD \uB098\uB214',
    '\uD45C/\uAC1C\uCCB4 \uC704\uCE58', '\uAE00\uAF34', '\uD310\uC815') | ForEach-Object { [regex]::Unescape($_) }
function Get-KindMark($Record, [string[]]$Kinds) {
    foreach ($difference in $Record['differences']) {
        if ($Kinds -ccontains $difference['kind']) { return $difference['severity'] }
    }
    return 'OK'
}
$lines = New-Object System.Collections.ArrayList
$null = $lines.Add('# N042 print/PDF layout comparison')
$null = $lines.Add('')
$null = $lines.Add("- status: ``$overall``")
$null = $lines.Add("- source: ``$Source``, Jueony baseline: ``$JueonyBaseline``")
$null = $lines.Add("- engineFingerprintId: ``$fingerprint``")
$null = $lines.Add("- package manifest SHA-256: ``$([string](Get-Required $package 'manifestSha256'))``")
$null = $lines.Add("- Hangul version: ``$hancomVersion``, executable SHA-256: ``$([string](Get-Prop $hancom 'executableSha256'))``")
$null = $lines.Add("- tolerance file SHA-256: ``$toleranceSha``")
$null = $lines.Add('')
$null = $lines.Add('| ' + ($titles -join ' | ') + ' |')
$null = $lines.Add('| ' + ((1..$titles.Count | ForEach-Object { '---' }) -join ' | ') + ' |')
foreach ($record in $caseRecords) {
    $metrics = $record['metrics']
    $pagesCell = '-'
    $linesCell = '-'
    $positionCell = '-'
    if ($metrics.Contains('pageCountJueony')) {
        $pagesCell = '{0} / {1} {2}' -f $metrics['pageCountJueony'], $metrics['pageCountHancom'], (Get-KindMark $record @('PAGE_COUNT'))
    }
    if ($metrics.Contains('rowCountJueony')) {
        $linesCell = '{0} / {1} {2}' -f $metrics['rowCountJueony'], $metrics['rowCountHancom'],
            (Get-KindMark $record @('TEXT_CONTENT', 'TEXT_REFLOW'))
    }
    if ($metrics.Contains('measuredMarkers')) {
        $positionCell = 'dx {0} / dy {1} pt, n={2} {3}' -f (Format-Number $metrics['maxMarkerDxPt']),
            (Format-Number $metrics['maxMarkerDyPt']), $metrics['measuredMarkers'],
            (Get-KindMark $record @('OBJECT_POSITION', 'MARKER_MISSING', 'POSITION_UNMEASURED', 'RASTER_DIFF'))
    }
    $cells = @($record['id'], $record['format'], $pagesCell, (Get-KindMark $record @('PAPER_SIZE')), $linesCell,
        (Get-KindMark $record @('PAGE_BREAK_SHIFT')), $positionCell,
        (Get-KindMark $record @('FONT_SUBSTITUTION', 'PRODUCER_UNVERIFIED')), $record['status'])
    $null = $lines.Add('| ' + (@($cells | ForEach-Object { ([string]$_).Replace('|', '/') }) -join ' | ') + ' |')
}
$null = $lines.Add('')
$null = $lines.Add('## Differences')
$null = $lines.Add('')
$any = $false
foreach ($record in $caseRecords) {
    foreach ($difference in $record['differences']) {
        $any = $true
        $measured = ''
        if ($null -ne $difference['measured']) { $measured = ($difference['measured'] | ConvertTo-Json -Depth 4 -Compress) }
        $null = $lines.Add(('- `{0}-{1}` {2} [{3}] page {4}: {5} measured={6} tolerance={7}' -f $record['id'], $record['format'],
            $difference['kind'], $difference['severity'], $difference['page'], $difference['detail'], $measured,
            ($difference['tolerance'] | ConvertTo-Json -Depth 4 -Compress)))
    }
    foreach ($note in $record['notes']) { $null = $lines.Add(('- `{0}-{1}` note: {2}' -f $record['id'], $record['format'], $note)) }
}
if (!$any) { $null = $lines.Add('- none') }
foreach ($warning in $warnings) { $null = $lines.Add("- warning: $warning") }
Write-NewTextFile (Join-Path $out 'comparison.md') (($lines -join "`n") + "`n")

if ($overall -ceq 'HANCOM_AUDIT_FAIL') {
    throw "N042 comparison finished with $overall. See $(Join-Path $out 'comparison.json')."
}
[pscustomobject]@{
    Status = $overall
    Report = Join-Path $out 'comparison.json'
    Summary = Join-Path $out 'comparison.md'
    EngineFingerprintId = $fingerprint
    CaseCount = $caseRecords.Count
}
