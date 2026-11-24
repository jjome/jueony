#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Cli,
    [Parameter(Mandatory)][string]$PdfFixture,
    [Parameter(Mandatory)][string]$PdfToText,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
$cliPath = (Resolve-Path -LiteralPath $Cli).Path
$pdfPath = (Resolve-Path -LiteralPath $PdfFixture).Path
$extractor = (Resolve-Path -LiteralPath $PdfToText).Path
$inputs = Get-FileHash -LiteralPath $cliPath, $pdfPath, $extractor
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$root = (New-Item -ItemType Directory -Path $OutputDirectory).FullName

function Start-Case([string]$Name, [string[]]$Arguments) {
    $start = [Diagnostics.ProcessStartInfo]::new($cliPath)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    $start.Environment['JUEONY_PDFTOTEXT'] = $extractor
    $start.Environment['TEMP'] = $root
    $start.Environment['TMP'] = $root
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $child = [Diagnostics.Process]::Start($start)
    @{ Name = $Name; Child = $child; Stdout = $child.StandardOutput.ReadToEndAsync(); Stderr = $child.StandardError.ReadToEndAsync() }
}

function Finish-Case($Run) {
    try {
        if (!$Run.Child.WaitForExit(30000)) {
            $Run.Child.Kill($true)
            $Run.Child.WaitForExit()
            throw "$($Run.Name) timed out."
        }
        $out = $Run.Stdout.GetAwaiter().GetResult()
        $err = $Run.Stderr.GetAwaiter().GetResult()
        Set-Content -LiteralPath (Join-Path $root "$($Run.Name).log") -Value $out, $err -Encoding utf8
        @{ Exit = $Run.Child.ExitCode; Output = $out; Error = $err }
    } finally { $Run.Child.Dispose() }
}

$docx = Join-Path $root 'source.docx'
$file = [IO.File]::Open($docx, [IO.FileMode]::CreateNew)
try {
    $zip = [IO.Compression.ZipArchive]::new($file, [IO.Compression.ZipArchiveMode]::Create, $true)
    try {
        $entries = @{
            '[Content_Types].xml' = '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>'
            '_rels/.rels' = '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>'
            'word/document.xml' = '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>합성 사본 🧭</w:t></w:r></w:p><w:p/><w:p><w:r><w:t>Second paragraph</w:t></w:r></w:p></w:body></w:document>'
        }
        foreach ($entry in $entries.GetEnumerator()) {
            $writer = [IO.StreamWriter]::new($zip.CreateEntry($entry.Key).Open())
            try { $writer.Write($entry.Value) } finally { $writer.Dispose() }
        }
    } finally { $zip.Dispose() }
} finally { $file.Dispose() }
$pdf = Join-Path $root 'source.pdf'
Copy-Item -LiteralPath $pdfPath -Destination $pdf

$checks = foreach ($format in 'docx', 'pdf') {
    $source = Join-Path $root "source.$format"
    $sourceHash = (Get-FileHash -LiteralPath $source).Hash
    $target = Join-Path $root "$format-copy.hwpx"
    $review = Finish-Case (Start-Case "$format-review" @("review-$format", $source))
    if ($review.Exit -ne 0) { throw "$format review failed: $($review.Error)" }
    $plan = $review.Output | ConvertFrom-Json
    $approval = if ($format -eq 'pdf') { $plan.plan_sha256 } else { $plan.source_sha256 }
    if ($approval -notmatch '^[a-fA-F0-9]{64}$' -or !$plan.losses) { throw "$format review contract failed." }
    $missing = Finish-Case (Start-Case "$format-no-consent" @("import-$format", $source, $target, $approval))
    $stale = Finish-Case (Start-Case "$format-stale" @("import-$format", '--accept-text-loss', $source, $target, ('0' * 64)))
    if ($missing.Exit -eq 0 -or $stale.Exit -eq 0 -or (Test-Path -LiteralPath $target)) { throw "$format approval protection failed." }

    $argsForImport = @("import-$format", '--accept-text-loss', $source, $target, $approval)
    [IO.File]::WriteAllText($target, 'existing sentinel')
    $existingHash = (Get-FileHash -LiteralPath $target).Hash
    $existing = Finish-Case (Start-Case "$format-existing" $argsForImport)
    if ($existing.Exit -eq 0 -or (Get-FileHash -LiteralPath $target).Hash -ne $existingHash) { throw "$format existing target changed." }
    Remove-Item -LiteralPath $target

    $first = Start-Case "$format-race-first" $argsForImport
    $second = Start-Case "$format-race-second" $argsForImport
    $race = @((Finish-Case $first), (Finish-Case $second))
    if (@($race | Where-Object Exit -eq 0).Count -ne 1) { throw "$format race did not have exactly one winner." }
    $targetHash = (Get-FileHash -LiteralPath $target).Hash
    $inspect = Finish-Case (Start-Case "$format-reopen" @('inspect', $target))
    if ($inspect.Exit -ne 0 -or (Get-FileHash -LiteralPath $target).Hash -ne $targetHash -or
        (Get-FileHash -LiteralPath $source).Hash -ne $sourceHash) { throw "$format readback or byte preservation failed." }
    [ordered]@{ format = $format; sourceSha256 = $sourceHash; existingSha256 = $existingHash; targetSha256 = $targetHash; raceExitCodes = @($race.Exit) }
}
foreach ($inputFile in $inputs) {
    if ((Get-FileHash -LiteralPath $inputFile.Path).Hash -ne $inputFile.Hash) { throw "Input changed: $($inputFile.Path)" }
}
[ordered]@{ status = 'PASS'; cliSha256 = $inputs[0].Hash; formats = $checks } |
    ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $root 'office-copies.json') -Encoding utf8
