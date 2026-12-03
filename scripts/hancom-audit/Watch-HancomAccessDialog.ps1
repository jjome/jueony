#requires -Version 5.1
# Unattended Hangul automation helper: while a corpus or print-set run is going, Hangul 2024 shows a
# file access approval dialog for every document unless Hancom's FilePathCheckerModule is registered.
# This watcher looks only at dialogs owned by Hwp.exe, logs every button it sees, and presses the
# allow button ("모두 허용" first, then "허용"/"접근 허용") so the run can finish without a person.
# Stop it with Ctrl+C or by deleting the -StopFile.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$LogPath,
    # Only dialogs that name a file inside this folder are approved.
    [Parameter(Mandatory)][string]$AllowedFolder,
    [string]$StopFile,
    [int]$PollMilliseconds = 400
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$allowPrefixes = @('모두 허용', '접근 허용')
$AllowedFolder = [IO.Path]::GetFullPath($AllowedFolder).TrimEnd('\') + '\'
Add-Type -Namespace 'HancomWatch' -Name 'Native' -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern bool PostMessage(System.IntPtr window, uint message, System.IntPtr wParam, System.IntPtr lParam);
'@
$root = [Windows.Automation.AutomationElement]::RootElement
$seen = @{}
$pressedAt = @{}

function Write-WatchLog([string]$Message) {
    $line = '{0} {1}' -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $Message
    Add-Content -LiteralPath $LogPath -Value $line -Encoding UTF8
}

# The watcher runs while the stop file exists; it creates the file when it is missing.
if ($StopFile -and !(Test-Path -LiteralPath $StopFile)) { New-Item -ItemType File -Path $StopFile | Out-Null }
Write-WatchLog 'watcher started'
while ($true) {
    if ($StopFile -and !(Test-Path -LiteralPath $StopFile)) { Write-WatchLog 'stop file removed'; break }
    $hwpIds = @(Get-Process -Name Hwp -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
    if ($hwpIds.Count) {
        $windows = $root.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition)
        foreach ($window in $windows) {
            try {
                if ($hwpIds -notcontains $window.Current.ProcessId) { continue }
                # Dialogs may be top-level or children of the main Hangul frame.
                $dialogs = @($window) + @($window.FindAll([Windows.Automation.TreeScope]::Children,
                    [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,
                                                                [Windows.Automation.ControlType]::Window)))
                foreach ($dialog in $dialogs) {
                    $buttons = $dialog.FindAll([Windows.Automation.TreeScope]::Descendants,
                        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,
                                                                    [Windows.Automation.ControlType]::Button))
                    $names = @($buttons | ForEach-Object { $_.Current.Name })
                    $target = $null
                    # Hangul 2024 names the buttons like '접근 허용 : ALT+Y' and '모두 허용 : ALT+N'.
                    # Approve only when the dialog names a file under the allowed folder.
                    $dialogText = [string]$dialog.Current.Name
                    if ($dialogText.IndexOf($AllowedFolder, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                        foreach ($wanted in $allowPrefixes) {
                            $target = $buttons | Where-Object { ([string]$_.Current.Name).StartsWith($wanted) } | Select-Object -First 1
                            if ($target) { break }
                        }
                    }
                    if (!$target) {
                        # Record small unknown dialogs once so their button names can be added above.
                        if ($dialog -ne $window -and $names.Count -gt 0 -and $names.Count -le 8) {
                            $key = 'unknown|{0}|{1}' -f $dialog.Current.Name, ($names -join ',')
                            if (!$seen.ContainsKey($key)) {
                                $seen[$key] = $true
                                Write-WatchLog ("unhandled dialog '{0}' buttons [{1}]" -f $dialog.Current.Name, ($names -join ', '))
                            }
                        }
                        continue
                    }
                    $key = '{0}|{1}' -f $dialog.Current.Name, ($names -join ',')
                    if (!$seen.ContainsKey($key)) {
                        $seen[$key] = $true
                        Write-WatchLog ("dialog '{0}' buttons [{1}]" -f $dialog.Current.Name, ($names -join ', '))
                    }
                    # The buttons are windowless (DialogButtonImpl) and ignore InvokePattern, so the
                    # button's Alt accelerator is posted to the dialog window instead.
                    $handle = [IntPtr]$dialog.Current.NativeWindowHandle
                    if ($handle -eq [IntPtr]::Zero) { continue }
                    $last = $pressedAt[[string]$handle]
                    if ($last -and ((Get-Date) - $last).TotalMilliseconds -lt 2000) { continue }
                    $buttonName = [string]$target.Current.Name
                    if ($buttonName -notmatch 'ALT\+([A-Z])') { continue }
                    $virtualKey = [IntPtr][int][char]$Matches[1]
                    [void][HancomWatch.Native]::PostMessage($handle, 0x0104, $virtualKey, [IntPtr]0x20310001)
                    [void][HancomWatch.Native]::PostMessage($handle, 0x0105, $virtualKey, [IntPtr]([int](-533659647)))
                    $pressedAt[[string]$handle] = Get-Date
                    Write-WatchLog ("pressed '{0}' for {1}" -f $buttonName, (($dialogText -split "`r?`n") | Where-Object { $_ -match '^[A-Za-z]:\\' } | Select-Object -First 1))
                }
            } catch { }
        }
    }
    Start-Sleep -Milliseconds $PollMilliseconds
}
