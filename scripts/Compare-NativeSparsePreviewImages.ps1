#requires -Version 7.0
param(
    [Parameter(Mandatory)][string[]]$ForwardPdf,
    [Parameter(Mandatory)][string[]]$ReversePdf,
    [Parameter(Mandatory)][string]$VerifiedForwardSha256
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
function Get-ImageStreams([string]$Path) {
    $bytes = [IO.File]::ReadAllBytes($Path)
    $pdf = [Text.Encoding]::Latin1.GetString($bytes)
    $objects = [regex]::Matches($pdf,'(?m)^\d+ 0 obj\s*<<(?<dict>[^<>]*?/Subtype\s+/Image\b[^<>]*)>>\s*stream\r?\n')
    if ($objects.Count -ne 3) { throw "Expected three image objects in $Path." }
    foreach ($object in $objects) {
        $length = [regex]::Match($object.Groups['dict'].Value,'/Length\s+(\d+)')
        if (!$length.Success) { throw 'PDF image stream length is missing.' }
        $start = $object.Index + $object.Length
        $compressed = [IO.MemoryStream]::new($bytes,$start,[int]$length.Groups[1].Value,$false)
        $decoded = [IO.Compression.ZLibStream]::new($compressed,[IO.Compression.CompressionMode]::Decompress)
        try { (Get-FileHash -InputStream $decoded).Hash } finally { $decoded.Dispose(); $compressed.Dispose() }
    }
}
if ((Get-FileHash -LiteralPath $ForwardPdf[0]).Hash -ne $VerifiedForwardSha256) {
    throw 'First forward PDF differs from the pixel-verified reference fingerprint.'
}
$forward = @(Get-ImageStreams $ForwardPdf[0])
if (@($forward | Select-Object -Unique).Count -ne 3) { throw 'Reference page rasters are not distinguishable.' }
$reverse = $forward[2],$forward[1],$forward[0]
foreach ($case in @(@{pdf=$ForwardPdf; expected=$forward},@{pdf=$ReversePdf; expected=$reverse})) {
    foreach ($path in $case.pdf) {
        if (((Get-ImageStreams $path) -join ',') -cne ($case.expected -join ',')) { throw "Raster sequence differs in $path." }
        "PASS $path has expected ordered image hashes $($case.expected -join ',')."
    }
}
