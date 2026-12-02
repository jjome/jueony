#requires -Version 7.0
# N045: on the institution PC, installs the audited kit and runs the installed CLI and editor
# while recording the network state and every TCP peer of the product processes.
# The run uses the current Windows profile. Use a clean test account for release evidence.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$KitDirectory,
    [Parameter(Mandatory)][string]$Declaration,
    [Parameter(Mandatory)][ValidatePattern('\A[0-9A-Fa-f]{64}\z')][string]$ExpectedDeclarationSha256,
    [Parameter(Mandatory)][string]$InstallRoot,
    [Parameter(Mandatory)][string]$HwpFile,
    [Parameter(Mandatory)][string]$HwpxFile,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string[]]$AcknowledgedEndpointId = @(),
    [switch]$RequireNoNetwork,
    [switch]$SkipGui,
    [ValidateRange(3, 120)][int]$GuiObservationSeconds = 10,
    [ValidateRange(10, 600)][int]$TimeoutSeconds = 60
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'The native offline run check requires Windows.' }

function Get-Sha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-NetworkState {
    $up = foreach ($adapter in [Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()) {
        if ($adapter.OperationalStatus -ne [Net.NetworkInformation.OperationalStatus]::Up -or
            $adapter.NetworkInterfaceType -eq [Net.NetworkInformation.NetworkInterfaceType]::Loopback) { continue }
        $properties = $adapter.GetIPProperties()
        [ordered]@{
            name = $adapter.Name
            type = $adapter.NetworkInterfaceType.ToString()
            hasGateway = [bool]@($properties.GatewayAddresses | Where-Object { $_.Address.ToString() -notin '0.0.0.0', '::' }).Count
            addressCount = @($properties.UnicastAddresses).Count
        }
    }
    return [ordered]@{
        observedUtc = [DateTime]::UtcNow.ToString('o')
        networkAvailable = [Net.NetworkInformation.NetworkInterface]::GetIsNetworkAvailable()
        nonLoopbackInterfacesUp = @($up)
    }
}

function Get-RunNetworkAssessment($Samples, [bool]$Required) {
    if (!$Samples.Count) { throw 'No network observation was recorded.' }
    $firstOnline = $Samples | Where-Object { $_.networkAvailable -or $_.nonLoopbackInterfacesUp.Count } | Select-Object -First 1
    $offline = $null -eq $firstOnline
    [ordered]@{
        required = $Required
        passed = !$Required -or $offline
        assurance = if ($offline) { 'no-network-interface-up' } else { 'network-presence-observed' }
        samples = $Samples.Count
        firstNetworkPresentUtc = if (!$offline) { $firstOnline.observedUtc } else { $null }
    }
}

function Start-KitProcess([string]$Executable, [string[]]$Arguments, [string]$Directory, [hashtable]$Environment, [switch]$Capture) {
    $start = [Diagnostics.ProcessStartInfo]::new($Executable)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $Capture.IsPresent
    $start.WorkingDirectory = $Directory
    $start.Environment['PATH'] = "$(Join-Path $env:SystemRoot 'System32');$env:SystemRoot"
    foreach ($name in 'JUEONY_INSTITUTION_POLICY', 'JUEONY_INSTITUTION_POLICY_SHA256') {
        $null = $start.Environment.Remove($name)
    }
    if ($Environment) { foreach ($name in $Environment.Keys) { $start.Environment[$name] = $Environment[$name] } }
    $start.RedirectStandardOutput = $Capture.IsPresent
    $start.RedirectStandardError = $Capture.IsPresent
    if ($Capture) {
        $start.StandardOutputEncoding = [Text.Encoding]::UTF8
        $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    }
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    return [Diagnostics.Process]::Start($start)
}

function Invoke-KitTool([string]$Executable, [string[]]$Arguments, [string]$Directory) {
    $networkSamples.Add((Get-NetworkState))
    $child = Start-KitProcess $Executable $Arguments $Directory $null -Capture
    try {
        $stdout = $child.StandardOutput.ReadToEndAsync()
        $stderr = $child.StandardError.ReadToEndAsync()
        $timedOut = !$child.WaitForExit($TimeoutSeconds * 1000)
        if ($timedOut) { $child.Kill($true); $child.WaitForExit() }
        return [ordered]@{
            exitCode = $child.ExitCode
            timedOut = $timedOut
            stdout = $stdout.GetAwaiter().GetResult()
            stderr = $stderr.GetAwaiter().GetResult()
        }
    } finally {
        $child.Dispose()
        $networkSamples.Add((Get-NetworkState))
    }
}

function Get-ProcessTreeIds([int]$RootId) {
    $ids = [Collections.Generic.List[int]]::new()
    $ids.Add($RootId)
    $all = @(Get-CimInstance -ClassName Win32_Process -Property ProcessId, ParentProcessId -ErrorAction Stop)
    if (!($all | Where-Object { $_.ProcessId -eq $RootId })) { throw 'Editor process missing from the process snapshot.' }
    for ($index = 0; $index -lt $ids.Count; $index++) {
        foreach ($entry in $all) {
            if ($entry.ParentProcessId -eq $ids[$index] -and !$ids.Contains([int]$entry.ProcessId)) {
                $ids.Add([int]$entry.ProcessId)
            }
        }
    }
    return $ids
}

function Get-EditorPeerSample([int]$RootId) {
    $errors = @()
    try { $ids = @(Get-ProcessTreeIds $RootId) } catch {
        $errors += "process-tree/$($_.FullyQualifiedErrorId)"
        $ids = @($RootId)
    }
    $peers = [Collections.Generic.List[string]]::new()
    try {
        # The scoped CIM enumeration returns zero rows for zero connections. The Get-NetTCPConnection
        # wrapper reports a filtered no-match as an error; namespace, provider and access errors must stay errors.
        $filter = ($ids | ForEach-Object { "OwningProcess = $_" }) -join ' OR '
        $connections = @(Get-CimInstance -Namespace root/StandardCimv2 -ClassName MSFT_NetTCPConnection -Filter $filter `
            -Property State, RemoteAddress, RemotePort -ErrorAction Stop)
        foreach ($connection in $connections) {
            if ($connection.State -in 2, 100) { continue } # Listen, Bound
            $address = [Net.IPAddress]::Parse($connection.RemoteAddress)
            if ($address.IsIPv4MappedToIPv6) { $address = $address.MapToIPv4() }
            if ([Net.IPAddress]::IsLoopback($address) -or $address.Equals([Net.IPAddress]::Any) -or
                    $address.Equals([Net.IPAddress]::IPv6Any)) { continue }
            $peers.Add(([Net.IPEndPoint]::new($address, $connection.RemotePort)).ToString())
        }
    } catch { $errors += "tcp-table/$($_.FullyQualifiedErrorId)" }
    [ordered]@{ remotePeers = $peers.ToArray(); errors = $errors }
}

function Get-EditorPeerAssessment($Samples, [bool]$Required) {
    $remote = @($Samples | ForEach-Object { $_.remotePeers } | Sort-Object -Unique)
    $errors = @($Samples | ForEach-Object { $_.errors } | Sort-Object -Unique)
    if (!$Samples.Count) { $errors += 'no-samples' }
    $status = if ($remote.Count -or ($Required -and $errors.Count)) { 'FAIL' }
        elseif ($errors.Count) { 'UNVERIFIED' } else { 'PASS' }
    [ordered]@{ status = $status; samples = $Samples.Count; errors = $errors; remotePeers = $remote }
}

function Get-OfflineRunStatus($Checks) {
    if ($Checks | Where-Object { $_.status -ceq 'FAIL' }) { return 'OFFLINE_RUN_FAIL' }
    if (!$Checks.Count -or ($Checks | Where-Object { $_.status -cne 'PASS' })) { return 'OFFLINE_RUN_PARTIAL' }
    return 'OFFLINE_RUN_PASS'
}

$checks = [Collections.Generic.List[Collections.IDictionary]]::new()
$failures = [Collections.Generic.List[string]]::new()
function Add-Check([string]$Name, [bool]$Passed, $Detail) {
    $checks.Add([ordered]@{ name = $Name; status = if ($Passed) { 'PASS' } else { 'FAIL' }; detail = $Detail })
    if (!$Passed) { $failures.Add($Name) }
}

$output = [IO.Path]::GetFullPath($OutputDirectory, (Get-Location).ProviderPath)
if (Test-Path -LiteralPath $output) { throw 'Choose a new output directory.' }
$sources = foreach ($path in $HwpFile, $HwpxFile) {
    $item = Get-Item -LiteralPath $path -Force
    if ($item.PSIsContainer) { throw "Expected a document file: $path" }
    [ordered]@{ path = $item.FullName; name = $item.Name; sha256 = Get-Sha256 $item.FullName }
}
if ([IO.Path]::GetExtension($sources[0].name) -ine '.hwp' -or [IO.Path]::GetExtension($sources[1].name) -ine '.hwpx') {
    throw 'Supply one .hwp file and one .hwpx file.'
}
$networkSamples = [Collections.Generic.List[Collections.IDictionary]]::new()
$networkBefore = Get-NetworkState
$networkSamples.Add($networkBefore)
if ($RequireNoNetwork -and ($networkBefore.networkAvailable -or $networkBefore.nonLoopbackInterfacesUp.Count)) {
    throw 'A network interface is up. Disconnect every adapter or omit -RequireNoNetwork.'
}

# Static audits run before anything is installed or started.
$endpointAudit = & (Join-Path $PSScriptRoot 'Test-NativeEditorOfflineEndpoints.ps1') -KitDirectory $KitDirectory `
    -Declaration $Declaration -ExpectedDeclarationSha256 $ExpectedDeclarationSha256 `
    -AcknowledgedEndpointId $AcknowledgedEndpointId
$kit = (Get-Item -LiteralPath ([IO.Path]::GetFullPath($KitDirectory, (Get-Location).ProviderPath)) -Force).FullName
$packageDirectory = Join-Path $kit 'package'
$manifest = Get-Content -LiteralPath (Join-Path $packageDirectory 'package.json') -Raw | ConvertFrom-Json -AsHashtable -Depth 12
$engine = $manifest['engine']
$engineIdentity = "$($engine['commit'])`n$($engine['sourceId'])`n$($engine['patchCount'])`n$($engine['sourceManifestSha256'])"
$engineFingerprintId = [Convert]::ToHexString(
    [Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($engineIdentity))).ToLowerInvariant()
$installer = Join-Path $kit 'Install-NativeEditorPortable.ps1'
$preflight = & $installer -PackageDirectory $packageDirectory -ExpectedManifestSha256 $endpointAudit.PackageManifestSha256 `
    -InstallRoot $InstallRoot -CheckOnly -ReuseVerifiedInstall
$install = & $installer -PackageDirectory $packageDirectory -ExpectedManifestSha256 $endpointAudit.PackageManifestSha256 `
    -InstallRoot $InstallRoot -ReuseVerifiedInstall

$out = (New-Item -ItemType Directory -Path $output).FullName
$work = (New-Item -ItemType Directory -Path (Join-Path $out 'work')).FullName
$profileRoot = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Jueony'
$profileExistedBefore = Test-Path -LiteralPath $profileRoot
$documents = foreach ($source in $sources) {
    $copy = Join-Path $work $source.name
    [IO.File]::Copy($source.path, $copy)
    [ordered]@{ path = $copy; name = $source.name; sha256 = Get-Sha256 $copy; format = [IO.Path]::GetExtension($copy).TrimStart('.').ToLowerInvariant() }
}

$policyEnvironment = $null
if ($endpointAudit.Policy.present) {
    $policyPath = Join-Path $kit 'institution/policy.json'
    $policyEnvironment = @{
        JUEONY_INSTITUTION_POLICY = $policyPath
        JUEONY_INSTITUTION_POLICY_SHA256 = $endpointAudit.Policy.sha256
    }
}

try {
    if ($install.CommandLineExecutable) {
        $help = Invoke-KitTool $install.CommandLineExecutable @('--help') $work
        Add-Check 'cli-help' (!$help.timedOut -and $help.exitCode -eq 0) @{ exitCode = $help.exitCode }
        foreach ($document in $documents) {
            $other = if ($document.format -ceq 'hwp') { 'hwpx' } else { 'hwp' }
            $inspect = Invoke-KitTool $install.CommandLineExecutable @('inspect', $document.path) $work
            $facts = if ($inspect.exitCode -eq 0) { $inspect.stdout | ConvertFrom-Json } else { $null }
            Add-Check "cli-inspect-$($document.format)" ($facts -and $facts.format -ceq $document.format -and $facts.page_count -ge 1) @{
                exitCode = $inspect.exitCode; pageCount = if ($facts) { $facts.page_count } else { $null }
            }
            $converted = Join-Path $work "converted-from-$($document.format).$other"
            $convert = Invoke-KitTool $install.CommandLineExecutable @('convert', $document.path, $converted) $work
            $reopened = if ($convert.exitCode -eq 0) { Invoke-KitTool $install.CommandLineExecutable @('inspect', $converted) $work } else { $null }
            $reopenedFacts = if ($reopened -and $reopened.exitCode -eq 0) { $reopened.stdout | ConvertFrom-Json } else { $null }
            Add-Check "cli-convert-$($document.format)-to-$other" ($reopenedFacts -and $reopenedFacts.format -ceq $other -and
                $facts -and $reopenedFacts.page_count -eq $facts.page_count) @{
                exitCode = $convert.exitCode
                sha256 = if (Test-Path -LiteralPath $converted) { Get-Sha256 $converted } else { $null }
                stderr = $convert.stderr.Trim()
            }
            $pdf = Join-Path $work "page-1-$($document.format).pdf"
            $export = Invoke-KitTool $install.CommandLineExecutable @('export-pdf', $document.path, $pdf, '1') $work
            $signature = if (Test-Path -LiteralPath $pdf) {
                [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($pdf), 0, 5)
            } else { '' }
            Add-Check "cli-export-pdf-$($document.format)" ($export.exitCode -eq 0 -and $signature -ceq '%PDF-') @{
                exitCode = $export.exitCode
                sha256 = if (Test-Path -LiteralPath $pdf) { Get-Sha256 $pdf } else { $null }
                # A missing local fallback font is recorded for the font review, as in Verify-NativeRelease.ps1.
                fontFallbackWarning = $export.stderr -match '(?m)^WARN: fallback monospace font .+ not found\.'
            }
        }
    } else {
        $checks.Add([ordered]@{ name = 'cli'; status = 'NOT_RUN'; detail = 'The package has no document CLI.' })
    }

    if ($endpointAudit.Policy.present -and $install.WorkspaceCommandLineExecutable) {
        $inspectPolicy = Invoke-KitTool $install.WorkspaceCommandLineExecutable @('inspect-institution-policy', $policyPath) $work
        $summary = if ($inspectPolicy.exitCode -eq 0) { $inspectPolicy.stdout | ConvertFrom-Json } else { $null }
        $destinations = @($endpointAudit.Policy.rules | ForEach-Object { $_.destination } | Sort-Object -Unique).Count
        Add-Check 'product-policy-decoder' ($summary -and $summary.sha256 -ceq $endpointAudit.Policy.sha256 -and
            $summary.deniesAll -eq $endpointAudit.Policy.deniesAll -and $summary.destinationCount -eq $destinations) @{
            exitCode = $inspectPolicy.exitCode; stderr = $inspectPolicy.stderr.Trim()
        }
    } else {
        $checks.Add([ordered]@{
            name = 'product-policy-decoder'; status = 'NOT_RUN'
            detail = 'Needs a managed policy and a package with jueony-workspace.exe.'
        })
    }

    if ($SkipGui) {
        $checks.Add([ordered]@{ name = 'gui'; status = 'NOT_RUN'; detail = 'Skipped by -SkipGui.' })
    } else {
        foreach ($document in $documents) {
            $title = "$($document.name) $([char]0x2014) Jueony"
            $editor = Start-KitProcess $install.EditorExecutable @($document.path) $work $policyEnvironment
            $peerSamples = [Collections.Generic.List[Collections.IDictionary]]::new()
            $shown = $false
            $closed = $false
            $exitCode = $null
            try {
                $deadline = [DateTime]::UtcNow.AddSeconds(20)
                while ([DateTime]::UtcNow -lt $deadline -and !$editor.HasExited) {
                    $editor.Refresh()
                    $networkSamples.Add((Get-NetworkState))
                    $peerSamples.Add((Get-EditorPeerSample $editor.Id))
                    if ($editor.MainWindowHandle -ne [IntPtr]::Zero -and $editor.MainWindowTitle -ceq $title) { $shown = $true; break }
                    Start-Sleep -Milliseconds 100
                }
                if ($shown) {
                    $until = [DateTime]::UtcNow.AddSeconds($GuiObservationSeconds)
                    while ([DateTime]::UtcNow -lt $until -and !$editor.HasExited) {
                        $networkSamples.Add((Get-NetworkState))
                        $peerSamples.Add((Get-EditorPeerSample $editor.Id))
                        Start-Sleep -Milliseconds 250
                    }
                    $closed = !$editor.HasExited -and $editor.CloseMainWindow() -and $editor.WaitForExit(10000)
                }
                if ($editor.HasExited) { $exitCode = $editor.ExitCode }
            } finally {
                if (!$editor.HasExited) {
                    try { $editor.Kill($true) } catch [InvalidOperationException] { }
                    $null = $editor.WaitForExit(5000)
                }
                $editor.Dispose()
            }
            Add-Check "gui-open-close-$($document.format)" ($shown -and $closed -and $exitCode -eq 0) @{
                windowShown = $shown; closedNormally = $closed; exitCode = $exitCode
            }
            $name = "gui-no-remote-peer-$($document.format)"
            $assessment = Get-EditorPeerAssessment $peerSamples $RequireNoNetwork.IsPresent
            $checks.Add([ordered]@{ name = $name; status = $assessment.status; detail = $assessment })
            if ($assessment.status -eq 'FAIL') { $failures.Add($name) }
        }
    }
} catch {
    # Keep the report: an unexpected error is a recorded failure, not a lost run.
    Add-Check 'unexpected-error' $false @{ message = $_.Exception.Message }
} finally {
    foreach ($source in $sources) {
        Add-Check "source-preserved-$($source.name)" ((Get-Sha256 $source.path) -ceq $source.sha256) $null
    }
    foreach ($document in $documents) {
        Add-Check "work-copy-preserved-$($document.name)" ((Get-Sha256 $document.path) -ceq $document.sha256) $null
    }
}

$preserved = $false
$preservedError = $null
try {
    $kitAfter = & (Join-Path $PSScriptRoot 'Test-NativeEditorInstitutionKit.ps1') -KitDirectory $kit `
        -Declaration $Declaration -ExpectedDeclarationSha256 $ExpectedDeclarationSha256
    $installedAfter = & (Join-Path $kit 'Package-NativeEditor.ps1') -VerifyDirectory $install.Directory `
        -ExpectedManifestSha256 $endpointAudit.PackageManifestSha256
    $preserved = $kitAfter.Status -ceq 'OfflineAssetsVerified' -and
        $installedAfter.ManifestSha256 -ceq $endpointAudit.PackageManifestSha256
} catch { $preservedError = $_.Exception.Message }
Add-Check 'kit-and-install-preserved' $preserved @{ error = $preservedError }
$networkAfter = Get-NetworkState
$networkSamples.Add($networkAfter)
$networkAssessment = Get-RunNetworkAssessment $networkSamples $RequireNoNetwork.IsPresent
if ($RequireNoNetwork) {
    Add-Check 'required-offline-network' $networkAssessment.passed $networkAssessment
}

$report = [ordered]@{
    schema = 1
    kind = 'n045-offline-run'
    createdUtc = [DateTime]::UtcNow.ToString('o')
    status = Get-OfflineRunStatus $checks
    assurance = $networkAssessment.assurance
    networkAssessment = $networkAssessment
    engineFingerprintId = $engineFingerprintId
    engine = $engine
    package = [ordered]@{ manifestSha256 = $endpointAudit.PackageManifestSha256; version = $install.Version }
    declarationSha256 = $endpointAudit.DeclarationSha256
    classificationSha256 = $endpointAudit.ClassificationSha256
    policy = $endpointAudit.Policy
    endpoints = $endpointAudit.Endpoints
    environment = [ordered]@{
        os = [Environment]::OSVersion.VersionString
        osArchitecture = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
        powershell = $PSVersionTable.PSVersion.ToString()
        elevated = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
            [Security.Principal.WindowsBuiltInRole]::Administrator)
        profileExistedBefore = $profileExistedBefore
        profileExistsAfter = Test-Path -LiteralPath $profileRoot
    }
    networkBefore = $networkBefore
    networkAfter = $networkAfter
    install = [ordered]@{ preflight = $preflight.Status; reused = $install.Reused; directoryName = Split-Path -Leaf $install.Directory }
    checks = @($checks)
    failures = @($failures)
    limits = @(
        'TCP peers are sampled while the editor is open. A connection shorter than the sampling interval can be missed.'
        'Name lookups made through the Windows DNS client service are not attributed to the editor process.'
        'Network availability and non-loopback interfaces are sampled before and after the run, around CLI commands, and alongside GUI peer observations. A link change between samples can be missed.'
    )
}
$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $out 'offline-run.json') -Encoding utf8NoBOM
if ($failures.Count) { throw "Offline run check failed: $($failures -join ', ')" }
[pscustomobject]$report
