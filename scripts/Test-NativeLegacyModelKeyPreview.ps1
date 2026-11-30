#requires -Version 7.0
<#
.SYNOPSIS
Opt-in R14 check: reviews the previous launcher's model connection file with the
native reader and reports outcomes only.

.DESCRIPTION
Runs `jueony-workspace preview-model-keys` and summarises what the native editor
would do with each remembered connection. The CLI only reads; it writes nothing,
and neither it nor this script prints a key. Connection names are hidden unless
-ShowLabels is given.

Without -ConnectionFile the script creates a synthetic file in a new folder under
build/, protected the way the previous launcher protected it, and checks the
expected outcomes. With -ConnectionFile it reviews that file; reading the real
profile file needs the explicit -AcknowledgeRealProfile switch and must be run by
the Windows account that owns it.
#>
param(
    [Parameter(Mandatory)][string]$Executable,
    [string]$ConnectionFile,
    [string]$ModelCredentialsDirectory,
    [switch]$AcknowledgeRealProfile,
    [switch]$ShowLabels
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'This check requires the Windows jueony-workspace executable.' }
$cli = (Get-Item -LiteralPath $Executable).FullName

function Invoke-Preview([string[]]$Arguments) {
    $start = [Diagnostics.ProcessStartInfo]::new($cli)
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $process.WaitForExit()
        return [pscustomobject]@{
            ExitCode = $process.ExitCode
            Output = $stdout.GetAwaiter().GetResult()
            Error = $stderr.GetAwaiter().GetResult().Trim()
        }
    } finally {
        $process.Dispose()
    }
}

function Show-Preview($Preview) {
    $index = 0
    foreach ($connection in $Preview.connections) {
        $index++
        $name = if ($ShowLabels) { $connection.label } else { "connection $index" }
        [pscustomobject]@{ Connection = $name; Outcome = $connection.outcome; Provider = $connection.provider }
    }
}

if ($ConnectionFile) {
    $file = (Get-Item -LiteralPath $ConnectionFile).FullName
    $realProfile = Join-Path $env:LOCALAPPDATA 'Jueony'
    if ($file.StartsWith($realProfile, [StringComparison]::OrdinalIgnoreCase) -and !$AcknowledgeRealProfile) {
        throw 'This is the real profile. Re-run with -AcknowledgeRealProfile to review it read-only.'
    }
    $before = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
    $arguments = @('preview-model-keys', $file)
    if ($ModelCredentialsDirectory) { $arguments += (Get-Item -LiteralPath $ModelCredentialsDirectory).FullName }
    $result = Invoke-Preview $arguments
    $after = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
    if ($before -ne $after) { throw 'The connection file changed during the read-only review.' }
    if ($result.ExitCode -ne 0) {
        Write-Output "Rejected without changes: $($result.Error)"
        exit 1
    }
    $preview = $result.Output | ConvertFrom-Json
    if ($preview.sha256 -ne $before.ToLowerInvariant()) { throw 'The reviewed digest differs from the file on disk.' }
    Show-Preview $preview | Format-Table -AutoSize
    Write-Output "Importable providers: $(@($preview.importable) -join ', ')"
    Write-Output 'The connection file is unchanged. Approve the copy in the editor: AI > 이전 편집기의 모델 키 가져오기…'
    return
}

# Synthetic control: a file protected exactly like the previous launcher's helper did.
Add-Type -AssemblyName System.Security
$repository = Split-Path -Parent $PSScriptRoot
$trial = Join-Path $repository "build/rhwp-wrap/r14-synthetic-model-keys-$([guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory -Path $trial | Out-Null
$file = Join-Path $trial 'connections.dpapi'
$entropy = [Text.Encoding]::UTF8.GetBytes('Jueony.Connections.v1')
function Protect-Synthetic($Value) {
    $clear = [Text.Encoding]::UTF8.GetBytes(($Value | ConvertTo-Json -Depth 6 -Compress))
    [Security.Cryptography.ProtectedData]::Protect($clear, $entropy, [Security.Cryptography.DataProtectionScope]::CurrentUser)
}
$marker = 'synthetic-r14-key-never-printed'
$connections = @(
    @{ config = @{ id = 'a'; adapterId = 'openai-responses'; label = '합성 OpenAI'; endpoint = 'https://api.openai.com/v1'; modelId = 'synthetic' }; key = "$marker-1" }
    @{ config = @{ id = 'b'; adapterId = 'anthropic'; label = '합성 중계'; endpoint = 'https://relay.example.invalid/v1'; modelId = 'synthetic' }; key = "$marker-2" }
    @{ config = @{ id = 'c'; adapterId = 'openai-compatible'; label = '합성 로컬'; endpoint = 'http://127.0.0.1:11434/v1'; modelId = 'synthetic' }; key = "$marker-3" }
)
[IO.File]::WriteAllBytes($file, (Protect-Synthetic @{ version = 1; connections = $connections }))
$result = Invoke-Preview @('preview-model-keys', $file)
if ($result.ExitCode -ne 0) { throw "Synthetic preview failed: $($result.Error)" }
if ($result.Output.Contains($marker)) { throw 'The preview printed key text.' }
$preview = $result.Output | ConvertFrom-Json
$outcomes = @($preview.connections | ForEach-Object outcome) -join ','
if ($outcomes -ne 'ready,custom-endpoint,no-native-slot') { throw "Unexpected outcomes: $outcomes" }
if ((@($preview.importable) -join ',') -ne 'openai-responses') { throw 'Unexpected importable providers.' }

[IO.File]::WriteAllBytes($file, (Protect-Synthetic @{ version = 2; connections = $connections }))
$newer = Invoke-Preview @('preview-model-keys', $file)
if ($newer.ExitCode -eq 0 -or $newer.Error.Contains($marker)) { throw 'A newer connection format was not rejected cleanly.' }
[IO.File]::WriteAllText($file, (@{ version = 1; connections = $connections } | ConvertTo-Json -Depth 6 -Compress))
$plain = Invoke-Preview @('preview-model-keys', $file)
if ($plain.ExitCode -eq 0 -or ($plain.Output + $plain.Error).Contains($marker)) { throw 'A plaintext file was not rejected cleanly.' }

Show-Preview $preview | Format-Table -AutoSize
Write-Output "Synthetic control passed in $trial"
