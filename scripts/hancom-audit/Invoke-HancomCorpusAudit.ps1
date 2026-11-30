#requires -Version 5.1
# Hangul PC step for N041: open each corpus document in Hangul, append a marker, save in the same
# format, export a PDF, reopen the saved file. Bundle documents are never opened directly.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$BundleDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [ValidateSet('Automation', 'Manual')][string]$Mode = 'Automation',
    [string[]]$CaseId,
    [string]$JueonyCli,
    [switch]$Visible,
    [string]$SecurityModuleName = 'FilePathCheckerModule',
    # Start and close a separate Hangul process for every document instead of sharing one.
    [switch]$KeepSessionPerCase,
    [ValidateSet('SaveAs', 'PrintToPdf')][string]$PdfMethod = 'SaveAs',
    [string]$PrinterName = 'Hancom PDF'
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Import-Module (Join-Path $PSScriptRoot 'HancomAutomation.psm1') -Force

function Get-Prop($Object, [string]$Name) {
    if ($null -eq $Object) { return $null }
    $property = $Object.PSObject.Properties[$Name]
    if ($property) { return $property.Value }
    return $null
}

function Get-TextSha256([string]$Text) {
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try { $bytes = $algorithm.ComputeHash((New-Object Text.UTF8Encoding $false).GetBytes($Text)) }
    finally { $algorithm.Dispose() }
    return ([BitConverter]::ToString($bytes)).Replace('-', '').ToLowerInvariant()
}

function Test-Signature([string]$Path, [byte[]]$Expected) {
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
    try {
        $buffer = New-Object byte[] $Expected.Length
        if ($stream.Read($buffer, 0, $buffer.Length) -ne $buffer.Length) { return $false }
        for ($index = 0; $index -lt $buffer.Length; $index++) {
            if ($buffer[$index] -ne $Expected[$index]) { return $false }
        }
        return $true
    } finally {
        $stream.Dispose()
    }
}

function Read-PositiveInteger([string]$Prompt) {
    while ($true) {
        $answer = (Read-Host $Prompt).Trim()
        if ($answer -match '\A[1-9][0-9]{0,4}\z') { return [int]$answer }
        Write-Host 'Enter a page count from 1 to 99999.'
    }
}

function Read-YesNo([string]$Prompt) {
    while ($true) {
        $answer = (Read-Host "$Prompt [y/n]").Trim().ToLowerInvariant()
        if ($answer -eq 'y') { return $true }
        if ($answer -eq 'n') { return $false }
    }
}

# "powershell -File ... -CaseId a,b" passes one string, so split on commas here.
if ($CaseId) { $CaseId = @($CaseId | ForEach-Object { "$_".Split(',') } | ForEach-Object { $_.Trim() } | Where-Object { $_ }) }

$bundle = Read-HancomBundle -BundleDirectory $BundleDirectory
if ([IO.Path]::IsPathRooted($OutputDirectory)) { $output = [IO.Path]::GetFullPath($OutputDirectory) }
else { $output = [IO.Path]::GetFullPath((Join-Path (Get-Location).ProviderPath $OutputDirectory)) }
if (Test-Path -LiteralPath $output) { throw 'Choose a new output directory.' }
if ($output.StartsWith($bundle.Directory.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose an output directory outside the bundle.'
}

$selected = @($bundle.Cases)
if ($CaseId) {
    foreach ($wanted in $CaseId) {
        if (!@($bundle.Cases | Where-Object { $_.Id -ceq $wanted }).Count) { throw "Unknown case id: $wanted" }
    }
    $selected = @($bundle.Cases | Where-Object { $CaseId -ccontains $_.Id })
}
$markers = @{}
foreach ($case in @(Get-Prop $bundle.Corpus 'cases')) {
    $marker = Get-Prop (Get-Prop $case 'hancomEdit') 'endMarker'
    if ($marker) { $markers[[string](Get-Prop $case 'id')] = [string]$marker }
}

$out = (New-Item -ItemType Directory -Path $output).FullName
$work = (New-Item -ItemType Directory -Path (Join-Path $out 'work')).FullName
$saved = (New-Item -ItemType Directory -Path (Join-Path $out 'saved')).FullName
$pdf = (New-Item -ItemType Directory -Path (Join-Path $out 'pdf')).FullName
$caseRecords = (New-Item -ItemType Directory -Path (Join-Path $out 'cases')).FullName

$environment = & (Join-Path $PSScriptRoot 'Get-HancomEnvironment.ps1') -CorpusManifest (Join-Path $bundle.Directory 'corpus.json')
$cliSha = $null
if ($JueonyCli) { $cliSha = Get-HancomFileSha256 -Path $JueonyCli }

$session = $null
$automationVersion = $null
$securityModuleRegistered = $null
$startError = $null
if ($Mode -eq 'Automation' -and !$environment.hancom.comRegistered) {
    $startError = 'HWPFrame.HwpObject is not registered on this PC. Install Hangul 2024 or use -Mode Manual.'
}

function Get-Session {
    if ($script:session) { return $script:session }
    $created = New-HwpSession -Visible:$Visible -SecurityModuleName $SecurityModuleName
    $script:session = $created
    $script:automationVersion = $created.Version
    $script:securityModuleRegistered = $created.SecurityModuleRegistered
    if (!$created.SecurityModuleRegistered) {
        Write-Warning 'The file path security module is not registered. Approve the Hangul file access dialogs when they appear.'
    }
    return $created
}

function Reset-Session {
    if ($script:session) {
        try { Close-HwpSession -Session $script:session } catch { }
        $script:session = $null
    }
}

$results = @()
try {
    foreach ($case in $selected) {
        $id = $case.Id
        $format = $case.Format
        $upper = $format.ToUpperInvariant()
        $name = "$id.$format"
        $markerText = "HANCOM-N041-$id"
        if ($markers.ContainsKey($id)) { $markerText = $markers[$id] }
        $result = [ordered]@{
            id = $id
            format = $format
            sourceSha256 = [string](Get-Prop $case.Record 'sha256')
            workCopySha256 = $null
            opened = $false
            pageCountOriginal = $null
            textSha256Original = $null
            markerText = $markerText
            savedFile = $null
            savedSha256 = $null
            pdfFile = $null
            pdfSha256 = $null
            reopenPageCount = $null
            reopenMarkerFound = $null
            workCopyUnchanged = $null
            pdfMethod = $PdfMethod
            status = 'NOT_RUN'
            error = $null
        }
        if ($startError) {
            $result.error = $startError
            $results += [pscustomobject]$result
            continue
        }
        try {
            if ((Get-HancomFileSha256 -Path $case.DocumentPath) -cne $result.sourceSha256) {
                throw 'The bundle document no longer matches its sealed SHA-256.'
            }
            $workCopy = Join-Path $work $name
            [IO.File]::Copy($case.DocumentPath, $workCopy)
            $result.workCopySha256 = Get-HancomFileSha256 -Path $workCopy
            if ($result.workCopySha256 -cne $result.sourceSha256) { throw 'The work copy differs from the bundle document.' }
            $savedTarget = Join-Path $saved $name
            $pdfTarget = Join-Path $pdf "$id-$format.pdf"

            if ($Mode -eq 'Automation') {
                $current = Get-Session
                $null = Open-HwpDocument -Session $current -Path $workCopy -Format $upper
                $result.opened = $true
                $result.pageCountOriginal = Get-HwpPageCount -Session $current
                $result.textSha256Original = Get-TextSha256 (Get-HwpText -Session $current)
                Add-HwpEndMarker -Session $current -Text $markerText
                $null = Save-HwpDocumentAs -Session $current -Path $savedTarget -Format $upper
                $null = Export-HwpPdf -Session $current -Path $pdfTarget -Method $PdfMethod -PrinterName $PrinterName
                Close-HwpDocument -Session $current
                $null = Open-HwpDocument -Session $current -Path $savedTarget -Format $upper
                $result.reopenPageCount = Get-HwpPageCount -Session $current
                $result.reopenMarkerFound = (Get-HwpText -Session $current).Contains($markerText)
                Close-HwpDocument -Session $current
            } else {
                $markerFile = Join-Path $caseRecords "$id-$format-marker.txt"
                [IO.File]::WriteAllText($markerFile, $markerText, (New-Object Text.UTF8Encoding $true))
                Write-Host ''
                Write-Host "=== $name ==="
                Write-Host "1. Open this copy in Hangul 2024:        $workCopy"
                Write-Host '2. Note the page count shown in the status bar.'
                Write-Host '3. Press Ctrl+PageDown, press Enter, and paste the one-line marker from:'
                Write-Host "                                          $markerFile"
                Write-Host "4. Save As ($upper, same format) to:       $savedTarget"
                Write-Host "5. Save or print the edited document as PDF to: $pdfTarget"
                Write-Host '6. Close the document, open the saved file again, note its page count and check the marker.'
                Write-Host '7. Close the document without saving.'
                $null = Read-Host 'Press Enter when the seven steps are done'
                $result.opened = Read-YesNo 'Did Hangul open the copy without an error or repair message?'
                $result.pageCountOriginal = Read-PositiveInteger 'Page count before the edit'
                $result.reopenPageCount = Read-PositiveInteger 'Page count of the reopened saved file'
                $result.reopenMarkerFound = Read-YesNo 'Is the marker the last paragraph of the reopened file?'
            }

            foreach ($produced in $savedTarget, $pdfTarget) {
                if (!(Test-Path -LiteralPath $produced -PathType Leaf) -or (Get-Item -LiteralPath $produced).Length -eq 0) {
                    throw "Expected output is missing or empty: $produced"
                }
            }
            $signature = [byte[]](0x50, 0x4B, 0x03, 0x04)
            if ($format -eq 'hwp') { $signature = [byte[]](0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1) }
            if (!(Test-Signature $savedTarget $signature)) { throw "The saved file is not a $upper container." }
            if (!(Test-Signature $pdfTarget ([byte[]](0x25, 0x50, 0x44, 0x46, 0x2D)))) { throw 'The exported file is not a PDF.' }
            $result.savedFile = "saved/$name"
            $result.savedSha256 = Get-HancomFileSha256 -Path $savedTarget
            $result.pdfFile = "pdf/$id-$format.pdf"
            $result.pdfSha256 = Get-HancomFileSha256 -Path $pdfTarget
            $result.workCopyUnchanged = ((Get-HancomFileSha256 -Path $workCopy) -ceq $result.workCopySha256)
            if ($result.savedSha256 -ceq $result.sourceSha256) { throw 'The saved file is byte-identical to the source; the edit was not saved.' }
            if (!$result.opened) { throw 'The operator reported that Hangul did not open the copy cleanly.' }
            if (!$result.reopenMarkerFound) { throw 'The marker was not found after reopening the saved file.' }
            $result.status = 'PASS'
        } catch {
            $result.status = 'FAIL'
            $result.error = $_.Exception.Message
            if ($Mode -eq 'Automation') { Reset-Session }
        }
        if ($Mode -eq 'Automation' -and $KeepSessionPerCase) { Reset-Session }
        $record = [pscustomobject]$result
        $null = Write-HancomJson -Path (Join-Path $caseRecords "$id-$format.json") -Value $record -Depth 6
        $results += $record
        Write-Host "$($record.status) $name $($record.error)"
    }
} finally {
    Reset-Session
}

# Input SHA invariance: every bundle member is hashed again.
$bundleUnchanged = $true
$bundleError = $null
try { $null = Read-HancomBundle -BundleDirectory $bundle.Directory }
catch { $bundleUnchanged = $false; $bundleError = $_.Exception.Message }

$notPassed = @($results | Where-Object { $_.status -ne 'PASS' })
$status = 'HANCOM_RUN_COMPLETE'
if ($notPassed.Count -or !$bundleUnchanged) { $status = 'HANCOM_RUN_INCOMPLETE' }
if (!@($results | Where-Object { $_.status -ne 'NOT_RUN' }).Count) { $status = 'NOT_RUN' }

$report = [pscustomobject]@{
    schema = 1
    kind = 'n041-hancom-run'
    createdUtc = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    mode = $Mode
    status = $status
    engineFingerprintId = $bundle.EngineFingerprintId
    package = $bundle.Data.package
    bundleSha256 = Get-HancomFileSha256 -Path (Join-Path $bundle.Directory 'bundle.json')
    bundleUnchanged = $bundleUnchanged
    bundleError = $bundleError
    jueonyCliSha256 = $cliSha
    hancom = [pscustomobject]@{
        version = $environment.hancom.version
        executablePath = $environment.hancom.executablePath
        executableSha256 = $environment.hancom.executableSha256
        isHangul2024 = $environment.hancom.isHangul2024
        automationVersion = $automationVersion
        securityModuleRegistered = $securityModuleRegistered
    }
    environment = $environment
    cases = @($results)
}
$null = Write-HancomJson -Path (Join-Path $out 'hancom-results.json') -Value $report -Depth 12

[pscustomobject]@{
    Status = $status
    OutputDirectory = $out
    Results = Join-Path $out 'hancom-results.json'
    Passed = @($results | Where-Object { $_.status -eq 'PASS' }).Count
    Failed = @($results | Where-Object { $_.status -eq 'FAIL' }).Count
    NotRun = @($results | Where-Object { $_.status -eq 'NOT_RUN' }).Count
}
if ($startError) { throw $startError }
if (!$bundleUnchanged) { throw "A bundle input changed during the run: $bundleError" }
if ($notPassed.Count) { throw "$($notPassed.Count) case(s) did not pass. See hancom-results.json." }
