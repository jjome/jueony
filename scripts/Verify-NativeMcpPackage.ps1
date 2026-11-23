#requires -Version 7.0
param(
 [Parameter(Mandatory)][string]$PackageDirectory,
 [Parameter(Mandatory)][string]$Source,
 [Parameter(Mandatory)][string]$EvidenceDirectory,
 [Parameter(Mandatory)][string]$Expected,
 [string]$Replacement='MCP desktop approved'
)

$ErrorActionPreference='Stop'
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Approval {
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint id);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr window, int id);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr target, uint message, IntPtr wp, IntPtr lp);
}
"@
$d=(Resolve-Path -LiteralPath $EvidenceDirectory).Path
$w=(New-Item -ItemType Directory "$d/mcp-desktop-$([guid]::NewGuid().ToString('N'))").FullName
Copy-Item -LiteralPath $Source -Destination "$w/source.hwp"
$sha=(Get-FileHash "$w/source.hwp").Hash
$start=[Diagnostics.ProcessStartInfo]::new((Join-Path (Resolve-Path -LiteralPath $PackageDirectory).Path 'jueony-doc.exe'))
$start.UseShellExecute=$false
$start.CreateNoWindow=$true
$start.RedirectStandardInput=$true
$start.RedirectStandardOutput=$true
$start.StandardInputEncoding=[Text.UTF8Encoding]::new($false)
$start.StandardOutputEncoding=[Text.UTF8Encoding]::new($false)
$start.ArgumentList.Add('mcp')
$start.ArgumentList.Add($w)
$p=[Diagnostics.Process]::Start($start)
function Send($request) { $p.StandardInput.WriteLine(($request | ConvertTo-Json -Depth 8 -Compress)); $p.StandardInput.Flush() }
function Read-Reply {
 $task=$p.StandardOutput.ReadLineAsync()
 if (!$task.Wait(25000)) { throw 'No MCP response' }
 $task.Result | ConvertFrom-Json
}
function Click-Review([int]$button, [scriptblock]$BeforeClick = {}) {
 $deadline=[DateTime]::UtcNow.AddSeconds(25)
 while ([DateTime]::UtcNow -lt $deadline) {
  $window=[Approval]::FindWindow('#32770','Jueony — MCP edit approval')
  [uint32]$owner=0
  if ($window -ne [IntPtr]::Zero) { [void][Approval]::GetWindowThreadProcessId($window,[ref]$owner) }
  if ($owner -eq $p.Id) {
   & $BeforeClick
   $control=[Approval]::GetDlgItem($window,$button)
   if ($control -eq [IntPtr]::Zero -or ![Approval]::PostMessage($control,0xF5,[IntPtr]::Zero,[IntPtr]::Zero)) { throw 'Cannot click approval control' }
   return
  }
  Start-Sleep -Milliseconds 100
 }
 throw 'Native approval window unavailable'
}
try {
 Send @{jsonrpc='2.0';id=1;method='initialize';params=@{protocolVersion='2025-11-25';capabilities=@{};clientInfo=@{name='probe';version='1'}}}
 if ((Read-Reply).result.protocolVersion -ne '2025-11-25') { throw 'MCP init failed' }
 Send @{jsonrpc='2.0';method='notifications/initialized'}
 Send @{jsonrpc='2.0';id=2;method='tools/list'}
 $listed=Read-Reply
 if (@($listed.result.tools).Count -ne 1 -or $listed.result.tools[0].name -ne 'jueony_save_edited_copy') { throw 'Wrong MCP tools' }
 foreach ($target in 'cancel.hwpx','claimed.hwpx','approved.hwpx') {
  Send @{jsonrpc='2.0';id=$target;method='tools/call';params=@{name='jueony_save_edited_copy';arguments=@{
   source='source.hwp';target=$target;sourceSha256=$sha;section=0;paragraph=0;expected=$Expected;replacement=$Replacement
  }}}
  switch ($target) {
   'cancel.hwpx' { Click-Review 7 }
   'claimed.hwpx' { Click-Review 6 { [IO.File]::WriteAllBytes("$w/claimed.hwpx",[byte[]](1,2,3)) } }
   'approved.hwpx' { Click-Review 6 }
  }
  $reply=Read-Reply
  switch ($target) {
   'cancel.hwpx' {
    if (!$reply.result.isError -or (Test-Path "$w/$target")) { throw 'Cancel saved a copy' }
   }
   'claimed.hwpx' {
    if (!$reply.result.isError -or ([IO.File]::ReadAllBytes("$w/$target") -join ',') -cne '1,2,3') {
     throw 'Claimed target was overwritten'
    }
   }
   'approved.hwpx' {
    if ($reply.result.isError -or !(Test-Path "$w/$target")) { throw 'Approval did not save a copy' }
    $result=$reply.result.content[0].text | ConvertFrom-Json
    $actual=(Get-FileHash "$w/$target").Hash
    if ($result.format -ne 'hwpx' -or $result.outputSha256 -ine $actual) { throw 'Wrong saved format or digest' }
    $opened=& $start.FileName inspect "$w/$target" 1
    if ($LASTEXITCODE -ne 0 -or ($opened | ConvertFrom-Json).format -ne 'hwpx') { throw 'Cannot reopen package CLI output' }
   }
  }
  "PASS $target"
 }
 if ((Get-FileHash "$w/source.hwp").Hash -ne $sha) { throw 'Source changed' }
 $p.StandardInput.Close()
 if (!$p.WaitForExit(5000) -or $p.ExitCode -ne 0) { throw 'MCP subprocess did not shut down cleanly' }
 "Artifacts $w"
} finally {
 if (!$p.HasExited) { $p.Kill(); $p.WaitForExit() }
 $p.Dispose()
}
