#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$HwpFile,
    [Parameter(Mandatory)][ValidateRange(1, 1000000)][int]$HwpExpectedPages,
    [Parameter(Mandatory)][string]$HwpxFile,
    [Parameter(Mandatory)][ValidateRange(1, 1000000)][int]$HwpxExpectedPages,
    [Parameter(Mandatory)][string]$PdfInfoExecutable,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [ValidateRange(1, 1000000)][int]$ProbePage = 1,
    [ValidateRange(1, 600)][int]$TimeoutSeconds = 60,
    [string]$EditorTestReceipt
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'Native release verification requires Windows and PowerShell 7.' }

function Get-LocalPath([string]$Path) {
    $location = Get-Location
    if ($location.Provider.Name -ne 'FileSystem') { throw 'Use a Windows filesystem location.' }
    $full = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($Path, $location.ProviderPath))
    if ($full -notmatch '\A[A-Z]:\\' -or $full.Substring(2).Contains(':') -or
        [IO.DriveInfo]::new($full.Substring(0, 3)).DriveType -eq [IO.DriveType]::Network) {
        throw "Expected a local drive path: $Path"
    }
    return $full
}

function Get-RegularItem([string]$Path, [switch]$Directory) {
    $full = Get-LocalPath $Path
    $current = [IO.Path]::GetPathRoot($full)
    $entry = Get-Item -LiteralPath $current -Force
    foreach ($part in $full.Substring($current.Length).Split('\', [StringSplitOptions]::RemoveEmptyEntries)) {
        $current = Join-Path $current $part
        $entry = Get-Item -LiteralPath $current -Force
        if ($entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw "Reparse points are outside the release check: $current"
        }
    }
    if ($entry.PSIsContainer -ne [bool]$Directory) { throw "Unexpected path type: $full" }
    return $entry
}

function Get-Sha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Read-TestReceipt([string]$Path, [Collections.IDictionary]$PackageManifest) {
    $item = Get-RegularItem $Path
    if ($item.Length -gt 64KB) { throw 'The editor test receipt exceeded 64 KiB.' }
    $digest = Get-Sha256 $item.FullName
    $receipt = Get-Content -LiteralPath $item.FullName -Raw | ConvertFrom-Json -AsHashtable -Depth 6
    if ($receipt -isnot [Collections.IDictionary] -or $receipt['action'] -cne 'test' -or
        $receipt['component'] -cne 'editor' -or $receipt['profile'] -cnotin @('dev', 'release') -or
        $receipt['includedIgnoredTests'] -isnot [bool] -or $receipt['target'] -cne $PackageManifest['target']) {
        throw 'Expected a successful editor test receipt for the packaged Windows target.'
    }
    $engine = $PackageManifest['engine']
    if ($receipt['engineCommit'] -cne $engine['commit'] -or $receipt['sourceId'] -cne $engine['sourceId'] -or
        $receipt['patchCount'] -ne $engine['patchCount'] -or
        $receipt['sourceManifestSha256'] -cne $engine['sourceManifestSha256'] -or
        $receipt['cargoLockSha256'] -cne $engine['cargoLockSha256'] -or $digest -cne (Get-Sha256 $item.FullName)) {
        throw 'Editor test receipt differs from the packaged engine or Cargo.lock.'
    }
    return [ordered]@{
        status = 'MATCHED_INPUTS'
        sha256 = $digest
        profile = $receipt['profile']
        includedIgnoredTests = $receipt['includedIgnoredTests']
    }
}

function Invoke-ReleaseProcess(
    [Collections.IDictionary]$Check, [string]$Program, [string[]]$Arguments, [string]$WorkingDirectory
) {
    $Check['status'] = 'RUNNING'
    $start = [Diagnostics.ProcessStartInfo]::new($Program)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.WorkingDirectory = $WorkingDirectory
    $start.Environment['PATH'] = "$(Join-Path $env:SystemRoot 'System32');$env:SystemRoot"
    $start.Environment['LC_ALL'] = 'C'
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $output = $process.StandardOutput.ReadToEndAsync()
        $errors = $process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(1000 * $TimeoutSeconds)) {
            $Check['status'] = 'TIMEOUT'
            try { $process.Kill($true) } catch [InvalidOperationException] { if (!$process.HasExited) { throw } }
            $null = $process.WaitForExit(5000)
            throw "Release check timed out after $TimeoutSeconds seconds: $($Check['name'])"
        }
        $Check['exitCode'] = $process.ExitCode
        return [pscustomobject]@{
            Output = $output.GetAwaiter().GetResult()
            ErrorText = $errors.GetAwaiter().GetResult()
        }
    } finally { $process.Dispose() }
}

function Read-CliResult([Collections.IDictionary]$Check, $Result) {
    if ($Check['exitCode'] -ne 0) { throw "Packaged CLI failed ($($Check['exitCode'])): $($Check['name'])" }
    try { $data = $Result.Output | ConvertFrom-Json -AsHashtable -Depth 6 } catch { throw 'The packaged CLI returned invalid JSON.' }
    if ($data -isnot [Collections.IDictionary]) { throw 'The packaged CLI returned an unexpected JSON value.' }
    return $data
}

function Read-ExitDiagnostic($Result) {
    return ($Result.ErrorText.TrimEnd() -split '\r?\n')[-1].Trim()
}

function Test-PositiveNumber($Value) {
    return ($Value -is [double] -or $Value -is [long]) -and
        ![double]::IsNaN($Value) -and ![double]::IsInfinity($Value) -and $Value -gt 0
}

function Get-OutputPdf([string]$Path) {
    $item = Get-RegularItem $Path
    $bytes = [byte[]]::new(5)
    $stream = [IO.File]::OpenRead($item.FullName)
    try {
        if ($stream.Read($bytes, 0, $bytes.Length) -ne 5 -or [Text.Encoding]::ASCII.GetString($bytes) -cne '%PDF-') {
            throw 'New output failed the PDF signature check.'
        }
    } finally { $stream.Dispose() }
    return [ordered]@{ file = $item.Name; bytes = $item.Length; sha256 = Get-Sha256 $item.FullName }
}

$packager = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$package = & $packager -VerifyDirectory $PackageDirectory -ExpectedManifestSha256 $ExpectedManifestSha256
$packageManifest = Get-Content -LiteralPath (Join-Path $package.Directory 'package.json') -Raw | ConvertFrom-Json -AsHashtable
if (!$packageManifest['includesCommandLine']) { throw 'This release check requires a package built with -IncludeCommandLine.' }
$cli = Join-Path $package.Directory 'jueony-doc.exe'
$pdfInfo = Get-RegularItem $PdfInfoExecutable
if ($pdfInfo.Name -ine 'pdfinfo.exe') { throw 'Provide the local Poppler pdfinfo.exe verifier.' }
if ($ProbePage -gt [Math]::Min($HwpExpectedPages, $HwpxExpectedPages)) { throw 'The requested probe page must exist in both expected fixtures.' }

$fixtures = @(
    [pscustomobject]@{ Format = 'hwp'; Item = Get-RegularItem $HwpFile; Count = $HwpExpectedPages },
    [pscustomobject]@{ Format = 'hwpx'; Item = Get-RegularItem $HwpxFile; Count = $HwpxExpectedPages }
)
foreach ($fixture in $fixtures) {
    if ($fixture.Item.Extension -ine ".$($fixture.Format)" -or !$fixture.Item.Length) {
        throw "Expected a nonempty .$($fixture.Format) fixture."
    }
}
$receipt = if ($EditorTestReceipt) { Read-TestReceipt $EditorTestReceipt $packageManifest } else { [ordered]@{ status = 'NOT_SUPPLIED' } }
$pdfInfoDigest = Get-Sha256 $pdfInfo.FullName
$destination = Get-LocalPath $OutputDirectory
$parent = [IO.Path]::GetDirectoryName($destination)
if (!$parent) { throw 'Choose a new output folder below an existing local directory.' }
$null = Get-RegularItem $parent -Directory
if (Test-Path -LiteralPath $destination) { throw "Release check destination already exists: $destination" }
if ($destination.StartsWith($package.Directory + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Write release check evidence outside the portable package.'
}

$documents = @(
    foreach ($fixture in $fixtures) {
        [ordered]@{
            format = $fixture.Format
            expectedSourcePages = $fixture.Count
            sourceSha256 = Get-Sha256 $fixture.Item.FullName
            sourcePreservation = 'NOT_RUN'
            inspect = [ordered]@{ name = 'inspect'; status = 'NOT_RUN' }
            invalidRange = [ordered]@{ name = 'reject out-of-range export'; status = 'NOT_RUN' }
            export = [ordered]@{ name = 'export selected page'; status = 'NOT_RUN' }
            pdfInspection = [ordered]@{ name = 'parse PDF with Poppler'; status = 'NOT_RUN' }
            existingOutput = [ordered]@{ name = 'reject existing output'; status = 'NOT_RUN' }
        }
    }
)
$report = [ordered]@{
    schemaVersion = 1
    status = 'RUNNING'
    startedUtc = [DateTime]::UtcNow.ToString('o')
    environment = [ordered]@{
        windowsVersion = [Environment]::OSVersion.Version.ToString()
        osArchitecture = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
        powerShellVersion = $PSVersionTable.PSVersion.ToString()
        cliSearchPath = 'Windows and System32'
        pdfParser = 'Poppler pdfinfo'
        pdfInfoSha256 = $pdfInfoDigest
        processTimeoutSeconds = $TimeoutSeconds
    }
    package = [ordered]@{
        version = $package.Version
        target = $package.Target
        manifestSha256 = $package.ManifestSha256
        engine = $packageManifest['engine']
        preservation = 'NOT_RUN'
    }
    editorTestReceipt = $receipt
    probePage = $ProbePage
    documents = $documents
    manualChecks = [ordered]@{
        hancom2024Comparison = 'NOT_RUN'
        externalNetwork = 'NOT_RUN'
        networkDisconnected = 'NOT_RUN'
        physicalPrinting = 'NOT_RUN'
        nativeGui = 'NOT_RUN'
        cleanWindowsInstallation = 'NOT_RUN'
    }
}

$out = (New-Item -Path $destination -ItemType Directory).FullName
$active = $null
$failure = $null
$cliLease = $null
try {
    $cliLease = [IO.File]::Open($cli, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    $null = & $packager -VerifyDirectory $package.Directory -ExpectedManifestSha256 $ExpectedManifestSha256
    for ($index = 0; $index -lt $fixtures.Count; $index++) {
        $fixture = $fixtures[$index]
        $entry = $documents[$index]
        $format = $fixture.Format
        $source = $fixture.Item.FullName
        $target = Join-Path $out "$format-page-$ProbePage.pdf"

        $active = $entry.inspect
        $result = Invoke-ReleaseProcess $active $cli @('inspect', $source, "$ProbePage") $out
        $info = Read-CliResult $active $result
        if ($info['format'] -cne $format -or $info['page_count'] -ne $fixture.Count -or
            $info['pages'] -isnot [Collections.IList] -or $info['pages'].Count -ne 1) {
            throw "Unexpected source format, page count, or page selection for $format."
        }
        $page = $info['pages'][0]
        if ($page -isnot [Collections.IDictionary] -or $page['page'] -ne $ProbePage -or
            !(Test-PositiveNumber $page['width_dip']) -or !(Test-PositiveNumber $page['height_dip']) -or
            $page['table_count'] -isnot [long] -or $page['table_count'] -lt 0 -or
            $page['table_cell_count'] -isnot [long] -or $page['table_cell_count'] -lt 0) {
            throw "Unexpected inspected page geometry for $format."
        }
        $active['pageCount'] = $info['page_count']
        $active['page'] = [ordered]@{
            number = $page['page']; widthDip = $page['width_dip']; heightDip = $page['height_dip']
            tables = $page['table_count']; tableCells = $page['table_cell_count']
        }
        $active['status'] = 'PASS'

        $active = $entry.invalidRange
        $result = Invoke-ReleaseProcess $active $cli @('export-pdf', $source, $target, "$($fixture.Count + 1)") $out
        if ($active['exitCode'] -ne 2 -or (Read-ExitDiagnostic $result) -cne "Requested range exceeds $($fixture.Count) pages." -or
            (Test-Path -LiteralPath $target)) {
            throw "Invalid page export was not rejected without output for $format."
        }
        $active['status'] = 'PASS'

        $active = $entry.export
        $result = Invoke-ReleaseProcess $active $cli @('export-pdf', $source, $target, "$ProbePage") $out
        $info = Read-CliResult $active $result
        if ($info['format'] -cne 'pdf' -or $info['source_format'] -cne $format -or $info['source_page_count'] -ne $fixture.Count -or
            $info['first_page'] -ne $ProbePage -or $info['last_page'] -ne $ProbePage -or $info['page_count'] -ne 1) {
            throw "Unexpected PDF export receipt for $format."
        }
        $pdf = Get-OutputPdf $target
        $active['pdf'] = $pdf
        $active['fontFallbackWarning'] = $result.ErrorText -match '(?m)^WARN: fallback monospace font .+ not found\.'
        $active['status'] = 'PASS'

        $active = $entry.pdfInspection
        $result = Invoke-ReleaseProcess $active $pdfInfo.FullName @($target) $out
        $pages = [regex]::Matches($result.Output, '(?m)^Pages:[ \t]+([0-9]+)[ \t]*\r?$')
        if ($active['exitCode'] -ne 0 -or $pages.Count -ne 1 -or $pages[0].Groups[1].Value -cne '1') {
            throw "Poppler did not confirm one page in the exported $format PDF."
        }
        $active['pageCount'] = 1
        $active['status'] = 'PASS'

        $active = $entry.existingOutput
        $result = Invoke-ReleaseProcess $active $cli @('export-pdf', $source, $target, "$ProbePage") $out
        if ($active['exitCode'] -ne 1 -or (Read-ExitDiagnostic $result) -cne 'PDF export failed (TargetExists).' -or
            (Get-Sha256 $target) -cne $pdf['sha256']) {
            throw "An existing PDF was not preserved for $format."
        }
        $active['status'] = 'PASS'
    }
} catch {
    $failure = $_
    if ($active -and $active['status'] -eq 'RUNNING') { $active['status'] = 'FAIL' }
} finally { if ($cliLease) { $cliLease.Dispose() } }

for ($index = 0; $index -lt $fixtures.Count; $index++) {
    $entry = $documents[$index]
    $entry.sourcePreservation = 'FAIL'
    try {
        $source = (Get-RegularItem $fixtures[$index].Item.FullName).FullName
        if ((Get-Sha256 $source) -cne $entry.sourceSha256) { throw "Source bytes changed for $($entry.format)." }
        $entry.sourcePreservation = 'PASS'
    } catch { if (!$failure) { $failure = $_ } }
}
try {
    $null = & $packager -VerifyDirectory $package.Directory -ExpectedManifestSha256 $ExpectedManifestSha256
    $report.package.preservation = 'PASS'
} catch {
    $report.package.preservation = 'FAIL'
    if (!$failure) { $failure = $_ }
}
try {
    if ((Get-Sha256 $pdfInfo.FullName) -cne $pdfInfoDigest) { throw 'The Poppler verifier changed during the release check.' }
    $report.environment.pdfInfoPreservation = 'PASS'
} catch {
    $report.environment.pdfInfoPreservation = 'FAIL'
    if (!$failure) { $failure = $_ }
}
$report.status = if ($failure) { 'AUTOMATED_FAIL' } else { 'AUTOMATED_PASS' }
$report.finishedUtc = [DateTime]::UtcNow.ToString('o')
$reportFile = Join-Path $out 'release-check.json'
$json = $report | ConvertTo-Json -Depth 12
$stream = [IO.File]::Open($reportFile, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
try {
    $bytes = [Text.Encoding]::UTF8.GetBytes($json + "`n")
    $stream.Write($bytes, 0, $bytes.Length)
} finally { $stream.Dispose() }
if ($failure) { throw $failure }
[pscustomobject]@{ Status = $report.status; Report = $reportFile; Sha256 = Get-Sha256 $reportFile }
