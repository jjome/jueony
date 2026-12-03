#requires -Version 5.1
# Shared helpers for the Hangul 2024 audit kits (N041 corpus audit, N042 print comparison).
# Runs on Windows PowerShell 5.1 and PowerShell 7. Keep this file ASCII-only.
# The HWPFrame.HwpObject calls were written without access to a Hangul installation.
# Every call checks its own result instead of assuming success. See
# docs/native-editor-hancom-audit.md, section "unverified assumptions".

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Get-HancomMember($Object, [string]$Name) {
    if ($null -eq $Object) { return $null }
    if ($Object -is [Collections.IDictionary]) {
        if ($Object.Contains($Name)) { return $Object[$Name] }
        return $null
    }
    $property = $Object.PSObject.Properties[$Name]
    if ($property) { return $property.Value }
    return $null
}

function Get-HancomFullPath([string]$Path) {
    if ([string]::IsNullOrWhiteSpace($Path)) { throw 'An empty path was supplied.' }
    $base = (Get-Location).ProviderPath
    if ([IO.Path]::IsPathRooted($Path)) { return [IO.Path]::GetFullPath($Path) }
    return [IO.Path]::GetFullPath((Join-Path $base $Path))
}

function Get-HancomFileSha256 {
    [CmdletBinding()]
    param([Parameter(Mandatory)][string]$Path)
    $full = Get-HancomFullPath $Path
    $stream = [IO.File]::Open($full, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        $algorithm = [Security.Cryptography.SHA256]::Create()
        try { $bytes = $algorithm.ComputeHash($stream) }
        finally { $algorithm.Dispose() }
    } finally {
        $stream.Dispose()
    }
    return ([BitConverter]::ToString($bytes)).Replace('-', '').ToLowerInvariant()
}

function Get-EngineFingerprintId {
    [CmdletBinding()]
    param([Parameter(Mandatory)]$Engine)
    $commit = Get-HancomMember $Engine 'commit'
    $sourceId = Get-HancomMember $Engine 'sourceId'
    $patchCount = Get-HancomMember $Engine 'patchCount'
    $sourceManifest = Get-HancomMember $Engine 'sourceManifestSha256'
    if ($commit -isnot [string] -or $commit -cnotmatch '\A[0-9a-f]{40}\z' -or
        $sourceId -isnot [string] -or $sourceId -cnotmatch '\A[0-9a-f]{16}\z' -or
        $sourceManifest -isnot [string] -or $sourceManifest -cnotmatch '\A[0-9a-f]{64}\z' -or
        $null -eq $patchCount -or "$patchCount" -cnotmatch '\A[1-9][0-9]{0,5}\z') {
        throw 'The engine record needs commit, sourceId, patchCount and sourceManifestSha256.'
    }
    $count = ([long]"$patchCount").ToString([Globalization.CultureInfo]::InvariantCulture)
    $text = $commit + "`n" + $sourceId + "`n" + $count + "`n" + $sourceManifest
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try { $bytes = $algorithm.ComputeHash((New-Object Text.UTF8Encoding $false).GetBytes($text)) }
    finally { $algorithm.Dispose() }
    return ([BitConverter]::ToString($bytes)).Replace('-', '').ToLowerInvariant()
}

function Write-HancomJson {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)]$Value,
        [int]$Depth = 12
    )
    $full = Get-HancomFullPath $Path
    $json = ConvertTo-Json -InputObject $Value -Depth $Depth
    $bytes = (New-Object Text.UTF8Encoding $false).GetBytes($json + "`n")
    # CreateNew refuses to replace an existing file.
    $stream = [IO.File]::Open($full, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try { $stream.Write($bytes, 0, $bytes.Length) }
    finally { $stream.Dispose() }
    return $full
}

function ConvertTo-HancomArgument([string]$Value) {
    if ($Value.Length -gt 0 -and $Value -notmatch '[\s"]') { return $Value }
    $backslash = [char]92
    $quote = [char]34
    $builder = New-Object Text.StringBuilder
    [void]$builder.Append($quote)
    $pending = 0
    foreach ($character in $Value.ToCharArray()) {
        if ($character -eq $backslash) { $pending++; continue }
        if ($character -eq $quote) {
            [void]$builder.Append($backslash, ($pending * 2 + 1))
            [void]$builder.Append($quote)
            $pending = 0
            continue
        }
        if ($pending -gt 0) { [void]$builder.Append($backslash, $pending); $pending = 0 }
        [void]$builder.Append($character)
    }
    if ($pending -gt 0) { [void]$builder.Append($backslash, ($pending * 2)) }
    [void]$builder.Append($quote)
    return $builder.ToString()
}

function Invoke-HancomTool {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$FilePath,
        [string[]]$ArgumentList = @(),
        [int]$TimeoutSeconds = 120,
        [string]$WorkingDirectory
    )
    $executable = Get-HancomFullPath $FilePath
    if (!(Test-Path -LiteralPath $executable -PathType Leaf)) { throw "Tool not found: $executable" }
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = $executable
    $start.Arguments = (@($ArgumentList | ForEach-Object { ConvertTo-HancomArgument ([string]$_) }) -join ' ')
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    if ($WorkingDirectory) { $start.WorkingDirectory = Get-HancomFullPath $WorkingDirectory }
    else { $start.WorkingDirectory = [IO.Path]::GetDirectoryName($executable) }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $timedOut = !$process.WaitForExit($TimeoutSeconds * 1000)
        if ($timedOut) {
            try { $process.Kill() } catch { }
            $process.WaitForExit()
        } else {
            # Flush the asynchronous readers.
            $process.WaitForExit()
        }
        $exitCode = $process.ExitCode
        return [pscustomobject]@{
            ExitCode = $exitCode
            StdOut = $stdout.GetAwaiter().GetResult()
            StdErr = $stderr.GetAwaiter().GetResult()
            TimedOut = $timedOut
        }
    } finally {
        $process.Dispose()
    }
}

function Assert-HancomSession($Session) {
    if ($null -eq $Session -or $null -eq (Get-HancomMember $Session 'Hwp')) {
        throw 'A session created by New-HwpSession is required.'
    }
}

function Get-HancomFileSignature([string]$Path, [int]$Count) {
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
    try {
        $buffer = New-Object byte[] $Count
        $read = $stream.Read($buffer, 0, $Count)
        if ($read -lt $Count) { return ,(New-Object byte[] 0) }
        return ,$buffer
    } finally {
        $stream.Dispose()
    }
}

function Test-HancomSignature([string]$Path, [string]$Kind) {
    $expected = switch ($Kind) {
        'HWP' { [byte[]](0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1) }
        'HWPX' { [byte[]](0x50, 0x4B, 0x03, 0x04) }
        'PDF' { [byte[]](0x25, 0x50, 0x44, 0x46, 0x2D) }
        default { throw "Unknown signature kind: $Kind" }
    }
    $actual = Get-HancomFileSignature $Path $expected.Length
    if ($actual.Length -ne $expected.Length) { return $false }
    for ($index = 0; $index -lt $expected.Length; $index++) {
        if ($actual[$index] -ne $expected[$index]) { return $false }
    }
    return $true
}

function Wait-HancomOutputFile([string]$Path, [int]$TimeoutSeconds, [switch]$HeldOpenByHangul) {
    # Printing and PDF export may finish after the automation call returns.
    # After SaveAs, Hangul keeps the saved document open and locked, so an exclusive
    # open never succeeds there; a stable nonzero length is the completion signal instead.
    $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
    $lastLength = -1L
    while ([DateTime]::UtcNow -lt $deadline) {
        if (Test-Path -LiteralPath $Path -PathType Leaf) {
            $length = (Get-Item -LiteralPath $Path -Force).Length
            if ($length -gt 0 -and $length -eq $lastLength -and $HeldOpenByHangul) { return $true }
            if ($length -gt 0 -and $length -eq $lastLength) {
                try {
                    $probe = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::None)
                    $probe.Dispose()
                    return $true
                } catch { }
            }
            $lastLength = $length
        }
        Start-Sleep -Milliseconds 500
    }
    return $false
}

function New-HwpSession {
    [CmdletBinding()]
    param(
        [switch]$Visible,
        [string]$SecurityModuleName = 'FilePathCheckerModule',
        # Optional value for HwpObject.SetMessageBoxMode. Leave unset to keep Hangul's own dialogs.
        [Nullable[int]]$MessageBoxMode
    )
    $hwp = New-Object -ComObject 'HWPFrame.HwpObject'
    $registered = $false
    try { $registered = [bool]$hwp.RegisterModule('FilePathCheckDLL', $SecurityModuleName) }
    catch { $registered = $false }
    $visibleApplied = $false
    if ($Visible) {
        try { $hwp.XHwpWindows.Item(0).Visible = $true; $visibleApplied = $true } catch { $visibleApplied = $false }
    }
    $messageBoxModeApplied = $false
    if ($null -ne $MessageBoxMode) {
        try { [void]$hwp.SetMessageBoxMode([int]$MessageBoxMode); $messageBoxModeApplied = $true }
        catch { $messageBoxModeApplied = $false }
    }
    $version = ''
    try {
        $raw = $hwp.Version
        if ($raw -is [Array]) { $version = (@($raw) -join '.') } else { $version = [string]$raw }
    } catch { $version = '' }
    return [pscustomobject]@{
        Hwp = $hwp
        Version = $version
        SecurityModuleRegistered = $registered
        SecurityModuleName = $SecurityModuleName
        VisibleApplied = $visibleApplied
        MessageBoxModeApplied = $messageBoxModeApplied
    }
}

function Open-HwpDocument {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]$Session,
        [Parameter(Mandatory)][string]$Path,
        [ValidateSet('HWP', 'HWPX')][string]$Format,
        [string]$OpenArgument = 'forceopen:true'
    )
    Assert-HancomSession $Session
    $full = Get-HancomFullPath $Path
    if (!(Test-Path -LiteralPath $full -PathType Leaf)) { throw "Document not found: $full" }
    if (!$Format) {
        $extension = [IO.Path]::GetExtension($full).ToLowerInvariant()
        if ($extension -eq '.hwp') { $Format = 'HWP' }
        elseif ($extension -eq '.hwpx') { $Format = 'HWPX' }
        else { throw "Unsupported document extension: $extension" }
    }
    $used = $Format
    $opened = $false
    try { $opened = [bool]$Session.Hwp.Open($full, $Format, $OpenArgument) } catch { $opened = $false }
    if (!$opened) {
        # An empty format lets Hangul detect the file type.
        $used = ''
        try { $opened = [bool]$Session.Hwp.Open($full, '', $OpenArgument) } catch { $opened = $false }
    }
    if (!$opened) { throw "Hangul did not open the document: $full" }
    return [pscustomobject]@{ Path = $full; FormatRequested = $Format; FormatUsed = $used }
}

function Get-HwpPageCount {
    [CmdletBinding()]
    param([Parameter(Mandatory)]$Session)
    Assert-HancomSession $Session
    $count = [int]$Session.Hwp.PageCount
    if ($count -lt 1) { throw "Hangul reported an invalid page count: $count" }
    return $count
}

function Get-HwpText {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]$Session,
        # UNICODE keeps characters outside the ANSI code page. TEXT is the fallback.
        [ValidateSet('UNICODE', 'TEXT')][string]$TextFormat = 'UNICODE'
    )
    Assert-HancomSession $Session
    $text = $null
    try { $text = $Session.Hwp.GetTextFile($TextFormat, '') } catch { $text = $null }
    if ($null -eq $text -and $TextFormat -ne 'TEXT') {
        try { $text = $Session.Hwp.GetTextFile('TEXT', '') } catch { $text = $null }
    }
    if ($null -eq $text) { throw 'Hangul did not return the document text.' }
    return [string]$text
}

function Add-HwpEndMarker {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]$Session,
        [Parameter(Mandatory)][string]$Text
    )
    Assert-HancomSession $Session
    if ($Text.Length -eq 0 -or $Text -match '[\r\n]') { throw 'The marker must be one nonempty line.' }
    $hwp = $Session.Hwp
    [void]$hwp.HAction.Run('MoveDocEnd')
    [void]$hwp.HAction.Run('BreakPara')
    $parameters = $hwp.HParameterSet.HInsertText
    [void]$hwp.HAction.GetDefault('InsertText', $parameters.HSet)
    $parameters.Text = $Text
    $inserted = [bool]$hwp.HAction.Execute('InsertText', $parameters.HSet)
    if (!$inserted) { throw 'Hangul rejected the InsertText action.' }
    # The caller confirms the marker again through Get-HwpText after reopening the saved file.
    $after = Get-HwpText -Session $Session
    if (!$after.Contains($Text)) { throw 'The marker is not in the document text after InsertText.' }
}

function Save-HwpDocumentAs {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]$Session,
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][ValidateSet('HWP', 'HWPX')][string]$Format,
        [string]$SaveArgument = ''
    )
    Assert-HancomSession $Session
    $full = Get-HancomFullPath $Path
    if (Test-Path -LiteralPath $full) { throw "The save target already exists: $full" }
    $parent = [IO.Path]::GetDirectoryName($full)
    if (!(Test-Path -LiteralPath $parent -PathType Container)) { throw "The save folder does not exist: $parent" }
    $saved = $false
    try { $saved = [bool]$Session.Hwp.SaveAs($full, $Format, $SaveArgument) } catch { $saved = $false }
    if (!(Wait-HancomOutputFile $full 30 -HeldOpenByHangul)) { throw "Hangul did not write the document: $full (SaveAs returned $saved)" }
    if (!(Test-HancomSignature $full $Format)) { throw "The saved file is not a $Format container: $full" }
    return [pscustomobject]@{ Path = $full; Format = $Format; SaveAsReturned = $saved }
}

function Export-HwpPdf {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]$Session,
        [Parameter(Mandatory)][string]$Path,
        [ValidateSet('SaveAs', 'PrintToPdf')][string]$Method = 'SaveAs',
        [string]$PrinterName = 'Hancom PDF',
        [int]$TimeoutSeconds = 120
    )
    Assert-HancomSession $Session
    $full = Get-HancomFullPath $Path
    if (Test-Path -LiteralPath $full) { throw "The PDF target already exists: $full" }
    $parent = [IO.Path]::GetDirectoryName($full)
    if (!(Test-Path -LiteralPath $parent -PathType Container)) { throw "The PDF folder does not exist: $parent" }
    $hwp = $Session.Hwp
    $returned = $false
    if ($Method -eq 'SaveAs') {
        try { $returned = [bool]$hwp.SaveAs($full, 'PDF', '') } catch { $returned = $false }
    } else {
        $action = $hwp.CreateAction('Print')
        $parameters = $action.CreateSet()
        [void]$action.GetDefault($parameters)
        [void]$parameters.SetItem('PrintMethod', 0)
        [void]$parameters.SetItem('PrinterName', $PrinterName)
        [void]$parameters.SetItem('FileName', $full)
        try { $returned = [bool]$action.Execute($parameters) } catch { $returned = $false }
    }
    if (!(Wait-HancomOutputFile $full $TimeoutSeconds)) {
        throw "Hangul did not write the PDF: $full (method $Method returned $returned)"
    }
    if (!(Test-HancomSignature $full 'PDF')) { throw "The exported file is not a PDF: $full" }
    return [pscustomobject]@{ Path = $full; Method = $Method; PrinterName = $PrinterName; Returned = $returned }
}

function Close-HwpDocument {
    [CmdletBinding()]
    param([Parameter(Mandatory)]$Session)
    Assert-HancomSession $Session
    # 1 = discard the open document without saving.
    try { [void]$Session.Hwp.Clear(1) } catch { }
}

function Close-HwpSession {
    [CmdletBinding()]
    param([Parameter(Mandatory)]$Session)
    $hwp = Get-HancomMember $Session 'Hwp'
    if ($null -eq $hwp) { return }
    try { [void]$hwp.Clear(1) } catch { }
    try { [void]$hwp.Quit() } catch { }
    try { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($hwp) } catch { }
    try { $Session.Hwp = $null } catch { }
    [GC]::Collect()
    [GC]::WaitForPendingFinalizers()
}

function Read-HancomJsonFile([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or $item.Length -lt 2 -or $item.Length -gt 8MB) { throw "Unexpected JSON file: $Path" }
    $text = [IO.File]::ReadAllText($item.FullName, [Text.Encoding]::UTF8)
    return ($text | ConvertFrom-Json)
}

function Read-HancomBundle {
    [CmdletBinding()]
    param([Parameter(Mandatory)][string]$BundleDirectory)
    $root = Get-HancomFullPath $BundleDirectory
    if (!(Test-Path -LiteralPath $root -PathType Container)) { throw "Bundle folder not found: $root" }
    $bundlePath = Join-Path $root 'bundle.json'
    $corpusPath = Join-Path $root 'corpus.json'
    $data = Read-HancomJsonFile $bundlePath
    if ((Get-HancomMember $data 'schema') -ne 1 -or (Get-HancomMember $data 'kind') -cne 'hancom-audit-bundle') {
        throw 'This folder is not a schema 1 hancom-audit-bundle.'
    }
    $engine = Get-HancomMember $data 'engine'
    $fingerprint = Get-EngineFingerprintId -Engine $engine
    if ($fingerprint -cne (Get-HancomMember $data 'engineFingerprintId')) {
        throw 'The bundle engine fingerprint does not match its engine record.'
    }
    $package = Get-HancomMember $data 'package'
    foreach ($name in 'manifestSha256', 'cliSha256') {
        $value = Get-HancomMember $package $name
        if ($value -isnot [string] -or $value -cnotmatch '\A[0-9a-f]{64}\z') { throw "Invalid bundle package field: $name" }
    }
    if ((Get-HancomFileSha256 -Path $corpusPath) -cne (Get-HancomMember $data 'corpusManifestSha256')) {
        throw 'The bundled corpus.json differs from the sealed corpus manifest SHA-256.'
    }
    $corpus = Read-HancomJsonFile $corpusPath
    $cases = @()
    $seen = @{}
    foreach ($record in @(Get-HancomMember $data 'cases')) {
        $id = Get-HancomMember $record 'id'
        $format = Get-HancomMember $record 'format'
        $file = Get-HancomMember $record 'file'
        $pdf = Get-HancomMember $record 'jueonyPdf'
        if ($id -isnot [string] -or $id -cnotmatch '\A[a-z0-9][a-z0-9-]{0,63}\z' -or
            $format -cnotin @('hwp', 'hwpx') -or $file -cne "documents/$id.$format" -or
            $pdf -cne "jueony-pdf/$id-$format.pdf" -or $seen.ContainsKey("$id.$format")) {
            throw "Invalid or duplicate bundle case record: $id.$format"
        }
        $seen["$id.$format"] = $true
        $documentPath = Join-Path $root (Join-Path 'documents' "$id.$format")
        $pdfPath = Join-Path $root (Join-Path 'jueony-pdf' "$id-$format.pdf")
        foreach ($entry in @(@{ Path = $documentPath; Sha = 'sha256' }, @{ Path = $pdfPath; Sha = 'jueonyPdfSha256' })) {
            $item = Get-Item -LiteralPath $entry.Path -Force
            if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw "Bundle member is not a regular file: $($entry.Path)"
            }
            if ((Get-HancomFileSha256 -Path $item.FullName) -cne (Get-HancomMember $record $entry.Sha)) {
                throw "Bundle member SHA-256 mismatch: $($entry.Path)"
            }
        }
        if ((Get-Item -LiteralPath $documentPath -Force).Length -ne [long](Get-HancomMember $record 'bytes')) {
            throw "Bundle document size mismatch: $documentPath"
        }
        $cases += [pscustomobject]@{
            Id = $id
            Format = $format
            Record = $record
            DocumentPath = $documentPath
            JueonyPdfPath = $pdfPath
        }
    }
    if ($cases.Count -eq 0) { throw 'The bundle contains no cases.' }
    return [pscustomobject]@{
        Directory = $root
        Data = $data
        Corpus = $corpus
        EngineFingerprintId = $fingerprint
        Cases = $cases
    }
}

Export-ModuleMember -Function @(
    'New-HwpSession', 'Open-HwpDocument', 'Get-HwpPageCount', 'Get-HwpText', 'Add-HwpEndMarker',
    'Save-HwpDocumentAs', 'Export-HwpPdf', 'Close-HwpDocument', 'Close-HwpSession',
    'Get-HancomFileSha256', 'Get-EngineFingerprintId', 'Write-HancomJson', 'Read-HancomBundle',
    'Invoke-HancomTool'
)
