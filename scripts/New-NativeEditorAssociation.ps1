#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'Native editor file association generation requires Windows and PowerShell 7.' }

function Get-NewLocalDestination([string]$Path) {
    $location = Get-Location
    if ($location.Provider.Name -ne 'FileSystem') { throw 'Use a Windows filesystem location.' }
    $full = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($Path, $location.ProviderPath))
    if ($full -notmatch '\A[A-Z]:\\' -or $full.Substring(2).Contains(':') -or
        [IO.DriveInfo]::new($full.Substring(0, 3)).DriveType -eq [IO.DriveType]::Network) {
        throw 'Choose a new folder on a local Windows drive.'
    }
    $parent = [IO.Path]::GetDirectoryName($full)
    if (!$parent) { throw 'Choose a new folder below an existing local directory.' }
    $checked = [IO.Path]::GetPathRoot($parent)
    foreach ($part in $parent.Substring($checked.Length).Split('\', [StringSplitOptions]::RemoveEmptyEntries)) {
        $checked = Join-Path $checked $part
        $entry = Get-Item -LiteralPath $checked -Force
        if (!$entry.PSIsContainer -or $entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw 'The output parent must be an existing directory without reparse points.'
        }
    }
    if (Test-Path -LiteralPath $full) { throw "File association destination already exists: $full" }
    return $full
}

function Write-RegFile([string]$Path, [string[]]$Lines) {
    $encoding = [Text.UnicodeEncoding]::new($false, $true, $true)
    [byte[]]$bytes = $encoding.GetPreamble() + $encoding.GetBytes(($Lines -join "`r`n"))
    $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
    try {
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    } finally { $stream.Dispose() }
}

$verify = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$package = & $verify -VerifyDirectory $PackageDirectory -ExpectedManifestSha256 $ExpectedManifestSha256
$editor = Join-Path $package.Directory 'jueony-editor-native.exe'
# Percent sequences are reserved for Shell verb substitutions. The path remains a literal executable argument.
if ($editor -match '[%"\p{Cc}]') { throw 'Use a verified package path without percent signs, quotes, or control characters.' }

$destination = Get-NewLocalDestination $OutputDirectory
if ($destination.StartsWith($package.Directory + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Write the association files outside the verified portable package.'
}
$parent = [IO.Path]::GetDirectoryName($destination)
$classes = 'HKEY_CURRENT_USER\Software\Classes'
$progId = 'Jueony.NativeEditor.Document.1'
$header = 'Windows Registry Editor Version 5.00'
$verb = '"{0}" "%1"' -f $editor
$quoted = $verb.Replace('\', '\\').Replace('"', '\"')
$register = @(
    $header
    ''
    "[$classes\$progId]"
    '@="Jueony 한글 문서"'
    '"AllowSilentDefaultTakeOver"=hex(0):'
    ''
    "[$classes\$progId\shell\open\command]"
    ('@="{0}"' -f $quoted)
    ''
    "[$classes\.hwp\OpenWithProgids]"
    ('"{0}"=""' -f $progId)
    ''
    "[$classes\.hwpx\OpenWithProgids]"
    ('"{0}"=""' -f $progId)
    ''
    ''
)
$remove = @(
    $header
    ''
    "[$classes\.hwp\OpenWithProgids]"
    ('"{0}"=-' -f $progId)
    ''
    "[$classes\.hwpx\OpenWithProgids]"
    ('"{0}"=-' -f $progId)
    ''
    "[-$classes\$progId]"
    ''
    ''
)

$registerName = 'register-jueony-open-with.reg'
$removeName = 'remove-jueony-open-with.reg'
$stage = Join-Path $parent ('.jueony-association-' + [guid]::NewGuid().ToString('N'))
$stageEntry = New-Item -Path $stage -ItemType Directory
try {
    Write-RegFile (Join-Path $stageEntry.FullName $registerName) $register
    Write-RegFile (Join-Path $stageEntry.FullName $removeName) $remove
    [IO.Directory]::Move($stageEntry.FullName, $destination)
} finally {
    if (Test-Path -LiteralPath $stage) {
        $remaining = Get-Item -LiteralPath $stage -Force
        if ($remaining.PSIsContainer -and !$remaining.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -and
            $remaining.FullName.Equals($stage, [StringComparison]::OrdinalIgnoreCase) -and
            $remaining.Parent.FullName.Equals($parent, [StringComparison]::OrdinalIgnoreCase)) {
            [IO.File]::Delete((Join-Path $remaining.FullName $registerName))
            [IO.File]::Delete((Join-Path $remaining.FullName $removeName))
            [IO.Directory]::Delete($remaining.FullName)
        }
    }
}

[pscustomobject]@{
    Directory = $destination
    RegisterFile = Join-Path $destination $registerName
    RemoveFile = Join-Path $destination $removeName
    PackageManifestSha256 = $package.ManifestSha256
}
