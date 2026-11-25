param(
    [Parameter(Mandatory)][string]$OldKit,
    [Parameter(Mandatory)][string]$NewKit,
    [Parameter(Mandatory)][string]$FixtureDirectory,
    [Parameter(Mandatory)][string]$Output
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot/../../..").Path
$cases = @(
    @{ Name='26b3b61d'; Kit=$OldKit; Hash='D44455AC601C85703B39251DD6F2CBD2EB4F56C53576D45490877ECB44E0E2D2' },
    @{ Name='712b8287'; Kit=$NewKit; Hash='BF9E508BF6FD4AF59BE2A14020906FA4D060BC372412B4857A00446BE978CC7F' }
)
$inputs = @{
    hwp='B1456EA500E6BFBA439F826D952986F7A3359028161B1405FA674F217F960A7A'
    hwpx='8789FC18599CE4C5C12CB51F0A98FDF506E51CAAB51DC7318F29C2F9DAF021CF'
}
foreach ($case in $cases) {
    $case.Executable = (Resolve-Path "$($case.Kit)/package/jueony-editor-native.exe").Path
    if ((Get-FileHash $case.Executable).Hash -cne $case.Hash -or
        (Get-FileHash "$($case.Kit)/package/engine-source.json").Hash -cne 'F7B313C66EC97EF58B208DBF281AF11678A204301C2455F8D123234D16AE3539') {
        throw "Kit fingerprint mismatch for $($case.Name)."
    }
}
foreach ($format in 'hwp','hwpx') {
    if ((Get-FileHash "$FixtureDirectory/73-pages-$format.$format").Hash -cne $inputs[$format]) {
        throw "Synthetic fixture fingerprint mismatch for $format."
    }
}
$desktop = Get-Content "$PSScriptRoot/nr-09-long-window-run.ps1" -Raw
$first = $desktop.IndexOf('Add-Type -TypeDefinition')
$last = $desktop.IndexOf('$run =')
Invoke-Expression $desktop.Substring($first,$last-$first)

function Get-Load {
    $before = [JueonyDesktopRun]::CpuTicks()
    Start-Sleep -Seconds 3
    $after = [JueonyDesktopRun]::CpuTicks()
    [pscustomobject]@{
        Cpu = [math]::Round(100 * (1 - ($after[0] - $before[0]) / ($after[1] - $before[1])),2)
        Builders = @(Get-Process cargo,rustc,clang,ld.lld -ErrorAction SilentlyContinue).Count
        FreeKiB = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory
    }
}
$out = (New-Item -ItemType Directory $Output).FullName
$child = Join-Path $out 'observe-open.ps1'
@'
param($Repo,$Executable,$InputDocument,$Result)
$ErrorActionPreference = 'Stop'
trap {
    $_ | Out-String | Set-Content "$Result.error.log"
    exit 1
}
$ast = [scriptblock]::Create((Get-Content "$Repo/scripts/test-native-editor-portable-install.ps1" -Raw)).Ast
foreach ($name in 'Initialize-TestMenu','Start-TestProcess','Stop-TestProcess','Get-EffectiveLocalAppData') {
    $fn = $ast.Find({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -ceq $name},$true)
    . ([scriptblock]::Create($fn.Extent.Text))
}
$profile = Get-EffectiveLocalAppData
if ($profile -notmatch '\\openai\.codex_2p2nqsd0c76g0\\AC\\#!sandbox\.\{[a-f0-9-]+\}$' -or
    (Test-Path "$profile/Jueony") -or (Test-Path Env:JUEONY_INSTITUTION_POLICY)) {
    throw 'A fresh disposable Windows Known Folder is required.'
}
Initialize-TestMenu
$title = "$([IO.Path]::GetFileName($InputDocument)) — Jueony"
$timer = [Diagnostics.Stopwatch]::StartNew()
$editor = Start-TestProcess $Executable @($InputDocument) (Split-Path $Result -Parent)
try {
    do {
        $window = [JueonyPortableQa.Menu]::FindWindow($editor.Id,$title)
        if ($window -ne [IntPtr]::Zero) { break }
        if ($editor.HasExited -or $timer.Elapsed.TotalSeconds -gt 15) { throw 'Document window unavailable.' }
        Start-Sleep -Milliseconds 5
    } while ($true)
    $timer.Stop()
    if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000) -or $editor.ExitCode) { throw 'Editor did not close normally.' }
    [pscustomobject]@{ milliseconds=$timer.Elapsed.TotalMilliseconds; pid=$editor.Id } |
        ConvertTo-Json -Compress | Set-Content $Result
} finally { Stop-TestProcess $editor; $editor.Dispose() }
'@ | Set-Content -Encoding utf8NoBOM $child
$shell = (Get-Process -Id $PID).Path
$deadline = [DateTime]::UtcNow.AddMinutes(4)
foreach ($format in 'hwp','hwpx') {
    $source = (Resolve-Path "$FixtureDirectory/73-pages-$format.$format").Path
    foreach ($pair in 0..3) {
        foreach ($index in @(($pair % 2), (1 - $pair % 2))) {
            $case = $cases[$index]
            do {
                if ([DateTime]::UtcNow -ge $deadline) { throw 'The load gate exhausted the measurement window.' }
                $load = Get-Load
                $load | ConvertTo-Json -Compress | Add-Content "$out/load.jsonl"
            } while ($load.Builders -or $load.Cpu -gt 35 -or $load.FreeKiB -lt 2MB)
            $result = Join-Path $out "$format-$pair-$($case.Name).json"
            $command = '"' + $shell + '" -NoProfile -File "' + $child + '" "' + $repo + '" "' +
                $case.Executable + '" "' + $source + '" "' + $result + '"'
            $cpuBefore = [JueonyDesktopRun]::CpuTicks()
            $exit = [JueonyDesktopRun]::Run($shell,$command,$out,30000)
            $cpuAfter = [JueonyDesktopRun]::CpuTicks()
            $buildersAfter = @(Get-Process cargo,rustc,clang,ld.lld -ErrorAction SilentlyContinue).Count
            if ($exit -or !(Test-Path $result)) { throw "Observer failed with exit $exit." }
            if ((Get-FileHash $source).Hash -cne $inputs[$format]) { throw 'Synthetic source changed.' }
            $record = Get-Content $result -Raw | ConvertFrom-Json
            $record | Add-Member -NotePropertyMembers @{
                kit=$case.Name; format=$format; pair=$pair; fixtureSha256=$inputs[$format];
                preflight=$load; buildersAfter=$buildersAfter; cpuTicksBefore=$cpuBefore; cpuTicksAfter=$cpuAfter
            }
            $record | ConvertTo-Json -Depth 4 | Set-Content $result
            if ($buildersAfter) { throw 'Build overlap after observed window open.' }
        }
    }
}
