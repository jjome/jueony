#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Harness,
    [Parameter(Mandatory)][string]$SourceRoot,
    [Parameter(Mandatory)][string]$Kit,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [ValidateSet('712b82875b039322459a7eabfe493806d9dd3b45','5583959d36f2cd6f9d95b509210d962016ca5e5a')]
    [string]$Revision = '712b82875b039322459a7eabfe493806d9dd3b45',
    [ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedArchiveSha256,
    [switch]$CaptureSaveNotice,
    [int[]]$Points = @(371,136,482,136)
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$kitDirectory = (Resolve-Path -LiteralPath $Kit).Path
$sourceRoot = (Resolve-Path -LiteralPath $SourceRoot).Path
$producer = Split-Path -Parent $kitDirectory
$receipt = @(Get-Content -LiteralPath (Join-Path $producer 'source.log'))
$archiveHash = if ($ExpectedArchiveSha256) { $ExpectedArchiveSha256.ToLowerInvariant() } else {
    (Get-Content -LiteralPath (Join-Path $producer 'tar-before.log') -Raw).Trim().ToLowerInvariant()
}
if ($receipt[0] -cne $revision -or $archiveHash -notmatch '^[a-f0-9]{64}$') {
    throw 'Unexpected producer source receipt.'
}
foreach ($stage in 'check','build','package') {
    if ((Get-Content -LiteralPath (Join-Path $producer "$stage-exit.log") -Raw).Trim() -ne '0') {
        throw "Producer $stage did not finish successfully."
    }
}
$source = Get-Content -LiteralPath $Harness -Raw
$rootLine = '$root = (Resolve-Path (Join-Path $PSScriptRoot ''../..'')).Path'
$profileLine = '$profile = Get-EffectiveLocalAppData'
foreach ($anchor in $rootLine,$profileLine,'26b3b61dbb26ee0fde3a89dba96e94f925d26e06','27097b2015e8999a01758f0b603311bb847ae3e25109504e6eedeae1b271aa72') {
    if (!$source.Contains($anchor,[StringComparison]::Ordinal)) { throw "Unrecognized harness anchor: $anchor" }
}

# Leave CLI conversions and the existing Win32 assertions untouched.
$source = $source.Replace($rootLine,('$root = ''{0}''' -f $sourceRoot.Replace("'","''")))
$source = $source.Replace('26b3b61dbb26ee0fde3a89dba96e94f925d26e06',$revision).
    Replace('27097b2015e8999a01758f0b603311bb847ae3e25109504e6eedeae1b271aa72',$archiveHash).
    Replace('Use the exact verified 26b3b61d kit.',"Use the exact verified $Revision kit.")
$source = $source.Replace('Start-TestProcess $install.EditorExecutable','Start-N016CapturedEditor $install.EditorExecutable').
    Replace('Stop-TestProcess $editor; $editor.Dispose()','Finish-N016CapturedEditor $editor').
    Replace('Stop-TestProcess $reader; $reader.Dispose()','Finish-N016CapturedEditor $reader')
$capture = @'
$captures = @{}
function Start-N016CapturedEditor([string]$Executable,[string[]]$Arguments,[string]$Directory) {
    $process = Start-TestProcess $Executable $Arguments $Directory -Capture
    $captures[$process.Id] = @{
        stdout = $process.StandardOutput.ReadToEndAsync()
        stderr = $process.StandardError.ReadToEndAsync()
        prefix = Join-Path $Directory ("field-{0}-{1}" -f [IO.Path]::GetExtension($Arguments[0]).TrimStart('.'),$process.Id)
    }
    return $process
}
function Finish-N016CapturedEditor([Diagnostics.Process]$Process) {
    $entry = $captures[$Process.Id]
    try {
        Stop-TestProcess $Process
        foreach ($stream in 'stdout','stderr') {
            if (!$entry[$stream].Wait(5000)) { throw "Child $stream capture did not finish." }
            [IO.File]::WriteAllText("$($entry.prefix).$stream.log",$entry[$stream].GetAwaiter().GetResult())
        }
        Write-Host "Capture PID $($Process.Id) exit=$($Process.ExitCode) stderr=$($entry.prefix).stderr.log"
    } finally {
        $captures.Remove($Process.Id)
        $Process.Dispose()
    }
}
'@
$source = $source.Replace($profileLine,$capture + [Environment]::NewLine + $profileLine)
if ($CaptureSaveNotice) {
    $anchor = '(?m)^(            Cancel-Field \$editor \$dialog)(\r?\n)(            ''0x)'
    if ([regex]::Matches($source,$anchor).Count -ne 1) { throw 'Could not locate the writer field cancellation.' }
    $source = [regex]::Replace($source,$anchor,'$1$2            Save-View $$window "$$extension-save-notice.png"$2$3')
}
$run = (New-Item -ItemType Directory -Path $ScratchDirectory).FullName
$adapted = Join-Path $run 'Test-InstalledN016CellField.ps1'
$null = [scriptblock]::Create($source)
[IO.File]::WriteAllText($adapted,$source)
& $adapted -Kit $kitDirectory -ScratchDirectory (Join-Path $run 'case') -RestoreDirection -Points $Points
