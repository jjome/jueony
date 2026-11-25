param(
    [Parameter(Mandatory)] [string] $Hwp,
    [Parameter(Mandatory)] [string] $Hwpx,
    [Parameter(Mandatory)] [string] $Output,
    [string] $Probe,
    [switch] $PreflightOnly
)
$ErrorActionPreference = 'Stop'
if (Test-Path $Output) { throw 'Use a fresh output directory.' }
$hwpPath = (Resolve-Path $Hwp).Path
$hwpxPath = (Resolve-Path $Hwpx).Path
$expected = @{
    $hwpPath = 'b1456ea500e6bfba439f826d952986f7a3359028161b1405fa674f217f960a7a'
    $hwpxPath = '8789fc18599ce4c5c12cb51f0a98fdf506e51caab51dc7318f29c2f9daf021cf'
}
$root = (New-Item -ItemType Directory $Output).FullName
function Check-Inputs {
    foreach ($path in $expected.Keys) {
        $hash = (Get-FileHash -LiteralPath $path).Hash
        if ($hash -ne $expected[$path]) { throw "Input SHA-256 mismatch for $path" }
        [pscustomobject]@{ file = Split-Path $path -Leaf; bytes = (Get-Item -LiteralPath $path).Length; sha256 = $hash } |
            ConvertTo-Json -Compress | Add-Content (Join-Path $root 'inputs.jsonl')
    }
}
function Read-Load {
    $processes = @(Get-CimInstance Win32_Process -Filter "Name='rustc.exe' OR Name='cargo.exe' OR Name='lld.exe' OR Name='ld.lld.exe' OR Name='link.exe'")
    $builders = @($processes | Where-Object {
        $_.Name -in @('lld.exe', 'ld.lld.exe', 'link.exe') -or
        ($_.Name -eq 'rustc.exe' -and [string]$_.CommandLine -notmatch '--emit[ =](?:dep-info,)?metadata(?:\s|$)')
    })
    $cpu = Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'"
    [pscustomobject]@{
        utc = [DateTime]::UtcNow.ToString('o')
        cpu = $cpu.PercentProcessorTime
        freeKiB = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory
        builds = $builders.Count
        pids = @($builders.ProcessId)
        cargoAndMetadata = $processes.Count - $builders.Count
    }
}
Check-Inputs
$start = Read-Load
$start | ConvertTo-Json -Compress | Set-Content (Join-Path $root 'load.jsonl')
if ($PreflightOnly) { $start; return }
if ($start.builds -gt 0 -or $start.freeKiB -lt 2MB) { throw 'Existing build or insufficient memory; probe was not started.' }
$exe = (Resolve-Path $Probe).Path
Get-FileHash $exe | ConvertTo-Json | Set-Content (Join-Path $root 'probe.json')
$env:TEMP = (New-Item -ItemType Directory (Join-Path $root 'tmp')).FullName
$env:TMP = $env:TEMP
$env:PATH = (New-Item -ItemType Directory (Join-Path $root 'empty-path')).FullName
$scratch = Join-Path $root 'scratch'
$childArgs = @($hwpPath, $hwpxPath, $scratch) | ForEach-Object { '"' + $_ + '"' }
$child = Start-Process -FilePath $exe -ArgumentList $childArgs -WindowStyle Hidden -PassThru -WorkingDirectory $root `
    -RedirectStandardOutput (Join-Path $root 'samples.log') -RedirectStandardError (Join-Path $root 'stderr.log')
$deadline = [DateTime]::UtcNow.AddMinutes(5)
$contended = $false
try {
    while (!$child.WaitForExit(1000)) {
        $load = Read-Load
        $load | ConvertTo-Json -Compress | Add-Content (Join-Path $root 'load.jsonl')
        $contended = $contended -or $load.builds -gt 0
        if ([DateTime]::UtcNow -gt $deadline) { throw 'Probe timed out.' }
    }
    $end = Read-Load
    $end | ConvertTo-Json -Compress | Add-Content (Join-Path $root 'load.jsonl')
    $contended = $contended -or $end.builds -gt 0
    if ($child.ExitCode -ne 0) { throw "Probe exited $($child.ExitCode)." }
    Check-Inputs
    if ($contended) { throw 'A build appeared during sampling; reject all timing samples.' }
} finally {
    if (!$child.HasExited) {
        $child.Kill()
        $child.WaitForExit()
    }
}
