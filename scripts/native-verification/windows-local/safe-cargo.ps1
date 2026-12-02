# Shared helpers: the cargo environment of scripts/Build-RhwpWrap.ps1 and a cargo runner that stops
# the whole build if the NVMe controller resets (System log, stornvme event 129) while it runs.
function Set-CargoEnvironment([string]$Root) {
    $tools = Join-Path $Root '.tools'
    $gnu = 'x86_64-pc-windows-gnu'
    $toolchain = "1.93.1-$gnu"
    $mingw = Join-Path $tools 'downloads\llvm-mingw-20261117-ucrt-x86_64\bin'
    $linker = Join-Path $mingw 'x86_64-w64-mingw32-gcc.exe'
    $script:Cargo = Join-Path $tools 'cargo\bin\cargo.exe'
    $env:RUSTUP_HOME = Join-Path $tools 'rustup'
    $env:CARGO_HOME = Join-Path $tools 'cargo'
    $env:RUSTUP_TOOLCHAIN = $toolchain
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $linker
    $env:CC_x86_64_pc_windows_gnu = $linker
    $env:AR_x86_64_pc_windows_gnu = Join-Path $mingw 'x86_64-w64-mingw32-ar.exe'
    $env:LIBRARY_PATH = Join-Path $tools "rustup\toolchains\$toolchain\lib\rustlib\$gnu\lib\self-contained"
    $env:PATH = "$mingw;$(Split-Path -Parent $script:Cargo);$env:PATH"
    $env:CARGO_TERM_COLOR = 'never'
    $env:CARGO_BUILD_JOBS = '2'
    # Fewer disk writes: no incremental cache and no debug info in test and check builds.
    $env:CARGO_INCREMENTAL = '0'
    $env:CARGO_PROFILE_DEV_DEBUG = '0'
    $env:CARGO_PROFILE_TEST_DEBUG = '0'
}

function Get-NvmeResetCount([datetime]$Since) {
    try {
        @(Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'stornvme'; Id = 129; StartTime = $Since } -ErrorAction Stop).Count
    } catch { 0 }
}

# Returns the cargo exit code, or 9001 if the build was stopped because of NVMe resets.
function Invoke-SafeCargo([string[]]$CargoArgs, [string]$Log) {
    $quoted = ($CargoArgs | ForEach-Object { if ("$_" -match '\s') { "`"$_`"" } else { "$_" } }) -join ' '
    $start = Get-Date
    $process = Start-Process -FilePath cmd.exe -ArgumentList "/d /c `"`"$script:Cargo`" $quoted > `"$Log`" 2>&1`"" -WindowStyle Hidden -PassThru
    while (!$process.HasExited) {
        Start-Sleep -Seconds 10
        if ((Get-NvmeResetCount $start) -gt 0) {
            & taskkill.exe /PID $process.Id /T /F | Out-Null
            # The killed cmd may still hold the log open for a moment; never let the marker write fail the run.
            for ($try = 0; $try -lt 10; $try++) {
                try { Add-Content -Encoding utf8 -Path $Log -Value "ABORTED_NVME_RESET $(Get-Date -Format o)" -ErrorAction Stop; break }
                catch { Start-Sleep -Milliseconds 500 }
            }
            return 9001
        }
    }
    $process.WaitForExit()
    return $process.ExitCode
}
