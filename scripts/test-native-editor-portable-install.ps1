#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string]$ExpectedManifestSha256,
    [Parameter(Mandatory)][string]$HwpFixture,
    [Parameter(Mandatory)][string]$HwpxFixture,
    [Parameter(Mandatory)][string]$ScratchDirectory,
    [switch]$GuiSmoke,
    [string]$DisposableProfileRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'Portable installation regression requires Windows.' }

function Get-LocalExistingItem([string]$Path, [switch]$Directory) {
    $full = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($Path, (Get-Location).ProviderPath))
    if ($full -notmatch '\A[A-Z]:\\' -or $full.Substring(2).Contains(':') -or
        [IO.DriveInfo]::new($full.Substring(0, 3)).DriveType -eq [IO.DriveType]::Network) {
        throw 'Test inputs must be local Windows paths.'
    }
    $current = [IO.Path]::GetPathRoot($full)
    $item = Get-Item -LiteralPath $current -Force
    foreach ($part in $full.Substring($current.Length).Split('\', [StringSplitOptions]::RemoveEmptyEntries)) {
        $current = Join-Path $current $part
        $item = Get-Item -LiteralPath $current -Force
        if ($item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            throw 'Test inputs must have no reparse points.'
        }
    }
    if ($item.PSIsContainer -ne [bool]$Directory) { throw "Wrong test input type: $full" }
    return $item
}

function Assert-Failure([scriptblock]$Action, [string]$Message) {
    try { $null = & $Action } catch {
        if ($_.Exception.Message -like "*$Message*") { return }
        throw
    }
    throw "Expected a failure containing: $Message"
}

function Copy-Package([string]$Source, [string]$Destination) {
    $new = New-Item -Path $Destination -ItemType Directory
    foreach ($member in Get-ChildItem -LiteralPath $Source -File -Force) {
        [IO.File]::Copy($member.FullName, (Join-Path $new.FullName $member.Name))
    }
}

function Start-TestProcess([string]$Executable, [string[]]$Arguments, [string]$Directory, [switch]$Capture) {
    $start = [Diagnostics.ProcessStartInfo]::new($Executable)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $Directory
    $start.Environment['PATH'] = "$(Join-Path $env:SystemRoot 'System32');$env:SystemRoot"
    $start.RedirectStandardOutput = $Capture.IsPresent
    $start.RedirectStandardError = $Capture.IsPresent
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    return [Diagnostics.Process]::Start($start)
}

function Stop-TestProcess([Diagnostics.Process]$Process) {
    # Stop the exact process created for this regression, including its own children.
    if (!$Process.HasExited) {
        try { $Process.Kill($true) } catch [InvalidOperationException] { if (!$Process.HasExited) { throw } }
        if (!$Process.WaitForExit(5000)) { throw 'The test-owned child did not exit after termination.' }
    }
}

function Assert-InstalledCli($Install, [string[]]$Documents, [string]$Directory) {
    if (!$Install.CommandLineExecutable) { throw 'The test requires a package with the CLI.' }
    foreach ($document in $Documents) {
        $cli = Start-TestProcess $Install.CommandLineExecutable @('inspect', $document) $Directory -Capture
        try {
            $output = $cli.StandardOutput.ReadToEndAsync()
            $diagnostics = $cli.StandardError.ReadToEndAsync()
            if (!$cli.WaitForExit(20000)) { throw 'The packaged CLI did not respond in 20 seconds.' }
            if ($cli.ExitCode -ne 0) { throw "Packaged CLI failed ($($cli.ExitCode)): $($diagnostics.GetAwaiter().GetResult())" }
            $result = $output.GetAwaiter().GetResult() | ConvertFrom-Json
            $format = [IO.Path]::GetExtension($document).TrimStart('.').ToLowerInvariant()
            if ($result.format -cne $format -or $result.page_count -lt 1) { throw "Unexpected installed CLI response for $format." }
            Write-Host "Installed $($Install.Version) CLI inspected $format ($($result.page_count) pages)."
        } finally { Stop-TestProcess $cli; $cli.Dispose() }
    }
}

function Assert-InstalledGui($Install, [string]$Document, [string]$Directory) {
    $gui = Start-TestProcess $Install.EditorExecutable @($Document) $Directory
    try {
        $title = "$(Split-Path -Leaf $Document) — Jueony"
        $deadline = [DateTime]::UtcNow.AddSeconds(20)
        do {
            if ($gui.HasExited) { throw "Installed GUI exited early: $($gui.ExitCode)" }
            $gui.Refresh()
            if (($gui.MainWindowHandle -ne [IntPtr]::Zero) -and $gui.MainWindowTitle -ceq $title) {
                if (!$gui.CloseMainWindow() -or !$gui.WaitForExit(5000) -or $gui.ExitCode -ne 0) {
                    throw 'Installed editor did not close its synthetic document normally.'
                }
                return
            }
            Start-Sleep -Milliseconds 50
        } while ([DateTime]::UtcNow -lt $deadline)
        $gui.Refresh()
        throw ('Installed GUI did not show the synthetic document title in 20 seconds. Executable: "{0}" Document: "{1}" Handle: {2} Expected: "{3}" Observed: "{4}"' -f
            $Install.EditorExecutable, $Document, $gui.MainWindowHandle, $title, $gui.MainWindowTitle)
    } finally { Stop-TestProcess $gui; $gui.Dispose() }
}

function Get-EffectiveLocalAppData {
    if (!('JueonyPortableQa.KnownFolder' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace JueonyPortableQa {
    public static class KnownFolder {
        [DllImport("shell32.dll", ExactSpelling = true)]
        private static extern int SHGetKnownFolderPath(ref Guid id, uint flags, IntPtr token, out IntPtr result);

        public static string LocalAppData() {
            var id = new Guid("F1B32785-6FBA-4FCF-9D55-7B8E7F157091");
            IntPtr result = IntPtr.Zero;
            try {
                Marshal.ThrowExceptionForHR(SHGetKnownFolderPath(ref id, 0, IntPtr.Zero, out result));
                return Marshal.PtrToStringUni(result);
            } finally { Marshal.FreeCoTaskMem(result); }
        }
    }
}
'@
    }
    return [JueonyPortableQa.KnownFolder]::LocalAppData()
}

function Test-ReparseRejection([string]$Target, [string]$Alias, [scriptblock]$Probe) {
    try { $null = New-Item -Path $Alias -ItemType Junction -Target $Target } catch {
        $exception = $_.Exception
        if ($exception -is [UnauthorizedAccessException] -or
            ($exception -is [ComponentModel.Win32Exception] -and $exception.NativeErrorCode -in @(5, 1314))) {
            Write-Host 'Windows junction creation is unavailable in this test environment.'
            return 'NOT_RUN'
        }
        throw
    }
    & $Probe
    if (!(Get-Item -LiteralPath $Alias -Force).Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
        throw 'The reparse fixture was replaced.'
    }
    return 'PASS'
}

$installer = Join-Path $PSScriptRoot 'Install-NativeEditorPortable.ps1'
$verify = Join-Path $PSScriptRoot 'Package-NativeEditor.ps1'
$package = & $verify -VerifyDirectory $PackageDirectory -ExpectedManifestSha256 $ExpectedManifestSha256
$scratch = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($ScratchDirectory, (Get-Location).ProviderPath))
if ($scratch -notmatch '\A[A-Z]:\\' -or $scratch.Substring(2).Contains(':')) { throw 'Choose a new local test folder.' }
$parent = [IO.Path]::GetDirectoryName($scratch)
if (!$parent) { throw 'Choose a new local test folder.' }
$null = Get-LocalExistingItem $parent -Directory
if ((Test-Path -LiteralPath $scratch) -or $scratch.StartsWith($package.Directory + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose a new test folder outside the verified input package.'
}
if ($GuiSmoke) {
    if (!$DisposableProfileRoot) { throw 'GUI smoke requires an explicit disposable profile root.' }
    $profile = Get-LocalExistingItem $DisposableProfileRoot -Directory
    $knownProfile = Get-EffectiveLocalAppData
    $prefix = $profile.FullName + '\'
    if (!$knownProfile -or
        (!$knownProfile.Equals($profile.FullName, [StringComparison]::OrdinalIgnoreCase) -and
         !$knownProfile.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase))) {
        throw 'GUI smoke requires the Windows Known Folder inside the explicit disposable profile.'
    }
    $null = Get-LocalExistingItem $knownProfile -Directory
    if (Test-Path -LiteralPath (Join-Path $knownProfile 'Jueony')) {
        throw 'GUI smoke requires an empty Jueony profile.'
    }
}
$inputs = @(Get-LocalExistingItem $HwpFixture; Get-LocalExistingItem $HwpxFixture)
if ($inputs[0].Extension -ine '.hwp' -or $inputs[1].Extension -ine '.hwpx') { throw 'Provide synthetic HWP and HWPX fixtures.' }
New-Item -Path $scratch -ItemType Directory | Out-Null
$root = Join-Path $scratch '설치 폴더'
$documentsDirectory = Join-Path $scratch '합성 문서'
New-Item -Path $root, $documentsDirectory -ItemType Directory | Out-Null
$neighbor = Join-Path $root '기존 사용자 데이터.txt'
'Existing adjacent data.' | Set-Content -LiteralPath $neighbor
$neighborHash = (Get-FileHash -LiteralPath $neighbor -Algorithm SHA256).Hash
$docs = @(
    foreach ($fixture in $inputs) {
        $copy = Join-Path $documentsDirectory ('테스트 문서' + $fixture.Extension.ToLowerInvariant())
        [IO.File]::Copy($fixture.FullName, $copy)
        $copy
    }
)
$originalDocuments = Get-FileHash -LiteralPath $docs -Algorithm SHA256
$older = & $installer -PackageDirectory $package.Directory -ExpectedManifestSha256 $ExpectedManifestSha256 -InstallRoot $root
$null = & $verify -VerifyDirectory $older.Directory -ExpectedManifestSha256 $older.ManifestSha256
Assert-InstalledCli $older $docs $scratch
Assert-Failure { & $installer -PackageDirectory $package.Directory -ExpectedManifestSha256 $ExpectedManifestSha256 -InstallRoot $root } 'destination already exists'
Assert-Failure { & $installer -PackageDirectory $package.Directory -ExpectedManifestSha256 ('0' * 64) -InstallRoot $root } 'differs from the expected digest'

# Keep the real executables and provenance. Change only the test version label in a local copy.
$upgrade = Join-Path $scratch '새 버전 입력'
Copy-Package $package.Directory $upgrade
$upgradeManifest = Join-Path $upgrade 'package.json'
$manifest = Get-Content -LiteralPath $upgradeManifest -Raw | ConvertFrom-Json -AsHashtable
$upgradeVersion = ($package.Version.Split('-')[0]) + '-install.qa.2026'
if ($upgradeVersion -ceq $package.Version) { $upgradeVersion += '.2' }
$manifest['appVersion'] = $upgradeVersion
$manifest | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $upgradeManifest -Encoding utf8NoBOM
$upgradeSha = (Get-FileHash -LiteralPath $upgradeManifest -Algorithm SHA256).Hash.ToLowerInvariant()
$null = & $verify -VerifyDirectory $upgrade -ExpectedManifestSha256 $upgradeSha
$newVersion = Join-Path $root ('Jueony-{0}-win-x64' -f $upgradeVersion)
'Existing path with the new version name.' | Set-Content -LiteralPath $newVersion
$collisionHash = (Get-FileHash -LiteralPath $newVersion -Algorithm SHA256).Hash
Assert-Failure { & $installer -PackageDirectory $upgrade -ExpectedManifestSha256 $upgradeSha -InstallRoot $root } 'destination already exists'
if ((Get-FileHash -LiteralPath $newVersion -Algorithm SHA256).Hash -cne $collisionHash) { throw 'Existing file destination changed.' }
[IO.File]::Delete($newVersion)

$tampered = Join-Path $scratch '변조 입력'
Copy-Package $upgrade $tampered
'Tampered in test scratch.' | Set-Content -LiteralPath (Join-Path $tampered 'THIRD_PARTY_NOTICES.md')
Assert-Failure { & $installer -PackageDirectory $tampered -ExpectedManifestSha256 $upgradeSha -InstallRoot $root } 'file differs from the manifest'
if (Test-Path -LiteralPath $newVersion) { throw 'A tampered package published a version folder.' }

$publisher = @(Select-String -LiteralPath $installer -Pattern '^\s*\[IO\.Directory\]::Move\(')
if ($publisher.Count -ne 1) { throw 'The test could not identify the atomic installation publication line.' }
$pauseScript = Join-Path $scratch 'pause-before-publish.ps1'
@'
param($Installer, [int]$PublishLine, $Package, $Digest, $Root, $Signal)
$ErrorActionPreference = 'Stop'
$env:JUEONY_INSTALL_TEST_SIGNAL = $Signal
$null = Set-PSBreakpoint -Script $Installer -Line $PublishLine -Action {
    [IO.File]::WriteAllText($env:JUEONY_INSTALL_TEST_SIGNAL, 'Verified staging before atomic publish.')
    Start-Sleep -Seconds 30
}
& $Installer -PackageDirectory $Package -ExpectedManifestSha256 $Digest -InstallRoot $Root
'@ | Set-Content -LiteralPath $pauseScript -Encoding utf8NoBOM
$signal = Join-Path $scratch 'publication-paused'
$pwsh = (Get-Process -Id $PID).Path
$process = Start-TestProcess $pwsh @('-NoProfile', '-NonInteractive', '-File', $pauseScript, $installer,
    [string]$publisher[0].LineNumber, $upgrade, $upgradeSha, $root, $signal) $scratch
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(25)
    while (!(Test-Path -LiteralPath $signal)) {
        if ($process.HasExited) { throw "Update child exited before its verified stage: $($process.ExitCode)" }
        if ([DateTime]::UtcNow -ge $deadline) { throw 'The update did not reach its publication pause in 25 seconds.' }
        Start-Sleep -Milliseconds 25
    }
    Stop-TestProcess $process
} finally { Stop-TestProcess $process; $process.Dispose() }

$staged = @(Get-ChildItem -LiteralPath $root -Directory -Force -Filter '.jueony-install-*')
if ($staged.Count -ne 1 -or (Test-Path -LiteralPath $newVersion)) {
    throw 'Interrupted update changed the published versions.'
}
$null = & $verify -VerifyDirectory $staged[0].FullName -ExpectedManifestSha256 $upgradeSha
$null = & $verify -VerifyDirectory $older.Directory -ExpectedManifestSha256 $older.ManifestSha256
Assert-InstalledCli $older $docs $scratch

$newer = & $installer -PackageDirectory $upgrade -ExpectedManifestSha256 $upgradeSha -InstallRoot $root
$null = & $verify -VerifyDirectory $newer.Directory -ExpectedManifestSha256 $upgradeSha
$null = & $verify -VerifyDirectory $older.Directory -ExpectedManifestSha256 $older.ManifestSha256
Assert-InstalledCli $newer $docs $scratch
$guiStatus = 'NOT_RUN'
if ($GuiSmoke) {
    foreach ($document in $docs) { Assert-InstalledGui $older $document $scratch; Assert-InstalledGui $newer $document $scratch }
    $guiStatus = 'PASS'
}
if (Compare-Object $originalDocuments (Get-FileHash -LiteralPath $docs -Algorithm SHA256) -Property Path,Hash) {
    throw 'A synthetic input document was changed.'
}
if ((Get-FileHash -LiteralPath $neighbor -Algorithm SHA256).Hash -cne $neighborHash) { throw 'An adjacent user file changed.' }
$null = & $verify -VerifyDirectory $package.Directory -ExpectedManifestSha256 $ExpectedManifestSha256
$inputJunction = Join-Path $scratch 'input-junction'
$outputJunction = Join-Path $scratch 'output-junction'
$reparseInput = Test-ReparseRejection $upgrade $inputJunction {
    Assert-Failure { & $installer -PackageDirectory $inputJunction -ExpectedManifestSha256 $upgradeSha -InstallRoot $root } 'Reparse points'
}
$reparseOutput = Test-ReparseRejection $root $outputJunction {
    Assert-Failure { & $installer -PackageDirectory $upgrade -ExpectedManifestSha256 $upgradeSha -InstallRoot $outputJunction } 'no reparse points'
}
[pscustomobject]@{
    Result = 'PASS'
    Scratch = $scratch
    PreviousVersion = $older.Directory
    InstalledVersion = $newer.Directory
    InterruptedStage = $staged[0].FullName
    GuiSmoke = $guiStatus
    ReparseInput = $reparseInput
    ReparseOutput = $reparseOutput
}
