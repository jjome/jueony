#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$FixtureDirectory,
    [Parameter(Mandatory)][string]$Output
)
$ErrorActionPreference = 'Stop'
$kits = @(
    @{id='f514be8b'; cli='7867455FF2D1517C00148D663FCC6660E3B4CD1D36964CD4571FF8E5C8E80FA7'},
    @{id='4bde1a73'; cli='C6BF9F3D18CEB5F2B382EA3EE6D5C87869FFF5E482671FE5DABBC55BDCDAC374'}
)
$digests = [ordered]@{
    hwp='B1456EA500E6BFBA439F826D952986F7A3359028161B1405FA674F217F960A7A'
    hwpx='8789FC18599CE4C5C12CB51F0A98FDF506E51CAAB51DC7318F29C2F9DAF021CF'
}
function Assert-Digest($Path, $Digest) {
    if ((Get-FileHash -LiteralPath $Path).Hash -cne $Digest) { throw "Unexpected SHA-256: $Path" }
}
function Assert-QuietHost {
    $active = @(Get-Process cargo,rustc,clang,ld,lld,ld.lld,link,jueony-editor-native -ErrorAction SilentlyContinue)
    if ($active.Count) { throw "Competing process: $($active.ProcessName -join ', ')" }
}
foreach ($kit in $kits) {
    $kit.exe = (Resolve-Path "build/nr25/release-$($kit.id)/kit/package/jueony-doc.exe").Path
    Assert-Digest $kit.exe $kit.cli
}
$sources = @{}
foreach ($format in $digests.Keys) {
    $sources[$format] = (Resolve-Path "$FixtureDirectory/73-pages-$format.$format").Path
    Assert-Digest $sources[$format] $digests[$format]
}
$out = (New-Item -ItemType Directory $Output).FullName
Add-Type -AssemblyName Microsoft.VisualBasic
$machine = [Microsoft.VisualBasic.Devices.ComputerInfo]::new()
[ordered]@{
    os=[Environment]::OSVersion.Version.ToString()
    arch=[Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    logicalProcessors=[Environment]::ProcessorCount
    physicalBytes=$machine.TotalPhysicalMemory
    startedUtc=[DateTime]::UtcNow.ToString('o')
} | ConvertTo-Json | Set-Content "$out/environment.json"
foreach ($pair in 0..5) {
    foreach ($format in $digests.Keys) {
        $first = if ($format -eq 'hwp') { $pair % 2 } else { 1 - $pair % 2 }
        foreach ($index in @($first, (1 - $first))) {
            $kit = $kits[$index]
            $source = $sources[$format]
            $trial = (New-Item -ItemType Directory "$out/$pair-$format-$($kit.id)").FullName
            $start = [Diagnostics.ProcessStartInfo]::new($kit.exe)
            $start.UseShellExecute = $false
            $start.CreateNoWindow = $true
            $start.WorkingDirectory = $trial
            $start.RedirectStandardOutput = $true
            $start.RedirectStandardError = $true
            foreach ($name in 'TEMP','APPDATA','LOCALAPPDATA') {
                $start.Environment[$name] = (New-Item -ItemType Directory "$trial/$name").FullName
            }
            $start.Environment['TMP'] = $start.Environment['TEMP']
            $start.Environment['PATH'] = "$env:SystemRoot\System32;$env:SystemRoot"
            $start.ArgumentList.Add('inspect')
            $start.ArgumentList.Add($source)
            Assert-QuietHost
            $free = $machine.AvailablePhysicalMemory
            $utc = [DateTime]::UtcNow.ToString('o')
            $watch = [Diagnostics.Stopwatch]::StartNew()
            $process = [Diagnostics.Process]::Start($start)
            try {
                $stdout = $process.StandardOutput.ReadToEndAsync()
                $stderr = $process.StandardError.ReadToEndAsync()
                if (!$process.WaitForExit(30000)) { throw 'CLI inspect timed out.' }
                $watch.Stop()
                Assert-QuietHost
                if ($process.ExitCode -or $stderr.Result -or
                    $stdout.Result.Trim() -cne ('{"format":"'+$format+'","page_count":73}')) {
                    throw "Unexpected CLI result: exit=$($process.ExitCode) out=$($stdout.Result) err=$($stderr.Result)"
                }
                Assert-Digest $source $digests[$format]
                [ordered]@{
                    pair=$pair; format=$format; kit=$kit.id; milliseconds=$watch.Elapsed.TotalMilliseconds
                    hostFreeBytesBefore=$free; startedUtc=$utc; pid=$process.Id
                    pages=73; sourceSha256=$digests[$format].ToLowerInvariant()
                    stdout=$stdout.Result.Trim()
                } | ConvertTo-Json -Compress | Add-Content "$out/inspect.jsonl"
            } finally {
                if (!$process.HasExited) { $process.Kill($true); $null = $process.WaitForExit(5000) }
                $process.Dispose()
            }
        }
    }
}
foreach ($kit in $kits) { Assert-Digest $kit.exe $kit.cli }
