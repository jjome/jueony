param([Parameter(Mandatory)][string]$Binary)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$root = (Resolve-Path "$repo/build/rhwp-wrap/nr-09-task-12").Path
$program = (Resolve-Path -LiteralPath $Binary).Path
if (!$program.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Use an isolated long-window test binary'
}

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
public static class JueonyDesktopRun {
 [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
 struct Startup { public int Size; public string Reserved, Desktop, Title; public int X,Y,Width,Height,XChars,YChars,Fill,Flags; public short Show,ReservedSize; public IntPtr ReservedData,Stdin,Stdout,Stderr; }
 [StructLayout(LayoutKind.Sequential)]
 struct ProcessInfo { public IntPtr Process,Thread; public int ProcessId,ThreadId; }
 [DllImport("user32",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern IntPtr CreateDesktop(string name, IntPtr device, IntPtr mode, int flags, int access, IntPtr attributes);
 [DllImport("user32",SetLastError=true)] static extern bool CloseDesktop(IntPtr desktop);
 [DllImport("kernel32",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern bool CreateProcess(string application, StringBuilder command, IntPtr pa, IntPtr ta, bool inherit, int flags, IntPtr env, string cwd, ref Startup startup, out ProcessInfo result);
 [DllImport("kernel32",SetLastError=true)] static extern uint WaitForSingleObject(IntPtr process,uint ms);
 [DllImport("kernel32",SetLastError=true)] static extern bool GetExitCodeProcess(IntPtr process,out int code);
 [DllImport("kernel32",SetLastError=true)] static extern bool GetSystemTimes(out long idle,out long kernel,out long user);
 [DllImport("kernel32")] static extern bool CloseHandle(IntPtr handle);
 public static long[] CpuTicks() {
  long idle,kernel,user;
  if(!GetSystemTimes(out idle,out kernel,out user)) throw new Win32Exception();
  return new[] { idle, kernel+user };
 }
 public static int Run(string shell,string command,string cwd,uint timeout) {
  string name="Jueony-NR09-"+Guid.NewGuid().ToString("N");
  var desktop=CreateDesktop(name,IntPtr.Zero,IntPtr.Zero,0,0x0087,IntPtr.Zero);
  if(desktop==IntPtr.Zero) throw new Win32Exception();
  try {
   var startup=new Startup { Size=Marshal.SizeOf<Startup>(), Desktop=name };
   ProcessInfo p;
   if(!CreateProcess(shell,new StringBuilder(command),IntPtr.Zero,IntPtr.Zero,false,0x08000000,IntPtr.Zero,cwd,ref startup,out p)) throw new Win32Exception();
   try {
    uint result=WaitForSingleObject(p.Process,timeout);
    if(result!=0) throw new InvalidOperationException("Wait result "+result);
    int code;
    if(!GetExitCodeProcess(p.Process,out code)) throw new Win32Exception();
    return code;
   } finally { CloseHandle(p.Thread); CloseHandle(p.Process); }
  } finally { CloseDesktop(desktop); }
 }
}
'@

$run = (New-Item -ItemType Directory (Join-Path (Split-Path -Parent $program) ('measure-' + [guid]::NewGuid().ToString('N')))).FullName
$cmd = Join-Path $env:SystemRoot 'System32/cmd.exe'
$case = 'window::window_performance_test::large_document::native_large_document_baseline'
$envs = @('TEMP','TMP','LOCALAPPDATA','APPDATA','JUEONY_NR09_PAGE_TREE_REUSE','JUEONY_LARGE_WINDOW_PERF_SCOPED_REGRESSION')
$prior = @{}
foreach ($name in $envs) { $prior[$name] = [Environment]::GetEnvironmentVariable($name,'Process') }

function Open-RunProfile($tag) {
    $env:TEMP = (New-Item -ItemType Directory -Path "$run/$tag/temp" -Force).FullName
    $env:TMP = $env:TEMP
    $env:LOCALAPPDATA = (New-Item -ItemType Directory -Path "$run/$tag/local" -Force).FullName
    $env:APPDATA = (New-Item -ItemType Directory -Path "$run/$tag/roaming" -Force).FullName
}

function Run-Isolated($testName, $filter, $log, $timeout) {
    $command = 'cmd.exe /d /s /c ""' + $program + '" --exact ' + $testName + ' ' + $filter +
        ' --nocapture --test-threads=1 > "' + $log + '" 2>&1"'
    [JueonyDesktopRun]::Run($cmd,$command,$run,$timeout)
}

function Count-BuildProcesses {
    @(Get-Process cargo,rustc,clang,ld.lld -ErrorAction SilentlyContinue).Count
}

$logs = @()
try {
    Write-Output "measurement_directory=$run"
    Get-FileHash -LiteralPath $program
    $env:JUEONY_LARGE_WINDOW_PERF_SCOPED_REGRESSION = '1'
    $index = 0
    foreach ($mode in @('off','on','on','off')) {
        $index++
        $tag = "$index-$mode"
        Open-RunProfile $tag
        if ($mode -eq 'on') { $env:JUEONY_NR09_PAGE_TREE_REUSE = '1' }
        else { Remove-Item Env:JUEONY_NR09_PAGE_TREE_REUSE -ErrorAction SilentlyContinue }
        $log = Join-Path $run "window-$tag.log"
        $buildBefore = Count-BuildProcesses
        $before = [JueonyDesktopRun]::CpuTicks()
        $status = Run-Isolated $case '--ignored' $log 480000
        $after = [JueonyDesktopRun]::CpuTicks()
        $buildAfter = Count-BuildProcesses
        $busy = 100 * (1 - ($after[0] - $before[0]) / ($after[1] - $before[1]))
        Write-Output ('{0} cpu_busy_pct={1:F2} build_processes_start={2} build_processes_end={3} exit={4}' -f $tag,$busy,$buildBefore,$buildAfter,$status)
        Get-FileHash -LiteralPath $log
        if ($status) {
            Get-Content -LiteralPath $log -Tail 24
            throw "Large-window regression failed in $tag"
        }
        $logs += $log
    }

    $pattern = '^(fixture=|source_unchanged=|ui_caret |selection_proof |selection_pixels )'
    $expected = @(Select-String -LiteralPath $logs[0] -Pattern $pattern | ForEach-Object Line)
    if ($expected.Count -ne 28) { throw "Expected 28 proof records and found $($expected.Count)" }
    foreach ($log in $logs[1..3]) {
        $observed = @(Select-String -LiteralPath $log -Pattern $pattern | ForEach-Object Line)
        if (($expected -join "`n") -cne ($observed -join "`n")) { throw "Fixture, caret or sampled frame differs in $log" }
    }
    $expected | Where-Object { $_ -like 'fixture=*' }
    Write-Output "matched_proof_records=$($expected.Count) modes=$($logs.Count)"

    Open-RunProfile 'related'
    $env:JUEONY_NR09_PAGE_TREE_REUSE = '1'
    foreach ($test in @(
        'window::word_delete_test::native_f3_and_ctrl_delete_respect_body_section_boundaries'
        'window::window_bookmark_test::native_point_bookmark_navigation_and_history_isolate_tabs'
        'window::window_solid_background_test::solid_background_menu_preserves_master_and_neighbor_in_both_formats'
    )) {
        $name = ($test -split '::')[-1]
        $log = Join-Path $run "$name.log"
        $status = Run-Isolated $test '' $log 90000
        Get-Content -LiteralPath $log -Tail 15
        Get-FileHash -LiteralPath $log
        if ($status -or !(Select-String -LiteralPath $log -Pattern '^test result: ok\. 1 passed; 0 failed;' -Quiet)) {
            throw "Related window test failed: $name"
        }
    }
} finally {
    foreach ($name in $envs) { [Environment]::SetEnvironmentVariable($name,$prior[$name],'Process') }
}
