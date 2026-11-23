#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$ScratchDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'This file association test targets Windows.' }

function Assert-Failure([scriptblock]$Action, [string]$Message) {
    try { $null = & $Action } catch {
        if ($_.Exception.Message -like "*$Message*") { return }
        throw
    }
    throw "Expected a failure containing: $Message"
}

function Read-UnicodeReg([string]$Path) {
    $bytes = [IO.File]::ReadAllBytes($Path)
    if ($bytes.Length -lt 4 -or $bytes[0] -ne 0xff -or $bytes[1] -ne 0xfe -or ($bytes.Length % 2) -ne 0) {
        throw 'The generated .reg must use UTF-16LE with a BOM.'
    }
    $text = [Text.UnicodeEncoding]::new($false, $false, $true).GetString($bytes, 2, $bytes.Length - 2)
    if ($text -match '(?<!\r)\n|\r(?!\n)' -or !$text.EndsWith("`r`n`r`n")) {
        throw 'The generated .reg must use CRLF and a final blank line.'
    }
    return $text
}

$generator = Join-Path $PSScriptRoot 'New-NativeEditorAssociation.ps1'
$verify = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$package = & $verify -VerifyDirectory $PackageDirectory -ExpectedManifestSha256 $ExpectedManifestSha256
$scratch = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($ScratchDirectory, (Get-Location).ProviderPath))
if ($scratch -notmatch '\A[A-Z]:\\' -or $scratch.Substring(2).Contains(':') -or
    [IO.DriveInfo]::new($scratch.Substring(0, 3)).DriveType -eq [IO.DriveType]::Network -or
    $scratch.StartsWith($package.Directory + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose a new local scratch folder outside the input package.'
}
$parent = [IO.Path]::GetDirectoryName($scratch)
if (!$parent -or (Test-Path -LiteralPath $scratch)) { throw 'Choose a new scratch folder below an existing directory.' }
$checked = [IO.Path]::GetPathRoot($parent)
foreach ($part in $parent.Substring($checked.Length).Split('\', [StringSplitOptions]::RemoveEmptyEntries)) {
    $checked = Join-Path $checked $part
    $entry = Get-Item -LiteralPath $checked -Force
    if (!$entry.PSIsContainer -or $entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw 'The scratch parent must be an existing directory without reparse points.'
    }
}
New-Item -Path $scratch -ItemType Directory | Out-Null
$fixture = [IO.Directory]::CreateDirectory((Join-Path $scratch '검증용 휴대판 [한글] & 인용 🙂')).FullName
foreach ($member in Get-ChildItem -LiteralPath $package.Directory -File -Force) {
    [IO.File]::Copy($member.FullName, (Join-Path $fixture $member.Name))
}

$dest = Join-Path $scratch '연결 파일'
$pair = & $generator -PackageDirectory $fixture -ExpectedManifestSha256 $ExpectedManifestSha256 -OutputDirectory $dest
if (@(Get-ChildItem -LiteralPath $dest -Force).Count -ne 2 -or
    $pair.PackageManifestSha256 -cne $package.ManifestSha256) { throw 'Unexpected output pair.' }
$register = Read-UnicodeReg $pair.RegisterFile
$remove = Read-UnicodeReg $pair.RemoveFile
$editor = Join-Path $fixture 'jueony-editor-native.exe'
$escapedPath = $editor.Replace('\', '\\')

# Compare exact permitted registry effects. Treat both outputs only as text files.
$expectedRegister = @"
Windows Registry Editor Version 5.00

[HKEY_CURRENT_USER\Software\Classes\Jueony.NativeEditor.Document.1]
@="Jueony 한글 문서"
"AllowSilentDefaultTakeOver"=hex(0):

[HKEY_CURRENT_USER\Software\Classes\Jueony.NativeEditor.Document.1\shell\open\command]
@="\"$escapedPath\" \"%1\""

[HKEY_CURRENT_USER\Software\Classes\.hwp\OpenWithProgids]
"Jueony.NativeEditor.Document.1"=""

[HKEY_CURRENT_USER\Software\Classes\.hwpx\OpenWithProgids]
"Jueony.NativeEditor.Document.1"=""
"@
$expectedRemove = @'
Windows Registry Editor Version 5.00

[HKEY_CURRENT_USER\Software\Classes\.hwp\OpenWithProgids]
"Jueony.NativeEditor.Document.1"=-

[HKEY_CURRENT_USER\Software\Classes\.hwpx\OpenWithProgids]
"Jueony.NativeEditor.Document.1"=-

[-HKEY_CURRENT_USER\Software\Classes\Jueony.NativeEditor.Document.1]
'@
if ($register.TrimEnd("`r", "`n") -cne ($expectedRegister -replace '\r?\n', "`r`n") -or
    $remove.TrimEnd("`r", "`n") -cne ($expectedRemove -replace '\r?\n', "`r`n")) {
    throw 'Association body differs from the allowed current-user modifications.'
}

$original = Get-FileHash -LiteralPath $pair.RegisterFile, $pair.RemoveFile -Algorithm SHA256
$badDest = Join-Path $scratch '잘못된 지문의 출력'
Assert-Failure { & $generator -PackageDirectory $fixture -ExpectedManifestSha256 ('0' * 64) -OutputDirectory $badDest } 'differs from the expected digest'
if (Test-Path -LiteralPath $badDest) { throw 'Digest rejection wrote output.' }
Assert-Failure { & $generator -PackageDirectory $fixture -ExpectedManifestSha256 $ExpectedManifestSha256 -OutputDirectory $dest } 'destination already exists'
$occupied = Join-Path $scratch '기존 파일'
'Existing output remains intact.' | Set-Content -LiteralPath $occupied
$sentinel = (Get-FileHash -LiteralPath $occupied -Algorithm SHA256).Hash
Assert-Failure { & $generator -PackageDirectory $fixture -ExpectedManifestSha256 $ExpectedManifestSha256 -OutputDirectory $occupied } 'destination already exists'
if ((Compare-Object $original (Get-FileHash -LiteralPath $pair.RegisterFile, $pair.RemoveFile -Algorithm SHA256) -Property Path,Hash) -or
    (Get-FileHash -LiteralPath $occupied -Algorithm SHA256).Hash -cne $sentinel -or
    @(Get-ChildItem -LiteralPath $scratch -Force -Filter '.jueony-association-*').Count -ne 0) {
    throw 'Rejected generation changed an existing output or left staging data.'
}
$null = & $verify -VerifyDirectory $fixture -ExpectedManifestSha256 $ExpectedManifestSha256

[pscustomobject]@{ Result = 'PASS'; Directory = $scratch; RegisterFile = $pair.RegisterFile; RemoveFile = $pair.RemoveFile }
