#requires -Version 5.1
<#
.SYNOPSIS
N042 step 1 (Hangul PC). Opens each sealed bundle document in Hangul without editing
and collects the Hangul PDF (Save as PDF) and, optionally, the printer-path PDF.

.DESCRIPTION
Runs on Windows PowerShell 5.1 or PowerShell 7. The bundle is read only. Every output
goes below a new -OutputDirectory. The script never trusts an automation call: each
PDF is checked for existence, a stable size and the %PDF- signature before it is recorded.

-Mode Automation drives Hangul through HancomAutomation.psm1.
-Mode Manual writes MANUAL-STEPS.txt, waits for the operator to export from the Hangul
UI into the expected file names and to create manual-done.txt, then only validates.

-JueonyCli re-exports the Jueony PDF on this PC with the packaged jueony-doc.exe so both
producers use the same installed fonts. The CLI must match bundle.json package.cliSha256.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$BundleDirectory,
    [Parameter(Mandatory = $true)][string]$OutputDirectory,
    [ValidateSet('Automation', 'Manual')][string]$Mode = 'Automation',
    [string[]]$CaseId,
    [string]$PrinterName,
    [switch]$Visible,
    [string]$SecurityModuleName,
    [string]$HancomExecutable,
    [string]$JueonyCli,
    [ValidateRange(1, 1440)][int]$ManualTimeoutMinutes = 120,
    [ValidateRange(5, 3600)][int]$FileTimeoutSeconds = 120
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Get-Sha256Lower([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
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
    return ([IO.File]::ReadAllText($Path, [Text.Encoding]::UTF8) | ConvertFrom-Json)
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

function Resolve-BundleFile([string]$Root, [string]$Relative) {
    if ([string]::IsNullOrEmpty($Relative)) { throw 'A bundle path is empty.' }
    $current = $Root
    foreach ($segment in $Relative.Split('/')) {
        if ($segment -notmatch '\A[A-Za-z0-9_][A-Za-z0-9._-]*\z' -or $segment.EndsWith('.')) {
            throw "Unsafe bundle path: $Relative"
        }
        $current = Join-Path $current $segment
    }
    if (!(Test-Path -LiteralPath $current -PathType Leaf)) { throw "Bundle file is missing: $Relative" }
    $item = Get-Item -LiteralPath $current -Force
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Bundle file is a reparse point: $Relative" }
    return $item.FullName
}

function Get-LocalEngineFingerprintId($Engine) {
    $text = [string]::Format([Globalization.CultureInfo]::InvariantCulture, "{0}`n{1}`n{2}`n{3}",
        (Get-Required $Engine 'commit'), (Get-Required $Engine 'sourceId'),
        (Get-Required $Engine 'patchCount'), (Get-Required $Engine 'sourceManifestSha256'))
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try { $bytes = $algorithm.ComputeHash([Text.Encoding]::UTF8.GetBytes($text)) }
    finally { $algorithm.Dispose() }
    return ([BitConverter]::ToString($bytes)).Replace('-', '').ToLowerInvariant()
}

function Wait-StableFile([string]$Path, [int]$TimeoutSeconds) {
    $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
    $lastLength = -1L
    while ([DateTime]::UtcNow -lt $deadline) {
        if (Test-Path -LiteralPath $Path -PathType Leaf) {
            $length = (Get-Item -LiteralPath $Path -Force).Length
            if ($length -gt 0 -and $length -eq $lastLength) {
                try {
                    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::None)
                    $stream.Dispose()
                    return $true
                } catch {
                    $lastLength = -1L
                }
            } else {
                $lastLength = $length
            }
        }
        Start-Sleep -Milliseconds 500
    }
    return $false
}

function Get-PdfDefect([string]$Path, [int]$TimeoutSeconds) {
    if (!(Wait-StableFile $Path $TimeoutSeconds)) { return 'the PDF is missing, empty or still locked' }
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        if ($stream.Length -lt 8) { return 'the PDF is too small' }
        $buffer = New-Object byte[] 5
        $null = $stream.Read($buffer, 0, 5)
    } finally {
        $stream.Dispose()
    }
    if ([Text.Encoding]::ASCII.GetString($buffer) -cne '%PDF-') { return 'the file has no %PDF- signature' }
    return $null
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

function Invoke-LocalTool([string]$FilePath, [string[]]$Arguments, [int]$TimeoutSeconds) {
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = $FilePath
    $start.Arguments = ConvertTo-ArgumentString $Arguments
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $timedOut = !$process.WaitForExit($TimeoutSeconds * 1000)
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

function Get-PrinterRecord([string]$Name) {
    if (!$Name) { return $null }
    $driver = $null
    try {
        $key = 'HKLM:\SYSTEM\CurrentControlSet\Control\Print\Printers\' + $Name
        if (Test-Path -LiteralPath $key) {
            $driver = [string](Get-Prop (Get-ItemProperty -LiteralPath $key -ErrorAction Stop) 'Printer Driver')
        }
    } catch {
        $driver = $null
    }
    if (!$driver) { Write-Warning "The printer '$Name' was not found among local printers. The print step may fail." }
    return [ordered]@{ name = $Name; driver = $driver; locallyRegistered = [bool]$driver }
}

# ---- Inputs (nothing is written before these checks pass) ----
$bundleRoot = Resolve-ExistingDirectory $BundleDirectory 'The bundle directory'
$bundlePath = Join-Path $bundleRoot 'bundle.json'
if (!(Test-Path -LiteralPath $bundlePath -PathType Leaf)) { throw 'bundle.json is missing from the bundle directory.' }
$bundleSha = Get-Sha256Lower $bundlePath
$bundle = Read-JsonFile $bundlePath
if ([int](Get-Required $bundle 'schema') -ne 1 -or [string](Get-Required $bundle 'kind') -cne 'hancom-audit-bundle') {
    throw 'Unsupported bundle schema or kind.'
}
$engine = Get-Required $bundle 'engine'
$fingerprint = Get-LocalEngineFingerprintId $engine
if ($fingerprint -cne [string](Get-Required $bundle 'engineFingerprintId')) {
    throw 'bundle.json engineFingerprintId does not match its engine record.'
}
$package = Get-Required $bundle 'package'

$modulePath = Join-Path $PSScriptRoot 'HancomAutomation.psm1'
$moduleLoaded = $false
if (Test-Path -LiteralPath $modulePath -PathType Leaf) {
    Import-Module $modulePath -Force
    $moduleLoaded = $true
} elseif ($Mode -eq 'Automation') {
    throw 'HancomAutomation.psm1 must be beside this script for -Mode Automation.'
}
if ($moduleLoaded -and (Get-Command -Name Read-HancomBundle -ErrorAction SilentlyContinue)) {
    $null = Read-HancomBundle -BundleDirectory $bundleRoot
}

$allCases = @(Get-Required $bundle 'cases')
if ($CaseId) {
    foreach ($wanted in $CaseId) {
        if (@($allCases | Where-Object { [string]$_.id -ceq $wanted }).Count -eq 0) { throw "Unknown case id: $wanted" }
    }
}
$names = New-Object 'System.Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
$plans = @(foreach ($case in $allCases) {
    $id = [string](Get-Required $case 'id')
    if ($CaseId -and ($CaseId -cnotcontains $id)) { continue }
    $format = ([string](Get-Required $case 'format')).ToLowerInvariant()
    if ($id -notmatch '\A[A-Za-z0-9][A-Za-z0-9._-]*\z') { throw "Unsafe case id: $id" }
    if ($format -cne 'hwp' -and $format -cne 'hwpx') { throw "Unsupported format for ${id}: $format" }
    if (!$names.Add("$id-$format")) { throw "Duplicate bundle case: $id-$format" }
    $source = Resolve-BundleFile $bundleRoot ([string](Get-Required $case 'file'))
    $expected = ([string](Get-Required $case 'sha256')).ToLowerInvariant()
    $actual = Get-Sha256Lower $source
    if ($actual -cne $expected) { throw "Bundle document SHA-256 mismatch: $id.$format" }
    [pscustomobject]@{ Id = $id; Format = $format; Name = "$id-$format"; Source = $source; Sha256 = $actual }
})
if (!$plans.Count) { throw 'No bundle case was selected.' }

$cliPath = $null
$cliSha = $null
if ($JueonyCli) {
    $cliPath = (Resolve-Path -LiteralPath $JueonyCli).ProviderPath
    $cliSha = Get-Sha256Lower $cliPath
    if ($cliSha -cne ([string](Get-Required $package 'cliSha256')).ToLowerInvariant()) {
        throw 'The supplied jueony-doc.exe differs from bundle.json package.cliSha256.'
    }
}

$environmentScript = Join-Path $PSScriptRoot 'Get-HancomEnvironment.ps1'
if (!(Test-Path -LiteralPath $environmentScript -PathType Leaf)) {
    throw 'Get-HancomEnvironment.ps1 must be beside this script.'
}
# The corpus manifest names the fonts whose fingerprints the comparison reports.
$environment = @(& $environmentScript -CorpusManifest (Join-Path $bundleRoot 'corpus.json')) | Select-Object -Last 1
$hancomNode = Get-Prop $environment 'hancom'
if ($null -eq $hancomNode) { $hancomNode = $environment }
$hancomVersion = Get-Prop $hancomNode 'version'
$hancomPath = Get-Prop $hancomNode 'executablePath'
$hancomSha = Get-Prop $hancomNode 'executableSha256'
if ($HancomExecutable) {
    $hancomPath = (Resolve-Path -LiteralPath $HancomExecutable).ProviderPath
    $hancomSha = $null
    $hancomVersion = (Get-Item -LiteralPath $hancomPath).VersionInfo.FileVersion
}
if ($hancomPath -and !$hancomSha -and (Test-Path -LiteralPath ([string]$hancomPath) -PathType Leaf)) {
    $hancomSha = Get-Sha256Lower ([string]$hancomPath)
}
if (!$hancomVersion -and !$hancomSha) {
    Write-Warning 'Hangul was not identified. Pass -HancomExecutable <path to Hwp.exe>; the comparison blocks every case otherwise.'
}
$printer = Get-PrinterRecord $PrinterName

# ---- Outputs ----
$outputFull = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
if (Test-Path -LiteralPath $outputFull) { throw 'Choose a new output directory.' }
$out = (New-Item -ItemType Directory -Path $outputFull).FullName
$workDirectory = (New-Item -ItemType Directory -Path (Join-Path $out 'work')).FullName
$saveDirectory = (New-Item -ItemType Directory -Path (Join-Path $out 'hancom-pdf')).FullName
$printDirectory = $null
if ($PrinterName) { $printDirectory = (New-Item -ItemType Directory -Path (Join-Path $out 'hancom-print')).FullName }
$localDirectory = $null
if ($cliPath) { $localDirectory = (New-Item -ItemType Directory -Path (Join-Path $out 'jueony-pdf-local')).FullName }

$records = @(foreach ($plan in $plans) {
    $copy = Join-Path $workDirectory ($plan.Id + '.' + $plan.Format)
    [IO.File]::Copy($plan.Source, $copy)
    $record = [ordered]@{
        id = $plan.Id
        format = $plan.Format
        sourceSha256 = $plan.Sha256
        workCopy = 'work/' + $plan.Id + '.' + $plan.Format
        workCopyUnchanged = $null
        hancomPageCount = $null
        savePdf = 'hancom-pdf/' + $plan.Name + '.pdf'
        savePdfSha256 = $null
        printPdf = $null
        printPdfSha256 = $null
        jueonyLocalPdf = $null
        jueonyLocalPdfSha256 = $null
        jueonyLocalMatchesBundle = $null
        status = 'FAIL'
        error = $null
    }
    if ($PrinterName) { $record['printPdf'] = 'hancom-print/' + $plan.Name + '.pdf' }
    [pscustomobject]@{ Plan = $plan; Copy = $copy; Record = $record }
})

$automationVersion = $null
$securityModuleRegistered = $null
if ($Mode -eq 'Automation') {
    $sessionArguments = @{}
    if ($Visible) { $sessionArguments['Visible'] = $true }
    if ($SecurityModuleName) { $sessionArguments['SecurityModuleName'] = $SecurityModuleName }
    $session = New-HwpSession @sessionArguments
    try {
        $automationVersion = [string](Get-Prop $session 'Version')
        $securityModuleRegistered = Get-Prop $session 'SecurityModuleRegistered'
        foreach ($entry in $records) {
            $record = $entry.Record
            try {
                $null = Open-HwpDocument -Session $session -Path $entry.Copy -Format $entry.Plan.Format.ToUpperInvariant()
                $record['hancomPageCount'] = [int](Get-HwpPageCount -Session $session)
                $null = Export-HwpPdf -Session $session -Path (Join-Path $saveDirectory ($entry.Plan.Name + '.pdf')) -Method SaveAs
                if ($PrinterName) {
                    $null = Export-HwpPdf -Session $session -Path (Join-Path $printDirectory ($entry.Plan.Name + '.pdf')) `
                        -Method PrintToPdf -PrinterName $PrinterName
                }
            } catch {
                $record['error'] = $_.Exception.Message
            } finally {
                try { $null = Close-HwpDocument -Session $session }
                catch { if (!$record['error']) { $record['error'] = 'Close failed: ' + $_.Exception.Message } }
            }
        }
    } finally {
        try { $null = Close-HwpSession -Session $session } catch { Write-Warning ('Hangul did not close cleanly: ' + $_.Exception.Message) }
    }
} else {
    $steps = New-Object System.Collections.ArrayList
    $null = $steps.Add('N042 manual Hangul export. Do not edit or save any document.')
    $null = $steps.Add('Print options when a printer is used: paper as stored in the document, scale 100 percent,')
    $null = $steps.Add('no fit-to-paper, one page per sheet, all pages, no duplex booklet or poster modes.')
    $null = $steps.Add('')
    foreach ($entry in $records) {
        $null = $steps.Add('[' + $entry.Plan.Name + ']')
        $null = $steps.Add('  1. Open in Hangul: ' + $entry.Copy)
        $null = $steps.Add('  2. Read the total page count in the status bar and write it in manual-page-counts.txt.')
        $null = $steps.Add('  3. File > Save as PDF to: ' + (Join-Path $saveDirectory ($entry.Plan.Name + '.pdf')))
        if ($PrinterName) {
            $null = $steps.Add("  4. File > Print with printer '$PrinterName' to: " + (Join-Path $printDirectory ($entry.Plan.Name + '.pdf')))
        }
        $null = $steps.Add('  5. Close the document and answer No when asked to save.')
        $null = $steps.Add('')
    }
    $donePath = Join-Path $out 'manual-done.txt'
    $null = $steps.Add('When every file above exists, create an empty file: ' + $donePath)
    Write-NewTextFile (Join-Path $out 'MANUAL-STEPS.txt') (($steps -join "`r`n") + "`r`n")
    $countsPath = Join-Path $out 'manual-page-counts.txt'
    Write-NewTextFile $countsPath ((@($records | ForEach-Object { $_.Plan.Name + '=' }) -join "`r`n") + "`r`n")
    $steps | ForEach-Object { Write-Host $_ }
    $deadline = [DateTime]::UtcNow.AddMinutes($ManualTimeoutMinutes)
    while (!(Test-Path -LiteralPath $donePath -PathType Leaf) -and [DateTime]::UtcNow -lt $deadline) {
        Start-Sleep -Seconds 2
    }
    $finished = Test-Path -LiteralPath $donePath -PathType Leaf
    $counts = @{}
    foreach ($line in [IO.File]::ReadAllLines($countsPath, [Text.Encoding]::UTF8)) {
        $match = [regex]::Match($line, '\A\s*([A-Za-z0-9._-]+)\s*=\s*(\d+)\s*\z')
        if ($match.Success) { $counts[$match.Groups[1].Value] = [int]$match.Groups[2].Value }
    }
    foreach ($entry in $records) {
        if (!$finished) { $entry.Record['error'] = 'The manual step timed out before manual-done.txt was created.' }
        if ($counts.ContainsKey($entry.Plan.Name)) { $entry.Record['hancomPageCount'] = $counts[$entry.Plan.Name] }
    }
}

# ---- Validate every claimed output instead of trusting the export call ----
foreach ($entry in $records) {
    $record = $entry.Record
    $plan = $entry.Plan
    $record['workCopyUnchanged'] = ((Get-Sha256Lower $entry.Copy) -ceq $plan.Sha256)
    if ($record['error']) { continue }
    if (!$record['workCopyUnchanged']) { $record['error'] = 'The work copy changed although the step must not edit or save.'; continue }
    $savePath = Join-Path $saveDirectory ($plan.Name + '.pdf')
    $defect = Get-PdfDefect $savePath $FileTimeoutSeconds
    if ($defect) { $record['error'] = "Save-as PDF: $defect"; continue }
    $record['savePdfSha256'] = Get-Sha256Lower $savePath
    if ($PrinterName) {
        $printPath = Join-Path $printDirectory ($plan.Name + '.pdf')
        $defect = Get-PdfDefect $printPath $FileTimeoutSeconds
        if ($defect) { $record['error'] = "Printer PDF: $defect"; continue }
        $record['printPdfSha256'] = Get-Sha256Lower $printPath
    }
    if ($cliPath) {
        $localPath = Join-Path $localDirectory ($plan.Name + '.pdf')
        $run = Invoke-LocalTool $cliPath @('export-pdf', $plan.Source, $localPath) $FileTimeoutSeconds
        $defect = $null
        if ($run.TimedOut -or $run.ExitCode -ne 0) {
            $defect = 'jueony-doc export-pdf failed with exit ' + $run.ExitCode
        } else {
            $defect = Get-PdfDefect $localPath $FileTimeoutSeconds
        }
        if ($defect) { $record['error'] = "Local Jueony PDF: $defect"; continue }
        $record['jueonyLocalPdf'] = 'jueony-pdf-local/' + $plan.Name + '.pdf'
        $record['jueonyLocalPdfSha256'] = Get-Sha256Lower $localPath
        $bundleCase = @($allCases | Where-Object { [string]$_.id -ceq $plan.Id -and ([string]$_.format).ToLowerInvariant() -ceq $plan.Format })[0]
        $record['jueonyLocalMatchesBundle'] =
            ($record['jueonyLocalPdfSha256'] -ceq ([string](Get-Prop $bundleCase 'jueonyPdfSha256')).ToLowerInvariant())
    }
    $record['status'] = 'EXPORTED'
}

foreach ($plan in $plans) {
    if ((Get-Sha256Lower $plan.Source) -cne $plan.Sha256) { throw "A bundle document changed during the run: $($plan.Name)" }
}
if ((Get-Sha256Lower $bundlePath) -cne $bundleSha) { throw 'bundle.json changed during the run.' }
if ($cliPath -and (Get-Sha256Lower $cliPath) -cne $cliSha) { throw 'jueony-doc.exe changed during the run.' }

$failed = @($records | Where-Object { $_.Record['status'] -cne 'EXPORTED' })
$setStatus = 'EXPORTED'
if ($failed.Count) { $setStatus = 'INCOMPLETE' }
$result = [ordered]@{
    schema = 1
    kind = 'n042-hancom-print-set'
    createdUtc = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ', [Globalization.CultureInfo]::InvariantCulture)
    mode = $Mode
    status = $setStatus
    engineFingerprintId = $fingerprint
    engine = $engine
    package = $package
    bundleManifestSha256 = $bundleSha
    corpusManifestSha256 = Get-Prop $bundle 'corpusManifestSha256'
    hancom = [ordered]@{
        version = $hancomVersion
        automationVersion = $automationVersion
        executablePath = $hancomPath
        executableSha256 = $hancomSha
        securityModuleRegistered = $securityModuleRegistered
    }
    printer = $printer
    jueonyCliSha256 = $cliSha
    powershellVersion = $PSVersionTable.PSVersion.ToString()
    environment = $environment
    cases = @($records | ForEach-Object { $_.Record })
}
Write-NewTextFile (Join-Path $out 'hancom-print-set.json') (($result | ConvertTo-Json -Depth 12) + "`n")

if ($failed.Count) {
    $summary = @($failed | ForEach-Object { $_.Plan.Name + ': ' + $_.Record['error'] }) -join [Environment]::NewLine
    throw "Hangul print set is incomplete. See hancom-print-set.json.$([Environment]::NewLine)$summary"
}
[pscustomobject]@{
    Status = $setStatus
    Directory = $out
    Record = Join-Path $out 'hancom-print-set.json'
    EngineFingerprintId = $fingerprint
    CaseCount = $records.Count
}
