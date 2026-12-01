#requires -Version 5.1
# Read-only inventory of the Hangul installation, printers and fonts on this PC.
# Reads the registry and file metadata only. HWPFrame.HwpObject is started only with -ProbeCom.
[CmdletBinding()]
param(
    [string]$CorpusManifest,
    [string]$OutputPath,
    [switch]$RequireHangul2024,
    [switch]$ProbeCom
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Import-Module (Join-Path $PSScriptRoot 'HancomAutomation.psm1') -Force

if (!$CorpusManifest) { $CorpusManifest = Join-Path $PSScriptRoot 'corpus.json' }
if ($OutputPath -and (Test-Path -LiteralPath $OutputPath)) { throw 'Choose a new output path.' }

function Get-RegistryDefault([string]$Key) {
    try {
        if (!(Test-Path -LiteralPath $Key)) { return $null }
        return (Get-Item -LiteralPath $Key).GetValue('')
    } catch { return $null }
}

function Get-RegistryValues([string]$Key) {
    $values = @()
    try {
        if (!(Test-Path -LiteralPath $Key)) { return ,$values }
        $item = Get-Item -LiteralPath $Key
        foreach ($name in $item.GetValueNames()) {
            $values += [pscustomobject]@{ name = $name; value = [string]$item.GetValue($name) }
        }
    } catch { }
    return ,$values
}

function Get-CommandExecutable([string]$Command) {
    if ([string]::IsNullOrWhiteSpace($Command)) { return $null }
    $text = [Environment]::ExpandEnvironmentVariables($Command.Trim())
    if ($text.StartsWith('"')) {
        $end = $text.IndexOf('"', 1)
        if ($end -gt 1) { return $text.Substring(1, $end - 1) }
        return $null
    }
    $match = [regex]::Match($text, '\A(.+?\.exe)(\s|\z)', 'IgnoreCase')
    if ($match.Success) { return $match.Groups[1].Value }
    return $text
}

function Get-ExecutableRecord([string]$Path, [string]$Source) {
    $record = [ordered]@{
        path = $Path
        source = $Source
        exists = $false
        fileVersion = $null
        productVersion = $null
        productName = $null
        fileMajorPart = $null
        sha256 = $null
    }
    try {
        if ($Path -and (Test-Path -LiteralPath $Path -PathType Leaf)) {
            $item = Get-Item -LiteralPath $Path -Force
            $record.exists = $true
            $record.path = $item.FullName
            $record.fileVersion = $item.VersionInfo.FileVersion
            $record.productVersion = $item.VersionInfo.ProductVersion
            $record.productName = $item.VersionInfo.ProductName
            $record.fileMajorPart = $item.VersionInfo.FileMajorPart
            $record.sha256 = Get-HancomFileSha256 -Path $item.FullName
        }
    } catch { }
    return [pscustomobject]$record
}

# --- Registry roots -------------------------------------------------------------------------
$rootKeys = @(
    'HKLM:\SOFTWARE\HNC', 'HKLM:\SOFTWARE\WOW6432Node\HNC', 'HKCU:\SOFTWARE\HNC',
    'HKLM:\SOFTWARE\Hnc', 'HKLM:\SOFTWARE\WOW6432Node\Hnc'
)
$registryRoots = @(foreach ($key in $rootKeys) {
    $exists = Test-Path -LiteralPath $key
    $children = @()
    if ($exists) {
        try { $children = @(Get-ChildItem -LiteralPath $key -ErrorAction Stop | ForEach-Object { $_.PSChildName }) } catch { }
    }
    [pscustomobject]@{ key = $key; exists = $exists; subkeys = $children }
})

# --- COM registration -----------------------------------------------------------------------
$progIdKeys = @(
    'Registry::HKEY_CLASSES_ROOT\HWPFrame.HwpObject',
    'HKLM:\SOFTWARE\Classes\HWPFrame.HwpObject',
    'HKLM:\SOFTWARE\WOW6432Node\Classes\HWPFrame.HwpObject',
    'HKCU:\SOFTWARE\Classes\HWPFrame.HwpObject'
)
$clsid = $null
$progIdFound = @()
foreach ($key in $progIdKeys) {
    if (Test-Path -LiteralPath $key) {
        $progIdFound += $key
        $value = Get-RegistryDefault (Join-Path $key 'CLSID')
        if ($value -and !$clsid) { $clsid = [string]$value }
    }
}
$localServers = @()
if ($clsid) {
    foreach ($key in @(
        "Registry::HKEY_CLASSES_ROOT\CLSID\$clsid\LocalServer32",
        "Registry::HKEY_CLASSES_ROOT\WOW6432Node\CLSID\$clsid\LocalServer32",
        "HKLM:\SOFTWARE\Classes\CLSID\$clsid\LocalServer32",
        "HKLM:\SOFTWARE\WOW6432Node\Classes\CLSID\$clsid\LocalServer32"
    )) {
        $command = Get-RegistryDefault $key
        if ($command) { $localServers += [pscustomobject]@{ key = $key; command = [string]$command } }
    }
}

# --- Candidate executables ------------------------------------------------------------------
$candidates = New-Object 'System.Collections.Generic.List[object]'
$seenPaths = @{}
function Add-Candidate([string]$Path, [string]$Source) {
    if ([string]::IsNullOrWhiteSpace($Path)) { return }
    $key = $Path.ToLowerInvariant()
    if ($seenPaths.ContainsKey($key)) { return }
    $seenPaths[$key] = $true
    $candidates.Add((Get-ExecutableRecord $Path $Source))
}
foreach ($server in $localServers) { Add-Candidate (Get-CommandExecutable $server.command) 'com-local-server' }
$appPaths = @()
foreach ($key in @(
    'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\Hwp.exe',
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths\Hwp.exe',
    'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\Hwp.exe'
)) {
    $value = Get-RegistryDefault $key
    $appPaths += [pscustomobject]@{ key = $key; exists = (Test-Path -LiteralPath $key); value = $value }
    if ($value) { Add-Candidate (Get-CommandExecutable ([string]$value)) 'app-paths' }
}

$uninstallEntries = @()
foreach ($key in @(
    'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall',
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall',
    'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall'
)) {
    if (!(Test-Path -LiteralPath $key)) { continue }
    try {
        foreach ($child in Get-ChildItem -LiteralPath $key -ErrorAction Stop) {
            $name = [string]$child.GetValue('DisplayName')
            $publisher = [string]$child.GetValue('Publisher')
            if ($name -match 'Hancom|Hwp|HNC|Hangul' -or $publisher -match 'Hancom|HNC' -or
                $name.Contains(([string][char]0xD55C + [string][char]0xCEF4)) -or
                $name.Contains(([string][char]0xD55C + [string][char]0xAE00))) {
                $uninstallEntries += [pscustomobject]@{
                    key = $child.Name
                    displayName = $name
                    displayVersion = [string]$child.GetValue('DisplayVersion')
                    publisher = $publisher
                    installLocation = [string]$child.GetValue('InstallLocation')
                }
            }
        }
    } catch { }
}

$installFolders = @()
$searchRoots = @()
foreach ($base in @($env:ProgramFiles, ${env:ProgramFiles(x86)})) {
    if (!$base) { continue }
    foreach ($leaf in 'HNC', 'Hnc') { $searchRoots += (Join-Path $base $leaf) }
}
foreach ($entry in $uninstallEntries) { if ($entry.installLocation) { $searchRoots += $entry.installLocation } }
$searchedRoots = @{}
foreach ($root in $searchRoots) {
    $key = $root.TrimEnd('\').ToLowerInvariant()
    if ($searchedRoots.ContainsKey($key)) { continue }
    $searchedRoots[$key] = $true
    $exists = Test-Path -LiteralPath $root -PathType Container
    $installFolders += [pscustomobject]@{ path = $root; exists = $exists }
    if (!$exists) { continue }
    try {
        foreach ($file in Get-ChildItem -LiteralPath $root -Recurse -Depth 6 -Filter 'Hwp.exe' -File -ErrorAction SilentlyContinue) {
            Add-Candidate $file.FullName 'install-folder'
        }
    } catch { }
}

# Hangul 2024 test. ASSUMPTION: Hancom Office 2024 reports product/file major version 13 and
# installs below a folder named "Office 2024" or "HOffice130". The raw strings are recorded so
# that a reviewer can overrule the result.
$evidence = @()
$primary = $null
foreach ($candidate in $candidates) {
    if (!$candidate.exists) { continue }
    $reasons = @()
    if ("$($candidate.productName)" -match '2024') { $reasons += 'productName contains 2024' }
    if ($candidate.path -match '(?i)Office\s*2024') { $reasons += 'path contains Office 2024' }
    if ($candidate.path -match '(?i)HOffice130') { $reasons += 'path contains HOffice130' }
    if ($candidate.fileMajorPart -eq 13) { $reasons += 'file major version is 13' }
    if ($reasons.Count) {
        $evidence += [pscustomobject]@{ path = $candidate.path; reasons = $reasons }
        if (!$primary) { $primary = $candidate }
    }
}
$isHangul2024 = $evidence.Count -gt 0
if (!$primary) { $primary = @($candidates | Where-Object { $_.exists }) | Select-Object -First 1 }

# --- Automation security modules ------------------------------------------------------------
$securityModules = @(foreach ($value in (Get-RegistryValues 'HKCU:\Software\HNC\HwpAutomation\Modules')) {
    $path = [Environment]::ExpandEnvironmentVariables($value.value)
    $exists = $false
    $sha = $null
    try {
        if ($path -and (Test-Path -LiteralPath $path -PathType Leaf)) {
            $exists = $true
            $sha = Get-HancomFileSha256 -Path $path
        }
    } catch { }
    [pscustomobject]@{ name = $value.name; path = $path; exists = $exists; sha256 = $sha }
})

# --- Machine --------------------------------------------------------------------------------
$os = [ordered]@{ caption = $null; version = $null; build = $null; displayVersion = $null; source = $null }
try {
    $system = Get-CimInstance -ClassName Win32_OperatingSystem -ErrorAction Stop
    $os.caption = $system.Caption
    $os.version = $system.Version
    $os.build = $system.BuildNumber
    $os.source = 'cim'
} catch {
    $os.source = 'registry'
}
try {
    $current = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -ErrorAction Stop
    if (!$os.caption) { $os.caption = $current.ProductName }
    if (!$os.build) { $os.build = $current.CurrentBuild }
    $ubr = $current.PSObject.Properties['UBR']
    if ($ubr) { $os.build = "$($os.build).$($ubr.Value)" }
    $display = $current.PSObject.Properties['DisplayVersion']
    if ($display) { $os.displayVersion = $display.Value }
} catch { }

$dpi = [ordered]@{ appliedDpi = $null; graphicsDpiX = $null; graphicsDpiY = $null }
try {
    $metrics = Get-ItemProperty -LiteralPath 'HKCU:\Control Panel\Desktop\WindowMetrics' -ErrorAction Stop
    $applied = $metrics.PSObject.Properties['AppliedDPI']
    if ($applied) { $dpi.appliedDpi = [int]$applied.Value }
} catch { }
try {
    Add-Type -AssemblyName System.Drawing -ErrorAction Stop
    $graphics = [System.Drawing.Graphics]::FromHwnd([IntPtr]::Zero)
    try { $dpi.graphicsDpiX = [double]$graphics.DpiX; $dpi.graphicsDpiY = [double]$graphics.DpiY }
    finally { $graphics.Dispose() }
} catch { }

# --- Printers -------------------------------------------------------------------------------
$printers = @()
$printerSource = 'cim'
$defaultPrinter = $null
try {
    foreach ($printer in Get-CimInstance -ClassName Win32_Printer -ErrorAction Stop) {
        $printers += [pscustomobject]@{
            name = $printer.Name; driver = $printer.DriverName; port = $printer.PortName; isDefault = [bool]$printer.Default
        }
        if ($printer.Default) { $defaultPrinter = $printer.Name }
    }
} catch {
    $printerSource = 'registry'
    foreach ($value in (Get-RegistryValues 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Devices')) {
        $parts = $value.value.Split(',')
        $port = $null
        if ($parts.Length -gt 1) { $port = $parts[1] }
        $printers += [pscustomobject]@{ name = $value.name; driver = $parts[0]; port = $port; isDefault = $false }
    }
}
if (!$defaultPrinter) {
    try {
        $device = (Get-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Windows' -ErrorAction Stop).PSObject.Properties['Device']
        if ($device -and $device.Value) { $defaultPrinter = ([string]$device.Value).Split(',')[0] }
    } catch { }
}

# --- Fonts ----------------------------------------------------------------------------------
$fontRegistry = @()
foreach ($key in @(
    'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts',
    'HKCU:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts'
)) {
    foreach ($value in (Get-RegistryValues $key)) {
        $file = [Environment]::ExpandEnvironmentVariables($value.value)
        if ($file -and ![IO.Path]::IsPathRooted($file)) { $file = Join-Path (Join-Path $env:WINDIR 'Fonts') $file }
        $fontRegistry += [pscustomobject]@{ key = $key; name = $value.name; file = $file }
    }
}
$fontRequests = @()
if (Test-Path -LiteralPath $CorpusManifest -PathType Leaf) {
    $corpus = [IO.File]::ReadAllText((Get-Item -LiteralPath $CorpusManifest).FullName, [Text.Encoding]::UTF8) | ConvertFrom-Json
    if ($corpus.PSObject.Properties['fonts']) { $fontRequests = @($corpus.fonts) }
}
$fonts = @(foreach ($request in $fontRequests) {
    $family = [string]$request.family
    $prefixes = @($family)
    if ($request.PSObject.Properties['registryNamePrefixes']) { $prefixes = @($request.registryNamePrefixes) }
    $hints = @()
    if ($request.PSObject.Properties['fileNameHints']) { $hints = @($request.fileNameHints) }
    $found = $null
    $matchedBy = $null
    foreach ($entry in $fontRegistry) {
        foreach ($prefix in $prefixes) {
            if ($entry.name.StartsWith([string]$prefix, [StringComparison]::OrdinalIgnoreCase)) {
                $found = $entry; $matchedBy = 'registry-name'; break
            }
        }
        if ($found) { break }
    }
    if (!$found) {
        foreach ($entry in $fontRegistry) {
            foreach ($hint in $hints) {
                if ($entry.file -and [IO.Path]::GetFileName($entry.file) -ieq [string]$hint) {
                    $found = $entry; $matchedBy = 'registry-file-name'; break
                }
            }
            if ($found) { break }
        }
    }
    $path = $null
    $registryValue = $null
    if ($found) { $path = $found.file; $registryValue = $found.name }
    if (!$found) {
        foreach ($hint in $hints) {
            $probe = Join-Path (Join-Path $env:WINDIR 'Fonts') ([string]$hint)
            if (Test-Path -LiteralPath $probe -PathType Leaf) { $path = $probe; $matchedBy = 'fonts-folder-file'; break }
        }
    }
    $sha = $null
    $present = $false
    try {
        if ($path -and (Test-Path -LiteralPath $path -PathType Leaf)) {
            $present = $true
            $sha = Get-HancomFileSha256 -Path $path
        }
    } catch { }
    [pscustomobject]@{
        name = $family
        present = $present
        matchedBy = $matchedBy
        registryValue = $registryValue
        filePath = $path
        fileSha256 = $sha
    }
})

# --- Optional COM probe ---------------------------------------------------------------------
$comProbe = [pscustomobject]@{ requested = [bool]$ProbeCom; created = $false; version = $null; securityModuleRegistered = $null; error = $null }
if ($ProbeCom) {
    $session = $null
    try {
        $session = New-HwpSession
        $comProbe.created = $true
        $comProbe.version = $session.Version
        $comProbe.securityModuleRegistered = $session.SecurityModuleRegistered
    } catch {
        $comProbe.error = $_.Exception.Message
    } finally {
        if ($session) { Close-HwpSession -Session $session }
    }
}

$primaryPath = $null
$primarySha = $null
$primaryVersion = $null
if ($primary) {
    $primaryPath = $primary.path
    $primarySha = $primary.sha256
    $primaryVersion = $primary.fileVersion
}
$result = [pscustomobject]@{
    schema = 1
    kind = 'hancom-environment'
    collectedUtc = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    machine = [pscustomobject]@{
        os = [pscustomobject]$os
        processorArchitecture = $env:PROCESSOR_ARCHITECTURE
        is64BitOperatingSystem = [Environment]::Is64BitOperatingSystem
        is64BitProcess = [Environment]::Is64BitProcess
        powerShellVersion = $PSVersionTable.PSVersion.ToString()
        dpi = [pscustomobject]$dpi
    }
    hancom = [pscustomobject]@{
        installed = (@($candidates | Where-Object { $_.exists }).Count -gt 0)
        comRegistered = ($progIdFound.Count -gt 0)
        isHangul2024 = $isHangul2024
        hangul2024Evidence = @($evidence)
        version = $primaryVersion
        executablePath = $primaryPath
        executableSha256 = $primarySha
        executables = @($candidates.ToArray())
        progIdKeys = @($progIdFound)
        clsid = $clsid
        localServers = @($localServers)
        appPaths = @($appPaths)
        registryRoots = @($registryRoots)
        uninstallEntries = @($uninstallEntries)
        installFolders = @($installFolders)
        securityModules = @($securityModules)
        comProbe = $comProbe
    }
    printers = [pscustomobject]@{ source = $printerSource; default = $defaultPrinter; list = @($printers) }
    fonts = @($fonts)
}

if ($OutputPath) { $null = Write-HancomJson -Path $OutputPath -Value $result -Depth 8 }
if ($RequireHangul2024 -and !$isHangul2024) {
    throw 'Hangul 2024 was not found on this PC. Review the hancom.executables and registry records in the output.'
}
$result
