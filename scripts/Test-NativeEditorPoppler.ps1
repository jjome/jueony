#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [string]$PdfFixture,
    [switch]$ConfigureSession
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The portable Poppler check requires Windows.' }
$root = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($Directory,(Get-Location).ProviderPath))
if ($root -notmatch '\A[A-Z]:\\' -or $root.Substring(2).Contains(':') -or
    [IO.DriveInfo]::new($root.Substring(0,3)).DriveType -eq [IO.DriveType]::Network) {
    throw 'Choose a local Poppler directory.'
}
$ancestor = [IO.DirectoryInfo]::new($root)
while ($ancestor) {
    if (!$ancestor.Exists -or $ancestor.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw 'The Poppler directory and its ancestors must be ordinary directories.'
    }
    $ancestor = $ancestor.Parent
}
$members = @(Get-ChildItem -LiteralPath $root -Force)
foreach ($member in $members) {
    if ($member.PSIsContainer -or $member.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw "Invalid Poppler member: $($member.Name)"
    }
}
$manifestPath = Join-Path $root 'poppler.json'
$bytes = [IO.File]::ReadAllBytes($manifestPath)
$digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
if ($digest -ne $ExpectedManifestSha256) { throw 'Poppler manifest SHA-256 mismatch.' }
$manifest = [Text.Encoding]::UTF8.GetString($bytes) | ConvertFrom-Json -AsHashtable
if ($manifest.schema -ne 1 -or $manifest.files -isnot [Collections.IList] -or
    $members.Count -ne ($manifest.files.Count + 1)) { throw 'Invalid Poppler inventory.' }
$names = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($file in $manifest.files) {
    if ($file.name -notmatch '\A(pdftotext\.exe|[a-zA-Z0-9][a-zA-Z0-9._-]*\.(dll|txt|md))\z' -or
        $file.sha256 -notmatch '\A[0-9a-fA-F]{64}\z' -or !$names.Add($file.name)) {
        throw 'Invalid or duplicate Poppler file record.'
    }
    $actual = (Get-FileHash -LiteralPath (Join-Path $root $file.name)).Hash
    if ($actual -ne $file.sha256) { throw "Poppler file SHA-256 mismatch: $($file.name)" }
}
if (!$names.Contains('pdftotext.exe') -or !$names.Contains('THIRD_PARTY_NOTICES.txt')) {
    throw 'Poppler requires pdftotext.exe and THIRD_PARTY_NOTICES.txt.'
}
$exe = Join-Path $root 'pdftotext.exe'
$status = 'HashVerified'
if ($PdfFixture) {
    $fixturePath = [IO.Path]::GetFullPath($PdfFixture,(Get-Location).ProviderPath)
    if ($fixturePath -notmatch '\A[A-Z]:\\' -or $fixturePath.Substring(2).Contains(':') -or
        [IO.DriveInfo]::new($fixturePath.Substring(0,3)).DriveType -eq [IO.DriveType]::Network) {
        throw 'Choose a local synthetic PDF fixture.'
    }
    $fixture = [IO.FileInfo]::new($fixturePath)
    for ($entry = $fixture; $entry; $entry = if ($entry -is [IO.FileInfo]) { $entry.Directory } else { $entry.Parent }) {
        if (!$entry.Exists -or $entry.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw 'The PDF fixture must be a regular file below ordinary directories.'
        }
    }
    if ($fixture.Extension -ine '.pdf') { throw 'The fixture must use the .pdf extension.' }
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $root
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment['PATH'] = "$env:SystemRoot\System32;$env:SystemRoot"
    foreach ($argument in '-enc','UTF-8','-f','1','-l','1',$fixture.FullName,'-') {
        $start.ArgumentList.Add($argument)
    }
    $child = [Diagnostics.Process]::Start($start)
    try {
        $output = $child.StandardOutput.ReadToEndAsync()
        $errors = $child.StandardError.ReadToEndAsync()
        if (!$child.WaitForExit(15000)) { throw 'pdftotext timed out.' }
        if ($child.ExitCode -ne 0 -or [string]::IsNullOrWhiteSpace($output.Result.Trim([char]12))) {
            throw "pdftotext diagnostic failed ($($child.ExitCode)): $($errors.Result)"
        }
        $status = 'ExtractionPassed'
    } finally {
        if (!$child.HasExited) { $child.Kill($true); $null = $child.WaitForExit(5000) }
        $child.Dispose()
    }
}
if ($ConfigureSession) {
    $env:JUEONY_PDFTOTEXT = $exe
}
[pscustomobject]@{
    Status = $status
    Directory = $root
    PdfTextTool = $exe
    ManifestSha256 = $digest
    SessionConfigured = $ConfigureSession.IsPresent
}
